//! Writing files so that nothing is ever half there: every save, backup,
//! copy and export goes through here. New files are written beside the ones
//! they replace, checked, and only then put in their places.
//!
//! What is written counts as steps of the work's watch ([`mesh::watch`]), so
//! the status bar can say how far it is, and stops when that is asked to.

use std::path::{Path, PathBuf};
use words::tr;

/// How much is written, or read back, at a time.
const PIECE: usize = 1 << 20;

/// Where the bytes of a file come from.
#[derive(Debug, Clone, Copy)]
pub enum Source<'a> {
    /// These bytes.
    Bytes(&'a [u8]),
    /// The file at this path, a piece at a time: a project with much paint
    /// in it is large.
    File(&'a Path),
}

impl Source<'_> {
    fn read(&self) -> std::io::Result<Box<dyn std::io::BufRead + '_>> {
        Ok(match self {
            Self::Bytes(bytes) => Box::new(*bytes),
            Self::File(path) => Box::new(std::io::BufReader::with_capacity(
                PIECE,
                std::fs::File::open(path)?,
            )),
        })
    }

    /// How many bytes it is.
    fn size(&self) -> usize {
        match self {
            Self::Bytes(bytes) => bytes.len(),
            Self::File(path) => std::fs::metadata(path).map_or(0, |m| m.len() as usize),
        }
    }
}

/// Writes `bytes` to `path` without ever writing through a file or link
/// already at a temporary name: a new, uniquely named temporary file
/// beside it is created (refusing one that exists), written, synced, read
/// back, and then renamed over `path` in one step. Renaming replaces a
/// link at `path` itself rather than the file it points to.
pub fn safe_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_together(&[(path.to_path_buf(), Source::Bytes(bytes))]).map_err(|failed| failed.why)
}

/// Which file couldn't be written, and why.
#[derive(Debug)]
pub struct Failed {
    /// The file.
    pub path: PathBuf,
    /// Why.
    pub why: std::io::Error,
}

