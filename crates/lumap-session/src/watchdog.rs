//! Stall detection for show mode.
//!
//! The render loop beats a heartbeat every frame. A watchdog thread checks it; if the loop has
//! not beaten for longer than the stall limit it writes that to the log. During a live show a
//! second one ([`Watchdog::guard`]) starts lumap again when a frame is stuck (see
//! `crate::recover`). This cannot fix a hung GPU driver, but it does turn a silent frozen
//! projector into a logged event and a show that comes back.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long a live show may stand still in one part of a frame before lumap starts again.
pub const LIVE_LIMIT: Duration = Duration::from_secs(20);
/// How long a frame may stand still in one part before the log says so (`run.hang`): well under
/// the five seconds after which Windows itself calls an app hung, and long enough that an
/// ordinary slow frame is not one.
pub const HANG: Duration = Duration::from_secs(2);
/// Checks in a row that must find the app stuck, so a computer that slept in the middle of a
/// frame, or between two, is not taken for one that hangs.
const IN_A_ROW: u32 = 2;
/// The part a hang is given when no frame was under way: one was due, and the event loop never
/// came round to it.
pub const BETWEEN_FRAMES: &str = "between frames";

/// Where lumap stood still, as it follows "stood still": `in the panels`, or `between frames`.
#[must_use]
pub fn place(part: &str) -> String {
    if part == BETWEEN_FRAMES {
        part.to_string()
    } else {
        format!("in {part}")
    }
}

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

/// What the frame loop is at.
#[derive(Debug, Clone, Copy)]
struct Doing {
    /// The part under way; empty while the loop rests.
    part: &'static str,
    since: Instant,
    /// The part belongs to a frame, not to the event loop around it.
    in_frame: bool,
    /// While the loop rests: when it asked to be woken. `None` when it waits for a person.
    due: Option<Instant>,
}

/// Shared "last frame" timestamp in milliseconds since the heartbeat was created.
#[derive(Debug, Clone)]
pub struct Heartbeat {
    start: Instant,
    last_ms: Arc<AtomicU64>,
    /// What is under way, and since when.
    doing: Arc<Mutex<Doing>>,
    /// The last parts begun, oldest first (at most [`TRAIL`]).
    trail: Arc<Mutex<VecDeque<&'static str>>>,
}

/// How many of the last parts begun a [`Heartbeat`] remembers: about one frame's worth.
pub const TRAIL: usize = 32;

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
            doing: Arc::new(Mutex::new(Doing {
                part: "",
                since: Instant::now(),
                in_frame: false,
                due: None,
            })),
            trail: Arc::new(Mutex::new(VecDeque::with_capacity(TRAIL))),
        }
    }

    /// The last parts of frames begun, oldest first: the way a frame came to the part it hangs
    /// in, for the freeze log.
    #[must_use]
    pub fn trail(&self) -> Vec<&'static str> {
        self.trail
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .copied()
            .collect()
    }

    /// Says what the frame is doing from here on; empty between frames, when an editor with
    /// nothing to draw rests for as long as it likes. Returns the part this ends and how long
    /// it took.
    pub fn doing(&self, what: &'static str) -> (&'static str, Duration) {
        let now = Instant::now();
        let ended = self.set(Doing {
            part: what,
            since: now,
            in_frame: !what.is_empty(),
            due: None,
        });
        if !what.is_empty() {
            let mut trail = self
                .trail
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if trail.len() == TRAIL {
                trail.pop_front();
            }
            trail.push_back(what);
        }
        (ended.part, now.saturating_duration_since(ended.since))
    }

    /// The event loop was woken to do `what`, which may or may not draw a frame.
    pub fn wakes(&self, what: &'static str) {
        self.beat();
        self.set(Doing {
            part: what,
            since: Instant::now(),
            in_frame: false,
            due: None,
        });
    }

    /// The event loop is done and rests until `due`; `None` when it waits for a person, for as
    /// long as that takes.
    pub fn rests_until(&self, due: Option<Instant>) {
        let now = Instant::now();
        self.set(Doing {
            part: "",
            since: now,
            in_frame: false,
            // What was due before it came to rest is due from now on.
            due: due.map(|due| due.max(now)),
        });
    }

    fn get(&self) -> Doing {
        *self
            .doing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set(&self, next: Doing) -> Doing {
        let mut doing = self
            .doing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::replace(&mut *doing, next)
    }

    /// What a frame that has gone on for longer than `limit` is stuck in. Only a frame: this is
    /// what a live show is started again for ([`Watchdog::guard`]).
    #[must_use]
    pub fn stuck_in(&self, limit: Duration) -> Option<&'static str> {
        let doing = self.get();
        (doing.in_frame && stalled(self.since_last(), limit)).then_some(doing.part)
    }

    /// Where the app has stood still for longer than `limit`, and for how long: in a part of a
    /// frame, in the event loop's own work, or [`BETWEEN_FRAMES`] when the loop was due to wake
    /// and did not. An app that rests until a person does something never stands still.
    #[must_use]
    pub fn standing_still(&self, limit: Duration) -> Option<(&'static str, Duration)> {
        let doing = self.get();
        let (part, since) = if doing.part.is_empty() {
            let due = doing.due?;
            (
                BETWEEN_FRAMES,
                Instant::now().saturating_duration_since(due),
            )
        } else {
            (doing.part, self.since_last())
        };
        stalled(since, limit).then_some((part, since))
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

/// What the hang watch has to tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hang {
    /// lumap has stood still in `part` for `since`.
    Began {
        /// The part of the frame it is in, or [`BETWEEN_FRAMES`].
        part: &'static str,
        /// How long since the frame loop last beat.
        since: Duration,
    },
    /// The frame came back after standing still for about `lasted`.
    Ended {
        /// The part it was first found stuck in.
        part: &'static str,
        /// How long it stood still, as far as the checks saw.
        lasted: Duration,
    },
}

