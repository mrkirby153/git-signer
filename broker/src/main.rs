mod config;
mod gitobj;
mod identity;
mod keys;
mod skill;
mod web;

use std::{
    collections::{HashMap, VecDeque},
    env, io,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, RwLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, anyhow, bail};
use axum::{
    Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::{
    fs::OpenOptions,
    io::AsyncWriteExt,
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::Mutex as AsyncMutex,
};
use tracing::{info, warn};

use crate::{
    config::{Config, normalize_key_id},
    identity::Caller,
    keys::Keyring,
};

const KEY_ENV: &str = "GIT_SIGNER_KEY";
const PASSPHRASE_ENV: &str = "GIT_SIGNER_KEY_PASSPHRASE";
const BOOTSTRAP_ADMIN_ENV: &str = "GIT_SIGNER_BOOTSTRAP_ADMIN";
const MAX_PAYLOAD: usize = 1024 * 1024;
const RATE_WINDOW: Duration = Duration::from_secs(60);

struct AppState {
    active: RwLock<Active>,
    config_path: PathBuf,
    /// Serializes dashboard saves so a version check and its write can't interleave.
    config_write: AsyncMutex<()>,
    keyring: Keyring,
    audit: AsyncMutex<tokio::fs::File>,
    recent: Mutex<HashMap<String, VecDeque<Instant>>>,
    started_at: i64,
}

/// The running config and the version of the text it was parsed from.
struct Active {
    config: Arc<Config>,
    version: String,
}

impl AppState {
    fn config(&self) -> Arc<Config> {
        let active = self.active.read().unwrap_or_else(PoisonError::into_inner);
        active.config.clone()
    }

    fn config_version(&self) -> String {
        let active = self.active.read().unwrap_or_else(PoisonError::into_inner);
        active.version.clone()
    }

    /// Parses `text` and checks it can replace the running config.
    fn prepare_config(&self, text: &str) -> Result<Config, String> {
        let next = check_config(text, &self.keyring).map_err(|e| format!("{e:#}"))?;
        if let Some(field) = self.config().restart_change(&next) {
            return Err(format!(
                "{field} only takes effect on restart; change it in the file on the host and restart the broker"
            ));
        }
        Ok(next)
    }

    fn activate_config(&self, config: Config, text: &str) {
        let mut active = self.active.write().unwrap_or_else(PoisonError::into_inner);
        *active = Active {
            config: Arc::new(config),
            version: version_of(text),
        };
    }
}

/// A short content hash, used to detect edits made since a client loaded the config.
fn version_of(text: &str) -> String {
    hex::encode(&Sha256::digest(text.as_bytes())[..8])
}

fn check_config(text: &str, keyring: &Keyring) -> Result<Config> {
    let config = Config::parse(text)?;
    for agent in &config.agents {
        keyring.find(&agent.key).ok_or_else(|| {
            anyhow!(
                "agent {:?} names key {} which is not loaded",
                agent.name,
                agent.key
            )
        })?;
    }
    Ok(config)
}

/// Replaces `path` atomically, keeping the previous file as `<path>.prev`.
fn write_config(path: &Path, text: &str) -> io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!("{name}.tmp"));
    {
        let mut file = std::fs::File::create(&tmp)?;
        io::Write::write_all(&mut file, text.as_bytes())?;
        file.sync_all()?;
    }
    if path.exists() {
        std::fs::copy(path, path.with_file_name(format!("{name}.prev")))?;
    }
    std::fs::rename(&tmp, path)
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let path = PathBuf::from(
        env::args()
            .nth(1)
            .ok_or_else(|| anyhow!("usage: git-signer-broker <config.toml>"))?,
    );

    let armored =
        secret_env(KEY_ENV)?.with_context(|| format!("set {KEY_ENV} or {KEY_ENV}_FILE"))?;
    let passphrase =
        secret_env(PASSPHRASE_ENV)?.map(|p| p.trim_end_matches(['\r', '\n']).to_owned());
    let keyring = Keyring::from_armored(armored.as_bytes(), passphrase.as_deref())?;
    drop((armored, passphrase));

    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let admin = env::var(BOOTSTRAP_ADMIN_ENV).map_err(|_| {
                anyhow!(
                    "{} does not exist; set {BOOTSTRAP_ADMIN_ENV} to your Tailscale login to create it",
                    path.display()
                )
            })?;
            let mut keys: Vec<&str> = keyring.fingerprints().collect();
            keys.sort_unstable();
            let text = config::bootstrap(&admin, &keys);
            write_config(&path, &text).with_context(|| format!("create {}", path.display()))?;
            info!(path = %path.display(), %admin, "created config");
            text
        }
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
    };
    let config =
        check_config(&text, &keyring).with_context(|| format!("load {}", path.display()))?;
    let active = Active {
        config: Arc::new(config),
        version: version_of(&text),
    };

    tokio::runtime::Runtime::new()?.block_on(serve(path, active, keyring))
}

