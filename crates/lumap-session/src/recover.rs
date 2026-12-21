//! Coming back when the graphics card stops answering.
//!
//! A graphics driver can take its device away from a running program: a hung driver, a
//! display that reconnects, a laptop that switches cards. Nothing can be drawn on it again,
//! and the graphics library panics on the next picture, so lumap used to vanish, projector
//! windows and all. Now the app notes what it has open as it runs, and a panic that comes out
//! of the graphics library starts lumap again with the same show, the same projector windows
//! and show mode if it was on. Edits come back from the autosave. One restart a minute at
//! most, and no more than [`MOST_RESTARTS`] in [`RESTART_WINDOW`] seconds: the times of the
//! earlier restarts go along in the arguments, so a card that is truly gone, or a panic that
//! comes back a while after each start, does not become a loop. A live show whose frame is
//! stuck comes back by the same road (see `crate::watchdog`), once in ten minutes at most. A
//! device the driver takes away without a panic comes back by it too (see `lost`).

use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Seconds that must pass before lumap restarts itself again.
pub const QUIET: u64 = 60;
/// Seconds that must pass before it restarts itself again because a live show was stuck.
pub const QUIET_STUCK: u64 = 600;
/// Seconds between periodic saves of last night's session snapshot.
pub const LAST_NIGHT_INTERVAL_SECS: u64 = 60;
/// File name of the standalone last-night session snapshot beside `settings.toml`.
pub const LAST_NIGHT_FILE: &str = "last-night.toml";
/// File name where a damaged last-night snapshot is set aside instead of clobbering it.
pub const LAST_NIGHT_BAD_FILE: &str = "last-night.bad.toml";

/// When lumap was last restarted (seconds since 1970).
pub const AT: &str = "--resumed-at";
/// When it was restarted before that, within [`RESTART_WINDOW`]: seconds since 1970, comma
/// separated.
pub const BEFORE: &str = "--resumed-before";
/// The show that was open.
pub const PROJECT: &str = "--resume-project";
/// A projector window that was open; once for each.
pub const WINDOW: &str = "--resume-window";
/// Show mode was on.
pub const SHOW: &str = "--resume-show";
/// The cue that was on the wall, by its id.
pub const CUE: &str = "--resume-cue";
/// Blackout was on.
pub const BLACKOUT: &str = "--resume-blackout";
/// Where Master stood, 0 to 1.
pub const MASTER: &str = "--resume-master";
/// The part of the frame a live show was stuck in.
pub const STUCK: &str = "--resume-stuck";

/// What is said after coming back: why, and whether the show runs on by itself.
pub fn said(stuck: Option<&str>, runs_on: bool) -> String {
    let why = match stuck {
        Some(part) => format!("lumap stopped answering (in {part}), so it started again."),
        None => "The graphics card stopped answering, so lumap started again.".into(),
    };
    let now = if runs_on {
        "The last cue runs again from its start."
    } else {
        "Press GO to run it again."
    };
    format!("{why} The show and its projector windows are back. {now}")
}

/// What the app had open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resume {
    /// The show's file, when it has one.
    pub project: Option<PathBuf>,
    /// Outputs with a projector window open.
    pub windows: Vec<String>,
    /// Show mode was on.
    pub show: bool,
    /// The cue on the wall during a live show.
    pub cue: Option<String>,
    /// Blackout was on. Pressed live it is only in memory, so the show's file cannot say it.
    pub blackout: bool,
    /// Where Master stood, when known: like Blackout, moved live it is only in memory.
    pub master: Option<f64>,
    /// The part of the frame it was stuck in, when that is why lumap starts again.
    pub stuck: Option<String>,
}

static OPEN: Mutex<Option<Resume>> = Mutex::new(None);

/// The running app says what it has open. Only the real app calls this, so a panic anywhere
/// else (a command-line run, a test) never restarts anything.
pub fn note(resume: Resume) {
    if let Ok(mut open) = OPEN.lock() {
        if open.as_ref() != Some(&resume) {
            *open = Some(resume);
        }
    }
}

