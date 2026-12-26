//! One pre-provisioned, locked record per membership file. Never create it on read.
//! A torn record denies grants. The checksum detects damage, not malicious writes.
use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::path::Path;

use codec::digest::sha256;

use super::Snapshot;

const BODY: usize = 88;
const SIZE: usize = BODY + 32;

// Backup boundaries are an administrator decision. Reject a local sidecar
// even when a directory alias hides the shared location.
fn separate(snapshot: &Path, path: &Path) -> io::Result<()> {
    if !snapshot.is_absolute()
        || !path.is_absolute()
        || !snapshot.symlink_metadata()?.is_file()
        || path.file_name().is_none()
    {
        return Err(invalid());
    }
    let local = snapshot.parent().ok_or_else(invalid)?.canonicalize()?;
    let protected = path.parent().ok_or_else(invalid)?.canonicalize()?;
    if protected.starts_with(local) {
        return Err(invalid());
    }
    Ok(())
}

pub(super) struct Checkpoint {
    file: File,
    issued: i64,
    digest: [u8; 32],
    time: i64,
    corrections: u64,
    directory: [u8; 32],
}

fn invalid() -> io::Error {
    io::Error::other("invalid directory checkpoint")
}

/// A clock behind what this host recorded, and the act that corrects it.
pub(super) fn ahead(seconds: i64) -> String {
    format!(
        "this host's clock was ahead: it is {seconds} seconds behind the latest time recorded. \
         Make sure the clock is right, then run, as an administrator, \
         xmip-service --configuration <node.xmip> --membership <directory.toml> --clock-corrected"
    )
}

impl Checkpoint {
    pub(super) fn initialize(
        snapshot: &Path,
        path: &Path,
        id: &str,
        text: &str,
        issued: i64,
        now: i64,
    ) -> io::Result<()> {
        separate(snapshot, path)?;
        let file = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(path)?;
        file.lock()?;
        let mut state = Self {
            file,
            issued,
            digest: sha256(text.as_bytes()),
            time: now,
            corrections: 0,
            directory: sha256(id.as_bytes()),
        };
        state.save()?;
        file::synced::directory(path)
    }

    pub(super) fn lock(snapshot: &Path, path: &Path, id: &str) -> io::Result<Self> {
        separate(snapshot, path)?;
        if !path.symlink_metadata()?.is_file() {
            return Err(invalid());
        }
        let mut file = File::options().read(true).write(true).open(path)?;
        file.lock()?;
        let mut bytes = [0; SIZE];
        file.read_exact(&mut bytes)?;
        let directory = sha256(id.as_bytes());
        if file.metadata()?.len() != SIZE as u64
            || bytes[..32] != directory
            || bytes[BODY..] != sha256(&bytes[..BODY])
        {
            return Err(invalid());
        }
        Ok(Self {
            file,
            directory,
            issued: i64::from_le_bytes(bytes[32..40].try_into().map_err(|_size| invalid())?),
            digest: bytes[40..72].try_into().map_err(|_size| invalid())?,
            time: i64::from_le_bytes(bytes[72..80].try_into().map_err(|_size| invalid())?),
            corrections: u64::from_le_bytes(bytes[80..BODY].try_into().map_err(|_size| invalid())?),
        })
    }

    fn save(&mut self) -> io::Result<()> {
        let mut bytes = [0; SIZE];
        bytes[..32].copy_from_slice(&self.directory);
        bytes[32..40].copy_from_slice(&self.issued.to_le_bytes());
        bytes[40..72].copy_from_slice(&self.digest);
        bytes[72..80].copy_from_slice(&self.time.to_le_bytes());
        bytes[80..BODY].copy_from_slice(&self.corrections.to_le_bytes());
        let checksum = sha256(&bytes[..BODY]);
        bytes[BODY..].copy_from_slice(&checksum);
        self.file.rewind()?;
        self.file.write_all(&bytes)?;
        self.file.sync_all()
    }

    /// How many times an administrator corrected the time. A process that
    /// sees it change drops the time it kept itself, which came from the
    /// clock that was ahead.
    pub(super) const fn corrections(&self) -> u64 {
        self.corrections
    }

    /// An administrator's word that the clock is right now and was ahead
    /// before. The accepted snapshot and its order stay as they are. Answers
    /// how many seconds the record was ahead, 0 where there was nothing to
    /// correct.
    ///
    /// # Errors
    /// A clock before the accepted snapshot was issued is not right yet.
    pub(super) fn correct(&mut self, now: i64) -> Result<i64, String> {
        if now < self.issued {
            return Err(format!(
                "the clock is {} seconds before the membership in place was issued. \
                 Set the clock right first",
                self.issued.saturating_sub(now)
            ));
        }
        let seconds = self.time.saturating_sub(now);
        if seconds <= 0 {
            return Ok(0);
        }
        self.time = now;
        self.corrections = self.corrections.wrapping_add(1);
        self.save()
            .map_err(|_io| "cannot write the membership checkpoint")?;
        Ok(seconds)
    }

    // Reject a clock behind a previous process's observation. Record expiry
    // even on denial. A later host clock correction must never revive a grant
    // by itself: only an administrator's `correct` sets the time back.
    pub(super) fn accept(
        &mut self,
        snapshot: &Snapshot,
        text: &str,
        now: i64,
    ) -> Result<(), String> {
        if now < self.time {
            return Err(ahead(self.time.saturating_sub(now)));
        }
        let digest = sha256(text.as_bytes());
        if snapshot.issued > now
            || snapshot.issued < self.issued
            || (snapshot.issued == self.issued && digest != self.digest)
        {
            return Err("membership is stale or conflicts with the one accepted".into());
        }
        if self.issued != snapshot.issued || now != self.time {
            self.issued = snapshot.issued;
            self.digest = digest;
            self.time = now;
            self.save()
                .map_err(|_io| "cannot write the membership checkpoint")?;
        }
        if now >= snapshot.expires {
            return Err("membership has expired".into());
        }
        Ok(())
    }
}
