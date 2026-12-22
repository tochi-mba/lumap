//! How long the graphics card took, for the heartbeat and the line about a slow frame.
//!
//! The renderer hands over the times of the projectors' composite passes a couple of frames
//! after they were drawn (`GpuRenderer::pass_times`). No time is never written as zero: it is
//! `null` in the file, beside `gpu_ms_known: false`.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Times kept for one second, at most: a sampler that stops must not let them grow.
const TIMES: usize = 1024;
/// A time older than this says nothing about the frame that is slow now.
const FRESH: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
struct Inner {
    /// Milliseconds a pass took, since the last heartbeat.
    times_ms: Vec<f32>,
    /// The longest of the passes that came back last, and when they did.
    newest: Option<(Instant, f32)>,
}

/// What the graphics card said, shared with the sampler.
#[derive(Debug, Clone, Default)]
pub(super) struct CardTimes(Arc<Mutex<Inner>>);

impl CardTimes {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The card took `times` over the passes that came back at `now`.
    pub(super) fn came_back(&self, times: &[Duration], now: Instant) {
        let ms = |d: &Duration| d.as_secs_f32() * 1000.0;
        let Some(longest) = times.iter().max() else {
            return;
        };
        let mut inner = self.inner();
        inner.newest = Some((now, ms(longest)));
        let room = TIMES.saturating_sub(inner.times_ms.len());
        inner.times_ms.extend(times.iter().take(room).map(ms));
    }

    /// The median pass since the last call, in milliseconds; `None` when none came back.
    pub(super) fn second(&self) -> Option<f32> {
        let mut inner = self.inner();
        inner.times_ms.sort_by(f32::total_cmp);
        let median = inner.times_ms.get(inner.times_ms.len() / 2).copied();
        inner.times_ms.clear();
        median
    }

    /// The longest of the passes that came back last, unless that is too long before `now`.
    pub(super) fn newest(&self, now: Instant) -> Option<f32> {
        self.inner()
            .newest
            .filter(|(at, _)| now.saturating_duration_since(*at) <= FRESH)
            .map(|(_, ms)| ms)
    }
}

/// `ms` for the log, which writes what is not a number as `null`.
pub(super) fn number(ms: Option<f32>) -> f32 {
    ms.unwrap_or(f32::NAN)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::print_stderr)]
mod tests {
    use super::super::{beat, Heartbeat, Idle, Load, Stats};
    use super::*;
    use lumap_render::gpu::{GpuContext, GpuRenderer, COMPOSITE_FORMAT};
    use std::sync::atomic::AtomicUsize;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_second_has_its_median_pass_and_a_slow_frame_the_newest() {
        let card = CardTimes::default();
        let start = Instant::now();
        assert_eq!((card.second(), card.newest(start)), (None, None));
        card.came_back(&[MS(2)], start);
        card.came_back(&[MS(3), MS(9)], start + MS(16));
        card.came_back(&[], start + MS(32));
        assert_eq!(card.newest(start + MS(40)), Some(9.0));
        assert_eq!(card.second(), Some(3.0));
        assert_eq!(card.second(), None, "taken");
        assert_eq!(card.newest(start + MS(900)), Some(9.0));
        assert_eq!(card.newest(start + MS(1100)), None, "too long ago");
        for _ in 0..3 * TIMES {
            card.came_back(&[MS(1), MS(1)], start);
        }
        assert_eq!(card.inner().times_ms.len(), TIMES);
    }

    /// The heartbeat `card` makes, as the run's real logger writes it to its file.
    fn heartbeat_in_the_file(card: &CardTimes) -> serde_json::Value {
        // The macros ask this before any logger; no test installs one.
        log::set_max_level(log::LevelFilter::Info);
        let mut lines = crate::logging::why_tests::written(|out| {
            assert!(beat(
                out,
                &Stats::default(),
                &Heartbeat::new(),
                &Load::default(),
                &AtomicUsize::new(0),
                &mut Idle::default(),
                card,
            ));
        });
        assert_eq!(lines.len(), 1, "{lines:?}");
        lines.remove(0)
    }

    #[test]
    fn a_heartbeat_with_no_time_from_the_card_says_so_and_never_zero() {
        let line = heartbeat_in_the_file(&CardTimes::default());
        assert_eq!(line["event"], "heartbeat");
        assert_eq!(line["gpu_ms_known"], false, "{line}");
        assert_eq!(line.get("gpu_ms"), Some(&serde_json::Value::Null), "{line}");
    }

    #[test]
    fn the_time_the_card_took_over_a_projector_reaches_the_heartbeat_in_the_file() {
        let ctx = match GpuContext::headless() {
            Ok(ctx) => ctx,
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping the card's time: {e}");
                return;
            }
        };
        let can = ctx
            .device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY);
        eprintln!("this adapter can time a pass: {can}");
        let mut gpu = GpuRenderer::new(ctx.device, ctx.queue);
        let project = lumap_core::project::demo_project();
        let (mut sources, _) = lumap_sources::SourceSet::open(&project, std::path::Path::new("."));
        sources.poll_at(0.0);
        let id = &project.outputs[1].id;
        let mut scene = lumap_render::Scene::build(&project, id, &sources, 16).unwrap();
        let card = CardTimes::default();
        let mut came = 0;
        for _ in 0..3 {
            // A new frame from a source is a new picture; reading it back lets the card finish.
            scene.draws[0].frame = Arc::new((*scene.draws[0].frame).clone());
            gpu.prepare("output:right", &scene, 128, 72, COMPOSITE_FORMAT);
            gpu.render_to_image(&scene, 128, 72).unwrap();
            let times = gpu.pass_times();
            came += times.len();
            card.came_back(&times, Instant::now());
        }
        // A driver may give a pass one time for its beginning and its end: that is no time.
        eprintln!("the passes it could time: {came}");
        assert!(came <= usize::from(can));
        let known = came > 0;
        let line = heartbeat_in_the_file(&card);
        assert_eq!(line["gpu_ms_known"], known, "{line}");
        assert_eq!(
            line["gpu_ms"].as_f64().is_some_and(|ms| ms > 0.0),
            known,
            "{line}"
        );
    }
}
