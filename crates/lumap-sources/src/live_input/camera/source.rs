//! A camera as content: its newest picture on a surface.
//!
//! Making the source opens nothing. The first poll starts the camera on a thread of its own,
//! and every poll returns at once: black until the camera's first picture arrives (or a card
//! that says it waits for a yes), then always its newest. A camera that will not open, or that
//! drops out mid-show, is tried again by itself ([`Reopener`]); meanwhile the source keeps the
//! last picture it had. So, as a last resort and slowly, is one whose pictures stop coming while
//! its stream stays open, as a phone's Wi-Fi webcam does when it freezes
//! ([`Reopener::noticing_quiet`]): never an action camera, and never while the camera hub watches
//! the same stream.

use super::{CameraBackend, Reopener};
use crate::{Frame, FrameSource, Standby};
use std::sync::Arc;
use std::time::Instant;

/// A camera as a content source: always its newest frame, shared rather than copied.
pub(super) struct CameraSource {
    backend: Arc<dyn CameraBackend>,
    /// The camera, opened and tried again off the thread that polls.
    pub(super) camera: Reopener,
    /// The camera's key.
    device: String,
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
            camera: Reopener::new(device, Instant::now()).noticing_quiet(),
            device: device.to_string(),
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
        let waits = self.camera.waits_for_a_yes();
        if waits && !super::allowed::told_no(self.backend.scope(), &self.device) {
            // Whoever stands there can read why it is not there. Told no, it is dark.
            self.shown = super::waiting_card::card();
        } else if waits
            || problem
                .as_ref()
                .is_some_and(|p| p.contains(super::TURNED_OFF))
        {
            // Turned off for the people in the room, or no longer allowed: no picture of it
            // stays up.
            self.shown = Arc::new(Frame::solid(16, 16, [0, 0, 0, 255]));
        }
        // One that waits has no fault, and nothing was tried.
        if !waits && problem != self.logged {
            // Without its name, which on a phone is often its owner's.
            match &problem {
                Some(why) => log::warn!(
                    event = lumap_core::flight::CAMERA_LOST,
                    why = super::without_names(why).as_str();
                    "camera content: {}; trying again",
                    super::without_names(why)
                ),
                None => log::info!(
                    event = lumap_core::flight::CAMERA_FOUND;
                    "camera content: the camera is back"
                ),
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
        if self.camera.waits_for_a_yes() {
            return Some(Standby::WaitingForYou);
        }
        Some(match self.camera.problem() {
            Some(why) => Standby::Retrying(why),
            None => Standby::Starting,
        })
    }
}
