//! The flight recorder's shared words: the one list of event names, and what every long-lived
//! thread says it is doing.
//!
//! Every crate of lumap writes its events through the `log` crate with an `event` key
//! (`log::info!(event = flight::CUE_GO, cue = id; "GO: {id}")`); the app's logger turns them into
//! one JSON object a line (see `docs/developers/logs.md`). The names live here, in the lowest
//! crate, so the same thing is spelled the same way wherever it is written and wherever it is
//! read back. A line with no `event` key is written as [`LOG`].
//!
//! Rust cannot ask another thread for its stack without unsafe code, so a thread that lives as
//! long as the app says what it is doing ([`thread`], [`Doing::now`]), and a frame that hangs is
//! written down together with what every one of them said last ([`threads`]).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A line of free text: a `log::` call that has no event name yet.
pub const LOG: &str = "log";
/// Lines were dropped because the writer could not keep up; `dropped` says how many.
pub const LOG_DROPPED: &str = "log.dropped";
/// A new part of a long run's log began: `number` its number, `before_bytes` and `before_lines`
/// what the newest parts held before it. The first line of every part after the head.
pub const LOG_PART: &str = "log.part";
/// The middle of a long run's log was dropped to keep it small: `from` and `to` the times on
/// either side of the gap, `dropped_bytes` and `dropped_lines` how much is gone.
pub const LOG_MIDDLE_DROPPED: &str = "log.middle_dropped";
/// The run began: version, system, processors, memory, what was asked of lumap.
pub const RUN_STARTED: &str = "run.started";
/// The computer this run is on: its system, processors and memory.
pub const RUN_MACHINE: &str = "run.machine";
/// The graphics card this run draws with: adapter, backend, driver.
pub const RUN_GPU: &str = "run.gpu";
/// The run ended the way it should: the last line of a clean run.
pub const RUN_ENDED: &str = "run.ended";
/// The run before this one never wrote [`RUN_ENDED`]: its id and its files.
pub const RUN_PREVIOUS_ENDED_UNCLEAN: &str = "run.previous_ended_unclean";
/// A thread panicked: the message, the place and the backtrace.
pub const RUN_PANIC: &str = "run.panic";
/// A frame has stood still: in which part, for how long, and what every thread was doing.
pub const RUN_HANG: &str = "run.hang";
/// The frame that stood still came back: how long it was.
pub const RUN_HANG_ENDED: &str = "run.hang_ended";
/// lumap starts itself again (a stuck live show, a lost graphics card) and ends this run.
pub const RUN_RESTARTING: &str = "run.restarting";
/// Once a second: frames, frame times, the heaviest part, missed pictures, processor, memory.
pub const HEARTBEAT: &str = "heartbeat";
/// One frame took longer than its budget: the parts and the three heaviest sources.
pub const FRAME_SLOW: &str = "frame.slow";
/// A show file is open: its name, how many projectors, surfaces and sources.
pub const SHOW_OPENED: &str = "show.opened";
/// Show mode began: the show is live.
pub const SHOW_STARTED: &str = "show.started";
/// Show mode ended.
pub const SHOW_ENDED: &str = "show.ended";
/// A cue was started.
pub const CUE_GO: &str = "cue.go";
/// The camera stopped sending pictures.
pub const CAMERA_LOST: &str = "camera.lost";
/// The camera sends pictures (again).
pub const CAMERA_FOUND: &str = "camera.found";
/// A source could not be opened or stopped working.
pub const SOURCE_FAILED: &str = "source.failed";
/// The graphics card stopped answering.
pub const GPU_DEVICE_LOST: &str = "gpu.device_lost";
/// The show was saved by itself.
pub const AUTOSAVE_SAVED: &str = "autosave.saved";
/// Saving the show by itself failed.
pub const AUTOSAVE_FAILED: &str = "autosave.failed";
/// What the updater decided: nothing new, an offer, a download, an install, a refusal.
pub const UPDATE_DECIDED: &str = "update.decided";
/// A report folder was written for sending.
pub const REPORT_SAVED: &str = "report.saved";

/// Every event name, with what it means: the list the docs and the reader go by.
pub const EVENTS: &[(&str, &str)] = &[
    (LOG, "a line of free text with no event name yet"),
    (
        LOG_DROPPED,
        "lines were dropped because the writer could not keep up",
    ),
    (LOG_PART, "a new part of a long run's log began"),
    (
        LOG_MIDDLE_DROPPED,
        "the middle of a long run's log was dropped to keep it small",
    ),
    (RUN_STARTED, "the run began"),
    (RUN_MACHINE, "the computer this run is on"),
    (RUN_GPU, "the graphics card this run draws with"),
    (RUN_ENDED, "the run ended the way it should"),
    (
        RUN_PREVIOUS_ENDED_UNCLEAN,
        "the run before this one died without saying so",
    ),
    (RUN_PANIC, "a thread panicked"),
    (RUN_HANG, "a frame has stood still"),
    (RUN_HANG_ENDED, "the frame that stood still came back"),
    (
        RUN_RESTARTING,
        "lumap starts itself again and ends this run",
    ),
    (
        HEARTBEAT,
        "once a second: where the time and the processor went",
    ),
    (FRAME_SLOW, "one frame took longer than its budget"),
    (SHOW_OPENED, "a show file is open"),
    (SHOW_STARTED, "show mode began"),
    (SHOW_ENDED, "show mode ended"),
    (CUE_GO, "a cue was started"),
    (CAMERA_LOST, "the camera stopped sending pictures"),
    (CAMERA_FOUND, "the camera sends pictures"),
    (
        SOURCE_FAILED,
        "a source could not be opened or stopped working",
    ),
    (GPU_DEVICE_LOST, "the graphics card stopped answering"),
    (AUTOSAVE_SAVED, "the show was saved by itself"),
    (AUTOSAVE_FAILED, "saving the show by itself failed"),
    (UPDATE_DECIDED, "what the updater decided"),
    (REPORT_SAVED, "a report folder was written"),
];

