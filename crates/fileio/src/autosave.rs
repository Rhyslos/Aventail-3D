//! Backup copies saved in the background, and finding them again after a
//! crash ([decision 0036](../../../docs/decisions/0036-autosave.md)).
//!
//! Every running copy of the app has its own *session* folder inside the
//! autosave folder, holding:
//! - `lock`: a file the app keeps locked while it runs. The system lets go
//!   of the lock when the app ends in any way, crash included, so a
//!   session folder whose lock can be taken belongs to an app that is no
//!   longer running;
//! - `project.txt`: the project the session had open, if it was saved
//!   somewhere (so recovery can say which project it is);
//! - `about.txt`: the project's name as its tab showed it and how many
//!   objects the newest copy holds, so that several questions after one
//!   crash can be told apart;
//! - `copy-N.avtl`: the backup copies, ordinary project files, the
//!   highest number the newest. Only the newest few are kept;
//! - `emergency.txt`: written only when the app crashed, naming the copy
//!   it saved as it went down (the *emergency copy*), so the next start can
//!   say so;
//! - `saving.txt`: the number of the newest copy there was when the
//!   project was last being saved. Copies after it hold work that save
//!   doesn't, however long the save took.
//!
//! Copies the person discards aren't deleted at once: their folder is moved
//! into `discarded` there and kept for a week ([`put_away`]).
//!
//! When the app closes normally it deletes its session folder: whatever
//! was unsaved was either saved or deliberately thrown away. A folder
//! left behind with copies in it means the app didn't close normally.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The name of the file a running session keeps locked.
const LOCK: &str = "lock";
/// The file naming the session's project.
const PROJECT: &str = "project.txt";
/// The file saying what the session held ([`About`]).
const ABOUT: &str = "about.txt";
/// The most of [`ABOUT`] that is read, and the longest name taken from it.
const ABOUT_BYTES: u64 = 4_096;
const ABOUT_NAME: usize = 120;
/// The note of the newest copy there was when a save of the project began
/// ([`note_saving`]).
const SAVING: &str = "saving.txt";
/// The start of a backup copy's file name.
const COPY_PREFIX: &str = "copy-";
/// A backup copy's file extension.
const COPY_EXTENSION: &str = "avtl";
/// A note left in a leftover session while one of its copies is being
/// restored, naming the copy. Still there at the next start, it means
/// restoring that copy closed the app, so it isn't offered again
/// ([decision 0045](../../../docs/decisions/0045-limits-for-files.md)).
const RESTORING: &str = "restoring.txt";
/// The note naming the emergency copy: the one written as the app
/// crashed ([`write_emergency_in`]).
const EMERGENCY: &str = "emergency.txt";
/// How long a session folder may lack its lock file before it counts as
/// left behind: a new app could be between making the folder and locking
/// it.
const STARTING: std::time::Duration = std::time::Duration::from_secs(60);

/// This running app's session: its folder, kept locked while it runs.
#[derive(Debug)]
pub struct Session {
    folder: PathBuf,
    /// Held open (and locked) for as long as the session lives.
    _lock: File,
}

/// One backup copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// Its file.
    pub path: PathBuf,
    /// When it was saved.
    pub saved: SystemTime,
    /// Whether it is the emergency copy, saved as the app crashed
    /// ([`write_emergency_in`]) rather than on the usual timer.
    pub emergency: bool,
}

/// What a session held, noted beside its newest copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    /// The project's name as its tab showed it ("Untitled 2").
    pub name: String,
    /// How many objects it had.
    pub objects: usize,
}

/// A session left behind by an app that didn't close normally, with its
/// backup copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    /// Its folder.
    pub folder: PathBuf,
    /// The project it had open, if that had been saved somewhere.
    pub project: Option<PathBuf>,
    /// What it held, if that was noted (older apps didn't).
    pub about: Option<About>,
    /// Its copies, newest first.
    pub copies: Vec<Copy>,
    /// Whether a copy was left out because restoring it closed the app.
    pub left_out: bool,
    /// Whether its newest copy was made after the last save of the
    /// project began, so it can hold work that save doesn't.
    pub made_while_saving: bool,
}

