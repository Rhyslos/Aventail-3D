//! The emergency copy: when the app crashes, the work as it was is saved
//! into this run's backup folder before the app goes, so at most a moment
//! of work is lost instead of the minutes since the last backup copy. The
//! next start offers it back like any other backup copy
//! ([`crate::backups`], `fileio::autosave`).
//!
//! A crash in Rust is a *panic*. A panic hook (a function the program
//! runs whenever a panic happens, on whichever thread) writes the copy.
//! The hook can't reach the workbench: the panic usually happens in the
//! middle of the workbench's own frame, perhaps halfway through an edit.
//! So the app keeps a recent *snapshot* of the document instead:
//! [`Snapshots::update`] copies the document after a frame in which it
//! changed (between frames it is always whole, never mid-edit), at most
//! every [`SNAPSHOT_EVERY`]. Copying is cheap: shapes are shared, not
//! duplicated. The snapshot sits behind a lock that the hook only *tries*
//! to take, a few times, so a lock that is held or broken never makes the
//! hook wait for long. The file is written on a thread of its own, which
//! the hook waits for at most [`HOOK_WAIT`]; a failure anywhere is
//! ignored, so the hook never panics itself.

use fileio::autosave;
use scene::Document;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError, Weak};
use std::time::{Duration, Instant};
use words::trf;

/// The shortest time between two snapshots of a document that keeps
/// changing (a drag changes it every frame). A crash loses at most about
/// this much work.
pub const SNAPSHOT_EVERY: Duration = Duration::from_millis(500);
/// The longest the panic hook waits for the emergency copy to be written.
/// Ordinary scenes take a fraction of a second; a heavy one may not make
/// it, and the backup copies from the timer are still there.
pub const HOOK_WAIT: Duration = Duration::from_secs(10);
/// How many times the hook tries the snapshot's lock, and how long it
/// waits between tries: a tenth of a second in all.
const LOCK_TRIES: u32 = 20;
const LOCK_PAUSE: Duration = Duration::from_millis(5);

/// What the hook needs, shared between the app and the hook.
#[derive(Debug, Default)]
struct Shared {
    slot: Mutex<Slot>,
    /// An emergency copy is being written: a second panic (perhaps in the
    /// writing itself) doesn't start another.
    writing: AtomicBool,
    /// The copies this run has written, oldest first, each with what it
    /// was written from.
    written: Mutex<Vec<(PathBuf, Weak<Document>)>>,
    /// The tabs' own emergency copies (decision 0266), written with this
    /// one's. A tab that has closed has gone from here too.
    children: Mutex<Vec<Weak<Shared>>>,
}

/// The snapshot and where it goes.
#[derive(Debug, Default)]
struct Slot {
    /// This run's backup folder (its session folder); `None` while the
    /// app starts, after it closed normally, or with backups unavailable.
    folder: Option<PathBuf>,
    /// The document as of the last snapshot; `None` when nothing is
    /// unsaved (then there is nothing to rescue).
    document: Option<Arc<Document>>,
}

/// The emergency copy's shared state. Clones share it: the app keeps one
/// and the panic hook another.
#[derive(Debug, Clone, Default)]
pub struct Emergency {
    shared: Arc<Shared>,
}

/// Locks `slot`, getting past a lock left broken by a panic: the slot is
/// only ever replaced whole, so what it holds is always usable.
fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Sets `writing` back to false when dropped, even if the writing
/// panicked.
struct Done<'a>(&'a AtomicBool);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Emergency {
    /// Nothing to rescue yet, and nowhere to put it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the backup folder the emergency copy goes into (this run's
    /// session folder), or `None` for nowhere.
    pub fn set_folder(&self, folder: Option<PathBuf>) {
        lock(&self.shared.slot).folder = folder;
    }

    /// Keeps `document` as the snapshot to rescue, or none.
    pub fn keep(&self, document: Option<Document>) {
        let new = document.map(Arc::new);
        let old = std::mem::replace(&mut lock(&self.shared.slot).document, new);
        // Let go of the old one outside the lock.
        drop(old);
    }

    /// Forgets the folder and the snapshot: the app is closing normally,
    /// and its backup folder is about to be deleted. Its tabs' copies are
    /// forgotten too.
    pub fn forget(&self) {
        let mut slot = lock(&self.shared.slot);
        slot.folder = None;
        let old = slot.document.take();
        drop(slot);
        drop(old);
        for child in self.children() {
            child.forget();
        }
    }

