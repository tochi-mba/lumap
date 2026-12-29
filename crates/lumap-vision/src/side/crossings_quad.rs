//! Quad corner assembly, two-round corner-excluded side refitting, arc-vs-chamfer
//! classification, and rounded-mask containment complementing [`super::corner`].
//!
//! Reuses [`super::corner::corners_from_quad_sides`] and
//! [`super::corner::measure_corner_rounding`] directly (zero duplication). Always keeps the
//! four extrapolated crossing corners for the warp so perspective stays true even when a real
//! tray, phone, or cushion corner is rounded.

use super::corner::{
    corners_from_quad_sides, measure_corner_rounding, CornerEstimate, CornerOutcome, LineSpec,
};
use lumap_core::geom::Vec2;

/// Spoken/visible label shown when a corner had to be guessed.
pub const CORNER_GUESSED_LABEL: &str = "Corner guessed";
/// Plain recovery prompt shown beside a guessed corner.
pub const DRAG_CORNER_PROMPT: &str = "Drag it to the real corner.";
/// Default exclusion radius (pixels) around each corner during the two-round side refit.
pub const DEFAULT_CORNER_EXCLUDE_PX: f64 = 12.0;
/// Residual RMSE limit (pixels) above which an arc fit is treated as unreliable.
pub const MAX_ARC_FIT_RMSE_PX: f64 = 1.5;

/// Why a corner fell back to its guess instead of an exact line crossing or measured arc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuessReason {
    /// Adjacent sides met at under 15 degrees.
    TooParallel,
    /// Line equations were degenerate or non-finite.
    Degenerate,
    /// Samples around the corner did not match either a tangent arc or a straight cut.
    ArcFitPoor,
}

impl GuessReason {
    /// Plain-language explanation for the row tooltip.
    #[must_use]
    pub const fn plain_message(self) -> &'static str {
        match self {
            Self::TooParallel => "Sides meet too shallowly to cross cleanly.",
            Self::Degenerate => "Could not measure this corner cleanly.",
            Self::ArcFitPoor => "Something may be covering this corner.",
        }
    }
}

/// Classification of one corner of an assembled quad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QuadCornerKind {
    /// Crisp corner where the two fitted sides meet.
    Sharp,
    /// Rounded corner: warp stays at the crossing while a mask rounds the light.
    Rounded {
        /// Measured fillet radius in pixels.
        radius_px: f64,
        /// Measured gap from the sharp crossing to the real curve along the bisector.
        bisector_gap_px: f64,
    },
    /// Straight cut/chamfer fitted the corner samples better than an arc.
    Chamfered {
        /// Length of the straight cut segment in pixels.
        cut_len_px: f64,
        /// Residual RMSE of the straight fit in pixels.
        rmse_px: f64,
    },
    /// Corner fell back to an estimate.
    Guessed {
        /// Why it had to be guessed.
        reason: GuessReason,
    },
}

/// Assembled quad corners with propagated uncertainty and rounding/cut metadata.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadAssembly {
    /// Ordered four corners for the perspective warp.
    pub corners: [Vec2; 4],
    /// Propagated `2 x 2` covariance per corner (`None` when guessed).
    pub covariances: [Option<[[f64; 2]; 2]>; 4],
    /// Major 1-sigma uncertainty semi-axis per corner in pixels (`0.0` when guessed).
    pub sigma_major_px: [f64; 4],
    /// Conditioning factor `1 / sin(angle)` per corner (`f64::INFINITY` when guessed).
    pub conds: [f64; 4],
    /// Classification per corner.
    pub kinds: [QuadCornerKind; 4],
    /// Worst finite `sigma_major_px` across non-guessed corners.
    pub worst_sigma_px: f64,
    /// Worst finite conditioning factor across non-guessed corners.
    pub worst_cond: f64,
    /// True when the four ordered corners form a strictly convex quad.
    pub is_convex: bool,
    /// Mean measured rounding radius if any corner is [`QuadCornerKind::Rounded`].
    pub rounded_radius_px: Option<f64>,
}

impl QuadAssembly {
    /// Corner rounding radii suitable for passing into [`inside_rounded_quad`].
    #[must_use]
    pub fn mask_radii(&self) -> [f64; 4] {
        std::array::from_fn(|i| match self.kinds[i] {
            QuadCornerKind::Rounded { radius_px, .. } => radius_px,
            _ => 0.0,
        })
    }

