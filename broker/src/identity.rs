use std::{net::SocketAddr, path::Path, time::Duration};

use anyhow::{Context, Result, anyhow, bail};
use axum::body::Bytes;
use http_body_util::{BodyExt, Empty};
use hyper::{Request, header::HOST};
use hyper_util::rt::TokioIo;
use serde::Deserialize;
use tokio::{net::UnixStream, time::timeout};

/// tailscaled rejects LocalAPI requests with any other Host, to block DNS rebinding.
const LOCALAPI_HOST: &str = "local-tailscaled.sock";
const WHOIS_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct Caller {
    pub node: String,
    pub tags: Vec<String>,
    pub login: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WhoIs {
    node: Node,
    user_profile: Option<UserProfile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Node {
    name: String,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct UserProfile {
    login_name: String,
}

pub async fn whois(socket: &Path, peer: SocketAddr) -> Result<Caller> {
    timeout(WHOIS_TIMEOUT, query(socket, peer))
        .await
        .map_err(|_| anyhow!("tailscaled whois {peer} timed out"))?
}

async fn query(socket: &Path, peer: SocketAddr) -> Result<Caller> {
    let stream = UnixStream::connect(socket)
        .await
        .with_context(|| format!("connect to tailscaled at {}", socket.display()))?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .context("LocalAPI handshake")?;
    tokio::spawn(connection);

    let request = Request::get(format!("/localapi/v0/whois?addr={}", encode(peer)))
        .header(HOST, LOCALAPI_HOST)
        .header("Sec-Tailscale", "localapi")
        .body(Empty::<Bytes>::new())?;
    let response = sender
        .send_request(request)
        .await
        .context("LocalAPI whois")?;
    let status = response.status();
    let body = response.into_body().collect().await?.to_bytes();
    if !status.is_success() {
        bail!(
            "tailscaled whois {peer} returned {status}: {}",
            String::from_utf8_lossy(&body).trim()
        );
    }

    let who: WhoIs = serde_json::from_slice(&body).context("parse LocalAPI whois")?;
    Ok(Caller {
        node: who.node.name,
        tags: who.node.tags,
        login: who.user_profile.map(|p| p.login_name),
    })
}

fn encode(peer: SocketAddr) -> String {
    peer.to_string()
        .replace('[', "%5B")
        .replace(']', "%5D")
        .replace(':', "%3A")
}
