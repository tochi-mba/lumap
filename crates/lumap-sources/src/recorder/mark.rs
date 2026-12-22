//! The mark lumap puts beside a file it is writing, so what it tidies later is its own.
//!
//! A recording goes into a folder a person chose, and a name says nothing sure about who made
//! a file: a musician may well have a `Song - take 03.recording.mp4`. So every part file lumap
//! means to tidy after a crash has a small file beside it, `<part file>.lumap-mark`, and
//! nothing without one is ever finished, renamed or deleted ([`super::files::leftovers`]).
//!
//! A mark can outlive its file, and a person may then put a film of their own under that very
//! name. So the mark also says when its file was made, as the drive tells it, and a file made
//! at another time is not the one it is for ([`FileMark::fits`]).
//!
//! The mark also says whether the file is still being written: whoever writes holds the
//! system's lock on it, which the system lets go of however the process ends (a crash, a power
//! cut, being killed). A mark that is locked is a recording under way, never a leftover.

use std::fs::{File, TryLockError};
use std::io::{Error, ErrorKind, Read, Result, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What a mark's name ends in, after the whole name of the file it is for.
pub const MARK_SUFFIX: &str = ".lumap-mark";
/// What a mark begins with, for a person who opens one. A file that begins with anything else
/// is not lumap's, whatever its name.
const WORDS: &[u8] = b"lumap put this here while it writes the file of the same name, so it can \
finish that file if it is interrupted. It goes away by itself.\n";
/// Before the time the file was made, in milliseconds since 1970, on the line after [`WORDS`].
const MADE: &str = "made ";
/// How far apart two readings of the time one file was made may be, in milliseconds: some
/// drives keep it to the second or two.
const SLACK: u64 = 2000;

/// The mark's name for the file `of`.
#[must_use]
pub fn path_for(of: &Path) -> PathBuf {
    let mut name = of.file_name().unwrap_or(of.as_os_str()).to_os_string();
    name.push(MARK_SUFFIX);
    of.with_file_name(name)
}

/// When the file `of` was made, in milliseconds since 1970; `None` where the drive does not say.
/// Writing into a file, or emptying it first as ffmpeg does, leaves this as it is.
fn made_at(of: &Path) -> Option<u64> {
    let made = std::fs::symlink_metadata(of).ok()?.created().ok()?;
    let since = made.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    // A drive that keeps no such time may answer nothing at all, the same for every file.
    u64::try_from(since.as_millis()).ok().filter(|ms| *ms > 0)
}

/// The time a mark with this in it says its file was made.
fn made_in(text: &[u8]) -> Option<u64> {
    let line = std::str::from_utf8(text.strip_prefix(WORDS)?).ok()?;
    line.strip_prefix(MADE)?.strip_suffix('\n')?.parse().ok()
}

/// Opens the mark that is at `path`: a plain file, never a link, which may lead out of the
/// folder.
fn open(path: &Path) -> Result<File> {
    if !std::fs::symlink_metadata(path)?.is_file() {
        return Err(Error::other("what has the mark's name is not a file"));
    }
    File::options().read(true).write(true).open(path)
}

/// A mark this process holds. Dropping it lets go of the lock and leaves the mark there, as a
/// crash does; [`FileMark::settle`] is how a recording that ended takes it away.
#[derive(Debug)]
pub struct FileMark {
    path: PathBuf,
    of: PathBuf,
    /// When the file it was put for was made, if the mark says.
    made: Option<u64>,
    /// Open for as long as the lock is held.
    lock: File,
}

impl FileMark {
    /// Marks `of`, a file this process has just made, and holds the mark. `None` when that
    /// cannot be done (a drive with no locks, a folder that takes no more files, something of
    /// a person's under the mark's name): the file is written all the same, and a crash then
    /// leaves it to the person.
    #[must_use]
    pub fn put(of: &Path) -> Option<Self> {
        match Self::put_at(of, path_for(of)) {
            Ok(mark) => Some(mark),
            Err(why) => {
                log::warn!("cannot mark {} as lumap's: {why}", of.display());
                None
            }
        }
    }

    fn put_at(of: &Path, path: PathBuf) -> Result<Self> {
        let new = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path);
        let mut mark = match new {
            Ok(lock) => {
                // A mark nobody can lock says nothing about whether its file is being written.
                Self::hold(of, path.clone(), lock).inspect_err(|_| {
                    let _ = std::fs::remove_file(&path);
                })?
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                let lock = open(&path)?;
                Self::hold(of, path, lock)?
            }
            Err(e) => return Err(e),
        };
        mark.made = made_at(of);
        // A mark that does not say when its file was made still says that it is being written.
        if let Err(why) = mark.write() {
            log::warn!("the mark of {} is not whole: {why}", of.display());
        }
        Ok(mark)
    }

    /// Takes over the mark that is beside `of` already. `None` when there is none, somebody
    /// holds it, it is not lumap's, or that cannot be told.
    #[must_use]
    pub fn take(of: &Path) -> Option<Self> {
        let path = path_for(of);
        let lock = open(&path).ok()?;
        Self::hold(of, path, lock).ok()
    }

    /// Locks the mark open as `lock` and reads it.
    fn hold(of: &Path, path: PathBuf, lock: File) -> Result<Self> {
        lock.try_lock().map_err(|e| match e {
            TryLockError::WouldBlock => Error::other("another lumap holds the mark"),
            TryLockError::Error(why) => why,
        })?;
        let mut text = Vec::new();
        (&lock).take(1024).read_to_end(&mut text)?;
        // One cut short, or still empty, is lumap's too.
        if !text.starts_with(WORDS) && !WORDS.starts_with(&text) {
            return Err(Error::other("what has the mark's name is not lumap's"));
        }
        Ok(Self {
            path,
            of: of.to_path_buf(),
            made: made_in(&text),
            lock,
        })
    }

    /// Writes what the mark says, in place of what an earlier one said.
    fn write(&mut self) -> Result<()> {
        self.lock.set_len(0)?;
        self.lock.rewind()?;
        self.lock.write_all(WORDS)?;
        if let Some(made) = self.made {
            self.lock.write_all(format!("{MADE}{made}\n").as_bytes())?;
        }
        Ok(())
    }

    /// True when the file beside the mark is the one the mark was put for: it was made when the
    /// mark says. False when that cannot be told, too.
    #[must_use]
    pub fn fits(&self) -> bool {
        self.made
            .zip(made_at(&self.of))
            .is_some_and(|(then, now)| then.abs_diff(now) <= SLACK)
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

/// Fails a test that has lumap finish a film where the drive does not say when files were made:
/// there lumap leaves every film alone, and the test would fail further on without saying why.
#[cfg(test)]
pub(super) fn needs_made_times(dir: &Path) {
    assert!(
        made_at(dir).is_some(),
        "the drive of {} does not say when a file was made: run this test with the temporary \
         folder on one that does",
        dir.display()
    );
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

    #[test]
    fn a_mark_knows_the_file_it_was_put_for_from_one_put_in_its_place() {
        let dir = tempfile::tempdir().unwrap();
        needs_made_times(dir.path());
        let film = dir.path().join("Dream - take 01.recording.mp4");
        std::fs::write(&film, b"").unwrap();
        drop(FileMark::put(&film).unwrap());
        // Emptied and written, as ffmpeg does: still that file.
        std::fs::write(&film, b"film").unwrap();
        assert!(FileMark::take(&film).unwrap().fits());
        // The mark of a file made an hour earlier, and one that does not say.
        let mark = path_for(&film);
        let hour_ago = made_at(&film).unwrap() - 3_600_000;
        for says in [
            format!("{MADE}{hour_ago}\n"),
            String::new(),
            "made 12".into(),
        ] {
            std::fs::write(&mark, [WORDS, says.as_bytes()].concat()).unwrap();
            assert!(!FileMark::take(&film).unwrap().fits(), "{says}");
        }
        // Put afresh, it is for the file that is there now.
        drop(FileMark::put(&film).unwrap());
        assert!(FileMark::take(&film).unwrap().fits());
    }

    #[test]
    fn something_else_under_a_marks_name_is_never_written_to_or_removed() {
        let dir = tempfile::tempdir().unwrap();
        let film = dir.path().join("mine.recording.mp4");
        let beside = path_for(&film);
        std::fs::write(&beside, b"my own notes").unwrap();
        assert!(FileMark::put(&film).is_none());
        assert!(FileMark::take(&film).is_none());
        assert_eq!(std::fs::read(&beside).unwrap(), b"my own notes");
        std::fs::remove_file(&beside).unwrap();
        std::fs::create_dir(&beside).unwrap();
        assert!(FileMark::put(&film).is_none());
        assert!(FileMark::take(&film).is_none());
        assert!(beside.is_dir());
    }
}