mod cap;
mod card;
mod lost;
pub use cap::{not_again_sentence, restarts, too_many, MOST_RESTARTS, RESTART_WINDOW};
pub use card::graphics;
pub use lost::{after_device_lost, decide as decide_lost, DeviceLost, Lost, LostWatch, WHY_LOST};

/// When these arguments say lumap was last restarted (`--resumed-at=N` or `--resumed-at N`).
pub fn last(args: &[OsString]) -> Option<u64> {
    let joined = format!("{AT}=");
    if let Some(n) = args
        .iter()
        .find_map(|a| a.to_str().and_then(|a| a.strip_prefix(joined.as_str())))
    {
        return n.parse().ok();
    }
    let at = args.iter().position(|a| a == OsStr::new(AT))?;
    args.get(at + 1)?.to_str()?.parse().ok()
}

/// True when a restart is allowed at `now`: none before, or long enough ago.
pub fn may(last: Option<u64>, now: u64) -> bool {
    quiet_for(last, now, QUIET)
}

fn quiet_for(last: Option<u64>, now: u64, quiet: u64) -> bool {
    last.is_none_or(|then| now.saturating_sub(then) >= quiet)
}

/// The arguments to start again with: the ones lumap was started with, less what an earlier
/// restart added, plus what is open now. Every value is joined to its flag with `=`, so one
/// that starts with `-` (a cue id, a negative Master in a hand-edited show) is never read as a
/// flag of its own.
pub fn args(original: &[OsString], resume: &Resume, now: u64) -> Vec<OsString> {
    const VALUED: [&str; 7] = [AT, BEFORE, PROJECT, WINDOW, CUE, MASTER, STUCK];
    let mut out = Vec::new();
    let mut skip = false;
    for arg in original {
        let joined = arg.to_str().is_some_and(|a| {
            VALUED
                .iter()
                .any(|flag| a.strip_prefix(flag).is_some_and(|v| v.starts_with('=')))
        });
        if skip {
            skip = false;
        } else if VALUED.iter().any(|flag| arg == OsStr::new(flag)) {
            skip = true;
        } else if !joined && arg != OsStr::new(SHOW) && arg != OsStr::new(BLACKOUT) {
            out.push(arg.clone());
        }
    }
    let with = |flag: &str, value: &OsStr| {
        let mut both = OsString::from(format!("{flag}="));
        both.push(value);
        both
    };
    out.push(with(AT, OsStr::new(&now.to_string())));
    let before: Vec<String> = cap::recent(&restarts(original), now)
        .iter()
        .map(u64::to_string)
        .collect();
    if !before.is_empty() {
        out.push(with(BEFORE, OsStr::new(&before.join(","))));
    }
    if let Some(project) = &resume.project {
        out.push(with(PROJECT, project.as_os_str()));
    }
    for window in &resume.windows {
        out.push(with(WINDOW, OsStr::new(window)));
    }
    if resume.show {
        out.push(SHOW.into());
    }
    if resume.blackout {
        out.push(BLACKOUT.into());
    }
    if let Some(master) = resume.master.filter(|m| m.is_finite()) {
        // Master is 0 to 1; adding 0.0 turns a negative zero into "0".
        let master = master.clamp(0.0, 1.0) + 0.0;
        out.push(with(MASTER, OsStr::new(&master.to_string())));
    }
    for (flag, value) in [(CUE, &resume.cue), (STUCK, &resume.stuck)] {
        if let Some(value) = value {
            out.push(with(flag, OsStr::new(value)));
        }
    }
    out
}

/// Called from the panic hook, after the panic is in the log. When the panic came out of the
/// graphics library while the app was running, starts lumap again and ends this process.
pub fn after_panic(file: Option<&str>) {
    if !file.is_some_and(graphics) {
        return;
    }
    if let Some(resume) = open() {
        start_again(&resume, QUIET, "the graphics card stopped answering");
    }
}

/// Called by the guard of a live show that has been stuck in `part` of a frame: starts lumap
/// again with the same show, and ends this process. Returns when that is not to be done: it
/// was done a short while ago, or the app is not running.
pub fn after_stuck(part: &str) {
    if let Some(resume) = open() {
        let resume = Resume {
            stuck: Some(part.into()),
            ..resume
        };
        start_again(&resume, QUIET_STUCK, "a live show is stuck");
    }
}

