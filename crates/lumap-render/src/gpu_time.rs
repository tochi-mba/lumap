//! How long the graphics card took for the pictures the projectors show.
//!
//! A card that has a clock of its own (wgpu's `TIMESTAMP_QUERY`, when the device was made with
//! it) stamps the beginning and the end of the composite pass, and the two numbers are read
//! back frames later. Without it the time is taken from outside: from handing the pass over
//! until the first look at the device that finds it done. That is never less than the card
//! took, and can be as much as a frame more, so every measure says which of the two it is.
//!
//! Nothing here waits, and nothing here changes what is drawn. Previews are not measured.

use crate::gpu::GpuRenderer;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Pictures handed over and not yet found done that are measured, at most, by either clock: four
/// projectors, four frames behind. A picture over that goes unmeasured rather than wait for one,
/// so a card that stops answering is not asked more and more.
const SLOTS: usize = 16;
/// Measures kept for whoever asks, at most: the command line never asks.
const KEPT: usize = 64;
/// Two timestamps of eight bytes.
const STAMPS: u64 = 16;

/// How long the graphics card took for one projector picture, and how that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardTime {
    /// By the card's own clock.
    Card(Duration),
    /// By the computer's clock, until the picture was found done: the card took no longer.
    /// Means something only while frames follow each other, since nobody looks in between.
    Wait {
        /// When the picture was handed to the card.
        sent: Instant,
        /// How long until it was found done.
        took: Duration,
    },
}

impl CardTime {
    /// How long.
    #[must_use]
    pub fn took(self) -> Duration {
        match self {
            Self::Card(took) | Self::Wait { took, .. } => took,
        }
    }

    /// Which clock, as the log says it: `card` or `wait`.
    #[must_use]
    pub fn by(self) -> &'static str {
        match self {
            Self::Card(_) => "card",
            Self::Wait { .. } => "wait",
        }
    }
}

const FREE: u8 = 0;
const ASKED: u8 = 1;
const MAPPED: u8 = 2;
const FAILED: u8 = 3;

/// What one measured pass needs on the card.
pub(crate) struct Slot {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    state: AtomicU8,
}

impl Slot {
    fn new(device: &wgpu::Device) -> Self {
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lumap card time"),
                size: STAMPS,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("lumap card time"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            state: AtomicU8::new(FREE),
        }
    }

    /// The time between the two stamps, of a slot that is [`MAPPED`]. `None` when the card's
    /// counter went round in between.
    fn took(&self, period_ns: f32) -> Option<Duration> {
        let view = self.read.slice(..).get_mapped_range().ok()?;
        let [from, to] = bytemuck::pod_read_unaligned::<[u64; 2]>(&view);
        let ticks = to.checked_sub(from)?;
        Duration::try_from_secs_f64(ticks as f64 * f64::from(period_ns) / 1e9).ok()
    }
}

type Done = Arc<Mutex<Vec<CardTime>>>;

fn keep(done: &Done, time: CardTime) {
    let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
    if done.len() >= KEPT {
        done.remove(0);
    }
    done.push(time);
}

/// The renderer's stopwatch.
pub(crate) struct CardTimer {
    /// The next pass is a projector's, so it is measured.
    pub(crate) wanted: bool,
    /// Nanoseconds a tick of the card's clock, `None` when it has none.
    period_ns: Option<f32>,
    slots: Vec<Arc<Slot>>,
    done: Done,
}

