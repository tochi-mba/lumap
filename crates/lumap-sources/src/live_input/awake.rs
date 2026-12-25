//! Keeping the displays on while lumap projects.
//!
//! Every desktop turns its screens off, and usually locks, after some minutes without a key or
//! the mouse. A show runs for hours on cues, OSC, MIDI or a phone with nobody touching the
//! computer, so left alone the projectors go dark twenty minutes in. Each system ships a small
//! program that holds the screens on for as long as it runs. lumap runs it as a child while a
//! projector window is open, which takes no unsafe code and no extra crate, and ends it when
//! the last window closes. The helper watches lumap too and ends itself if lumap dies, so
//! nothing is left holding the screens on. One that ends while it is needed is started again
//! ([`Keeper`]), or a room on its third day would go dark twenty minutes later.

use super::feed::{self, Board, Health, Pace, Reader, Revive};
use std::process::{Child, Stdio};
use std::time::Duration;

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

/// Something that holds the displays on until it is dropped.
pub trait Holds {
    /// True while it holds them.
    fn holding(&mut self) -> bool;
}

impl Holds for Awake {
    fn holding(&mut self) -> bool {
        Self::holding(self)
    }
}

/// A helper that has run this long does hold the displays: one that cannot ends sooner.
const PROVEN: Duration = Duration::from_secs(15);

/// Keeps the displays held on for as long as they are needed, starting the helper again when it
/// ends ([`Revive`] says when). Asked once a frame.
#[derive(Debug)]
pub struct Keeper<H> {
    held: Option<H>,
    revive: Revive,
    since: Duration,
    next: Duration,
}

impl<H> Default for Keeper<H> {
    fn default() -> Self {
        Self {
            held: None,
            revive: Revive::default(),
            since: Duration::ZERO,
            next: Duration::ZERO,
        }
    }
}

impl Keeper<Awake> {
    /// Holds this computer's displays on.
    pub fn keep_displays(&mut self) {
        if System::current() == System::Other {
            // No program to start: said once, never tried again.
            if self.next.is_zero() {
                self.next = Duration::MAX;
                log::warn!(
                    "cannot hold the displays on here: turn off screen blanking and the lock \
                     screen for the length of the show"
                );
                feed::BOARD.report(Reader::Displays, Health::Missing);
            }
            return;
        }
        self.keep(feed::RealPace.now(), Awake::hold, &feed::BOARD);
    }

    /// Lets the displays sleep again.
    pub fn let_go(&mut self) {
        self.release(&feed::BOARD);
    }
}

impl<H: Holds> Keeper<H> {
    /// True while the displays are held on.
    #[must_use]
    pub const fn holding(&self) -> bool {
        self.held.is_some()
    }

    fn keep(&mut self, now: Duration, start: impl FnOnce() -> H, board: &Board) {
        if let Some(held) = &mut self.held {
            if held.holding() {
                if now.saturating_sub(self.since) >= PROVEN {
                    board.report(Reader::Displays, Health::Well);
                }
                return;
            }
            self.stopped(now, board);
            return;
        }
        if now < self.next {
            return;
        }
        self.since = now;
        let mut held = start();
        if held.holding() {
            log::info!("holding the displays on while a projector window is open");
            self.held = Some(held);
        } else {
            self.stopped(now, board);
        }
    }

    fn stopped(&mut self, now: Duration, board: &Board) {
        self.held = None;
        let wait = self.revive.stopped(now.saturating_sub(self.since));
        self.next = now.saturating_add(wait);
        board.report(Reader::Displays, self.revive.health());
        if matches!(self.revive.stops(), 1 | 3) {
            log::warn!("what holds the displays on stopped: starting it again");
        }
    }

    fn release(&mut self, board: &Board) {
        if self.held.is_some() {
            log::info!("no projector window is open: the displays may sleep again");
        }
        if self.held.is_some() || !self.next.is_zero() {
            board.report(Reader::Displays, Health::Idle);
            *self = Self::default();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Instant;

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

    /// Holds the displays until its time has come.
    struct Until(Rc<Cell<Duration>>, Duration);

    impl Holds for Until {
        fn holding(&mut self) -> bool {
            self.0.get() < self.1
        }
    }

    #[test]
    fn the_displays_stay_held_all_week_though_the_helper_ends_every_day() {
        let clock = Rc::new(Cell::new(Duration::ZERO));
        let board = Board::new();
        let mut keeper = Keeper::default();
        let (mut starts, mut unheld) = (0, 0);
        for minute in 0..7 * 24 * 60_u32 {
            // A minute's frames, a second apart.
            for second in 0..60 {
                let now = Duration::from_secs(u64::from(minute * 60 + second));
                clock.set(now);
                keeper.keep(
                    now,
                    || {
                        starts += 1;
                        Until(clock.clone(), now + Duration::from_hours(23))
                    },
                    &board,
                );
                unheld += u32::from(!keeper.holding());
            }
        }
        assert_eq!(starts, 8);
        assert!(unheld <= 8 * 3, "{unheld} seconds of the week not held");
        assert_eq!(board.health(Reader::Displays), Health::Well);
        keeper.release(&board);
        assert!(!keeper.holding());
        assert_eq!(board.health(Reader::Displays), Health::Idle);
    }

    #[test]
    fn a_helper_that_cannot_hold_them_is_said_to_be_missing_and_tried_rarely() {
        let clock = Rc::new(Cell::new(Duration::ZERO));
        let board = Board::new();
        let mut keeper = Keeper::default();
        let mut starts = 0;
        for second in 0..24 * 3600 {
            let now = Duration::from_secs(second);
            clock.set(now);
            // It runs for a second, as PowerShell does before it fails.
            let start = || {
                starts += 1;
                Until(clock.clone(), now + Duration::from_secs(1))
            };
            keeper.keep(now, start, &board);
            if second == 60 {
                assert_eq!(board.health(Reader::Displays), Health::Missing);
            }
        }
        assert!((280..320).contains(&starts), "{starts}");
        assert_eq!(board.health(Reader::Displays), Health::Missing);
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
