//! Inset-light edge measurement and zero-inset extrapolation.
//!
//! Lighting a surface pulled in by `6` and `14` projector pixels (or `3` and `6` on narrow faces)
//! places the light transition on the object's own plane, eliminating depth-edge bias and colour
//! jumps. For each sample across a side, the linear-light ratio `(A - B) / (A + B)` crosses zero
//! at the light edge; extrapolating `(14 * l6 - 6 * l14) / 8` recovers the true boundary `l0`
//! without needing a scale estimate from the scan.

use super::code::{AreaBounds, CodePlan};
use crate::image::{Gray, Rgba};
use crate::response::CameraResponse;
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

/// Minimum exposure-safe lit level offset above base grey.
const MIN_LIT_CONTRAST: u8 = 24;
/// Highest lit level used for inset checks (never full white).
const MAX_LIT_LEVEL: u8 = 220;
/// Default lit level when the scan does not specify one.
pub const DEFAULT_LIT_LEVEL: u8 = 180;
/// Default dim base level keeping the phone's exposure steady.
pub const DEFAULT_BASE_LEVEL: u8 = 40;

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

/// Returns the smallest projected width of `poly` (projector pixels), testing both world axes
/// and every edge normal so rotated thin strips are accurately recognized as narrow.
#[must_use]
pub fn min_width_px(poly: &[Vec2]) -> f64 {
    if poly.len() < 3 || poly.iter().any(|p| !p.is_finite()) {
        return 0.0;
    }
    let span_along = |axis: Vec2| -> f64 {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in poly {
            let v = p.dot(axis);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        hi - lo
    };
    let mut best = span_along(Vec2::new(1.0, 0.0)).min(span_along(Vec2::new(0.0, 1.0)));
    for i in 0..poly.len() {
        let d = poly[(i + 1) % poly.len()] - poly[i];
        let len = d.length();
        if len > 1e-6 && len.is_finite() {
            let normal = Vec2::new(-d.y / len, d.x / len);
            best = best.min(span_along(normal));
        }
    }
    best
}

/// Ray-casting point-in-polygon check (finite-safe).
#[must_use]
pub fn point_in_polygon(p: Vec2, poly: &[Vec2]) -> bool {
    let n = poly.len();
    if n < 3 || !p.is_finite() {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (pi, pj) = (poly[i], poly[j]);
        if (pi.y > p.y) != (pj.y > p.y) {
            let x_cross = (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x;
            if p.x < x_cross {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Converts an 8-bit grey value into linear light using `response` (or gamma 2.2 fallback).
#[must_use]
pub fn to_linear(v: u8, response: Option<&CameraResponse>) -> f64 {
    match response {
        Some(r) => f64::from(r.linearize(v)),
        None => f64::from(CameraResponse::fallback(0, 0.0).linearize(v)),
    }
}

/// Bilinearly samples `img` in linear light (linearizing the 4 texels before interpolating).
#[must_use]
pub fn sample_linear(img: &Gray, p: Vec2, response: Option<&CameraResponse>) -> f64 {
    if img.width == 0 || img.height == 0 || !p.is_finite() {
        return 0.0;
    }
    let fb;
    let curve = if let Some(r) = response {
        r
    } else {
        fb = CameraResponse::fallback(0, 0.0);
        &fb
    };
    let max_x = f64::from(img.width - 1);
    let max_y = f64::from(img.height - 1);
    let x = (p.x - 0.5).clamp(0.0, max_x);
    let y = (p.y - 0.5).clamp(0.0, max_y);
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(img.width - 1), (y0 + 1).min(img.height - 1));
    let (fx, fy) = (x - f64::from(x0), y - f64::from(y0));
    let at = |cx: u32, cy: u32| f64::from(curve.linearize(img.get(cx, cy)));
    let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
    let bot = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
    top * (1.0 - fy) + bot * fy
}

/// Chooses the exposure-safe lit level for coded inset checks (never full white).
#[must_use]
pub fn lit_level_for_exposure(scan_lit_level: Option<u8>, base_level: u8) -> u8 {
    let raw = scan_lit_level.unwrap_or(DEFAULT_LIT_LEVEL);
    let floor = base_level.saturating_add(MIN_LIT_CONTRAST);
    raw.clamp(floor.min(MAX_LIT_LEVEL), MAX_LIT_LEVEL)
}

/// Halves the contrast above `base_level` for repeating a pair whose face clipped white.
#[must_use]
pub fn half_level(lit_level: u8, base_level: u8) -> u8 {
    let contrast = lit_level.saturating_sub(base_level);
    base_level.saturating_add((contrast / 2).max(1))
}

/// Estimates the zero-inset edge offset for a single-inset surface (1 to 3 colours) using
/// the scan's local `cam_px_per_proj_px` scale.
#[must_use]
pub fn estimate_single_inset_edge(
    l_small: f64,
    inset_small: f64,
    cam_px_per_proj_px: f64,
) -> Option<f64> {
    if !(l_small.is_finite()
        && inset_small.is_finite()
        && cam_px_per_proj_px.is_finite()
        && cam_px_per_proj_px > 0.0)
    {
        return None;
    }
    let l0 = l_small + inset_small * cam_px_per_proj_px;
    l0.is_finite().then_some(l0)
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
        let hit = if denom.abs() < 1e-6 {
            // Collinear consecutive edges: keep the vertex shifted by the shared inward normal.
            p2
        } else {
            let t = (p2 - p1).cross(d2) / denom;
            p1 + d1.scale(t)
        };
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

/// Renders one frame (`inverse = false` for A, `inverse = true` for B) of `pair_idx`.
///
/// Surfaces are respected in stacking order (`z` ascending, higher `z` in front). Inside an
/// area that is lit in `pair_idx`, pixels inside its inset polygon receive `lit_level` in A
/// and `base_level` in B. Everything else receives `base_level` in A and `lit_level` in B, so
/// overall brightness stays nearly constant across the pair.
#[must_use]
pub fn draw_single_coded_frame(
    size: (u32, u32),
    areas: &[AreaBounds],
    plan: &CodePlan,
    pair_idx: usize,
    inverse: bool,
    lit_level: u8,
    base_level: u8,
) -> Gray {
    struct PreparedArea {
        outer: Vec<Vec2>,
        inner: Option<Vec<Vec2>>,
        bbox: [u32; 4],
    }
    let (bg, fg) = if inverse {
        (lit_level, base_level)
    } else {
        (base_level, lit_level)
    };
    let mut out = Gray::from_fn(size.0, size.1, |_, _| bg);
    if size.0 == 0 || size.1 == 0 {
        return out;
    }
    // Prepare front-to-back occlusion records (highest z checked first).
    let mut order: Vec<usize> = (0..areas.len()).collect();
    order.sort_by(|&a, &b| areas[b].z.cmp(&areas[a].z).then_with(|| b.cmp(&a)));
    let prepared: Vec<PreparedArea> = order
        .into_iter()
        .filter_map(|idx| {
            let area = &areas[idx];
            if area.poly.len() < 3 {
                return None;
            }
            let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
            let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for p in &area.poly {
                if !p.is_finite() {
                    return None;
                }
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
            let bx0 = x0.floor().clamp(0.0, f64::from(size.0)) as u32;
            let by0 = y0.floor().clamp(0.0, f64::from(size.1)) as u32;
            let bx1 = x1.ceil().clamp(0.0, f64::from(size.0)) as u32;
            let by1 = y1.ceil().clamp(0.0, f64::from(size.1)) as u32;
            let inner = choose_insets(min_width_px(&area.poly))
                .and_then(|(small, large)| plan.pair_inset_for(idx, pair_idx, small, large))
                .and_then(|inset| inset_polygon(&area.poly, inset));
            Some(PreparedArea {
                outer: area.poly.clone(),
                inner,
                bbox: [bx0, by0, bx1, by1],
            })
        })
        .collect();
    // Union bbox avoids scanning empty projector margins.
    let (mut ux0, mut uy0, mut ux1, mut uy1) = (size.0, size.1, 0u32, 0u32);
    for a in &prepared {
        if a.inner.is_some() {
            ux0 = ux0.min(a.bbox[0]);
            uy0 = uy0.min(a.bbox[1]);
            ux1 = ux1.max(a.bbox[2]);
            uy1 = uy1.max(a.bbox[3]);
        }
    }
    for y in uy0..uy1 {
        let py = f64::from(y) + 0.5;
        for x in ux0..ux1 {
            let p = Vec2::new(f64::from(x) + 0.5, py);
            for a in &prepared {
                if x < a.bbox[0] || x >= a.bbox[2] || y < a.bbox[1] || y >= a.bbox[3] {
                    continue;
                }
                if point_in_polygon(p, &a.outer) {
                    if let Some(inner) = &a.inner {
                        if point_in_polygon(p, inner) {
                            out.set(x, y, fg);
                        }
                    }
                    break;
                }
            }
        }
    }
    out
}

/// Renders both frames `(A, B)` of `pair_idx`.
#[must_use]
pub fn draw_pair_frames(
    size: (u32, u32),
    areas: &[AreaBounds],
    plan: &CodePlan,
    pair_idx: usize,
    lit_level: u8,
    base_level: u8,
) -> (Gray, Gray) {
    (
        draw_single_coded_frame(size, areas, plan, pair_idx, false, lit_level, base_level),
        draw_single_coded_frame(size, areas, plan, pair_idx, true, lit_level, base_level),
    )
}

/// Returns `true` when at least a quarter of sampled pixels inside `area_cam_poly` clip at or
/// above `blown` in `photo`, signalling that this pair should be repeated at half level.
#[must_use]
pub fn has_clipped_face(photo: &Rgba, area_cam_poly: &[Vec2], blown: u8) -> bool {
    if photo.width == 0 || photo.height == 0 || area_cam_poly.len() < 3 {
        return false;
    }
    let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in area_cam_poly {
        if !p.is_finite() {
            return false;
        }
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let gray = Gray::from_rgba(photo);
    let step_x = ((x1 - x0) / 8.0).max(2.0);
    let step_y = ((y1 - y0) / 8.0).max(2.0);
    let mut total = 0usize;
    let mut clipped = 0usize;
    let mut y = y0 + step_y * 0.5;
    while y < y1 {
        let mut x = x0 + step_x * 0.5;
        while x < x1 {
            let p = Vec2::new(x, y);
            if point_in_polygon(p, area_cam_poly) {
                total += 1;
                if gray.sample(p.x, p.y) >= f64::from(blown) {
                    clipped += 1;
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    total > 0 && clipped * 4 >= total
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

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "The fixture requires this detection to succeed."
    )]
    fn rotated_strip_collinear_inset_and_single_inset_fallback() {
        // Rotated 20x100 strip detects narrow width (< 40 px) rather than axis bbox width.
        let c = Vec2::new(50.0, 50.0);
        let diagonal = std::f64::consts::FRAC_1_SQRT_2;
        let dir = Vec2::new(diagonal, diagonal);
        let nrm = Vec2::new(-dir.y, dir.x);
        let strip = vec![
            c - dir * 50.0 - nrm * 10.0,
            c + dir * 50.0 - nrm * 10.0,
            c + dir * 50.0 + nrm * 10.0,
            c - dir * 50.0 + nrm * 10.0,
        ];
        assert!((min_width_px(&strip) - 20.0).abs() < 0.01);
        assert_eq!(choose_insets(min_width_px(&strip)), Some((3.0, 6.0)));

        // Subdivided quad with collinear mid-edge vertex still insets cleanly.
        let poly = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(50.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(0.0, 80.0),
        ];
        let shrunk = inset_polygon(&poly, 6.0).unwrap();
        assert!((shrunk[1].y - 6.0).abs() < 1e-6);

        // Single-inset extrapolation recovers zero-inset edge.
        let l0 = estimate_single_inset_edge(-3.0, 6.0, 0.5).unwrap();
        assert!((l0 - 0.0).abs() < 1e-9);
    }

    #[test]
    fn pair_frames_are_exact_inverses_and_respect_clip_level() {
        let areas = vec![
            AreaBounds {
                id: "back".into(),
                z: 0,
                poly: vec![
                    Vec2::new(10.0, 10.0),
                    Vec2::new(90.0, 10.0),
                    Vec2::new(90.0, 70.0),
                    Vec2::new(10.0, 70.0),
                ],
            },
            AreaBounds {
                id: "front".into(),
                z: 10,
                poly: vec![
                    Vec2::new(40.0, 20.0),
                    Vec2::new(110.0, 20.0),
                    Vec2::new(110.0, 60.0),
                    Vec2::new(40.0, 60.0),
                ],
            },
        ];
        let plan = super::super::code::plan_codes(&areas, 16.0);
        let back_pair = plan.assignments[0].pairs[0];
        let front_pair = plan.assignments[1].pairs[0];
        assert_ne!(back_pair, front_pair);
        let lit = lit_level_for_exposure(Some(255), DEFAULT_BASE_LEVEL);
        assert!(lit <= MAX_LIT_LEVEL);
        assert!(half_level(lit, DEFAULT_BASE_LEVEL) < lit);
        let (a, b) = draw_pair_frames((120, 80), &areas, &plan, back_pair, lit, DEFAULT_BASE_LEVEL);
        for (&pa, &pb) in a.data.iter().zip(&b.data) {
            assert_eq!(
                u16::from(pa) + u16::from(pb),
                u16::from(lit) + u16::from(DEFAULT_BASE_LEVEL)
            );
        }
        // Centre of back area (unoccluded) is lit in its assigned pair, border strip is dark.
        assert_eq!(a.get(25, 40), lit);
        assert_eq!(a.get(12, 40), DEFAULT_BASE_LEVEL);
        // Front area occludes back area in back_pair (front is lit in front_pair).
        assert_eq!(a.get(60, 40), DEFAULT_BASE_LEVEL);

        let blown_photo = Rgba::from_fn(120, 80, |x, y| {
            let v = if (40..=110).contains(&x) && (20..=60).contains(&y) {
                252
            } else {
                40
            };
            [v, v, v, 255]
        });
        let unblown_strip = [
            Vec2::new(10.0, 10.0),
            Vec2::new(38.0, 10.0),
            Vec2::new(38.0, 70.0),
            Vec2::new(10.0, 70.0),
        ];
        assert!(has_clipped_face(&blown_photo, &areas[1].poly, 250));
        assert!(!has_clipped_face(&blown_photo, &unblown_strip, 250));
    }
}
