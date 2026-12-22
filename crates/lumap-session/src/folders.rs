//! Where lumap keeps the person's own files: the settings, the crash draft, the last night's
//! show, the logs, the lab folder, the downloaded voice models and live shows saved without a
//! name.
//!
//! A test build never answers the real folders. Under `cfg(test)` in this crate, and in any
//! crate that turns on the `test-sandbox` feature from its dev-dependencies (lumap-app does),
//! the folders answered when nothing overrides them are inside a temporary folder of this test
//! process. So a test that forgets to point lumap elsewhere cannot overwrite or delete the
//! show computer's draft or settings, and cannot pass or fail by what is on that machine.

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

/// True in a test build: the folders below then answer [`sandbox_root`], never the real ones.
pub const TEST_SANDBOX: bool = cfg!(any(test, feature = "test-sandbox"));

/// The start of every sandbox folder's name; the process id follows.
const SANDBOX_PREFIX: &str = "lumap-test-sandbox-";
/// The file in a sandbox its process holds locked for as long as it lives. The system lets go
/// of the lock when the process ends, however it ends, so an unlocked marker is a dead run.
const ALIVE: &str = ".alive";
/// A sandbox with no marker (made before markers existed) is left this long after it last
/// changed, in case an older build is still using it.
const UNMARKED_GRACE: Duration = Duration::from_hours(24);

/// This process's sandbox and the open, locked marker that says it is alive.
static SANDBOX: OnceLock<(PathBuf, Option<Held>)> = OnceLock::new();

/// The temporary folder a test build keeps everything in, one per test process.
///
/// The first call removes the sandboxes of test processes that have ended, then makes this
/// one's and locks its marker. Nothing removes a sandbox when its own process ends: the
/// standard library runs nothing at exit and a test binary leaves through `process::exit`, so
/// the next test run on the machine clears it instead.
#[must_use]
pub fn sandbox_root() -> PathBuf {
    SANDBOX
        .get_or_init(|| {
            let temp = std::env::temp_dir();
            let root = temp.join(format!("{SANDBOX_PREFIX}{}", std::process::id()));
            sweep_stale_sandboxes(&temp, &root, SystemTime::now());
            (root.clone(), hold_alive(&root))
        })
        .0
        .clone()
}

/// Makes `root` and locks its marker, keeping the file open so the lock lasts.
fn hold_alive(root: &Path) -> Option<Held> {
    hold_lock(&root.join(ALIVE)).ok()
}

/// A lock taken by [`hold_lock`], held until this is dropped.
#[derive(Debug)]
#[must_use = "the lock is let go when this is dropped"]
pub struct Held(File);

impl Drop for Held {
    /// Unlocks, and does not only close the file: a program being started on another thread has a
    /// copy of it for a moment, and closing ours alone would leave the lock with that copy.
    fn drop(&mut self) {
        // Failing that, the lock goes with the last copy, when the file closes.
        let _ = self.0.unlock();
    }
}

/// Opens the marker file at `path` (making it and its folder when missing) and takes the
/// system's exclusive lock on it, without waiting. The lock lasts until the returned [`Held`]
/// is dropped, and the system lets go of it when the process ends, however it ends: a crash, a
/// `process::exit` or being killed. So a locked marker is a live process, never a leftover.
///
/// The file is opened the way the standard library opens every file, not handed down to
/// programs this process starts, so a child (ffmpeg, a restarted lumap) never keeps it. For the
/// moment before a child's program runs it does have a copy, which is why [`Held`] unlocks.
///
/// # Errors
///
/// [`std::fs::TryLockError::WouldBlock`] while another open file holds the lock (another
/// process, or another handle of this one), and [`std::fs::TryLockError::Error`] when the
/// folder or file cannot be made or opened.
pub fn hold_lock(path: &Path) -> Result<Held, std::fs::TryLockError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(std::fs::TryLockError::Error)?;
    }
    let marker = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(std::fs::TryLockError::Error)?;
    marker.try_lock()?;
    Ok(Held(marker))
}

