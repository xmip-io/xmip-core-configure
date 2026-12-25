//! Administrator tool for an approved directory snapshot. No shell interpolation.
#![forbid(unsafe_code)]
use std::env;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use std::process::{Command, ExitCode, Stdio};

use xmip_core_configure::directory::distribution::{apply, initialize, receipt};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            let _reported = writeln!(io::stderr(), "REFUSED. {reason}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Host {
    directory_id: String,
    snapshot: PathBuf,
    checkpoint: PathBuf,
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [verb, id, file] if verb == "check" => {
            let text = std::fs::read_to_string(file).map_err(|_io| "cannot read candidate")?;
            return confirm(&receipt(&text, id)?);
        }
        [verb, file] if matches!(verb.as_str(), "receive" | "verify" | "bootstrap") => {
            let file = Path::new(file);
            if !file.is_absolute() || !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
                return Err("expected an absolute, regular host settings file".into());
            }
            let text = std::fs::read_to_string(file).map_err(|_io| "cannot read host settings")?;
            let host: Host = toml::from_str(&text).map_err(|_parse| "invalid host settings")?;
            let Host {
                directory_id: id,
                snapshot,
                checkpoint,
            } = host;
            return match verb.as_str() {
                "receive" => receive(&snapshot, &checkpoint, &id),
                "bootstrap" => initialize(&snapshot, &checkpoint, &id),
                _ => confirm(&xmip_core_configure::directory::distribution::verify(
                    &snapshot,
                    &checkpoint,
                    &id,
                )?),
            };
        }
        _ => {}
    }
    let id = env::var("XMIP_DIRECTORY_ID").map_err(|_env| "set XMIP_DIRECTORY_ID")?;
    if let [verb, file, hosts @ ..] = args.as_slice()
        && verb == "push"
        && !hosts.is_empty()
    {
        let text = std::fs::read_to_string(file).map_err(|_io| "cannot read approved file")?;
        let expected = receipt(&text, &id)?;
        if !hosts.iter().all(|host| valid(host)) {
            return Err("use SSH host aliases without options".into());
        }
        let mut failed = false;
        for host in hosts {
            match send(host, &text, &expected) {
                Ok(()) => writeln!(io::stdout(), "{host} confirmed {expected}")
                    .map_err(|_io| "cannot report status")?,
                Err(reason) => {
                    failed = true;
                    let _reported = writeln!(io::stderr(), "{host} unconfirmed. {reason}");
                }
            }
        }
        return if failed {
            Err("one or more hosts did not confirm".into())
        } else {
            Ok(())
        };
    }
    let path =
        PathBuf::from(env::var_os("XMIP_DIRECTORY_SNAPSHOT").ok_or("set XMIP_DIRECTORY_SNAPSHOT")?);
    let anchor = PathBuf::from(
        env::var_os("XMIP_DIRECTORY_CHECKPOINT")
            .ok_or("set XMIP_DIRECTORY_CHECKPOINT outside the host restore set")?,
    );
    match args.as_slice() {
        [verb] if verb == "init" => initialize(&path, &anchor, &id),
        [verb] if verb == "apply" => receive(&path, &anchor, &id),
        _ => Err(
            "expected check ID FILE, bootstrap|verify|receive HOST.toml, \
            init, apply or push APPROVED.toml HOST..."
                .into(),
        ),
    }
}

fn receive(path: &Path, anchor: &Path, id: &str) -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|_io| "cannot read complete file")?;
    let (digest, body) = text.split_once('\n').ok_or("missing transfer digest")?;
    if digest != receipt(body, id)? {
        return Err("transfer digest mismatch".into());
    }
    confirm(&apply(path, anchor, id, body)?)
}

fn confirm(digest: &str) -> Result<(), String> {
    writeln!(io::stdout(), "{digest}").map_err(|_io| "cannot confirm membership".into())
}

fn valid(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('-')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}

fn send(host: &str, text: &str, digest: &str) -> Result<(), String> {
    let mut ssh = Command::new("ssh");
    if let Some(config) = env::var_os("XMIP_DIRECTORY_SSH_CONFIG") {
        ssh.arg("-F").arg(config);
    }
    let receiver =
        env::var("XMIP_DIRECTORY_RECEIVER").unwrap_or_else(|_missing| "xmip-directory".into());
    if !receiver
        .split('/')
        .all(|part| valid(part) && !matches!(part, "." | ".."))
    {
        return Err("invalid receiver command".into());
    }
    let mut child = ssh
        .args([
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            "ForwardAgent=no",
            "--",
            host,
            &receiver,
            "apply",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_io| "cannot launch SSH")?;
    let written = child.stdin.take().is_some_and(|mut input| {
        writeln!(input, "{digest}")
            .and_then(|()| input.write_all(text.as_bytes()))
            .is_ok()
    });
    let reply = child.wait_with_output().map_err(|_io| "SSH failed")?;
    if written && reply.status.success() && reply.stdout == format!("{digest}\n").as_bytes() {
        Ok(())
    } else {
        Err("SSH failed or receiver did not confirm the approved bytes".into())
    }
}