/// What the running app last said it has open.
fn open() -> Option<Resume> {
    // A poisoned lock still holds what was open.
    match OPEN.lock() {
        Ok(open) => open.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    }
}

/// Starts lumap again with `resume` and ends this process, unless it was started again less
/// than `quiet` seconds ago.
fn start_again(resume: &Resume, quiet: u64, why: &str) {
    let original: Vec<OsString> = std::env::args_os().skip(1).collect();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if !quiet_for(last(&original), now, quiet) {
        log::error!("{why} again within {quiet} s; not starting again");
        return;
    }
    if too_many(&original, now) {
        log::error!("{}", not_again_sentence(why));
        log::logger().flush();
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    // Written and flushed here: this process ends a few lines on.
    log::error!(
        event = lumap_core::flight::RUN_RESTARTING,
        why = why,
        stuck_in = resume.stuck.as_deref().unwrap_or("");
        "{why}; starting lumap again"
    );
    log::logger().flush();
    match std::process::Command::new(exe)
        .args(args(&original, resume, now))
        .spawn()
    {
        Ok(_) => std::process::exit(3),
        Err(e) => log::error!("could not start lumap again: {e}"),
    }
}

/// Which workspace tab was open when last night's snapshot was saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LastWorkspace {
    /// Projectors, camera, and calibration.
    Rig,
    /// Surfaces, looks, media, and masks.
    #[default]
    Design,
    /// Ambient scene, time-of-day rules, and controller lamp.
    Ambient,
    /// Built-in room games and phone remote companion.
    Interactive,
    /// Cues, MIDI/OSC/gamepad controls, and Go live.
    Perform,
}

impl LastWorkspace {
    /// Plain-English workspace name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Rig => "Rig",
            Self::Design => "Design",
            Self::Ambient => "Ambient",
            Self::Interactive => "Interactive",
            Self::Perform => "Perform",
        }
    }
}

/// A projector window remembered from last night, with its display name and pixel size for
/// fallback matching when the OS renames displays.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LastWindow {
    /// Output id in the show (`left`, `projector-1`, etc.).
    pub output_id: String,
    /// OS monitor name last hosting this window, if placed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Remembered pixel width (used for size fallback if the display changed name).
    pub width: u32,
    /// Remembered pixel height (used for size fallback if the display changed name).
    pub height: u32,
}

/// Snapshot of last night's show, open projector windows, and room state for one-click
/// recovery on the welcome screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastNight {
    /// Saved `.lumap.toml` file path, when the show was saved to disk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    /// Plain-English show title.
    pub show_name: String,
    /// Projector windows that were open, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<LastWindow>,
    /// Whether live Show Mode was active (kept as context; never auto-entered on resume).
    pub show_mode: bool,
    /// Whether the ambient scene was on.
    pub ambient_enabled: bool,
    /// Master brightness (`0.0..=1.0`).
    pub master: f64,
    /// Active or selected cue id, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue: Option<String>,
    /// Human-readable cue name, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_name: Option<String>,
    /// Active workspace tab.
    pub workspace: LastWorkspace,
    /// Unix timestamp (seconds since 1970) when this snapshot was recorded.
    pub saved_at_unix: u64,
}

impl Default for LastNight {
    fn default() -> Self {
        Self {
            path: None,
            show_name: String::new(),
            windows: Vec::new(),
            show_mode: false,
            ambient_enabled: false,
            master: 1.0,
            cue: None,
            cue_name: None,
            workspace: LastWorkspace::Design,
            saved_at_unix: 0,
        }
    }
}

