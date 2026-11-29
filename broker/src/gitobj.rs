use std::str;

use anyhow::{Result, anyhow, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Commit,
    Tag,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Commit => "commit",
            Self::Tag => "tag",
        }
    }
}

/// The parts of a commit or tag object that policy checks.
#[derive(Debug)]
pub struct GitObject {
    pub kind: Kind,
    /// The commit's tree or the tag's target object.
    pub target: String,
    pub email: String,
    pub timestamp: i64,
}

pub fn parse(payload: &[u8]) -> Result<GitObject> {
    let text = str::from_utf8(payload).map_err(|_| anyhow!("payload is not UTF-8"))?;
    let (headers, _message) = text
        .split_once("\n\n")
        .ok_or_else(|| anyhow!("payload has no header block"))?;

    let mut lines = headers.lines().filter(|line| !line.starts_with(' '));
    let first = lines.next().ok_or_else(|| anyhow!("payload is empty"))?;
    let (kind, target, ident_field) = if let Some(tree) = first.strip_prefix("tree ") {
        (Kind::Commit, tree, "committer")
    } else if let Some(object) = first.strip_prefix("object ") {
        (Kind::Tag, object, "tagger")
    } else {
        bail!("payload is not a git commit or tag object");
    };
    if !is_object_id(target) {
        bail!("{} is not an object id", kind.as_str());
    }

    let mut ident = None;
    for line in lines {
        let (field, value) = line
            .split_once(' ')
            .ok_or_else(|| anyhow!("malformed header line"))?;
        if field == "gpgsig" || field == "gpgsig-sha256" {
            bail!("payload already carries a signature");
        }
        if field == ident_field && ident.replace(value).is_some() {
            bail!("payload has more than one {ident_field} line");
        }
    }
    let ident = ident.ok_or_else(|| anyhow!("payload has no {ident_field} line"))?;
    let (email, timestamp) = parse_ident(ident)?;

    Ok(GitObject {
        kind,
        target: target.to_owned(),
        email,
        timestamp,
    })
}

fn is_object_id(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Parses `Name <email> 1700000000 +0000`.
fn parse_ident(ident: &str) -> Result<(String, i64)> {
    let open = ident
        .find('<')
        .ok_or_else(|| anyhow!("identity has no email"))?;
    let close = ident
        .find('>')
        .ok_or_else(|| anyhow!("identity has no email"))?;
    if close < open || ident[close + 1..].contains(['<', '>']) {
        bail!("identity is malformed");
    }
    let email = ident[open + 1..close].to_ascii_lowercase();
    let timestamp = ident[close + 1..]
        .split_whitespace()
        .next()
        .and_then(|ts| ts.parse().ok())
        .ok_or_else(|| anyhow!("identity has no timestamp"))?;
    Ok((email, timestamp))
}