/// [`safe_write`] for files that belong together: none takes its place
/// before all of them are written whole, so work that is stopped, or a disk
/// that is full, leaves everything as it was. They take their places in the
/// order given.
pub fn write_together(files: &[(PathBuf, Source<'_>)]) -> Result<(), Failed> {
    let mut written = Written::default();
    mesh::watch::expect(files.iter().map(|(_, from)| from.size()).sum());
    for (path, from) in files {
        let temporary = set_down(path, from).map_err(|why| Failed {
            path: path.clone(),
            why,
        })?;
        written.0.push((temporary, path.clone()));
    }
    while !written.0.is_empty() {
        let (temporary, path) = &written.0[0];
        std::fs::rename(temporary, path).map_err(|why| Failed {
            path: path.clone(),
            why,
        })?;
        sync_folder(path);
        written.0.remove(0);
    }
    Ok(())
}

/// Files written and not yet in their places: gone again if they never get
/// there.
#[derive(Default)]
struct Written(Vec<(PathBuf, PathBuf)>);

impl Drop for Written {
    fn drop(&mut self) {
        for (temporary, _) in &self.0 {
            let _ = std::fs::remove_file(temporary);
        }
    }
}

/// Writes what comes `from` there to a new temporary file beside `path`,
/// checked, and gives its name.
fn set_down(path: &Path, from: &Source<'_>) -> std::io::Result<PathBuf> {
    let temporary = unique_temporary(path)?;
    let result = (|| {
        {
            let mut file = std::fs::File::options()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            copy(from.read()?, &mut file)?;
            file.sync_all()?;
        }
        let written = std::fs::File::open(&temporary)?;
        let written = std::io::BufReader::with_capacity(PIECE, written);
        if !same_bytes(from.read()?, written)? {
            return Err(std::io::Error::other(tr(
                "the saved file didn't read back the same; the disk may be failing",
            )));
        }
        Ok(())
    })();
    if let Err(why) = result {
        let _ = std::fs::remove_file(&temporary);
        return Err(why);
    }
    Ok(temporary)
}

/// Copies all of `from` to `to`, a piece at a time.
fn copy(mut from: impl std::io::BufRead, to: &mut impl std::io::Write) -> std::io::Result<()> {
    loop {
        if mesh::watch::stopped() {
            return Err(std::io::Error::other(tr("it was stopped")));
        }
        let piece = from.fill_buf()?;
        let size = piece.len().min(PIECE);
        if size == 0 {
            return Ok(());
        }
        to.write_all(&piece[..size])?;
        from.consume(size);
        mesh::watch::step(size);
    }
}

/// Whether `a` and `b` hold the same bytes, read a piece at a time.
fn same_bytes(mut a: impl std::io::BufRead, mut b: impl std::io::BufRead) -> std::io::Result<bool> {
    loop {
        let (x, y) = (a.fill_buf()?, b.fill_buf()?);
        let n = x.len().min(y.len());
        if n == 0 {
            return Ok(x.is_empty() && y.is_empty());
        }
        if x[..n] != y[..n] {
            return Ok(false);
        }
        a.consume(n);
        b.consume(n);
    }
}

/// `path` with `suffix` added to the file name.
pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// A temporary file name beside `path` that doesn't exist yet.
fn unique_temporary(path: &Path) -> std::io::Result<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    for _ in 0..100 {
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let candidate = with_suffix(path, &format!(".{}-{nanos:x}-{n}.tmp", std::process::id()));
        if std::fs::symlink_metadata(&candidate).is_err() {
            return Ok(candidate);
        }
    }
    Err(std::io::Error::other(tr(
        "couldn't find a free temporary file name",
    )))
}

/// Makes a rename in `path`'s folder reach the disk, where the system
/// allows it (Linux and macOS; Windows has no such step).
fn sync_folder(path: &Path) {
    #[cfg(unix)]
    if let Some(folder) = path.parent()
        && let Ok(dir) = std::fs::File::open(if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        })
    {
        let _ = dir.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("writing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn files_that_belong_together_are_all_there_or_none() {
        let folder = folder("together");
        let (one, two) = (folder.join("one"), folder.join("two"));
        std::fs::write(&one, b"before").unwrap();
        let copy = folder.join("copy");
        write_together(&[
            (copy.clone(), Source::File(&one)),
            (one.clone(), Source::Bytes(b"after")),
        ])
        .unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), b"before");
        assert_eq!(std::fs::read(&one).unwrap(), b"after");
        // The second can't be written: the first isn't touched.
        let failed = write_together(&[
            (one.clone(), Source::Bytes(b"later")),
            (folder.join("nowhere").join("two"), Source::Bytes(b"two")),
        ])
        .unwrap_err();
        assert_eq!(failed.path, folder.join("nowhere").join("two"));
        assert_eq!(std::fs::read(&one).unwrap(), b"after");
        assert!(!two.exists());
        assert_eq!(names(&folder), ["copy", "one"], "nothing left lying about");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn stopped_it_leaves_nothing() {
        let folder = folder("stopped");
        let path = folder.join("big");
        std::fs::write(&path, b"before").unwrap();
        let watch = Arc::new(mesh::watch::Watch::default());
        watch.stop();
        let done = mesh::watch::watched(&watch, || safe_write(&path, &vec![7; 3 * PIECE]));
        assert!(done.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"before");
        assert_eq!(names(&folder), ["big"]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn how_far_it_is_goes_by_what_is_written() {
        let folder = folder("far");
        let path = folder.join("big");
        let bytes: Vec<u8> = (0..5 * PIECE + 17).map(|i| i as u8).collect();
        let watch = Arc::new(mesh::watch::Watch::default());
        mesh::watch::watched(&watch, || {
            mesh::watch::stage("writing", 0.5, 1.0);
            safe_write(&path, &bytes).unwrap();
        });
        assert_eq!(watch.share(), 1.0);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
