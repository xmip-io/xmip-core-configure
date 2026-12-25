//! One pre-provisioned, locked record per membership file. Never create it on read.
//! A torn record denies grants. The checksum detects damage, not malicious writes.
use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use codec::digest::sha256;

use super::Snapshot;

const SIZE: usize = 112;

pub(super) fn path(snapshot: &Path) -> PathBuf {
    let mut name = snapshot.as_os_str().to_owned();
    name.push(".state");
    PathBuf::from(name)
}

pub(super) struct Checkpoint {
    file: File,
    issued: i64,
    digest: [u8; 32],
    time: i64,
    directory: [u8; 32],
}

fn invalid() -> io::Error {
    io::Error::other("invalid or stale directory checkpoint")
}

impl Checkpoint {
    pub(super) fn initialize(
        snapshot: &Path,
        id: &str,
        text: &str,
        issued: i64,
        now: i64,
    ) -> io::Result<()> {
        let path = path(snapshot);
        let file = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)?;
        file.lock()?;
        let mut state = Self {
            file,
            issued,
            digest: sha256(text.as_bytes()),
            time: now,
            directory: sha256(id.as_bytes()),
        };
        state.save()?;
        file::synced::directory(&path)
    }

    pub(super) fn lock(snapshot: &Path, id: &str) -> io::Result<Self> {
        let path = path(snapshot);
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
            || bytes[80..] != sha256(&bytes[..80])
        {
            return Err(invalid());
        }
        Ok(Self {
            file,
            directory,
            issued: i64::from_le_bytes(bytes[32..40].try_into().map_err(|_size| invalid())?),
            digest: bytes[40..72].try_into().map_err(|_size| invalid())?,
            time: i64::from_le_bytes(bytes[72..80].try_into().map_err(|_size| invalid())?),
        })
    }

    fn save(&mut self) -> io::Result<()> {
        let mut bytes = [0; SIZE];
        bytes[..32].copy_from_slice(&self.directory);
        bytes[32..40].copy_from_slice(&self.issued.to_le_bytes());
        bytes[40..72].copy_from_slice(&self.digest);
        bytes[72..80].copy_from_slice(&self.time.to_le_bytes());
        let checksum = sha256(&bytes[..80]);
        bytes[80..].copy_from_slice(&checksum);
        self.file.rewind()?;
        self.file.write_all(&bytes)?;
        self.file.sync_all()
    }

    // Reject a clock behind a previous process's observation. Record expiry
    // even on denial. A later host clock correction must never revive a grant.
    pub(super) fn accept(&mut self, snapshot: &Snapshot, text: &str, now: i64) -> io::Result<()> {
        let digest = sha256(text.as_bytes());
        if now < self.time
            || snapshot.issued > now
            || snapshot.issued < self.issued
            || (snapshot.issued == self.issued && digest != self.digest)
        {
            return Err(invalid());
        }
        if self.issued != snapshot.issued || now != self.time {
            self.issued = snapshot.issued;
            self.digest = digest;
            self.time = now;
            self.save()?;
        }
        if now >= snapshot.expires {
            return Err(invalid());
        }
        Ok(())
    }
}
