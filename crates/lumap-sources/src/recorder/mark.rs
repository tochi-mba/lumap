//! The mark lumap puts beside a file it is writing, so what it tidies later is its own.
//!
//! A recording goes into a folder a person chose, and a name says nothing sure about who made
//! a file: a musician may well have a `Song - take 03.recording.mp4`. So every part file lumap
//! means to tidy after a crash has a small file beside it, `<part file>.lumap-mark`, and
//! nothing without one is ever finished, renamed or deleted ([`super::files::leftovers`]).
//!
//! The mark also says whether the file is still being written: whoever writes holds the
//! system's lock on it, which the system lets go of however the process ends (a crash, a power
//! cut, being killed). A mark that is locked is a recording under way, never a leftover.

use std::fs::{File, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a mark's name ends in, after the whole name of the file it is for.
pub const MARK_SUFFIX: &str = ".lumap-mark";
/// What is in a mark, for a person who opens one.
const WORDS: &[u8] = b"lumap put this here while it writes the file of the same name, so it can \
finish that file if it is interrupted. It goes away by itself.\n";

/// The mark's name for the file `of`.
#[must_use]
pub fn path_for(of: &Path) -> PathBuf {
    let mut name = of.file_name().unwrap_or(of.as_os_str()).to_os_string();
    name.push(MARK_SUFFIX);
    of.with_file_name(name)
}

/// A mark this process holds. Dropping it lets go of the lock and leaves the mark there, as a
/// crash does; [`FileMark::settle`] is how a recording that ended takes it away.
#[derive(Debug)]
pub struct FileMark {
    path: PathBuf,
    of: PathBuf,
    /// Open for as long as the lock is held.
    _lock: File,
}

impl FileMark {
    /// Marks `of`, a file this process has just made or is about to, and holds the mark.
    /// `None` when that cannot be done (a drive with no locks, a folder that takes no more
    /// files): the file is written all the same, and a crash then leaves it to the person.
    #[must_use]
    pub fn put(of: &Path) -> Option<Self> {
        let path = path_for(of);
        let mark = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path);
        let mut lock = match mark {
            Ok(lock) => lock,
            Err(why) => {
                log::warn!("cannot mark {} as lumap's: {why}", of.display());
                return None;
            }
        };
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                log::warn!("another lumap holds the mark of {}", of.display());
                return None;
            }
            Err(TryLockError::Error(why)) => {
                // A mark nobody can lock says nothing about whether its file is being written.
                log::warn!("cannot lock the mark of {}: {why}", of.display());
                drop(lock);
                let _ = std::fs::remove_file(&path);
                return None;
            }
        }
        // Only for a person who looks: an empty mark is as good.
        let _ = lock.write_all(WORDS);
        Some(Self {
            path,
            of: of.to_path_buf(),
            _lock: lock,
        })
    }

    /// Takes over the mark that is beside `of` already. `None` when there is none, somebody
    /// holds it, or that cannot be told.
    #[must_use]
    pub fn take(of: &Path) -> Option<Self> {
        let path = path_for(of);
        let lock = File::options().write(true).open(&path).ok()?;
        lock.try_lock().ok()?;
        Some(Self {
            path,
            of: of.to_path_buf(),
            _lock: lock,
        })
    }

    /// The writing is over: the mark goes when its file has gone (finished under its own name,
    /// or removed). A file that is still there keeps its mark, so the next recording in the
    /// folder tries it again.
    pub fn settle(self) {
        if matches!(self.of.try_exists(), Ok(false)) {
            // Before the lock is let go of, so no other lumap can have taken it over.
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_held_by_one_and_stays_until_its_file_has_gone() {
        let dir = tempfile::tempdir().unwrap();
        let film = dir.path().join("Dream - take 01.recording.mp4");
        let beside = dir.path().join("Dream - take 01.recording.mp4.lumap-mark");
        assert_eq!(path_for(&film), beside);
        assert!(FileMark::take(&film).is_none(), "there is none yet");
        std::fs::write(&film, b"film").unwrap();
        let held = FileMark::put(&film).unwrap();
        assert!(beside.is_file());
        assert!(FileMark::take(&film).is_none(), "somebody writes the film");
        assert!(FileMark::put(&film).is_none());
        // Let go of as a crash does: the mark stays, and can be taken over.
        drop(held);
        assert!(beside.is_file());
        // The file is still there: it keeps its mark.
        FileMark::take(&film).unwrap().settle();
        assert!(beside.is_file());
        std::fs::remove_file(&film).unwrap();
        FileMark::take(&film).unwrap().settle();
        assert!(!beside.exists());
        // A folder that is not there takes no mark.
        assert!(FileMark::put(&dir.path().join("gone").join("a.mp4")).is_none());
    }
}
