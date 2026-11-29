use crate::config::Agent;

pub fn render(agent: &Agent, url: &str, shim_install: &str) -> String {
    let key = &agent.key;
    let name = &agent.name;
    let git_name = agent.git_name.as_deref().unwrap_or(name);
    let email = agent.emails.first().map_or("", String::as_str);
    let emails = agent
        .emails
        .iter()
        .map(|e| format!("`{e}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let limit = agent.max_per_minute;

    format!(
        r#"---
name: git-signer
description: Make signed git commits and tags on this machine through the git-signer broker. Use whenever you commit, amend, tag, merge, rebase, cherry-pick, or revert, and when a git command fails with a `git-signer:` error.
---

# Signing commits with git-signer

This machine is shared with a person. Their git config is theirs: never change
`~/.gitconfig`, a repository's `.git/config`, or the GnuPG keyring, and never
look for, generate, or import a private signing key. The broker at {url}
holds the key and signs for you.

| | |
|---|---|
| Agent | `{name}` |
| Commits as | `{git_name} <{email}>` |
| Signing key | `{key}` |
| Allowed committer emails | {emails} |
| Rate limit | {limit} signatures per minute |

Every signature request, allowed or denied, is logged with this machine's
tailnet identity.

## Usage

Prefix every git command that creates or rewrites commits or tags with
`git-signer-shim`:

```bash
git-signer-shim git commit -m "Fix the parser"
git-signer-shim git commit --amend --no-edit
git-signer-shim git tag -m "v1.2.0" v1.2.0
git-signer-shim git rebase main
git-signer-shim git merge feature
git-signer-shim git cherry-pick abc1234
```

The wrapper runs git with your identity and signing settings for that one
command only, so nothing on disk changes. Read-only commands such as `status`,
`diff`, `log`, and `push` don't need it.

If `GIT_SIGNER_URL` isn't set, the shim uses `http://git-signer:7443`. On this
machine, set it for the session:

```bash
export GIT_SIGNER_URL={url}
```

## Setup check

1. Check that the shim is installed:

   ```bash
   command -v git-signer-shim
   ```

   If it is missing: {shim_install}

2. Make a signed commit in a throwaway repository:

   ```bash
   repo=$(mktemp -d) && cd "$repo" && git init -q
   git-signer-shim git commit --allow-empty -m "git-signer check"
   git cat-file -p HEAD | grep -q '^gpgsig ' && echo signed
   ```

   `signed` means setup is done.

## Errors

The shim prints `git-signer:` followed by the reason.

| Reason contains | Fix |
|---|---|
| `email ... is not allowed` | Something overrode the committer email, such as `GIT_COMMITTER_EMAIL` or `-c user.email`. Remove the override. |
| `timestamp is ...s from now` | Do not set `GIT_COMMITTER_DATE` or use `--committer-date-is-author-date`; check the system clock. |
| `exceeded ... signatures per minute` | Wait a minute. Squash before rebasing long branches instead of retrying in a loop. |
| `is not an allowed agent` | This machine is not authorized. Tell the user; only the operator can add it. |
| `reach broker` | Check `GIT_SIGNER_URL` and tailnet connectivity with `tailscale status`. |

## Rules

- Never commit or tag without the wrapper, and never pass `--no-gpg-sign` or
  `-c commit.gpgSign=false` to get past an error. Stop and report the error to
  the user instead.
- Never change git or GnuPG configuration on this machine.
"#
    )
}
