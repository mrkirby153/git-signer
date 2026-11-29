use std::{
    io::{self, Read, Seek, SeekFrom},
    net::SocketAddr,
    path::Path,
    sync::Arc,
};

use axum::{
    Json, Router,
    extract::{ConnectInfo, Query, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
};
use rust_embed::Embed;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tracing::{info, warn};

use crate::{
    AppState,
    config::{Agent, Config},
    identify,
    identity::Caller,
    skill, unix_now, used_last_minute, version_of, write_audit, write_config,
};

#[derive(Embed)]
#[folder = "../web/dist"]
#[allow_missing = true]
struct Assets;

const DEFAULT_EVENTS: usize = 1_000;
const MAX_EVENTS: usize = 10_000;
/// Only the end of the audit log is read, so a large log stays cheap to serve.
const TAIL_BYTES: u64 = 16 * 1024 * 1024;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/state", get(api_state))
        .route("/api/agent", get(agent_identity))
        .route("/api/config", get(get_config).put(put_config))
        .route("/skill.md", get(skill_md))
        .route("/public-key.asc", get(public_key))
        .fallback(get(asset))
}

fn error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({ "error": message.into() }))).into_response()
}

async fn caller(state: &AppState, peer: SocketAddr) -> Result<Caller, Response> {
    identify(state, peer)
        .await
        .map_err(|denied| error(StatusCode::FORBIDDEN, denied.1))
}

async fn admin(state: &AppState, peer: SocketAddr) -> Result<Caller, Response> {
    let caller = caller(state, peer).await?;
    if !state
        .config()
        .is_admin(&caller.node, caller.login.as_deref())
    {
        let who = caller.login.as_deref().unwrap_or(&caller.node);
        return Err(error(
            StatusCode::FORBIDDEN,
            format!("{who} is not a git-signer admin"),
        ));
    }
    Ok(caller)
}

fn broker_url(config: &Config, headers: &HeaderMap) -> String {
    if let Some(url) = &config.public_url {
        return url.trim_end_matches('/').to_owned();
    }
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .map_or_else(|| config.listen.to_string(), str::to_owned);
    format!("http://{host}")
}

#[derive(Deserialize)]
struct StateQuery {
    limit: Option<usize>,
}

#[derive(Serialize)]
struct StateResponse<'a> {
    me: Me,
    broker: Broker<'a>,
    agents: Vec<AgentView<'a>>,
    events: Vec<Value>,
    events_truncated: bool,
}

#[derive(Serialize)]
struct Me {
    node: String,
    login: Option<String>,
}

#[derive(Serialize)]
struct Broker<'a> {
    url: String,
    listen: String,
    started_at: i64,
    keys: Vec<&'a str>,
    max_clock_skew_secs: u64,
    audit_log: String,
}

#[derive(Serialize)]
struct AgentView<'a> {
    #[serde(flatten)]
    agent: &'a Agent,
    used_last_minute: usize,
}

async fn api_state(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<StateQuery>,
    headers: HeaderMap,
) -> Response {
    let me = match admin(&state, peer).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let config = state.config();
    let limit = query.limit.unwrap_or(DEFAULT_EVENTS).clamp(1, MAX_EVENTS);
    let path = config.audit_log.clone();
    let (events, events_truncated) =
        match tokio::task::spawn_blocking(move || read_events(&path, limit)).await {
            Ok(Ok(read)) => read,
            Ok(Err(e)) => {
                warn!(error = %e, "could not read audit log");
                return error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "could not read audit log",
                );
            }
            Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        };

    let mut keys: Vec<&str> = state.keyring.fingerprints().collect();
    keys.sort_unstable();
    Json(StateResponse {
        me: Me {
            node: me.node,
            login: me.login,
        },
        broker: Broker {
            url: broker_url(&config, &headers),
            listen: config.listen.to_string(),
            started_at: state.started_at,
            keys,
            max_clock_skew_secs: config.max_clock_skew_secs,
            audit_log: config.audit_log.display().to_string(),
        },
        agents: config
            .agents
            .iter()
            .map(|agent| AgentView {
                agent,
                used_last_minute: used_last_minute(&state, &agent.name),
            })
            .collect(),
        events,
        events_truncated,
    })
    .into_response()
}

/// Newest first, at most `limit`, and whether older records were left out.
fn read_events(path: &Path, limit: usize) -> io::Result<(Vec<Value>, bool)> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), false)),
        Err(e) => return Err(e),
    };
    let start = file.metadata()?.len().saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)?;

    let mut lines = buf.split(|b| *b == b'\n');
    if start > 0 {
        lines.next();
    }
    let mut events: Vec<Value> = lines
        .filter(|line| !line.is_empty())
        .filter_map(|line| serde_json::from_slice(line).ok())
        .collect();
    let truncated = start > 0 || events.len() > limit;
    events.reverse();
    events.truncate(limit);
    Ok((events, truncated))
}

/// What the shim needs to commit as the calling agent.
#[derive(Serialize)]
struct AgentIdentity<'a> {
    name: &'a str,
    key: &'a str,
    git_name: &'a str,
    email: &'a str,
}