impl CardTimer {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            wanted: false,
            period_ns: device
                .features()
                .contains(wgpu::Features::TIMESTAMP_QUERY)
                .then(|| queue.get_timestamp_period()),
            slots: Vec::new(),
            done: Done::default(),
        }
    }

    /// Readies the measure of one pass; unless it is `wanted`, nothing is measured.
    pub(crate) fn begin(&mut self, device: &wgpu::Device) -> Timing {
        if !self.wanted {
            return Timing::Off;
        }
        if self.period_ns.is_none() {
            // Each measure under way holds `done` until its picture is found done.
            return if Arc::strong_count(&self.done) > SLOTS {
                Timing::Off
            } else {
                Timing::Wait(Arc::clone(&self.done))
            };
        }
        self.collect();
        let free = self
            .slots
            .iter()
            .find(|s| s.state.load(Ordering::Acquire) == FREE)
            .cloned();
        let slot = match free {
            Some(slot) => slot,
            None if self.slots.len() < SLOTS => {
                let slot = Arc::new(Slot::new(device));
                self.slots.push(Arc::clone(&slot));
                slot
            }
            None => return Timing::Off,
        };
        slot.state.store(ASKED, Ordering::Release);
        Timing::Card(slot)
    }

    /// Reads the stamps that have come back and frees their slots.
    fn collect(&mut self) {
        let Some(period_ns) = self.period_ns else {
            return;
        };
        for slot in &self.slots {
            match slot.state.load(Ordering::Acquire) {
                MAPPED => {
                    if let Some(took) = slot.took(period_ns) {
                        keep(&self.done, CardTime::Card(took));
                    }
                    slot.read.unmap();
                }
                FAILED => {}
                _ => continue,
            }
            slot.state.store(FREE, Ordering::Release);
        }
    }
}

/// The measure of one pass, from [`CardTimer::begin`].
pub(crate) enum Timing {
    Off,
    Card(Arc<Slot>),
    Wait(Done),
}

impl Timing {
    /// For the descriptor of a single measured pass.
    pub(crate) fn writes(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let Self::Card(slot) = self else {
            return None;
        };
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &slot.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        })
    }

    /// For the first pass when a measured frame spans multiple render passes.
    pub(crate) fn begin_writes(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let Self::Card(slot) = self else {
            return None;
        };
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &slot.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: None,
        })
    }

    /// For the last pass when a measured frame spans multiple render passes.
    pub(crate) fn end_writes(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let Self::Card(slot) = self else {
            return None;
        };
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &slot.queries,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(1),
        })
    }

    /// Once the pass has ended, in the same encoder.
    pub(crate) fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Self::Card(slot) = self {
            encoder.resolve_query_set(&slot.queries, 0..2, &slot.resolved, 0);
            encoder.copy_buffer_to_buffer(&slot.resolved, 0, &slot.read, 0, STAMPS);
        }
    }

    /// Straight after the encoder was submitted. The callbacks run on whichever thread next
    /// looks at the device, maybe the frame loop: they only pass the word on.
    pub(crate) fn sent(self, queue: &wgpu::Queue) {
        match self {
            Self::Off => {}
            Self::Card(slot) => {
                let told = Arc::clone(&slot);
                slot.read
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |r| {
                        let state = if r.is_ok() { MAPPED } else { FAILED };
                        told.state.store(state, Ordering::Release);
                    });
            }
            Self::Wait(done) => {
                let sent = Instant::now();
                queue.on_submitted_work_done(move || {
                    let took = sent.elapsed();
                    keep(&done, CardTime::Wait { sent, took });
                });
            }
        }
    }
}

