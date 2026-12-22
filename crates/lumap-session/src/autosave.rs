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
use std::cell::LazyCell;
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
    // This process is in the name too: a live show writes into another lumap's autosave under
    // that one's id (`save_keeping_mark`), and the two must never write one temporary file.
    let tmp = dir.join(format!(".{name}.tmp-{}-{by}", std::process::id()));
    let written = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    if let Err(e) = written.and_then(|()| std::fs::rename(&tmp, auto)) {
        // Half a file on a full disk goes too: it would only take room.
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Writes `project` over `file` keeping the mark the file had: an autosave stays the work of
/// the editor that wrote it; a show's own file (no mark) is saved as any show is, but without
/// waiting for one another program holds, as this is called while a show runs.
pub fn save_keeping_mark(project: &Project, file: &Path) -> Result<(), ProjectError> {
    match written_by(file) {
        Some(by) => write(project, file, &by),
        None => project.save_at_once(file),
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
/// then the first set aside because another editor saved this file ([`other_path`]). One kept in
/// lumap's own folder because the show's folder could not be written ([`safety_copies`]) is
/// offered like the one beside the file, and before it when it was written later.
pub fn recoverable(project: &Path) -> Option<PathBuf> {
    // Read once at most, and only when there is something to compare it with: the folder of the
    // show may be one that takes long to say that it is away.
    let saved = LazyCell::new(|| Project::load(project).ok());
    let beside = offered(&saved, autosave_path(project));
    safety_copies(project)
        .filter_map(|kept| offered(&saved, kept))
        .fold(beside, |best, kept| newer(best, Some(kept)))
        .or_else(|| {
            (1..=ASIDE_MAX)
                .map(|n| replaced_path(project, n))
                .chain((1..=ASIDE_MAX).map(|n| other_path(project, n)))
                .find_map(|aside| offered(&saved, aside))
        })
}

/// The one of two autosaves on offer that was written last: the one in lumap's own folder was
/// written because the one beside the show no longer could be, so it holds the later work.
fn newer(beside: Option<PathBuf>, own_folder: Option<PathBuf>) -> Option<PathBuf> {
    let written = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match (beside, own_folder) {
        (Some(b), Some(o)) if written(&o) >= written(&b) => Some(o),
        (beside, own_folder) => beside.or(own_folder),
    }
}

/// The folder in lumap's own folder where a show's safety copy is kept while the folder of the
/// show cannot be written.
pub const FALLBACK_DIR: &str = "safety-copies";

/// Where the autosave of `project` is kept when it cannot be written beside the show: in
/// lumap's own folder, under the file's name and a number made from where the file is, so two
/// shows of one name in two folders never share one. `None` when lumap has no folder.
pub fn fallback_path(project: &Path) -> Option<PathBuf> {
    fallback_path_from(crate::settings::settings_path(), project)
}

/// Every name a safety copy of `project` may have in lumap's own folder: [`fallback_path`], then
/// the same with `-2`, `-3` and on. A copy that is somebody's (opened in place of a show that does
/// not open, on offer, or another window's) is never written over: the next one takes the first
/// name that is free.
pub fn safety_copies(project: &Path) -> impl Iterator<Item = PathBuf> {
    let first = fallback_path(project);
    (1..=ASIDE_MAX).filter_map(move |n| {
        let first = first.as_ref()?;
        if n == 1 {
            return Some(first.clone());
        }
        let name = first.file_name()?.to_string_lossy();
        let stem = name.strip_suffix(".autosave")?;
        Some(first.with_file_name(format!("{stem}-{n}.autosave")))
    })
}

/// Writes `file`, marked as written by the editor `by`, as a new safety copy of the show at
/// `project`, under the first name nobody has. The name is taken by making the file, which only
/// one lumap can do: two windows that look at the same moment never get the same one, so neither
/// writes over the other's copy. `Ok(None)` when lumap has no folder or every name is taken.
pub fn write_new_safety_copy(
    file: &Project,
    project: &Path,
    by: &str,
) -> Result<Option<PathBuf>, ProjectError> {
    let Some(dir) = fallback_path(project).and_then(|p| p.parent().map(Path::to_path_buf)) else {
        return Ok(None);
    };
    std::fs::create_dir_all(dir)?;
    let mut free = None;
    for copy in safety_copies(project) {
        match std::fs::File::create_new(&copy) {
            Ok(_) => {
                free = Some(copy);
                break;
            }
            // Somebody's (Windows says "access denied" of a folder in the way).
            Err(_) if copy.symlink_metadata().is_ok() => {}
            Err(e) => return Err(e.into()),
        }
    }
    let Some(copy) = free else {
        return Ok(None);
    };
    if let Err(e) = write(file, &copy, by) {
        // Only the empty file made above, to hold the name.
        remove(&copy);
        return Err(e);
    }
    Ok(Some(copy))
}

/// True when lumap's own folder holds a safety copy of `project`. The show's folder is not asked.
pub fn has_safety_copy(project: &Path) -> bool {
    safety_copies(project).any(|copy| copy.is_file())
}

/// Every place this show's autosave is written to: beside it, and in lumap's own folder.
pub fn written_places(project: &Path) -> impl Iterator<Item = PathBuf> {
    std::iter::once(autosave_path(project)).chain(safety_copies(project))
}

/// [`fallback_path`] beside the settings file `settings`.
pub fn fallback_path_from(settings: Option<PathBuf>, project: &Path) -> Option<PathBuf> {
    let whole = std::path::absolute(project).unwrap_or_else(|_| project.to_path_buf());
    // FNV-1a: the same number in every build of lumap, which the standard hasher does not
    // promise.
    let place = whole
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    let name = project.file_name()?.to_string_lossy();
    Some(
        settings?
            .with_file_name(FALLBACK_DIR)
            .join(format!("{name}.{place:016x}.autosave")),
    )
}

/// `auto` when it is a file holding another show than the show's own file does (`saved`, `None`
/// when that cannot be read); one with nothing of its own is deleted.
fn offered<F: FnOnce() -> Option<Project>>(
    saved: &LazyCell<Option<Project>, F>,
    auto: PathBuf,
) -> Option<PathBuf> {
    // An empty file only holds a name (`write_new_safety_copy`): lumap stopped before it wrote the
    // copy, or another window is about to. It would read as a show with nothing in it.
    if !std::fs::metadata(&auto).is_ok_and(|m| m.is_file() && m.len() > 0) {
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
    if matches!(&**saved, Some(show) if *show == kept) {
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
            written_places(show)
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

/// The first wait after an autosave fails.
pub const FIRST_RETRY: Duration = Duration::from_secs(5);

/// The longest wait between tries of an autosave that keeps failing.
pub const LONGEST_RETRY: Duration = Duration::from_mins(5);

/// How long to wait before trying again what keeps failing: [`FIRST_RETRY`], then twice as long
/// each time, [`LONGEST_RETRY`] at most.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Backoff {
    wait: Option<Duration>,
}

impl Backoff {
    /// Another failure: the wait before the next try.
    pub fn step(&mut self) -> Duration {
        let wait = self
            .wait
            .map_or(FIRST_RETRY, |w| (w * 2).min(LONGEST_RETRY));
        self.wait = Some(wait);
        wait
    }

    /// The wait now in force; `None` when nothing has failed.
    pub fn wait(&self) -> Option<Duration> {
        self.wait
    }
}

/// Timer that says when the next autosave is due.
#[derive(Debug, Clone)]
pub struct Autosave {
    interval: Duration,
    last: Instant,
    /// The waits between tries while no autosave can be written anywhere.
    failing: Backoff,
}

impl Autosave {
    /// Creates a timer that first fires `interval` from now.
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: Instant::now(),
            failing: Backoff::default(),
        }
    }

    /// The time between two tries: the interval, or the wait after a failure.
    fn pause(&self) -> Duration {
        self.failing.wait().unwrap_or(self.interval)
    }

    /// True when an autosave should happen now. Only dirty projects are ever due.
    pub fn due(&self, dirty: bool, now: Instant) -> bool {
        dirty && now.saturating_duration_since(self.last) >= self.pause()
    }

    /// Time left until the next autosave, zero when already due.
    pub fn due_in(&self, now: Instant) -> Duration {
        self.pause()
            .saturating_sub(now.saturating_duration_since(self.last))
    }

    /// Records that a save (auto or manual) happened at `now`.
    pub fn mark_saved(&mut self, now: Instant) {
        self.last = now;
        self.failing = Backoff::default();
    }

    /// Records that an autosave failed at `now`, so the next is not tried on the next frame but
    /// after a wait that doubles from [`FIRST_RETRY`] to [`LONGEST_RETRY`]. Returns that wait.
    pub fn mark_failed(&mut self, now: Instant) -> Duration {
        self.last = now;
        self.failing.step()
    }

    /// True while the last autosave failed and nothing has been saved since.
    pub fn failing(&self) -> bool {
        self.failing.wait().is_some()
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
    fn windows_that_look_for_a_name_at_once_never_share_a_safety_copy() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("show.lumap.toml");
        let start = std::sync::Barrier::new(8);
        let copies: Vec<PathBuf> = std::thread::scope(|s| {
            let windows: Vec<_> = (0..8)
                .map(|n| {
                    let (show, start) = (&show, &start);
                    s.spawn(move || {
                        let mut work = demo_project();
                        work.name = format!("window {n}");
                        start.wait();
                        write_new_safety_copy(&work, show, &format!("w{n}"))
                            .unwrap()
                            .unwrap()
                    })
                })
                .collect();
            windows.into_iter().map(|w| w.join().unwrap()).collect()
        });
        for (n, copy) in copies.iter().enumerate() {
            assert_eq!(Project::load(copy).unwrap().name, format!("window {n}"));
            assert_eq!(written_by(copy).unwrap(), format!("w{n}"));
        }
        // A name taken a moment before the power went is no show, and hides none.
        let empty = safety_copies(&show).nth(8).unwrap();
        std::fs::write(&empty, "").unwrap();
        let on_offer = recoverable(&show).unwrap();
        assert!(copies.contains(&on_offer), "{}", on_offer.display());
        // With every name taken there is no room, and nothing is written over.
        for taken in safety_copies(&show).filter(|c| !c.exists()) {
            std::fs::write(taken, "somebody's").unwrap();
        }
        let more = write_new_safety_copy(&demo_project(), &show, "late").unwrap();
        assert_eq!(more, None);
        for copy in safety_copies(&show) {
            std::fs::remove_file(copy).unwrap();
        }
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
    fn a_failing_autosave_waits_longer_each_time() {
        let start = Instant::now();
        let mut a = Autosave::new(Duration::from_secs(10));
        let mut now = start;
        let mut waits = Vec::new();
        for _ in 0..9 {
            let wait = a.mark_failed(now);
            assert!(a.failing());
            assert!(!a.due(true, now + wait.saturating_sub(Duration::from_millis(1))));
            assert_eq!(a.due_in(now), wait);
            now += wait;
            assert!(a.due(true, now));
            waits.push(wait.as_secs());
        }
        assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300, 300]);
        // One that works puts the usual interval back.
        a.mark_saved(now);
        assert!(!a.failing());
        assert!(!a.due(true, now + Duration::from_secs(9)));
        assert!(a.due(true, now + Duration::from_secs(10)));
        assert_eq!(a.mark_failed(now), FIRST_RETRY, "and starts over");
    }

    #[test]
    fn the_copy_in_lumaps_own_folder_has_a_name_of_its_own() {
        let settings = Some(PathBuf::from("/config/lumap/settings.toml"));
        let a =
            fallback_path_from(settings.clone(), Path::new("/shows/a/show.lumap.toml")).unwrap();
        let b =
            fallback_path_from(settings.clone(), Path::new("/shows/b/show.lumap.toml")).unwrap();
        assert_ne!(a, b, "two shows of one name");
        assert_eq!(a.parent(), Some(Path::new("/config/lumap/safety-copies")));
        let name = a.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("show.lumap.toml."), "{name}");
        assert!(name.ends_with(".autosave"), "{name}");
        assert_eq!(
            fallback_path_from(settings, Path::new("/shows/a/show.lumap.toml")),
            Some(a),
            "the same every time"
        );
        assert_eq!(fallback_path_from(None, Path::new("/shows/a.toml")), None);
    }

    #[test]
    fn recovery_finds_the_copy_in_lumaps_own_folder() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("show.lumap.toml");
        demo_project().save(&project).unwrap();
        let kept = fallback_path(&project).unwrap();
        let mut edited = demo_project();
        edited.master = 0.3;
        write(&edited, &kept, "one").unwrap();
        assert_eq!(recoverable(&project), Some(kept.clone()));
        // With an older one beside the show too, the later work is the one offered.
        let beside = autosave_path(&project);
        edited.master = 0.6;
        write(&edited, &beside, "one").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&beside)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        assert_eq!(recoverable(&project), Some(kept.clone()));
        assert!(with_autosaves(vec![project.clone()]).contains(&kept));
        // One that holds what the file holds goes without a question.
        write(&demo_project(), &kept, "one").unwrap();
        remove(&beside);
        assert_eq!(recoverable(&project), None);
        assert!(!kept.exists());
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
