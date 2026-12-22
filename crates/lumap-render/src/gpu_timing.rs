//! How long the graphics card takes over a projector's picture.
//!
//! The card writes the time where a composite pass begins and where it ends, and copies the two
//! numbers into a small buffer the processor reads frames later. The frame loop waits for none
//! of it: [`PassTimer::turn`] takes what has arrived and leaves the rest, and what never
//! arrives is pushed out by newer passes. A device without `TIMESTAMP_QUERY` has no
//! [`PassTimer`] at all.
//!
//! The pass gains nothing but where to write its two times. Copying them is a submission of its
//! own, so whatever goes wrong with it leaves the picture alone.

use crate::gpu::GpuRenderer;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Passes that may wait for their times at once: eight projectors, four frames deep.
const WAITING: usize = 32;
/// Pairs of times the card has room for, used in turn: as many as may wait, so a pair is not
/// written again while an earlier pass's copy of it is still to be made.
const PAIRS: u32 = WAITING as u32;
/// A pass is not looked at before this many turns (frames) have gone by.
const TURNS: u64 = 2;
/// The two times of a pass, eight bytes each.
const PAIR_BYTES: u64 = 16;
/// Shorter than this is no time at all: the log writes thousandths of a millisecond, and a pass
/// it would write as zero is one the card did not time.
const SHORTEST_NS: f64 = 1e3;
/// Longer than this is a card's clock gone wrong, not a pass.
const LONGEST_NS: f64 = 10e9;

/// What waits for an answer from the card, oldest first and never more than [`WAITING`].
struct Waiting<T> {
    turn: u64,
    held: VecDeque<(u64, T)>,
}

impl<T> Waiting<T> {
    fn new() -> Self {
        Self {
            turn: 0,
            held: VecDeque::with_capacity(WAITING),
        }
    }

    /// Adds `item`, asked for in this turn. Hands back the oldest when there was no room.
    fn push(&mut self, item: T) -> Option<T> {
        let pushed_out = if self.held.len() >= WAITING {
            self.held.pop_front().map(|(_, old)| old)
        } else {
            None
        };
        self.held.push_back((self.turn, item));
        pushed_out
    }

    /// Ends this turn: takes what was asked for at least [`TURNS`] turns ago and `answered`.
    fn turn(&mut self, answered: impl Fn(&T) -> bool) -> Vec<T> {
        let mut done = Vec::new();
        let mut i = 0;
        while let Some((asked, item)) = self.held.get(i) {
            if self.turn - asked >= TURNS && answered(item) {
                done.extend(self.held.remove(i).map(|(_, item)| item));
            } else {
                i += 1;
            }
        }
        self.turn += 1;
        done
    }
}

/// What the card said about a buffer it was asked for.
const NO_ANSWER: u8 = 0;
const READABLE: u8 = 1;
const REFUSED: u8 = 2;

struct Asked {
    buffer: wgpu::Buffer,
    answer: Arc<AtomicU8>,
}

/// The card could not hand its times over: it is not asked again.
#[derive(Debug)]
pub(crate) struct Refused;

/// Times composite passes with the card's own clock.
pub(crate) struct PassTimer {
    times: wgpu::QuerySet,
    /// Where the card turns a pair into numbers; the processor cannot read it.
    numbers: wgpu::Buffer,
    /// Nanoseconds in a tick of the card's clock.
    tick_ns: f64,
    /// The pair the next pass writes.
    pair: u32,
    waiting: Waiting<Asked>,
    /// Buffers read and free to be used again.
    spare: Vec<wgpu::Buffer>,
}

