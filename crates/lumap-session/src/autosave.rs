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

/// First wait after an autosave folder fails (doubles each failure up to [`MAX_BACKOFF`]).
pub const INITIAL_BACKOFF: Duration = Duration::from_secs(5);

/// Longest wait between autosave retries while a folder keeps failing (5 minutes).
pub const MAX_BACKOFF: Duration = Duration::from_mins(5);

/// Plain-English notice shown once when autosaving beside the show fails and the fallback in
/// lumap's own folder succeeded.
pub const FALLBACK_NOTICE: &str = "lumap cannot save a safety copy next to your show: the folder \
    cannot be written (or the disk is full). Your work is still open. The safety copy is now kept \
    in lumap's own folder.";

/// Plain-English notice shown once when neither the show's folder nor lumap's own folder can be
/// written.
pub const BOTH_FAILED_NOTICE: &str = "lumap cannot save a safety copy next to your show or in \
    lumap's own folder: the folder cannot be written (or the disk is full). Your work is still \
    open. Save somewhere else to keep your changes.";

/// Status-line wording when writing a safety copy beside the show works again.
pub const SAVED_STATUS: &str = "Safety copy saved";

/// Button label for picking a different folder from the autosave notice card.
pub const SAVE_SOMEWHERE_ELSE_LABEL: &str = "Save somewhere else...";

/// Button label for retrying autosave immediately from the notice card.
pub const TRY_AGAIN_LABEL: &str = "Try again";

/// Notice returned when a playlist cannot open its next show: names the safety copy if one
/// exists (beside the show or in lumap's own settings folder).
#[must_use]
pub fn missing_show_notice(path: &Path, err: &str) -> String {
    match recoverable(path) {
        Some(auto) => format!(
            "Playlist could not open {}: {err}. A safety copy is kept at {}.",
            path.display(),
            auto.display()
        ),
        None => format!("Playlist could not open {}: {err}", path.display()),
    }
}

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
/// deleted, so nobody is asked about it. With none beside the file, a fallback safety copy in
/// lumap's own settings folder ([`fallback_autosave_path`]) is checked, then the first autosave
/// set aside when another show was saved over it ([`replaced_path`]), and then the first set
/// aside because another editor saved this file ([`other_path`]).
pub fn recoverable(project: &Path) -> Option<PathBuf> {
    offered(project, autosave_path(project))
        .or_else(|| fallback_autosave_path(project).and_then(|fb| offered(project, fb)))
        .or_else(|| {
            fallback_session_paths(project)
                .into_iter()
                .find_map(|fb| offered(project, fb))
        })
        .or_else(|| {
            (1..=ASIDE_MAX)
                .map(|n| replaced_path(project, n))
                .chain((1..=ASIDE_MAX).map(|n| other_path(project, n)))
                .find_map(|aside| offered(project, aside))
        })
}

/// Name of lumap's own fallback safety-copy folder inside the settings directory.
pub const FALLBACK_DIR_NAME: &str = "autosave-fallback";

/// Pure helper computing the fallback autosave folder next to `settings`.
#[must_use]
pub fn fallback_dir_from(settings: Option<PathBuf>) -> Option<PathBuf> {
    Some(settings?.with_file_name(FALLBACK_DIR_NAME))
}

/// True when `path` lives directly inside `dir`.
#[must_use]
pub fn is_in_fallback_dir_of(path: &Path, dir: &Path) -> bool {
    path.parent().is_some_and(|p| p == dir)
}

/// True when `path` lives directly inside lumap's own fallback safety-copy folder.
#[must_use]
pub fn is_in_fallback_dir(path: &Path) -> bool {
    fallback_dir().is_some_and(|dir| is_in_fallback_dir_of(path, &dir))
}

/// Path for a new session-specific safety copy beside `base`, never overwriting `base` or
/// any older copy.
#[must_use]
pub fn session_copy_path(base: &Path, writer_id: &str) -> PathBuf {
    let name = base
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    base.with_file_name(format!("{name}.session-{writer_id}.autosave"))
}

