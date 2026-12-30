//! What is wrong when a file can't be written or read, in plain words
//! ([decision 0368](../../../docs/decisions/0368-nothing-lost.md)): the
//! system says "No space left on device (os error 28)" or "Access is denied
//! (os error 5)", in its own language; a person needs to know what to do.

use words::tr;

/// Why a file can't be written or read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Trouble {
    /// No room left on the disk.
    Full,
    /// The file or its folder may not be written to.
    NotAllowed,
    /// The folder isn't there: moved, or on a drive or network that isn't
    /// connected.
    Gone,
    /// Another program has the file open.
    InUse,
    /// The file has a name the disk can't take.
    BadName,
    /// The disk gave an error, or gave back something else than was written.
    Failing,
    /// Anything else.
    #[default]
    Other,
}

impl Trouble {
    /// What `error` comes down to.
    pub fn of(error: &std::io::Error) -> Self {
        use std::io::ErrorKind as Kind;
        // Windows' own numbers, some of which Rust has no name for.
        #[cfg(windows)]
        match error.raw_os_error() {
            Some(39 | 112) => return Self::Full,
            Some(5 | 19) => return Self::NotAllowed,
            Some(32 | 33) => return Self::InUse,
            Some(3 | 15 | 21 | 53 | 55 | 59 | 64 | 67 | 1231) => return Self::Gone,
            Some(123 | 206) => return Self::BadName,
            Some(23 | 1117) => return Self::Failing,
            _ => {}
        }
        #[cfg(unix)]
        if error.raw_os_error() == Some(5) {
            return Self::Failing;
        }
        match error.kind() {
            Kind::StorageFull | Kind::QuotaExceeded | Kind::FileTooLarge => Self::Full,
            Kind::PermissionDenied | Kind::ReadOnlyFilesystem => Self::NotAllowed,
            Kind::NotFound | Kind::NotADirectory | Kind::HostUnreachable | Kind::NetworkDown => {
                Self::Gone
            }
            Kind::ResourceBusy | Kind::ExecutableFileBusy => Self::InUse,
            Kind::InvalidFilename => Self::BadName,
            _ => Self::Other,
        }
    }

    /// What is wrong, in words that go after "isn't saved: ". `None` where
    /// only the system's own words say it.
    pub fn words(self) -> Option<&'static str> {
        Some(match self {
            Self::Full => tr("there is no room left on the disk"),
            Self::NotAllowed => tr("the folder can't be written to"),
            Self::Gone => tr(
                "its folder can't be found; it may have been moved, or be on a drive that isn't connected",
            ),
            Self::InUse => tr("another program has the file open"),
            Self::BadName => tr("the disk can't take a file of that name"),
            Self::Failing => tr("the disk gives errors"),
            Self::Other => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_system_says_becomes_what_is_wrong() {
        use std::io::{Error, ErrorKind as Kind};
        for (kind, trouble) in [
            (Kind::StorageFull, Trouble::Full),
            (Kind::PermissionDenied, Trouble::NotAllowed),
            (Kind::ReadOnlyFilesystem, Trouble::NotAllowed),
            (Kind::NotFound, Trouble::Gone),
            (Kind::ResourceBusy, Trouble::InUse),
            (Kind::Other, Trouble::Other),
            (Kind::UnexpectedEof, Trouble::Other),
        ] {
            assert_eq!(Trouble::of(&Error::from(kind)), trouble, "{kind:?}");
        }
        #[cfg(unix)]
        assert_eq!(Trouble::of(&Error::from_raw_os_error(28)), Trouble::Full);
        #[cfg(windows)]
        for (number, trouble) in [
            (112, Trouble::Full),
            (5, Trouble::NotAllowed),
            (19, Trouble::NotAllowed),
            (32, Trouble::InUse),
            (3, Trouble::Gone),
            (21, Trouble::Gone),
            (53, Trouble::Gone),
        ] {
            assert_eq!(Trouble::of(&Error::from_raw_os_error(number)), trouble);
        }
    }

    #[test]
    fn a_real_missing_folder_is_one() {
        let nowhere = std::env::temp_dir().join("no-such-folder-here").join("x");
        let error = crate::writing::safe_write(&nowhere, b"x").unwrap_err();
        assert_eq!(Trouble::of(&error), Trouble::Gone);
    }

    #[test]
    fn no_words_name_a_number_or_the_system() {
        for trouble in [
            Trouble::Full,
            Trouble::NotAllowed,
            Trouble::Gone,
            Trouble::InUse,
            Trouble::BadName,
            Trouble::Failing,
        ] {
            let words = trouble.words().unwrap();
            assert!(!words.contains("error") || words == "the disk gives errors");
            assert!(!words.ends_with('.'), "{words}");
        }
        assert_eq!(Trouble::Other.words(), None);
    }
}