impl PassTimer {
    /// `None` when the device has no such clock, or will not give what it takes to read it.
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        // A pass told to write into a query set that was never made would draw nothing: what
        // the card refuses here must be known now, not with a picture on the wall. (A refusal
        // that is neither a full memory nor a bad request loses the whole device, in wgpu, and
        // no scope hears of it: to-do `a-refused-card-clock-keeps-the-device`.)
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let times = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("lumap pass times"),
            ty: wgpu::QueryType::Timestamp,
            count: 2 * PAIRS,
        });
        let numbers = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumap pass times"),
            size: PAIR_BYTES,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        // Innermost first; each answer is there at once.
        let errors = [
            pollster::block_on(internal.pop()),
            pollster::block_on(validation.pop()),
            pollster::block_on(memory.pop()),
        ];
        if let Some(e) = errors.into_iter().flatten().next() {
            log::warn!("the graphics card's time will not be known: {e}");
            return None;
        }
        let tick_ns = f64::from(queue.get_timestamp_period());
        (tick_ns.is_finite() && tick_ns > 0.0).then(|| Self {
            times,
            numbers,
            tick_ns,
            pair: 0,
            waiting: Waiting::new(),
            spare: Vec::new(),
        })
    }

    /// Where the next pass writes when it began and ended. [`PassTimer::ask`] must follow once
    /// that pass is submitted.
    pub(crate) fn writes(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.times,
            beginning_of_pass_write_index: Some(2 * self.pair),
            end_of_pass_write_index: Some(2 * self.pair + 1),
        }
    }

    /// Asks for the times of the pass just submitted. Does not wait.
    pub(crate) fn ask(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let first = 2 * self.pair;
        self.pair = (self.pair + 1) % PAIRS;
        let buffer = self.spare.pop().unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lumap pass times readback"),
                size: PAIR_BYTES,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("lumap pass times"),
        });
        encoder.resolve_query_set(&self.times, first..first + 2, &self.numbers, 0);
        encoder.copy_buffer_to_buffer(&self.numbers, 0, &buffer, 0, PAIR_BYTES);
        queue.submit(Some(encoder.finish()));
        let answer = Arc::new(AtomicU8::new(NO_ANSWER));
        let told = Arc::clone(&answer);
        // Runs inside whichever submission next finds the copy done, so on the frame loop: it
        // only leaves a number.
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            told.store(
                if r.is_ok() { READABLE } else { REFUSED },
                Ordering::Release,
            );
        });
        // The one pushed out never had an answer: it is let go, not waited for.
        drop(self.waiting.push(Asked { buffer, answer }));
    }

    /// Ends a frame: the times that have arrived of passes drawn two frames ago or earlier.
    pub(crate) fn turn(&mut self) -> Result<Vec<Duration>, Refused> {
        let arrived = self
            .waiting
            .turn(|asked| asked.answer.load(Ordering::Acquire) != NO_ANSWER);
        let mut took = Vec::new();
        for Asked { buffer, answer } in arrived {
            if answer.load(Ordering::Acquire) != READABLE {
                return Err(Refused);
            }
            let Ok(view) = buffer.slice(..).get_mapped_range() else {
                return Err(Refused);
            };
            let time = |at: usize| {
                view.get(at..at + 8)
                    .and_then(|bytes| bytes.try_into().ok())
                    .map(u64::from_ne_bytes)
            };
            let pair = time(0).zip(time(8));
            drop(view);
            buffer.unmap();
            self.spare.push(buffer);
            took.extend(pair.and_then(|(from, to)| elapsed(from, to, self.tick_ns)));
        }
        Ok(took)
    }
}

/// The time between two readings of a clock that ticks every `tick_ns`; `None` when they make
/// no sense: a clock that (almost) stood still or ran backwards, or a pass of many seconds.
fn elapsed(from: u64, to: u64, tick_ns: f64) -> Option<Duration> {
    let ns = to.checked_sub(from)? as f64 * tick_ns;
    (SHORTEST_NS..LONGEST_NS)
        .contains(&ns)
        .then(|| Duration::from_nanos(ns as u64))
}

