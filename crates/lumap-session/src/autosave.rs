//! Crash-safe autosave.
//!
//! While a project is dirty the editor writes `<project>.autosave` on an interval, atomically.
//! On the next open, an autosave that holds something else than the project file is offered for
//! recovery. It is deleted on a clean save.
//!
//! Save As onto another show's file does not delete that file's autosave, which another window
//! or an earlier run wrote and may be the only copy of its edits: it is set aside as
//! `<project>.replaced.autosave` (see [`set_aside`]) and offered at the next open of that file,
//! said as the work of the show the file held before it was replaced.

use lumap_core::project::Project;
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

/// How many autosaves set aside for one file are kept and looked for.
const ASIDE_MAX: u32 = 20;

/// Returns the autosave path when one exists and holds another show than the project file does
/// (or the project file cannot be read). Their contents are compared and not their times: a
/// live show writes its projectors' settings into the project file by itself, which makes that
/// file the newer one without the edits nobody saved. An autosave with nothing of its own is
/// deleted, so nobody is asked about it. With none beside the file, the first autosave set aside
/// when another show was saved over it ([`replaced_path`]) is offered, by the same rule.
pub fn recoverable(project: &Path) -> Option<PathBuf> {
    offered(project, autosave_path(project)).or_else(|| {
        (1..=ASIDE_MAX)
            .map(|n| replaced_path(project, n))
            .find_map(|aside| offered(project, aside))
    })
}

/// `auto` when it is a file holding another show than `project` does; one with nothing of its
/// own is deleted.
fn offered(project: &Path, auto: PathBuf) -> Option<PathBuf> {
    if !auto.is_file() {
        return None;
    }
    let kept = match Project::load(&auto) {
        Ok(kept) => kept,
        Err(e) => {
            // Nothing to bring back, so nothing to offer; the file stays, for a person to look at.
            log::warn!("the autosave {} cannot be read: {e}", auto.display());
            return None;
        }
    };
    if Project::load(project).is_ok_and(|saved| saved == kept) {
        remove(&auto);
        return None;
    }
    Some(auto)
}

/// The `n`th name an autosave of `project` is set aside under when another show is saved over
/// that file: `<project>.replaced.autosave`, then `<project>.replaced-2.autosave` and on.
pub fn replaced_path(project: &Path, n: u32) -> PathBuf {
    let mut name = project
        .file_name()
        .map(std::ffi::OsStr::to_os_string)
        .unwrap_or_default();
    if n <= 1 {
        name.push(".replaced.autosave");
    } else {
        name.push(format!(".replaced-{n}.autosave"));
    }
    project.with_file_name(name)
}

/// True when `auto` is an autosave of `project` set aside because another show was saved over
/// that file: what it holds is the work of the show the file held before, not of the one in it.
pub fn is_replaced(project: &Path, auto: &Path) -> bool {
    (1..=ASIDE_MAX).any(|n| replaced_path(project, n) == auto)
}

/// Sets aside the autosave beside `project` once another show has been saved over that file.
/// It was not written for the show now in the file, and may be the only copy of the edits of
/// the one that was there (`before`, as it was read just before the save; `None` when there
/// was none or it could not be read). One that holds nothing `before` did not goes. Any other
/// is moved to the first free [`replaced_path`], keeping its time, so the next open of the file
/// offers it and says whose it is; one that cannot be moved stays where it is. It is never
/// deleted. Returns where it went.
pub fn set_aside(project: &Path, before: Option<&Project>) -> Option<PathBuf> {
    let auto = autosave_path(project);
    if !auto.is_file() {
        return None;
    }
    if before.is_some_and(|b| Project::load(&auto).is_ok_and(|kept| kept == *b)) {
        remove(&auto);
        return None;
    }
    let Some(aside) = (1..=ASIDE_MAX)
        .map(|n| replaced_path(project, n))
        .find(|p| !p.exists())
    else {
        log::warn!(
            "the autosave {} stays where it is: {ASIDE_MAX} are already set aside beside it",
            auto.display()
        );
        return None;
    };
    match std::fs::rename(&auto, &aside) {
        Ok(()) => Some(aside),
        Err(e) => {
            log::warn!(
                "the autosave {} could not be set aside: {e}",
                auto.display()
            );
            None
        }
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
    fn set_aside_names() {
        let show = Path::new("/shows/a.lumap.toml");
        assert_eq!(
            replaced_path(show, 1),
            PathBuf::from("/shows/a.lumap.toml.replaced.autosave")
        );
        assert_eq!(
            replaced_path(show, 3),
            PathBuf::from("/shows/a.lumap.toml.replaced-3.autosave")
        );
        assert!(is_replaced(show, &replaced_path(show, 2)));
        assert!(!is_replaced(show, &autosave_path(show)));
        assert!(!is_replaced(
            Path::new("/shows/b.lumap.toml"),
            &replaced_path(show, 1)
        ));
    }

    #[test]
    fn set_aside_never_deletes_what_holds_edits() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("show.lumap.toml");
        assert_eq!(set_aside(&project, None), None, "nothing beside it");
        let auto = autosave_path(&project);
        // One that cannot be read is still somebody's: it is moved, not deleted.
        std::fs::write(&auto, "not a show").unwrap();
        let first = set_aside(&project, Some(&demo_project())).unwrap();
        assert_eq!(std::fs::read(&first).unwrap(), b"not a show");
        // No show was there before: what it holds is kept.
        demo_project().save(&auto).unwrap();
        assert_eq!(set_aside(&project, None), Some(replaced_path(&project, 2)));
        assert!(!auto.exists());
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
        // An autosave with nothing of its own goes without a question.
        demo_project().save(&project).unwrap();
        assert_eq!(recoverable(&project), None);
        assert!(!auto.exists());
        // One with edits is offered, also when the project file was written after it.
        let mut edited = demo_project();
        edited.master = 0.3;
        edited.save(&auto).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&auto)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        assert_eq!(recoverable(&project), Some(auto.clone()));
        // One that cannot be read is not offered, and not deleted.
        std::fs::write(&auto, "not a show").unwrap();
        assert_eq!(recoverable(&project), None);
        assert!(auto.exists());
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