impl LastNight {
    /// Validates and normalizes fields read from disk, returning `None` if the snapshot has
    /// neither a show path nor a meaningful show name/window list.
    pub fn sanitized(mut self) -> Option<Self> {
        self.master = if self.master.is_finite() {
            self.master.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let mut seen = Vec::new();
        self.windows.retain(|w| {
            let id = w.output_id.trim();
            if id.is_empty() || seen.iter().any(|prev| prev == id) {
                return false;
            }
            seen.push(id.to_string());
            true
        });
        for w in &mut self.windows {
            w.output_id = w.output_id.trim().to_string();
            w.display_name = w
                .display_name
                .take()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
        }
        self.cue = self
            .cue
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self.cue_name = self
            .cue_name
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if self.show_name.trim().is_empty() {
            self.show_name = self
                .path
                .as_deref()
                .map(clean_show_stem)
                .unwrap_or_default();
        } else {
            self.show_name = self.show_name.trim().to_string();
        }
        if self.path.is_none() && self.show_name.is_empty() && self.windows.is_empty() {
            return None;
        }
        Some(self)
    }

    /// Plain-English show name without raw file extensions or paths.
    pub fn display_show_name(&self) -> String {
        let trimmed = self.show_name.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        self.path
            .as_deref()
            .map(clean_show_stem)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Untitled show".to_string())
    }

    /// Plain-English summary of workspace, master percentage, ambient state, and cue name.
    pub fn scene_summary(&self) -> String {
        let pct = (self.master.clamp(0.0, 1.0) * 100.0).round() as u32;
        let mut parts = vec![
            format!("Workspace: {}", self.workspace.label()),
            format!("Master: {pct}%"),
            format!(
                "Ambient: {}",
                if self.ambient_enabled { "On" } else { "Off" }
            ),
        ];
        if let Some(cue) = &self.cue_name {
            parts.push(format!("Cue: {cue}"));
        }
        parts.join(" · ")
    }

    /// True when two snapshots represent the same session state (ignoring `saved_at_unix`).
    pub fn is_same_session(&self, other: &Self) -> bool {
        self.path == other.path
            && self.show_name == other.show_name
            && self.windows == other.windows
            && self.show_mode == other.show_mode
            && self.ambient_enabled == other.ambient_enabled
            && (self.master - other.master).abs() < 1e-4
            && self.cue == other.cue
            && self.cue_name == other.cue_name
            && self.workspace == other.workspace
    }
}

fn clean_show_stem(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    name.strip_suffix(".lumap.toml")
        .or_else(|| name.strip_suffix(".toml"))
        .unwrap_or(&name)
        .to_string()
}

/// Current unix timestamp in seconds.
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Plain-English relative time since `saved_at_unix` (never raw unix seconds).
pub fn format_time_ago(saved_at_unix: u64, now_unix: u64) -> String {
    if saved_at_unix == 0 || now_unix < saved_at_unix {
        return "recently".into();
    }
    let secs = now_unix - saved_at_unix;
    let count = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match secs {
        0..60 => "just now".into(),
        60..3600 => count(secs / 60, "minute"),
        3600..86_400 => count(secs / 3600, "hour"),
        86_400..172_800 => "yesterday".into(),
        _ => count(secs / 86_400, "day"),
    }
}

/// Path to the standalone `last-night.toml` file inside the config directory.
pub fn last_night_path() -> Option<PathBuf> {
    last_night_path_in(std::env::var_os("LUMAP_CONFIG_DIR"))
}

/// [`last_night_path`] with an explicit override directory for parallel tests.
pub fn last_night_path_in(override_dir: Option<OsString>) -> Option<PathBuf> {
    let settings = crate::settings::settings_path_in(override_dir)?;
    Some(settings.with_file_name(LAST_NIGHT_FILE))
}

/// Atomically saves `snapshot` to the default `last-night.toml` location.
pub fn save_last_night(snapshot: &LastNight) -> Result<(), String> {
    let Some(path) = last_night_path() else {
        return Ok(());
    };
    save_last_night_to(&path, snapshot)
}

/// Atomically saves `snapshot` to `path` (`temp -> sync_all -> rename`).
pub fn save_last_night_to(path: &Path, snapshot: &LastNight) -> Result<(), String> {
    let text = toml::to_string_pretty(snapshot).map_err(|e| e.to_string())?;
    crate::settings::write_whole(path, &text)
}

/// Loads `last-night.toml`, setting damaged/half-written files aside as `last-night.bad.toml`
/// with a plain-English explanation.
pub fn load_last_night_saying() -> (Option<LastNight>, Option<String>) {
    last_night_path().map_or((None, None), |p| load_last_night_or_set_aside(&p))
}

/// Resolves the newest valid [`LastNight`] from `last-night.toml` or an in-settings copy.
pub fn resolve_last_night(in_settings: Option<&LastNight>) -> (Option<LastNight>, Option<String>) {
    let (disk, trouble) = load_last_night_saying();
    let mem = in_settings.cloned().and_then(LastNight::sanitized);
    let picked = match (disk, mem) {
        (Some(d), Some(m)) => Some(if d.saved_at_unix >= m.saved_at_unix {
            d
        } else {
            m
        }),
        (d, m) => d.or(m),
    };
    (picked, trouble)
}

/// Loads `LastNight` from `path`; sets aside unreadable/corrupt TOML as `last-night.bad.toml`.
pub fn load_last_night_or_set_aside(path: &Path) -> (Option<LastNight>, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (None, None),
        Err(e) => {
            log::warn!("cannot read last night's session {}: {e}", path.display());
            return (
                None,
                Some(format!("Last night's saved session could not be read: {e}")),
            );
        }
    };
    let parsed = if text.trim().is_empty() {
        None
    } else {
        toml::from_str::<LastNight>(&text)
            .ok()
            .and_then(LastNight::sanitized)
    };
    if let Some(valid) = parsed {
        return (Some(valid), None);
    }
    let aside = path.with_file_name(LAST_NIGHT_BAD_FILE);
    let moved = std::fs::rename(path, &aside);
    log::warn!(
        "last night's session file makes no sense and is set aside in {} ({moved:?})",
        aside.display()
    );
    (
        None,
        Some(
            "Last night's saved session file was damaged, so lumap set it aside as \
             last-night.bad.toml."
                .into(),
        ),
    )
}

