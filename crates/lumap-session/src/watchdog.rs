//! Stall detection for show mode.
//!
//! The render loop beats a heartbeat every frame. A watchdog thread checks it; if the loop has
//! not beaten for longer than the stall limit it writes that to the log. During a live show a
//! second one ([`Watchdog::guard`]) starts lumap again when a frame is stuck (see
//! `crate::recover`). This cannot fix a hung GPU driver, but it does turn a silent frozen
//! projector into a logged event and a show that comes back.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long a live show may stand still in one part of a frame before lumap starts again.
pub const LIVE_LIMIT: Duration = Duration::from_secs(20);
/// Checks in a row that must find the app stuck, so a computer that slept in the middle of a
/// frame is not taken for one that hangs.
const IN_A_ROW: u32 = 2;

/// File boxes that are open, and when the last one closed.
static WAITING: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

fn waiting() -> std::sync::MutexGuard<'static, (u32, Option<Instant>)> {
    WAITING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Held while the app waits for a person in a box of the system's own: standing still then is
/// not a freeze.
#[derive(Debug)]
pub struct ForAPerson(());

impl ForAPerson {
    /// The box opens.
    #[must_use]
    pub fn wait() -> Self {
        waiting().0 += 1;
        Self(())
    }
}

impl Drop for ForAPerson {
    fn drop(&mut self) {
        let mut waiting = waiting();
        waiting.0 = waiting.0.saturating_sub(1);
        waiting.1 = Some(Instant::now());
    }
}

/// True while a box is open, and for `after` once it has closed.
fn for_a_person(after: Duration) -> bool {
    let waiting = waiting();
    waiting.0 > 0 || waiting.1.is_some_and(|closed| closed.elapsed() < after)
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
        let mut reported = false;
        Self::every(limit / 4, move || {
            let since = heartbeat.since_last();
            let stall = stalled(since, limit);
            if stall && !reported {
                on_stall(since);
            }
            reported = stall;
        })
    }

    /// Calls `on_stuck` once with the part a frame has been stuck in for longer than `limit`,
    /// while `armed`. An app that rests between frames, or waits for a person in a file box,
    /// is not stuck.
    pub fn guard(
        heartbeat: Heartbeat,
        limit: Duration,
        armed: Arc<AtomicBool>,
        on_stuck: impl Fn(&'static str) + Send + 'static,
    ) -> Self {
        let mut seen = 0_u32;
        Self::every(limit / 4, move || {
            let stuck = heartbeat
                .stuck_in(limit)
                .filter(|_| armed.load(Ordering::Relaxed) && !for_a_person(limit));
            let Some(part) = stuck else {
                seen = 0;
                return;
            };
            seen = seen.saturating_add(1);
            if seen == IN_A_ROW {
                on_stuck(part);
            }
        })
    }

    /// Calls `check` every `tick` on a thread of its own.
    fn every(tick: Duration, mut check: impl FnMut() + Send + 'static) -> Self {
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let stop_pair = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("lumap-watchdog".into())
            .spawn(move || {
                let tick = tick.max(Duration::from_millis(10));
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
                    check();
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
    fn the_guard_acts_once_on_a_stuck_live_frame_and_on_nothing_else() {
        let limit = Duration::from_millis(200);
        let wait = Duration::from_millis(1200);
        let hb = Heartbeat::new();
        hb.beat();
        let armed = Arc::new(AtomicBool::new(true));
        let fired = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&fired);
        let _dog = Watchdog::guard(hb.clone(), limit, Arc::clone(&armed), move |part| {
            sink.lock().unwrap().push(part);
        });
        std::thread::sleep(wait);
        assert!(fired.lock().unwrap().is_empty(), "resting between frames");
        // Stuck while nothing is live: only the log hears of it.
        armed.store(false, Ordering::Relaxed);
        hb.doing("the panels");
        std::thread::sleep(wait);
        assert!(fired.lock().unwrap().is_empty(), "not live");
        // A file box is open: it waits for a person.
        let open = ForAPerson::wait();
        armed.store(true, Ordering::Relaxed);
        std::thread::sleep(wait);
        assert!(fired.lock().unwrap().is_empty(), "a file box");
        drop(open);
        std::thread::sleep(wait);
        assert_eq!(*fired.lock().unwrap(), ["the panels"], "once");
    }

    #[test]
    fn watchdog_drops_immediately_even_on_long_limits() {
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