    /// A new tab's own emergency copy (decision 0266), written whenever
    /// this one is: nothing to rescue yet, and nowhere to put it.
    pub fn child(&self) -> Emergency {
        let child = Emergency::new();
        let mut children = self
            .shared
            .children
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        children.retain(|c| c.strong_count() > 0);
        children.push(Arc::downgrade(&child.shared));
        child
    }

    /// The tabs' copies still open, if their list can be had within a
    /// tenth of a second (from the panic hook, never waiting longer).
    fn children(&self) -> Vec<Emergency> {
        for _ in 0..LOCK_TRIES {
            let children = match self.shared.children.try_lock() {
                Ok(children) => children,
                Err(TryLockError::Poisoned(broken)) => broken.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    std::thread::sleep(LOCK_PAUSE);
                    continue;
                }
            };
            return children
                .iter()
                .filter_map(Weak::upgrade)
                .map(|shared| Emergency { shared })
                .collect();
        }
        Vec::new()
    }

    /// Makes the program write the emergency copy whenever it panics,
    /// after the usual panic message. Call once, when the app starts.
    pub fn install(&self) {
        let previous = std::panic::take_hook();
        let emergency = self.clone();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            emergency.on_panic();
        }));
    }

    /// What the panic hook does: writes the emergency copy and says where
    /// it went. Never panics.
    fn on_panic(&self) {
        for path in self.write_all_now(HOOK_WAIT) {
            say(&trf!(
                "Your unsaved work was saved as an emergency copy ({}). The next start \
                 offers it back.",
                path.display()
            ));
        }
    }

    /// The folder and snapshot, if the lock can be had within a tenth of
    /// a second and there is something to write.
    fn take(&self) -> Option<(PathBuf, Arc<Document>)> {
        for _ in 0..LOCK_TRIES {
            let slot = match self.shared.slot.try_lock() {
                Ok(slot) => slot,
                Err(TryLockError::Poisoned(broken)) => broken.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    std::thread::sleep(LOCK_PAUSE);
                    continue;
                }
            };
            return Some((slot.folder.clone()?, slot.document.clone()?));
        }
        None
    }

    /// Writes the emergency copy now, waiting at most `wait` for it.
    /// Returns its file, or `None` if there was nothing to write, nowhere
    /// to write it, the lock couldn't be had, one is being written
    /// already, or it failed or took too long.
    pub fn write_now(&self, wait: Duration) -> Option<PathBuf> {
        self.start_writing()?.recv_timeout(wait).ok().flatten()
    }

    /// Writes this emergency copy and every tab's (decision 0266), all at
    /// once, waiting at most `wait` in all. Returns the files written.
    pub fn write_all_now(&self, wait: Duration) -> Vec<PathBuf> {
        let until = Instant::now() + wait;
        let started: Vec<_> = std::iter::once(self.clone())
            .chain(self.children())
            .filter_map(|e| e.start_writing())
            .collect();
        started
            .into_iter()
            .filter_map(|done| {
                let left = until.saturating_duration_since(Instant::now());
                done.recv_timeout(left).ok().flatten()
            })
            .collect()
    }

    /// Starts writing the emergency copy on a thread of its own; what it
    /// comes to arrives on the channel returned. `None` if there is
    /// nothing to write (see [`Self::write_now`]).
    fn start_writing(&self) -> Option<std::sync::mpsc::Receiver<Option<PathBuf>>> {
        if self.shared.writing.swap(true, Ordering::SeqCst) {
            return None;
        }
        let Some((folder, document)) = self.take() else {
            self.shared.writing.store(false, Ordering::SeqCst);
            return None;
        };
        let (send, receive) = std::sync::mpsc::channel();
        let shared = Arc::clone(&self.shared);
        let started = std::thread::Builder::new()
            // A name for debuggers, not shown in the app.
            .name("emergency-copy".into())
            .spawn(move || {
                // Done once written, or if the writing panics.
                let done = Done(&shared.writing);
                let written = write_bounded(&shared.written, &folder, &document);
                drop(done);
                let _ = send.send(written);
            });
        if started.is_err() {
            self.shared.writing.store(false, Ordering::SeqCst);
            return None;
        }
        Some(receive)
    }
}