    /// True if any corner had to be guessed.
    #[must_use]
    pub fn has_guessed_corner(&self) -> bool {
        self.kinds
            .iter()
            .any(|k| matches!(k, QuadCornerKind::Guessed { .. }))
    }

    /// Plain summary label for the Masks & Pins tab when corners are rounded.
    #[must_use]
    pub fn rounding_label(&self) -> Option<String> {
        self.rounded_radius_px
            .map(|r| format!("Rounded corners: {} px (measured)", r.round() as i64))
    }
}

/// Assembles a quad from four ordered fitted sides using [`corners_from_quad_sides`].
///
/// Any corner whose crossing is too parallel or degenerate falls back to `fallback_corners[i]`
/// and is marked [`QuadCornerKind::Guessed`]. When `corner_samples` are provided, each crossed
/// corner is classified as sharp, rounded, chamfered, or poor-fit guessed.
#[must_use]
pub fn assemble_quad_from_sides(
    sides: &[LineSpec; 4],
    fallback_corners: &[Vec2; 4],
    corner_samples: Option<&[&[Vec2]; 4]>,
) -> QuadAssembly {
    let outcomes = corners_from_quad_sides(sides);
    let mut corners = *fallback_corners;
    let mut covariances = [None; 4];
    let mut sigma_major_px = [0.0; 4];
    let mut conds = [f64::INFINITY; 4];
    let mut kinds = [QuadCornerKind::Sharp; 4];
    let mut worst_sigma_px = 0.0f64;
    let mut worst_cond = 1.0f64;
    let mut round_sum = 0.0f64;
    let mut round_n = 0usize;

    for i in 0..4 {
        match outcomes[i] {
            CornerOutcome::Crossed(est) => {
                corners[i] = est.point;
                covariances[i] = Some(est.cov);
                sigma_major_px[i] = est.sigma_major_px;
                conds[i] = est.cond;
                worst_sigma_px = worst_sigma_px.max(est.sigma_major_px);
                worst_cond = worst_cond.max(est.cond);
                if let Some(samples) = corner_samples.map(|s| s[i]) {
                    let prev_side = &sides[(i + 3) % 4];
                    let next_side = &sides[i];
                    kinds[i] = classify_corner_tip(est, prev_side, next_side, samples);
                    if let QuadCornerKind::Rounded { radius_px, .. } = kinds[i] {
                        round_sum += radius_px;
                        round_n += 1;
                    }
                }
            }
            CornerOutcome::TooParallel { .. } => {
                kinds[i] = QuadCornerKind::Guessed {
                    reason: GuessReason::TooParallel,
                };
            }
            CornerOutcome::Degenerate => {
                kinds[i] = QuadCornerKind::Guessed {
                    reason: GuessReason::Degenerate,
                };
            }
        }
    }
    let is_convex = quad_is_convex(&corners);
    let rounded_radius_px = (round_n > 0).then(|| round_sum / round_n as f64);
    QuadAssembly {
        corners,
        covariances,
        sigma_major_px,
        conds,
        kinds,
        worst_sigma_px,
        worst_cond,
        is_convex,
        rounded_radius_px,
    }
}

