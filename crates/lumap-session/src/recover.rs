//! Coming back when the graphics card stops answering.
//!
//! A graphics driver can take its device away from a running program: a hung driver, a
//! display that reconnects, a laptop that switches cards. Nothing can be drawn on it again,
//! and the graphics library panics on the next picture, so lumap used to vanish, projector
//! windows and all. Now the app notes what it has open as it runs, and a panic that comes out
//! of the graphics library starts lumap again with the same show, the same projector windows
//! and show mode if it was on. Edits come back from the autosave. One restart a minute at
//! most, so a card that is truly gone does not become a loop.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds that must pass before lumap restarts itself again.
pub const QUIET: u64 = 60;

/// When lumap was last restarted (seconds since 1970).
pub const AT: &str = "--resumed-at";
/// The show that was open.
pub const PROJECT: &str = "--resume-project";
/// A projector window that was open; once for each.
pub const WINDOW: &str = "--resume-window";
/// Show mode was on.
pub const SHOW: &str = "--resume-show";

/// What was said after coming back.
pub const SAID: &str = "The graphics card stopped answering, so lumap started again. The \
    show and its projector windows are back; press GO to run it again.";

/// What the app had open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resume {
    /// The show's file, when it has one.
    pub project: Option<PathBuf>,
    /// Outputs with a projector window open.
    pub windows: Vec<String>,
    /// Show mode was on.
    pub show: bool,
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
    last.is_none_or(|then| now.saturating_sub(then) >= QUIET)
}

/// The arguments to start again with: the ones lumap was started with, less what an earlier
/// restart added, plus what is open now.
pub fn args(original: &[OsString], resume: &Resume, now: u64) -> Vec<OsString> {
    let mut out = Vec::new();
    let mut skip = false;
    for arg in original {
        if skip {
            skip = false;
        } else if [AT, PROJECT, WINDOW]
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
    out
}

/// Called from the panic hook, after the panic is in the log. When the panic came out of the
/// graphics library while the app was running, starts lumap again and ends this process.
pub fn after_panic(file: Option<&str>) {
    if !file.is_some_and(graphics) {
        return;
    }
    // A poisoned lock still holds what was open.
    let open = match OPEN.lock() {
        Ok(open) => open.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };
    let Some(resume) = open else {
        return;
    };
    let original: Vec<OsString> = std::env::args_os().skip(1).collect();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if !may(last(&original), now) {
        log::error!("the graphics card stopped answering again within a minute; not restarting");
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    log::error!("the graphics card stopped answering; starting lumap again");
    log::logger().flush();
    match std::process::Command::new(exe)
        .args(args(&original, &resume, now))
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
        assert!(SAID.contains("started again"));
    }
}
