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
//!
//! Pixel coordinates place integer index `(x, y)` at its center `(x + 0.5, y + 0.5)`, so the
//! middle of a `W x H` picture is `(W / 2.0, H / 2.0)`.

use crate::correspondence::Correspondence;
use crate::outline::local_map_precleaned_with_errors;
use crate::reading_error;
use crate::{Gray, Rgba};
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

/// Ownership metadata for a depth-step edge derived from [`crate::facets::joins::SharedEdge`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JoinStep {
    /// First shared endpoint in camera coordinates.
    pub p0: Vec2,
    /// Second shared endpoint in camera coordinates.
    pub p1: Vec2,
    /// True when face `a` stands nearer the projector than face `b`.
    pub nearer_is_a: bool,
    /// 1-sigma perpendicular uncertainty of the step line (pixels).
    pub uncertainty_px: f64,
}

/// Extracts depth-step ownership entries from solved [`crate::facets::joins::SharedEdge`]s,
/// keeping only [`crate::facets::joins::JoinKind::Step`] borders.
#[must_use]
pub fn from_joins(edges: &[crate::facets::joins::SharedEdge]) -> Vec<JoinStep> {
    edges
        .iter()
        .filter_map(|e| match e.kind {
            crate::facets::joins::JoinKind::Step { nearer_is_a }
                if e.p0.is_finite() && e.p1.is_finite() && e.p0.distance(e.p1) >= 1e-6 =>
            {
                Some(JoinStep {
                    p0: e.p0,
                    p1: e.p1,
                    nearer_is_a,
                    uncertainty_px: e.uncertainty_px.max(0.0),
                })
            }
            _ => None,
        })
        .collect()
}

/// Returns whether a camera-space side `(a, b)` matches a join-derived step edge, returning
/// `Some(nearer_is_a)` when at least half of the sampled side lies within `tol_px` of a
/// [`JoinStep`]. Callers without join metadata should keep falling back to [`Steps::along`].
#[must_use]
pub fn step_owner_for_segment(joins: &[JoinStep], a: Vec2, b: Vec2, tol_px: f64) -> Option<bool> {
    if joins.is_empty() || !a.is_finite() || !b.is_finite() || tol_px <= 0.0 {
        return None;
    }
    let samples = crate::outline::densify(&[a, b], f64::from(SPACING.max(1)));
    if samples.is_empty() {
        return None;
    }
    let mut best: Option<(usize, bool)> = None;
    for j in joins {
        let tol = tol_px.max(j.uncertainty_px);
        let near = samples
            .iter()
            .filter(|&&p| point_segment_distance(p, j.p0, j.p1) <= tol)
            .count();
        if near * 2 >= samples.len() && best.is_none_or(|(prev, _)| near > prev) {
            best = Some((near, j.nearer_is_a));
        }
    }
    best.map(|(_, nearer_is_a)| nearer_is_a)
}

fn point_segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let len2 = ab.dot(ab);
    if !len2.is_finite() || len2 < 1e-12 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Finds the steps of a scan.
pub fn steps(corr: &Correspondence) -> Steps {
    steps_with_errors(corr, None)
}

