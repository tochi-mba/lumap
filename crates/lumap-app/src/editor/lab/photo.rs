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

/// How long a picture is up before its photo starts: the projector, and a phone's lag.
const SETTLE: Duration = Duration::from_millis(1200);
/// Frames a photo is the median of.
const FRAMES: usize = 3;
/// The longest one picture waits for its photo.
const LONGEST: Duration = Duration::from_secs(25);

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
        let waited = now.duration_since(up.since);
        if waited > LONGEST {
            return Err(warm::NO_PICTURE.into());
        }
        if waited >= self.settle && stream.frames_seen() > up.seen {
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
        if up.got.len() < self.frames {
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