/// Removes the default `last-night.toml` snapshot if present.
pub fn clear_last_night() {
    if let Some(path) = last_night_path() {
        clear_last_night_at(&path);
    }
}

/// Removes `last-night.toml` at `path`, ignoring missing files.
pub fn clear_last_night_at(path: &Path) {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("cannot clear {}: {e}", path.display());
        }
        _ => {}
    }
}

/// Tracks periodic (every minute) and on-close persistence of [`LastNight`].
#[derive(Debug, Default)]
pub struct LastNightRecorder {
    last_written_at: Option<Instant>,
    last_snapshot: Option<LastNight>,
}

impl LastNightRecorder {
    /// Captures a [`LastNight`] snapshot from `editor` and `workspace`, returning `None` for the
    /// untouched initial two-projector demo.
    pub fn capture(
        editor: &crate::state::Editor,
        workspace: LastWorkspace,
        saved_at_unix: u64,
    ) -> Option<LastNight> {
        let is_fresh_demo = editor.path.is_none()
            && !editor.dirty
            && editor.project.name == "Two projector demo"
            && editor.open_outputs.is_empty();
        if is_fresh_demo {
            return None;
        }
        let windows = editor
            .open_outputs
            .iter()
            .filter_map(|id| {
                let output = editor.project.output(id)?;
                Some(LastWindow {
                    output_id: output.id.clone(),
                    display_name: output
                        .placement
                        .as_ref()
                        .map(|p| p.monitor.clone())
                        .filter(|m| !m.trim().is_empty()),
                    width: output.width,
                    height: output.height,
                })
            })
            .collect();
        let cue_idx = editor
            .cue_on_the_wall()
            .and_then(|id| editor.project.cues.iter().position(|c| c.id == id))
            .or(editor.cues.current)
            .or(editor.selected_cue);
        let cue = cue_idx.and_then(|i| editor.project.cues.get(i));
        let show_name = if editor.project.name.trim().is_empty() {
            editor
                .path
                .as_deref()
                .map_or_else(|| "Untitled show".into(), clean_show_stem)
        } else {
            editor.project.name.trim().to_string()
        };
        LastNight {
            path: editor.path.clone(),
            show_name,
            windows,
            show_mode: editor.show_mode,
            ambient_enabled: editor.project.ambient.enabled
                || editor.ambient.showing()
                || editor.ambient.asked_for(),
            master: editor.project.master,
            cue: cue.map(|c| c.id.clone()),
            cue_name: cue.map(|c| c.name.clone()),
            workspace,
            saved_at_unix,
        }
        .sanitized()
    }