/// Finds the steps of a scan, weighing local planes by each reading's own error in `errors`
/// (forgetting any reading replaced by `corr.clean()`). Passing `None` matches [`steps`]
/// bit-for-bit.
pub fn steps_with_errors(corr: &Correspondence, errors: Option<&Rgba>) -> Steps {
    let clean = corr.clean();
    let clean_err = errors
        .filter(|e| (e.width, e.height) == (corr.cam_w, corr.cam_h))
        .map(|layer| reading_error::forget_moved(layer, &corr.proj, &clean.proj));
    let spacing = SPACING;
    let (w, h) = (
        clean.cam_w.div_ceil(spacing) as usize,
        clean.cam_h.div_ceil(spacing) as usize,
    );
    let centre = |x: usize, y: usize| {
        let s = f64::from(spacing);
        Vec2::new((x as f64 + 0.5) * s, (y as f64 + 0.5) * s)
    };
    let planes: Vec<Option<(Vec2, [[f64; 2]; 2])>> = (0..w * h)
        .map(|i| {
            local_map_precleaned_with_errors(
                &clean,
                centre(i % w, i / w),
                RADIUS,
                clean_err.as_ref(),
            )
        })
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

    if w > k {
        let mut row_scores = vec![None; w - k];
        for y in 0..h {
            for (x, slot) in row_scores.iter_mut().enumerate() {
                let i = y * w + x;
                *slot = score_pair(i, i + k, Vec2::new(s, 0.0));
            }
            mark_peaks_1d(
                &row_scores,
                thresh,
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
                thresh,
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

/// Picks the maximum score inside each contiguous run above `thresh`, breaking ties near center.
fn mark_peaks_1d(
    scores: &[Option<f32>],
    thresh: f32,
    step_indices: &mut dyn FnMut(usize) -> usize,
    jump: &mut [Option<f32>],
) {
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
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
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

    #[test]
    #[allow(clippy::unwrap_used)]
    fn triangulates_two_camera_room_lights_it_and_marks_water_level() {
        let cam_a = CameraPose {
            origin: [-0.35, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 90.0,
            fy: 90.0,
            cx: 40.0,
            cy: 30.0,
            lens: None,
        };
        let cam_b = CameraPose {
            origin: [0.35, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 90.0,
            fy: 90.0,
            cx: 40.0,
            cy: 30.0,
            lens: None,
        };

        let project = |pose: &CameraPose, world: [f64; 3]| -> [f32; 2] {
            let d = sub3(world, pose.origin);
            let x = dot3(d, pose.right);
            let y = dot3(d, pose.down);
            let z = dot3(d, pose.forward);
            [
                (pose.fx * (x / z) + pose.cx) as f32,
                (pose.fy * (y / z) + pose.cy) as f32,
            ]
        };
        let world_at = |px: u32, py: u32| -> [f64; 3] {
            let x = (f64::from(px) - 20.0) * 0.04;
            let y = (15.0 - f64::from(py)) * 0.04;
            let z = if (14..26).contains(&px) && (10..20).contains(&py) {
                2.2
            } else {
                3.4
            };
            [x, y, z]
        };

        let make_corr = |pose: &CameraPose| {
            let (pw, ph) = (40u32, 30u32);
            let (cw, ch) = (80u32, 60u32);
            let mut proj = vec![[f32::NAN, f32::NAN]; (cw * ch) as usize];
            for py in 0..ph {
                for px in 0..pw {
                    let uv = project(pose, world_at(px, py));
                    let cx = uv[0].round() as i32;
                    let cy = uv[1].round() as i32;
                    if (0..cw as i32).contains(&cx) && (0..ch as i32).contains(&cy) {
                        proj[cy as usize * cw as usize + cx as usize] = [px as f32, py as f32];
                    }
                }
            }
            Correspondence {
                cam_w: cw,
                cam_h: ch,
                proj_w: pw,
                proj_h: ph,
                proj,
                confidence: vec![200; (cw * ch) as usize],
                band: Vec::new(),
            }
        };

        let cloud = triangulate_two_camera_room(
            &cam_a,
            &make_corr(&cam_a),
            &cam_b,
            &make_corr(&cam_b),
            0.15,
        );
        let (min_b, max_b) = cloud.room_bounds().unwrap();
        assert!(max_b[2] > min_b[2] + 0.5, "min={min_b:?} max={max_b:?}");

        let lit = virtual_light_shade(&cloud, [0.0, 0.5, 0.5]);
        assert!(lit.data.iter().any(|&v| v > 80));

        let water = water_level_mask(&cloud, -0.2);
        assert!(water.get(20, 26) == 255 || water.data.contains(&255));
        assert_eq!(water.get(20, 2), 0);
    }

    #[test]
    fn from_joins_filters_steps_and_matches_segment_ownership() {
        use crate::facets::joins::{JoinKind, SharedEdge};

        let edges = [
            SharedEdge {
                a_face: 0,
                b_face: 1,
                p0: Vec2::new(100.0, 40.0),
                p1: Vec2::new(100.0, 140.0),
                kind: JoinKind::Step { nearer_is_a: true },
                uncertainty_px: 0.5,
                note: None,
            },
            SharedEdge {
                a_face: 1,
                b_face: 2,
                p0: Vec2::new(20.0, 40.0),
                p1: Vec2::new(20.0, 140.0),
                kind: JoinKind::Crease,
                uncertainty_px: 0.5,
                note: None,
            },
        ];
        let joins = from_joins(&edges);
        assert_eq!(joins.len(), 1);
        assert_eq!(
            step_owner_for_segment(&joins, Vec2::new(101.0, 45.0), Vec2::new(99.5, 135.0), 4.0),
            Some(true)
        );
        assert_eq!(
            step_owner_for_segment(&joins, Vec2::new(20.0, 45.0), Vec2::new(20.0, 135.0), 4.0),
            None
        );
    }

    fn pinhole_wall_corr(
        pose: &CameraPose,
        proj: &crate::testroom::Pinhole,
        cam_size: (u32, u32),
        proj_size: (u32, u32),
    ) -> Correspondence {
        let n = (cam_size.0 * cam_size.1) as usize;
        let mut pbuf = vec![[f32::NAN, f32::NAN]; n];
        for cy in 0..cam_size.1 {
            for cx in 0..cam_size.0 {
                let dir = pose.ray(Vec2::new(f64::from(cx) + 0.5, f64::from(cy) + 0.5));
                if dir[2] >= -1e-6 {
                    continue;
                }
                let hit = add3(pose.origin, scale3(dir, -pose.origin[2] / dir[2]));
                if let Some(p) = proj.pixel(hit) {
                    if p.x >= 0.0
                        && p.y >= 0.0
                        && p.x < f64::from(proj_size.0)
                        && p.y < f64::from(proj_size.1)
                    {
                        pbuf[cy as usize * cam_size.0 as usize + cx as usize] =
                            [p.x as f32, p.y as f32];
                    }
                }
            }
        }
        Correspondence {
            cam_w: cam_size.0,
            cam_h: cam_size.1,
            proj_w: proj_size.0,
            proj_h: proj_size.1,
            proj: pbuf,
            confidence: vec![200; n],
            band: Vec::new(),
        }
    }

    #[test]
    fn two_known_cameras_recover_wall_distance_without_bias_or_lean() {
        use crate::testroom::Pinhole;

        let cam_size = (80u32, 60u32);
        let proj_size = (40u32, 30u32);
        let target = [0.0, 1.3, 0.0];
        let proj = Pinhole::new([0.0, 1.3, 2.5], target, 2.0, proj_size, 0.0);
        let pose_at = |origin: [f64; 3]| {
            let forward = norm3(sub3(target, origin));
            let right = norm3(cross3(forward, [0.0, 1.0, 0.0]));
            let up = cross3(right, forward);
            let focal = f64::from(cam_size.0) * len3(sub3(target, origin)) / 2.4;
            CameraPose {
                origin,
                right,
                down: scale3(up, -1.0),
                forward,
                fx: focal,
                fy: focal,
                cx: f64::from(cam_size.0) / 2.0,
                cy: f64::from(cam_size.1) / 2.0,
                lens: None,
            }
        };
        let cam_a = pose_at([-0.4, 1.3, 2.5]);
        let cam_b = pose_at([0.4, 1.3, 2.5]);
        let corr_a = pinhole_wall_corr(&cam_a, &proj, cam_size, proj_size);
        let corr_b = pinhole_wall_corr(&cam_b, &proj, cam_size, proj_size);
        let cloud = triangulate_two_camera_room(&cam_a, &corr_a, &cam_b, &corr_b, 0.15);
        let (mut sum_dx, mut sum_dy, mut sum_z, mut count) = (0.0, 0.0, 0.0, 0usize);
        let (mut left_z, mut left_n, mut right_z, mut right_n) = (0.0, 0usize, 0.0, 0usize);
        let px_step = 2.0 / f64::from(proj_size.0);
        for py in 4..proj_size.1 - 4 {
            for px in 4..proj_size.0 - 4 {
                let Some(pt) = cloud.at(px, py) else {
                    continue;
                };
                let true_x = (f64::from(px) + 0.5 - f64::from(proj_size.0) / 2.0) * px_step;
                let true_y = 1.3 - (f64::from(py) + 0.5 - f64::from(proj_size.1) / 2.0) * px_step;
                sum_dx += pt[0] - true_x;
                sum_dy += pt[1] - true_y;
                sum_z += pt[2];
                count += 1;
                if px < proj_size.0 / 2 {
                    left_z += pt[2];
                    left_n += 1;
                } else {
                    right_z += pt[2];
                    right_n += 1;
                }
            }
        }
        assert!(count > 400, "expected dense wall interior, got {count}");
        let mean_dx = sum_dx / count as f64;
        let mean_dy = sum_dy / count as f64;
        let mean_z = sum_z / count as f64;
        let lean = left_z / left_n as f64 - right_z / right_n as f64;
        assert!(mean_z.abs() < 0.005, "wall z bias: {mean_z:.5} m");
        assert!(
            lean.abs() < 0.005,
            "wall z lean (left - right): {lean:.5} m"
        );
        assert!(mean_dx.abs() < 0.005, "wall x bias: {mean_dx:.5} m");
        assert!(mean_dy.abs() < 0.005, "wall y bias: {mean_dy:.5} m");
    }
}

/// Calibrated pinhole camera extrinsics & intrinsics in room meters (`+Y` up, `+Z` into the room).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    /// Camera optical center in world coordinates (meters).
    pub origin: [f64; 3],
    /// Unit vector along image `+X` (right).
    pub right: [f64; 3],
    /// Unit vector along image `+Y` (down in pixel coordinates).
    pub down: [f64; 3],
    /// Unit vector along optical axis (`+Z` forward).
    pub forward: [f64; 3],
    /// Horizontal focal length in pixels.
    pub fx: f64,
    /// Vertical focal length in pixels.
    pub fy: f64,
    /// Principal point X coordinate in pixels.
    pub cx: f64,
    /// Principal point Y coordinate in pixels.
    pub cy: f64,
    /// How the lens bends the picture; `None` for a straight one.
    pub lens: Option<crate::lens::LensDistortion>,
}

impl CameraPose {
    /// Compute the unit world-space ray direction through camera pixel `px`.
    pub fn ray(&self, px: Vec2) -> [f64; 3] {
        let px = self.lens.map_or(px, |l| l.undistort(px));
        let nx = (px.x - self.cx) / self.fx.max(1e-6);
        let ny = (px.y - self.cy) / self.fy.max(1e-6);
        norm3([
            self.forward[0] + nx * self.right[0] + ny * self.down[0],
            self.forward[1] + nx * self.right[1] + ny * self.down[1],
            self.forward[2] + nx * self.right[2] + ny * self.down[2],
        ])
    }
}

/// One triangulated 3D surface sample indexed by projector pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoRoomPoint {
    /// Projector pixel `(x, y)` corresponding to this 3D sample.
    pub projector_px: (u32, u32),
    /// Triangulated 3D world position, in the cameras' units.
    pub pos: [f64; 3],
    /// Closest-approach skew distance between the two camera rays in meters.
    pub residual: f64,
}

/// Dense per-projector-pixel 3D room map triangulated from two posed cameras.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoRoomCloud {
    /// Projector grid width in pixels.
    pub width: u32,
    /// Projector grid height in pixels.
    pub height: u32,
    /// World coordinates (`[x, y, z]` meters, `+Y` up) per projector pixel, if triangulated.
    pub points: Vec<Option<[f64; 3]>>,
}

impl StereoRoomCloud {
    /// Axis-aligned 3D bounding box `(min_xyz, max_xyz)` over all valid points.
    pub fn room_bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let mut min_v = [f64::INFINITY; 3];
        let mut max_v = [f64::NEG_INFINITY; 3];
        let mut any = false;
        for p in self.points.iter().flatten() {
            any = true;
            for k in 0..3 {
                min_v[k] = min_v[k].min(p[k]);
                max_v[k] = max_v[k].max(p[k]);
            }
        }
        any.then_some((min_v, max_v))
    }

    fn at(&self, x: u32, y: u32) -> Option<[f64; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.points[y as usize * self.width as usize + x as usize]
    }
}

pub(crate) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub(crate) fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn len3(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

pub(crate) fn norm3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    if !l.is_finite() || l <= 1e-12 {
        [0.0, 0.0, 1.0]
    } else {
        scale3(a, 1.0 / l)
    }
}

/// Triangulate two 3D rays by closest midpoint, rejecting nearly parallel or behind-camera hits.
///
/// Returns `Some((midpoint_xyz, ray_gap_meters))` when both rays intersect forward of their
/// origins and have non-zero baseline parallax.
pub fn triangulate_ray_pair(
    o1: [f64; 3],
    d1: [f64; 3],
    o2: [f64; 3],
    d2: [f64; 3],
) -> Option<([f64; 3], f64)> {
    let u1 = norm3(d1);
    let u2 = norm3(d2);
    let w0 = sub3(o1, o2);
    let a = dot3(u1, u1);
    let b = dot3(u1, u2);
    let c = dot3(u2, u2);
    let denom = a * c - b * b;
    if denom < 1e-6 {
        return None;
    }
    let d = dot3(u1, w0);
    let e = dot3(u2, w0);
    let t = (b * e - c * d) / denom;
    let s = (a * e - b * d) / denom;
    if !t.is_finite() || !s.is_finite() || t <= 0.0 || s <= 0.0 {
        return None;
    }
    let p1 = add3(o1, scale3(u1, t));
    let p2 = add3(o2, scale3(u2, s));
    let mid = scale3(add3(p1, p2), 0.5);
    let residual = len3(sub3(p1, p2));
    Some((mid, residual))
}

fn invert_corr_to_projector(corr: &Correspondence) -> Vec<Option<Vec2>> {
    let n = corr.proj_w as usize * corr.proj_h as usize;
    let mut sum_x = vec![0.0f64; n];
    let mut sum_y = vec![0.0f64; n];
    let mut weight_sum = vec![0.0f64; n];
    for cy in 0..corr.cam_h {
        for cx in 0..corr.cam_w {
            let Some(p) = corr.get(cx, cy) else {
                continue;
            };
            let px = p.x.floor() as i64;
            let py = p.y.floor() as i64;
            if px < 0 || py < 0 || px >= i64::from(corr.proj_w) || py >= i64::from(corr.proj_h) {
                continue;
            }
            let ci = cy as usize * corr.cam_w as usize + cx as usize;
            let w = f64::from(corr.confidence.get(ci).copied().unwrap_or(1).max(1));
            let pi = py as usize * corr.proj_w as usize + px as usize;
            sum_x[pi] += (f64::from(cx) + 0.5) * w;
            sum_y[pi] += (f64::from(cy) + 0.5) * w;
            weight_sum[pi] += w;
        }
    }
    (0..n)
        .map(|i| {
            let w = weight_sum[i];
            (w > 0.0).then(|| Vec2::new(sum_x[i] / w, sum_y[i] / w))
        })
        .collect()
}

/// Triangulate a dense 3D room map from two calibrated cameras' projector correspondences.
pub fn triangulate_two_camera_room(
    cam_a: &CameraPose,
    corr_a: &Correspondence,
    cam_b: &CameraPose,
    corr_b: &Correspondence,
    max_residual: f64,
) -> StereoRoomCloud {
    let pw = corr_a.proj_w.min(corr_b.proj_w);
    let ph = corr_a.proj_h.min(corr_b.proj_h);
    let inv_a = invert_corr_to_projector(corr_a);
    let inv_b = invert_corr_to_projector(corr_b);
    let mut points = vec![None; pw as usize * ph as usize];

    for py in 0..ph {
        for px in 0..pw {
            let ia = py as usize * corr_a.proj_w as usize + px as usize;
            let ib = py as usize * corr_b.proj_w as usize + px as usize;
            let (Some(ca), Some(cb)) = (inv_a[ia], inv_b[ib]) else {
                continue;
            };
            if let Some((mid, res)) =
                triangulate_ray_pair(cam_a.origin, cam_a.ray(ca), cam_b.origin, cam_b.ray(cb))
            {
                if res <= max_residual {
                    points[py as usize * pw as usize + px as usize] = Some(mid);
                }
            }
        }
    }

    StereoRoomCloud {
        width: pw,
        height: ph,
        points,
    }
}

/// Shade each mapped projector pixel using a virtual 3D point light in room space.
pub fn virtual_light_shade(cloud: &StereoRoomCloud, light_pos: [f64; 3]) -> Gray {
    Gray::from_fn(cloud.width, cloud.height, |x, y| {
        let Some(p) = cloud.at(x, y) else {
            return 0;
        };
        let dx = match (
            x.checked_sub(1).and_then(|xl| cloud.at(xl, y)),
            cloud.at(x + 1, y),
        ) {
            (Some(l), Some(r)) => Some(sub3(r, l)),
            (None, Some(r)) => Some(sub3(r, p)),
            (Some(l), None) => Some(sub3(p, l)),
            (None, None) => None,
        };
        let dy = match (
            y.checked_sub(1).and_then(|yu| cloud.at(x, yu)),
            cloud.at(x, y + 1),
        ) {
            (Some(u), Some(d)) => Some(sub3(d, u)),
            (None, Some(d)) => Some(sub3(d, p)),
            (Some(u), None) => Some(sub3(p, u)),
            (None, None) => None,
        };
        let l_vec = sub3(light_pos, p);
        let dist = len3(l_vec).max(0.25);
        let l_dir = scale3(l_vec, 1.0 / dist);
        let normal = match (dx, dy) {
            (Some(vx), Some(vy)) => {
                let mut n = norm3(cross3(vx, vy));
                if dot3(n, l_dir) < 0.0 {
                    n = scale3(n, -1.0);
                }
                n
            }
            _ => l_dir,
        };
        let ndotl = dot3(normal, l_dir).clamp(0.0, 1.0);
        let atten = 1.0 / (1.0 + 0.12 * dist * dist);
        (ndotl * atten * 255.0).round().clamp(0.0, 255.0) as u8
    })
}

/// Mask projector pixels whose 3D world height (`+Y` up) lies at or below `water_y`.
pub fn water_level_mask(cloud: &StereoRoomCloud, water_y: f64) -> Gray {
    Gray::from_fn(cloud.width, cloud.height, |x, y| {
        if cloud.at(x, y).is_some_and(|p| p[1] <= water_y) {
            255
        } else {
            0
        }
    })
}