/// Tells a hang's beginning and its end apart from what each check finds.
#[derive(Debug, Default)]
pub struct HangWatch {
    /// The part the frame was found stuck in, and how long it has stood still as last seen.
    hung: Option<(&'static str, Duration)>,
    /// Looks in a row that found it standing still.
    late: u32,
}

impl HangWatch {
    /// One look at the frame loop: `still` is where it stands still and for how long, `last` how
    /// long ago it last beat. A computer that slept wakes with its frame long overdue, and that
    /// frame goes on at once: only [`IN_A_ROW`] looks that find it standing still are a hang.
    fn look(&mut self, still: Option<(&'static str, Duration)>, last: Duration) -> Option<Hang> {
        self.late = if still.is_some() {
            self.late.saturating_add(1)
        } else {
            0
        };
        let still = still.filter(|_| self.late >= IN_A_ROW);
        let since = still.map_or(last, |(_, since)| since);
        self.check(still.map(|(part, _)| part), since)
    }

    /// One check: `stuck` is the part a frame is stuck in (none when it is not), `since` how
    /// long ago the frame loop last beat. Says something once when a hang begins and once
    /// when it ends.
    pub fn check(&mut self, stuck: Option<&'static str>, since: Duration) -> Option<Hang> {
        match (stuck, self.hung) {
            (Some(part), None) => {
                self.hung = Some((part, since));
                Some(Hang::Began { part, since })
            }
            (Some(_), Some((part, seen))) => {
                self.hung = Some((part, seen.max(since)));
                None
            }
            (None, Some((part, lasted))) => {
                self.hung = None;
                Some(Hang::Ended { part, lasted })
            }
            (None, None) => None,
        }
    }
}

/// Background checker.
#[derive(Debug)]
pub struct Watchdog {
    stop: Arc<(Mutex<bool>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl Watchdog {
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

    /// Tells `on` when lumap has stood still for longer than `limit`, in a part of a frame or
    /// between two ([`Heartbeat::standing_still`]), and again when it has come back. Unlike
    /// [`Watchdog::guard`] it does nothing about it: it is the evidence. An app that rests with
    /// no frame due, or waits for a person in a file box, does not hang.
    pub fn hang(heartbeat: Heartbeat, limit: Duration, on: impl Fn(Hang) + Send + 'static) -> Self {
        Self::hang_unless(heartbeat, limit, for_a_person, on)
    }

    /// [`Watchdog::hang`] with what says a person is being waited for passed in, so a test is
    /// not at the mercy of another test's file box (the real one is process-wide).
    fn hang_unless(
        heartbeat: Heartbeat,
        limit: Duration,
        waiting_for_a_person: impl Fn(Duration) -> bool + Send + 'static,
        on: impl Fn(Hang) + Send + 'static,
    ) -> Self {
        let mut watch = HangWatch::default();
        Self::every(limit / 4, move || {
            let still = heartbeat
                .standing_still(limit)
                .filter(|_| !waiting_for_a_person(limit));
            if let Some(hang) = watch.look(still, heartbeat.since_last()) {
                on(hang);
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
    fn a_heartbeat_remembers_the_last_parts_begun_but_not_the_rests_between_frames() {
        let hb = Heartbeat::new();
        assert!(hb.trail().is_empty());
        hb.doing("the Co-Pilot's steps");
        hb.doing("the companion's answer and its voice");
        hb.doing("");
        assert_eq!(
            hb.trail(),
            [
                "the Co-Pilot's steps",
                "the companion's answer and its voice"
            ]
        );
        let names: Vec<&'static str> = (0..TRAIL + 5)
            .map(|i| if i % 2 == 0 { "even" } else { "odd" })
            .collect();
        for name in &names {
            hb.clone().doing(name);
        }
        let trail = hb.trail();
        assert_eq!(
            trail.len(),
            TRAIL,
            "kept to its length, and shared by clones"
        );
        assert_eq!(trail.last(), names.last());
    }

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
        // Measured against the test's own clock: a busy machine may take any time between two
        // lines. A beat is kept in whole milliseconds.
        let rounding = Duration::from_millis(2);
        let first = Instant::now();
        hb.beat();
        assert!(hb.since_last() <= first.elapsed() + rounding);
        std::thread::sleep(Duration::from_millis(30));
        assert!(hb.since_last() >= Duration::from_millis(25));
        let second = Instant::now();
        hb.beat();
        assert!(hb.since_last() <= second.elapsed() + rounding);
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
        hb.doing("the panels");
        let fired = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&fired);
        let dog = Watchdog::hang_unless(
            hb.clone(),
            limit,
            |_| false,
            move |hang| {
                if let Hang::Began { since, .. } = hang {
                    sink.lock().unwrap().push(since);
                }
            },
        );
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
    fn a_hang_is_told_once_when_it_begins_and_once_when_it_ends() {
        let s = Duration::from_secs;
        let mut watch = HangWatch::default();
        assert_eq!(watch.check(None, s(0)), None, "nothing stuck");
        assert_eq!(
            watch.check(Some("the panels"), s(2)),
            Some(Hang::Began {
                part: "the panels",
                since: s(2)
            })
        );
        assert_eq!(
            watch.check(Some("the panels"), s(3)),
            None,
            "still the same hang"
        );
        // The frame moved on to another part without ending: one hang, not two.
        assert_eq!(watch.check(Some("the projector windows"), s(86)), None);
        assert_eq!(
            watch.check(None, s(0)),
            Some(Hang::Ended {
                part: "the panels",
                lasted: s(86)
            })
        );
        assert_eq!(watch.check(None, s(0)), None);
        assert!(matches!(
            watch.check(Some("the show"), s(2)),
            Some(Hang::Began { .. })
        ));
    }

    #[test]
    fn a_computer_that_slept_in_a_frame_or_between_two_did_not_hang() {
        let hour = Duration::from_hours(1);
        for part in ["showing the picture", BETWEEN_FRAMES] {
            let mut watch = HangWatch::default();
            // It wakes, one look finds the frame an hour late, and the frame goes on.
            assert_eq!(watch.look(Some((part, hour)), hour), None, "{part}");
            assert_eq!(watch.look(None, Duration::ZERO), None, "{part}");
            // Still there at the next look: a hang, told once.
            assert_eq!(watch.look(Some((part, hour)), hour), None, "{part}");
            assert_eq!(
                watch.look(Some((part, hour)), hour),
                Some(Hang::Began { part, since: hour })
            );
            assert_eq!(watch.look(Some((part, hour)), hour), None, "{part}");
            assert!(matches!(
                watch.look(None, Duration::ZERO),
                Some(Hang::Ended { .. })
            ));
        }
    }

    /// Waits up to `bound` for `done`, looking every 10 ms.
    fn until(bound: Duration, done: impl Fn() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < bound {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        done()
    }

    #[test]
    fn the_hang_watch_tells_of_a_stuck_frame_and_not_of_a_file_box() {
        let limit = Duration::from_millis(100);
        let hb = Heartbeat::new();
        hb.beat();
        let told = Arc::new(Mutex::new(Vec::new()));
        // Whether a file box is open is this test's own, not the process-wide one another
        // test may hold at the same time.
        let file_box = Arc::new(AtomicBool::new(false));
        let sink = Arc::clone(&told);
        let open = Arc::clone(&file_box);
        let _dog = Watchdog::hang_unless(
            hb.clone(),
            limit,
            move |_| open.load(Ordering::Relaxed),
            move |hang| sink.lock().unwrap().push(hang),
        );
        // Four times the limit (sixteen checks): an app resting between frames never hangs.
        std::thread::sleep(limit * 4);
        assert!(told.lock().unwrap().is_empty(), "resting between frames");
        // Stuck behind a file box: a person is being waited for, not a hang.
        file_box.store(true, Ordering::Relaxed);
        hb.doing("the panels");
        std::thread::sleep(limit * 4);
        assert!(told.lock().unwrap().is_empty(), "a file box");
        file_box.store(false, Ordering::Relaxed);
        assert!(
            until(Duration::from_secs(10), || !told.lock().unwrap().is_empty()),
            "the hang was never told"
        );
        {
            let told = told.lock().unwrap();
            assert_eq!(told.len(), 1, "{told:?}");
            assert!(matches!(told[0], Hang::Began { part: "the panels", since } if since > limit));
        }
        hb.beat();
        hb.doing("");
        assert!(
            until(Duration::from_secs(10), || told.lock().unwrap().len() >= 2),
            "its end was never told"
        );
        // Told once each: a few more checks say nothing new.
        std::thread::sleep(limit);
        let told = told.lock().unwrap();
        assert_eq!(told.len(), 2, "{told:?}");
        assert!(matches!(
            told[1],
            Hang::Ended {
                part: "the panels",
                ..
            }
        ));
    }

    #[test]
    fn a_frame_that_was_due_and_never_came_is_told_as_a_hang_between_frames() {
        let limit = Duration::from_millis(100);
        let hb = Heartbeat::new();
        hb.beat();
        let told = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&told);
        let _dog = Watchdog::hang_unless(
            hb.clone(),
            limit,
            |_| false,
            move |hang| sink.lock().unwrap().push(hang),
        );
        // At rest until a person does something, and until a time still to come: no hang.
        hb.rests_until(None);
        std::thread::sleep(limit * 4);
        hb.rests_until(Some(Instant::now() + Duration::from_mins(1)));
        std::thread::sleep(limit * 4);
        assert!(told.lock().unwrap().is_empty(), "resting");
        // A frame was due at once, and the loop does not come round to it.
        hb.rests_until(Some(Instant::now()));
        assert!(
            until(Duration::from_secs(10), || !told.lock().unwrap().is_empty()),
            "the hang was never told"
        );
        assert!(
            matches!(
                told.lock().unwrap()[0],
                Hang::Began { part: BETWEEN_FRAMES, since } if since > limit
            ),
            "{told:?}"
        );
        assert_eq!(hb.stuck_in(limit), None, "nothing starts lumap again");
        // It comes round at last.
        hb.wakes("an event for a window");
        hb.rests_until(None);
        assert!(
            until(Duration::from_secs(10), || told.lock().unwrap().len() >= 2),
            "its end was never told"
        );
        assert!(matches!(
            told.lock().unwrap()[1],
            Hang::Ended {
                part: BETWEEN_FRAMES,
                ..
            }
        ));
    }

    #[test]
    fn work_of_the_event_loop_is_named_when_it_hangs_but_starts_nothing_again() {
        let limit = Duration::from_millis(10);
        let hb = Heartbeat::new();
        hb.beat();
        // A long rest before it does not count against the event that ends the rest.
        std::thread::sleep(Duration::from_millis(100));
        let woken = Instant::now();
        hb.wakes("an event for a window");
        assert!(hb.since_last() <= woken.elapsed() + Duration::from_millis(2));
        std::thread::sleep(Duration::from_millis(30));
        let still = hb.standing_still(limit);
        assert!(
            matches!(still, Some(("an event for a window", since)) if since > limit),
            "{still:?}"
        );
        assert_eq!(hb.stuck_in(limit), None, "no frame was under way");
        assert!(hb.trail().is_empty(), "it is no part of a frame");
        // A frame begins inside it.
        hb.doing("the panels");
        assert_eq!(hb.stuck_in(limit), Some("the panels"));
    }

    #[test]
    fn where_it_stood_still_reads_as_a_sentence() {
        assert_eq!(place("the panels"), "in the panels");
        assert_eq!(place(BETWEEN_FRAMES), "between frames");
    }

    #[test]
    fn watchdog_drops_immediately_even_on_long_limits() {
        let hb = Heartbeat::new();
        let dog = Watchdog::hang(hb, Duration::from_secs(30), |_| {});
        let start = Instant::now();
        drop(dog);
        // It looks every 7.5 s: one that waited for its next look would take that long.
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "watchdog drop took {:?}",
            start.elapsed()
        );
    }
}
