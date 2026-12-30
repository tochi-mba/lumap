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
//!
//! Per Decision D6, after a crash or lost projector the wall holds black (never the desktop or
//! a frozen picture), and lumap asks on the laptop whether to carry on from the show clock.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds that must pass before lumap restarts itself again.
pub const QUIET: u64 = 60;
/// Seconds that must pass before it restarts itself again because a live show was stuck.
pub const QUIET_STUCK: u64 = 600;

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
/// Where the show clock stood when lumap stopped, in seconds.
pub const AT_CLOCK: &str = "--resume-clock";
/// Blackout was on (always set on crash restarts to hold black until confirmed).
pub const BLACKOUT: &str = "--resume-blackout";
/// Where Master stood, 0 to 1.
pub const MASTER: &str = "--resume-master";
/// The part of the frame a live show was stuck in.
pub const STUCK: &str = "--resume-stuck";

/// Primary button label on the crash recovery prompt.
pub const CARRY_ON: &str = "Carry on";
/// Secondary button label on the crash recovery prompt.
pub const STAY_HERE: &str = "Stay here";
/// Opening wording of the laptop-only crash recovery prompt.
pub const RECOVERY_PROMPT_BASE: &str = "lumap closed during the show. Carry on from here";

/// Formats the D6 laptop-only crash recovery question, including the clock when known
/// (for example `"lumap closed during the show. Carry on from here (1:42)?"`).
#[must_use]
pub fn recovery_prompt(clock_secs: Option<f64>) -> String {
    match clock_secs.filter(|s| s.is_finite() && *s >= 0.0) {
        Some(secs) => format!(
            "{RECOVERY_PROMPT_BASE} ({})?",
            lumap_core::soundtrack::clock(secs)
        ),
        None => format!("{RECOVERY_PROMPT_BASE}?"),
    }
}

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
    /// Elapsed show clock in seconds during a live show, so recovery resumes at the clock.
    pub clock: Option<f64>,
    /// Blackout was on. Pressed live it is only in memory, so the show's file cannot say it.
    pub blackout: bool,
    /// Where Master stood, when known: like Blackout, moved live it is only in memory.
    pub master: Option<f64>,
    /// The part of the frame it was stuck in, when that is why lumap starts again.
    pub stuck: Option<String>,
}

/// Normalizes a [`Resume`] for a crash, panic, stuck-frame, or lost-device restart: always
/// holds black on the wall (`blackout: true`) so the audience never sees the desktop or a
/// frozen picture (Decision D6).
#[must_use]
pub fn crash_resume(resume: &Resume) -> Resume {
    let mut out = resume.clone();
    out.blackout = true;
    out.clock = out.clock.filter(|s| s.is_finite() && *s >= 0.0);
    out
}

/// Recovery context passed on launch from command-line flags so the first frame can hold black
/// and ask `"lumap closed during the show. Carry on from here (1:42)?"`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LaunchRecovery {
    /// Show mode was active when lumap stopped.
    pub show: bool,
    /// Cue id that was on the wall.
    pub cue: Option<String>,
    /// Show clock in seconds when lumap stopped.
    pub clock: Option<f64>,
    /// Whether Blackout was already on before the crash (distinct from the crash hold).
    pub blackout: bool,
    /// Master brightness (`0.0..=1.0`) before the crash.
    pub master: Option<f64>,
    /// Frame part that was stuck, if restarted by the watchdog.
    pub stuck: Option<String>,
}

static OPEN: Mutex<Option<Resume>> = Mutex::new(None);
static LAUNCH_RECOVERY: Mutex<Option<LaunchRecovery>> = Mutex::new(None);

/// The running app says what it has open. Only the real app calls this, so a panic anywhere
/// else (a command-line run, a test) never restarts anything.
pub fn note(resume: Resume) {
    if let Ok(mut open) = OPEN.lock() {
        if open.as_ref() != Some(&resume) {
            *open = Some(resume);
        }
    }
}

/// Records the crash-recovery launch flags once at startup for the editor to prompt on frame 1.
pub fn note_launch_recovery(recovery: LaunchRecovery) {
    if let Ok(mut slot) = LAUNCH_RECOVERY.lock() {
        *slot = Some(recovery);
    }
}

/// Takes any pending crash-recovery launch context recorded at startup.
pub fn take_launch_recovery() -> Option<LaunchRecovery> {
    LAUNCH_RECOVERY.lock().ok()?.take()
}

mod cap;
mod card;
mod last_night;
mod lost;
pub use cap::{not_again_sentence, restarts, too_many, MOST_RESTARTS, RESTART_WINDOW};
pub use card::graphics;
pub use last_night::{
    clear_last_night, clear_last_night_at, format_time_ago, last_night_path, last_night_path_in,
    load_last_night_or_set_aside, load_last_night_saying, now_unix_secs, resolve_last_night,
    save_last_night, save_last_night_to, LastNight, LastNightRecorder, LastWindow, LastWorkspace,
    LAST_NIGHT_BAD_FILE, LAST_NIGHT_FILE, LAST_NIGHT_INTERVAL_SECS,
};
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
    const VALUED: [&str; 8] = [AT, BEFORE, PROJECT, WINDOW, CUE, AT_CLOCK, MASTER, STUCK];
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
    if let Some(clock) = resume.clock.filter(|c| c.is_finite() && *c >= 0.0) {
        let clock = clock + 0.0;
        out.push(with(AT_CLOCK, OsStr::new(&clock.to_string())));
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
/// than `quiet` seconds ago. Always holds black (Decision D6).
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
    let held = crash_resume(resume);
    // Written and flushed here: this process ends a few lines on.
    log::error!(
        event = lumap_core::flight::RUN_RESTARTING,
        why = why,
        stuck_in = held.stuck.as_deref().unwrap_or("");
        "{why}; starting lumap again"
    );
    log::logger().flush();
    match std::process::Command::new(exe)
        .args(args(&original, &held, now))
        .spawn()
    {
        Ok(_) => std::process::exit(3),
        Err(e) => log::error!("could not start lumap again: {e}"),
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
            clock: Some(102.0),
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
                "--resume-clock=102",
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
            AT_CLOCK, "42.5", CUE, "-c1", STUCK, "x",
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
    fn crash_resume_always_holds_black_and_formats_clock_prompt() {
        let lit = Resume {
            show: true,
            cue: Some("c3".into()),
            clock: Some(102.0),
            blackout: false,
            master: Some(0.85),
            ..Resume::default()
        };
        let held = crash_resume(&lit);
        assert!(held.blackout, "crash restart must hold black (D6)");
        assert_eq!(held.clock, Some(102.0));
        let argv = args(&[], &held, 999);
        assert!(argv.contains(&OsString::from(BLACKOUT)));
        assert!(argv.contains(&OsString::from("--resume-clock=102")));

        assert_eq!(
            recovery_prompt(Some(102.0)),
            "lumap closed during the show. Carry on from here (1:42)?"
        );
        assert_eq!(
            recovery_prompt(None),
            "lumap closed during the show. Carry on from here?"
        );
        assert_eq!(
            recovery_prompt(Some(-5.0)),
            "lumap closed during the show. Carry on from here?"
        );
        assert_eq!(
            recovery_prompt(Some(f64::NAN)),
            "lumap closed during the show. Carry on from here?"
        );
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
}
