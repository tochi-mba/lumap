//! Where the room steps back.
//!
//! The camera and the projector stand apart, so along the edge of anything that stands in
//! front of something else the scan's map jumps: the camera pixel on the object and the one
//! beside it on the wall behind see projector pixels far apart. Light meant for the object
//! that falls past that edge lands somewhere else in the room. On a test rig a bowl's
//! silhouette in the camera took in the food above its rim; lit as part of the bowl, the
//! food's share flew past it onto the wall behind. A shape for something that stands in
//! front should stop at these steps, and this finds them.
//!
//! A single reading cannot show a step: readings are the middles of stripes 8 to 32 pixels
//! wide and jump by that much on a flat wall. Planes fitted to the readings around two
//! spots a little apart can: on one surface each plane says the same about the other's
//! place, and across a step they disagree by the parallax.

use crate::correspondence::Correspondence;
use crate::outline::local_map;
use crate::Gray;
use lumap_core::geom::Vec2;

/// The spacing of the spots the map is looked at, in camera pixels.
pub const SPACING: u32 = 6;
/// The radius of the readings a spot's plane is fitted to, in camera pixels.
pub const RADIUS: f64 = 7.0;
/// Two planes that disagree by this many projector pixels are on either side of a step.
pub const JUMP: f64 = 9.0;
/// How many spots apart the planes compared are.
const APART: u32 = 3;

/// The steps of a scan, on a grid of spots over the camera's picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Steps {
    /// Camera pixels between spots.
    pub spacing: u32,
    /// Spots across and down.
    pub size: (usize, usize),
    /// At each spot, the most the planes either side of it disagree, in projector pixels.
    /// `None` where the scan read too little to say.
    pub jump: Vec<Option<f32>>,
}

impl Steps {
    /// The disagreement at the spot nearest camera position `p`.
    pub fn at(&self, p: Vec2) -> Option<f32> {
        if !p.is_finite() || p.x < 0.0 || p.y < 0.0 {
            return None;
        }
        let s = f64::from(self.spacing.max(1));
        let (x, y) = ((p.x / s) as usize, (p.y / s) as usize);
        if x >= self.size.0 || y >= self.size.1 {
            return None;
        }
        self.jump[y * self.size.0 + x]
    }

    /// True when the room steps at camera position `p`.
    pub fn is_step(&self, p: Vec2) -> bool {
        self.at(p).is_some_and(|j| f64::from(j) >= JUMP)
    }

    /// The share of a camera outline that runs along a step, 0 to 1: near 1 for the outline
    /// of something that stands in front of what is behind it, near 0 for a patch of wall.
    pub fn along(&self, outline: &[Vec2]) -> f64 {
        let points = crate::outline::densify(outline, f64::from(self.spacing.max(1)));
        if points.is_empty() {
            return 0.0;
        }
        // A step is found between spots, so look one spot either way as well.
        let s = f64::from(self.spacing);
        let near = |p: Vec2| {
            [(0.0, 0.0), (s, 0.0), (-s, 0.0), (0.0, s), (0.0, -s)]
                .iter()
                .any(|(dx, dy)| self.is_step(Vec2::new(p.x + dx, p.y + dy)))
        };
        points.iter().filter(|p| near(**p)).count() as f64 / points.len() as f64
    }

    /// The steps as a picture the size of the camera's: white where the room steps, grey
    /// where the scan read too little to say, black where it is one surface.
    pub fn picture(&self, width: u32, height: u32) -> Gray {
        Gray::from_fn(width, height, |x, y| {
            match self.at(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)) {
                Some(j) if f64::from(j) >= JUMP => 255,
                Some(_) => 0,
                None => 70,
            }
        })
    }
}

