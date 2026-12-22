//! What the frame loop leaves for the flight recorder: the numbers of the last second, for the
//! heartbeat a thread of its own writes, and which slow frames are worth a line.
//!
//! The frame loop only adds to a few counters behind a lock nobody else holds for longer than
//! it takes to copy them (no file, no system call, nothing allocated once the first second has
//! passed). Reading the processor and writing the line happen on the sampler's thread.

use crate::pace::Part;
use lumap_render::gpu_time::CardTime;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A frame that takes longer than this many refreshes of the display is a slow frame.
pub const SLOW_FRAME_REFRESHES: u32 = 2;
/// At most one slow frame is written in this long; the others are counted.
pub const SLOW_SAY_EVERY: Duration = Duration::from_secs(1);
/// How often the heartbeat is written.
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(1);
/// While nothing is drawn (an editor at rest), only every this many heartbeats is written.
pub const IDLE_EVERY: u32 = 10;
/// Frame times kept for one second, at most: a sampler that stops must not let them grow.
const TIMES: usize = 1024;

/// How long a frame may take on a display that refreshes every `refresh`.
#[must_use]
pub fn slow_budget(refresh: Duration) -> Duration {
    refresh * SLOW_FRAME_REFRESHES
}

/// Decides which slow frames are written: the first, then one every [`SLOW_SAY_EVERY`], each
/// with the count of those passed over since the one before.
#[derive(Debug, Default)]
pub struct SlowFrames {
    said: Option<Instant>,
    passed_over: u32,
}

impl SlowFrames {
    /// A frame that ended at `now` took `took` against `budget`. `Some(n)` when it is to be
    /// written, `n` being the slow frames not written since the last one that was.
    pub fn judge(&mut self, took: Duration, budget: Duration, now: Instant) -> Option<u32> {
        if took <= budget {
            return None;
        }
        let due = self
            .said
            .is_none_or(|at| now.saturating_duration_since(at) >= SLOW_SAY_EVERY);
        if due {
            self.said = Some(now);
            Some(std::mem::take(&mut self.passed_over))
        } else {
            self.passed_over = self.passed_over.saturating_add(1);
            None
        }
    }
}

#[derive(Debug, Default)]
struct Inner {
    frames: u32,
    times_ms: Vec<f32>,
    parts: [Duration; 5],
    on_air: bool,
    slow: u32,
    /// What the graphics card took for each projector picture of this second.
    card_ms: Vec<f32>,
    /// The last of them, with the clock it was taken by.
    card_last: Option<(f32, &'static str)>,
    /// Missed pictures since the run began, by projector.
    missed_by: Vec<(String, u64)>,
    /// What [`Stats::second`] last saw of them, all projectors together.
    missed_seen: u64,
}

/// The frame loop's counters, shared with the sampler.
#[derive(Debug, Clone, Default)]
pub struct Stats(Arc<Mutex<Inner>>);

/// What the graphics card took for the projector pictures of one second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardMs {
    /// A picture, on average, in milliseconds.
    pub ms: f32,
    /// The longest.
    pub slowest_ms: f32,
    /// The clock it was taken by ([`CardTime::by`]).
    pub by: &'static str,
}

/// What one second of frames came to.
#[derive(Debug, Clone, PartialEq)]
pub struct Second {
    /// Frames begun.
    pub frames: u32,
    /// The median time from one frame's start to the next, in milliseconds.
    pub median_ms: f32,
    /// The longest.
    pub slowest_ms: f32,
    /// The part of the frame that took the most.
    pub part: Part,
    /// What it took a frame, on average, in milliseconds.
    pub part_ms: f32,
    /// A show was on.
    pub on_air: bool,
    /// Frames over their budget.
    pub slow: u32,
    /// What the graphics card took; `None` when nothing was measured.
    pub card: Option<CardMs>,
    /// Pictures the projectors missed in this second.
    pub missed: u64,
    /// Pictures missed since the run began, as `left=14 right=2`; empty when none.
    pub missed_by: String,
}

