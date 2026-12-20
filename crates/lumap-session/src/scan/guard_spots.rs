//! The guard spots a scan keeps: about two dozen well-read, matte places on the wall, chosen
//! when the scan is made and written in `scan.toml` (`[[guards]]`). After a bump, dots on those
//! spots and two photos tell what moved (`follow::realign`).
//!
//! A scan made before spots were kept has none in its file. Nothing is lost: the spots are
//! chosen from the scan's own photos and map, by the same rule, at the moment of a check
//! ([`spots_for_check`]). Kept spots that no longer agree with their scan's map (it was moved
//! with the camera since, or turned) are chosen afresh the same way.

use lumap_core::geom::Vec2;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::realign::{select_guard_spots, GuardSpot};
use lumap_vision::Gray;
use serde::{Deserialize, Serialize};

/// How many spots a scan keeps.
pub const GUARD_COUNT: usize = 24;

/// One guard spot as `scan.toml` keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GuardNote {
    /// Where it is in the projector's picture, in projector pixels.
    pub proj: [f64; 2],
    /// Where the camera saw it at the scan, in camera pixels.
    pub cam: [f64; 2],
    /// How well it was read, `0..=1`.
    pub quality: f64,
}

impl GuardNote {
    /// The note of a chosen spot, to two decimals (a hundredth of a pixel is plenty).
    #[must_use]
    pub fn of(spot: &GuardSpot) -> Self {
        let r = |v: f64| (v * 100.0).round() / 100.0;
        Self {
            proj: [r(spot.proj.x), r(spot.proj.y)],
            cam: [r(spot.cam.x), r(spot.cam.y)],
            quality: r(spot.quality),
        }
    }

    /// The spot again, not yet on any surface.
    #[must_use]
    pub fn spot(&self) -> GuardSpot {
        GuardSpot {
            proj: Vec2::new(self.proj[0], self.proj[1]),
            cam: Vec2::new(self.cam[0], self.cam[1]),
            face_id: None,
            quality: self.quality,
        }
    }
}

/// The spots a fresh scan keeps, chosen from its map and its white and black photos.
#[must_use]
pub fn choose(corr: &Correspondence, white: &Gray, black: &Gray) -> Vec<GuardNote> {
    select_guard_spots(corr, white, black, &[], GUARD_COUNT)
        .iter()
        .map(GuardNote::of)
        .collect()
}

/// Where the spots of a check came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardSource {
    /// The ones the scan kept.
    Kept,
    /// The scan kept none (made before spots were kept): chosen from its photos now.
    ChosenNow,
    /// The kept ones no longer agree with the scan's map: chosen from its photos now.
    ChosenAgain,
}

/// Whether a kept spot still sits where its scan's map reads it: the map read at its camera
/// place gives its projector place, within two camera pixels' worth.
fn agrees(note: &GuardNote, corr: &Correspondence) -> bool {
    let ppc = (f64::from(corr.proj_w) / f64::from(corr.cam_w.max(1)))
        .max(f64::from(corr.proj_h) / f64::from(corr.cam_h.max(1)))
        .max(1.0);
    let spot = note.spot();
    corr.sample(spot.cam)
        .is_some_and(|p| p.distance(spot.proj) <= 2.0 * ppc + 1.0)
}

/// The spots a check of a scan uses: the kept ones while at least three in four of them agree
/// with its map (those that do), else chosen now from its photos.
#[must_use]
pub fn spots_for_check(
    kept: &[GuardNote],
    corr: &Correspondence,
    white: &Gray,
    black: &Gray,
) -> (Vec<GuardSpot>, GuardSource) {
    if kept.is_empty() {
        let fresh = select_guard_spots(corr, white, black, &[], GUARD_COUNT);
        return (fresh, GuardSource::ChosenNow);
    }
    let good: Vec<GuardSpot> = kept
        .iter()
        .filter(|n| agrees(n, corr))
        .map(GuardNote::spot)
        .collect();
    if good.len() * 4 >= kept.len() * 3 {
        return (good, GuardSource::Kept);
    }
    let fresh = select_guard_spots(corr, white, black, &[], GUARD_COUNT);
    (fresh, GuardSource::ChosenAgain)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "guard_spots_tests.rs"]
mod guard_spots_tests;