/// Plain-English notice when edits to an opened safety copy are autosaved to a new file beside
/// it in the safety-copies folder (names the folder, never a full path).
#[must_use]
pub fn safety_copy_autosaved_notice(folder_name: &str) -> String {
    format!(
        "Safety copy kept in {folder_name}. Your opened copy is unchanged; use Save As to keep \
         this with your show."
    )
}

/// Fallback safety-copy folder inside lumap's own settings folder (`folders.rs`).
#[must_use]
pub fn fallback_dir() -> Option<PathBuf> {
    fallback_dir_from(crate::settings::settings_path())
}

/// Strips Windows verbatim path prefixes (`\\?\` and `\\?\UNC\`) so canonicalized online paths
/// and unplugged plain paths hash identically on every platform without `cfg(windows)`.
fn strip_verbatim_prefix(path_text: &str) -> String {
    if let Some(rest) = path_text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path_text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        path_text.to_string()
    }
}

/// Deterministic 64-bit FNV-1a key for a show file path (verbatim prefix normalized).
fn path_key(project: &Path) -> String {
    let text = strip_verbatim_prefix(&project.to_string_lossy());
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Computes the fallback safety-copy path in `dir` for `project`:
/// `<dir>/<hash16>-<filename>.autosave`.
#[must_use]
pub fn fallback_path_in(dir: &Path, project: &Path) -> PathBuf {
    let base = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    let key = path_key(&base);
    let name = project.file_name().map_or_else(
        || "show.lumap.toml".into(),
        |n| n.to_string_lossy().into_owned(),
    );
    let safe: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == ':' {
                '_'
            } else {
                c
            }
        })
        .collect();
    dir.join(format!("{key}-{safe}.autosave"))
}

/// Finds any session-qualified fallback copies (`<fallback>.session-<id>.autosave`) for `project`
/// inside `dir`. Sorted deterministically.
#[must_use]
pub fn fallback_session_paths_in(dir: &Path, project: &Path) -> Vec<PathBuf> {
    let base = fallback_path_in(dir, project);
    let Some(base_name) = base.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Vec::new();
    };
    let prefix = format!("{base_name}.session-");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name.starts_with(&prefix) && name.ends_with(".autosave") && entry.path().is_file())
                .then(|| entry.path())
        })
        .collect();
    found.sort();
    found
}

/// Finds any session-qualified fallback copies (`<fallback>.session-<id>.autosave`) for `project`
/// inside lumap's own settings folder.
#[must_use]
pub fn fallback_session_paths(project: &Path) -> Vec<PathBuf> {
    fallback_dir()
        .map(|dir| fallback_session_paths_in(&dir, project))
        .unwrap_or_default()
}

/// Fallback safety-copy path in lumap's own settings folder for `project`.
#[must_use]
pub fn fallback_autosave_path(project: &Path) -> Option<PathBuf> {
    Some(fallback_path_in(&fallback_dir()?, project))
}

/// True when `auto` is the fallback safety copy for `project` in lumap's own settings folder.
#[must_use]
pub fn is_fallback(project: &Path, auto: &Path) -> bool {
    fallback_autosave_path(project).as_deref() == Some(auto)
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
                .chain(fallback_autosave_path(show))
                .chain(fallback_session_paths(show))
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

/// Transition reported when an autosave attempt fails so callers log exactly once per milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureEvent {
    /// Autosave just started failing (log once, raise the single notice).
    Started,
    /// Backoff just doubled to [`MAX_BACKOFF`] (log once).
    ReachedMax,
    /// Still failing and waiting for the next backoff slot (stay quiet).
    Waiting,
}