/// Notes in a session's `folder` that the project is about to be saved:
/// the copies there are now hold nothing that save won't, and any made
/// from here on may, even one finished before the save is (the review of
/// December 2026: a heavy save takes seconds, and such a copy looked older
/// than the save, so what was made meanwhile was thrown away unasked after
/// a crash).
pub fn note_saving(folder: &Path) -> io::Result<()> {
    let newest = copy_numbers(folder)?.last().copied().unwrap_or(0);
    crate::project::safe_write(&folder.join(SAVING), newest.to_string().as_bytes())
}

/// Notes that `copy` (in a leftover session) is about to be restored.
pub fn mark_restoring(copy: &Path) -> io::Result<()> {
    let (Some(folder), Some(name)) = (copy.parent(), copy.file_name()) else {
        return Ok(());
    };
    crate::project::safe_write(&folder.join(RESTORING), name.to_string_lossy().as_bytes())
}

/// Removes the note [`mark_restoring`] left in `folder`: the restore
/// finished, one way or the other.
pub fn clear_restoring(folder: &Path) {
    let _ = std::fs::remove_file(folder.join(RESTORING));
}

/// Makes a folder only its owner can read (on Linux and macOS: backup
/// copies hold the user's work). Elsewhere the folder's own rights apply.
fn private(folder: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    let _ = folder;
    Ok(())
}

impl Session {
    /// Starts a session in a new folder inside `root` (made if needed).
    pub fn start(root: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(root)?;
        private(root)?;
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        // The process number keeps two apps started in the same
        // millisecond apart; a counter, two sessions in one process.
        let pid = std::process::id();
        let mut n = 0u32;
        let folder = loop {
            let candidate = root.join(format!("session-{stamp}-{pid}-{n}"));
            match std::fs::create_dir(&candidate) {
                Ok(()) => {
                    private(&candidate)?;
                    break candidate;
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
                Err(e) => return Err(e),
            }
        };
        let lock = File::create(folder.join(LOCK))?;
        lock.try_lock().map_err(io::Error::other)?;
        Ok(Self {
            folder,
            _lock: lock,
        })
    }

    /// The session's folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Notes which project the session has open (`None` for one never
    /// saved).
    pub fn set_project(&self, project: Option<&Path>) -> io::Result<()> {
        let text = project.map_or_else(String::new, |p| p.to_string_lossy().into_owned());
        std::fs::write(self.folder.join(PROJECT), text)
    }

    /// Writes `bytes` (a project file) as the newest backup copy, then
    /// deletes all but the newest `keep` copies (at least one is kept).
    /// Returns the new copy's file.
    pub fn write(&self, bytes: &[u8], keep: usize) -> io::Result<PathBuf> {
        write_copy_in(&self.folder, bytes, keep)
    }

    /// Makes `copy` (from a leftover session) this session's newest
    /// backup, so restored work is safe from a second crash straight away.
    /// It keeps the time it was first saved, so a later recovery still
    /// says how old the work is.
    pub fn adopt(&self, copy: &Path, keep: usize) -> io::Result<PathBuf> {
        let bytes = std::fs::read(copy)?;
        let adopted = self.write(&bytes, keep)?;
        if let Ok(saved) = std::fs::metadata(copy).and_then(|m| m.modified()) {
            File::options()
                .write(true)
                .open(&adopted)
                .and_then(|f| f.set_modified(saved))?;
        }
        Ok(adopted)
    }

    /// Ends the session normally: its folder and copies are deleted.
    pub fn end(self) -> io::Result<()> {
        let Self { folder, _lock } = self;
        drop(_lock);
        std::fs::remove_dir_all(folder)
    }
}

/// Writes `bytes` as the next copy in a session's `folder` and deletes
/// the oldest beyond `keep` ([`Session::write`], for writing from another
/// thread, which only needs the folder).
pub fn write_copy_in(folder: &Path, bytes: &[u8], keep: usize) -> io::Result<PathBuf> {
    let numbers = copy_numbers(folder)?;
    let next = numbers.last().map_or(1, |n| n.saturating_add(1));
    let path = folder.join(format!("{COPY_PREFIX}{next}.{COPY_EXTENSION}"));
    // Written beside it first, so a copy is never half-written.
    crate::project::safe_write(&path, bytes)?;
    let keep = keep.max(1);
    let mut all = numbers;
    all.push(next);
    if all.len() > keep {
        for old in &all[..all.len() - keep] {
            let _ =
                std::fs::remove_file(folder.join(format!("{COPY_PREFIX}{old}.{COPY_EXTENSION}")));
        }
    }
    Ok(path)
}

/// Writes `bytes` as an *emergency copy* in a session's `folder`: the
/// work as it was when the app crashed. It is the newest copy, no older
/// copy is deleted to make room (this is no time to throw anything away),
/// and a note names it so recovery can tell it apart. Called from the
/// app's panic hook, so it only touches files.
pub fn write_emergency_in(folder: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let path = write_copy_in(folder, bytes, usize::MAX)?;
    if let Some(name) = path.file_name() {
        crate::project::safe_write(&folder.join(EMERGENCY), name.to_string_lossy().as_bytes())?;
    }
    Ok(path)
}

/// The numbers of the copies in `folder`, lowest first.
fn copy_numbers(folder: &Path) -> io::Result<Vec<u64>> {
    let mut numbers: Vec<u64> = std::fs::read_dir(folder)?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let number = name
                .strip_prefix(COPY_PREFIX)?
                .strip_suffix(&format!(".{COPY_EXTENSION}"))?;
            number.parse().ok()
        })
        .collect();
    numbers.sort_unstable();
    Ok(numbers)
}