impl GpuRenderer {
    /// What the card took for the projector pictures found done since the last call, oldest
    /// first. Does not wait: a picture's time comes later than the picture, often by a frame.
    pub fn card_times(&mut self) -> Vec<CardTime> {
        self.card.collect();
        std::mem::take(
            &mut *self
                .card
                .done
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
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

    fn scene() -> Scene {
        let project = demo_project();
        let (mut sources, _) = SourceSet::open(&project, std::path::Path::new("."));
        sources.poll_at(0.0);
        Scene::build(&project, &project.outputs[1].id, &sources, 16).unwrap()
    }

    fn context() -> Option<GpuContext> {
        match GpuContext::headless() {
            Ok(ctx) => Some(ctx),
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping the card's time: {e}");
                None
            }
        }
    }

    fn settle(gpu: &GpuRenderer) {
        gpu.device()
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    #[test]
    fn a_card_without_a_clock_is_timed_from_outside_and_says_so() {
        let Some(ctx) = context() else { return };
        assert!(!ctx
            .device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY));
        let mut gpu = GpuRenderer::new(ctx.device, ctx.queue);
        assert!(gpu.card_times().is_empty(), "nothing drawn yet");
        let scene = scene();
        let before = Instant::now();
        gpu.prepare("output:right", &scene, 128, 72, COMPOSITE_FORMAT);
        settle(&gpu);
        let times = gpu.card_times();
        assert_eq!(times.len(), 1, "{times:?}");
        assert_eq!(times[0].by(), "wait");
        assert!(times[0].took() > Duration::ZERO && times[0].took() <= before.elapsed());
        assert!(gpu.card_times().is_empty(), "each is told once");
        // The same picture again costs the card nothing, and a preview is not a projector's.
        gpu.prepare("output:right", &scene, 128, 72, COMPOSITE_FORMAT);
        gpu.prepare_preview("preview:right", &scene, 256, 144, COMPOSITE_FORMAT);
        assert_eq!(gpu.composite_passes(), 2);
        settle(&gpu);
        assert!(gpu.card_times().is_empty());
    }

    #[test]
    fn a_card_that_never_answers_is_not_asked_more_and_more() {
        let Some(ctx) = context() else { return };
        let mut card = CardTimer::new(&ctx.device, &ctx.queue);
        assert!(matches!(card.begin(&ctx.device), Timing::Off), "a preview");
        card.wanted = true;
        let mut asked: Vec<Timing> = (0..SLOTS).map(|_| card.begin(&ctx.device)).collect();
        assert!(asked.iter().all(|t| matches!(t, Timing::Wait(_))));
        assert!(matches!(card.begin(&ctx.device), Timing::Off));
        asked.pop();
        assert!(matches!(card.begin(&ctx.device), Timing::Wait(_)));
    }

    #[test]
    fn a_card_s_own_clock_is_used_where_it_has_one_and_no_pixel_changes() {
        let Some(ctx) = context() else { return };
        let clock = ctx.adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        if clock.is_empty() {
            eprintln!("skipping: this adapter has no clock");
            return;
        }
        let (device, queue) =
            pollster::block_on(ctx.adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("lumap with a clock"),
                required_features: clock,
                required_limits: ctx.device.limits(),
                ..Default::default()
            }))
            .unwrap();
        let mut timed = GpuRenderer::new(device, queue);
        let scene = scene();
        // More pictures than there are slots, each of a new size so that each is drawn.
        for i in 0..SLOTS as u32 + 4 {
            timed.prepare("output:right", &scene, 128 + i, 72, COMPOSITE_FORMAT);
            settle(&timed);
            let times = timed.card_times();
            assert_eq!(times.len(), 1, "picture {i}: {times:?}");
            assert_eq!(times[0].by(), "card");
            assert!(times[0].took() > Duration::ZERO, "{times:?}");
        }
        assert_eq!(timed.card.slots.len(), 1, "a slot read back is used again");
        let mut plain = GpuRenderer::new(ctx.device, ctx.queue);
        assert_eq!(
            timed.render_to_image(&scene, 128, 72).unwrap(),
            plain.render_to_image(&scene, 128, 72).unwrap()
        );
    }

    #[test]
    fn measures_nobody_asks_for_do_not_pile_up() {
        let done = Done::default();
        for ms in 0..KEPT as u64 + 3 {
            keep(&done, CardTime::Card(Duration::from_millis(ms)));
        }
        let kept = done.lock().unwrap();
        assert_eq!(kept.len(), KEPT);
        assert_eq!(kept[0].took(), Duration::from_millis(3), "the oldest go");
    }

    #[test]
    fn split_timestamp_writes_match_off_and_card_slots() {
        let off = Timing::Off;
        assert!(off.begin_writes().is_none());
        assert!(off.end_writes().is_none());
        let Some(ctx) = context() else { return };
        let clock = ctx.adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        if clock.is_empty() {
            return;
        }
        let (device, _queue) =
            pollster::block_on(ctx.adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("lumap split stamp test"),
                required_features: clock,
                required_limits: ctx.device.limits(),
                ..Default::default()
            }))
            .unwrap();
        let timing = Timing::Card(Arc::new(Slot::new(&device)));
        let begin = timing.begin_writes().unwrap();
        assert_eq!(begin.beginning_of_pass_write_index, Some(0));
        assert_eq!(begin.end_of_pass_write_index, None);
        let end = timing.end_writes().unwrap();
        assert_eq!(end.beginning_of_pass_write_index, None);
        assert_eq!(end.end_of_pass_write_index, Some(1));
    }
}
