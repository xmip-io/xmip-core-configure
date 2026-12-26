//! Check the provisioned file on demand. No poll interval or stale-grant fallback.
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use super::checkpoint::{self, Checkpoint};
use super::host::{CHECKPOINT_VARIABLE, ID_VARIABLE, SNAPSHOT_VARIABLE};
use super::{Identity, Snapshot};

/// Trusted service settings are fixed at launch. Membership may change in place.
pub static INSTALLED: LazyLock<Result<Option<Directory>, String>> = LazyLock::new(|| {
    let path = std::env::var_os(SNAPSHOT_VARIABLE);
    let id = std::env::var_os(ID_VARIABLE);
    let anchor = std::env::var_os(CHECKPOINT_VARIABLE).map(PathBuf::from);
    match (path, id, anchor) {
        (None, None, None) => Ok(None),
        (Some(path), Some(id), Some(anchor))
            if anchor.is_absolute() && std::path::Path::new(&path).is_absolute() =>
        {
            let id = id.into_string().map_err(|_id| "invalid directory ID")?;
            Directory::open(path.into(), anchor, id).map(Some)
        }
        _ => Err("set directory ID, absolute snapshot and independent checkpoint paths".into()),
    }
});

/// Why the installed directory granted no one a role when last asked, in
/// words an operator can act on; `None` where it stands, or none is installed.
#[must_use]
pub fn withheld() -> Option<String> {
    let directory = INSTALLED.as_ref().ok()?.as_ref()?;
    directory.current.lock().ok()?.withheld.clone()
}

/// Only directory administrators may write this file or replace its parent.
pub struct Directory {
    path: PathBuf,
    anchor: PathBuf,
    id: String,
    current: Mutex<Current>,
}

impl std::fmt::Debug for Directory {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Directory").finish_non_exhaustive()
    }
}

struct Current {
    text: String,
    snapshot: Snapshot,
    clock: Option<(i64, Instant)>,
    /// The checkpoint's corrections this process has followed.
    corrections: u64,
    withheld: Option<String>,
}

impl Current {
    // A wall-clock correction must not extend or revive a grant. Keep the
    // original monotonic origin even across many reads within one second.
    fn time(&mut self, wall: i64, tick: Instant) -> i64 {
        if let Some((base, origin)) = self.clock {
            let elapsed = tick.saturating_duration_since(origin).as_secs();
            let floor = base.saturating_add(i64::try_from(elapsed).unwrap_or(i64::MAX));
            if wall <= floor {
                return floor;
            }
        }
        self.clock = Some((wall, tick));
        wall
    }

    // The time kept here came from the clock an administrator has since
    // corrected. Kept, it would be written back over the correction.
    fn follow(&mut self, corrections: u64) {
        if self.corrections != corrections {
            self.corrections = corrections;
            self.clock = None;
        }
    }

    fn refresh(&mut self, text: String, id: &str, wall: i64) -> Option<()> {
        if self.text == text {
            return Some(());
        }
        let next = Snapshot::parse(&text, id).ok()?;
        if next.issued <= self.snapshot.issued || next.issued > wall {
            return None;
        }
        self.text = text;
        self.snapshot = next;
        Some(())
    }
}

impl Directory {
    fn open(path: PathBuf, anchor: PathBuf, id: String) -> Result<Self, String> {
        let text =
            std::fs::read_to_string(&path).map_err(|_io| "cannot read directory snapshot")?;
        let snapshot = Snapshot::parse(&text, &id)?;
        let current = Mutex::new(Current {
            text,
            snapshot,
            clock: None,
            corrections: 0,
            withheld: None,
        });
        Ok(Self {
            path,
            anchor,
            id,
            current,
        })
    }