async fn agent_identity(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    let caller = match caller(&state, peer).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let config = state.config();
    let Some(agent) = config.agent_for(&caller.node, &caller.tags) else {
        return error(
            StatusCode::FORBIDDEN,
            format!("node {} is not an allowed agent", caller.node),
        );
    };
    Json(AgentIdentity {
        name: &agent.name,
        key: &agent.key,
        git_name: agent.git_name.as_deref().unwrap_or(&agent.name),
        email: &agent.emails[0],
    })
    .into_response()
}

#[derive(Deserialize)]
struct SkillQuery {
    agent: Option<String>,
}

/// Agents get their own skill; admins can render any agent's with `?agent=`.
async fn skill_md(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(query): Query<SkillQuery>,
    headers: HeaderMap,
) -> Response {
    let caller = match caller(&state, peer).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let config = state.config();
    let is_admin = config.is_admin(&caller.node, caller.login.as_deref());
    let agent = match (&query.agent, is_admin) {
        (Some(name), true) => config.agents.iter().find(|a| &a.name == name),
        _ => config.agent_for(&caller.node, &caller.tags),
    };
    let Some(agent) = agent else {
        return error(
            StatusCode::NOT_FOUND,
            format!("{} does not match any agent rule", caller.node),
        );
    };
    let body = skill::render(agent, &broker_url(&config, &headers), &config.shim_install);
    (
        [(header::CONTENT_TYPE, "text/markdown; charset=utf-8")],
        body,
    )
        .into_response()
}

#[derive(Serialize)]
struct ConfigFile {
    path: String,
    text: String,
    version: String,
    running_version: String,
    writable: bool,
}

async fn get_config(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    if let Err(response) = admin(&state, peer).await {
        return response;
    }
    let path = state.config_path.clone();
    let read = tokio::task::spawn_blocking(move || {
        let text = std::fs::read_to_string(&path)?;
        // Opening for append changes nothing but proves the file is writable.
        let writable = std::fs::OpenOptions::new().append(true).open(&path).is_ok();
        io::Result::Ok((text, writable))
    })
    .await;
    let (text, writable) = match read {
        Ok(Ok(read)) => read,
        Ok(Err(e)) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("could not read config: {e}"),
            );
        }
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    Json(ConfigFile {
        path: state.config_path.display().to_string(),
        version: version_of(&text),
        running_version: state.config_version(),
        text,
        writable,
    })
    .into_response()
}

#[derive(Deserialize)]
struct ConfigUpdate {
    text: String,
    base_version: String,
    #[serde(default)]
    dry_run: bool,
}

async fn put_config(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(update): Json<ConfigUpdate>,
) -> Response {
    let editor = match admin(&state, peer).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let who = editor.login.as_deref().unwrap_or(&editor.node).to_owned();
    let checked = state.prepare_config(&update.text).and_then(|next| {
        if next.is_admin(&editor.node, editor.login.as_deref()) {
            Ok(next)
        } else {
            Err(format!(
                "this would remove your own admin access; keep {who} under [admin]"
            ))
        }
    });
    // A dry run reports the result in the body; the request itself succeeded.
    let next = match (checked, update.dry_run) {
        (Ok(_), true) => return Json(json!({ "valid": true })).into_response(),
        (Err(message), true) => {
            return Json(json!({ "valid": false, "error": message })).into_response();
        }
        (Err(message), false) => return error(StatusCode::UNPROCESSABLE_ENTITY, message),
        (Ok(next), false) => next,
    };

    let _guard = state.config_write.lock().await;
    let path = state.config_path.clone();
    let text = update.text.clone();
    let base = update.base_version;
    let written = tokio::task::spawn_blocking(move || {
        let current = std::fs::read_to_string(&path)?;
        if version_of(&current) != base {
            return Ok(false);
        }
        write_config(&path, &text)?;
        io::Result::Ok(true)
    })
    .await;
    match written {
        Ok(Ok(true)) => {}
        Ok(Ok(false)) => {
            return error(
                StatusCode::CONFLICT,
                "the config changed since you opened it; reload to get the latest version",
            );
        }
        Ok(Err(e)) => {
            warn!(error = %e, "could not write config");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("could not write config: {e}"),
            );
        }
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }

    state.activate_config(next, &update.text);
    let version = state.config_version();
    let record = json!({
        "ts": unix_now(),
        "event": "config",
        "source": "dashboard",
        "by": who,
        "version": version,
    });
    write_audit(&state, &record).await;
    info!(by = %who, %version, "config updated from the dashboard");
    Json(json!({ "version": version })).into_response()
}

async fn public_key(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    if let Err(response) = caller(&state, peer).await {
        return response;
    }
    (
        [(header::CONTENT_TYPE, "application/pgp-keys")],
        state.keyring.public.clone(),
    )
        .into_response()
}

async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let (path, file) = match Assets::get(path) {
        Some(file) if !path.is_empty() => (path, file),
        // Client-side routes have no extension and fall back to the app shell.
        _ if path.is_empty() || !path.rsplit('/').next().unwrap_or("").contains('.') => {
            match Assets::get("index.html") {
                Some(file) => ("index.html", file),
                None => {
                    return (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "web UI is not built; run `pnpm build` in web/ and rebuild the broker\n",
                    )
                        .into_response();
                }
            }
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (
        [
            (header::CONTENT_TYPE, file.metadata.mimetype().to_owned()),
            (header::CACHE_CONTROL, cache.to_owned()),
        ],
        file.data,
    )
        .into_response()
}
