//! Exact homogeneous line-crossing corners (`x = l1 x l2`) with first-order `2 x 2` covariance
//! propagation and optional corner-rounding radius measurement.
//!
//! Refuses crossings whose sides meet under [`MIN_CORNER_ANGLE_DEG`] (15 degrees) so acute
//! grazing intersections never produce wild extrapolated corners.

use lumap_core::geom::Vec2;

/// Minimum crossing angle (degrees) accepted for a corner intersection.
pub const MIN_CORNER_ANGLE_DEG: f64 = 15.0;
/// Minimum corner-rounding radius (pixels) before a corner is considered rounded instead of sharp.
pub const MIN_ROUND_RADIUS_PX: f64 = 1.5;

/// Normal-form line `x*cos(angle) + y*sin(angle) = offset` with parameter variances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineSpec {
    /// Unit normal angle in radians.
    pub angle: f64,
    /// Signed perpendicular offset from the origin along `(cos(angle), sin(angle))`.
    pub offset: f64,
    /// Variance of `angle` (`rad^2`).
    pub var_angle: f64,
    /// Variance of `offset` (`px^2`).
    pub var_offset: f64,
}

impl LineSpec {
    /// Builds a [`LineSpec`] through points `a` and `b` with the given parameter variances.
    #[must_use]
    pub fn from_points(a: Vec2, b: Vec2, var_angle: f64, var_offset: f64) -> Option<Self> {
        let d = b - a;
        let len = d.length();
        if !len.is_finite() || len < 1e-9 || !a.is_finite() || !b.is_finite() {
            return None;
        }
        let n = Vec2::new(-d.y / len, d.x / len);
        Some(Self {
            angle: n.y.atan2(n.x),
            offset: n.dot(a),
            var_angle: var_angle.max(0.0),
            var_offset: var_offset.max(0.0),
        })
    }

    /// Homogeneous line vector `[cos(angle), sin(angle), -offset]`.
    #[must_use]
    pub fn homogeneous(&self) -> [f64; 3] {
        [self.angle.cos(), self.angle.sin(), -self.offset]
    }

    /// Unit tangent direction along the line.
    #[must_use]
    pub fn dir(&self) -> Vec2 {
        Vec2::new(-self.angle.sin(), self.angle.cos())
    }

    /// Unit normal vector perpendicular to the line.
    #[must_use]
    pub fn normal(&self) -> Vec2 {
        Vec2::new(self.angle.cos(), self.angle.sin())
    }
}

/// Solved corner position with propagated `2 x 2` covariance and conditioning metrics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerEstimate {
    /// Crossing point in the lines' coordinate frame.
    pub point: Vec2,
    /// First-order `2 x 2` position covariance `[[cxx, cxy], [cxy, cyy]]` (`px^2`).
    pub cov: [[f64; 2]; 2],
    /// Major semi-axis of the 1-sigma uncertainty ellipse (pixels).
    pub sigma_major_px: f64,
    /// Minor semi-axis of the 1-sigma uncertainty ellipse (pixels).
    pub sigma_minor_px: f64,
    /// Acute crossing angle between the two lines (`0..=90` degrees).
    pub angle_deg: f64,
    /// Conditioning factor `1 / sin(angle)`.
    pub cond: f64,
    /// Optional measured rounding radius in pixels (`None` for sharp corners).
    pub rounded_radius_px: Option<f64>,
}

/// Outcome of solving a corner crossing from two fitted lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CornerOutcome {
    /// Well-conditioned corner intersection with uncertainty ellipse.
    Crossed(CornerEstimate),
    /// Sides meet too shallowly (`< 15` degrees) to trust the extrapolated crossing.
    TooParallel {
        /// Acute angle between the two lines in degrees.
        angle_deg: f64,
    },
    /// Inputs were non-finite or collapsed to zero determinant.
    Degenerate,
}

/// Returns the absolute angular error in degrees between `(l1, l2)` and `target_deg`.
#[must_use]
pub fn angle_error_deg(l1: &LineSpec, l2: &LineSpec, target_deg: f64) -> f64 {
    let cos = l1.normal().dot(l2.normal()).abs().clamp(0.0, 1.0);
    let acute_deg = cos.acos().to_degrees();
    let target_acute = target_deg
        .rem_euclid(180.0)
        .min(180.0 - target_deg.rem_euclid(180.0));
    (acute_deg - target_acute).abs()
}

