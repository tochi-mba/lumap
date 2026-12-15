//! Crash-safe autosave.
//!
//! While a project is dirty the editor writes `<project>.autosave` on an interval, atomically.
//! On the next open, an autosave newer than the project file is offered for recovery and
//! deleted on a clean save.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Default interval between autosaves.
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(10);

/// Sibling autosave path for a project file.
pub fn autosave_path(project: &Path) -> PathBuf {
    let mut name = project
        .file_name()
        .map(std::ffi::OsStr::to_os_string)
        .unwrap_or_default();
    name.push(".autosave");
    project.with_file_name(name)
}

/// Returns the autosave path when one exists and is newer than the project file (or the
/// project file does not exist at all).
pub fn recoverable(project: &Path) -> Option<PathBuf> {
    let auto = autosave_path(project);
    let auto_meta = std::fs::metadata(&auto).ok()?;
    match std::fs::metadata(project) {
        Ok(meta) => {
            let (Ok(a), Ok(p)) = (auto_meta.modified(), meta.modified()) else {
                return Some(auto);
            };
            (a > p).then_some(auto)
        }
        Err(_) => Some(auto),
    }
}

/// Removes the autosave after a clean save. Missing files are not an error.
pub fn discard(project: &Path) {
    remove(&autosave_path(project));
}

/// Removes an autosave file. One that is missing is not an error; one that will not go is said
/// in the log, as it will be offered again.
pub fn remove(autosave: &Path) {
    match std::fs::remove_file(autosave) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("the autosave could not be deleted: {e}");
        }
        _ => {}
    }
}

/// Pure helper computing the draft autosave path next to `settings`.
pub fn draft_autosave_path_from(settings: Option<PathBuf>) -> Option<PathBuf> {
    Some(settings?.with_file_name("draft.lumap.toml.autosave"))
}

/// Autosave path for an untitled (not-yet-saved) show inside the config directory.
pub fn draft_autosave_path() -> Option<PathBuf> {
    draft_autosave_path_from(crate::settings::settings_path())
}

/// Returns `Some(path)` if `path` exists as a regular file.
#[cfg(test)]
pub fn recoverable_draft_at(path: &Path) -> Option<PathBuf> {
    path.is_file().then(|| path.to_path_buf())
}

/// Returns the untitled draft autosave path if one exists on disk.
pub fn recoverable_draft() -> Option<PathBuf> {
    let path = draft_autosave_path()?;
    path.is_file().then_some(path)
}

/// Timer that says when the next autosave is due.
#[derive(Debug, Clone)]
pub struct Autosave {
    interval: Duration,
    last: Instant,
}

impl Autosave {
    /// Creates a timer that first fires `interval` from now.
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: Instant::now(),
        }
    }

    /// True when an autosave should happen now. Only dirty projects are ever due.
    pub fn due(&self, dirty: bool, now: Instant) -> bool {
        dirty && now.duration_since(self.last) >= self.interval
    }

    /// Time left until the next autosave, zero when already due.
    pub fn due_in(&self, now: Instant) -> Duration {
        self.interval.saturating_sub(now.duration_since(self.last))
    }

    /// Records that a save (auto or manual) happened at `now`.
    pub fn mark_saved(&mut self, now: Instant) {
        self.last = now;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn paths() {
        assert_eq!(
            autosave_path(Path::new("/shows/a.lumap.toml")),
            PathBuf::from("/shows/a.lumap.toml.autosave")
        );
        assert_eq!(
            autosave_path(Path::new("a.toml")),
            PathBuf::from("a.toml.autosave")
        );
    }

    #[test]
    fn timer() {
        let start = Instant::now();
        let mut a = Autosave::new(Duration::from_secs(10));
        a.mark_saved(start);
        assert!(!a.due(true, start));
        assert!(!a.due(true, start + Duration::from_secs(9)));
        assert!(a.due(true, start + Duration::from_secs(11)));
        assert!(
            !a.due(false, start + Duration::from_mins(1)),
            "clean projects never autosave"
        );
        let left = a.due_in(start + Duration::from_secs(4));
        assert_eq!(left, Duration::from_secs(6));
        assert_eq!(a.due_in(start + Duration::from_secs(40)), Duration::ZERO);
        a.mark_saved(start + Duration::from_secs(11));
        assert!(!a.due(true, start + Duration::from_secs(15)));
        assert!(a.due(true, start + Duration::from_secs(22)));
    }

    #[test]
    fn recovery_detection() {
        use std::time::SystemTime;
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("show.lumap.toml");
        assert_eq!(recoverable(&project), None, "nothing to recover");
        let auto = autosave_path(&project);
        demo_project().save(&auto).unwrap();
        assert_eq!(
            recoverable(&project),
            Some(auto.clone()),
            "autosave without a project file"
        );
        // Project saved after the autosave wins (deterministic mtimes via set_modified).
        let t_old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let t_mid = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_010);
        let t_new = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_020);
        demo_project().save(&project).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&auto)
            .unwrap()
            .set_modified(t_old)
            .unwrap();
        std::fs::File::options()
            .write(true)
            .open(&project)
            .unwrap()
            .set_modified(t_mid)
            .unwrap();
        assert_eq!(recoverable(&project), None);
        // Autosave written again after the project is offered.
        std::fs::File::options()
            .write(true)
            .open(&auto)
            .unwrap()
            .set_modified(t_new)
            .unwrap();
        assert_eq!(recoverable(&project), Some(auto.clone()));
        discard(&project);
        assert!(!auto.exists());
        discard(&project);
    }

    #[test]
    fn draft_autosave_roundtrip_and_discard() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.toml");
        let draft = draft_autosave_path_from(Some(settings)).unwrap();
        assert_eq!(draft, dir.path().join("draft.lumap.toml.autosave"));
        assert_eq!(recoverable_draft_at(&draft), None);
        demo_project().save(&draft).unwrap();
        assert_eq!(recoverable_draft_at(&draft), Some(draft.clone()));
        let _ = std::fs::remove_file(&draft);
        assert_eq!(recoverable_draft_at(&draft), None);
        assert_eq!(draft_autosave_path_from(None), None);
    }
}
