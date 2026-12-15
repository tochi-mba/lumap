//! The room's edges in a scan: found again whenever the scan learns how sharp the projector
//! is, and the part of the camera's photo to show them on.

use super::ScanData;
use lumap_vision::room_features::{self, Scanned};
use lumap_vision::Rgba;

/// The room left round what the projector lights when its part of the photo is shown.
const MARGIN: f64 = 0.04;

impl ScanData {
    /// Finds the edges worth lighting in what the scan knows now.
    pub(super) fn find_room_edges(&mut self) {
        let sharp = (self.sharp.width, self.sharp.height) == (self.corr.cam_w, self.corr.cam_h);
        self.features = room_features::extract(&Scanned {
            white: &self.white,
            black: &self.black,
            corr: &self.corr,
            wall: self.wall.as_ref(),
            sharp: sharp.then_some(&self.sharp),
        });
    }

    /// Keeps how sharp the projector is at each camera pixel, and judges the room's edges
    /// again with it: light on one out of focus is only a smear.
    pub fn set_sharp(&mut self, sharp: Rgba) {
        self.sharp = sharp;
        if self.sharp.width > 0 {
            self.find_room_edges();
        }
    }

    /// The part of the camera's photo the projector lights, with a little round it: left,
    /// top, right and bottom as shares of the photo. All of it when that is not known.
    #[must_use]
    pub fn lit_frame(&self) -> [f64; 4] {
        let (w, h) = (f64::from(self.corr.cam_w), f64::from(self.corr.cam_h));
        let Some([l, t, r, b]) = self.lit.map(|b| b.map(f64::from)) else {
            return [0.0, 0.0, 1.0, 1.0];
        };
        if w < 1.0 || h < 1.0 || r - l < 8.0 || b - t < 8.0 {
            return [0.0, 0.0, 1.0, 1.0];
        }
        let m = MARGIN * (r - l).max(b - t);
        [
            ((l - m) / w).clamp(0.0, 1.0),
            ((t - m) / h).clamp(0.0, 1.0),
            ((r + m) / w).clamp(0.0, 1.0),
            ((b + m) / h).clamp(0.0, 1.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_photo_is_cut_to_what_the_projector_lights() {
        let mut scan = crate::scan::leaning_scan("left");
        scan.lit = Some([40, 20, 120, 70]);
        let [l, t, r, b] = scan.lit_frame();
        assert!((l - (40.0 - 3.2) / 160.0).abs() < 1e-9, "{l}");
        assert!((r - (120.0 + 3.2) / 160.0).abs() < 1e-9, "{r}");
        assert!((t - (20.0 - 3.2) / 90.0).abs() < 1e-9 && (b - 73.2 / 90.0).abs() < 1e-9);
        scan.lit = None;
        assert!(scan.lit_frame().iter().eq([0.0, 0.0, 1.0, 1.0].iter()));
    }
}