/// Computes the exact homogeneous crossing `x = l1 x l2` and propagates both lines'
/// `(angle, offset)` variances to a `2 x 2` corner covariance matrix.
#[must_use]
pub fn intersect_lines_with_cov(l1: &LineSpec, l2: &LineSpec) -> CornerOutcome {
    if !(l1.angle.is_finite()
        && l1.offset.is_finite()
        && l2.angle.is_finite()
        && l2.offset.is_finite()
        && l1.var_angle.is_finite()
        && l1.var_offset.is_finite()
        && l2.var_angle.is_finite()
        && l2.var_offset.is_finite())
    {
        return CornerOutcome::Degenerate;
    }
    let a = l1.homogeneous();
    let b = l2.homogeneous();
    let hx = a[1] * b[2] - a[2] * b[1];
    let hy = a[2] * b[0] - a[0] * b[2];
    let hw = a[0] * b[1] - a[1] * b[0];
    let sin_angle = hw.abs().clamp(0.0, 1.0);
    let angle_deg = sin_angle.asin().to_degrees();
    if angle_deg < MIN_CORNER_ANGLE_DEG {
        return CornerOutcome::TooParallel { angle_deg };
    }
    if hw.abs() < 1e-12 || !hx.is_finite() || !hy.is_finite() {
        return CornerOutcome::Degenerate;
    }
    let point = Vec2::new(hx / hw, hy / hw);
    if !point.is_finite() {
        return CornerOutcome::Degenerate;
    }
    // First-order covariance propagation for N dp = e where e_i = dd_i - (t_i . p) da_i.
    let s1 = l1.dir().dot(point);
    let s2 = l2.dir().dot(point);
    let v1 = l1.var_offset.max(0.0) + s1 * s1 * l1.var_angle.max(0.0);
    let v2 = l2.var_offset.max(0.0) + s2 * s2 * l2.var_angle.max(0.0);
    // Inverse of [[a0, a1], [b0, b1]] is (1/hw) * [[b1, -a1], [-b0, a0]].
    let inv = 1.0 / hw;
    let (m00, m01) = (b[1] * inv, -a[1] * inv);
    let (m10, m11) = (-b[0] * inv, a[0] * inv);
    let c00 = m00 * m00 * v1 + m01 * m01 * v2;
    let c01 = m00 * m10 * v1 + m01 * m11 * v2;
    let c11 = m10 * m10 * v1 + m11 * m11 * v2;
    let mid = 0.5 * (c00 + c11);
    let half_diff = 0.5 * (c00 - c11).hypot(2.0 * c01);
    let sigma_major_px = (mid + half_diff).max(0.0).sqrt();
    let sigma_minor_px = (mid - half_diff).max(0.0).sqrt();
    CornerOutcome::Crossed(CornerEstimate {
        point,
        cov: [[c00, c01], [c01, c11]],
        sigma_major_px,
        sigma_minor_px,
        angle_deg,
        cond: 1.0 / sin_angle.max(1e-6),
        rounded_radius_px: None,
    })
}

/// Computes the four corner crossings for a quad's ordered sides `[0, 1, 2, 3]` where corner `i`
/// is the intersection of side `(i + 3) % 4` and side `i`.
#[must_use]
pub fn corners_from_quad_sides(sides: &[LineSpec; 4]) -> [CornerOutcome; 4] {
    [
        intersect_lines_with_cov(&sides[3], &sides[0]),
        intersect_lines_with_cov(&sides[0], &sides[1]),
        intersect_lines_with_cov(&sides[1], &sides[2]),
        intersect_lines_with_cov(&sides[2], &sides[3]),
    ]
}