/// The sessions in `root` whose apps are no longer running, with their
/// copies. Sessions that ended without a copy (nothing to recover) are
/// tidied away; sessions still running are left alone.
pub fn leftovers(root: &Path) -> Vec<Leftover> {
    leftovers_at(root, SystemTime::now())
}

/// [`leftovers`], as at time `now` (for telling how old a folder is).
fn leftovers_at(root: &Path, now: SystemTime) -> Vec<Leftover> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let folder = entry.path();
        if !folder.is_dir() || !entry.file_name().to_string_lossy().starts_with("session-") {
            continue;
        }
        // Still running: its app holds the lock.
        let lock = File::options().write(true).open(folder.join(LOCK));
        if let Ok(lock) = &lock
            && lock.try_lock().is_err()
        {
            continue;
        }
        // Just made, not locked yet: an app starting at this moment.
        let young = || {
            std::fs::metadata(&folder)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| now.duration_since(t).ok())
                .is_some_and(|age| age < STARTING)
        };
        if lock.is_err() && young() {
            continue;
        }
        drop(lock);
        let numbers = copy_numbers(&folder).unwrap_or_default();
        if numbers.is_empty() {
            let _ = std::fs::remove_dir_all(&folder);
            continue;
        }
        // A copy whose restore closed the app isn't offered again.
        let crashed = std::fs::read_to_string(folder.join(RESTORING))
            .ok()
            .map(|name| folder.join(name.trim()));
        let emergency = std::fs::read_to_string(folder.join(EMERGENCY))
            .ok()
            .map(|name| folder.join(name.trim()));
        let copies: Vec<Copy> = numbers
            .iter()
            .rev()
            .filter_map(|n| {
                let path = folder.join(format!("{COPY_PREFIX}{n}.{COPY_EXTENSION}"));
                let saved = std::fs::metadata(&path).ok()?.modified().ok()?;
                let emergency = emergency.as_ref() == Some(&path);
                Some(Copy {
                    path,
                    saved,
                    emergency,
                })
            })
            .filter(|c| crashed.as_ref() != Some(&c.path))
            .collect();
        if copies.is_empty() {
            // Nothing safe to offer; the files stay, untouched.
            continue;
        }
        let project = std::fs::read_to_string(folder.join(PROJECT))
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .map(PathBuf::from);
        let at_last_save: Option<u64> = std::fs::read_to_string(folder.join(SAVING))
            .ok()
            .and_then(|text| text.trim().parse().ok());
        let newest = numbers.last().copied().unwrap_or(0);
        found.push(Leftover {
            made_while_saving: at_last_save.is_some_and(|then| newest > then),
            about: read_about(&folder),
            folder,
            project,
            copies,
            left_out: crashed.is_some(),
        });
    }
    // Newest first, by their newest copy.
    found.sort_by_key(|l| std::cmp::Reverse(l.copies.first().map(|c| c.saved)));
    found
}

/// Notes in a session's `folder` what its newest copy holds.
pub fn note_about(folder: &Path, about: &About) -> io::Result<()> {
    let name: String = about
        .name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(ABOUT_NAME)
        .collect();
    let text = format!("{name}\n{}\n", about.objects);
    crate::project::safe_write(&folder.join(ABOUT), text.as_bytes())
}