/// Reads `name`, or the file named by `{name}_FILE`, then clears both from the environment.
fn secret_env(name: &str) -> Result<Option<String>> {
    let file_var = format!("{name}_FILE");
    let value = match (env::var(name).ok(), env::var_os(&file_var)) {
        (Some(_), Some(_)) => bail!("set only one of {name} and {file_var}"),
        (Some(value), None) => Some(value),
        (None, Some(path)) => Some(
            std::fs::read_to_string(&path)
                .with_context(|| format!("read {file_var} {}", path.to_string_lossy()))?,
        ),
        (None, None) => None,
    };
    // SAFETY: called before the runtime starts, so no other threads read the environment.
    unsafe {
        env::remove_var(name);
        env::remove_var(&file_var);
    }
    Ok(value)
}

async fn serve(config_path: PathBuf, active: Active, keyring: Keyring) -> Result<()> {
    let config = active.config.clone();
    if config.insecure_loopback_node.is_some() {
        warn!("insecure_loopback_node is set; loopback callers skip the LocalAPI whois");
    }
    let audit = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&config.audit_log)
        .await
        .with_context(|| format!("open audit log {}", config.audit_log.display()))?;
    let listener = TcpListener::bind(config.listen)
        .await
        .with_context(|| format!("bind {}", config.listen))?;
    info!(
        listen = %config.listen,
        keys = ?keyring.fingerprints().collect::<Vec<_>>(),
        "git-signer broker ready"
    );

    let state = Arc::new(AppState {
        active: RwLock::new(active),
        config_path,
        config_write: AsyncMutex::new(()),
        keyring,
        audit: AsyncMutex::new(audit),
        recent: Mutex::default(),
        started_at: unix_now(),
    });
    let app = Router::new()
        .route(
            "/sign",
            post(sign).layer(DefaultBodyLimit::max(MAX_PAYLOAD)),
        )
        .merge(web::routes())
        .with_state(state.clone());
    tokio::spawn(reload_on_hangup(state));
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

