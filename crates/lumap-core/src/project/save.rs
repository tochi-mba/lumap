//! Writing the project file: whole or not at all, and patient with a file another program
//! holds for a moment.
//!
//! A sync tool or an antivirus opens a show's file right after it changes, and while it does
//! the new file cannot be put in its place. That passes in well under a second, so the last
//! step is tried three times before the save is said to have failed.

use super::{Project, ProjectError};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

/// How often the new file is put in the place of the old one before the save fails.
pub const SAVE_TRIES: u32 = 3;

/// How long is waited after the first failed try; each later wait is twice the one before.
/// Three tries take three quarters of a second at most.
pub const SAVE_FIRST_WAIT: Duration = Duration::from_millis(250);

impl Project {
    /// Saves atomically: writes a sibling temp file, flushes, then renames over the target so a
    /// crash mid-write can never leave a truncated project behind.
    ///
    /// A rename that fails is tried [`SAVE_TRIES`] times with a short wait between: the file is
    /// often only held for a moment by a program that syncs or scans it. A folder that cannot
    /// be written fails at once, before anything is renamed.
    pub fn save(&self, path: &Path) -> Result<(), ProjectError> {
        self.save_trying(path, SAVE_TRIES)
    }

    /// [`Project::save`] with a single try, so it never waits: for a save during a show, where
    /// the thread that would wait also draws the picture and takes GO and Blackout.
    pub fn save_at_once(&self, path: &Path) -> Result<(), ProjectError> {
        self.save_trying(path, 1)
    }

    fn save_trying(&self, path: &Path, tries: u32) -> Result<(), ProjectError> {
        let text = self.to_toml()?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let tmp = dir.join(format!(".{file_name}.tmp-{}", std::process::id()));
        let written = std::fs::File::create(&tmp).and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            f.sync_all()
        });
        let placed = written.and_then(|()| {
            patiently(
                || std::fs::rename(&tmp, path),
                tries,
                SAVE_FIRST_WAIT,
                std::thread::sleep,
            )
        });
        if let Err(e) = placed {
            // Half a file on a full disk goes too: it would only take room.
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(())
    }
}

/// Runs `step` until it works, `tries` times at most, calling `wait` between tries with
/// `first` and then twice as long each time. The last failure is the one returned.
fn patiently(
    mut step: impl FnMut() -> std::io::Result<()>,
    tries: u32,
    first: Duration,
    mut wait: impl FnMut(Duration),
) -> std::io::Result<()> {
    let mut pause = first;
    let mut tried = 1;
    loop {
        match step() {
            Ok(()) => return Ok(()),
            Err(e) if tried >= tries => return Err(e),
            Err(_) => {
                wait(pause);
                pause *= 2;
                tried += 1;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;
    use std::io::{Error, ErrorKind};

    fn held() -> Error {
        Error::new(ErrorKind::PermissionDenied, "held by another program")
    }

    #[test]
    fn a_file_held_for_a_moment_is_saved_on_a_later_try() {
        let mut calls = 0;
        let mut waits = Vec::new();
        let done = patiently(
            || {
                calls += 1;
                if calls < 3 {
                    Err(held())
                } else {
                    Ok(())
                }
            },
            SAVE_TRIES,
            SAVE_FIRST_WAIT,
            |d| waits.push(d),
        );
        assert!(done.is_ok());
        assert_eq!(calls, 3);
        assert_eq!(
            waits,
            [Duration::from_millis(250), Duration::from_millis(500)]
        );
    }

    #[test]
    fn a_file_that_stays_held_fails_after_three_tries() {
        let mut calls = 0;
        let mut waited = Duration::ZERO;
        let done = patiently(
            || {
                calls += 1;
                Err(held())
            },
            SAVE_TRIES,
            SAVE_FIRST_WAIT,
            |d| waited += d,
        );
        assert_eq!(done.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(calls, 3);
        assert!(waited < Duration::from_secs(1), "about a second at most");
    }

    #[test]
    fn a_save_that_works_does_not_wait() {
        let mut waits = 0;
        patiently(|| Ok(()), SAVE_TRIES, SAVE_FIRST_WAIT, |_| waits += 1).unwrap();
        assert_eq!(waits, 0);
    }

    #[test]
    fn a_save_that_cannot_be_placed_leaves_no_temp_file_and_the_old_file() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the file should go: the rename fails every time, on any system.
        let path = dir.path().join("show.lumap.toml");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("inside"), "kept").unwrap();
        let started = std::time::Instant::now();
        let failed = demo_project().save(&path);
        assert!(matches!(failed, Err(ProjectError::Io(_))));
        assert!(
            started.elapsed() >= Duration::from_millis(700),
            "three tries"
        );
        let started = std::time::Instant::now();
        assert!(demo_project().save_at_once(&path).is_err());
        assert!(started.elapsed() < Duration::from_millis(700), "no waiting");
        assert!(path.join("inside").is_file(), "what was there is untouched");
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left.len(), 1, "no temp file left: {left:?}");
    }

    #[test]
    fn a_folder_that_cannot_be_made_fails_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("not-a-folder");
        std::fs::write(&blocker, "a file").unwrap();
        let started = std::time::Instant::now();
        let failed = demo_project().save(&blocker.join("show.lumap.toml"));
        assert!(matches!(failed, Err(ProjectError::Io(_))));
        assert!(started.elapsed() < Duration::from_millis(700), "no waiting");
    }
}
