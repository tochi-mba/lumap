//! A camera as content: its newest picture on a surface.
//!
//! Making the source opens nothing. The first poll starts the camera on a thread of its own,
//! and every poll returns at once: black until the camera's first picture arrives, then always
//! its newest. A camera that will not open, or that drops out mid-show, is tried again by
//! itself ([`Reopener`]); meanwhile the source keeps the last picture it had.

use super::{CameraBackend, Reopener};
use crate::{Frame, FrameSource, Standby};
use std::sync::Arc;
use std::time::Instant;

/// A camera as a content source: always its newest frame, shared rather than copied.
pub(super) struct CameraSource {
    backend: Arc<dyn CameraBackend>,
    /// The camera, opened and tried again off the thread that polls.
    pub(super) camera: Reopener,
    /// What the source shows: black until the camera's first picture, then its newest one.
    shown: Arc<Frame>,
    /// The trouble last written to the log, so a camera that stays away is logged once.
    logged: Option<String>,
}

impl CameraSource {
    /// `device` through `backend`, not yet opened. An empty `device` is the first camera.
    pub(super) fn new(backend: Arc<dyn CameraBackend>, device: &str) -> Self {
        Self {
            backend,
            camera: Reopener::new(device, Instant::now()),
            shown: Arc::new(Frame::solid(16, 16, [0, 0, 0, 255])),
            logged: None,
        }
    }

    /// The picture to show at `now`, keeping the camera running. Never waits.
    pub(super) fn frame_at(&mut self, now: Instant) -> Arc<Frame> {
        self.camera.poll(&self.backend, now);
        // A stream that stopped still has its last picture, and one that has just opened has
        // none yet: either way the last picture shown stays up until a newer one arrives.
        if let Some(frame) = self.camera.stream().and_then(|s| s.latest()) {
            self.shown = frame;
        }
        let problem = self.camera.problem();
        if problem != self.logged {
            let name = match self.camera.device() {
                "" => "the first camera",
                device => device,
            };
            match &problem {
                Some(why) => log::warn!("camera content ({name}): {why}; trying again"),
                None => log::info!("camera content ({name}): the camera is back"),
            }
            self.logged = problem;
        }
        Arc::clone(&self.shown)
    }
}

impl FrameSource for CameraSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(self.frame_at(Instant::now()))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn standby(&self) -> Option<Standby> {
        if self.camera.running() {
            return None;
        }
        Some(match self.camera.problem() {
            Some(why) => Standby::Retrying(why),
            None => Standby::Starting,
        })
    }
}
