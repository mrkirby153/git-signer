use std::{net::SocketAddr, path::PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    #[serde(default = "default_tailscale_socket")]
    pub tailscale_socket: PathBuf,
    pub audit_log: PathBuf,
    #[serde(default = "default_max_clock_skew_secs")]
    pub max_clock_skew_secs: u64,
    /// Treats loopback callers as this tailnet node, for local testing only.
    pub insecure_loopback_node: Option<String>,
    /// The URL agents use to reach the broker; defaults to the request's Host.
    pub public_url: Option<String>,
    #[serde(default = "default_shim_install")]
    pub shim_install: String,
    #[serde(default)]
    pub admin: Admin,
    #[serde(default, rename = "agent")]
    pub agents: Vec<Agent>,
}

/// Tailnet identities allowed to view the dashboard and audit log.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Admin {
    #[serde(default)]
    pub logins: Vec<String>,
    #[serde(default)]
    pub nodes: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    pub name: String,
    #[serde(default)]
    pub nodes: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub key: String,
    pub emails: Vec<String>,
    /// The git author and committer name; defaults to the agent name.
    #[serde(default)]
    pub git_name: Option<String>,
    #[serde(default = "default_max_per_minute")]
    pub max_per_minute: usize,
}

fn default_tailscale_socket() -> PathBuf {
    "/var/run/tailscale/tailscaled.sock".into()
}

fn default_max_clock_skew_secs() -> u64 {
    600
}

fn default_max_per_minute() -> usize {
    30
}

fn default_shim_install() -> String {
    "Ask the operator for the git-signer-shim binary and put it on PATH.".into()
}

impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        let mut config: Self = toml::from_str(text)?;
        for agent in &mut config.agents {
            if agent.nodes.is_empty() && agent.tags.is_empty() {
                bail!("agent {:?} must list at least one node or tag", agent.name);
            }
            if agent.emails.is_empty() {
                bail!("agent {:?} must allow at least one email", agent.name);
            }
            agent.key = normalize_key_id(&agent.key)
                .with_context(|| format!("agent {:?} key is not a fingerprint", agent.name))?;
            for node in &mut agent.nodes {
                *node = normalize_node(node);
            }
            for email in &mut agent.emails {
                *email = email.to_ascii_lowercase();
            }
        }
        for node in &mut config.admin.nodes {
            *node = normalize_node(node);
        }
        for login in &mut config.admin.logins {
            *login = login.to_ascii_lowercase();
        }
        Ok(config)
    }

    /// The first setting that differs and only takes effect on restart.
    pub fn restart_change(&self, next: &Self) -> Option<&'static str> {
        if self.listen != next.listen {
            Some("listen")
        } else if self.tailscale_socket != next.tailscale_socket {
            Some("tailscale_socket")
        } else if self.audit_log != next.audit_log {
            Some("audit_log")
        } else if self.insecure_loopback_node != next.insecure_loopback_node {
            Some("insecure_loopback_node")
        } else {
            None
        }
    }

    /// The first agent rule whose nodes or tags match the caller.
    pub fn agent_for(&self, node: &str, tags: &[String]) -> Option<&Agent> {
        let node = normalize_node(node);
        self.agents.iter().find(|agent| {
            agent.nodes.contains(&node) || agent.tags.iter().any(|t| tags.contains(t))
        })
    }

    pub fn is_admin(&self, node: &str, login: Option<&str>) -> bool {
        self.admin.nodes.contains(&normalize_node(node))
            || login.is_some_and(|l| self.admin.logins.contains(&l.to_ascii_lowercase()))
    }
}

pub fn normalize_node(node: &str) -> String {
    node.trim_end_matches('.').to_ascii_lowercase()
}

/// Uppercase hex without `0x` or git's trailing `!`; `None` if not hex.
pub fn normalize_key_id(key: &str) -> Option<String> {
    let key = key.trim().trim_end_matches('!');
    let key = key.strip_prefix("0x").unwrap_or(key).replace(' ', "");
    (key.len() >= 16 && key.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| key.to_ascii_uppercase())
}

/// A starting config whose only admin is `admin`, a Tailscale login or node name.
pub fn bootstrap(admin: &str, keys: &[&str]) -> String {
    let admin_line = if admin.contains('@') {
        format!("logins = [{admin:?}]")
    } else {
        format!("nodes = [{admin:?}]")
    };
    let keys = keys
        .iter()
        .map(|key| format!("#   {key}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r#"# git-signer broker config. Edit it from the dashboard's Config page.

# These take effect only on restart and can't be changed from the dashboard.
listen = "0.0.0.0:7443"
tailscale_socket = "/var/run/tailscale/tailscaled.sock"
audit_log = "/var/lib/git-signer/audit.jsonl"

# The address agents use; defaults to the Host they connected to.
# public_url = "http://git-signer.your-tailnet.ts.net:7443"

[admin]
{admin_line}

# Loaded signing keys:
{keys}
#
# Callers match by node name or ACL tag; the first matching rule wins.
# Agents commit as git_name (default: the rule name) and the first email.
#
# [[agent]]
# name = "laptop-claude"
# nodes = ["your-laptop.your-tailnet.ts.net"]
# key = "FINGERPRINT"
# git_name = "Claude (laptop)"
# emails = ["agent@example.com"]
# max_per_minute = 10
"#
    )
}
