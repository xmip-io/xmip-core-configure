//! Administrative installation over an authenticated channel. The receiver
//! supplies the directory and path. Neither comes from the incoming document.
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use codec::{digest::sha256, hex, random};
use xcore::{Clock, SystemClock};

use super::Snapshot;
use super::checkpoint::Checkpoint;

fn checked(text: &str, id: &str, now: i64) -> Result<Snapshot, String> {
    let candidate = Snapshot::parse(text, id)?;
    if !(candidate.issued..candidate.expires).contains(&now) {
        return Err("membership outside its validity interval".into());
    }
    Ok(candidate)
}

fn regular(path: &Path) -> Result<(), String> {
    if !path.is_absolute() || !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("expected an absolute, regular membership file".into());
    }
    Ok(())
}

/// Provision once, locally, from an administrator-approved file.
///
/// # Errors
/// A missing, invalid or expired baseline, or an existing checkpoint.
pub fn initialize(path: &Path, anchor: &Path, id: &str) -> Result<(), String> {
    regular(path)?;
    let text = fs::read_to_string(path).map_err(|_io| "cannot read membership")?;
    let now = SystemClock.unix_seconds();
    let snapshot = checked(&text, id, now)?;
    Checkpoint::initialize(path, anchor, id, &text, snapshot.issued, now)
        .map_err(|_io| "cannot initialize membership checkpoint or already initialized".into())
}

/// Validate the complete file before sending and identify the exact bytes for acknowledgement.
///
/// # Errors
/// A different directory, invalid membership or stale validity interval.
pub fn receipt(text: &str, id: &str) -> Result<String, String> {
    checked(text, id, SystemClock.unix_seconds())?;
    Ok(hex::encode(&sha256(text.as_bytes())))
}

/// Recheck the installed bytes against the independent checkpoint under lock.
/// Never initialize or replace either file during recovery.
///
/// # Errors
/// Missing, expired, corrupt, conflicting or rolled-back membership.
pub fn verify(path: &Path, anchor: &Path, id: &str) -> Result<String, String> {
    regular(path)?;
    let mut state =
        Checkpoint::lock(path, anchor, id).map_err(|_io| "cannot lock membership state")?;
    let text = fs::read_to_string(path).map_err(|_io| "cannot read membership")?;
    let snapshot = Snapshot::parse(&text, id)?;
    state.accept(&snapshot, &text, SystemClock.unix_seconds())?;
    Ok(hex::encode(&sha256(text.as_bytes())))
}

/// Set the recorded time back to this host's clock, which an administrator
/// says was ahead and is right now. Answers by how many seconds, 0 where the
/// record was not ahead. The installed snapshot and its order are kept.
///
/// # Errors
/// Damaged local state, or a clock before the snapshot in place was issued.
pub fn correct(path: &Path, anchor: &Path, id: &str) -> Result<i64, String> {
    regular(path)?;
    Checkpoint::lock(path, anchor, id)
        .map_err(|_io| "cannot lock membership state")?
        .correct(SystemClock.unix_seconds())
}

/// Validate and install a complete snapshot while readers and other publishers wait.
///
/// # Errors
/// Refuse rollback, conflicts, failed synchronization or damaged local state.
pub fn apply(path: &Path, anchor: &Path, id: &str, text: &str) -> Result<String, String> {
    regular(path)?;
    let mut state =
        Checkpoint::lock(path, anchor, id).map_err(|_io| "cannot lock membership state")?;
    let now = SystemClock.unix_seconds();
    let snapshot = checked(text, id, now)?;
    let previous = fs::read_to_string(path).map_err(|_io| "cannot read existing membership")?;
    let current = Snapshot::parse(&previous, id)?;
    if current.issued > snapshot.issued || (current.issued == snapshot.issued && previous != text) {
        return Err("membership is older or conflicts with installed version".into());
    }
    let digest = hex::encode(&sha256(text.as_bytes()));
    let mut advance = || state.accept(&snapshot, text, now);
    if previous == text {
        advance()?;
    } else {
        replace(path, text, advance)?;
    }
    file::synced::directory(path).map_err(|_io| "cannot confirm membership directory sync")?;
    Ok(digest)
}

fn replace(
    path: &Path,
    text: &str,
    advance: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let name = hex::encode(&random::array::<16>());
    let stage = path.with_file_name(format!(".membership-{name}"));
    let mut options = File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut output = options
        .open(&stage)
        .map_err(|_io| "cannot stage membership")?;
    let result = (|| {
        output
            .write_all(text.as_bytes())
            .map_err(|_io| "cannot write membership")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let old = path
                .metadata()
                .map_err(|_io| "cannot read membership permissions")?;
            let new = output
                .metadata()
                .map_err(|_io| "cannot inspect staged membership")?;
            if old.gid() != new.gid() || old.uid() != new.uid() || old.mode() & 0o027 != 0 {
                return Err("use a private directory with matching owner and group".into());
            }
            output
                .set_permissions(old.permissions())
                .map_err(|_io| "cannot set permissions")?;
        }
        output.sync_all().map_err(|_io| "cannot sync membership")?;
        drop(output);
        // If rename fails the old file cannot grant rights. Retry the identical update.
        advance()?;
        fs::rename(&stage, path).map_err(|_io| "cannot replace membership".to_string())
    })();
    if result.is_err() {
        let _cleanup = fs::remove_file(stage);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIRST: &str = r#"
directory_id = "one"
issued = 1
expires = 4102444800
bindings = []
members = []
"#;

    #[test]
    fn publication_retries_and_concurrent_writers_only_move_forward() {
        let folder = file::temporary::Folder::new("distribution");
        let protected = file::temporary::Folder::new("authority");
        let anchor = protected.join("anchor");
        let path = folder.join("membership.toml");
        fs::write(&path, FIRST).expect("baseline");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("private");
        }
        initialize(&path, &anchor, "one").expect("initialize");
        assert!(initialize(&path, &anchor, "one").is_err());
        let next = FIRST.replace("issued = 1", "issued = 2");
        let last = FIRST.replace("issued = 1", "issued = 3");
        std::thread::scope(|scope| {
            let _earlier = scope.spawn(|| apply(&path, &anchor, "one", &next));
            apply(&path, &anchor, "one", &last).expect("newest");
        });
        assert_eq!(apply(&path, &anchor, "one", &last), receipt(&last, "one"));
        assert!(apply(&path, &anchor, "one", &next).is_err());
        assert!(apply(&path, &anchor, "one", &format!("{last}\n")).is_err());
        assert!(apply(&path, &anchor, "one", &last.replace("one", "two")).is_err());
        assert!(apply(&path, &anchor, "one", &last.replace("4102444800", "100")).is_err());
        assert_eq!(fs::read_to_string(&path).expect("unchanged"), last);
    }
}
