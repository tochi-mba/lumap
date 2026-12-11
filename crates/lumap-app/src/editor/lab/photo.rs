//! A picture on a projector and a steady photo of it, for the lab's own scans and checks.
//!
//! The same care a lab photo takes: the picture is given time to reach the wall and the
//! camera, frames that are a sign or taken while the exposure moves are left out, and the
//! photo is the median of three.

use super::warm;
use crate::editor::LumapApp;
use lumap_sources::Frame;
use lumap_vision::{Gray, Rgba};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Default settle time for `GET /lab/camera.png` when omitted and no lag was measured.
pub const DEFAULT_CAMERA_SETTLE: Duration = Duration::from_millis(300);
/// Default frame count for `GET /lab/camera.png` when omitted and no lag was measured.
pub const DEFAULT_CAMERA_FRAMES: usize = 3;

/// How long a picture is up before its photo starts: the projector, and a phone's lag.
const SETTLE: Duration = Duration::from_millis(1200);
/// Frames a photo is the median of.
const FRAMES: usize = 3;
/// The longest one picture waits for its photo.
const LONGEST: Duration = Duration::from_secs(25);
/// Extra margin added onto measured camera lag so the new picture arrives cleanly.
const LAG_HEADROOM: Duration = Duration::from_millis(400);
/// Cap on automatic lag-based settle waiting.
const MAX_LAG_SETTLE: Duration = Duration::from_secs(10);

/// Settle delay for a known camera `lag`, keeping at least `base` and capping at 10 s.
#[must_use]
pub fn settle_for(base: Duration, lag: Option<Duration>) -> Duration {
    match lag {
        Some(l) if !l.is_zero() => base.max(l.saturating_add(LAG_HEADROOM)).min(MAX_LAG_SETTLE),
        _ => base,
    }
}

/// Median frame count tuned to camera `lag` (5+ frames over 500 ms, 7+ over 2 s).
#[must_use]
pub fn frames_for(base: usize, lag: Option<Duration>) -> usize {
    let min_for_lag = match lag {
        Some(l) if l >= Duration::from_secs(2) => 7,
        Some(l) if l >= Duration::from_millis(500) => 5,
        _ => 1,
    };
    base.max(min_for_lag).max(1)
}

/// The picture that is up and the frames taken of it so far.
struct Up {
    since: Instant,
    seen: u64,
    got: Vec<Arc<Frame>>,
    level: Option<f64>,
    unsteady: Option<Instant>,
}

/// Shows pictures on a projector and photographs them, one at a time.
pub struct Taker {
    up: Option<Up>,
    /// Frames each photo is the median of.
    frames: usize,
    /// How long a picture is up before its photo starts.
    settle: Duration,
}

impl Default for Taker {
    fn default() -> Self {
        Self {
            up: None,
            frames: FRAMES,
            settle: SETTLE,
        }
    }
}

impl Taker {
    /// A taker whose photos are the median of `frames`, started `settle` after each picture
    /// goes up: steadier, for faint pictures.
    pub fn patient(frames: usize, settle: Duration) -> Self {
        Self {
            up: None,
            frames: frames.max(1),
            settle,
        }
    }

