//! Tukey-weighted total least squares line fit, slow-curve check, and 3-sigma error bound.
//!
//! Neighbouring stations along a side share blur and compression blocks, so the line's error
//! uses `n_eff = max(inliers / 3, 1)` rather than the raw sample count.

use super::peaks::{Peak, SampledSide};
use super::vote::VotedCandidate;
use crate::side_snap::lines::{Line, Side};
use lumap_core::geom::Vec2;

/// Maximum IRLS rounds for Tukey-weighted total least squares.
const MAX_ROUNDS: usize = 5;
/// Tukey bisquare tuning constant for ~95% Gaussian efficiency.
const TUKEY_C: f64 = 4.685;
/// Minimum robust scale floor in pixels so collinear synthetic lines do not divide by zero.
const MIN_SCALE_PX: f64 = 0.05;
/// Curve check: a quadratic fit must cut weighted SSE by at least one third.
const CURVE_SSE_DROP: f64 = 2.0 / 3.0;
/// Curve check: minimum sag in pixels so sub-pixel rounding noise never marks a straight edge.
const MIN_CURVE_SAG_PX: f64 = 0.4;
/// Minimum `|dir_a x dir_b|` (~3 degrees) for a reliable line intersection.
const MIN_CROSS_SIN: f64 = 0.05;

/// A refined straight line fitted in undistorted camera coordinates with its error bound.
#[derive(Debug, Clone, PartialEq)]
pub struct FittedLine {
    /// Offset from the input side at `t = 0` along `side.out` (undistorted camera pixels).
    pub a: f64,
    /// Offset from the input side at `t = 1` along `side.out` (undistorted camera pixels).
    pub b: f64,
    /// Weighted centroid point on the fitted line (undistorted camera pixels).
    pub point: Vec2,
    /// Unit direction vector pointing from `t = 0` toward `t = 1`.
    pub dir: Vec2,
    /// Share of sampling stations supporting this line (`0..=1`).
    pub support: f64,
    /// Count of inlier stations carrying positive Tukey weight.
    pub inliers: usize,
    /// Median gradient strength across inliers (Sobel units).
    pub strength: f64,
    /// Median peak width across inliers (camera pixels).
    pub width: f64,
    /// `true` when brightness rises going outward along `side.out`.
    pub lighter: bool,
    /// Robust 1-sigma perpendicular scatter of the inlier peaks (camera pixels).
    pub sigma_px: f64,
    /// 3-sigma error bound of the fitted line using `n_eff = max(inliers / 3, 1)`.
    pub error_bound_px: f64,
    /// `true` when a slow quadratic curve beats the straight line cleanly.
    pub curved: bool,
}

impl FittedLine {
    /// Converts this fitted line to the shared [`Line`] summary used by `side_snap`.
    pub fn to_snap_line(&self) -> Line {
        Line {
            a: self.a,
            b: self.b,
            shown: self.support,
            strength: self.strength,
        }
    }

    /// Distance in pixels from the line to `p`.
    pub fn distance(&self, p: Vec2) -> f64 {
        (p - self.point).cross(self.dir).abs()
    }

    /// Signed offset at normalised station `t` along the input side.
    pub fn offset_at(&self, t: f64) -> f64 {
        self.a + (self.b - self.a) * t
    }

    /// Intersection of two fitted lines in undistorted camera coordinates, or `None` when
    /// nearly parallel (within ~3 degrees).
    pub fn intersect(&self, other: &Self) -> Option<Vec2> {
        let turn = self.dir.cross(other.dir);
        if turn.abs() < MIN_CROSS_SIN {
            return None;
        }
        let s = (other.point - self.point).cross(other.dir) / turn;
        let hit = self.point + self.dir.scale(s);
        hit.is_finite().then_some(hit)
    }

    /// Constructs a fallback unmoved line straight from the input `side`.
    pub(crate) fn from_side(side: Side) -> Self {
        let d = side.b - side.a;
        let len = d.length().max(1e-6);
        Self {
            a: 0.0,
            b: 0.0,
            point: side.a.lerp(side.b, 0.5),
            dir: d.scale(1.0 / len),
            support: 0.0,
            inliers: 0,
            strength: 0.0,
            width: 0.0,
            lighter: false,
            sigma_px: 1.0,
            error_bound_px: 3.0,
            curved: false,
        }
    }
}

/// Computes the weighted median absolute value or median of a list.
fn median_abs(vals: &[f64]) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut abs_vals: Vec<f64> = vals.iter().copied().map(f64::abs).collect();
    abs_vals.sort_by(f64::total_cmp);
    abs_vals[abs_vals.len() / 2]
}

/// Weighted total least squares principal axis for 2D points.
fn weighted_tls(pts: &[Vec2], weights: &[f64], ref_dir: Vec2) -> Option<(Vec2, Vec2)> {
    let mut w_sum = 0.0;
    let mut mean = Vec2::ZERO;
    for (&p, &w) in pts.iter().zip(weights) {
        if w > 0.0 {
            w_sum += w;
            mean = mean + p.scale(w);
        }
    }
    if w_sum <= 1e-12 {
        return None;
    }
    mean = mean.scale(1.0 / w_sum);
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for (&p, &w) in pts.iter().zip(weights) {
        if w > 0.0 {
            let d = p - mean;
            sxx += w * d.x * d.x;
            sxy += w * d.x * d.y;
            syy += w * d.y * d.y;
        }
    }
    if sxx + syy <= 1e-12 || !mean.is_finite() {
        return None;
    }
    let angle = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let mut dir = Vec2::new(angle.cos(), angle.sin());
    if dir.dot(ref_dir) < 0.0 {
        dir = dir.scale(-1.0);
    }
    Some((mean, dir))
}

