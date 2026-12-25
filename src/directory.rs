//! Administrator-provisioned offline directory. Never read policy from a design or request.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

/// The minimum role for each operation uses the same wire order as ADR-0009.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
enum Level {
    Observer,
    Operator,
    Developer,
    Administrator,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    group_id: String,
    role: Level,
    // Mandatory. An omitted or misspelled cluster must never widen a grant.
    scope: Scope,
    cluster: Option<String>,
}

#[derive(Deserialize)]
enum Scope {
    Directory,
    Cluster,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Membership {
    account: Option<String>,
    certificate_sha256: Option<String>,
    groups: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    directory_id: String,
    issued: i64,
    expires: i64,
    bindings: Vec<Binding>,
    members: Vec<Membership>,
}

#[derive(Default)]
struct Rights {
    directory: Option<Level>,
    clusters: BTreeMap<String, Level>,
}

/// Immutable for one process lifetime. Restart after administrative replacement.
pub struct Snapshot {
    issued: i64,
    expires: i64,
    accounts: BTreeMap<String, Rights>,
    certificates: BTreeMap<String, Rights>,
}

impl std::fmt::Debug for Snapshot {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Snapshot")
            .field("expires", &self.expires)
            .finish_non_exhaustive()
    }
}

fn valid(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && value != "*" && !value.contains(char::is_control)
}

impl Snapshot {
    /// Match opaque identifiers exactly in the provisioned directory.
    ///
    /// # Errors
    /// Invalid or ambiguous membership, identifiers, times or scopes refuse the whole file.
    pub fn parse(text: &str, directory: &str) -> Result<Self, String> {
        let file: File =
            toml::from_str(text).map_err(|_private| "invalid directory snapshot TOML")?;
        if !valid(directory)
            || file.directory_id != directory
            || file.issued < 0
            || file.issued >= file.expires
        {
            return Err("invalid directory or validity interval".into());
        }
        let mut bindings = BTreeMap::new();
        for grant in file.bindings {
            match (&grant.scope, &grant.cluster) {
                (Scope::Directory, None) => {}
                (Scope::Cluster, Some(name)) if valid(name) => {}
                _ => return Err("invalid directory binding scope".into()),
            }
            if !valid(&grant.group_id)
                || bindings
                    .insert(grant.group_id, (grant.cluster, grant.role))
                    .is_some()
            {
                return Err("invalid or duplicate directory group identifier".into());
            }
        }
        let mut snapshot = Self {
            issued: file.issued,
            expires: file.expires,
            accounts: BTreeMap::new(),
            certificates: BTreeMap::new(),
        };
        for member in file.members {
            let (index, key) = match (member.account, member.certificate_sha256) {
                (Some(name), None) if valid(&name) => (&mut snapshot.accounts, name),
                (None, Some(hash))
                    if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) =>
                {
                    (&mut snapshot.certificates, hash.to_ascii_lowercase())
                }
                _ => return Err("expected one OS account or leaf certificate SHA-256".into()),
            };
            let mut rights = Rights::default();
            for id in member.groups {
                let (cluster, level) = bindings.get(&id).ok_or("unbound directory group")?;
                if let Some(cluster) = cluster {
                    let entry = rights.clusters.entry(cluster.clone()).or_insert(*level);
                    *entry = (*entry).max(*level);
                } else {
                    rights.directory = rights.directory.max(Some(*level));
                }
            }
            if index.insert(key, rights).is_some() {
                return Err("duplicate directory principal".into());
            }
        }
        Ok(snapshot)
    }

    /// The strongest applicable grant at the instant of use. No cluster means directory only.
    #[must_use]
    pub fn role(&self, identity: Identity<'_>, cluster: &str, now: i64) -> Option<i32> {
        if !(self.issued..self.expires).contains(&now) {
            return None;
        }
        let rights = match identity {
            Identity::Account(name) => self.accounts.get(name),
            Identity::Certificate(hash) => self.certificates.get(hash),
        }?;
        rights
            .directory
            .max(rights.clusters.get(cluster).copied())
            .map(|level| level as i32)
    }
}

/// Supplied only by the caller proof on the trusted side of the connection.
#[derive(Debug, Clone, Copy)]
pub enum Identity<'a> {
    /// Exact peer account reported by the OS.
    Account(&'a str),
    /// Lowercase SHA-256 of the verified DER leaf.
    Certificate(&'a str),
}

/// The service manager sets these values outside the publisher's editable design.
pub static INSTALLED: LazyLock<Result<Option<Snapshot>, String>> = LazyLock::new(|| {
    let path = std::env::var_os("XMIP_DIRECTORY_SNAPSHOT");
    let id = std::env::var_os("XMIP_DIRECTORY_ID");
    match (path, id) {
        (None, None) => Ok(None),
        (Some(path), Some(id)) if std::path::Path::new(&path).is_absolute() => {
            let text =
                std::fs::read_to_string(path).map_err(|_io| "cannot read directory snapshot")?;
            Snapshot::parse(&text, id.to_str().ok_or("invalid directory ID")?).map(Some)
        }
        _ => Err("expected absolute XMIP_DIRECTORY_SNAPSHOT and XMIP_DIRECTORY_ID".into()),
    }
});

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"
directory_id = "issuer-1"
issued = 100
expires = 200
[[bindings]]
group_id = "g1"
scope = "Directory"
role = "Operator"
[[bindings]]
group_id = "g2"
scope = "Cluster"
cluster = "orders"
role = "Administrator"
[[members]]
account = "alice"
groups = ["g1", "g2"]
[[members]]
account = "bob"
groups = ["g2"]
"#;

    #[test]
    fn membership_is_scoped_and_expires_even_for_existing_callers() {
        let map = Snapshot::parse(FILE, "issuer-1").expect("valid");
        let role = |who, cluster, now| map.role(Identity::Account(who), cluster, now);
        assert_eq!(role("alice", "orders", 100), Some(3));
        assert_eq!(role("alice", "other", 199), Some(1));
        assert_eq!(role("alice", "", 101), Some(1));
        assert_eq!(role("bob", "other", 101), None);
        assert_eq!(role("bob", "", 101), None);
        assert_eq!(role("bob", "orders", 99), None);
        assert_eq!(role("alice", "orders", 200), None);
        assert_eq!(role("g2", "orders", 110), None);
        assert_eq!(
            map.role(Identity::Certificate("alice"), "orders", 110),
            None
        );
    }

    #[test]
    fn refuse_ambiguous_stale_or_misbound_membership() {
        assert!(Snapshot::parse(FILE, "another").is_err());
        for invalid in [
            FILE.replace("orders", "*"),
            FILE.replace("alice", "*"),
            FILE.replace("bob", "alice"),
            FILE.replace("g2", "g1"),
            FILE.replace("cluster =", "typo ="),
            FILE.replace("200", "100"),
            FILE.replace("Cluster", "Directory"),
        ] {
            assert!(Snapshot::parse(&invalid, "issuer-1").is_err());
        }
    }
}