    /// Call every frame with the picture wanted. The first call puts `picture()` on
    /// `projector`; later ones wait for its photo. `Ok(None)` while waiting, the photo when it
    /// is taken (the next call then shows the next picture), or why it cannot be.
    pub fn take(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
        projector: &str,
        picture: impl FnOnce() -> Gray,
    ) -> Result<Option<Rgba>, String> {
        let device = app.camera_device().ok_or_else(|| app.no_camera())?;
        let Some(stream) = app.camera.ensure(&device, now) else {
            if app.camera.starting(&device) {
                return Ok(None);
            }
            let why = app.camera.problem(&device).unwrap_or_default();
            return Err(format!("The camera is not available. {why}")
                .trim_end()
                .to_string());
        };
        let Some(mut up) = self.up.take() else {
            app.editor.scan_pattern = Some((projector.to_string(), Arc::new(frame(&picture()))));
            self.up = Some(Up {
                since: now,
                seen: stream.frames_seen(),
                got: Vec::new(),
                level: None,
                unsteady: None,
            });
            return Ok(None);
        };
        let settle = settle_for(self.settle, app.live.camera_lag);
        let need_frames = self.frames.max(frames_for(FRAMES, app.live.camera_lag));
        let longest = LONGEST.max(settle.saturating_add(Duration::from_secs(15)));
        let waited = now.duration_since(up.since);
        if waited > longest {
            return Err(warm::NO_PICTURE.into());
        }
        if waited >= settle && stream.frames_seen() > up.seen {
            up.seen = stream.frames_seen();
            if let Some(f) = stream.latest() {
                let patient = now < *up.unsteady.get_or_insert(now + warm::UNSTEADY);
                match warm::take(&f, up.level, patient) {
                    warm::Take::Keep => {
                        up.level = Some(warm::level(&f));
                        up.got.push(f);
                    }
                    warm::Take::Skip => up.level = Some(warm::level(&f)),
                    warm::Take::NoPicture => return Err(warm::NO_PICTURE.into()),
                }
            }
        }
        if up.got.len() < need_frames {
            self.up = Some(up);
            return Ok(None);
        }
        crate::editor::camera::median(&up.got)
            .map(Some)
            .ok_or_else(|| "No camera frame.".to_string())
    }
}

/// A grey picture as a frame for the projector.
fn frame(g: &Gray) -> Frame {
    Frame {
        width: g.width,
        height: g.height,
        rgba: g.data.iter().flat_map(|v| [*v, *v, *v, 255]).collect(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn settle_and_frames_scale_with_measured_camera_lag() {
        assert_eq!(
            settle_for(DEFAULT_CAMERA_SETTLE, None),
            DEFAULT_CAMERA_SETTLE
        );
        assert_eq!(
            settle_for(DEFAULT_CAMERA_SETTLE, Some(Duration::from_millis(1400))),
            Duration::from_millis(1800)
        );
        assert_eq!(
            settle_for(DEFAULT_CAMERA_SETTLE, Some(Duration::from_secs(20))),
            MAX_LAG_SETTLE
        );
        assert_eq!(frames_for(DEFAULT_CAMERA_FRAMES, None), 3);
        assert_eq!(
            frames_for(DEFAULT_CAMERA_FRAMES, Some(Duration::from_millis(600))),
            5
        );
        assert_eq!(
            frames_for(DEFAULT_CAMERA_FRAMES, Some(Duration::from_millis(2100))),
            7
        );
    }

    #[test]
    fn taker_waits_for_lagging_fake_camera_and_collects_extra_frames() {
        let mut app = crate::editor::ui_tests::app(crate::editor::Editor::new(
            lumap_core::project::demo_project(),
            None,
        ));
        app.live.camera_lag = Some(Duration::from_millis(1400));
        // Wait until the fake camera's background open finishes before timing settle + frames.
        let cam_dev = app.camera_device();
        let deadline = Instant::now() + Duration::from_secs(5);
        while app
            .camera
            .latest(cam_dev.as_deref().unwrap_or(""), Instant::now())
            .is_none()
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut taker = Taker::default();
        let t0 = Instant::now();
        // First call puts the pattern up and starts the clock.
        assert!(taker
            .take(&mut app, t0, "wall", || Gray::new(8, 8))
            .unwrap()
            .is_none());
        // Before lag+headroom (1.8 s), frames are ignored even if the stream ticked.
        assert!(taker
            .take(&mut app, t0 + Duration::from_millis(1300), "wall", || {
                Gray::new(8, 8)
            },)
            .unwrap()
            .is_none());
        // Pump enough settled ticks past 1.8 s for 6 frames at 30 FPS.
        let mut photo = None;
        for step in 0..40 {
            let t = t0 + Duration::from_millis(1900 + step * 50);
            if let Some(p) = taker.take(&mut app, t, "wall", || Gray::new(8, 8)).unwrap() {
                photo = Some(p);
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(photo.is_some());
    }
}
