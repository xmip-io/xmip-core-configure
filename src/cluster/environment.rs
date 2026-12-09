//! The files a cluster's `[environment]` names beside the cluster's file:
//! what stands in for the network's own declarations — its firewall
//! (ADR-0028, amendment 2026-12-08), its proxy settings (ADR-0078) — and
//! which no node is given. One reader for every one of them.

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
    let table = read(cluster)?;
    match table
        .get(ENVIRONMENT)
        .and_then(|environment| environment.get(key))
    {
        None => Ok(None),
        Some(Value::String(path)) if !path.trim().is_empty() => Ok(Some(path.clone())),
        Some(_) => Err(format!(
            "[{ENVIRONMENT}] {key} names a file, a path relative to the cluster's file"
        )),
    }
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
        let folder = std::env::temp_dir().join(format!("xmip-environment-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("proxies.toml"), "said = true\n").expect("written");
        let cluster = "[environment]\nproxy = \"proxies.toml\"\nfirewall = 7\n";
        let path = folder.join("cluster.xmip");

        let (file, text) = environment_text(cluster, "proxy", &path)
            .expect("read")
            .expect("named");
        assert_eq!(
            (file, text.as_str()),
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
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}