async fn shutdown_signal() {
    let Ok(mut terminate) = signal(SignalKind::terminate()) else {
        let _ = tokio::signal::ctrl_c().await;
        return;
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}

/// Re-reads the config file on SIGHUP, keeping the running config if it is invalid.
async fn reload_on_hangup(state: Arc<AppState>) {
    let Ok(mut hangup) = signal(SignalKind::hangup()) else {
        warn!("could not listen for SIGHUP; config reloads need the dashboard");
        return;
    };
    while hangup.recv().await.is_some() {
        let result = tokio::fs::read_to_string(&state.config_path)
            .await
            .map_err(|e| e.to_string())
            .and_then(|text| state.prepare_config(&text).map(|config| (config, text)));
        match result {
            Ok((config, text)) => {
                state.activate_config(config, &text);
                let record = json!({
                    "ts": unix_now(),
                    "event": "config",
                    "source": "sighup",
                    "version": state.config_version(),
                });
                write_audit(&state, &record).await;
                info!("reloaded config");
            }
            Err(error) => warn!(%error, "config reload failed; keeping the running config"),
        }
    }
}

struct Denied(StatusCode, String);

impl IntoResponse for Denied {
    fn into_response(self) -> Response {
        (self.0, format!("{}\n", self.1)).into_response()
    }
}

fn deny(reason: impl Into<String>) -> Denied {
    Denied(StatusCode::FORBIDDEN, reason.into())
}

async fn sign(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    payload: Bytes,
) -> Response {
    let mut record = json!({
        "ts": unix_now(),
        "peer": peer.to_string(),
        "payload_sha256": hex::encode(Sha256::digest(&payload)),
    });
    let result = authorize_and_sign(&state, peer, &headers, &payload, &mut record).await;
    match &result {
        Ok(_) => record["decision"] = "allow".into(),
        Err(Denied(_, reason)) => {
            record["decision"] = "deny".into();
            record["reason"] = reason.as_str().into();
        }
    }
    write_audit(&state, &record).await;
    match result {
        Ok(response) => response,
        Err(denied) => denied.into_response(),
    }
}

async fn authorize_and_sign(
    state: &AppState,
    peer: SocketAddr,
    headers: &HeaderMap,
    payload: &[u8],
    record: &mut serde_json::Value,
) -> Result<Response, Denied> {
    let caller = identify(state, peer).await?;
    record["node"] = caller.node.as_str().into();
    record["tags"] = caller.tags.clone().into();
    record["login"] = caller.login.clone().into();

    let config = state.config();
    let agent = config
        .agent_for(&caller.node, &caller.tags)
        .ok_or_else(|| deny(format!("node {} is not an allowed agent", caller.node)))?;
    record["agent"] = agent.name.as_str().into();

    let object = gitobj::parse(payload).map_err(|e| deny(e.to_string()))?;
    record["kind"] = object.kind.as_str().into();
    record["target"] = object.target.as_str().into();
    record["email"] = object.email.as_str().into();
    record["object_ts"] = object.timestamp.into();

    if !agent.emails.contains(&object.email) {
        return Err(deny(format!(
            "{} email {} is not allowed for agent {}",
            object.kind.as_str(),
            object.email,
            agent.name
        )));
    }
    let skew = (unix_now() - object.timestamp).unsigned_abs();
    if skew > config.max_clock_skew_secs {
        return Err(deny(format!(
            "{} timestamp is {skew}s from now",
            object.kind.as_str()
        )));
    }

    // Git passes the committer identity instead of a key id when user.signingkey is unset.
    let requested = headers
        .get("x-signing-key")
        .and_then(|v| v.to_str().ok())
        .and_then(normalize_key_id);
    if let Some(requested) = &requested
        && !agent.key.ends_with(requested.as_str())
    {
        return Err(deny(format!(
            "key {requested} is not allowed for agent {}",
            agent.name
        )));
    }

    check_rate(state, &agent.name, agent.max_per_minute)?;

    let (fingerprint, keypair) = state
        .keyring
        .find(&agent.key)
        .ok_or_else(|| deny("agent key is not loaded"))?;
    record["key"] = fingerprint.into();
    let keypair = keypair.clone();
    let payload = payload.to_vec();
    let signature = tokio::task::spawn_blocking(move || keys::sign_detached(keypair, &payload))
        .await
        .map_err(|e| anyhow!(e))
        .and_then(|r| r)
        .map_err(|e| {
            warn!(error = format!("{e:#}"), "signing failed");
            Denied(StatusCode::INTERNAL_SERVER_ERROR, "signing failed".into())
        })?;

    info!(agent = %agent.name, node = %caller.node, kind = object.kind.as_str(), "signed");
    let mut response = signature.armored.into_response();
    if let Ok(status) = HeaderValue::from_str(&signature.status) {
        response.headers_mut().insert("x-gnupg-sig-created", status);
    }
    Ok(response)
}

async fn identify(state: &AppState, peer: SocketAddr) -> Result<Caller, Denied> {
    let config = state.config();
    if let Some(node) = &config.insecure_loopback_node
        && peer.ip().is_loopback()
    {
        return Ok(Caller {
            node: node.clone(),
            tags: Vec::new(),
            login: None,
        });
    }
    identity::whois(&config.tailscale_socket, peer)
        .await
        .map_err(|e| {
            warn!(%peer, error = format!("{e:#}"), "could not identify caller");
            deny("caller is not a known tailnet node")
        })
}

fn check_rate(state: &AppState, agent: &str, limit: usize) -> Result<(), Denied> {
    let now = Instant::now();
    let mut recent = state.recent.lock().unwrap_or_else(|e| e.into_inner());
    let window = recent.entry(agent.to_owned()).or_default();
    while window
        .front()
        .is_some_and(|t| now.duration_since(*t) > RATE_WINDOW)
    {
        window.pop_front();
    }
    if window.len() >= limit {
        return Err(Denied(
            StatusCode::TOO_MANY_REQUESTS,
            format!("agent {agent} exceeded {limit} signatures per minute"),
        ));
    }
    window.push_back(now);
    Ok(())
}

fn used_last_minute(state: &AppState, agent: &str) -> usize {
    let now = Instant::now();
    let recent = state.recent.lock().unwrap_or_else(|e| e.into_inner());
    recent.get(agent).map_or(0, |window| {
        window
            .iter()
            .filter(|t| now.duration_since(**t) <= RATE_WINDOW)
            .count()
    })
}

async fn write_audit(state: &AppState, record: &serde_json::Value) {
    let mut line = record.to_string();
    line.push('\n');
    let mut file = state.audit.lock().await;
    if let Err(error) = async {
        file.write_all(line.as_bytes()).await?;
        file.flush().await
    }
    .await
    {
        warn!(%error, record = %line.trim_end(), "could not write audit record");
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}
