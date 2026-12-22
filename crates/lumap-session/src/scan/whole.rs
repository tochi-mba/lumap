//! What is measured in the camera's picture as it is set upright now, put into a scan as it was
//! taken.
//!
//! A scan in use is turned, and its black bars cut, the way the camera's picture is. Were that
//! one written to the scan's folder with a close-up in it, what the cut took off would be gone
//! for good. So a close-up, a move of the camera and a picture put back are carried the other
//! way, into the scan as it was taken, and the whole of that one is kept.

use super::reorient::Step;
use super::{ScanData, ScanStore};
use lumap_core::camview::CameraView;
use lumap_core::geom::{Homography, Vec2};
use lumap_vision::closeup::Reading;
use std::sync::Arc;

/// The way from the picture photos were taken in to the picture of a scan as it was taken.
#[derive(Debug, Clone, Copy)]
pub struct Way(Option<Step>);

impl Way {
    /// The way when both pictures are set upright alike.
    pub(crate) const SAME: Self = Self(None);

    /// The way to `scan` from the same camera's picture set upright as `view`; `live` is the
    /// size of the picture the camera itself sends, when it is known. `None` when there is none.
    pub(super) fn to(scan: &ScanData, view: CameraView, live: Option<(u32, u32)>) -> Option<Self> {
        if scan.stats.view == view {
            return Some(Self::SAME);
        }
        let size = (scan.corr.cam_w, scan.corr.cam_h);
        let step = Step::between(&scan.stats, size, view, live).ok()?;
        Some(Self(Some(step)))
    }

    /// The scan's pixel that is `(x, y)` in the photos; `None` where the scan has no picture.
    fn pixel(&self, (x, y): (u32, u32)) -> Option<(u32, u32)> {
        self.0.map_or(Some((x, y)), |step| step.old_pixel(x, y))
    }

    /// Close-up readings at the scan's pixels. What lies outside its picture is left out.
    #[must_use]
    pub fn readings(&self, readings: &[Reading]) -> Vec<Reading> {
        readings
            .iter()
            .filter_map(|r| {
                Some(Reading {
                    cam: self.pixel(r.cam)?,
                    ..*r
                })
            })
            .collect()
    }

    /// What was measured at pixels of the photos, at the scan's.
    #[must_use]
    pub fn pixels<T: Copy>(&self, seen: &[((u32, u32), T)]) -> Vec<((u32, u32), T)> {
        seen.iter()
            .filter_map(|(at, v)| Some((self.pixel(*at)?, *v)))
            .collect()
    }

    /// A move of `(dx, dy)` pixels in the photos as it is in the scan's picture.
    #[must_use]
    pub fn shift(&self, (dx, dy): (f64, f64)) -> (f64, f64) {
        let Some(step) = self.0 else {
            return (dx, dy);
        };
        let (from, to) = (step.back(Vec2::default()), step.back(Vec2::new(dx, dy)));
        (to.x - from.x, to.y - from.y)
    }

    /// How the photos' picture moved, as a move of the scan's.
    pub(crate) fn motion(&self, moved: &Homography) -> Option<Homography> {
        let Some(step) = self.0 else {
            return Some(*moved);
        };
        let back = Homography::from_matrix(step.back_matrix()).ok()?;
        let there = back.inverse_matrix();
        Homography::from_matrix(back.matrix().mul(moved.matrix()).mul(there)).ok()
    }
}

impl ScanStore {
    /// The projector's scan as it was taken, to put more into, and the way to it from photos
    /// taken with the main camera's picture set upright as `view`. Give what comes of it to
    /// [`ScanStore::put_again`], which turns it for use.
    #[must_use]
    pub fn to_add_to(&self, projector: &str, view: CameraView) -> Option<(Arc<ScanData>, Way)> {
        let scan = self.as_taken(projector)?;
        let way = Way::to(&scan, view, self.raw_size())?;
        Some((scan, way))
    }
}

#[cfg(test)]
#[path = "whole_tests.rs"]
mod tests;