/// Active failure state while autosaving next to the show file cannot write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveFailure {
    /// Current wait before the next attempt ([`INITIAL_BACKOFF`] doubling to [`MAX_BACKOFF`]).
    pub wait: Duration,
    /// True once reaching [`MAX_BACKOFF`] has been logged.
    pub max_logged: bool,
    /// Plain-English notice for the card and status line.
    pub notice: String,
    /// True when a fallback safety copy was written in lumap's own settings folder.
    pub using_fallback: bool,
    /// Where the fallback safety copy was written, if any.
    pub fallback_path: Option<PathBuf>,
}

/// Timer that says when the next autosave is due, with exponential backoff on failure.
#[derive(Debug, Clone)]
pub struct Autosave {
    interval: Duration,
    last: Instant,
    failing: Option<AutosaveFailure>,
    /// True when the next due check should run immediately (e.g. user pressed *Try again*).
    retry_requested: bool,
}

impl Autosave {
    /// Creates a timer that first fires `interval` from now.
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: Instant::now(),
            failing: None,
            retry_requested: false,
        }
    }

    /// Current wait period before the next attempt (backoff while failing, normal interval otherwise).
    #[must_use]
    pub fn current_wait(&self) -> Duration {
        self.failing.as_ref().map_or(self.interval, |f| f.wait)
    }

    /// True when an autosave should happen now. Only dirty projects are ever due.
    pub fn due(&self, dirty: bool, now: Instant) -> bool {
        if !dirty {
            return false;
        }
        self.retry_requested || now.duration_since(self.last) >= self.current_wait()
    }

    /// Time left until the next autosave, zero when already due.
    pub fn due_in(&self, now: Instant) -> Duration {
        if self.retry_requested {
            return Duration::ZERO;
        }
        self.current_wait()
            .saturating_sub(now.duration_since(self.last))
    }

    /// Records that a save (auto or manual) happened at `now`, clearing any failure backoff.
    pub fn mark_saved(&mut self, now: Instant) {
        self.last = now;
        self.failing = None;
        self.retry_requested = false;
    }

    /// Records that an autosave was queued at `now` without clearing any failure backoff.
    pub fn mark_queued(&mut self, now: Instant) {
        self.last = now;
        self.retry_requested = false;
    }

    /// Records that writing the primary autosave succeeded at `now`. Returns `true` when this
    /// recovers from an active failure state so the caller logs recovery once and shows
    /// [`SAVED_STATUS`].
    pub fn mark_recovered(&mut self, now: Instant) -> bool {
        let was_failing = self.failing.is_some();
        self.last = now;
        self.failing = None;
        self.retry_requested = false;
        was_failing
    }

    /// Records a failed attempt against the show's folder at `now`, advancing exponential backoff
    /// from [`INITIAL_BACKOFF`] (5 s) doubling up to [`MAX_BACKOFF`] (5 min).
    pub fn record_failure(
        &mut self,
        now: Instant,
        notice: String,
        using_fallback: bool,
        fallback_path: Option<PathBuf>,
    ) -> FailureEvent {
        self.last = now;
        self.retry_requested = false;
        match &mut self.failing {
            None => {
                self.failing = Some(AutosaveFailure {
                    wait: INITIAL_BACKOFF,
                    max_logged: false,
                    notice,
                    using_fallback,
                    fallback_path,
                });
                FailureEvent::Started
            }
            Some(state) => {
                let next = state.wait.saturating_mul(2).min(MAX_BACKOFF);
                state.wait = next;
                state.notice = notice;
                state.using_fallback = using_fallback;
                if fallback_path.is_some() {
                    state.fallback_path = fallback_path;
                }
                if next >= MAX_BACKOFF && !state.max_logged {
                    state.max_logged = true;
                    FailureEvent::ReachedMax
                } else {
                    FailureEvent::Waiting
                }
            }
        }
    }

    /// Schedules an immediate retry on the next `maybe_autosave` call without dropping failure
    /// state until a write succeeds.
    pub fn retry_now(&mut self) {
        self.retry_requested = true;
    }

    /// True while autosaving next to the show file is in failure backoff.
    #[must_use]
    pub fn is_failing(&self) -> bool {
        self.failing.is_some()
    }

    /// True when the active failure has a written fallback safety copy in lumap's own folder.
    #[must_use]
    pub fn fallback_written(&self) -> bool {
        self.failing.as_ref().is_some_and(|f| f.using_fallback)
    }

    /// The fallback safety copy path written during the current failure, if any.
    #[must_use]
    pub fn fallback_path(&self) -> Option<&Path> {
        self.failing
            .as_ref()
            .and_then(|f| f.fallback_path.as_deref())
    }

    /// Notice card state to display in the UI. Always `None` while `show_mode` is active so no
    /// card ever covers the live lock bar.
    #[must_use]
    pub fn notice(&self, show_mode: bool) -> Option<&AutosaveFailure> {
        if show_mode {
            None
        } else {
            self.failing.as_ref()
        }
    }

    /// Underlying failure state regardless of show mode (for checking after a show ends).
    #[must_use]
    pub fn failure(&self) -> Option<&AutosaveFailure> {
        self.failing.as_ref()
    }

    /// Small status-line mark shown during a live show when the show's folder cannot be written.
    #[must_use]
    pub fn status_mark(&self) -> Option<&'static str> {
        let state = self.failing.as_ref()?;
        Some(if state.using_fallback {
            "safety copy in lumap's folder"
        } else {
            "safety copy not saved"
        })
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

    #[test]
    fn backoff_doubles_from_5s_to_5min_and_logs_transitions_once() {
        let start = Instant::now();
        let mut a = Autosave::new(Duration::from_secs(10));
        assert!(!a.is_failing());
        assert_eq!(a.notice(false), None);
        assert_eq!(a.status_mark(), None);

        let mut expected_waits = vec![5_u64, 10, 20, 40, 80, 160, 300, 300];
        let mut now = start;
        let mut events = Vec::new();
        for expected in expected_waits.drain(..) {
            let ev = a.record_failure(now, FALLBACK_NOTICE.into(), true, None);
            events.push(ev);
            assert_eq!(a.current_wait(), Duration::from_secs(expected));
            assert!(!a.due(true, now + Duration::from_secs(expected - 1)));
            assert!(a.due(true, now + Duration::from_secs(expected)));
            now += Duration::from_secs(expected);
        }
        assert_eq!(
            events,
            vec![
                FailureEvent::Started,
                FailureEvent::Waiting,
                FailureEvent::Waiting,
                FailureEvent::Waiting,
                FailureEvent::Waiting,
                FailureEvent::Waiting,
                FailureEvent::ReachedMax,
                FailureEvent::Waiting,
            ]
        );
        // Never shows a notice card during show mode, only the small status mark.
        assert!(a.notice(true).is_none());
        assert_eq!(a.status_mark(), Some("safety copy in lumap's folder"));
        assert!(a.notice(false).is_some());

        // Try again triggers immediately without dropping the failure state until save works.
        a.retry_now();
        assert!(a.due(true, now));
        assert_eq!(a.due_in(now), Duration::ZERO);
        assert!(a.is_failing());

        assert!(a.mark_recovered(now));
        assert!(!a.is_failing());
        assert_eq!(a.current_wait(), Duration::from_secs(10));
        assert!(!a.mark_recovered(now));
    }

    #[test]
    fn fallback_autosave_is_found_by_recoverable_and_missing_show_notice_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("show.lumap.toml");
        demo_project().save(&project).unwrap();
        let fb = fallback_autosave_path(&project).unwrap();
        let mut edited = demo_project();
        edited.name = "fallback edits".into();
        write(&edited, &fb, "test-writer").unwrap();

        assert_eq!(recoverable(&project), Some(fb.clone()));
        assert!(is_fallback(&project, &fb));
        let msg = missing_show_notice(&project, "network path gone");
        assert!(msg.contains("safety copy"), "{msg}");
        assert!(msg.contains(&fb.display().to_string()), "{msg}");

        // Once the show file matches the fallback copy, recoverable drops it.
        edited.save(&project).unwrap();
        assert_eq!(recoverable(&project), None);
        assert!(!fb.exists());
    }

    #[test]
    fn sharing_violation_retries_three_times_over_about_one_second_then_explains() {
        use lumap_core::project::{retry_rename, IN_USE_WORDS};
        let path = Path::new("/shows/locked.lumap.toml");
        let is_busy = |e: &std::io::Error| e.kind() == std::io::ErrorKind::PermissionDenied;

        // Succeeds on the 3rd attempt (after 2 retries).
        let mut attempts = 0usize;
        let waits = std::cell::RefCell::new(Vec::new());
        retry_rename(
            path,
            is_busy,
            |d| waits.borrow_mut().push(d),
            || {
                attempts += 1;
                if attempts < 3 {
                    Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
                } else {
                    Ok(())
                }
            },
        )
        .unwrap();
        assert_eq!(attempts, 3);
        assert_eq!(waits.borrow().len(), 2);

        // Exhausts all 3 retries (4 attempts total, ~1 s total wait) and returns plain words.
        let mut attempts = 0usize;
        let waits = std::cell::RefCell::new(Vec::new());
        let err = retry_rename(
            path,
            is_busy,
            |d| waits.borrow_mut().push(d),
            || {
                attempts += 1;
                Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
            },
        )
        .unwrap_err()
        .to_string();
        assert_eq!(attempts, 4);
        assert_eq!(waits.borrow().len(), 3);
        let total: Duration = waits.borrow().iter().copied().sum();
        assert_eq!(total, Duration::from_secs(1));
        assert!(err.contains("locked.lumap.toml"), "{err}");
        assert!(err.contains(IN_USE_WORDS), "{err}");

        // Non-sharing errors fail immediately without sleeping.
        let mut attempts = 0usize;
        let waits = std::cell::RefCell::new(Vec::new());
        let _ = retry_rename(
            path,
            is_busy,
            |d| waits.borrow_mut().push(d),
            || {
                attempts += 1;
                Err(std::io::Error::from(std::io::ErrorKind::NotFound))
            },
        );
        assert_eq!(attempts, 1);
        assert!(waits.borrow().is_empty());
    }

    #[test]
    fn fallback_path_strips_verbatim_prefix_and_recovers_session_copies() {
        let dir = tempfile::tempdir().unwrap();
        let plain = Path::new(r"E:\shows\friday.lumap.toml");
        let verbatim = Path::new(r"\\?\E:\shows\friday.lumap.toml");
        assert_eq!(
            path_key(plain),
            path_key(verbatim),
            "online canonicalized path and unplugged plain path must hash identically"
        );
        assert_eq!(
            strip_verbatim_prefix(r"\\?\UNC\server\share\show.lumap.toml"),
            r"\\server\share\show.lumap.toml"
        );

        let project = dir.path().join("session-fb.lumap.toml");
        demo_project().save(&project).unwrap();
        let base_fb = fallback_autosave_path(&project).unwrap();
        let fb_name = base_fb.file_name().unwrap().to_string_lossy().into_owned();
        let session_fb = base_fb
            .parent()
            .unwrap()
            .join(format!("{fb_name}.session-second-win.autosave"));
        let mut edited = demo_project();
        edited.name = "session fallback edit".into();
        write(&edited, &session_fb, "second-win").unwrap();

        assert_eq!(fallback_session_paths(&project), vec![session_fb.clone()]);
        assert_eq!(recoverable(&project), Some(session_fb.clone()));
        assert!(with_autosaves(vec![project.clone()]).contains(&session_fb));

        let _ = std::fs::remove_file(&session_fb);
        assert!(fallback_session_paths(&project).is_empty());
    }
}
