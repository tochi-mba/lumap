//! Inset-light edge measurement and zero-inset extrapolation.
//!
//! Lighting a surface pulled in by `6` and `14` projector pixels (or `3` and `6` on narrow faces)
//! places the light transition on the object's own plane, eliminating depth-edge bias and colour
//! jumps. For each sample across a side, the linear-light ratio `(A - B) / (A + B)` crosses zero
//! at the light edge; extrapolating `(14 * l6 - 6 * l14) / 8` recovers the true boundary `l0`
//! without needing a scale estimate from the scan.

use lumap_core::geom::Vec2;

/// Standard smaller inset in projector pixels.
pub const INSET_SMALL_PX: f64 = 6.0;
/// Standard larger inset in projector pixels.
pub const INSET_LARGE_PX: f64 = 14.0;
/// Narrow-surface fallback smaller inset in projector pixels.
pub const NARROW_INSET_SMALL_PX: f64 = 3.0;
/// Narrow-surface fallback larger inset in projector pixels.
pub const NARROW_INSET_LARGE_PX: f64 = 6.0;
/// Width threshold below which narrow fallback insets are used (projector pixels).
pub const NARROW_SURFACE_PX: f64 = 40.0;
/// Absolute minimum width supporting inset measurement (projector pixels).
pub const MIN_INSET_WIDTH_PX: f64 = 16.0;

/// Plain-English reason an inset measurement could not be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InsetWhy {
    /// Surface is narrower than [`MIN_INSET_WIDTH_PX`].
    TooNarrow,
    /// `(A - B) / (A + B)` did not cross zero cleanly along the sample line.
    NoCrossing,
    /// Separation between the two inset edges disagreed with the scan's scale.
    ScaleMismatch,
    /// Observed on/off code did not match the surface's assigned code.
    WrongCode,
}

impl InsetWhy {
    /// Plain-English explanation shown in the align sheet.
    #[must_use]
    pub const fn plain(self) -> &'static str {
        match self {
            Self::TooNarrow => "too narrow to check",
            Self::NoCrossing => "edge could not be read",
            Self::ScaleMismatch | Self::WrongCode => "the light fell on something else",
        }
    }
}

/// Measured boundary position from a pair of inset light transitions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InsetReading {
    /// Extrapolated position at zero inset (`l0`), in camera pixels along the sample axis.
    pub edge_pos: f64,
    /// Measured position of the smaller inset edge.
    pub l_small: f64,
    /// Measured position of the larger inset edge.
    pub l_large: f64,
    /// Estimated 1-sigma uncertainty of `edge_pos` after extrapolation amplification.
    pub sigma_px: f64,
    /// True when `|l_large - l_small|` matched the scan scale within `[0.5, 1.5]`.
    pub scale_ok: bool,
}

/// Picks inset distances `(small, large)` for a surface of minimum width `min_width_px`.
#[must_use]
pub fn choose_insets(min_width_px: f64) -> Option<(f64, f64)> {
    if !min_width_px.is_finite() || min_width_px < MIN_INSET_WIDTH_PX {
        None
    } else if min_width_px < NARROW_SURFACE_PX {
        Some((NARROW_INSET_SMALL_PX, NARROW_INSET_LARGE_PX))
    } else {
        Some((INSET_SMALL_PX, INSET_LARGE_PX))
    }
}

/// Shrinks a simple polygon inward by `inset_px` using parallel edge intersections.
#[must_use]
pub fn inset_polygon(poly: &[Vec2], inset_px: f64) -> Option<Vec<Vec2>> {
    let n = poly.len();
    if n < 3 || !inset_px.is_finite() || inset_px < 0.0 {
        return None;
    }
    let area2: f64 = (0..n).map(|i| poly[i].cross(poly[(i + 1) % n])).sum();
    if area2.abs() < 1e-6 {
        return None;
    }
    let turn = if area2 > 0.0 { 1.0 } else { -1.0 };
    let mut lines = Vec::with_capacity(n);
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let d = b - a;
        let len = d.length();
        if len < 1e-6 || !len.is_finite() {
            return None;
        }
        let dir = d.scale(1.0 / len);
        // Inward unit normal for clockwise screen coords (area2 > 0) is (-dir.y, dir.x).
        let inward = Vec2::new(-dir.y, dir.x).scale(turn);
        lines.push((a + inward.scale(inset_px), dir));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p1, d1) = lines[(i + n - 1) % n];
        let (p2, d2) = lines[i];
        let denom = d1.cross(d2);
        if denom.abs() < 1e-6 {
            return None;
        }
        let t = (p2 - p1).cross(d2) / denom;
        let hit = p1 + d1.scale(t);
        if !hit.is_finite() {
            return None;
        }
        out.push(hit);
    }
    let new_area2: f64 = (0..n).map(|i| out[i].cross(out[(i + 1) % n])).sum();
    if new_area2 * area2 <= 1e-6 {
        return None;
    }
    Some(out)
}

/// Finds the linearly interpolated zero crossing of `(A - B) / (A + B)` in linear light after
/// subtracting `black_linear`.
#[must_use]
pub fn zero_crossing(
    a_linear: &[f64],
    b_linear: &[f64],
    black_linear: &[f64],
    positions: &[f64],
) -> Option<f64> {
    let n = positions.len();
    if n < 2 || a_linear.len() != n || b_linear.len() != n || black_linear.len() != n {
        return None;
    }
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..n {
        let a = (a_linear[i] - black_linear[i]).max(0.0);
        let b = (b_linear[i] - black_linear[i]).max(0.0);
        let sum = a + b;
        if sum <= 1e-6 || !sum.is_finite() {
            continue;
        }
        let ratio = (a - b) / sum;
        if let Some((p_pos, p_val)) = prev {
            if p_val.abs() <= 1e-12 {
                return Some(p_pos);
            }
            if (p_val < 0.0 && ratio >= 0.0) || (p_val > 0.0 && ratio <= 0.0) {
                let frac = (-p_val) / (ratio - p_val);
                let hit = p_pos + frac * (positions[i] - p_pos);
                return hit.is_finite().then_some(hit);
            }
        }
        prev = Some((positions[i], ratio));
    }
    None
}