/// True when `name` is one of [`EVENTS`].
#[must_use]
pub fn known(name: &str) -> bool {
    EVENTS.iter().any(|(n, _)| *n == name)
}

/// What one thread is doing, and since when.
type Slot = Arc<Mutex<(&'static str, Instant)>>;

/// Every thread that has said what it does.
static THREADS: Mutex<Vec<(&'static str, Slot)>> = Mutex::new(Vec::new());

fn registry() -> std::sync::MutexGuard<'static, Vec<(&'static str, Slot)>> {
    THREADS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A thread's own line in the registry; gone when dropped.
#[derive(Debug)]
pub struct Doing {
    name: &'static str,
    slot: Slot,
}

/// Enters the calling thread into the registry as `name`, doing `what`. Keep the handle for as
/// long as the thread lives.
#[must_use]
pub fn thread(name: &'static str, what: &'static str) -> Doing {
    let slot: Slot = Arc::new(Mutex::new((what, Instant::now())));
    registry().push((name, Arc::clone(&slot)));
    Doing { name, slot }
}

impl Doing {
    /// Says what the thread does from here on. Cheap enough for every pass of a loop: one
    /// uncontended lock, nothing allocated.
    pub fn now(&self, what: &'static str) {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.0 != what {
            *slot = (what, Instant::now());
        }
    }

    /// The name the thread entered itself under.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }
}

impl Drop for Doing {
    fn drop(&mut self) {
        registry().retain(|(_, slot)| !Arc::ptr_eq(slot, &self.slot));
    }
}

/// What a thread said last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadSays {
    /// The thread's name.
    pub name: &'static str,
    /// What it is doing.
    pub doing: &'static str,
    /// For how long.
    pub since: Duration,
}

/// What every entered thread is doing at `now`, in the order they entered.
#[must_use]
pub fn threads(now: Instant) -> Vec<ThreadSays> {
    registry()
        .iter()
        .map(|(name, slot)| {
            let (doing, at) = *slot.lock().unwrap_or_else(PoisonError::into_inner);
            ThreadSays {
                name,
                doing,
                since: now.saturating_duration_since(at),
            }
        })
        .collect()
}

/// [`threads`] in one line: `frame loop: the panels (2.1 s); camera reader: waiting (0.0 s)`.
#[must_use]
pub fn threads_line(says: &[ThreadSays]) -> String {
    let parts: Vec<String> = says
        .iter()
        .map(|t| format!("{}: {} ({:.1} s)", t.name, t.doing, t.since.as_secs_f32()))
        .collect();
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_dotted_lower_case_and_listed_once() {
        for (i, (name, meaning)) in EVENTS.iter().enumerate() {
            assert!(
                name.chars()
                    .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_'),
                "{name}"
            );
            assert!(!name.starts_with('.') && !name.ends_with('.'), "{name}");
            assert!(!meaning.is_empty(), "{name}");
            assert!(
                EVENTS[..i].iter().all(|(other, _)| other != name),
                "{name} is listed twice"
            );
            assert!(known(name));
        }
        assert!(known(HEARTBEAT) && known(RUN_HANG) && known(FRAME_SLOW));
        assert!(!known("run.unknown"));
    }

    #[test]
    fn threads_say_what_they_do_and_leave_when_dropped() {
        let mine = |now: Instant| -> Vec<ThreadSays> {
            threads(now)
                .into_iter()
                .filter(|t| t.name.starts_with("flight-test-"))
                .collect()
        };
        let reader = thread("flight-test-reader", "starting");
        assert_eq!(reader.name(), "flight-test-reader");
        let writer = thread("flight-test-writer", "idle");
        let later = Instant::now() + Duration::from_secs(3);
        let says = mine(later);
        assert_eq!(says.len(), 2);
        assert_eq!(
            (says[0].name, says[0].doing),
            ("flight-test-reader", "starting")
        );
        assert!(says[0].since >= Duration::from_secs(2), "{says:?}");
        reader.now("waiting for a picture");
        // Saying the same thing again does not start its time over.
        writer.now("idle");
        let says = mine(later);
        assert_eq!(says[0].doing, "waiting for a picture");
        assert!(says[1].since >= Duration::from_secs(2), "{says:?}");
        let line = threads_line(&says);
        assert!(
            line.starts_with("flight-test-reader: waiting for a picture ("),
            "{line}"
        );
        assert!(line.contains("; flight-test-writer: idle ("), "{line}");
        drop(reader);
        let says = mine(later);
        assert_eq!(says.len(), 1);
        assert_eq!(says[0].name, "flight-test-writer");
        drop(writer);
        assert!(mine(later).is_empty());
        assert_eq!(threads_line(&[]), "");
    }
}
