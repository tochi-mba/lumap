//! Coming back when the graphics card stops answering.
//!
//! A graphics driver can take its device away from a running program: a hung driver, a
//! display that reconnects, a laptop that switches cards. Nothing can be drawn on it again,
//! and the graphics library panics on the next picture, so lumap used to vanish, projector
//! windows and all. Now the app notes what it has open as it runs, and a panic that comes out
//! of the graphics library starts lumap again with the same show, the same projector windows
//! and show mode if it was on. Edits come back from the autosave. One restart a minute at
//! most, so a card that is truly gone does not become a loop. A live show whose frame is stuck
//! comes back by the same road (see `crate::watchdog`), once in ten minutes at most.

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
/// The show that was open.
pub const PROJECT: &str = "--resume-project";
/// A projector window that was open; once for each.
pub const WINDOW: &str = "--resume-window";
/// Show mode was on.
pub const SHOW: &str = "--resume-show";
/// The cue that was on the wall, by its id.
pub const CUE: &str = "--resume-cue";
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resume {
    /// The show's file, when it has one.
    pub project: Option<PathBuf>,
    /// Outputs with a projector window open.
    pub windows: Vec<String>,
    /// Show mode was on.
    pub show: bool,
    /// The cue on the wall during a live show.
    pub cue: Option<String>,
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

/// True when a panic at `file` came out of the graphics library.
pub fn graphics(file: &str) -> bool {
    file.replace('\\', "/").split('/').any(|part| {
        part.starts_with("wgpu")
            || part.starts_with("egui_wgpu")
            || part.starts_with("lumap-render")
            || part.starts_with("lumap_render")
    })
}

/// When these arguments say lumap was last restarted.
pub fn last(args: &[OsString]) -> Option<u64> {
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
/// restart added, plus what is open now.
pub fn args(original: &[OsString], resume: &Resume, now: u64) -> Vec<OsString> {
    let mut out = Vec::new();
    let mut skip = false;
    for arg in original {
        if skip {
            skip = false;
        } else if [AT, PROJECT, WINDOW, CUE, STUCK]
            .iter()
            .any(|flag| arg == OsStr::new(flag))
        {
            skip = true;
        } else if arg != OsStr::new(SHOW) {
            out.push(arg.clone());
        }
    }
    out.push(AT.into());
    out.push(now.to_string().into());
    if let Some(project) = &resume.project {
        out.push(PROJECT.into());
        out.push(project.clone().into());
    }
    for window in &resume.windows {
        out.push(WINDOW.into());
        out.push(window.into());
    }
    if resume.show {
        out.push(SHOW.into());
    }
    for (flag, value) in [(CUE, &resume.cue), (STUCK, &resume.stuck)] {
        if let Some(value) = value {
            out.push(flag.into());
            out.push(value.into());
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
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    log::error!("{why}; starting lumap again");
    log::logger().flush();
    match std::process::Command::new(exe)
        .args(args(&original, resume, now))
        .spawn()
    {
        Ok(_) => std::process::exit(3),
        Err(e) => log::error!("could not start lumap again: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn only_a_panic_inside_the_graphics_library_counts() {
        assert!(graphics(
            r"C:\Users\x\.cargo\registry\src\index.crates.io-1949\wgpu-core-30.0.1\src\device\queue.rs"
        ));
        assert!(graphics(
            "/home/x/.cargo/registry/src/i/wgpu-hal-30.0.0/src/dx12/mod.rs"
        ));
        assert!(!graphics("crates/lumap-app/src/editor/mod.rs"));
        assert!(graphics("crates/lumap-render/src/gpu/mod.rs"));
        assert!(graphics("/home/x/egui_wgpu-0.34/src/renderer.rs"));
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
    }

    #[test]
    fn the_new_start_keeps_the_old_arguments_and_names_what_was_open() {
        let resume = Resume {
            project: Some(PathBuf::from("shows/room.lumap.toml")),
            windows: vec!["wall".into(), "floor".into()],
            show: true,
            cue: Some("c2".into()),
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
                AT,
                "50",
                PROJECT,
                "shows/room.lumap.toml",
                WINDOW,
                "wall",
                WINDOW,
                "floor",
                SHOW,
                CUE,
                "c2",
                STUCK,
                "the panels",
            ])
        );
        // A second restart replaces what the first one added.
        let quiet = Resume::default();
        assert_eq!(
            args(&first, &quiet, 200),
            os(&["--lab", "--lab-port", "7414", "old.toml", AT, "200"])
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
