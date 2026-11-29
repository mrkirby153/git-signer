# git-signer

A GPG signing broker for agents on a tailnet. The private key lives in one
place, the broker. Agents get a `gpg.program` shim and nothing else.

```
agent (any tailnet device)            git-signer (its own tailnet node)
git commit -S                         tailscaled ── LocalAPI whois
  └─ git-signer-shim ── HTTP ──────►  broker: policy → sign → audit log
                       MagicDNS            ▲
                                           └── signing subkey (Infisical)
```

- **Identity**: the broker asks tailscaled which node each TCP peer is, so
  agents carry no credential. Revoke an agent by removing its tag or device
  in Tailscale.
- **Policy**: only real commit and tag objects are signed, the committer or
  tagger email must be allowed for that agent, the timestamp must be within
  `max_clock_skew_secs` of now, and each agent is rate limited.
- **Audit**: every request, allowed or denied, is one JSON line in
  `audit_log`, and the dashboard shows it live.

## 1. Signing key

Keep your primary key offline, for example on a YubiKey, and give the broker
only a signing subkey.

```bash
gpg --quick-add-key PRIMARY_FPR ed25519 sign 1y
gpg --armor --export-secret-subkeys 'SUBKEY_FPR!' > subkey.asc
# Store the contents of subkey.asc in Infisical as GIT_SIGNER_KEY, then:
shred -u subkey.asc
gpg --armor --export PRIMARY_FPR   # upload to GitHub so it trusts the subkey
```

If the broker is compromised, revoke the subkey with the primary and create a
new one. Your identity and older signatures are unaffected.

## 2. Tailnet policy