/// Writes a line to the error output, if there is any: ignored if it is
/// gone, as there is nothing more to do.
pub(crate) fn say(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// The most emergency copies one run leaves of one project: a fault that
/// comes again and again must not fill the disk.
const COPIES: usize = 3;

/// [`write`], keeping at most [`COPIES`]: the oldest that this run wrote
/// goes once a newer one is safely there. A document already written needs
/// no other copy: that one's file is given back.
fn write_bounded(
    written: &Mutex<Vec<(PathBuf, Weak<Document>)>>,
    folder: &Path,
    document: &Arc<Document>,
) -> Option<PathBuf> {
    let mut written = written
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let same = |(path, from): &&(PathBuf, Weak<Document>)| {
        std::ptr::eq(from.as_ptr(), Arc::as_ptr(document)) && path.exists()
    };
    if let Some((path, _)) = written.iter().find(same) {
        return Some(path.clone());
    }
    let path = write(folder, document)?;
    written.push((path.clone(), Arc::downgrade(document)));
    while written.len() > COPIES {
        let (old, _) = written.remove(0);
        let _ = std::fs::remove_file(old);
    }
    Some(path)
}

/// Writes `document` as the emergency copy in `folder`.
fn write(folder: &Path, document: &Document) -> Option<PathBuf> {
    let bytes = fileio::project::to_bytes(document).ok()?;
    autosave::write_emergency_in(folder, &bytes).ok()
}

/// A copy of `document` as a snapshot: its scene and selection.
fn copy_of(document: &Document) -> Document {
    Document::from_scene(document.scene().clone(), document.selection())
}

/// Keeps the emergency snapshot up to date from the running app, frame by
/// frame.
#[derive(Debug)]
pub struct Snapshots {
    emergency: Emergency,
    /// The revision of the document last kept, and whether it was kept
    /// (unsaved) or cleared (saved); `None` before the first frame.
    kept: Option<(u64, bool)>,
    /// When the last snapshot was taken.
    taken: Option<Instant>,
    /// The document when nothing in it was unsaved last: what to rescue if
    /// the app goes while the first change since is only half in
    /// ([`Self::half_way`]).
    saved: Option<Document>,
}

impl Snapshots {
    /// Keeps snapshots for `emergency`.
    pub fn new(emergency: Emergency) -> Self {
        Self {
            emergency,
            kept: None,
            taken: None,
            saved: None,
        }
    }

    /// The shared state, for setting the folder.
    pub fn emergency(&self) -> &Emergency {
        &self.emergency
    }

    /// Takes a snapshot of the document as it is, however short ago the
    /// last one was: the app is about to write it and end.
    pub fn take_now(&mut self, document: &Document, unsaved: bool) {
        self.taken = None;
        self.update(document, unsaved, Instant::now());
    }

    /// Called instead of [`Self::update`] while a change is only half in:
    /// a shape changed whose paint is still being moved with it (decision
    /// 0330). A copy made now would keep the one without the other, so the
    /// last whole state stays the one to rescue; when that is the project
    /// as it was saved, it is kept from now on. Returns when to look again.
    pub fn half_way(&mut self) -> Duration {
        if let Some(saved) = self.saved.take() {
            self.emergency.keep(Some(saved));
        }
        // Whatever comes next is another state than the one kept.
        self.kept = None;
        SNAPSHOT_EVERY
    }

    /// Called after every frame with the document and whether it has
    /// unsaved changes. Takes a snapshot if it changed, unless one was
    /// taken less than [`SNAPSHOT_EVERY`] ago: then it returns how long
    /// until one is due, for the app to look again then (a frame may not
    /// otherwise come while the user pauses).
    pub fn update(&mut self, document: &Document, unsaved: bool, now: Instant) -> Option<Duration> {
        let revision = document.revision();
        if self.kept == Some((revision, unsaved)) {
            return None;
        }
        if !unsaved {
            // Saved (or nothing done yet): nothing to rescue.
            self.emergency.keep(None);
            self.kept = Some((revision, false));
            self.saved = Some(copy_of(document));
            return None;
        }
        if let Some(taken) = self.taken {
            let since = now.saturating_duration_since(taken);
            if since < SNAPSHOT_EVERY {
                return Some(SNAPSHOT_EVERY - since);
            }
        }
        self.emergency.keep(Some(copy_of(document)));
        self.saved = None;
        self.kept = Some((revision, true));
        self.taken = Some(now);
        None
    }
}

#[cfg(test)]
mod tests;