    /// Writes `snapshot` to `path` at most once every [`LAST_NIGHT_INTERVAL_SECS`] seconds, and
    /// skips disk writes when the session state has not changed.
    pub fn record_if_due(
        &mut self,
        snapshot: &LastNight,
        now: Instant,
        path: &Path,
    ) -> Result<bool, String> {
        let interval = Duration::from_secs(LAST_NIGHT_INTERVAL_SECS);
        let due = self
            .last_written_at
            .is_none_or(|prev| now.saturating_duration_since(prev) >= interval);
        if !due {
            return Ok(false);
        }
        if self
            .last_snapshot
            .as_ref()
            .is_some_and(|prev| prev.is_same_session(snapshot))
        {
            self.last_written_at = Some(now);
            return Ok(false);
        }
        save_last_night_to(path, snapshot)?;
        self.last_written_at = Some(now);
        self.last_snapshot = Some(snapshot.clone());
        Ok(true)
    }

    /// Writes `snapshot` immediately on close so the latest windows, cue, master, ambient, and
    /// workspace are preserved.
    pub fn record_on_close(&mut self, snapshot: &LastNight, path: &Path) -> Result<bool, String> {
        save_last_night_to(path, snapshot)?;
        self.last_written_at = Some(Instant::now());
        self.last_snapshot = Some(snapshot.clone());
        Ok(true)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn one_restart_a_minute_at_most() {
        assert!(may(None, 1000));
        assert!(!may(Some(990), 1000));
        assert!(may(Some(940), 1000));
        // A clock that went back does not unlock a loop.
        assert!(!may(Some(2000), 1000));
        // A stuck show waits longer.
        assert!(!quiet_for(Some(400), 999, QUIET_STUCK));
        assert!(quiet_for(Some(400), 1000, QUIET_STUCK));
        assert_eq!(last(&os(&["a.toml", AT, "940"])), Some(940));
        assert_eq!(last(&os(&["a.toml"])), None);
        assert_eq!(last(&os(&[AT])), None);
        assert_eq!(last(&os(&[AT, "soon"])), None);
        assert_eq!(last(&os(&["a.toml", "--resumed-at=940"])), Some(940));
        assert_eq!(last(&os(&["--resumed-at=soon"])), None);
    }

    #[test]
    fn the_new_start_keeps_the_old_arguments_and_names_what_was_open() {
        let resume = Resume {
            project: Some(PathBuf::from("shows/room.lumap.toml")),
            windows: vec!["wall".into(), "floor".into()],
            show: true,
            cue: Some("c2".into()),
            blackout: true,
            master: Some(0.25),
            stuck: Some("the panels".into()),
        };
        let first = args(
            &os(&["--lab", "--lab-port", "7414", "old.toml"]),
            &resume,
            50,
        );
        assert_eq!(
            first,
            os(&[
                "--lab",
                "--lab-port",
                "7414",
                "old.toml",
                "--resumed-at=50",
                "--resume-project=shows/room.lumap.toml",
                "--resume-window=wall",
                "--resume-window=floor",
                SHOW,
                BLACKOUT,
                "--resume-master=0.25",
                "--resume-cue=c2",
                "--resume-stuck=the panels",
            ])
        );
        // A second restart replaces what the first one added.
        let quiet = Resume::default();
        assert_eq!(
            args(&first, &quiet, 200),
            os(&[
                "--lab",
                "--lab-port",
                "7414",
                "old.toml",
                "--resumed-at=200",
                // The first restart is remembered for the cap.
                "--resumed-before=50",
            ])
        );
        // So does it when an older lumap wrote each value as a word of its own.
        let older = os(&[
            "old.toml", AT, "50", PROJECT, "a.toml", WINDOW, "wall", SHOW, BLACKOUT, MASTER, "0.5",
            CUE, "-c1", STUCK, "x",
        ]);
        assert_eq!(
            args(&older, &quiet, 200),
            os(&["old.toml", "--resumed-at=200", "--resumed-before=50"])
        );
    }

    #[test]
    fn master_is_written_between_0_and_1_and_never_as_a_negative_zero() {
        let with = |master: f64| {
            let resume = Resume {
                master: Some(master),
                ..Resume::default()
            };
            args(&[], &resume, 1).pop().unwrap()
        };
        assert_eq!(with(-0.2), OsString::from("--resume-master=0"));
        assert_eq!(with(-0.0), OsString::from("--resume-master=0"));
        assert_eq!(with(1.5), OsString::from("--resume-master=1"));
        assert_eq!(with(0.4), OsString::from("--resume-master=0.4"));
        let none = Resume {
            master: Some(f64::NAN),
            ..Resume::default()
        };
        assert_eq!(args(&[], &none, 1), os(&["--resumed-at=1"]));
    }

    #[test]
    fn nothing_restarts_unless_the_app_is_running() {
        // No app has noted anything in this test binary's process at this point, and a panic
        // outside the graphics library is never acted on.
        after_panic(None);
        after_panic(Some("crates/lumap-app/src/editor/mod.rs"));
        after_stuck("the panels");
        assert!(said(None, false).ends_with("Press GO to run it again."));
        let stuck = said(Some("the panels"), true);
        assert!(stuck.starts_with("lumap stopped answering (in the panels)"));
        assert!(stuck.ends_with("The last cue runs again from its start."));
    }

    #[test]
    fn last_night_round_trips_and_sets_aside_corrupt_or_empty_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = last_night_path_in(Some(dir.path().as_os_str().to_owned())).unwrap();
        assert_eq!(path, dir.path().join(LAST_NIGHT_FILE));
        assert_eq!(load_last_night_or_set_aside(&path), (None, None));

        let snap = LastNight {
            path: Some(dir.path().join("friday.lumap.toml")),
            show_name: "Friday Room".into(),
            windows: vec![LastWindow {
                output_id: "left".into(),
                display_name: Some(r"\\.\DISPLAY2".into()),
                width: 1920,
                height: 1080,
            }],
            show_mode: true,
            ambient_enabled: true,
            master: 0.72,
            cue: Some("c1".into()),
            cue_name: Some("Warm Dusk".into()),
            workspace: LastWorkspace::Perform,
            saved_at_unix: 1_700_000_000,
        };
        save_last_night_to(&path, &snap).unwrap();
        let (loaded, trouble) = load_last_night_or_set_aside(&path);
        assert_eq!(trouble, None);
        assert_eq!(loaded, Some(snap.clone()));

        // Half-written / corrupt TOML is safely set aside instead of crashing.
        std::fs::write(&path, "show_name = \"Friday\nwindows = [").unwrap();
        let (loaded, trouble) = load_last_night_or_set_aside(&path);
        assert_eq!(loaded, None);
        assert!(trouble.unwrap().contains(LAST_NIGHT_BAD_FILE));
        assert!(dir.path().join(LAST_NIGHT_BAD_FILE).is_file());
        assert_eq!(load_last_night_or_set_aside(&path), (None, None));

        // Empty / whitespace-only file is also treated as damaged and set aside.
        std::fs::write(&path, "   \n").unwrap();
        let (loaded, trouble) = load_last_night_or_set_aside(&path);
        assert_eq!(loaded, None);
        assert!(trouble.is_some());
        clear_last_night_at(&path);
        assert!(!path.exists());
    }

