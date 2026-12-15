//! Stall detection for show mode.
//!
//! The render loop beats a heartbeat every frame. A watchdog thread checks it; if the loop has
//! not beaten for longer than the stall limit the configured action runs (log, or relaunch the
//! show). This cannot fix a hung GPU driver, but it does turn a silent frozen projector into a
//! logged event and, when asked, a restarted show.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Maximum number of consecutive stall relaunches before giving up to prevent reboot loops.
pub const MAX_STALL_RELAUNCHES: u32 = 3;
/// Environment variable tracking consecutive stall relaunches across child processes.
pub const RELAUNCH_COUNT_ENV: &str = "LUMAP_STALL_RELAUNCHES";

/// Whether another stall relaunch is allowed given `count` previous relaunches.
#[must_use]
pub const fn can_relaunch(count: u32) -> bool {
    count < MAX_STALL_RELAUNCHES
}

/// Shared "last frame" timestamp in milliseconds since the heartbeat was created.
#[derive(Debug, Clone)]
pub struct Heartbeat {
    start: Instant,
    last_ms: Arc<AtomicU64>,
    /// The part of the frame under way, and since when.
    doing: Arc<Mutex<(&'static str, Instant)>>,
}

impl Default for Heartbeat {
    fn default() -> Self {
        Self::new()
    }
}

impl Heartbeat {
    /// Creates a heartbeat that has just beaten.
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            last_ms: Arc::new(AtomicU64::new(0)),
            doing: Arc::new(Mutex::new(("", Instant::now()))),
        }
    }

    /// Says what the frame is doing from here on; empty between frames, when an editor with
    /// nothing to draw rests for as long as it likes. Returns the part this ends and how long
    /// it took.
    pub fn doing(&self, what: &'static str) -> (&'static str, Duration) {
        let now = Instant::now();
        let mut doing = self
            .doing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (ended, since) = std::mem::replace(&mut *doing, (what, now));
        (ended, now.saturating_duration_since(since))
    }

    /// What a frame that has gone on for longer than `limit` is stuck in.
    #[must_use]
    pub fn stuck_in(&self, limit: Duration) -> Option<&'static str> {
        let (what, _) = *self
            .doing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (!what.is_empty() && stalled(self.since_last(), limit)).then_some(what)
    }

    /// Records a frame.
    pub fn beat(&self) {
        self.last_ms
            .store(self.start.elapsed().as_millis() as u64, Ordering::Relaxed);
    }

    /// Time since the last beat.
    pub fn since_last(&self) -> Duration {
        let now = self.start.elapsed().as_millis() as u64;
        Duration::from_millis(now.saturating_sub(self.last_ms.load(Ordering::Relaxed)))
    }
}

/// True when `since_last` exceeds the limit.
pub fn stalled(since_last: Duration, limit: Duration) -> bool {
    since_last > limit
}