/// Projects a 2D line `(point, dir)` back to normal offset at `t` from `side`.
fn line_offset_at(side: Side, point: Vec2, dir: Vec2, t: f64) -> Option<f64> {
    let anchor = side.a.lerp(side.b, t);
    let denom = side.out.cross(dir);
    if denom.abs() < 1e-6 {
        return None;
    }
    let off = (point - anchor).cross(dir) / denom;
    off.is_finite().then_some(off)
}

/// Checks whether a weighted quadratic curve reduces the residual sum of squares by at least
/// one third with meaningful sag (`>= 0.4 px`).
fn is_slow_curve(alongs: &[f64], residuals: &[f64], weights: &[f64]) -> bool {
    let (mut s0, mut s1, mut s2, mut s3, mut s4) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut y0, mut y1, mut y2) = (0.0, 0.0, 0.0);
    let mut sse_line = 0.0;
    let mut active = 0usize;
    for ((&t, &r), &w) in alongs.iter().zip(residuals).zip(weights) {
        if w <= 0.0 {
            continue;
        }
        active += 1;
        sse_line += w * r * r;
        let u = t - 0.5;
        let u2 = u * u;
        s0 += w;
        s1 += w * u;
        s2 += w * u2;
        s3 += w * u2 * u;
        s4 += w * u2 * u2;
        y0 += w * r;
        y1 += w * u * r;
        y2 += w * u2 * r;
    }
    if active < 8 || sse_line <= 1e-4 * active as f64 {
        return false;
    }
    let Some(c) = solve_3x3([[s0, s1, s2], [s1, s2, s3], [s2, s3, s4]], [y0, y1, y2]) else {
        return false;
    };
    let sag = (0.25 * c[2]).abs();
    if sag < MIN_CURVE_SAG_PX {
        return false;
    }
    let mut sse_quad = 0.0;
    for ((&t, &r), &w) in alongs.iter().zip(residuals).zip(weights) {
        if w <= 0.0 {
            continue;
        }
        let u = t - 0.5;
        let pred = c[0] + c[1] * u + c[2] * u * u;
        let diff = r - pred;
        sse_quad += w * diff * diff;
    }
    sse_quad <= CURVE_SSE_DROP * sse_line
}

/// Solves a small symmetric 3x3 linear system using Cramer's rule.
fn solve_3x3(m: [[f64; 3]; 3], rhs: [f64; 3]) -> Option<[f64; 3]> {
    let det3 = |a: [[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det3(m);
    if d.abs() < 1e-12 || !d.is_finite() {
        return None;
    }
    let replace = |col: usize| {
        let mut copy = m;
        for (row, &val) in copy.iter_mut().zip(&rhs) {
            row[col] = val;
        }
        det3(copy) / d
    };
    let out = [replace(0), replace(1), replace(2)];
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// Refines one [`VotedCandidate`] using up to 5 rounds of Tukey-weighted total least squares,
/// checks for slow curvature, and computes its 3-sigma error bound.
pub fn fit_candidate(sampled: &SampledSide, cand: &VotedCandidate) -> Option<FittedLine> {
    let peaks: Vec<&Peak> = cand
        .peak_indices
        .iter()
        .map(|&i| &sampled.peaks[i])
        .collect();
    if peaks.len() < 4 || sampled.places == 0 {
        return None;
    }
    let side = sampled.side;
    let side_dir = (side.b - side.a).scale(1.0 / sampled.len.max(1e-6));
    let pts: Vec<Vec2> = peaks
        .iter()
        .map(|p| side.a.lerp(side.b, p.along) + side.out.scale(p.offset))
        .collect();
    let alongs: Vec<f64> = peaks.iter().map(|p| p.along).collect();
    let mut weights = vec![1.0f64; pts.len()];
    let mut line = weighted_tls(&pts, &weights, side_dir)?;
    let mut residuals = vec![0.0f64; pts.len()];
    for _ in 0..MAX_ROUNDS {
        for (res, &p) in residuals.iter_mut().zip(&pts) {
            *res = (p - line.0).cross(line.1);
        }
        let scale = (1.4826 * median_abs(&residuals)).max(MIN_SCALE_PX);
        for (w, &r) in weights.iter_mut().zip(&residuals) {
            let u = r / (TUKEY_C * scale);
            *w = if u.abs() < 1.0 {
                let t = 1.0 - u * u;
                t * t
            } else {
                0.0
            };
        }
        let Some(next) = weighted_tls(&pts, &weights, side_dir) else {
            break;
        };
        line = next;
    }
    for (res, &p) in residuals.iter_mut().zip(&pts) {
        *res = (p - line.0).cross(line.1);
    }
    let (mut w_sum, mut w_r2, mut inliers) = (0.0, 0.0, 0usize);
    for (&r, &w) in residuals.iter().zip(&weights) {
        if w > 0.0 {
            inliers += 1;
            w_sum += w;
            w_r2 += w * r * r;
        }
    }
    if inliers < 4 || w_sum <= 1e-12 {
        return None;
    }
    let a = line_offset_at(side, line.0, line.1, 0.0)?;
    let b = line_offset_at(side, line.0, line.1, 1.0)?;
    let sigma_px = (w_r2 / w_sum).sqrt();
    let n_eff = (inliers as f64 / 3.0).max(1.0);
    let error_bound_px = 3.0 * sigma_px / n_eff.sqrt();
    let curved = is_slow_curve(&alongs, &residuals, &weights);
    let support = inliers as f64 / sampled.places as f64;
    Some(FittedLine {
        a,
        b,
        point: line.0,
        dir: line.1,
        support,
        inliers,
        strength: cand.strength,
        width: cand.width,
        lighter: cand.lighter,
        sigma_px,
        error_bound_px,
        curved,
    })
}