/// What a session's `folder` says it held: nothing if it says nothing, or
/// nothing that can be read.
fn read_about(folder: &Path) -> Option<About> {
    use std::io::Read;
    let mut text = String::new();
    File::open(folder.join(ABOUT))
        .ok()?
        .take(ABOUT_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    let mut lines = text.lines();
    let name: String = lines
        .next()?
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(ABOUT_NAME)
        .collect();
    let objects = lines.next()?.trim().parse().ok()?;
    (!name.is_empty()).then_some(About { name, objects })
}

/// Whether a leftover holds nothing that its project doesn't: the project
/// was saved at or after its newest copy (and that copy isn't an
/// emergency copy, made as the app crashed, nor one made while the save
/// was still going on, [`note_saving`]). Such a leftover needs no
/// question: the app was closed without quitting (shut down, killed)
/// after the work was saved.
pub fn saved_since(leftover: &Leftover) -> bool {
    let Some(newest) = leftover.copies.first() else {
        return true;
    };
    if newest.emergency || leftover.made_while_saving {
        return false;
    }
    leftover
        .project
        .as_ref()
        .and_then(|p| std::fs::metadata(p).ok()?.modified().ok())
        .is_some_and(|saved| saved >= newest.saved)
}

/// The folder in the autosave folder where copies that were discarded are
/// kept for a while ([`put_away`]).
const PUT_AWAY: &str = "discarded";
/// How long they are kept: a week.
pub const KEPT_FOR: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 60 * 60);
/// The note in each saying when it was put away, in seconds since 1970.
const PUT_AWAY_AT: &str = "discarded.txt";

/// Puts a leftover session's copies away, where they are kept for
/// [`KEPT_FOR`]: a person who has just lost work can press the wrong
/// button. Gives the folder they are in now. They are ordinary project
/// files, to be opened like any other.
pub fn put_away(leftover: &Leftover) -> io::Result<PathBuf> {
    put_away_at(leftover, SystemTime::now())
}

fn put_away_at(leftover: &Leftover, now: SystemTime) -> io::Result<PathBuf> {
    let nowhere = || io::Error::from(io::ErrorKind::NotFound);
    let root = leftover.folder.parent().ok_or_else(nowhere)?;
    let name = leftover.folder.file_name().ok_or_else(nowhere)?;
    let away = root.join(PUT_AWAY);
    std::fs::create_dir_all(&away)?;
    let to = away.join(name);
    let seconds = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // Said before it is moved: what lies there always has its time.
    crate::project::safe_write(
        &leftover.folder.join(PUT_AWAY_AT),
        seconds.to_string().as_bytes(),
    )?;
    std::fs::rename(&leftover.folder, &to)?;
    Ok(to)
}

/// Deletes what was put away in `root` ([`put_away`]) longer than
/// [`KEPT_FOR`] ago.
pub fn tidy_put_away(root: &Path) {
    tidy_put_away_at(root, SystemTime::now());
}

