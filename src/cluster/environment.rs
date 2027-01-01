//! The files a cluster's `[environment]` names beside the cluster's file:
//! what stands in for the network's own declarations — its firewall
//! (ADR-0028, amendment 2026-12-08), its proxy settings (ADR-0079) — and
//! which no node is given. One reader for every one of them, and for the
//! machines it names: the domain's controller, the gateway and what each
//! machine runs.

use std::path::{Path, PathBuf};

use toml::Value;

use super::ENVIRONMENT;
use crate::document::read;

/// The file the cluster's file `cluster` names in `[environment] <key>`, a
/// path relative to it; none where it names none.
///
/// # Errors
/// Where the text is not TOML, or names it as anything but a path.
pub fn environment_file(cluster: &str, key: &str) -> Result<Option<String>, String> {
    word(
        cluster,
        key,
        "a file, a path relative to the cluster's file",
    )
}

/// The machine the cluster's file `cluster` names in `[environment] <key>`;
/// none where it names none.
///
/// # Errors
/// Where the text is not TOML, or names it as anything but a word.
pub fn environment_word(cluster: &str, key: &str) -> Result<Option<String>, String> {
    word(cluster, key, "a machine of the environment")
}

/// What `[environment] <key>` says, which names `what`.
fn word(cluster: &str, key: &str, what: &str) -> Result<Option<String>, String> {
    let table = read(cluster)?;
    match table
        .get(ENVIRONMENT)
        .and_then(|environment| environment.get(key))
    {
        None => Ok(None),
        Some(Value::String(said)) if !said.trim().is_empty() => Ok(Some(said.clone())),
        Some(_) => Err(format!("[{ENVIRONMENT}] {key} names {what}")),
    }
}

/// The family of the operating system `machine` runs, `Windows` or `Linux`:
/// its own `os` in `[environment.machines]`, else every machine's in
/// `[environment.machine]`, as `[environment.images]` says it. None where
/// the file says none of it, as one no machine is made from.
///
/// # Errors
/// Where the text is not TOML.
pub fn machine_family(cluster: &str, machine: &str) -> Result<Option<String>, String> {
    let table = read(cluster)?;
    let Some(environment) = table.get(ENVIRONMENT) else {
        return Ok(None);
    };
    let os = environment
        .get("machines")
        .and_then(|machines| machines.get(machine)?.get("os"))
        .or_else(|| environment.get("machine")?.get("os"))
        .and_then(Value::as_str);
    Ok(os
        .and_then(|os| environment.get("images")?.get(os)?.get("family")?.as_str())
        .map(str::to_string))
}

/// The file `[environment] <key>` names ([`environment_file`]), read from
/// beside `path`, the cluster's file: where it is, and what it holds; none
/// where it names none.
///
/// # Errors
/// As [`environment_file`], and where the file cannot be read, saying
/// where it was looked for.
pub fn environment_text(
    cluster: &str,
    key: &str,
    path: &Path,
) -> Result<Option<(PathBuf, String)>, String> {
    let Some(name) = environment_file(cluster, key)? else {
        return Ok(None);
    };
    let file = path.parent().unwrap_or_else(|| Path::new("")).join(name);
    let text = std::fs::read_to_string(&file).map_err(|failure| {
        format!(
            "[{ENVIRONMENT}] {key}'s file {} could not be read: {failure}",
            file.display()
        )
    })?;
    Ok(Some((file, text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_environment_file_is_named_by_its_key_and_read_from_beside_the_cluster() {
        let folder = file::temporary::Folder::new("environment");
        std::fs::write(folder.join("proxies.toml"), "said = true\n").expect("written");
        let cluster = "[environment]\nproxy = \"proxies.toml\"\nfirewall = 7\n";
        let path = folder.join("cluster.xmip");

        let (named, text) = environment_text(cluster, "proxy", &path)
            .expect("read")
            .expect("named");
        assert_eq!(
            (named, text.as_str()),
            (folder.join("proxies.toml"), "said = true\n")
        );
        assert_eq!(environment_file(cluster, "absent"), Ok(None));
        let refused = environment_file(cluster, "firewall").expect_err("no path");
        assert!(
            refused.starts_with("[environment] firewall names a file"),
            "{refused}"
        );
        let missing = "[environment]\nproxy = \"gone.toml\"\n";
        let unread = environment_text(missing, "proxy", &path).expect_err("no file");
        assert!(unread.contains("gone.toml"), "{unread}");
    }

    #[test]
    fn a_machine_runs_its_own_system_or_every_machine_s() {
        let cluster = "[environment]\ngateway = \"way-out\"\ndomain_controller = 7\n\
                       [environment.machine]\nos = \"Plain\"\n\
                       [environment.machines.own]\nos = \"Other\"\n\
                       [environment.machines.silent]\ncpu = 1\n\
                       [environment.images.Plain]\nfamily = \"Linux\"\n\
                       [environment.images.Other]\nfamily = \"Windows\"\n";
        let family = |machine| machine_family(cluster, machine).expect("read");
        assert_eq!(family("own").as_deref(), Some("Windows"));
        assert_eq!(family("silent").as_deref(), Some("Linux"));
        assert_eq!(family("unnamed").as_deref(), Some("Linux"));
        assert_eq!(machine_family("[service]\n", "own"), Ok(None));
        let named = environment_word(cluster, super::super::GATEWAY);
        assert_eq!(named, Ok(Some("way-out".to_string())));
        let refused = environment_word(cluster, super::super::DOMAIN_CONTROLLER);
        assert!(refused.is_err_and(|why| why.contains("names a machine")));
    }
}