impl Stats {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A frame began `gap` after the one before, whose parts took `parts`.
    pub fn frame(&self, gap: Duration, parts: [Duration; 5], on_air: bool, slow: bool) {
        let mut inner = self.inner();
        inner.frames = inner.frames.saturating_add(1);
        if inner.times_ms.len() < TIMES {
            inner.times_ms.push(gap.as_secs_f32() * 1000.0);
        }
        for (sum, part) in inner.parts.iter_mut().zip(parts) {
            *sum += part;
        }
        inner.on_air = on_air;
        inner.slow += u32::from(slow);
    }

    /// The graphics card finished a projector picture.
    pub fn card(&self, time: CardTime) {
        let ms = time.took().as_secs_f32() * 1000.0;
        let mut inner = self.inner();
        if inner.card_ms.len() < TIMES {
            inner.card_ms.push(ms);
        }
        inner.card_last = Some((ms, time.by()));
    }

    /// The last projector picture the card is known to have finished: its milliseconds and the
    /// clock. `None` once a whole second went by without one.
    #[must_use]
    pub fn card_last(&self) -> Option<(f32, &'static str)> {
        self.inner().card_last
    }

    /// A projector missed `n` pictures.
    pub fn missed(&self, projector: &str, n: u32) {
        if n == 0 {
            return;
        }
        let mut inner = self.inner();
        if let Some((_, sum)) = inner.missed_by.iter_mut().find(|(id, _)| id == projector) {
            *sum += u64::from(n);
        } else {
            inner.missed_by.push((projector.to_string(), u64::from(n)));
        }
    }

    /// Takes what has gathered since the last call.
    #[must_use]
    pub fn second(&self) -> Second {
        let mut inner = self.inner();
        let frames = inner.frames;
        inner.times_ms.sort_by(f32::total_cmp);
        let median_ms = inner
            .times_ms
            .get(inner.times_ms.len() / 2)
            .copied()
            .unwrap_or(0.0);
        let slowest_ms = inner.times_ms.last().copied().unwrap_or(0.0);
        let (part, spent) = Part::ALL
            .into_iter()
            .zip(inner.parts)
            .max_by_key(|(_, spent)| *spent)
            .unwrap_or((Part::Show, Duration::ZERO));
        let total: u64 = inner.missed_by.iter().map(|(_, n)| *n).sum();
        let missed_by: Vec<String> = inner
            .missed_by
            .iter()
            .map(|(id, n)| format!("{id}={n}"))
            .collect();
        if inner.card_ms.is_empty() {
            inner.card_last = None;
        }
        let card = inner.card_last.map(|(_, by)| CardMs {
            ms: inner.card_ms.iter().sum::<f32>() / inner.card_ms.len() as f32,
            slowest_ms: inner.card_ms.iter().copied().fold(0.0, f32::max),
            by,
        });
        let second = Second {
            frames,
            median_ms,
            slowest_ms,
            part,
            part_ms: if frames == 0 {
                0.0
            } else {
                spent.as_secs_f32() * 1000.0 / frames as f32
            },
            on_air: inner.on_air,
            slow: inner.slow,
            card,
            missed: total - inner.missed_seen,
            missed_by: missed_by.join(" "),
        };
        inner.frames = 0;
        inner.times_ms.clear();
        inner.parts = [Duration::ZERO; 5];
        inner.slow = 0;
        inner.card_ms.clear();
        inner.missed_seen = total;
        second
    }
}

/// Thins the heartbeat of an app that draws nothing: every beat while frames are drawn or a
/// frame is stuck, every [`IDLE_EVERY`]th while it rests.
#[derive(Debug, Default)]
pub struct Idle(u32);