    #[test]
    fn last_night_sanitizes_master_and_duplicate_windows_and_formats_time() {
        let dirty = LastNight {
            path: Some(PathBuf::from("/shows/Saturday Night.lumap.toml")),
            show_name: "   ".into(),
            windows: vec![
                LastWindow {
                    output_id: " left ".into(),
                    display_name: Some("  ".into()),
                    width: 1920,
                    height: 1080,
                },
                LastWindow {
                    output_id: "left".into(),
                    display_name: Some("D2".into()),
                    width: 1920,
                    height: 1080,
                },
                LastWindow {
                    output_id: "   ".into(),
                    display_name: None,
                    width: 1280,
                    height: 720,
                },
            ],
            show_mode: false,
            ambient_enabled: false,
            master: f64::NAN,
            cue: Some("  ".into()),
            cue_name: None,
            workspace: LastWorkspace::Design,
            saved_at_unix: 100,
        };
        let clean = dirty.sanitized().unwrap();
        assert_eq!(clean.display_show_name(), "Saturday Night");
        assert!((clean.master - 1.0).abs() < 1e-9);
        assert_eq!(clean.windows.len(), 1);
        assert_eq!(clean.windows[0].output_id, "left");
        assert_eq!(clean.windows[0].display_name, None);
        assert_eq!(clean.cue, None);

        assert_eq!(format_time_ago(0, 1000), "recently");
        assert_eq!(format_time_ago(1000, 900), "recently");
        assert_eq!(format_time_ago(970, 1000), "just now");
        assert_eq!(format_time_ago(820, 1000), "3 minutes ago");
        assert_eq!(format_time_ago(1000, 1000 + 7200), "2 hours ago");
        assert_eq!(format_time_ago(1000, 1000 + 90_000), "yesterday");
    }

