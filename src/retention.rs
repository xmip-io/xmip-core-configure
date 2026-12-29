//! `[retention]`: how long a Storage node keeps what it keeps, and where it
//! goes then (ADR-0040, amendment 2026-12-28).
//!
//! Xmip retains, then archives, and never deletes: a record is kept at least
//! its window, and is then handed to the archive, which its owner keeps:
//!
//! ```toml
//! [retention]
//! audit = "1827d"                          # five years, two leap days
//! archive = "xmip-core-archive-file"       # the default
//! location = "archive"                     # <data>/archive by default
//! secret = "archive"                       # what the archive is presented
//! ```
//!
//! Without a window the audit is kept for as long as the node's Storage is,
//! and nothing is archived. A relative location is relative to the
//! configuration file, as every path of the document is. Which archives
//! there are is never this crate's: the program that starts a node links
//! them, and a node naming one it was not built with is refused as it
//! starts.
//!
//! An archive that asks who files into it is presented an identity as a Send
//! Location's far end is (ADR-0019 clause 3): `secret`, the name of the
//! archive's own, or `party`, a Party's `send` identities; one of the two.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use xcore::SecretName;
use xcore::settings::duration;

/// The archive where the configuration names none, by module name.
pub const DEFAULT_ARCHIVE: &str = "xmip-core-archive-file";

/// Where the archive is beneath the data directory, where none is said.
pub const DEFAULT_LOCATION: &str = "archive";

/// `[retention]`, as the document says it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetentionConfiguration {
    /// How long the audit is kept at least: a number and its unit, as every
    /// configured duration is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<String>,
    /// The archive it goes to then, by module name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<String>,
    /// Where that archive keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The secret the archive is presented, by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
    /// The Party whose `send` identities the archive is presented.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<String>,
}

/// What `[retention]` asks of a Storage node, every default taken and every
/// path resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retention {
    pub audit: Duration,
    pub archive: String,
    pub location: PathBuf,
    /// Whose identity the archive is presented; `None` where nothing is.
    pub presents: Option<ArchiveIdentity>,
}

/// Whose identity an archive is presented.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArchiveIdentity {
    /// The archive's own secret.
    Secret(SecretName),
    /// The `send` identities of the Party so named.
    Party(String),
}

impl RetentionConfiguration {
    /// Whether the document says nothing of retention.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }

    /// How long the audit is kept at least, where the table says. A text
    /// [`RetentionConfiguration::problems`] refuses says nothing, for no
    /// node starts on it.
    #[must_use]
    pub fn audit(&self) -> Option<Duration> {
        let text = self.audit.as_deref()?;
        duration(text).ok().filter(|window| !window.is_zero())
    }

    /// What this asks, with `data` the node's data directory and `base` the
    /// directory the configuration file is in; `None` without a window.
    #[must_use]
    pub fn resolve(&self, data: &Path, base: &Path) -> Option<Retention> {
        Some(Retention {
            audit: self.audit()?,
            archive: self.archive.as_deref().unwrap_or(DEFAULT_ARCHIVE).into(),
            location: self
                .location
                .as_ref()
                .map_or_else(|| data.join(DEFAULT_LOCATION), |at| base.join(at)),
            presents: self.presents(),
        })
    }

    /// Whose identity the archive is presented. A name
    /// [`RetentionConfiguration::problems`] refuses is nobody's, for no
    /// node starts on it.
    fn presents(&self) -> Option<ArchiveIdentity> {
        if let Some(party) = &self.party {
            return Some(ArchiveIdentity::Party(party.clone()));
        }
        let name = SecretName::new(self.secret.clone()?).ok()?;
        Some(ArchiveIdentity::Secret(name))
    }

    /// What is wrong with the table, one sentence each.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        match self.audit.as_deref().map(duration) {
            Some(Ok(window)) if window.is_zero() => {
                problems.push("[retention] audit is 0, and nothing would be kept".to_string());
            }
            Some(Err(why)) => problems.push(format!("[retention] audit: {why}")),
            None if !self.is_default() => problems.push(
                "[retention] names an archive and no window: say how long the audit is kept, \
                 as audit = \"1827d\""
                    .to_string(),
            ),
            Some(Ok(_)) | None => {}
        }
        if self.secret.is_some() && self.party.is_some() {
            problems.push(
                "[retention] names a secret and a party: an archive is presented one of the two"
                    .to_string(),
            );
        }
        if let Some(Err(why)) = self.secret.clone().map(SecretName::new) {
            problems.push(format!("[retention] secret: {why}"));
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> RetentionConfiguration {
        toml::from_str(text).expect("reads")
    }

    #[test]
    fn a_window_alone_archives_as_files_under_the_data_directory() {
        let said = read("audit = \"1827d\"\n");
        assert_eq!(said.problems(), [] as [String; 0]);
        let asked = said.resolve(Path::new("/opt/xmip/data"), Path::new("/etc/xmip"));
        let asked = asked.expect("a window");
        assert_eq!(asked.audit, Duration::from_hours(1827 * 24));
        assert_eq!(asked.archive, DEFAULT_ARCHIVE);
        assert_eq!(asked.location, Path::new("/opt/xmip/data/archive"));
    }

    #[test]
    fn a_named_place_is_read_relative_to_the_configuration() {
        let said = read("audit = \"90d\"\narchive = \"x\"\nlocation = \"kept\"\n");
        let asked = said.resolve(Path::new("/data"), Path::new("/etc/xmip"));
        let asked = asked.expect("a window");
        assert_eq!(asked.archive, "x");
        assert_eq!(asked.location, Path::new("/etc/xmip/kept"));
    }

    #[test]
    fn an_archive_is_presented_its_own_secret_or_a_party_and_never_both() {
        let presents = |said: &str| {
            let said = read(&format!("audit = \"90d\"\n{said}"));
            assert_eq!(said.problems(), [] as [String; 0]);
            let asked = said.resolve(Path::new("d"), Path::new("b"));
            asked.expect("a window").presents
        };
        assert_eq!(presents(""), None);
        let own = SecretName::new("archive").expect("a name");
        let asked = presents("secret = \"archive\"");
        assert_eq!(asked, Some(ArchiveIdentity::Secret(own)));
        let asked = presents("party = \"example\"");
        assert_eq!(asked, Some(ArchiveIdentity::Party("example".to_string())));
        for wrong in ["secret = \"a\"\nparty = \"b\"", "secret = \"\""] {
            let said = read(&format!("audit = \"90d\"\n{wrong}"));
            assert_eq!(said.problems().len(), 1, "{wrong}");
        }
    }

    #[test]
    fn no_window_archives_nothing_and_an_archive_without_one_is_refused() {
        let nothing = RetentionConfiguration::default();
        assert_eq!(nothing.problems(), [] as [String; 0]);
        assert_eq!(nothing.resolve(Path::new("d"), Path::new("b")), None);
        for wrong in ["location = \"kept\"", "audit = \"0d\"", "audit = \"soon\""] {
            assert_eq!(read(wrong).problems().len(), 1, "{wrong}");
            assert_eq!(read(wrong).audit(), None, "{wrong}");
        }
        assert!(toml::from_str::<RetentionConfiguration>("runtime = \"30d\"").is_err());
    }
}