fn tidy_put_away_at(root: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(root.join(PUT_AWAY)) else {
        return;
    };
    for folder in entries.filter_map(Result::ok).map(|e| e.path()) {
        // Only folders put there by the app, which say when: anything else
        // is somebody's own.
        let at = std::fs::read_to_string(folder.join(PUT_AWAY_AT))
            .ok()
            .and_then(|text| text.trim().parse::<u64>().ok())
            .and_then(|s| SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(s)));
        let old = at.and_then(|at| now.duration_since(at).ok());
        if old.is_some_and(|age| age > KEPT_FOR) {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// Deletes a leftover session and its copies, once they were restored and
/// are safe elsewhere.
pub fn discard(leftover: &Leftover) -> io::Result<()> {
    std::fs::remove_dir_all(&leftover.folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty folder for one test.
    fn root(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("autosave-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn copies_are_numbered_and_only_the_newest_are_kept() {
        let root = root("keep");
        let session = Session::start(&root).unwrap();
        for i in 0..7u8 {
            session.write(&[i], 3).unwrap();
        }
        assert_eq!(copy_numbers(session.folder()).unwrap(), vec![5, 6, 7]);
        assert_eq!(
            std::fs::read(session.folder().join("copy-7.avtl")).unwrap(),
            vec![6]
        );
        // Keeping none still keeps one.
        session.write(&[9], 0).unwrap();
        assert_eq!(copy_numbers(session.folder()).unwrap(), vec![8]);
        let folder = session.folder().to_path_buf();
        session.end().unwrap();
        assert!(!folder.exists(), "a normal end tidies up");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_running_session_is_not_a_leftover_but_a_dead_one_is() {
        let root = root("dead");
        let running = Session::start(&root).unwrap();
        running.write(b"one", 5).unwrap();
        running
            .set_project(Some(Path::new("/work/crate.avtl")))
            .unwrap();
        assert!(leftovers(&root).is_empty(), "still running");
        // A crash: the lock goes away but the folder stays.
        let folder = running.folder().to_path_buf();
        drop(running);
        let found = leftovers(&root);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].folder, folder);
        assert_eq!(found[0].project, Some(PathBuf::from("/work/crate.avtl")));
        assert_eq!(found[0].copies.len(), 1);
        // Discarding deletes it.
        discard(&found[0]).unwrap();
        assert!(leftovers(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_is_put_away_is_kept_for_a_week() {
        let root = root("away");
        let session = Session::start(&root).unwrap();
        session.write(b"work", 5).unwrap();
        drop(session);
        let found = leftovers(&root);
        let now = SystemTime::now();
        let away = put_away_at(&found[0], now).unwrap();
        assert!(!found[0].folder.exists());
        assert_eq!(std::fs::read(away.join("copy-1.avtl")).unwrap(), b"work");
        assert!(leftovers(&root).is_empty(), "not asked about again");
        // Something of somebody's own beside it is never touched, nor is a
        // folder whose note can't be read.
        let own = root.join(PUT_AWAY).join("mine");
        std::fs::create_dir_all(&own).unwrap();
        for note in ["", "soon", "-1", "99999999999999999999999"] {
            std::fs::write(own.join(PUT_AWAY_AT), note).unwrap();
            tidy_put_away_at(&root, now + KEPT_FOR * 9);
            assert!(own.exists(), "{note:?}");
        }
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let again = put_away_at(
            &Leftover {
                folder: root.join("session-none"),
                ..found[0].clone()
            },
            now,
        );
        assert!(again.is_err(), "nothing there: an error, no crash");
        let _ = std::fs::create_dir_all(&away);
        std::fs::write(away.join("copy-1.avtl"), b"work").unwrap();
        std::fs::write(away.join(PUT_AWAY_AT), seconds(now)).unwrap();
        tidy_put_away_at(&root, now + day * 6);
        assert!(away.exists(), "six days");
        tidy_put_away_at(&root, now + day * 8);
        assert!(!away.exists(), "eight days");
        // No such folder, a clock set back: nothing happens.
        tidy_put_away_at(&root.join("missing"), now);
        tidy_put_away_at(&root, SystemTime::UNIX_EPOCH);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn seconds(at: SystemTime) -> String {
        let since = at.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        since.as_secs().to_string()
    }

    #[test]
    fn a_leftover_says_what_it_held_and_a_damaged_note_says_nothing() {
        let root = root("about");
        let session = Session::start(&root).unwrap();
        session.write(b"a", 5).unwrap();
        let folder = session.folder().to_path_buf();
        drop(session);
        assert_eq!(leftovers(&root)[0].about, None, "an older app's folder");
        let about = About {
            name: "Untitled\n2".into(),
            objects: 3,
        };
        note_about(&folder, &about).unwrap();
        let read = leftovers(&root)[0].about.clone().unwrap();
        assert_eq!((read.name.as_str(), read.objects), ("Untitled 2", 3));
        // Anything else in the file is passed over, never a panic.
        for bytes in [
            &b""[..],
            b"\n",
            b"name only",
            b"name\nmany",
            b"name\n-1",
            b"\xff\xfe\x00",
            &[b'x'; 100_000],
            b"  \n4",
        ] {
            std::fs::write(folder.join(ABOUT), bytes).unwrap();
            assert_eq!(leftovers(&root)[0].about, None, "{bytes:?}");
        }
        let long = format!("{}\n7\n", "å".repeat(500));
        std::fs::write(folder.join(ABOUT), long).unwrap();
        let read = leftovers(&root)[0].about.clone().unwrap();
        assert_eq!((read.name.chars().count(), read.objects), (ABOUT_NAME, 7));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn leftovers_list_copies_newest_first_and_untitled_has_no_project() {
        let root = root("order");
        let session = Session::start(&root).unwrap();
        session.write(b"a", 5).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        session.write(b"b", 5).unwrap();
        session.set_project(None).unwrap();
        drop(session);
        let found = leftovers(&root);
        assert_eq!(found[0].project, None);
        let copies = &found[0].copies;
        assert_eq!(std::fs::read(&copies[0].path).unwrap(), b"b");
        assert!(copies[0].saved >= copies[1].saved);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn empty_dead_sessions_are_tidied_and_strangers_ignored() {
        let root = root("tidy");
        let empty = Session::start(&root).unwrap();
        let folder = empty.folder().to_path_buf();
        drop(empty);
        std::fs::write(root.join("notes.txt"), "not a session").unwrap();
        std::fs::create_dir_all(root.join("something-else")).unwrap();
        assert!(leftovers(&root).is_empty());
        assert!(!folder.exists(), "nothing to recover: removed");
        assert!(root.join("notes.txt").exists() && root.join("something-else").exists());
        // A missing root has no leftovers.
        assert!(leftovers(&root.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn restored_copies_are_adopted_and_two_sessions_stay_apart() {
        let root = root("adopt");
        let old = Session::start(&root).unwrap();
        let copy = old.write(b"work", 5).unwrap();
        drop(old);
        let found = leftovers(&root);
        let new = Session::start(&root).unwrap();
        let other = Session::start(&root).unwrap();
        assert_ne!(new.folder(), other.folder());
        let old_time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        File::options()
            .write(true)
            .open(&copy)
            .unwrap()
            .set_modified(old_time)
            .unwrap();
        let adopted = new.adopt(&copy, 5).unwrap();
        assert_eq!(std::fs::read(&adopted).unwrap(), b"work");
        let adopted_time = std::fs::metadata(&adopted).unwrap().modified().unwrap();
        assert_eq!(adopted_time, old_time, "keeps when it was first saved");
        discard(&found[0]).unwrap();
        assert!(
            leftovers(&root).is_empty(),
            "the two live sessions aren't leftovers"
        );
        new.end().unwrap();
        other.end().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_copy_whose_restore_closed_the_app_is_not_offered_again() {
        let root = root("restoring");
        let old = Session::start(&root).unwrap();
        old.write(b"older", 5).unwrap();
        let newest = old.write(b"newest", 5).unwrap();
        drop(old);
        // The restore starts, then the app closes before it finishes.
        mark_restoring(&newest).unwrap();
        let found = leftovers(&root);
        assert_eq!(found.len(), 1);
        assert!(found[0].left_out);
        assert_eq!(found[0].copies.len(), 1, "only the older copy");
        assert_ne!(found[0].copies[0].path, newest);
        assert!(newest.exists(), "the file itself is kept");
        // A restore that finished (either way) clears the note.
        clear_restoring(&found[0].folder);
        let again = leftovers(&root);
        assert_eq!((again[0].copies.len(), again[0].left_out), (2, false));
        // With the only copy left out, there is nothing to offer.
        let lone = root.join("lone");
        let only = Session::start(&lone).unwrap();
        let copy = only.write(b"only", 5).unwrap();
        drop(only);
        mark_restoring(&copy).unwrap();
        assert!(leftovers(&lone).is_empty());
        assert!(copy.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_session_folder_just_made_by_a_starting_app_is_left_alone() {
        let root = root("starting");
        std::fs::create_dir_all(root.join("session-1-2-0")).unwrap();
        std::fs::write(root.join("session-1-2-0").join("copy-1.avtl"), b"x").unwrap();
        assert!(leftovers(&root).is_empty(), "no lock yet, but just made");
        // An hour later it was clearly left behind.
        let hour_later = SystemTime::now() + std::time::Duration::from_secs(3600);
        assert_eq!(leftovers_at(&root, hour_later).len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_emergency_copy_is_the_newest_keeps_the_rest_and_is_named() {
        let root = root("emergency");
        let session = Session::start(&root).unwrap();
        for i in 0..3u8 {
            session.write(&[i], 3).unwrap();
        }
        // The crash: the emergency copy goes on top, nothing is deleted.
        let copy = write_emergency_in(session.folder(), b"crash").unwrap();
        assert_eq!(copy_numbers(session.folder()).unwrap(), vec![1, 2, 3, 4]);
        drop(session);
        let found = leftovers(&root);
        assert_eq!(found.len(), 1);
        let copies = &found[0].copies;
        assert_eq!(copies[0].path, copy);
        assert!(copies[0].emergency, "the newest is the emergency copy");
        assert!(copies[1..].iter().all(|c| !c.emergency));
        assert_eq!(std::fs::read(&copies[0].path).unwrap(), b"crash");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ordinary_copies_are_not_emergency_ones_and_a_stale_note_is_harmless() {
        let root = root("not-emergency");
        let session = Session::start(&root).unwrap();
        session.write(b"a", 5).unwrap();
        // A note naming a copy that is gone (kept copies moved on).
        std::fs::write(session.folder().join(EMERGENCY), "copy-99.avtl").unwrap();
        drop(session);
        let found = leftovers(&root);
        assert_eq!(found[0].copies.len(), 1);
        assert!(!found[0].copies[0].emergency);
        // No folder to write in: an error, not a crash.
        assert!(write_emergency_in(&root.join("missing"), b"x").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn backup_folders_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = root("private");
        let session = Session::start(&root).unwrap();
        for folder in [root.as_path(), session.folder()] {
            let mode = std::fs::metadata(folder).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", folder.display());
        }
        session.end().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_leftover_saved_since_its_last_copy_holds_nothing_new() {
        let root = root("saved-since");
        let project = root.join("crate.avtl");
        let session = Session::start(&root).unwrap();
        session.write(b"a", 5).unwrap();
        session.set_project(Some(&project)).unwrap();
        drop(session);
        // The project not there (moved, or never saved): ask.
        assert!(!saved_since(&leftovers(&root)[0]));
        // Saved after the copy: nothing to recover.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&project, b"saved").unwrap();
        assert!(saved_since(&leftovers(&root)[0]));
        // A copy after the save holds unsaved work.
        let folder = leftovers(&root)[0].folder.clone();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_copy_in(&folder, b"b", 5).unwrap();
        assert!(!saved_since(&leftovers(&root)[0]));
        // An emergency copy always does.
        std::fs::write(&project, b"saved again").unwrap();
        write_emergency_in(&folder, b"c").unwrap();
        assert!(!saved_since(&leftovers(&root)[0]));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_copy_made_while_the_project_was_saving_is_asked_about() {
        let root = root("saving");
        let project = root.join("crate.avtl");
        let session = Session::start(&root).unwrap();
        session.set_project(Some(&project)).unwrap();
        let folder = session.folder().to_path_buf();
        let pause = || std::thread::sleep(std::time::Duration::from_millis(20));
        session.write(b"before", 5).unwrap();
        // A save begins; more is done and backed up; the save ends.
        note_saving(&folder).unwrap();
        session.write(b"done meanwhile", 5).unwrap();
        pause();
        std::fs::write(&project, b"saved").unwrap();
        drop(session);
        let found = leftovers(&root);
        assert!(found[0].copies[0].saved < modified(&project), "it is older");
        assert!(!saved_since(&found[0]), "and still holds newer work");
        // The next save has it all.
        note_saving(&folder).unwrap();
        pause();
        std::fs::write(&project, b"saved again").unwrap();
        assert!(saved_since(&leftovers(&root)[0]));
        // Copies let go of to make room don't confuse it.
        for _ in 0..4 {
            write_copy_in(&folder, b"later", 1).unwrap();
        }
        pause();
        std::fs::write(&project, b"from elsewhere").unwrap();
        assert!(!saved_since(&leftovers(&root)[0]));
        // A note that can't be read says nothing: by time, as before.
        std::fs::write(folder.join(SAVING), "?").unwrap();
        assert!(saved_since(&leftovers(&root)[0]));
        // A session with no copy yet notes that.
        let empty = Session::start(&root).unwrap();
        note_saving(empty.folder()).unwrap();
        empty.write(b"first", 5).unwrap();
        let folder = empty.folder().to_path_buf();
        drop(empty);
        let found = leftovers(&root);
        let first = found.iter().find(|l| l.folder == folder).unwrap();
        assert!(first.made_while_saving);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn modified(path: &Path) -> SystemTime {
        std::fs::metadata(path).unwrap().modified().unwrap()
    }
}