/// Extrapolates two inset edge positions back to zero inset:
/// `l0 = (inset_large * l_small - inset_small * l_large) / (inset_large - inset_small)`.
#[must_use]
pub fn extrapolate_edge(
    l_small: f64,
    l_large: f64,
    inset_small: f64,
    inset_large: f64,
) -> Option<f64> {
    let span = inset_large - inset_small;
    if !(span.is_finite() && span.abs() > 1e-6 && l_small.is_finite() && l_large.is_finite()) {
        return None;
    }
    let l0 = (inset_large * l_small - inset_small * l_large) / span;
    l0.is_finite().then_some(l0)
}

/// Noise amplification factor caused by extrapolating `(inset_small, inset_large)` to zero.
#[must_use]
pub fn noise_amplification(inset_small: f64, inset_large: f64) -> f64 {
    let span = (inset_large - inset_small).abs();
    if span <= 1e-6 {
        return 1.0;
    }
    inset_large.hypot(inset_small) / span
}

/// Verifies that the observed separation between the two inset edges agrees with the scan's
/// local scale within `[0.5, 1.5]`.
#[must_use]
pub fn check_scale_consistency(
    l_small: f64,
    l_large: f64,
    inset_small: f64,
    inset_large: f64,
    cam_px_per_proj_px: f64,
) -> bool {
    let expected = (inset_large - inset_small).abs() * cam_px_per_proj_px;
    if !(expected.is_finite() && expected > 1e-6) {
        return false;
    }
    let observed = (l_large - l_small).abs();
    let ratio = observed / expected;
    (0.5..=1.5).contains(&ratio)
}

/// Combines two measured inset transitions into a verified zero-inset boundary reading.
pub fn measure_inset_pair(
    l_small: Option<f64>,
    l_large: Option<f64>,
    inset_small: f64,
    inset_large: f64,
    cam_px_per_proj_px: f64,
    single_edge_sigma_px: f64,
    code_ok: bool,
) -> Result<InsetReading, InsetWhy> {
    if !code_ok {
        return Err(InsetWhy::WrongCode);
    }
    let (Some(ls), Some(ll)) = (l_small, l_large) else {
        return Err(InsetWhy::NoCrossing);
    };
    let scale_ok = check_scale_consistency(ls, ll, inset_small, inset_large, cam_px_per_proj_px);
    if !scale_ok {
        return Err(InsetWhy::ScaleMismatch);
    }
    let edge_pos =
        extrapolate_edge(ls, ll, inset_small, inset_large).ok_or(InsetWhy::NoCrossing)?;
    let sigma_px = single_edge_sigma_px.max(0.0) * noise_amplification(inset_small, inset_large);
    Ok(InsetReading {
        edge_pos,
        l_small: ls,
        l_large: ll,
        sigma_px,
        scale_ok,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "The fixture requires this detection to succeed."
    )]
    fn choose_and_inset_polygon_shrink_cleanly() {
        assert_eq!(choose_insets(80.0), Some((6.0, 14.0)));
        assert_eq!(choose_insets(30.0), Some((3.0, 6.0)));
        assert_eq!(choose_insets(12.0), None);
        let quad = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(0.0, 80.0),
        ];
        let shrunk = inset_polygon(&quad, 6.0).unwrap();
        assert!((shrunk[0].x - 6.0).abs() < 1e-9);
        assert!((shrunk[0].y - 6.0).abs() < 1e-9);
        assert!((shrunk[2].x - 94.0).abs() < 1e-9);
        assert!((shrunk[2].y - 74.0).abs() < 1e-9);
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "The fixture requires this detection to succeed."
    )]
    fn extrapolation_recovers_depth_edge_within_03px() {
        let positions: Vec<f64> = (0..40).map(|i| f64::from(i) * 0.5).collect();
        let black = vec![0.05; positions.len()];
        let synth = |edge: f64| {
            let a: Vec<f64> = positions
                .iter()
                .map(|&x| 0.05 + 0.8 / (1.0 + (-(x - edge) / 0.5).exp()))
                .collect();
            let b: Vec<f64> = positions
                .iter()
                .map(|&x| 0.05 + 0.8 / (1.0 + ((x - edge) / 0.5).exp()))
                .collect();
            (a, b)
        };
        let true_edge = 5.0_f64;
        let scale = 0.5_f64; // 0.5 camera px per projector px.
        let (a6, b6) = synth(true_edge + 6.0 * scale);
        let (a14, b14) = synth(true_edge + 14.0 * scale);
        let l6 = zero_crossing(&a6, &b6, &black, &positions);
        let l14 = zero_crossing(&a14, &b14, &black, &positions);
        let reading = measure_inset_pair(l6, l14, 6.0, 14.0, scale, 0.02, true).unwrap();
        assert!((reading.edge_pos - true_edge).abs() < 0.3, "{reading:?}");
        assert!((noise_amplification(6.0, 14.0) - 1.9039).abs() < 0.01);

        // Scale mismatch and wrong code reject cleanly.
        assert_eq!(
            measure_inset_pair(Some(8.0), Some(18.0), 6.0, 14.0, scale, 0.02, true),
            Err(InsetWhy::ScaleMismatch)
        );
        assert_eq!(
            measure_inset_pair(l6, l14, 6.0, 14.0, scale, 0.02, false),
            Err(InsetWhy::WrongCode)
        );
    }
}
