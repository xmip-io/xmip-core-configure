//! Where one host keeps its membership, as an administrator settles it: the
//! directory it belongs to, the snapshot and the checkpoint. The one file
//! `xmip-directory` reads for a receiver and `xmip-service --install` reads
//! for the node it registers (ADR-0009, amendment 2026-12-26).
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::distribution::{apply, correct, initialize, receipt};

/// The trusted directory's identifier, in a service's environment.
pub const ID_VARIABLE: &str = "XMIP_DIRECTORY_ID";
/// The snapshot's absolute path, in a service's environment.
pub const SNAPSHOT_VARIABLE: &str = "XMIP_DIRECTORY_SNAPSHOT";
/// The checkpoint's absolute path, in a service's environment.
pub const CHECKPOINT_VARIABLE: &str = "XMIP_DIRECTORY_CHECKPOINT";

/// One host's membership settings. An administrator alone writes them.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Host {
    pub directory_id: String,
    pub snapshot: PathBuf,
    pub checkpoint: PathBuf,
}

/// What an approved snapshot came to on this host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provisioned {
    /// The SHA-256 of the snapshot in place.
    pub digest: String,
    /// Whether it replaced another, or was the first.
    pub changed: bool,
}

impl Host {
    /// The settings at `file`.
    ///
    /// # Errors
    /// No absolute path of a regular file, or no host settings.
    pub fn read(file: &Path) -> Result<Self, String> {
        if !file.is_absolute() || !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err("expected an absolute, regular host settings file".into());
        }
        let text = fs::read_to_string(file).map_err(|_io| "cannot read host settings")?;
        toml::from_str(&text).map_err(|_parse| "invalid host settings".into())
    }

    /// What a service on this host is told in its environment.
    #[must_use]
    pub fn variables(&self) -> [(&'static str, String); 3] {
        [
            (ID_VARIABLE, self.directory_id.clone()),
            (SNAPSHOT_VARIABLE, self.snapshot.display().to_string()),
            (CHECKPOINT_VARIABLE, self.checkpoint.display().to_string()),
        ]
    }

    /// Whether this host holds its snapshot and its checkpoint, or neither.
    ///
    /// # Errors
    /// One without the other: a lost or restored file is an administrator's
    /// to recover, never a reason to start the record anew.
    pub fn provisioned(&self) -> Result<bool, String> {
        let there = |path: &Path| path.symlink_metadata().is_ok();
        match (there(&self.snapshot), there(&self.checkpoint)) {
            (true, true) => Ok(true),
            (false, false) => Ok(false),
            (true, false) => {
                Err("membership without its checkpoint, recover the checkpoint".into())
            }
            (false, true) => {
                Err("a checkpoint without its membership, recover the snapshot".into())
            }
        }
    }

    /// Put the snapshot at `approved` in place: the first one with a new
    /// checkpoint, a later one through the checkpoint there.
    ///
    /// # Errors
    /// What [`Self::provisioned`] refuses, a snapshot of another directory,
    /// outside its validity interval or older than the one in place.
    pub fn provision(&self, approved: &Path) -> Result<Provisioned, String> {
        let text = fs::read_to_string(approved).map_err(|_io| "cannot read approved membership")?;
        let id = &self.directory_id;
        if self.provisioned()? {
            let before = fs::read_to_string(&self.snapshot);
            let digest = apply(&self.snapshot, &self.checkpoint, id, &text)?;
            let changed = !before.is_ok_and(|held| held == text);
            return Ok(Provisioned { digest, changed });
        }
        let digest = receipt(&text, id)?;
        first(&self.snapshot, &text).map_err(|_io| "cannot write the first membership")?;
        if let Err(reason) = initialize(&self.snapshot, &self.checkpoint, id) {
            // Nothing was granted by it, and the next attempt starts clean.
            let _cleanup = fs::remove_file(&self.snapshot);
            return Err(reason);
        }
        Ok(Provisioned {
            digest,
            changed: true,
        })
    }

    /// Set the checkpoint's time back to this host's clock, which was ahead
    /// and is right now ([`correct`]): by how many seconds.
    ///
    /// # Errors
    /// What [`correct`] refuses.
    pub fn correct_clock(&self) -> Result<i64, String> {
        correct(&self.snapshot, &self.checkpoint, &self.directory_id)
    }
}

fn first(path: &Path, text: &str) -> std::io::Result<()> {
    let mut options = File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o640);
    }
    let mut output = options.open(path)?;
    output.write_all(text.as_bytes())?;
    output.sync_all()
}

#[cfg(test)]
mod tests {
    use super::super::checkpoint::Checkpoint;
    use super::*;

    const FIRST: &str = "directory_id = \"one\"\nissued = 1\nexpires = 4102444800\n\
                         bindings = []\nmembers = []\n";

    #[test]
    fn the_first_snapshot_starts_the_record_and_a_later_one_moves_it_forward() {
        let folder = file::temporary::Folder::new("host-membership");
        let state = file::temporary::Folder::new("host-checkpoint");
        let settings = folder.join("directory.toml");
        let host = Host {
            directory_id: "one".into(),
            snapshot: folder.join("members.toml"),
            checkpoint: state.join("membership.state"),
        };
        let quoted = |path: &Path| format!("'{}'", path.display());
        let written = format!(
            "directory_id = 'one'\nsnapshot = {}\ncheckpoint = {}\n",
            quoted(&host.snapshot),
            quoted(&host.checkpoint)
        );
        fs::write(&settings, written).expect("settings");
        assert_eq!(Host::read(&settings), Ok(host.clone()));
        assert_eq!(host.variables()[0], (ID_VARIABLE, "one".to_string()));

        let approved = folder.join("approved.toml");
        let provision = |text: &str| {
            fs::write(&approved, text).expect("approved");
            host.provision(&approved)
        };
        assert!(provision(&FIRST.replace("4102444800", "2")).is_err());
        assert_eq!(host.provisioned(), Ok(false), "a refusal leaves nothing");
        assert!(provision(FIRST).expect("first").changed);
        assert!(!provision(FIRST).expect("again").changed);
        let next = FIRST.replace("issued = 1", "issued = 2");
        assert!(provision(&next).expect("later").changed);
        assert!(provision(FIRST).is_err(), "older");
        assert_eq!(fs::read_to_string(&host.snapshot).expect("held"), next);

        // The clock was a day ahead when the record was last written.
        let ahead = xcore::Clock::unix_seconds(&xcore::SystemClock) + 86_400;
        let snapshot = super::super::Snapshot::parse(&next, "one").expect("snapshot");
        Checkpoint::lock(&host.snapshot, &host.checkpoint, "one")
            .and_then(|mut state| {
                state
                    .accept(&snapshot, &next, ahead)
                    .map_err(std::io::Error::other)
            })
            .expect("recorded");
        let refused = provision(&next).expect_err("locked out");
        assert!(refused.contains("--clock-corrected"), "{refused}");
        let corrected = host.correct_clock().expect("corrected");
        assert!((86_300..=86_400).contains(&corrected), "{corrected}");
        assert_eq!(host.correct_clock(), Ok(0));
        assert!(!provision(&next).expect("admitted again").changed);

        // Never a new record over a lost one.
        fs::remove_file(&host.checkpoint).expect("lost");
        assert!(provision(&next).is_err());
        assert!(!host.checkpoint.exists());
    }
}