/// Fits a total-least-squares [`LineSpec`] to `points`, propagating residual variance into
/// `(var_angle, var_offset)`.
#[must_use]
pub fn fit_line_tls(points: &[Vec2]) -> Option<LineSpec> {
    let valid: Vec<Vec2> = points.iter().copied().filter(|p| p.is_finite()).collect();
    if valid.len() < 2 {
        return None;
    }
    let n = valid.len() as f64;
    let cx = valid.iter().map(|p| p.x).sum::<f64>() / n;
    let cy = valid.iter().map(|p| p.y).sum::<f64>() / n;
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for p in &valid {
        let dx = p.x - cx;
        let dy = p.y - cy;
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    if sxx + syy < 1e-12 {
        return None;
    }
    // Smallest eigenvector of the 2x2 covariance gives the unit normal.
    let theta = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let dir = Vec2::new(theta.cos(), theta.sin());
    let normal = Vec2::new(-dir.y, dir.x);
    let offset = normal.dot(Vec2::new(cx, cy));
    let mut rss = 0.0;
    for p in &valid {
        let r = normal.dot(*p) - offset;
        rss += r * r;
    }
    let dof = (valid.len().saturating_sub(2)).max(1) as f64;
    let sigma2 = (rss / dof).max(0.0);
    let span2 = (0.5 * (sxx + syy) + 0.5 * (sxx - syy).hypot(2.0 * sxy)).max(1.0);
    Some(LineSpec {
        angle: normal.y.atan2(normal.x),
        offset,
        var_angle: sigma2 / span2,
        var_offset: sigma2 / n,
    })
}

/// Performs two-round side refitting, excluding edge samples within `exclude_radius_px` of
/// each solved corner crossing on every round.
#[must_use]
pub fn refit_sides_excluding_corners(
    side_samples: &[&[Vec2]; 4],
    exclude_radius_px: f64,
) -> Option<[LineSpec; 4]> {
    let radius = if exclude_radius_px.is_finite() && exclude_radius_px >= 0.0 {
        exclude_radius_px
    } else {
        DEFAULT_CORNER_EXCLUDE_PX
    };
    let mut sides = [
        fit_line_tls(side_samples[0])?,
        fit_line_tls(side_samples[1])?,
        fit_line_tls(side_samples[2])?,
        fit_line_tls(side_samples[3])?,
    ];
    for _ in 0..2 {
        let outcomes = corners_from_quad_sides(&sides);
        for s in 0..4 {
            let c_start = match outcomes[s] {
                CornerOutcome::Crossed(est) => Some(est.point),
                _ => None,
            };
            let c_end = match outcomes[(s + 1) % 4] {
                CornerOutcome::Crossed(est) => Some(est.point),
                _ => None,
            };
            let kept: Vec<Vec2> = side_samples[s]
                .iter()
                .copied()
                .filter(|p| {
                    let far_a = c_start.is_none_or(|c| p.distance(c) >= radius);
                    let far_b = c_end.is_none_or(|c| p.distance(c) >= radius);
                    far_a && far_b
                })
                .collect();
            if let Some(refitted) = fit_line_tls(&kept) {
                sides[s] = refitted;
            }
        }
    }
    Some(sides)
}

struct CornerFillet {
    u1: Vec2,
    u2: Vec2,
    touch_dist: f64,
    centre: Vec2,
    radius: f64,
}

/// Computes the inscribed circular fillet tangent to both sides meeting at `corners[i]`.
/// Clamps `touch_dist` to at most half the shorter adjacent side so large radii never invert.
fn corner_fillet(corners: &[Vec2; 4], i: usize, raw_r: f64) -> Option<CornerFillet> {
    if !raw_r.is_finite() || raw_r <= 0.0 {
        return None;
    }
    let c = corners[i];
    let d_prev = corners[(i + 3) % 4] - c;
    let d_next = corners[(i + 1) % 4] - c;
    let l_prev = d_prev.length();
    let l_next = d_next.length();
    if l_prev < 1e-6 || l_next < 1e-6 {
        return None;
    }
    let u1 = d_prev * (1.0 / l_prev);
    let u2 = d_next * (1.0 / l_next);
    let cos_a = u1.dot(u2).clamp(-0.9999, 0.9999);
    let half_a = 0.5 * cos_a.acos();
    let sin_h = half_a.sin();
    let tan_h = half_a.tan();
    if sin_h < 1e-6 || tan_h < 1e-6 {
        return None;
    }
    let max_touch = 0.5 * l_prev.min(l_next);
    let radius = raw_r.min(max_touch * tan_h);
    let touch_dist = radius / tan_h;
    let bisector = u1 + u2;
    let blen = bisector.length();
    if blen < 1e-6 {
        return None;
    }
    let centre = c + bisector * (radius / (sin_h * blen));
    Some(CornerFillet {
        u1,
        u2,
        touch_dist,
        centre,
        radius,
    })
}

/// Returns `true` if `point` lies inside the convex quad `corners` and outside every rounded
/// corner's tangent quarter-circle fillet defined by `radii_px`.
#[must_use]
pub fn inside_rounded_quad(point: Vec2, corners: &[Vec2; 4], radii_px: &[f64; 4]) -> bool {
    if !point.is_finite() || !quad_is_convex(corners) {
        return false;
    }
    let sign = if signed_quad_winding(corners) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    for i in 0..4 {
        let a = corners[i];
        let edge = corners[(i + 1) % 4] - a;
        let rel = point - a;
        if (edge.x * rel.y - edge.y * rel.x) * sign < -1e-9 {
            return false;
        }
    }
    for i in 0..4 {
        let Some(fillet) = corner_fillet(corners, i, radii_px[i]) else {
            continue;
        };
        let p_rel = point - corners[i];
        if p_rel.dot(fillet.u1) < fillet.touch_dist
            && p_rel.dot(fillet.u2) < fillet.touch_dist
            && point.distance(fillet.centre) > fillet.radius
        {
            return false;
        }
    }
    true
}

/// Builds a closed polygon tracing the convex quad `corners` with inscribed circular fillet arcs
/// for any positive entry in `radii_px`. Because the arc vertices lie on the circle itself, a
/// window mask built from this polygon lights no pixel outside the rounded boundary.
#[must_use]
pub fn rounded_quad_outline(
    corners: &[Vec2; 4],
    radii_px: &[f64; 4],
    arc_steps: usize,
) -> Vec<Vec2> {
    if !quad_is_convex(corners) {
        return corners.to_vec();
    }
    let steps = arc_steps.max(2);
    let mut out = Vec::with_capacity(4 * (steps + 1));
    for i in 0..4 {
        let c = corners[i];
        let Some(fillet) = corner_fillet(corners, i, radii_px[i]) else {
            out.push(c);
            continue;
        };
        let t1 = c + fillet.u1 * fillet.touch_dist;
        let t2 = c + fillet.u2 * fillet.touch_dist;
        let a1 = (t1.y - fillet.centre.y).atan2(t1.x - fillet.centre.x);
        let a2 = (t2.y - fillet.centre.y).atan2(t2.x - fillet.centre.x);
        let mut da = a2 - a1;
        while da > std::f64::consts::PI {
            da -= std::f64::consts::TAU;
        }
        while da < -std::f64::consts::PI {
            da += std::f64::consts::TAU;
        }
        for k in 0..=steps {
            let angle = a1 + da * (k as f64 / steps as f64);
            out.push(Vec2::new(
                fillet.centre.x + angle.cos() * fillet.radius,
                fillet.centre.y + angle.sin() * fillet.radius,
            ));
        }
    }
    out
}

fn classify_corner_tip(
    est: CornerEstimate,
    prev_side: &LineSpec,
    next_side: &LineSpec,
    samples: &[Vec2],
) -> QuadCornerKind {
    if samples.len() < 3 {
        return QuadCornerKind::Sharp;
    }
    // Determine interior bisector direction pointing toward the centroid of samples.
    let n = samples.len() as f64;
    let mean = Vec2::new(
        samples.iter().map(|p| p.x).sum::<f64>() / n,
        samples.iter().map(|p| p.y).sum::<f64>() / n,
    );
    let to_mean = mean - est.point;
    let d1 = orient_towards(prev_side.dir(), to_mean);
    let d2 = orient_towards(next_side.dir(), to_mean);
    let bis_raw = d1 + d2;
    let blen = bis_raw.length();
    if blen < 1e-6 {
        return QuadCornerKind::Sharp;
    }
    let bisector = bis_raw * (1.0 / blen);
    let interior_deg = (d1.dot(d2).clamp(-1.0, 1.0)).acos().to_degrees();
    let gap = samples
        .iter()
        .map(|p| (*p - est.point).dot(bisector))
        .fold(f64::INFINITY, f64::min)
        .max(0.0);

    let Some(radius_px) = measure_corner_rounding(interior_deg, gap, est.sigma_major_px) else {
        return QuadCornerKind::Sharp;
    };
    let half_rad = (interior_deg * 0.5).to_radians();
    let sin_h = half_rad.sin();
    let centre = est.point + bisector * (radius_px / sin_h.max(1e-6));
    let arc_rmse = (samples
        .iter()
        .map(|p| {
            let e = p.distance(centre) - radius_px;
            e * e
        })
        .sum::<f64>()
        / n)
        .sqrt();
    let (chamfer_rmse, cut_len_px) = chamfer_fit(samples);
    if chamfer_rmse + 0.15 < arc_rmse && chamfer_rmse <= MAX_ARC_FIT_RMSE_PX {
        QuadCornerKind::Chamfered {
            cut_len_px,
            rmse_px: chamfer_rmse,
        }
    } else if arc_rmse <= MAX_ARC_FIT_RMSE_PX {
        QuadCornerKind::Rounded {
            radius_px,
            bisector_gap_px: gap,
        }
    } else {
        QuadCornerKind::Guessed {
            reason: GuessReason::ArcFitPoor,
        }
    }
}

fn orient_towards(dir: Vec2, target: Vec2) -> Vec2 {
    if dir.dot(target) >= 0.0 {
        dir
    } else {
        dir * -1.0
    }
}

fn chamfer_fit(samples: &[Vec2]) -> (f64, f64) {
    let Some(line) = fit_line_tls(samples) else {
        return (f64::INFINITY, 0.0);
    };
    let n = line.normal();
    let d = line.dir();
    let (mut t_min, mut t_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut rss = 0.0;
    for p in samples {
        let r = n.dot(*p) - line.offset;
        rss += r * r;
        let t = d.dot(*p);
        t_min = t_min.min(t);
        t_max = t_max.max(t);
    }
    let rmse = (rss / samples.len().max(1) as f64).sqrt();
    (rmse, (t_max - t_min).max(0.0))
}

fn signed_quad_winding(c: &[Vec2; 4]) -> f64 {
    let mut sum = 0.0;
    for i in 0..4 {
        let a = c[i];
        let b = c[(i + 1) % 4];
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum
}

fn quad_is_convex(c: &[Vec2; 4]) -> bool {
    if c.iter().any(|p| !p.is_finite()) {
        return false;
    }
    let (mut pos, mut neg) = (false, false);
    for i in 0..4 {
        let a = c[i];
        let b = c[(i + 1) % 4];
        let d = c[(i + 2) % 4];
        let e1 = b - a;
        let e2 = d - b;
        let cross = e1.x * e2.y - e1.y * e2.x;
        if cross > 1e-6 {
            pos = true;
        } else if cross < -1e-6 {
            neg = true;
        }
    }
    pos != neg
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn line_pts(a: Vec2, b: Vec2, count: usize) -> Vec<Vec2> {
        (0..count)
            .map(|i| a.lerp(b, i as f64 / (count - 1) as f64))
            .collect()
    }

    #[test]
    fn two_round_refit_ignores_rounded_corner_samples_and_recovers_crossings() {
        // 100x80 box whose corners are rounded by r = 10 px.
        let r = 10.0;
        let mut top = line_pts(Vec2::new(r, 0.0), Vec2::new(100.0 - r, 0.0), 17);
        top.push(Vec2::new(2.0, 4.0)); // pulled-in rounded tip sample
        let mut right = line_pts(Vec2::new(100.0, r), Vec2::new(100.0, 80.0 - r), 13);
        right.push(Vec2::new(96.0, 2.0));
        let bottom = line_pts(Vec2::new(100.0 - r, 80.0), Vec2::new(r, 80.0), 17);
        let left = line_pts(Vec2::new(0.0, 80.0 - r), Vec2::new(0.0, r), 13);

        let sides = refit_sides_excluding_corners(&[&top, &right, &bottom, &left], 11.0)
            .unwrap_or_else(|| panic!("expected valid refitted sides"));
        let fallback = [
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(0.0, 80.0),
        ];
        let quad = assemble_quad_from_sides(&sides, &fallback, None);
        assert!(quad.is_convex);
        assert!(!quad.has_guessed_corner());
        for (got, want) in quad.corners.iter().zip(fallback.iter()) {
            assert!(got.distance(*want) < 0.4, "got {got:?}, want {want:?}");
        }
    }

    #[test]
    fn measures_rounded_corner_and_keeps_crossing_for_warp() {
        let r = 10.0;
        let fallback = [
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 100.0),
            Vec2::new(0.0, 100.0),
        ];
        let sides = [
            LineSpec::from_points(fallback[0], fallback[1], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 0")),
            LineSpec::from_points(fallback[1], fallback[2], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 1")),
            LineSpec::from_points(fallback[2], fallback[3], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 2")),
            LineSpec::from_points(fallback[3], fallback[0], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 3")),
        ];
        let arc_tl: Vec<Vec2> = (0..=8)
            .map(|i| {
                let a = std::f64::consts::PI + (i as f64 / 8.0) * std::f64::consts::FRAC_PI_2;
                Vec2::new(r + a.cos() * r, r + a.sin() * r)
            })
            .collect();
        let empty: [Vec2; 0] = [];
        let quad = assemble_quad_from_sides(
            &sides,
            &fallback,
            Some(&[&arc_tl, &empty, &empty, &empty]),
        );
        assert!(quad.corners[0].distance(Vec2::new(0.0, 0.0)) < 1e-6);
        let QuadCornerKind::Rounded { radius_px, .. } = quad.kinds[0] else {
            panic!("expected Rounded corner, got {:?}", quad.kinds[0]);
        };
        assert!((radius_px - r).abs() < 1.0, "radius={radius_px}, want {r}");
        assert_eq!(quad.rounding_label().as_deref(), Some("Rounded corners: 10 px (measured)"));
    }

    #[test]
    fn straight_chamfer_classified_as_chamfered() {
        let fallback = [
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 100.0),
            Vec2::new(0.0, 100.0),
        ];
        let sides = [
            LineSpec::from_points(fallback[0], fallback[1], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 0")),
            LineSpec::from_points(fallback[1], fallback[2], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 1")),
            LineSpec::from_points(fallback[2], fallback[3], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 2")),
            LineSpec::from_points(fallback[3], fallback[0], 0.0, 0.01)
                .unwrap_or_else(|| panic!("side 3")),
        ];
        let cut = line_pts(Vec2::new(0.0, 12.0), Vec2::new(12.0, 0.0), 9);
        let empty: [Vec2; 0] = [];
        let quad =
            assemble_quad_from_sides(&sides, &fallback, Some(&[&cut, &empty, &empty, &empty]));
        assert!(
            matches!(quad.kinds[0], QuadCornerKind::Chamfered { .. }),
            "expected Chamfered, got {:?}",
            quad.kinds[0]
        );
    }

    #[test]
    fn nearly_parallel_side_marks_corner_guessed_and_uses_fallback() {
        let fallback = [
            Vec2::new(5.0, 5.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(0.0, 80.0),
        ];
        let deg_8 = 8.0_f64.to_radians();
        let sides = [
            LineSpec::from_points(Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), 0.0, 0.04)
                .unwrap_or_else(|| panic!("side 0")),
            LineSpec::from_points(Vec2::new(100.0, 0.0), Vec2::new(100.0, 80.0), 0.0, 0.04)
                .unwrap_or_else(|| panic!("side 1")),
            LineSpec::from_points(Vec2::new(100.0, 80.0), Vec2::new(0.0, 80.0), 0.0, 0.04)
                .unwrap_or_else(|| panic!("side 2")),
            LineSpec::from_points(
                Vec2::new(0.0, 0.0),
                Vec2::new(deg_8.cos() * 80.0, deg_8.sin() * 80.0),
                0.0,
                0.04,
            )
            .unwrap_or_else(|| panic!("side 3")),
        ];
        let quad = assemble_quad_from_sides(&sides, &fallback, None);
        assert!(quad.has_guessed_corner());
        assert_eq!(
            quad.kinds[0],
            QuadCornerKind::Guessed {
                reason: GuessReason::TooParallel
            }
        );
        assert!(quad.corners[0].distance(fallback[0]) < 1e-9);
    }

    #[test]
    fn inside_rounded_quad_lights_no_pixel_outside_fillet() {
        let corners = [
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(0.0, 80.0),
        ];
        let radii = [10.0, 10.0, 10.0, 10.0];
        assert!(inside_rounded_quad(Vec2::new(50.0, 40.0), &corners, &radii));
        assert!(!inside_rounded_quad(Vec2::new(1.0, 1.0), &corners, &radii));
        assert!(!inside_rounded_quad(Vec2::new(99.0, 79.0), &corners, &radii));
        assert!(inside_rounded_quad(Vec2::new(5.0, 5.0), &corners, &radii));
        assert!(!inside_rounded_quad(Vec2::new(-1.0, 40.0), &corners, &radii));
    }

    #[test]
    fn synthetic_boxes_radii_0_to_20_give_tight_corners_and_radii() {
        let fallback = [
            Vec2::new(0.0, 0.0),
            Vec2::new(140.0, 0.0),
            Vec2::new(140.0, 100.0),
            Vec2::new(0.0, 100.0),
        ];
        let arc_samples = |c: Vec2, cx: f64, cy: f64, start: f64, r: f64| -> Vec<Vec2> {
            let eff = r.max(0.0);
            if eff == 0.0 {
                return vec![c; 5];
            }
            (0..=8)
                .map(|i| {
                    let a = start + (i as f64 / 8.0) * std::f64::consts::FRAC_PI_2;
                    Vec2::new(cx + a.cos() * eff, cy + a.sin() * eff)
                })
                .collect()
        };
        for r in [0.0_f64, 0.5, 1.0, 1.4, 2.0, 5.0, 10.0, 15.0, 20.0] {
            let trim = r.max(0.0);
            let top = line_pts(Vec2::new(trim, 0.0), Vec2::new(140.0 - trim, 0.0), 21);
            let right = line_pts(Vec2::new(140.0, trim), Vec2::new(140.0, 100.0 - trim), 17);
            let bottom = line_pts(Vec2::new(140.0 - trim, 100.0), Vec2::new(trim, 100.0), 21);
            let left = line_pts(Vec2::new(0.0, 100.0 - trim), Vec2::new(0.0, trim), 17);
            let sides = refit_sides_excluding_corners(&[&top, &right, &bottom, &left], trim + 1.0)
                .unwrap_or_else(|| panic!("r={r}: expected refitted sides"));
            let c0 = arc_samples(fallback[0], r, r, std::f64::consts::PI, r);
            let c1 = arc_samples(
                fallback[1],
                140.0 - r,
                r,
                -std::f64::consts::FRAC_PI_2,
                r,
            );
            let c2 = arc_samples(fallback[2], 140.0 - r, 100.0 - r, 0.0, r);
            let c3 = arc_samples(
                fallback[3],
                r,
                100.0 - r,
                std::f64::consts::FRAC_PI_2,
                r,
            );
            let quad =
                assemble_quad_from_sides(&sides, &fallback, Some(&[&c0, &c1, &c2, &c3]));
            assert!(quad.is_convex, "r={r}");
            assert!(!quad.has_guessed_corner(), "r={r}: {:?}", quad.kinds);
            for (i, (got, want)) in quad.corners.iter().zip(fallback.iter()).enumerate() {
                assert!(
                    got.distance(*want) < 0.4,
                    "r={r} corner {i}: got {got:?}, want {want:?}"
                );
                if r < 1.5 {
                    assert_eq!(
                        quad.kinds[i],
                        QuadCornerKind::Sharp,
                        "r={r} corner {i} wrongly called round: {:?}",
                        quad.kinds[i]
                    );
                } else {
                    let QuadCornerKind::Rounded { radius_px, .. } = quad.kinds[i] else {
                        panic!("r={r} corner {i}: expected Rounded, got {:?}", quad.kinds[i]);
                    };
                    assert!(
                        (radius_px - r).abs() < 1.0,
                        "r={r} corner {i}: measured {radius_px}"
                    );
                }
            }
        }
    }

    #[test]
    fn rounded_quad_outline_stays_inside_rounded_quad_and_clamps_huge_radii() {
        let corners = [
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(0.0, 80.0),
        ];
        let radii = [0.0, 10.0, 0.0, 20.0];
        let poly = rounded_quad_outline(&corners, &radii, 12);
        assert_eq!(poly.len(), 2 + 2 * 13);
        assert!(poly[0].distance(corners[0]) < 1e-9);
        for p in &poly {
            assert!(
                inside_rounded_quad(*p, &corners, &radii),
                "vertex {p:?} fell outside rounded quad"
            );
        }
        let clamped = rounded_quad_outline(&corners, &[500.0; 4], 8);
        assert!(clamped.iter().all(|p| p.is_finite()));
    }
}