/// Background checker.
#[derive(Debug)]
pub struct Watchdog {
    stop: Arc<(Mutex<bool>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl Watchdog {
    /// Starts checking `heartbeat` every `limit / 4`; calls `on_stall` once per stall.
    pub fn spawn(
        heartbeat: Heartbeat,
        limit: Duration,
        on_stall: impl Fn(Duration) + Send + 'static,
    ) -> Self {
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let stop_pair = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("lumap-watchdog".into())
            .spawn(move || {
                let tick = (limit / 4).max(Duration::from_millis(10));
                let mut reported = false;
                let (lock, cvar) = &*stop_pair;
                let mut stopped = lock
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                while !*stopped {
                    let (guard, _) = cvar
                        .wait_timeout(stopped, tick)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    stopped = guard;
                    if *stopped {
                        break;
                    }
                    drop(stopped);
                    let since = heartbeat.since_last();
                    if stalled(since, limit) {
                        if !reported {
                            on_stall(since);
                            reported = true;
                        }
                    } else {
                        reported = false;
                    }
                    stopped = lock
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
            })
            .ok();
        Self { stop, thread }
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.stop;
        {
            let mut stopped = lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *stopped = true;
            cvar.notify_all();
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Relaunches the current executable with the same arguments and exits this process.
///
/// Used by `lumap show --restart-on-stall`. Returns only if the relaunch failed or the retry
/// cap (`MAX_STALL_RELAUNCHES`) was reached.
pub fn relaunch_self() -> std::io::Error {
    let count: u32 = std::env::var(RELAUNCH_COUNT_ENV)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if !can_relaunch(count) {
        return std::io::Error::other("maximum stall relaunches reached");
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return e,
    };
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match std::process::Command::new(exe)
        .args(args)
        .env(RELAUNCH_COUNT_ENV, (count + 1).to_string())
        .spawn()
    {
        Ok(_) => std::process::exit(3),
        Err(e) => e,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn stall_rule() {
        assert!(!stalled(
            Duration::from_millis(100),
            Duration::from_millis(200)
        ));
        assert!(stalled(
            Duration::from_millis(300),
            Duration::from_millis(200)
        ));
    }

    #[test]
    fn heartbeat_measures_gaps() {
        let hb = Heartbeat::default();
        hb.beat();
        assert!(hb.since_last() < Duration::from_millis(500));
        std::thread::sleep(Duration::from_millis(30));
        assert!(hb.since_last() >= Duration::from_millis(25));
        hb.beat();
        assert!(hb.since_last() < Duration::from_millis(25));
    }

    #[test]
    fn a_frame_that_hangs_names_its_part_and_a_resting_editor_is_not_stuck() {
        let hb = Heartbeat::new();
        hb.beat();
        std::thread::sleep(Duration::from_millis(30));
        let limit = Duration::from_millis(10);
        assert_eq!(hb.stuck_in(limit), None, "between frames");
        hb.doing("the panels");
        assert_eq!(hb.stuck_in(limit), Some("the panels"));
        assert_eq!(hb.stuck_in(Duration::from_mins(1)), None);
        std::thread::sleep(Duration::from_millis(30));
        let (part, took) = hb.doing("the projector windows");
        assert_eq!(part, "the panels");
        assert!(took >= Duration::from_millis(25), "took {took:?}");
        assert_eq!(hb.doing("").0, "the projector windows");
        assert_eq!(hb.stuck_in(limit), None, "between frames again");
    }

    #[test]
    fn watchdog_fires_once_per_stall_and_recovers() {
        // Margins wide enough for a busy CI runner, where a 20 ms sleep can take ten times as
        // long (macOS coalesces timers): beats come every 20 ms against a 600 ms limit, and a
        // stall is waited out for well over twice the limit.
        let limit = Duration::from_millis(600);
        let stall = Duration::from_millis(1500);
        let hb = Heartbeat::new();
        let fired = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&fired);
        let dog = Watchdog::spawn(hb.clone(), limit, move |d| {
            sink.lock().unwrap().push(d);
        });
        // Keep beating: no stall.
        for _ in 0..10 {
            hb.beat();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(fired.lock().unwrap().is_empty());
        // Stop beating: exactly one report, however long the stall lasts.
        std::thread::sleep(stall);
        assert_eq!(fired.lock().unwrap().len(), 1);
        assert!(fired.lock().unwrap()[0] > limit);
        // Recover, then stall again: a second report.
        hb.beat();
        std::thread::sleep(stall);
        assert_eq!(fired.lock().unwrap().len(), 2);
        drop(dog);
    }

    #[test]
    fn watchdog_drops_immediately_even_on_long_limits_and_caps_relaunch() {
        assert!(can_relaunch(0));
        assert!(can_relaunch(MAX_STALL_RELAUNCHES - 1));
        assert!(!can_relaunch(MAX_STALL_RELAUNCHES));
        assert!(!can_relaunch(MAX_STALL_RELAUNCHES + 1));

        let hb = Heartbeat::new();
        let dog = Watchdog::spawn(hb, Duration::from_secs(30), |_| {});
        let start = Instant::now();
        drop(dog);
        assert!(
            start.elapsed() < Duration::from_millis(200),
            "watchdog drop took {:?}",
            start.elapsed()
        );
    }
}
