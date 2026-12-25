//! One administrator approval on the receiving host. No request selects the target.
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// A fixed file and its approved bytes, independent of the SSH input.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    /// Full cluster name.
    pub cluster: String,
    /// Existing file in a protected deployment folder.
    pub destination: PathBuf,
    /// Exact permitted transfer length.
    pub bytes: u64,
    /// Lowercase SHA-256 of the approved artifact.
    pub sha256: String,
}

impl Approval {
    /// Read the target's policy from a host-controlled path.
    ///
    /// # Errors
    /// Missing, ambiguous or incomplete approval.
    pub fn read(path: &Path) -> Result<Self, String> {
        let regular = |p: &Path| p.is_absolute() && p.symlink_metadata().is_ok_and(|m| m.is_file());
        if !regular(path) {
            return Err("expected an absolute, regular approval file".into());
        }
        let text = std::fs::read_to_string(path).map_err(|_io| "cannot read approval")?;
        let approval: Self = toml::from_str(&text).map_err(|_toml| "invalid approval")?;
        if approval.cluster.trim().is_empty()
            || approval.cluster == "*"
            || approval.bytes == 0
            || approval.sha256.len() != 64
            || !approval
                .sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || !regular(&approval.destination)
            || approval.destination.canonicalize().ok() == path.canonicalize().ok()
        {
            return Err("invalid publication target or digest".into());
        }
        Ok(approval)
    }
}