    /// Check the exact file contents even for replacements of identical length
    /// and timestamp. Serialize reads so a slower reader cannot revert a change.
    #[must_use]
    pub fn role(&self, identity: Identity<'_>, cluster: &str, wall: i64) -> Option<i32> {
        let mut current = self.current.lock().ok()?;
        let mut state = Checkpoint::lock(&self.path, &self.anchor, &self.id).ok()?;
        current.follow(state.corrections());
        current.withheld = None;
        let now = current.time(wall, Instant::now());
        let text = std::fs::read_to_string(&self.path).ok()?;
        current.refresh(text, &self.id, wall)?;
        if wall < current.snapshot.issued {
            return None;
        }
        if let Err(reason) = state.accept(&current.snapshot, &current.text, now) {
            let ahead = wall < now && wall < current.snapshot.expires;
            current.withheld = Some(if ahead {
                checkpoint::ahead(now.saturating_sub(wall))
            } else {
                reason
            });
            return None;
        }
        current.snapshot.role(identity, cluster, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const FIRST: &str = r#"
directory_id = "one"
issued = 100
expires = 200
[[bindings]]
group_id = "g"
scope = "Directory"
role = "Developer"
[[members]]
account = "alice"
groups = ["g"]
"#;

    #[test]
    fn rechecks_content_and_refuses_rollback_even_at_the_same_size() {
        let folder = file::temporary::Folder::new("membership");
        let protected = file::temporary::Folder::new("authority");
        let anchor = protected.join("anchor");
        let path = folder.join("directory.toml");
        let write = |text: &str| std::fs::write(&path, text).expect("write");
        write(FIRST);
        Checkpoint::initialize(&path, &anchor, "one", FIRST, 100, 100).expect("initialize");
        let directory = Directory::open(path.clone(), anchor, "one".into()).expect("open");
        let read = |now| directory.role(Identity::Account("alice"), "test", now);
        assert_eq!(read(150), Some(2));
        let next = FIRST
            .replace("100", "101")
            .replace("Developer", "Observer")
            .replace("role =", "role  =");
        assert_eq!(FIRST.len(), next.len());
        write(&next);
        assert_eq!(read(150), Some(0));
        write(FIRST);
        assert_eq!(read(150), None);
        write(&FIRST.replace("one", "two").replace("100", "102"));
        assert_eq!(read(150), None);
        write("bad");
        assert_eq!(read(150), None);
        std::fs::remove_file(&path).expect("remove test file");
        assert_eq!(read(150), None);
        write(&FIRST.replace("100", "103"));
        assert_eq!(read(150), Some(2));
        assert_eq!(read(200), None);
        assert_eq!(read(151), None);
    }

    #[test]
    fn clock_rollback_cannot_freeze_the_validity_window() {
        let mut current = Current {
            snapshot: Snapshot::parse(FIRST, "one").expect("parse"),
            text: FIRST.into(),
            clock: None,
            corrections: 0,
            withheld: None,
        };
        let start = Instant::now();
        assert_eq!(current.time(199, start), 199);
        assert_eq!(current.time(101, start + Duration::from_millis(700)), 199);
        assert_eq!(current.time(102, start + Duration::from_secs(1)), 200);
    }

    /// A running process and a fresh one, both refused after the clock was
    /// ahead past the expiry and corrected, until an administrator says so.
    #[test]
    fn a_clock_that_was_ahead_is_corrected_by_an_administrator_alone() {
        let folder = file::temporary::Folder::new("ahead");
        let protected = file::temporary::Folder::new("authority");
        let anchor = protected.join("anchor");
        let path = folder.join("directory.toml");
        std::fs::write(&path, FIRST).expect("write");
        Checkpoint::initialize(&path, &anchor, "one", FIRST, 100, 100).expect("initialize");
        let open = || Directory::open(path.clone(), anchor.clone(), "one".into()).expect("open");
        let alice = |at: &Directory, now| at.role(Identity::Account("alice"), "test", now);
        let said = |at: &Directory| at.current.lock().expect("held").withheld.clone();
        let running = open();
        assert_eq!(alice(&running, 150), Some(2));
        assert_eq!(alice(&running, 5000), None);
        assert_eq!(said(&running), Some("membership has expired".into()));
        for refused in [&running, &open()] {
            assert_eq!(alice(refused, 151), None);
            let words = said(refused).expect("why");
            assert!(words.contains("--clock-corrected"), "{words}");
        }

        let correct = |now| {
            let mut state = Checkpoint::lock(&path, &anchor, "one").expect("lock");
            state.correct(now)
        };
        assert!(correct(99).is_err(), "before the snapshot was issued");
        assert_eq!(alice(&open(), 151), None);
        assert!(correct(151).expect("corrected") >= 4849);
        assert_eq!(correct(151), Ok(0), "nothing left to correct");
        assert_eq!(alice(&running, 151), Some(2));
        assert_eq!(said(&running), None);
        assert_eq!(alice(&open(), 152), Some(2));

        // The snapshot's own order stands: a conflicting one is still refused.
        std::fs::write(&path, FIRST.replace("alice", "mallory")).expect("write");
        assert_eq!(alice(&open(), 153), None);
    }

    #[test]
    fn restart_does_not_restore_old_conflicting_or_expired_rights() {
        let folder = file::temporary::Folder::new("restart");
        let protected = file::temporary::Folder::new("authority");
        let anchor = protected.join("anchor");
        let path = folder.join("directory.toml");
        let read = |text: &str, now| {
            std::fs::write(&path, text).expect("write");
            Directory::open(path.clone(), anchor.clone(), "one".into())
                .expect("open")
                .role(Identity::Account("alice"), "test", now)
        };
        assert_eq!(read(FIRST, 150), None);
        Checkpoint::initialize(&path, &anchor, "one", FIRST, 100, 100).expect("initialize");
        let revoked = FIRST.replace("100", "101").replace("alice", "other");
        assert_eq!(read(FIRST, 150), Some(2));
        assert_eq!(read(&revoked, 151), None);
        assert_eq!(read(FIRST, 152), None);
        assert_eq!(read(&FIRST.replace("100", "101"), 152), None);
        let fresh = FIRST.replace("100", "102");
        assert_eq!(read(&fresh, 153), Some(2));
        assert_eq!(read(&fresh, 152), None);
        assert_eq!(read(&fresh, 200), None);
        assert_eq!(read(&fresh, 154), None);
        let state = &anchor;
        std::fs::write(state, b"damaged").expect("damage");
        assert_eq!(read(&fresh.replace("200", "300"), 205), None);
    }
}
