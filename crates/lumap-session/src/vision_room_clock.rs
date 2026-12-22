//! Several cameras on one wall, joined by when each picture was taken. Every camera's worker
//! dates its own pictures; a [`RoomClock`] takes those reports, places what they show through
//! that camera's own map from the scan, and keeps them on one [`WorldClock`] per kind of thing.

use super::{Sight, Track, WorldClock};
use crate::scan::ScanData;
use crate::vision::Seen;
use lumap_core::geom::Vec2;
use std::collections::HashMap;
use std::time::Instant;

/// How wide a projector's picture is taken to be, in metres. A scan cannot tell metres, and the
/// clock's distances are in metres. It is the drawn room the numbers in
/// `docs/plans/people-and-cameras.md` come from, a projector 3 m from a flat wall, with a lens
/// that throws about as wide as it is far.
pub const PICTURE_WIDTH_M: f64 = 3.0;

/// How far off a place read through a scan's map may be, in metres. Below the clock's own
/// matching distance, so it only counts when that is made smaller.
const PLACE_ERROR_M: f64 = 0.1;

/// The one clock for the cameras that look at one projector's wall.
///
/// Lights and hands are kept apart: a hand that holds a torch is not the torch.
#[derive(Debug, Clone, Default)]
pub struct RoomClock {
    /// What seconds are counted from: the first report's arrival. A worker's own
    /// [`Seen::taken_secs`] counts from when that worker began, so two of them do not compare.
    epoch: Option<Instant>,
    /// The newest picture taken in from each camera.
    newest: HashMap<String, Instant>,
    lights: WorldClock,
    hands: WorldClock,
}

impl RoomClock {
    /// Takes in what one camera's worker reported. `false` when it says nothing about the wall
    /// that is new: a picture taken in before, which is all a stuck camera has, or a camera
    /// `scan` holds no map for.
    pub fn take(&mut self, seen: &Seen, scan: &ScanData) -> bool {
        let (Some(at), Some(taken)) = (seen.at, seen.taken) else {
            return false;
        };
        let Some(eye) = scan.eye(&seen.camera) else {
            return false;
        };
        if self.newest.get(&seen.camera) == Some(&at) {
            return false;
        }
        self.newest.insert(seen.camera.clone(), at);
        let epoch = *self.epoch.get_or_insert(at);
        let shape = f64::from(eye.corr.proj_h) / f64::from(eye.corr.proj_w.max(1));
        let sight = |p: Vec2| {
            let on = eye.see(p, seen.size)?;
            Some(Sight {
                camera: seen.camera.clone(),
                taken: secs(epoch, taken),
                spread: seen.taken_spread.unwrap_or_default().as_secs_f64(),
                arrived: secs(epoch, at),
                delay_known: seen.delay_known,
                pos: Vec2::new(on.x * PICTURE_WIDTH_M, on.y * PICTURE_WIDTH_M * shape),
                error: PLACE_ERROR_M,
                trust: 1.0,
                shadow_id: None,
            })
        };
        if let Some(s) = seen.spot.and_then(|(p, _)| sight(p)) {
            self.lights.push_sight(s);
        }
        // A carried hand is where it was last seen, not something this picture shows.
        for hand in seen.hands.iter().filter(|h| !h.carried) {
            if let Some(s) = sight(lumap_vision::gestures::pinch_point(hand)) {
                self.hands.push_sight(s);
            }
        }
        true
    }

    /// The torches and laser dots on the wall at `now`, in metres from the picture's top left
    /// corner (see [`PICTURE_WIDTH_M`]).
    pub fn lights(&mut self, now: Instant) -> Vec<Track> {
        let epoch = self.epoch;
        epoch.map_or_else(Vec::new, |e| self.lights.evaluate(secs(e, now)))
    }

    /// The hands on the wall at `now`, each where its thumb and finger meet, placed as
    /// [`Self::lights`] places lights.
    pub fn hands(&mut self, now: Instant) -> Vec<Track> {
        let epoch = self.epoch;
        epoch.map_or_else(Vec::new, |e| self.hands.evaluate(secs(e, now)))
    }
}

/// Seconds from `epoch` to `t`, below zero before it.
fn secs(epoch: Instant, t: Instant) -> f64 {
    match t.checked_duration_since(epoch) {
        Some(after) => after.as_secs_f64(),
        None => -epoch.duration_since(t).as_secs_f64(),
    }
}

#[cfg(test)]
#[path = "vision_room_clock_tests.rs"]
mod tests;
