//! Coming back when the graphics card is taken away without a panic.
//!
//! A driver that resets, a card that is unplugged or a display that sleeps on some drivers
//! takes the device away. wgpu then calls the device's lost callback once and turns every
//! later call into an error, which lumap's renderer writes to the log and carries on past, and
//! egui-wgpu skips every frame it cannot present. Nothing panics and the frame loop keeps
//! beating, so the panic road in [`super::after_panic`] never sees it: the wall just stays
//! dead. eframe holds the device and its surfaces and has no way to build them again in a
//! running app, so the picture comes back by the same restart as a panic, with the same cap:
//! the lost callback only raises a flag ([`DeviceLost::report`]), since it is called from
//! inside wgpu with its locks held, and the heartbeat thread acts on it once a second
//! ([`after_device_lost`]).

use super::{last, not_again_sentence, now_unix_secs, open, start_again, too_many, QUIET};
use std::ffi::OsString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Why lumap starts again, as the log says it.
pub const WHY_LOST: &str = "the graphics card was lost";

/// Raised by the device's lost callback, from whatever thread wgpu calls it on; read by a
/// [`LostWatch`]. Clones share the one flag.
#[derive(Debug, Clone, Default)]
pub struct DeviceLost(Arc<AtomicBool>);

impl DeviceLost {
    /// The device is gone: nothing can be drawn on it again.
    pub fn report(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// True once the device was reported lost.
    #[must_use]
    pub fn is_lost(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// What to do about the device now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    /// The device is fine.
    Fine,
    /// Start lumap again now.
    Restart,
    /// lumap started itself again less than [`QUIET`] seconds ago: try again at `until`
    /// (seconds since 1970).
    Wait {
        /// When a restart is allowed again.
        until: u64,
    },
    /// lumap already started itself again as often as the cap allows: it does not again.
    GiveUp,
}

/// What a lost device calls for, by the arguments lumap was started with (which carry the
/// times of its earlier restarts) at `now`. The cap comes first: once it is reached, waiting
/// would not help.
#[must_use]
pub fn decide(args: &[OsString], now: u64) -> Lost {
    if too_many(args, now) {
        return Lost::GiveUp;
    }
    match last(args) {
        // A clock that went back waits from the restart's own time, as `start_again` does,
        // so it never unlocks a loop.
        Some(then) if now.saturating_sub(then) < QUIET => Lost::Wait {
            until: then.saturating_add(QUIET),
        },
        _ => Lost::Restart,
    }
}

/// Keeps watch over one device's [`DeviceLost`] flag and decides, each time it is asked, what
/// to do, saying it in the log once rather than once a second.
#[derive(Debug, Default)]
pub struct LostWatch {
    lost: DeviceLost,
    /// No new decision before this time: a wait, or a start that did not happen.
    next_try: Option<u64>,
    given_up: bool,
}

impl LostWatch {
    /// Watches `lost`.
    #[must_use]
    pub fn new(lost: DeviceLost) -> Self {
        Self {
            lost,
            next_try: None,
            given_up: false,
        }
    }

    /// What to do at `now` with lumap started with `args`.
    pub fn handle(&mut self, args: &[OsString], now: u64) -> Lost {
        if !self.lost.is_lost() {
            return Lost::Fine;
        }
        if self.given_up {
            return Lost::GiveUp;
        }
        if let Some(until) = self.next_try.filter(|&until| now < until) {
            return Lost::Wait { until };
        }
        let step = decide(args, now);
        match step {
            Lost::Wait { until } => {
                log::error!(
                    "{WHY_LOST} less than {QUIET} s after lumap started itself again; \
                     it starts again in {} s",
                    until.saturating_sub(now)
                );
                self.next_try = Some(until);
            }
            Lost::GiveUp => {
                log::error!("{}", not_again_sentence(WHY_LOST));
                log::logger().flush();
                self.given_up = true;
            }
            // A start that comes back here did not happen: try again after a quiet spell.
            Lost::Restart => self.next_try = Some(now + QUIET),
            Lost::Fine => {}
        }
        step
    }
}

/// Called once a second by the heartbeat thread: when the device was reported lost and the
/// cap allows it, starts lumap again with what the app has open and ends this process. Does
/// nothing when the app is not running (a command-line run, a test).
pub fn after_device_lost(watch: &mut LostWatch) {
    if !watch.lost.is_lost() {
        return;
    }
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if watch.handle(&args, now_unix_secs()) == Lost::Restart {
        if let Some(resume) = open() {
            start_again(&resume, QUIET, WHY_LOST);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{AT, BEFORE};
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn a_lost_device_restarts_waits_out_the_quiet_minute_and_stops_at_the_cap() {
        assert_eq!(decide(&[], 1000), Lost::Restart);
        assert_eq!(decide(&os(&["--resumed-at=900"]), 1000), Lost::Restart);
        assert_eq!(
            decide(&os(&["--resumed-at=980"]), 1000),
            Lost::Wait { until: 1040 }
        );
        // A clock that went back waits for the restart's own time and the minute after it.
        assert_eq!(
            decide(&os(&["--resumed-at=5000"]), 1000),
            Lost::Wait { until: 5060 }
        );
        let capped = os(&[&format!("{AT}=1000"), &format!("{BEFORE}=200,600")]);
        assert_eq!(decide(&capped, 1100), Lost::GiveUp);
        // Restarts older than the window no longer count.
        assert_eq!(decide(&capped, 1000 + 1800), Lost::Restart);
    }

    #[test]
    fn the_watch_acts_only_once_the_callback_reports_the_device_lost() {
        let flag = DeviceLost::default();
        let mut watch = LostWatch::new(flag.clone());
        assert_eq!(watch.handle(&[], 1000), Lost::Fine);
        // wgpu calls the lost callback on a thread of its own choosing.
        let reporter = flag.clone();
        std::thread::spawn(move || reporter.report())
            .join()
            .unwrap();
        assert!(flag.is_lost());
        assert_eq!(watch.handle(&[], 1000), Lost::Restart);
        // The start did not happen (a test runs no app): the next try waits the quiet minute.
        assert_eq!(watch.handle(&[], 1001), Lost::Wait { until: 1060 });
        assert_eq!(watch.handle(&[], 1060), Lost::Restart);
    }

    #[test]
    fn the_watch_waits_then_restarts_and_gives_up_for_good_at_the_cap() {
        let flag = DeviceLost::default();
        flag.report();
        let mut watch = LostWatch::new(flag.clone());
        let just_restarted = os(&["--resumed-at=990"]);
        assert_eq!(
            watch.handle(&just_restarted, 1000),
            Lost::Wait { until: 1050 }
        );
        assert_eq!(
            watch.handle(&just_restarted, 1049),
            Lost::Wait { until: 1050 }
        );
        assert_eq!(watch.handle(&just_restarted, 1050), Lost::Restart);

        let capped = os(&[&format!("{AT}=990"), &format!("{BEFORE}=200,600")]);
        let mut watch = LostWatch::new(flag);
        assert_eq!(watch.handle(&capped, 1000), Lost::GiveUp);
        // Given up stays given up, even once the window has passed.
        assert_eq!(watch.handle(&capped, 99_999), Lost::GiveUp);
    }

    #[test]
    fn nothing_restarts_from_a_lost_device_unless_the_app_is_running() {
        // No app has noted what it has open in this test binary, so this returns.
        let flag = DeviceLost::default();
        flag.report();
        let mut watch = LostWatch::new(flag);
        after_device_lost(&mut watch);
        after_device_lost(&mut LostWatch::default());
    }
}
