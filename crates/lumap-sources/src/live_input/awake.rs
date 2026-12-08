//! Keeping the displays on while lumap projects.
//!
//! Every desktop turns its screens off, and usually locks, after some minutes without a key or
//! the mouse. A show runs for hours on cues, OSC, MIDI or a phone with nobody touching the
//! computer, so left alone the projectors go dark twenty minutes in. Each system ships a small
//! program that holds the screens on for as long as it runs. lumap runs it as a child while a
//! projector window is open, which takes no unsafe code and no extra crate, and ends it when
//! the last window closes. The helper watches lumap too and ends itself if lumap dies, so
//! nothing is left holding the screens on.

use std::process::{Child, Stdio};

/// `ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED`, for `SetThreadExecutionState`:
/// until the calling thread ends, the system stays up and its displays stay on.
const KEEP_DISPLAYS_ON: u32 = 0x8000_0003;

/// The systems lumap knows a helper for, and the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum System {
    Windows,
    MacOs,
    Other,
}

impl System {
    pub(super) fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Other
        }
    }

    /// The program that holds the displays on until the process `lumap` ends, and its
    /// arguments. `None` where there is no such program: a Linux desktop blanks its screens by
    /// its own timer, which differs from desktop to desktop.
    fn helper(self, lumap: u32) -> Option<(&'static str, Vec<String>)> {
        match self {
            Self::Windows => {
                // Any error ends the helper, so one that is still running is holding them.
                let script = [
                    "$ErrorActionPreference = 'Stop';",
                    "$k = Add-Type -PassThru -Name Awake -Namespace Lumap -MemberDefinition",
                    "'[DllImport(\"kernel32.dll\")]",
                    "public static extern uint SetThreadExecutionState(uint flags);';",
                    &format!("[void]$k::SetThreadExecutionState({KEEP_DISPLAYS_ON});"),
                    &format!("Wait-Process -Id {lumap} -ErrorAction SilentlyContinue"),
                ]
                .join(" ");
                let args = ["-NoProfile", "-NonInteractive", "-Command", &script];
                Some(("powershell", args.map(String::from).to_vec()))
            }
            Self::MacOs => {
                let args = ["-d", "-i", "-w", &lumap.to_string()];
                Some(("caffeinate", args.map(String::from).to_vec()))
            }
            Self::Other => None,
        }
    }
}

/// The displays held on, until this is dropped.
#[derive(Debug)]
pub struct Awake {
    helper: Option<Child>,
}

impl Awake {
    /// Starts holding the displays on. Where the system has no helper, or it will not start,
    /// nothing is held; [`Awake::holding`] says which.
    #[must_use]
    pub fn hold() -> Self {
        let helper = System::current()
            .helper(std::process::id())
            .and_then(|(program, args)| {
                super::background(program)
                    .args(args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .ok()
            });
        Self { helper }
    }

    /// True while the helper runs.
    pub fn holding(&mut self) -> bool {
        self.helper
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }

    fn release(&mut self) {
        if let Some(mut helper) = self.helper.take() {
            let _ = helper.kill();
            let _ = helper.wait();
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn each_system_gets_a_helper_that_holds_the_displays_and_ends_with_lumap() {
        let (program, args) = System::Windows.helper(4242).unwrap();
        assert_eq!(program, "powershell");
        let script = args.last().unwrap();
        assert!(
            script.contains("SetThreadExecutionState(2147483651)"),
            "{script}"
        );
        assert!(script.contains("Wait-Process -Id 4242"), "{script}");
        assert!(!script.contains('\n'));
        let (program, args) = System::MacOs.helper(4242).unwrap();
        assert_eq!(program, "caffeinate");
        assert_eq!(args, ["-d", "-i", "-w", "4242"]);
        assert_eq!(System::Other.helper(4242), None);
        assert_ne!(System::current() == System::Windows, cfg!(not(windows)));
    }

    #[test]
    fn holding_runs_the_helper_until_it_is_let_go() {
        let mut awake = Awake::hold();
        if System::current() == System::Other {
            assert!(!awake.holding());
            return;
        }
        // A helper that could not read its orders ends at once; one that holds is still there
        // well after it has started.
        let until = Instant::now() + Duration::from_secs(4);
        while Instant::now() < until {
            assert!(awake.holding(), "the helper stopped by itself");
            std::thread::sleep(Duration::from_millis(200));
        }
        awake.release();
        assert!(!awake.holding());
    }
}
