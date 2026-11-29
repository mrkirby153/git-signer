//! `git-signer-shim git <args>` runs git as this machine's agent, signing
//! through the broker without touching any git config file.
//!
//! As git's `gpg.program` it forwards signing calls to the broker and hands
//! everything else, such as `--verify`, to the real gpg.

use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    mem::ManuallyDrop,
    os::{fd::FromRawFd, unix::process::CommandExt},
    process::{Command, ExitCode},
};

use serde::Deserialize;

const URL_ENV: &str = "GIT_SIGNER_URL";
const GPG_ENV: &str = "GIT_SIGNER_GPG";
const GIT_ENV: &str = "GIT_SIGNER_GIT";
const DEFAULT_URL: &str = "http://git-signer:7443";

struct SignCall {
    status_fd: Option<i32>,
    key: Option<String>,
}

#[derive(Deserialize)]
struct AgentIdentity {
    key: String,
    git_name: String,
    email: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("git") {
        return exec_or_fail(git_command(&args[1..]), "git");
    }
    let Some(call) = parse_sign_call(&args) else {
        let gpg = env::var(GPG_ENV).unwrap_or_else(|_| "gpg".into());
        let mut command = Command::new(&gpg);
        command.args(&args);
        return exec_or_fail(Ok(command), &gpg);
    };
    match sign(call) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("git-signer: {error}");
            ExitCode::FAILURE
        }
    }
}

fn exec_or_fail(command: Result<Command, String>, program: &str) -> ExitCode {
    match command {
        Ok(mut command) => {
            let error = command.exec();
            eprintln!("git-signer: could not run {program}: {error}");
            ExitCode::from(2)
        }
        Err(error) => {
            eprintln!("git-signer: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Builds a git invocation that commits and signs as the agent. Command-line
/// `-c` settings and the committer variables override every config file.
fn git_command(args: &[String]) -> Result<Command, String> {
    let url = broker_url();
    let agent = http_agent();
    let mut response = agent
        .get(format!("{}/api/agent", url.trim_end_matches('/')))
        .call()
        .map_err(|e| format!("reach broker at {url}: {e}"))?;
    let status = response.status();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("read broker response: {e}"))?;
    if !status.is_success() {
        return Err(format!("broker refused ({status}): {}", body.trim()));
    }
    let identity: AgentIdentity =
        serde_json::from_str(&body).map_err(|e| format!("parse broker identity: {e}"))?;
    let shim = env::current_exe().map_err(|e| format!("locate git-signer-shim: {e}"))?;

    let settings = [
        ("gpg.format", "openpgp".to_owned()),
        ("gpg.program", shim.to_string_lossy().into_owned()),
        ("user.signingkey", format!("{}!", identity.key)),
        ("user.name", identity.git_name.clone()),
        ("user.email", identity.email.clone()),
        ("commit.gpgSign", "true".to_owned()),
        ("tag.gpgSign", "true".to_owned()),
    ];
    let mut command = Command::new(env::var(GIT_ENV).unwrap_or_else(|_| "git".into()));
    for (key, value) in settings {
        command.arg("-c").arg(format!("{key}={value}"));
    }
    command
        .args(args)
        .env(URL_ENV, &url)
        .env("GIT_COMMITTER_NAME", &identity.git_name)
        .env("GIT_COMMITTER_EMAIL", &identity.email);
    Ok(command)
}

/// Matches git's `--status-fd=2 -bsau <key>` and `-bsa`.
fn parse_sign_call(args: &[String]) -> Option<SignCall> {
    let mut call = SignCall {
        status_fd: None,
        key: None,
    };
    let mut signing = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-bsau" => {
                signing = true;
                call.key = Some(rest.next()?.clone());
            }
            "-bsa" => signing = true,
            "--status-fd" => call.status_fd = Some(rest.next()?.parse().ok()?),
            _ => {
                if let Some(fd) = arg.strip_prefix("--status-fd=") {
                    call.status_fd = Some(fd.parse().ok()?);
                } else if arg.starts_with("--keyid-format") {
                } else {
                    return None;
                }
            }
        }
    }
    signing.then_some(call)
}

fn sign(call: SignCall) -> Result<(), String> {
    let url = broker_url();
    let mut payload = Vec::new();
    io::stdin()
        .read_to_end(&mut payload)
        .map_err(|e| format!("read payload: {e}"))?;

    let mut request = http_agent().post(format!("{}/sign", url.trim_end_matches('/')));
    if let Some(key) = &call.key {
        request = request.header("x-signing-key", key);
    }
    let mut response = request
        .send(&payload[..])
        .map_err(|e| format!("reach broker at {url}: {e}"))?;
    let status = response.status();
    let body = response
        .body_mut()
        .read_to_vec()
        .map_err(|e| format!("read broker response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "broker refused ({status}): {}",
            String::from_utf8_lossy(&body).trim()
        ));
    }
    let created = response
        .headers()
        .get("x-gnupg-sig-created")
        .and_then(|v| v.to_str().ok())
        .ok_or("broker response has no signature status")?
        .to_owned();

    io::stdout()
        .write_all(&body)
        .and_then(|()| io::stdout().flush())
        .map_err(|e| format!("write signature: {e}"))?;
    if let Some(fd) = call.status_fd {
        write_status(fd, &format!("\n[GNUPG:] SIG_CREATED {created}\n"))
            .map_err(|e| format!("write status: {e}"))?;
    }
    Ok(())
}

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .new_agent()
}

fn broker_url() -> String {
    env::var(URL_ENV).unwrap_or_else(|_| DEFAULT_URL.to_owned())
}

fn write_status(fd: i32, line: &str) -> io::Result<()> {
    match fd {
        1 => io::stdout().write_all(line.as_bytes()),
        2 => io::stderr().write_all(line.as_bytes()),
        _ => {
            // SAFETY: git opened this descriptor for us; ManuallyDrop leaves it open.
            let mut file = ManuallyDrop::new(unsafe { File::from_raw_fd(fd) });
            file.write_all(line.as_bytes())
        }
    }
}
