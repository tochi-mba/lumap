//! Wall-plane and per-edge measurement helpers for [`super::build`].

use super::build::EdgeHint;
use super::model::LineKind;
use crate::correspondence::Correspondence;
use crate::facets::{fit_plane_pairs, PlaneFit};
use crate::features::{point_in_polygon, prepared::Prepared};
use crate::homography;
use crate::screen::{Cell, Wall};
use lumap_core::geom::Vec2;

/// The main wall's plane and how well the wall's own area fits it. What stands before the wall
/// and the other walls are not its area: counted in, a flat wall in a full room looks bad.
pub(super) fn measure_wall_plane(corr: &Correspondence, wall: &Wall) -> Option<PlaneFit> {
    let cell = wall.step.max(1) as usize;
    let is_wall = |x: usize, y: usize| {
        let (cx, cy) = (x / cell, y / cell);
        cx < wall.size.0 && wall.cells.get(cy * wall.size.0 + cx) == Some(&Cell::Wall)
    };
    let step = ((corr.cam_w / 80).max(1)) as usize;
    let tol = f64::from(corr.proj_w.max(corr.proj_h)) * 0.006;
    let mut readings = 0usize;
    let mut inliers = 0usize;
    let mut sq_sum = 0.0_f64;
    for y in (0..corr.cam_h as usize).step_by(step) {
        for x in (0..corr.cam_w as usize).step_by(step) {
            let Some(p) = corr.get(x as u32, y as u32).filter(|_| is_wall(x, y)) else {
                continue;
            };
            readings += 1;
            let cam = Vec2::new(x as f64 + 0.5, y as f64 + 0.5);
            if let Some(mapped) = wall.to_projector(cam) {
                let d = mapped.distance(p);
                if d.is_finite() && d <= tol {
                    inliers += 1;
                    sq_sum += d * d;
                }
            }
        }
    }
    if readings == 0 || inliers == 0 {
        return None;
    }
    let share_fitting = inliers as f64 / readings as f64;
    let error_px = (sq_sum / inliers as f64).sqrt();
    let flat = (share_fitting / (1.0 + error_px * 0.25)).clamp(0.0, 1.0);
    Some(PlaneFit {
        map: wall.map.matrix().0,
        error_px,
        readings,
        share_fitting,
        flat,
    })
}

pub(super) fn fit_plane_in_projector_polygon(
    corr: &Correspondence,
    poly: &[Vec2],
) -> Option<PlaneFit> {
    if poly.len() < 3 || corr.cam_w == 0 || corr.cam_h == 0 {
        return None;
    }
    let step = ((corr.cam_w / 120).max(1)) as usize;
    let mut pairs = Vec::new();
    for y in (0..corr.cam_h as usize).step_by(step) {
        for x in (0..corr.cam_w as usize).step_by(step) {
            if let Some(proj) = corr.get(x as u32, y as u32) {
                if point_in_polygon(proj, poly) {
                    pairs.push((Vec2::new(x as f64 + 0.5, y as f64 + 0.5), proj));
                }
            }
        }
    }
    fit_plane_pairs(&pairs)
}

pub(super) fn measure_edge_hints(
    poly: &[Vec2],
    prep: Option<&Prepared>,
    corr: &Correspondence,
    pw: f64,
    ph: f64,
    source_name: &str,
) -> Vec<EdgeHint> {
    let n = poly.len();
    let mut hints = Vec::with_capacity(n);
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let on_border = (a.x <= 2.0 && b.x <= 2.0)
            || (a.y <= 2.0 && b.y <= 2.0)
            || (a.x >= pw - 2.0 && b.x >= pw - 2.0)
            || (a.y >= ph - 2.0 && b.y >= ph - 2.0);
        let seen = prep.map_or(0.5, |p| edge_gradient_fraction(p, a, b));
        let kind = if on_border {
            LineKind::Frame
        } else if has_depth_step(corr, a, b) {
            LineKind::Step
        } else {
            LineKind::Colour
        };
        let from = if seen > 0.05 {
            vec![source_name.to_string()]
        } else {
            Vec::new()
        };
        hints.push(EdgeHint {
            kind,
            seen,
            from,
            behind: None,
        });
    }
    hints
}

fn edge_gradient_fraction(prep: &Prepared, a: Vec2, b: Vec2) -> f64 {
    let len = a.distance(b);
    if len < 2.0 {
        return 0.0;
    }
    let samples = (len / 2.0).ceil().clamp(4.0, 24.0) as usize;
    let d = (b - a) * (1.0 / len);
    let n = Vec2::new(-d.y, d.x);
    let mut hit = 0usize;
    for k in 0..samples {
        let t = (k as f64 + 0.5) / samples as f64;
        let p = a.lerp(b, t);
        let mut best = 0.0_f64;
        for off in [-1.5, -0.5, 0.0, 0.5, 1.5] {
            let (gx, gy) = prep.gradient_at(p + n * off);
            best = best.max((gx * n.x + gy * n.y).abs());
        }
        if best >= 12.0 {
            hit += 1;
        }
    }
    hit as f64 / samples as f64
}

fn has_depth_step(corr: &Correspondence, a: Vec2, b: Vec2) -> bool {
    let mid = a.lerp(b, 0.5);
    let d = b - a;
    let len = d.length();
    if len < 4.0 {
        return false;
    }
    let n = Vec2::new(-d.y / len, d.x / len);
    let left = mid + n * 4.0;
    let right = mid - n * 4.0;
    let mut count = 0usize;
    let step = ((corr.cam_w / 100).max(1)) as usize;
    let mut left_pts = Vec::new();
    let mut right_pts = Vec::new();
    for y in (0..corr.cam_h as usize).step_by(step) {
        for x in (0..corr.cam_w as usize).step_by(step) {
            if let Some(p) = corr.get(x as u32, y as u32) {
                if p.distance(left) < 6.0 {
                    left_pts.push((Vec2::new(x as f64, y as f64), p));
                } else if p.distance(right) < 6.0 {
                    right_pts.push((Vec2::new(x as f64, y as f64), p));
                }
                count += 1;
                if count > 4000 && left_pts.len() >= 4 && right_pts.len() >= 4 {
                    break;
                }
            }
        }
    }
    if left_pts.len() < 4 || right_pts.len() < 4 {
        return false;
    }
    let Some(hl) = homography::fit(&left_pts) else {
        return false;
    };
    let Some(hr) = homography::fit(&right_pts) else {
        return false;
    };
    let (Some(ca), Some(cb)) = (hl.unmap(mid), hr.unmap(mid)) else {
        return false;
    };
    let Some(pa) = hr.map(ca) else {
        return false;
    };
    let Some(pb) = hl.map(cb) else {
        return false;
    };
    pa.distance(mid).max(pb.distance(mid)) >= 3.0
}