impl GpuRenderer {
    /// How long the graphics card took over each projector's composite pass whose time has
    /// arrived since the last call: passes of two calls ago and earlier. Call it once a frame.
    /// It waits for nothing, and is empty on a card that cannot tell.
    ///
    /// Only the passes of [`GpuRenderer::prepare`] are timed: mixing the surfaces, not the post
    /// pass (which is drawn inside the caller's own pass) and not what the previews draw.
    pub fn pass_times(&mut self) -> Vec<Duration> {
        let Some(timer) = &mut self.timer else {
            return Vec::new();
        };
        timer.turn().unwrap_or_else(|Refused| {
            log::warn!("the graphics card's time is no longer known: it could not be read back");
            self.timer = None;
            Vec::new()
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::print_stderr)]
mod tests {
    use super::*;
    use crate::gpu::{GpuContext, COMPOSITE_FORMAT};
    use crate::scene::Scene;
    use lumap_core::project::demo_project;
    use lumap_sources::SourceSet;

    #[test]
    fn what_waits_is_bounded_and_the_oldest_makes_room() {
        let mut waiting = Waiting::new();
        for n in 0..WAITING {
            assert_eq!(waiting.push(n), None);
        }
        // A card that never answers: each new one pushes out the oldest.
        for n in WAITING..5 * WAITING {
            assert_eq!(waiting.push(n), Some(n - WAITING));
            assert!(waiting.turn(|_| false).is_empty());
            assert_eq!(waiting.held.len(), WAITING);
        }
        // Answers at last: what is left comes, oldest first, less the ones too young.
        let came = waiting.turn(|_| true);
        assert_eq!(came.first(), Some(&(4 * WAITING)));
        assert!(came.windows(2).all(|w| w[0] < w[1]), "{came:?}");
        assert_eq!(came.len() + waiting.held.len(), WAITING);
    }

    #[test]
    fn a_pass_is_looked_at_two_turns_later_and_one_late_answer_holds_up_no_other() {
        let mut waiting = Waiting::new();
        waiting.push("late");
        waiting.push("a");
        assert!(waiting.turn(|_| true).is_empty(), "the same frame");
        waiting.push("b");
        assert!(waiting.turn(|_| true).is_empty(), "one frame later");
        assert_eq!(waiting.turn(|s| *s != "late"), ["a"]);
        assert_eq!(waiting.turn(|s| *s != "late"), ["b"]);
        assert!(waiting.turn(|s| *s != "late").is_empty());
        assert_eq!(waiting.turn(|_| true), ["late"]);
        assert!(waiting.held.is_empty());
    }

    #[test]
    fn two_readings_of_the_card_s_clock_make_a_time_or_none() {
        assert_eq!(
            elapsed(1_000, 3_000, 1.0),
            Some(Duration::from_micros(2)),
            "a tick of a nanosecond"
        );
        assert_eq!(
            elapsed(0, 25_000, 40.0),
            Some(Duration::from_millis(1)),
            "a tick of forty"
        );
        assert_eq!(elapsed(5, 5, 1.0), None, "it stood still");
        assert_eq!(elapsed(0, 999, 1.0), None, "the log would write it as 0");
        assert_eq!(elapsed(9_000, 5_000, 1.0), None, "it ran backwards");
        assert_eq!(elapsed(u64::MAX - 5, 9_000, 1.0), None, "it wrapped");
        assert_eq!(elapsed(0, u64::MAX, 1.0), None, "centuries");
    }

    #[test]
    fn a_projector_s_pass_is_timed_or_unknown_and_no_pixel_moves() {
        const FRAMES: u64 = 6;
        let ctx = match GpuContext::headless() {
            Ok(ctx) => ctx,
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping the pass times: {e}");
                return;
            }
        };
        let clock = wgpu::Features::TIMESTAMP_QUERY;
        let can = ctx.adapter.features().contains(clock);
        eprintln!("this adapter can time a pass: {can}");
        assert_eq!(ctx.device.features().contains(clock), can);
        let mut timed = GpuRenderer::new(ctx.device.clone(), ctx.queue.clone());
        assert_eq!(timed.timer.is_some(), can);
        let mut plain = GpuRenderer::new(ctx.device, ctx.queue);
        plain.timer = None;

        let project = demo_project();
        let (mut sources, _) = SourceSet::open(&project, std::path::Path::new("."));
        sources.poll_at(0.0);
        let mut scene = Scene::build(&project, &project.outputs[1].id, &sources, 16).unwrap();
        let mut times = Vec::new();
        for _ in 0..FRAMES {
            // A new frame from a source is a new picture, so each turn draws a pass.
            scene.draws[0].frame = Arc::new((*scene.draws[0].frame).clone());
            let picture = |gpu: &mut GpuRenderer| {
                gpu.prepare("output:right", &scene, 128, 72, COMPOSITE_FORMAT);
                gpu.start_read("output:right", &scene, 128, 72, false)
                    .finish_alone()
                    .unwrap()
            };
            let (with, without) = (picture(&mut timed), picture(&mut plain));
            assert!(
                with.pixels().any(|p| p.0[..3] != [0; 3]),
                "a black picture compares nothing"
            );
            assert_eq!(with.as_raw(), without.as_raw(), "timing moved a pixel");
            times.extend(timed.pass_times());
            assert!(plain.pass_times().is_empty());
        }
        assert_eq!(timed.composite_passes(), FRAMES);
        assert_eq!(plain.composite_passes(), FRAMES);
        // Every pass two frames old was read back, whatever the card said of it.
        let waiting = timed.timer.as_ref().map(|t| t.waiting.held.len() as u64);
        assert_eq!(waiting, can.then_some(TURNS));
        // A driver may give a pass one time for its beginning and its end: that is no time.
        eprintln!("the passes it could time: {times:?}");
        let most = if can { FRAMES - TURNS } else { 0 };
        assert!(times.len() as u64 <= most, "{times:?}");
        assert!(
            times
                .iter()
                .all(|t| *t > Duration::ZERO && *t < Duration::from_secs(10)),
            "unknown, never zero: {times:?}"
        );
        // A preview's pass is not the projector's.
        scene.draws[0].frame = Arc::new((*scene.draws[0].frame).clone());
        timed.prepare_preview("preview:right", &scene, 64, 36, COMPOSITE_FORMAT);
        assert_eq!(timed.composite_passes(), FRAMES + 1);
        let waiting = timed.timer.as_ref().map(|t| t.waiting.held.len() as u64);
        assert_eq!(waiting, can.then_some(TURNS));
    }
}
