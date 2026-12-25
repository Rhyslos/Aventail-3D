//! A project's file as it stands on the disk, to tell later whether
//! somebody else has saved over it meanwhile: another window with the
//! same project, a sync, another program (the review of December 2026:
//! the last save won, without a word).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A file as it was when last read or written here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnDisk {
    /// Its one true path: links followed, and on Windows its letters as
    /// the disk has them, so two ways of writing it compare as equal.
    place: PathBuf,
    modified: SystemTime,
    size: u64,
}

impl OnDisk {
    /// The file at `path` as it is now; `None` if there is none, or it
    /// can't be looked at.
    pub fn of(path: &Path) -> Option<Self> {
        let place = std::fs::canonicalize(path).ok()?;
        let about = std::fs::metadata(&place).ok().filter(|m| m.is_file())?;
        Some(Self {
            place,
            modified: about.modified().ok()?,
            size: about.len(),
        })
    }

    /// Whether `other` is the same file, changed or not.
    pub fn same_file(&self, other: &Self) -> bool {
        self.place == other.place
    }

    /// Whether the file at `path` is there and no longer as this says: a
    /// save would replace what somebody else put in it. A file that is
    /// gone has nothing to lose.
    pub fn changed(&self, path: &Path) -> bool {
        Self::of(path).is_some_and(|now| now != *self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_known_again_and_a_change_seen() {
        let folder = std::env::temp_dir().join(format!("on-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("inner")).unwrap();
        let path = folder.join("crate.avtl");
        assert_eq!(OnDisk::of(&path), None, "not there");
        assert_eq!(OnDisk::of(&folder), None, "a folder isn't a project");
        std::fs::write(&path, b"one").unwrap();
        let known = OnDisk::of(&path).unwrap();
        assert!(!known.changed(&path));
        // Written another way, the same file.
        let round = folder.join("inner").join("..").join("crate.avtl");
        assert!(OnDisk::of(&round).unwrap().same_file(&known));
        assert!(!known.changed(&round));
        // Another size, or the same size at another time.
        std::fs::write(&path, b"three").unwrap();
        assert!(known.changed(&path));
        let later = known.modified + std::time::Duration::from_secs(5);
        std::fs::write(&path, b"two").unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(later).unwrap();
        assert!(known.changed(&path));
        assert!(OnDisk::of(&path).unwrap().same_file(&known));
        // Gone: nothing to lose.
        std::fs::remove_file(&path).unwrap();
        assert!(!known.changed(&path));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