/// Finds the steps of a scan.
pub fn steps(corr: &Correspondence) -> Steps {
    let spacing = SPACING;
    let (w, h) = (
        corr.cam_w.div_ceil(spacing) as usize,
        corr.cam_h.div_ceil(spacing) as usize,
    );
    let centre = |x: usize, y: usize| {
        let s = f64::from(spacing);
        Vec2::new((x as f64 + 0.5) * s, (y as f64 + 0.5) * s)
    };
    let planes: Vec<Option<(Vec2, [[f64; 2]; 2])>> = (0..w * h)
        .map(|i| local_map(corr, centre(i % w, i / w), RADIUS))
        .collect();
    // What a spot's plane says about a place `d` camera pixels from it.
    let says = |plane: &(Vec2, [[f64; 2]; 2]), d: Vec2| {
        let (at, m) = plane;
        Vec2::new(
            at.x + m[0][0] * d.x + m[0][1] * d.y,
            at.y + m[1][0] * d.x + m[1][1] * d.y,
        )
    };
    // A plane fitted across a step is a ramp that agrees with both sides, so neighbours are
    // no test. Spots three apart are: with the step between them each is fitted on its own
    // side, and what one says about the other's place is out by the parallax. The spots in
    // between are the step.
    let mut jump: Vec<Option<f32>> = planes.iter().map(|p| p.as_ref().map(|_| 0.0)).collect();
    let score_pair = |a: usize, b: usize, d: Vec2| -> Option<f32> {
        let (Some(pa), Some(pb)) = (&planes[a], &planes[b]) else {
            return None;
        };
        Some(
            says(pa, d)
                .distance(pb.0)
                .min(says(pb, d * -1.0).distance(pa.0)) as f32,
        )
    };
    let s = f64::from(spacing) * f64::from(APART);
    let k = APART as usize;
    let thresh = JUMP as f32;
    let mark_peaks_1d = |scores: &[Option<f32>],
                         step_indices: &mut dyn FnMut(usize) -> usize,
                         jump: &mut [Option<f32>]| {
        let mut x = 0usize;
        while x < scores.len() {
            if scores[x].is_none_or(|v| v < thresh) {
                x += 1;
                continue;
            }
            let start = x;
            while x < scores.len() && scores[x].is_some_and(|v| v >= thresh) {
                x += 1;
            }
            // Pick the maximum score inside this contiguous run, breaking ties near the run centre.
            let mid = (start + x - 1) as f32 * 0.5;
            let best = (start..x)
                .max_by(|&a, &b| {
                    let va = scores[a].unwrap_or(0.0);
                    let vb = scores[b].unwrap_or(0.0);
                    va.total_cmp(&vb).then_with(|| {
                        let da = (a as f32 - mid).abs();
                        let db = (b as f32 - mid).abs();
                        db.total_cmp(&da)
                    })
                })
                .unwrap_or(start);
            let target = step_indices(best);
            if let Some(val) = scores[best] {
                jump[target] = Some(jump[target].map_or(val, |j| j.max(val)));
            }
        }
    };

    if w > k {
        let mut row_scores = vec![None; w - k];
        for y in 0..h {
            for (x, slot) in row_scores.iter_mut().enumerate() {
                let i = y * w + x;
                *slot = score_pair(i, i + k, Vec2::new(s, 0.0));
            }
            mark_peaks_1d(
                &row_scores,
                &mut |px| y * w + (px + k.div_ceil(2)),
                &mut jump,
            );
        }
    }
    if h > k {
        let mut col_scores = vec![None; h - k];
        for x in 0..w {
            for (y, slot) in col_scores.iter_mut().enumerate() {
                let i = y * w + x;
                *slot = score_pair(i, i + k * w, Vec2::new(0.0, s));
            }
            mark_peaks_1d(
                &col_scores,
                &mut |py| (py + k.div_ceil(2)) * w + x,
                &mut jump,
            );
        }
    }
    Steps {
        spacing,
        size: (w, h),
        jump,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera of 240 by 180 looking at a wall (projector pixel `(100 + 3x, 60 + 3y)`) with a
    /// box in front of it over camera x 90..150, y 60..120, which the projector's light
    /// reaches 40 pixels to the right of where the wall behind it is lit. Read the way a scan
    /// reads: middles of 8 pixel bands. A strip on the left was not read at all.
    fn room() -> Correspondence {
        let (cw, ch) = (240u32, 180u32);
        let band = |v: f64| ((v / 8.0).floor() * 8.0 + 4.0) as f32;
        let proj = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| (x, y)))
            .map(|(x, y)| {
                if x < 24 {
                    return [f32::NAN; 2];
                }
                let on_box = (90..150).contains(&x) && (60..120).contains(&y);
                let shift = if on_box { 40.0 } else { 0.0 };
                [
                    band(100.0 + 3.0 * (f64::from(x) + 0.5) + shift),
                    band(60.0 + 3.0 * (f64::from(y) + 0.5)),
                ]
            })
            .collect();
        Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 1920,
            proj_h: 1080,
            proj,
            confidence: vec![200; (cw * ch) as usize],
            band: Vec::new(),
        }
    }

    #[test]
    fn the_sides_of_something_in_front_are_steps_and_flat_wall_is_not() {
        let found = steps(&room());
        assert_eq!(found.size, (40, 30));
        // The box's left and right sides, where the parallax shows.
        assert!(
            found.is_step(Vec2::new(90.0, 90.0)),
            "{:?}",
            found.at(Vec2::new(90.0, 90.0))
        );
        assert!(found.is_step(Vec2::new(150.0, 90.0)));
        // The wall, and the middle of the box's face, band jumps and all.
        for p in [(45.0, 30.0), (200.0, 150.0), (120.0, 90.0), (200.0, 90.0)] {
            let p = Vec2::new(p.0, p.1);
            assert!(!found.is_step(p), "{p:?}: {:?}", found.at(p));
        }
        // Where nothing was read there is nothing to say.
        assert_eq!(found.at(Vec2::new(5.0, 90.0)), None);
        assert_eq!(found.at(Vec2::new(-1.0, 3.0)), None);
        assert_eq!(found.at(Vec2::new(900.0, 3.0)), None);
        let picture = found.picture(240, 180);
        assert_eq!(picture.get(90, 90), 255);
        assert_eq!(picture.get(200, 150), 0);
        assert_eq!(picture.get(5, 90), 70);
    }

    #[test]
    fn an_outline_round_the_thing_runs_along_steps_and_one_on_the_wall_does_not() {
        let found = steps(&room());
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
            [
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ]
        };
        let round_box = found.along(&rect(90.0, 60.0, 150.0, 120.0));
        assert!(round_box > 0.85, "{round_box}");
        let on_wall = found.along(&rect(170.0, 20.0, 220.0, 50.0));
        assert!(on_wall < 0.05, "{on_wall}");
        assert_eq!(found.along(&[]), 0.0);
    }

    #[test]
    fn step_band_is_one_spot_wide_along_a_crossing() {
        let found = steps(&room());
        // Walk horizontally across the box's left edge (x = 90) along y = 90: only the peak spot
        // is marked instead of smearing across four spots.
        let lit = (10..=20)
            .filter(|sx| found.is_step(Vec2::new(f64::from(*sx) * f64::from(SPACING) + 3.0, 90.0)))
            .count();
        assert_eq!(lit, 1, "expected 1-spot-wide step crossing, got {lit}");
    }
}