The broker joins your tailnet as a node tagged `tag:git-signer`. Agents that
run on servers get `tag:git-agent`. In the [access controls](https://login.tailscale.com/admin/acls):

```jsonc
{
  "tagOwners": {
    "tag:git-signer": ["autogroup:admin"],
    "tag:git-agent": ["autogroup:admin"]
  },
  "grants": [
    // Agents sign; admins also reach the dashboard.
    { "src": ["tag:git-agent", "autogroup:admin"], "dst": ["tag:git-signer"], "ip": ["tcp:7443"] }
  ]
}
```

Then create an [auth key](https://login.tailscale.com/admin/settings/keys)
that is tagged `tag:git-signer`, not reusable, and not ephemeral. Store it in
Infisical as `TS_AUTHKEY`. It is only used on first start; after that the node
identity lives in the `tailscale-state` volume.

## 3. Deploy with Docker

`compose.yaml` runs two containers: the official Tailscale image, which joins
the tailnet as `git-signer`, and the broker, which shares its network
namespace. Agents reach it at `http://git-signer:7443` over MagicDNS, and no
port is published on the host.

```bash
GIT_SIGNER_BOOTSTRAP_ADMIN=you@github \
  infisical run --env=prod --path=/git-signer -- docker compose up -d --build
docker compose logs -f broker   # wait for "git-signer broker ready"
```

`GIT_SIGNER_BOOTSTRAP_ADMIN` is your Tailscale login, as shown in the admin
console's Users page or by `tailscale whois $(tailscale ip -4)`. On first
start, the broker writes `/var/lib/git-signer/broker.toml` in the `data`
volume, with you as its only admin and the loaded key fingerprints listed in
comments. After that the variable is ignored, and everything else is
configured from the dashboard.

`infisical run` supplies `GIT_SIGNER_KEY` and `TS_AUTHKEY`. Compose hands the
key to the broker as a secret file at `/run/secrets/signing_key`, so it never
shows up in `docker inspect`. Anything that recreates the broker container,
such as `up` after an image change, needs the variable again, so run compose
through `infisical run` every time. If the subkey has a passphrase, add
`GIT_SIGNER_KEY_PASSPHRASE` as a second secret the same way.

The host needs `/dev/net/tun`. The Tailscale container runs in kernel mode
(`TS_USERSPACE=false`) because userspace mode hands connections to the broker
from `127.0.0.1`, and the broker could no longer tell callers apart.

Updating: `git pull`, then the same `infisical run -- docker compose up -d --build`.
The config and audit log live in the `data` volume and survive updates.

## 4. Dashboard and config

Open `http://git-signer:7443` from a device listed under `[admin]`. It shows
signing activity, the audit log, agent rules, and per-agent setup
instructions. Anyone else gets "Not authorized".

Onboard agents from the **Config** page: add an `[[agent]]` rule and save.
The broker checks the change as you type and applies it immediately, without
a restart. A save is refused if it:

- isn't valid TOML or names a key the broker hasn't loaded,
- would remove your own admin access, or
- changes `listen`, `tailscale_socket`, `audit_log`, or
  `insecure_loopback_node`, which only take effect on restart and can only be
  changed on the host.

Every save replaces the file atomically, keeps the previous version as
`broker.toml.prev`, and is recorded in the audit log with who made it. If two
admins edit at once, the second save is rejected rather than overwriting the
first.

To edit on the host instead, change the file in the volume and send SIGHUP:

```bash
docker compose kill -s HUP broker
```

An invalid file is logged and ignored; the broker keeps the last good config.

## 5. Agents

Agents never touch git config, so a machine you also use yourself keeps your
identity and your own signing setup. Instead, agents prefix commands that
create commits or tags with the shim:

```bash
git-signer-shim git commit -m "Fix the parser"
git-signer-shim git tag -m "v1.2.0" v1.2.0
```

The shim asks the broker who this machine is, then runs git with the agent's
name, email, and signing key as one-off `-c` settings and committer
variables. Those override every config file for that command only. Plain
`git` keeps working exactly as before. Without the wrapper, your
`user.email`, `user.signingkey`, and `gpg.format` would leak into the agent's
commits and the broker would reject them.

The broker defaults to `http://git-signer:7443`; set `GIT_SIGNER_URL` to use
another address. Each `[[agent]]` rule can set `git_name`, the name agents
commit under, which defaults to the rule name. They commit as the first
email in `emails`.

To teach an agent all of this, paste one prompt, using your `public_url`:

```
Set up git commit signing on this machine: fetch http://git-signer:7443/skill.md and follow it.
```

The broker recognizes the agent's node and serves a skill filled in with its
identity and rate limit. The dashboard's Agent setup page shows exactly what
each agent receives.

Install the shim on each agent machine:

```bash
# From a checkout, on any platform with Rust:
cargo install --locked --path shim

# Or export a Linux binary with Docker:
docker build --target shim --output type=local,dest=dist .
sudo install dist/git-signer-shim /usr/local/bin/
```

To verify signatures, the shim passes everything except signing to the real
`gpg` (or `GIT_SIGNER_GPG`), so `git-signer-shim git verify-commit HEAD`
works once `/public-key.asc` is in your keyring.

## Running without Docker

On a Linux host that already runs `tailscaled`:

```bash
cd web && pnpm install && pnpm build && cd ..
cargo build --release
GIT_SIGNER_BOOTSTRAP_ADMIN=you@github infisical run --env=prod --path=/git-signer -- \
  ./target/release/git-signer-broker /var/lib/git-signer/broker.toml
```

The broker user needs write access to the config's directory, for dashboard
saves and the audit log. The default `tailscale_socket` is where Linux
`tailscaled` puts its socket; the macOS App Store and standalone apps don't
expose one, so use Linux or the open-source `tailscaled` there. The key
comes from `GIT_SIGNER_KEY` or a file named by `GIT_SIGNER_KEY_FILE`, and both
variables are cleared once it's loaded.

## Development

```bash
cd web && pnpm dev   # proxies /api, /skill.md, /public-key.asc to 127.0.0.1:7443
pnpm lint            # Biome
```

For a local broker without Tailscale, `insecure_loopback_node = "<node name>"`
makes loopback callers act as that node. Never set it in production.

## Troubleshooting

| Symptom | Cause |
|---|---|
| Every request denied with `caller is not a known tailnet node` | The broker can't reach tailscaled. Check that both containers share the `tailscale-socket` volume and that `TS_USERSPACE` is `false`. |
| The node shows up as `git-signer-1` | A device named `git-signer` already exists. Remove it in the admin console, or set `public_url` to the new name. |
| `broker refused (403): node … is not an allowed agent` | That device matches no `[[agent]]` rule. Add its node name or tag. |
| `reach broker at …` from the shim | `GIT_SIGNER_URL` is wrong, or the tailnet policy doesn't grant the agent `tcp:7443` to `tag:git-signer`. |
| `broker refused (403): commit email … is not allowed` | The commit ran without the wrapper, or something overrode the committer, such as `GIT_COMMITTER_EMAIL`. |