    #[test]
    fn recorder_writes_every_minute_when_changed_and_immediately_on_close() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(LAST_NIGHT_FILE);
        let show_path = dir.path().join("club.lumap.toml");
        let mut proj = lumap_core::project::demo_project();
        proj.name = "Club Night".into();
        proj.master = 0.65;
        proj.ambient.enabled = true;
        proj.save(&show_path).unwrap();

        let mut editor = crate::state::Editor::open(&show_path).unwrap();
        editor.store_cue("Intro", 1.0);
        editor.open_outputs = vec![editor.project.outputs[0].id.clone()];
        let mut rec = LastNightRecorder::default();
        let t0 = Instant::now();
        let snap1 = LastNightRecorder::capture(&editor, LastWorkspace::Perform, 500).unwrap();
        assert!(rec.record_if_due(&snap1, t0, &file).unwrap());
        assert!(!rec
            .record_if_due(&snap1, t0 + Duration::from_secs(30), &file)
            .unwrap());
        // A minute later with unchanged state skips redundant disk write.
        let snap1_later = LastNightRecorder::capture(&editor, LastWorkspace::Perform, 565).unwrap();
        assert!(!rec
            .record_if_due(&snap1_later, t0 + Duration::from_secs(65), &file)
            .unwrap());
        // A master change writes after the minute interval, or immediately on close.
        editor.project.master = 0.9;
        let snap2 = LastNightRecorder::capture(&editor, LastWorkspace::Ambient, 570).unwrap();
        assert!(rec.record_on_close(&snap2, &file).unwrap());
        let (loaded, _) = load_last_night_or_set_aside(&file);
        let loaded = loaded.unwrap();
        assert!((loaded.master - 0.9).abs() < 1e-6);
        assert_eq!(loaded.workspace, LastWorkspace::Ambient);
        assert!(loaded.ambient_enabled);
    }

    #[test]
    fn settings_last_night_is_optional_and_backward_compatible() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        // Old settings.toml without last_night still loads cleanly.
        std::fs::write(&path, "osc_port = 9001\n").unwrap();
        let old = crate::settings::Settings::load_from(&path).unwrap();
        assert_eq!(old.last_night, None);

        let snap = LastNight {
            path: Some(dir.path().join("room.lumap.toml")),
            show_name: "Room".into(),
            saved_at_unix: 1_700_000_000,
            ..LastNight::default()
        };
        let with_ln = crate::settings::Settings {
            last_night: Some(snap.clone()),
            ..crate::settings::Settings::default()
        };
        with_ln.save_to(&path).unwrap();
        let back = crate::settings::Settings::load_from(&path).unwrap();
        assert_eq!(back.last_night, Some(snap));
    }
}