impl Idle {
    /// Whether this second's heartbeat is to be written.
    pub fn write(&mut self, frames: u32, stuck: bool) -> bool {
        if frames > 0 || stuck {
            self.0 = 0;
            return true;
        }
        self.0 += 1;
        self.0 % IDLE_EVERY == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_bad_minute_writes_one_slow_frame_a_second_and_counts_the_rest() {
        let budget = slow_budget(crate::missed::refresh_of(None));
        assert!(budget > MS(33) && budget < MS(34));
        let mut slow = SlowFrames::default();
        let start = Instant::now();
        assert_eq!(slow.judge(MS(20), budget, start), None, "within budget");
        assert_eq!(slow.judge(budget, budget, start), None, "at the budget");
        // A slow frame every 50 ms for a minute.
        let mut written = Vec::new();
        for i in 0..1200_u64 {
            if let Some(passed_over) = slow.judge(MS(50), budget, start + MS(i * 50)) {
                written.push(passed_over);
            }
        }
        assert_eq!(written.len(), 60, "one a second");
        assert_eq!(written[0], 0);
        assert!(written[1..].iter().all(|n| *n == 19), "{written:?}");
        // Calm again, then one more: it says how many went unwritten before it.
        let later = start + Duration::from_mins(5);
        assert_eq!(slow.judge(MS(10), budget, later), None);
        assert_eq!(slow.judge(MS(90), budget, later), Some(19));
        assert_eq!(slow.judge(MS(90), budget, later + MS(1)), None);
    }

    #[test]
    fn a_second_of_frames_is_summed_up_and_taken() {
        let stats = Stats::default();
        let empty = stats.second();
        assert_eq!((empty.frames, empty.missed), (0, 0));
        assert!(empty.median_ms == 0.0 && empty.part_ms == 0.0);
        assert!(empty.missed_by.is_empty());
        let parts = |show: u64, panels: u64| [MS(show), MS(0), MS(1), MS(panels), MS(2)];
        stats.frame(MS(16), parts(3, 9), true, false);
        stats.frame(MS(17), parts(3, 9), true, false);
        stats.frame(MS(50), parts(3, 30), true, true);
        stats.missed("left", 2);
        stats.missed("left", 0);
        stats.missed("right", 1);
        let second = stats.second();
        assert_eq!(second.frames, 3);
        assert!((second.median_ms - 17.0).abs() < 0.01, "{second:?}");
        assert!((second.slowest_ms - 50.0).abs() < 0.01);
        assert_eq!(second.part, Part::Panels);
        assert!((second.part_ms - 16.0).abs() < 0.01, "{second:?}");
        assert!(second.on_air);
        assert_eq!((second.slow, second.missed), (1, 3));
        assert_eq!(second.missed_by, "left=2 right=1");
        // The next second starts from nothing, but the run's missed pictures stay.
        stats.frame(MS(16), parts(1, 1), false, false);
        stats.missed("left", 4);
        let next = stats.second();
        assert_eq!((next.frames, next.slow, next.missed), (1, 0, 4));
        assert!(!next.on_air);
        assert_eq!(next.missed_by, "left=6 right=1");
        assert_eq!(stats.second().missed, 0);
    }

    #[test]
    fn a_second_says_what_the_card_took_and_by_which_clock() {
        let stats = Stats::default();
        assert_eq!((stats.second().card, stats.card_last()), (None, None));
        stats.card(CardTime::Card(MS(4)));
        stats.card(CardTime::Card(MS(10)));
        let card = stats.second().card;
        assert!(
            card.is_some_and(|c| (c.ms - 7.0).abs() < 0.01
                && (c.slowest_ms - 10.0).abs() < 0.01
                && c.by == "card"),
            "{card:?}"
        );
        assert!(stats.card_last().is_some(), "a slow frame may still ask");
        // A second without a measured picture forgets the last one.
        assert_eq!((stats.second().card, stats.card_last()), (None, None));
        stats.card(CardTime::Wait {
            sent: Instant::now(),
            took: MS(20),
        });
        assert_eq!(stats.card_last().map(|(_, by)| by), Some("wait"));
        assert_eq!(stats.second().card.map(|c| c.by), Some("wait"));
    }

    #[test]
    fn an_app_at_rest_beats_every_tenth_second_and_a_stuck_one_every_second() {
        let mut idle = Idle::default();
        assert!(idle.write(60, false));
        let written: Vec<bool> = (0..21).map(|_| idle.write(0, false)).collect();
        let at: Vec<usize> = written
            .iter()
            .enumerate()
            .filter_map(|(i, w)| w.then_some(i))
            .collect();
        assert_eq!(
            at,
            [0, 10, 20],
            "the first second at rest, then every tenth"
        );
        assert!(idle.write(0, true), "a stuck frame is never thinned");
        assert!(idle.write(0, true));
        assert!(idle.write(0, false), "at rest again: the first is written");
        assert!(!idle.write(0, false));
    }
}
