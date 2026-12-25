//! Crash-safe autosave.
//!
//! While a project is dirty the editor writes `<project>.autosave` on an interval, atomically.
//! On the next open, an autosave that holds something else than the project file is offered for
//! recovery. It is deleted on a clean save by the editor that wrote it.
//!
//! Save As onto another show's file does not delete that file's autosave, which another window
//! or an earlier run wrote and may be the only copy of its edits: it is set aside as
//! `<project>.replaced.autosave` (see [`set_aside`]) and offered at the next open of that file,
//! said as the work of the show the file held before it was replaced.
//!
//! Each editor marks the autosaves it writes with an id of its own ([`writer_id`], a comment on
//! the first line, see [`write()`]), so two windows or two lumaps on one show can tell whose an
//! autosave is. A save removes only the ones its editor wrote (or brought back); one another
//! editor wrote is kept, set aside as `<project>.other.autosave` (see [`keep_aside`]) so the
//! saving editor's next autosave does not write over it, and offered at the next open.

use lumap_core::project::{Project, ProjectError};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// What the first line of an autosave starts with, followed by the id of the editor that wrote
/// it. A TOML comment, so the file opens as a show like any other.
const MARK: &str = "# lumap autosave written by ";

/// A new id for one editor's autosaves: this process, the time it was made and a count, so no
/// other window of this lumap and no other lumap on this computer has the same one.
pub fn writer_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{}-{nanos}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// The id of the editor that wrote the autosave `auto`; `None` when it has no mark (an older
/// lumap wrote it, or a person) or cannot be read.
pub fn written_by(auto: &Path) -> Option<String> {
    let text = std::fs::read_to_string(auto).ok()?;
    let first = text.lines().next()?;
    let id = first.strip_prefix(MARK)?.trim();
    (!id.is_empty()).then(|| id.to_string())
}

/// Writes `project` to the autosave `auto`, marked as written by the editor `by`, atomically:
/// a sibling file is written and flushed, then renamed over `auto`.
pub fn write(project: &Project, auto: &Path, by: &str) -> Result<(), ProjectError> {
    let text = format!("{MARK}{by}\n{}", project.to_toml()?);
    let dir = auto
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = auto
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.tmp-{by}"));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    if let Err(e) = std::fs::rename(&tmp, auto) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Writes `project` over `file` keeping the mark the file had: an autosave stays the work of
/// the editor that wrote it; a show's own file (no mark) is saved as any show is.
pub fn save_keeping_mark(project: &Project, file: &Path) -> Result<(), ProjectError> {
    match written_by(file) {
        Some(by) => write(project, file, &by),
        None => project.save(file),
    }
}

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
/// when another show was saved over it ([`replaced_path`]) is offered, by the same rule, and
/// then the first set aside because another editor saved this file ([`other_path`]).
pub fn recoverable(project: &Path) -> Option<PathBuf> {
    offered(project, autosave_path(project)).or_else(|| {
        (1..=ASIDE_MAX)
            .map(|n| replaced_path(project, n))
            .chain((1..=ASIDE_MAX).map(|n| other_path(project, n)))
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
    aside_path(project, "replaced", n)
}

/// The `n`th name an autosave of `project` that another editor wrote is set aside under when
/// this editor saves that file: `<project>.other.autosave`, then `<project>.other-2.autosave`
/// and on.
pub fn other_path(project: &Path, n: u32) -> PathBuf {
    aside_path(project, "other", n)
}

/// `<project>.<kind>.autosave` for `n` 1, `<project>.<kind>-<n>.autosave` after.
fn aside_path(project: &Path, kind: &str, n: u32) -> PathBuf {
    let mut name = project
        .file_name()
        .map(std::ffi::OsStr::to_os_string)
        .unwrap_or_default();
    if n <= 1 {
        name.push(format!(".{kind}.autosave"));
    } else {
        name.push(format!(".{kind}-{n}.autosave"));
    }
    project.with_file_name(name)
}

/// True when `auto` is an autosave of `project` set aside because another show was saved over
/// that file: what it holds is the work of the show the file held before, not of the one in it.
pub fn is_replaced(project: &Path, auto: &Path) -> bool {
    (1..=ASIDE_MAX).any(|n| replaced_path(project, n) == auto)
}

/// True when `auto` is an autosave of `project` that another editor wrote, set aside when this
/// file was saved from a different window or lumap.
pub fn is_other(project: &Path, auto: &Path) -> bool {
    (1..=ASIDE_MAX).any(|n| other_path(project, n) == auto)
}

/// Every name an autosave of `project` written by another editor may be set aside under.
pub fn other_paths(project: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    (1..=ASIDE_MAX).map(|n| other_path(project, n))
}

/// Keeps the autosave beside `project`, which another editor wrote, now that this editor has
/// saved the file: one that holds the very show the file now holds goes (nothing of its own),
/// any other (also one that cannot be read) is moved to the first free [`other_path`], keeping
/// its time and its mark, and offered at the next open. An earlier copy set aside from the same
/// editor is replaced by it rather than kept beside it: the newer holds all of that editor's
/// work, so two windows writing in turn never fill the folder. One that cannot be moved stays
/// where it is. It is never deleted for holding something else. Returns where it went.
pub fn keep_aside(project: &Path) -> Option<PathBuf> {
    let auto = autosave_path(project);
    if !auto.is_file() {
        return None;
    }
    if Project::load(&auto).is_ok_and(|kept| Project::load(project).is_ok_and(|s| s == kept)) {
        remove(&auto);
        return None;
    }
    let mark = written_by(&auto);
    let same = mark.and_then(|m| {
        other_paths(project).find(|p| p.is_file() && written_by(p).as_deref() == Some(m.as_str()))
    });
    let Some(aside) = same.or_else(|| other_paths(project).find(|p| !p.exists())) else {
        log::warn!(
            "another window's autosave {} stays where it is: {ASIDE_MAX} are already set aside",
            auto.display()
        );
        return None;
    };
    match std::fs::rename(&auto, &aside) {
        Ok(()) => Some(aside),
        Err(e) => {
            log::warn!(
                "another window's autosave {} could not be set aside: {e}",
                auto.display()
            );
            None
        }
    }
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

/// `shows` and every autosave kept for them (beside each, and set aside), with the draft of a
/// show never saved: all that may name a scan still waiting in the unsaved folder.
pub fn with_autosaves(shows: Vec<PathBuf>) -> Vec<PathBuf> {
    let kept: Vec<PathBuf> = shows
        .iter()
        .flat_map(|show| {
            std::iter::once(autosave_path(show))
                .chain((1..=ASIDE_MAX).map(|n| replaced_path(show, n)))
                .chain(other_paths(show))
        })
        .filter(|auto| auto.is_file())
        .collect();
    shows
        .into_iter()
        .chain(kept)
        .chain(draft_autosave_path())
        .collect()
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
        assert_eq!(
            other_path(show, 2),
            PathBuf::from("/shows/a.lumap.toml.other-2.autosave")
        );
        assert!(is_other(show, &other_path(show, 1)));
        assert!(!is_other(show, &replaced_path(show, 1)));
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