/// Measures a corner's rounding radius from the bisector gap `g` between the crossing and the
/// real curved edge (`r = g / (1/sin(angle/2) - 1)`, about `2.41 g` at 90 degrees).
///
/// Returns `None` when the radius is under [`MIN_ROUND_RADIUS_PX`] (1.5 px) or under twice its
/// propagated uncertainty (sharp corner).
#[must_use]
pub fn measure_corner_rounding(
    interior_angle_deg: f64,
    bisector_gap_px: f64,
    gap_sigma_px: f64,
) -> Option<f64> {
    if !(interior_angle_deg.is_finite()
        && bisector_gap_px.is_finite()
        && gap_sigma_px.is_finite()
        && interior_angle_deg >= MIN_CORNER_ANGLE_DEG
        && interior_angle_deg < 179.0
        && bisector_gap_px > 0.0)
    {
        return None;
    }
    let half_rad = (interior_angle_deg * 0.5).to_radians();
    let denom = (1.0 / half_rad.sin()) - 1.0;
    if denom <= 1e-6 {
        return None;
    }
    let r = bisector_gap_px / denom;
    let r_sigma = gap_sigma_px.max(0.0) / denom;
    (r >= MIN_ROUND_RADIUS_PX && r >= 2.0 * r_sigma).then_some(r)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_corners_exact_with_propagated_sigma_and_rounding() {
        let v_off = 0.2_f64 * 0.2_f64;
        let sides = [
            LineSpec::from_points(Vec2::new(20.0, 30.0), Vec2::new(140.0, 30.0), 0.0, v_off)
                .unwrap(),
            LineSpec::from_points(Vec2::new(140.0, 30.0), Vec2::new(140.0, 110.0), 0.0, v_off)
                .unwrap(),
            LineSpec::from_points(Vec2::new(140.0, 110.0), Vec2::new(20.0, 110.0), 0.0, v_off)
                .unwrap(),
            LineSpec::from_points(Vec2::new(20.0, 110.0), Vec2::new(20.0, 30.0), 0.0, v_off)
                .unwrap(),
        ];
        let want = [
            Vec2::new(20.0, 30.0),
            Vec2::new(140.0, 30.0),
            Vec2::new(140.0, 110.0),
            Vec2::new(20.0, 110.0),
        ];
        let corners = corners_from_quad_sides(&sides);
        for (c, w) in corners.into_iter().zip(want) {
            let CornerOutcome::Crossed(est) = c else {
                panic!("expected Crossed corner");
            };
            assert!(est.point.distance(w) < 1e-6);
            assert!((est.angle_deg - 90.0).abs() < 1e-6);
            assert!((est.sigma_major_px - 0.2).abs() < 1e-6);
            assert!((est.sigma_minor_px - 0.2).abs() < 1e-6);
            let total_rms = est.sigma_major_px.hypot(est.sigma_minor_px);
            assert!((total_rms - 0.282_842_7).abs() < 1e-4);
        }
        assert!(angle_error_deg(&sides[0], &sides[1], 90.0) < 1e-6);
        assert!(angle_error_deg(&sides[0], &sides[2], 0.0) < 1e-6);

        // Rounding check: at 90 deg, gap = 4.1421 px -> radius ~ 10.0 px.
        let r = measure_corner_rounding(90.0, 4.142_135_6, 0.1).unwrap();
        assert!((r - 10.0).abs() < 1e-3);
        // Sharp corner stays None.
        assert!(measure_corner_rounding(90.0, 0.3, 0.2).is_none());
    }

    #[test]
    fn slanted_perspective_quad_and_acute_conditioning() {
        let v_off = 0.2_f64 * 0.2_f64;
        let l_horiz =
            LineSpec::from_points(Vec2::new(0.0, 50.0), Vec2::new(200.0, 50.0), 0.0, v_off)
                .unwrap();
        let angle_30 = 30.0_f64.to_radians();
        let l_30 = LineSpec::from_points(
            Vec2::new(40.0, 50.0),
            Vec2::new(40.0 + angle_30.cos() * 100.0, 50.0 + angle_30.sin() * 100.0),
            0.0,
            v_off,
        )
        .unwrap();
        let CornerOutcome::Crossed(est) = intersect_lines_with_cov(&l_horiz, &l_30) else {
            panic!("expected 30 deg corner to cross");
        };
        assert!(est.point.distance(Vec2::new(40.0, 50.0)) < 1e-6);
        assert!((est.angle_deg - 30.0).abs() < 1e-5);
        assert!((est.cond - 2.0).abs() < 1e-5);
        assert!(
            est.sigma_major_px > 0.5,
            "expected amplified major sigma: {est:?}"
        );
    }

    #[test]
    fn nearly_parallel_sides_are_refused() {
        let l1 =
            LineSpec::from_points(Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), 0.0, 0.04).unwrap();
        let deg_10 = 10.0_f64.to_radians();
        let l2 = LineSpec::from_points(
            Vec2::new(0.0, 0.0),
            Vec2::new(deg_10.cos() * 100.0, deg_10.sin() * 100.0),
            0.0,
            0.04,
        )
        .unwrap();
        let CornerOutcome::TooParallel { angle_deg } = intersect_lines_with_cov(&l1, &l2) else {
            panic!("expected TooParallel");
        };
        assert!((angle_deg - 10.0).abs() < 1e-5);
    }
}