/// Removes every sandbox in `temp` but `own` whose process has ended: its marker is not
/// locked, or it has no marker and has not changed for `UNMARKED_GRACE` before `now`. A
/// sandbox whose marker is locked belongs to a live process and is never touched, however
/// old; a process id the system has reused does not matter, since only the lock is asked.
pub fn sweep_stale_sandboxes(temp: &Path, own: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(temp) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(SANDBOX_PREFIX));
        if !ours || path == own || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if stale(&path, now) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

/// True when the sandbox at `path` belongs to no live process.
fn stale(path: &Path, now: SystemTime) -> bool {
    match File::open(path.join(ALIVE)) {
        // The lock is dropped with the file at the end of this arm, before anything is removed.
        Ok(marker) => marker.try_lock().is_ok(),
        Err(_) => std::fs::metadata(path)
            .and_then(|m| m.modified())
            .is_ok_and(|changed| {
                now.duration_since(changed)
                    .is_ok_and(|age| age >= UNMARKED_GRACE)
            }),
    }
}

/// The folder settings, the draft and the saved spots live in: `override_dir` when given
/// (`LUMAP_CONFIG_DIR`), else the platform config folder's `lumap`, or the sandbox's `config`
/// in a test build.
#[must_use]
pub fn config_dir_in(override_dir: Option<OsString>) -> Option<PathBuf> {
    config_dir_with(override_dir, TEST_SANDBOX)
}

/// [`config_dir_in`] with the test-build switch passed in, so both answers are testable.
#[must_use]
pub fn config_dir_with(override_dir: Option<OsString>, sandboxed: bool) -> Option<PathBuf> {
    match override_dir {
        Some(d) => Some(PathBuf::from(d)),
        None if sandboxed => Some(sandbox_root().join("config")),
        None => Some(dirs::config_dir()?.join("lumap")),
    }
}

/// The platform's local data folder (`%LOCALAPPDATA%` on Windows), or the sandbox's `data`
/// in a test build. Callers add `lumap` and their own folder below it.
#[must_use]
pub fn local_data_dir() -> Option<PathBuf> {
    local_data_dir_with(TEST_SANDBOX)
}

/// [`local_data_dir`] with the test-build switch passed in.
#[must_use]
pub fn local_data_dir_with(sandboxed: bool) -> Option<PathBuf> {
    if sandboxed {
        Some(sandbox_root().join("data"))
    } else {
        dirs::data_local_dir()
    }
}

