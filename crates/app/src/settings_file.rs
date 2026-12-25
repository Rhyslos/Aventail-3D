//! The file the app keeps its settings in
//! ([decision 0320](../../../docs/decisions/0320-the-settings-file.md)):
//! `settings.json`, in the app's own folder. Not only switches live here
//! but work too: the person's brushes, own boxes, library graphs and
//! unwrap recipes, which exist nowhere else. So it is written as a project
//! is, never in place: a new file, flushed to the disk and read back, then
//! swapped in, with the one before kept beside it (`settings.json.bak`).
//! A damaged file is set aside and the kept one read.
//!
//! (eframe's own file, `app.ron`, is written in place: a full disk or a
//! power cut half way emptied it, and the next start then wrote the
//! standard settings over it; the December 2026 review found it. It now
//! holds only the window's size and place.)
//!
//! Two windows of the app share the file. Each remembers what it last
//! wrote, so it knows what *it* has changed since, and puts only that into
//! the file as the other left it ([`joined`]): lists of things the person
//! made (brushes, boxes…) take what either added, and any other setting
//! the last window to change it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use words::{tr, trf};

/// The file's name.
const FILE: &str = "settings.json";
/// The most a settings file may hold: far more than a library of graphs
/// with pictures in them.
const MAX_BYTES: u64 = 512 << 20;
/// The longest a window waits for another to finish writing.
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Every setting: its key, and its value as text (RON, as eframe's own
/// store keeps them).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Values(pub BTreeMap<String, String>);

/// So settings are read and set with `eframe::get_value` and `set_value`.
impl eframe::Storage for Values {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_string(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

/// The items of a list setting's value, each as text; `None` if it isn't
/// such a list.
pub type Items = fn(&str) -> Option<Vec<String>>;

/// A setting whose value is a list of things the person made or used: two
/// windows' lists are joined.
#[derive(Debug, Clone, Copy)]
pub struct ListRule {
    /// The setting's key.
    pub key: &'static str,
    /// How to read it.
    pub items: Items,
    /// Whether what is new comes first (the recent projects).
    pub newest_first: bool,
}

/// What the file needs to know about the settings in it.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// The settings that are lists.
    pub lists: &'static [ListRule],
    /// The keys whose value is worth a word when two windows changed it,
    /// with its name in words (English: shown with `tr`).
    pub told: &'static [(&'static str, &'static str)],
}

/// The items of a list of `T`, for [`ListRule::items`].
pub fn items_of<T: serde::Serialize + serde::de::DeserializeOwned>(
    value: &str,
) -> Option<Vec<String>> {
    let mut one = Values::default();
    eframe::Storage::set_string(&mut one, "", value.to_string());
    let items: Vec<T> = eframe::get_value(&one, "")?;
    items
        .iter()
        .map(|item| {
            eframe::set_value(&mut one, "", item);
            one.0.remove("")
        })
        .collect()
}

/// What starting with the settings file gave.
#[derive(Debug, Default)]
pub struct Opened {
    /// The settings, if there were any.
    pub values: Option<Values>,
    /// What the person should know, if the file was damaged.
    pub note: Option<String>,
}

/// A finished write: what to tell the person, if anything.
type Written = std::io::Result<Option<String>>;

/// The settings file, and what this window last put in it.
#[derive(Debug)]
pub struct SettingsFile {
    path: PathBuf,
    rules: Rules,
    /// The settings as this window last had them in the file: what differs
    /// from them is this window's own change.
    ours: Values,
    /// Nothing is in the file yet (a first start, or a damaged file):
    /// everything goes in.
    everything: bool,
    /// The write under way, and what it writes.
    writing: Option<(JoinHandle<Written>, Values)>,
    /// A failed write has been told (once, until one works).
    told: bool,
}

/// Reads the settings at `path`: `Ok(None)` when there is no such file.
fn read(path: &Path) -> std::io::Result<Option<Values>> {
    let size = match std::fs::metadata(path) {
        Ok(about) => about.len(),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(why),
    };
    if size > MAX_BYTES {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let bytes = std::fs::read(path)?;
    let values: BTreeMap<String, String> = serde_json::from_slice(&bytes)?;
    Ok(Some(Values(values)))
}

/// `path` with `suffix` after its name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// The copy kept of the file before the last write.
fn kept(path: &Path) -> PathBuf {
    beside(path, ".bak")
}

/// Reads the settings in `folder`. A damaged file is set aside (as
/// `settings.json.damaged`, never written over) and the copy kept of the
/// one before is read instead.
pub fn open(folder: &Path) -> Opened {
    let path = folder.join(FILE);
    let damaged = match read(&path) {
        Ok(Some(values)) => {
            return Opened {
                values: Some(values),
                note: None,
            };
        }
        Ok(None) => false,
        Err(_) => {
            let _ = std::fs::rename(&path, beside(&path, ".damaged"));
            true
        }
    };
    let values = read(&kept(&path)).ok().flatten();
    let note = match (&values, damaged) {
        (Some(_), _) => Some(
            tr(
                "The app's settings file was damaged, so the copy kept from the time before is \
                 used: your brushes, own boxes and library are as they were then.",
            )
            .to_string(),
        ),
        (None, true) => Some(trf!(
            "The app's settings file was damaged and there was no good copy, so the settings \
             are the standard ones. The damaged file is kept: {}.",
            beside(&path, ".damaged").display()
        )),
        (None, false) => None,
    };
    Opened { values, note }
}

/// `list` (items, each as text) as the value of a list setting.
fn list_value(list: &[String]) -> String {
    format!("[{}]", list.join(","))
}

/// The value of a list setting after two windows changed it: the file's
/// `theirs`, without what this window took out since `before` and with
/// what it added (first or last).
fn joined_list(
    before: &[String],
    ours: &[String],
    theirs: &[String],
    newest_first: bool,
) -> Vec<String> {
    let set = |list: &[String]| list.iter().cloned().collect::<BTreeSet<_>>();
    let (had, have, there) = (set(before), set(ours), set(theirs));
    let added = |i: &&String| !had.contains(*i) && !there.contains(*i);
    let kept = |i: &&String| have.contains(*i) || !had.contains(*i);
    let theirs = theirs.iter().filter(kept);
    let new = ours.iter().filter(added);
    if newest_first {
        new.chain(theirs).cloned().collect()
    } else {
        theirs.chain(new).cloned().collect()
    }
}

/// What goes into the file when it holds `theirs`: that, with what this
/// window changed (from `before` to `ours`). Also names the settings both
/// changed, where this window's replaces the other's and `rules` say it
/// is worth a word.
pub fn joined(
    before: &Values,
    ours: &Values,
    theirs: &Values,
    rules: Rules,
) -> (Values, Vec<&'static str>) {
    let mut out = theirs.clone();
    let mut replaced = Vec::new();
    for (key, value) in &ours.0 {
        let (was, there) = (before.0.get(key), theirs.0.get(key));
        if was == Some(value) || there == Some(value) {
            continue;
        }
        let mut new = value.clone();
        if there.is_some() && there != was {
            // Changed in the other window too.
            let list = rules.lists.iter().find(|l| l.key == key);
            let read = |v: Option<&String>| v.zip(list).and_then(|(v, l)| (l.items)(v));
            if let (Some(ours), Some(theirs)) = (read(Some(value)), read(there)) {
                let before = read(was).unwrap_or_default();
                let newest_first = list.is_some_and(|l| l.newest_first);
                new = list_value(&joined_list(&before, &ours, &theirs, newest_first));
            } else if let Some((_, name)) = rules.told.iter().find(|(k, _)| k == key) {
                replaced.push(*name);
            }
        }
        out.0.insert(key.clone(), new);
    }
    (out, replaced)
}

/// Puts this window's changes (from `before` to `ours`; all of `ours` with
/// `everything`) into the file at `path`, whole or not at all.
fn write(path: &Path, before: &Values, ours: &Values, everything: bool, rules: Rules) -> Written {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // One window at a time: the system lets go of the lock when a window
    // ends in any way. Without it (a disk that has none, or a window that
    // hangs), go on after a while: the file is still whole, whichever is
    // written last.
    let lock = std::fs::File::create(beside(path, ".lock"));
    let until = std::time::Instant::now() + LOCK_WAIT;
    while let Ok(lock) = &lock
        && lock.try_lock().is_err()
        && std::time::Instant::now() < until
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let there = read(path).ok().flatten();
    let nothing = Values::default();
    let base = if everything { &nothing } else { before };
    let (new, replaced) = match &there {
        Some(theirs) => joined(base, ours, theirs, rules),
        None => (ours.clone(), Vec::new()),
    };
    if there.as_ref() == Some(&new) {
        return Ok(None);
    }
    // The one before is kept, but never a damaged one in place of a good
    // one.
    if there.is_some() {
        let last = std::fs::read(path)?;
        fileio::project::safe_write(&kept(path), &last)?;
    }
    fileio::project::safe_write(path, &serde_json::to_vec_pretty(&new.0)?)?;
    let names: Vec<&str> = replaced.into_iter().map(tr).collect();
    Ok((!names.is_empty()).then(|| {
        trf!(
            "Another window of the app changed the same settings ({}): this window's are kept.",
            names.join(", ")
        )
    }))
}

impl SettingsFile {
    /// The settings file in `folder`, whose settings this window starts
    /// with as `ours` (what it made of those it read). `everything` when
    /// there was no file to read them from.
    pub fn start(folder: &Path, ours: Values, everything: bool, rules: Rules) -> Self {
        Self {
            path: folder.join(FILE),
            rules,
            ours,
            everything,
            writing: None,
            told: false,
        }
    }

    /// Takes in a finished write (waiting for one under way with `wait`):
    /// what to tell the person, if anything.
    pub fn collect(&mut self, wait: bool) -> Option<String> {
        if !wait && !self.writing.as_ref().is_some_and(|w| w.0.is_finished()) {
            return None;
        }
        let (job, wrote) = self.writing.take()?;
        let done = job
            .join()
            .unwrap_or_else(|_| Err(std::io::Error::other(tr("it stopped unexpectedly"))));
        match done {
            Ok(note) => {
                self.ours = wrote;
                self.everything = false;
                self.told = false;
                note
            }
            // What this window changed goes in with the next write.
            Err(why) => (!std::mem::replace(&mut self.told, true)).then(|| {
                trf!(
                    "Couldn't save the app's settings, brushes and library ({}). They are kept \
                     while the app is open; it tries again.",
                    why
                )
            }),
        }
    }

    /// Writes the settings `now`, on another thread, if this window
    /// changed any since it last did. Returns what the write before had to
    /// say.
    pub fn save(&mut self, now: Values) -> Option<String> {
        let note = self.collect(true);
        if now == self.ours && !self.everything {
            return note;
        }
        let (path, before) = (self.path.clone(), self.ours.clone());
        let (everything, rules, ours) = (self.everything, self.rules, now.clone());
        let job = std::thread::spawn(move || write(&path, &before, &ours, everything, rules));
        self.writing = Some((job, now));
        note
    }

    /// Writes one setting at once, the rest as they last were.
    pub fn save_one<T: serde::Serialize>(&mut self, key: &str, value: &T) -> Option<String> {
        let note = self.collect(true);
        let mut now = self.ours.clone();
        eframe::set_value(&mut now, key, value);
        note.or(self.save(now))
    }
}

impl Drop for SettingsFile {
    /// The app is closing: what is being written is finished first.
    fn drop(&mut self) {
        let _ = self.collect(true);
    }
}

#[cfg(test)]
#[path = "settings_file_tests.rs"]
mod tests;