/// The person's documents folder, where a live show with no file is saved, or the sandbox's
/// `documents` in a test build.
#[must_use]
pub fn documents_dir() -> Option<PathBuf> {
    if TEST_SANDBOX {
        Some(sandbox_root().join("documents"))
    } else {
        dirs::document_dir()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_test_build_never_answers_the_real_folders() {
        const { assert!(TEST_SANDBOX, "this crate's own tests are sandboxed") };
        let root = sandbox_root();
        assert!(root.starts_with(std::env::temp_dir()));
        assert_eq!(config_dir_in(None), Some(root.join("config")));
        assert_eq!(local_data_dir(), Some(root.join("data")));
        assert_eq!(documents_dir(), Some(root.join("documents")));
        assert!(crate::lab::lab_dir().starts_with(&root));
        if let Some(real) = dirs::config_dir() {
            assert!(!config_dir_in(None).unwrap().starts_with(real.join("lumap")));
        }
        let settings = crate::settings::settings_path().unwrap();
        assert!(
            settings.starts_with(&root) || std::env::var_os("LUMAP_CONFIG_DIR").is_some(),
            "settings resolve inside the sandbox: {}",
            settings.display()
        );
        let draft = crate::autosave::draft_autosave_path().unwrap();
        assert_eq!(
            draft.parent(),
            settings.parent(),
            "the draft sits beside them"
        );
    }

    #[test]
    fn this_process_holds_its_own_sandbox_alive() {
        let root = sandbox_root();
        assert!(root.join(ALIVE).is_file());
        assert!(!stale(&root, SystemTime::now()), "our marker is locked");
        assert!(
            !stale(&root, SystemTime::now() + 2 * UNMARKED_GRACE),
            "a locked marker is never stale, however old"
        );
        assert_eq!(sandbox_root(), root, "one sandbox per process");
    }

    #[test]
    fn only_sandboxes_of_ended_processes_are_swept() {
        let temp = tempfile::tempdir().unwrap();
        let make = |name: &str, marker: bool| {
            let dir = temp.path().join(name);
            std::fs::create_dir_all(dir.join("config")).unwrap();
            if marker {
                std::fs::write(dir.join(ALIVE), b"").unwrap();
            }
            dir
        };
        let dead = make("lumap-test-sandbox-11", true);
        let live = make("lumap-test-sandbox-22", true);
        let unmarked = make("lumap-test-sandbox-33", false);
        let own = make("lumap-test-sandbox-44", true);
        let other = make("someone-elses-folder", true);
        std::fs::write(temp.path().join("lumap-test-sandbox-55"), b"a file").unwrap();
        // Another process would hold this lock; an open file of our own holds it the same way.
        let holder = File::options().write(true).open(live.join(ALIVE)).unwrap();
        holder.try_lock().unwrap();

        sweep_stale_sandboxes(temp.path(), &own, SystemTime::now());
        assert!(!dead.exists(), "an unlocked marker is an ended run");
        assert!(live.exists(), "a locked marker is a live run");
        assert!(unmarked.exists(), "an unmarked sandbox gets its grace");
        assert!(own.exists(), "never our own");
        assert!(other.exists(), "never another folder");
        assert!(temp.path().join("lumap-test-sandbox-55").is_file());

        sweep_stale_sandboxes(temp.path(), &own, SystemTime::now() + 2 * UNMARKED_GRACE);
        assert!(!unmarked.exists(), "an old unmarked sandbox goes");
        assert!(live.exists(), "a live run is kept however old");
        drop(holder);
        sweep_stale_sandboxes(temp.path(), &own, SystemTime::now());
        assert!(!live.exists(), "once its process lets go it is swept");
        assert!(own.exists());
        sweep_stale_sandboxes(&temp.path().join("missing"), &own, SystemTime::now());
    }

    #[test]
    fn a_held_lock_turns_the_next_one_away_until_it_is_let_go() {
        let marker = sandbox_root()
            .join("hold-lock-test")
            .join("deep")
            .join("x.lock");
        let first = hold_lock(&marker).unwrap();
        assert!(marker.is_file(), "the marker and its folders are made");
        assert!(matches!(
            hold_lock(&marker),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        drop(first);
        let again = hold_lock(&marker).unwrap();
        drop(again);
        // A folder that cannot be made is an error, not a lock held by somebody.
        let blocked = sandbox_root().join("hold-lock-file");
        std::fs::write(&blocked, b"a file").unwrap();
        assert!(matches!(
            hold_lock(&blocked.join("x.lock")),
            Err(std::fs::TryLockError::Error(_))
        ));
    }

    #[test]
    fn a_lock_let_go_is_free_although_a_program_just_started_has_a_copy_of_its_file() {
        let marker = sandbox_root().join("copied-lock-test").join("x.lock");
        let held = hold_lock(&marker).unwrap();
        // What a program being started has until it runs: another handle on the same open file.
        let copy = held.0.try_clone().unwrap();
        assert!(matches!(
            hold_lock(&marker),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        drop(held);
        let next = hold_lock(&marker).unwrap();
        // The copy going takes nothing from whoever holds it now.
        drop(copy);
        assert!(hold_lock(&marker).is_err());
        drop(next);
    }

    #[test]
    fn an_override_wins_and_a_real_build_answers_the_platform_folders() {
        let dir = tempfile::tempdir().unwrap();
        let given = Some(dir.path().as_os_str().to_owned());
        assert_eq!(
            config_dir_with(given.clone(), true),
            Some(dir.path().into())
        );
        assert_eq!(config_dir_with(given, false), Some(dir.path().into()));
        assert_eq!(
            config_dir_with(None, false),
            dirs::config_dir().map(|d| d.join("lumap"))
        );
        assert_eq!(local_data_dir_with(false), dirs::data_local_dir());
    }
}
