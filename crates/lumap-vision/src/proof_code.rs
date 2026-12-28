//! Coded inset proof-light planning, sub-pixel edge decoding, and verification.
//!
//! Pure-Rust implementation of the eight-photo coded inset check:
//! 1. Build a proximity graph between surfaces closer than `MIN_GAP_PX` (16 projector px).
//! 2. Greedily colour it smallest-last so neighbouring surfaces never share a photo pair.
//! 3. Assign each of the first six colours a distinct 2-of-4 balanced pair code (four photo
//!    pairs = eight photos); extra colours beyond six receive additional dedicated pairs.
//! 4. Choose dual insets (`6` and `14` projector px, or `3` and `6` for narrower faces).
//! 5. Locate sub-pixel edges where linear `(A - B) / (A + B)` crosses zero after subtracting
//!    the black reference level.
//! 6. Extrapolate to zero inset (`l0 = (far * l_near - near * l_far) / (far - near)`).
//! 7. Verify both the observed inset spacing (`0.5..=1.5` of expected) and each surface's
//!    interior on-off code.
//!
//! Physical camera/projector accuracy on a real wall still requires rig verification; this
//! module provides the deterministic planner, decoder, verifier, and synthetic tests.

use lumap_core::geom::Vec2;

/// Minimum projector-pixel gap below which two surfaces count as neighbours.
pub const MIN_GAP_PX: f64 = 16.0;
/// Standard dual-inset distances in projector pixels.
pub const INSET_NEAR_PX: f64 = 6.0;
/// Standard outer/deeper inset distance in projector pixels.
pub const INSET_FAR_PX: f64 = 14.0;
/// Narrow-surface fallback inset distances in projector pixels.
pub const INSET_NARROW_NEAR_PX: f64 = 3.0;
/// Narrow-surface fallback deeper inset distance in projector pixels.
pub const INSET_NARROW_FAR_PX: f64 = 6.0;
/// Minimum width (projector px) for standard `6/14` insets.
pub const STANDARD_MIN_WIDTH_PX: f64 = 40.0;
/// Minimum width (projector px) for narrow `3/6` insets.
pub const NARROW_MIN_WIDTH_PX: f64 = 16.0;
/// Six balanced 2-of-4 pair indices (every colour lit in exactly 2 of 4 pairs).
pub const TWO_OF_FOUR_CODES: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];

/// Inset choice assigned to a surface based on its shortest span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InsetChoice {
    /// Standard dual inset (`near`, `far` in projector pixels).
    Dual {
        /// Closer inset distance.
        near_px: f64,
        /// Deeper inset distance.
        far_px: f64,
    },
    /// Surface has no room for safe dual insets ("too narrow to check").
    TooNarrow,
}

impl InsetChoice {
    /// Picks dual insets from a surface's smallest dimension in projector pixels.
    #[must_use]
    pub fn for_min_span(span_px: f64) -> Self {
        if !span_px.is_finite() || span_px < NARROW_MIN_WIDTH_PX {
            Self::TooNarrow
        } else if span_px < STANDARD_MIN_WIDTH_PX {
            Self::Dual {
                near_px: INSET_NARROW_NEAR_PX,
                far_px: INSET_NARROW_FAR_PX,
            }
        } else {
            Self::Dual {
                near_px: INSET_NEAR_PX,
                far_px: INSET_FAR_PX,
            }
        }
    }

    /// Distance between the two inset lines in projector pixels, if dual.
    #[must_use]
    pub fn gap_px(self) -> Option<f64> {
        match self {
            Self::Dual { near_px, far_px } => Some(far_px - near_px),
            Self::TooNarrow => None,
        }
    }
}

/// Code assignment for one surface in a [`CodePlan`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceCode {
    /// Graph colour index assigned by smallest-last greedy colouring.
    pub colour: usize,
    /// Bitmask of pairs where this surface is lit (bit `p` corresponds to pair `p`).
    pub pair_mask: u64,
    /// Pair index used for the near inset photo.
    pub near_pair: usize,
    /// Pair index used for the far inset photo.
    pub far_pair: usize,
    /// Dual inset distances (or [`InsetChoice::TooNarrow`]).
    pub insets: InsetChoice,
}

impl SurfaceCode {
    /// True if this surface is lit in `pair_index`.
    #[must_use]
    pub const fn is_lit_in(self, pair_index: usize) -> bool {
        pair_index < 64 && (self.pair_mask & (1u64 << pair_index)) != 0
    }
}

/// Full coded proof-light schedule for a list of surfaces.
#[derive(Debug, Clone, PartialEq)]
pub struct CodePlan {
    /// Total number of photo pairs (`total_photos = pair_count * 2`).
    pub pair_count: usize,
    /// Number of distinct colours assigned.
    pub colour_count: usize,
    /// One assignment per input surface, in input order.
    pub surfaces: Vec<SurfaceCode>,
}

impl CodePlan {
    /// Total number of photographs (each pair has a lit frame and an inverse frame).
    #[must_use]
    pub const fn photo_count(&self) -> usize {
        self.pair_count * 2
    }

    /// True if `a` and `b` have at least one pair where `a` is lit and `b` is not.
    #[must_use]
    pub fn separates(&self, a: usize, b: usize) -> bool {
        match (self.surfaces.get(a), self.surfaces.get(b)) {
            (Some(sa), Some(sb)) => (sa.pair_mask & !sb.pair_mask) != 0,
            _ => false,
        }
    }
}

/// Builds a coded inset schedule from closed surface outlines in projector pixels.
///
/// Surfaces closer than `gap_px` (typically [`MIN_GAP_PX`]) become neighbours in the graph
/// and are guaranteed to receive distinct colours and separating photo pairs.
#[must_use]
pub fn plan_codes(outlines: &[Vec<Vec2>], gap_px: f64) -> CodePlan {
    let n = outlines.len();
    if n == 0 {
        return CodePlan {
            pair_count: 0,
            colour_count: 0,
            surfaces: Vec::new(),
        };
    }
    let gap = if gap_px.is_finite() && gap_px >= 0.0 {
        gap_px
    } else {
        MIN_GAP_PX
    };
    let adj = build_proximity_graph(outlines, gap);
    let (colours, colour_count) = greedy_smallest_last_colouring(&adj);
    let extra_colours = colour_count.saturating_sub(TWO_OF_FOUR_CODES.len());
    let pair_count = 4 + extra_colours;

    let mut surfaces = Vec::with_capacity(n);
    for (i, outline) in outlines.iter().enumerate() {
        let colour = colours[i];
        let (near_pair, far_pair) = if colour < TWO_OF_FOUR_CODES.len() {
            let [p0, p1] = TWO_OF_FOUR_CODES[colour];
            (p0, p1)
        } else {
            // Seventh+ colour gets its own pair plus pair 0 for dual-inset separation.
            let extra_pair = 4 + (colour - TWO_OF_FOUR_CODES.len());
            (0, extra_pair)
        };
        let pair_mask = (1u64 << (near_pair.min(63))) | (1u64 << (far_pair.min(63)));
        let insets = InsetChoice::for_min_span(min_bbox_span(outline));
        surfaces.push(SurfaceCode {
            colour,
            pair_mask,
            near_pair,
            far_pair,
            insets,
        });
    }
    CodePlan {
        pair_count,
        colour_count,
        surfaces,
    }
}

/// Plain progress text shown while capturing the check photos.
#[must_use]
pub fn photo_progress_label(photo_index_one_based: usize, total_photos: usize) -> String {
    let total = total_photos.max(1);
    let idx = photo_index_one_based.clamp(1, total);
    format!("Checking every edge: photo {idx} of {total}")
}

/// Why an edge reading failed verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeReject {
    /// Surface span is below [`NARROW_MIN_WIDTH_PX`].
    TooNarrow,
    /// Sample profile had no valid `(A - B) / (A + B)` zero crossing.
    NoCrossing,
    /// Observed spacing between near and far inset edges fell outside `0.5..=1.5` of expected.
    ScaleMismatch,
    /// Interior on-off code did not match the surface's assigned pair mask.
    CodeMismatch,
    /// Input contained `NaN` or infinity.
    NonFinite,
}

impl EdgeReject {
    /// Plain-language explanation without technical jargon.
    #[must_use]
    pub const fn plain_message(self) -> &'static str {
        match self {
            Self::TooNarrow => "Too narrow to check safely.",
            Self::NoCrossing => "Could not see this edge clearly.",
            Self::ScaleMismatch | Self::CodeMismatch => "The light fell on something else.",
            Self::NonFinite => "Could not read this picture.",
        }
    }
}

/// Verified extrapolated edge position at inset zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerifiedEdge {
    /// Extrapolated edge position in sample coordinates (zero inset).
    pub position: f64,
    /// Measured near-inset edge position.
    pub near_pos: f64,
    /// Measured far-inset edge position.
    pub far_pos: f64,
    /// Ratio of measured gap to expected gap (healthy when in `0.5..=1.5`).
    pub scale_ratio: f64,
}

/// Computes normalised difference `(A - B) / (A + B)` in linear light after subtracting `black`.
///
/// Returns `None` if inputs are non-finite or total energy is too close to zero.
#[must_use]
pub fn normalized_diff(a_lin: f64, b_lin: f64, black_lin: f64) -> Option<f64> {
    if !a_lin.is_finite() || !b_lin.is_finite() || !black_lin.is_finite() {
        return None;
    }
    let a = (a_lin - black_lin).max(0.0);
    let b = (b_lin - black_lin).max(0.0);
    let sum = a + b;
    if sum <= 1e-6 {
        return None;
    }
    Some((a - b) / sum)
}

/// Finds the sub-pixel zero crossing of `(A - B) / (A + B)` along a 1D sample profile.
///
/// Returns the interpolated sample index (e.g. `4.37`) where `nd` crosses from positive to
/// negative or negative to positive.
#[must_use]
pub fn find_zero_crossing(a: &[f64], b: &[f64], black: f64) -> Option<f64> {
    let len = a.len().min(b.len());
    if len < 2 {
        return None;
    }
    let mut prev = normalized_diff(a[0], b[0], black)?;
    let mut best: Option<(f64, f64)> = None;
    for i in 1..len {
        let Some(cur) = normalized_diff(a[i], b[i], black) else {
            continue;
        };
        if (prev >= 0.0 && cur <= 0.0) || (prev <= 0.0 && cur >= 0.0) {
            let denom = prev - cur;
            if denom.abs() > 1e-9 {
                let frac = (prev / denom).clamp(0.0, 1.0);
                let pos = (i - 1) as f64 + frac;
                let strength = denom.abs();
                let is_better = match best {
                    None => true,
                    Some((_, s)) => strength > s,
                };
                if is_better {
                    best = Some((pos, strength));
                }
            }
        }
        prev = cur;
    }
    best.map(|(p, _)| p)
}

/// Extrapolates two inset edge positions back to zero inset:
/// `l0 = (far * l_near - near * l_far) / (far - near)`.
#[must_use]
pub fn extrapolate_zero_inset(l_near: f64, l_far: f64, near_px: f64, far_px: f64) -> Option<f64> {
    if !l_near.is_finite() || !l_far.is_finite() || !near_px.is_finite() || !far_px.is_finite() {
        return None;
    }
    let denom = far_px - near_px;
    if denom.abs() <= 1e-6 {
        return None;
    }
    Some((far_px * l_near - near_px * l_far) / denom)
}

/// Checks whether the observed interior on-off pattern matches `surface`'s assigned pair mask.
///
/// `pair_diffs` contains one linear `(A - B)` mean difference per photo pair inside the
/// surface. A pair counts as lit when its difference is positive.
#[must_use]
pub fn verify_interior_code(surface: SurfaceCode, pair_diffs: &[f64], pair_count: usize) -> bool {
    let n = pair_count.min(pair_diffs.len()).min(64);
    if n == 0 {
        return false;
    }
    for (p, &diff) in pair_diffs.iter().enumerate().take(n) {
        if !diff.is_finite() {
            return false;
        }
        let observed_lit = diff > 0.0;
        let expected_lit = surface.is_lit_in(p);
        if observed_lit != expected_lit {
            return false;
        }
    }
    true
}

/// Decodes and verifies a single side from near/far inset profiles and interior code samples.
///
/// `cam_per_proj` converts projector-pixel inset gaps into sample/camera pixels.
pub fn decode_and_verify_side(
    surface: SurfaceCode,
    (near_a, near_b): (&[f64], &[f64]),
    (far_a, far_b): (&[f64], &[f64]),
    black: f64,
    cam_per_proj: f64,
    interior_diffs: &[f64],
    pair_count: usize,
) -> Result<VerifiedEdge, EdgeReject> {
    let InsetChoice::Dual { near_px, far_px } = surface.insets else {
        return Err(EdgeReject::TooNarrow);
    };
    if !black.is_finite() || !cam_per_proj.is_finite() || cam_per_proj <= 0.0 {
        return Err(EdgeReject::NonFinite);
    }
    if !verify_interior_code(surface, interior_diffs, pair_count) {
        return Err(EdgeReject::CodeMismatch);
    }
    let l_near = find_zero_crossing(near_a, near_b, black).ok_or(EdgeReject::NoCrossing)?;
    let l_far = find_zero_crossing(far_a, far_b, black).ok_or(EdgeReject::NoCrossing)?;
    let expected_gap = (far_px - near_px).abs() * cam_per_proj;
    let measured_gap = (l_far - l_near).abs();
    let ratio = if expected_gap > 1e-6 {
        measured_gap / expected_gap
    } else {
        return Err(EdgeReject::NonFinite);
    };
    if !(0.5..=1.5).contains(&ratio) {
        return Err(EdgeReject::ScaleMismatch);
    }
    let position =
        extrapolate_zero_inset(l_near, l_far, near_px, far_px).ok_or(EdgeReject::NonFinite)?;
    Ok(VerifiedEdge {
        position,
        near_pos: l_near,
        far_pos: l_far,
        scale_ratio: ratio,
    })
}

fn build_proximity_graph(outlines: &[Vec<Vec2>], gap_px: f64) -> Vec<Vec<usize>> {
    let n = outlines.len();
    let mut adj = vec![Vec::new(); n];
    for i in 0..n {
        for j in (i + 1)..n {
            if polygon_distance(&outlines[i], &outlines[j]) < gap_px {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
    }
    adj
}

fn greedy_smallest_last_colouring(adj: &[Vec<usize>]) -> (Vec<usize>, usize) {
    let n = adj.len();
    let mut alive = vec![true; n];
    let mut order = Vec::with_capacity(n);
    for _ in 0..n {
        let pick = (0..n)
            .filter(|&i| alive[i])
            .min_by_key(|&i| adj[i].iter().filter(|&&nb| alive[nb]).count());
        let Some(v) = pick else {
            break;
        };
        alive[v] = false;
        order.push(v);
    }
    let mut colours = vec![usize::MAX; n];
    let mut max_colour = 0usize;
    for &v in order.iter().rev() {
        let mut c = 0usize;
        while adj[v].iter().any(|&nb| colours[nb] == c) {
            c += 1;
        }
        colours[v] = c;
        max_colour = max_colour.max(c + 1);
    }
    (colours, max_colour)
}

fn min_bbox_span(poly: &[Vec2]) -> f64 {
    if poly.is_empty() {
        return 0.0;
    }
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in poly {
        if !p.is_finite() {
            return 0.0;
        }
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    (max_x - min_x).min(max_y - min_y)
}

fn polygon_distance(a: &[Vec2], b: &[Vec2]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    for i in 0..a.len() {
        let (a0, a1) = (a[i], a[(i + 1) % a.len()]);
        for j in 0..b.len() {
            let (b0, b1) = (b[j], b[(j + 1) % b.len()]);
            best = best
                .min(point_seg_dist(a0, b0, b1))
                .min(point_seg_dist(b0, a0, a1));
            if best <= 1e-6 {
                return 0.0;
            }
        }
    }
    best
}

fn point_seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let len2 = ab.x * ab.x + ab.y * ab.y;
    if len2 <= 1e-12 {
        return (p - a).length();
    }
    let t = (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / len2).clamp(0.0, 1.0);
    let proj = Vec2::new(a.x + ab.x * t, a.y + ab.y * t);
    (p - proj).length()
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ]
    }

    fn step_profile(len: usize, edge_pos: f64, black: f64, lit: f64) -> (Vec<f64>, Vec<f64>) {
        let mut a = Vec::with_capacity(len);
        let mut b = Vec::with_capacity(len);
        for i in 0..len {
            let s = ((i as f64 - edge_pos) / 0.8).clamp(-1.0, 1.0) * 0.5 + 0.5;
            a.push(black + lit * s);
            b.push(black + lit * (1.0 - s));
        }
        (a, b)
    }

    #[test]
    fn four_pairs_separate_every_neighbour_in_dense_grid() {
        // 3x2 touching grid (6 mutually neighbouring/clustered surfaces) fits in 4 pairs (8 photos).
        let mut polys = Vec::new();
        for row in 0..2 {
            for col in 0..3 {
                let x = f64::from(col) * 85.0;
                let y = f64::from(row) * 85.0;
                polys.push(rect(x, y, x + 80.0, y + 80.0));
            }
        }
        let plan = plan_codes(&polys, MIN_GAP_PX);
        assert_eq!(plan.pair_count, 4);
        assert_eq!(plan.photo_count(), 8);
        for i in 0..polys.len() {
            for j in (i + 1)..polys.len() {
                if polygon_distance(&polys[i], &polys[j]) < MIN_GAP_PX {
                    assert!(plan.separates(i, j), "pair {i}-{j} not separated");
                    assert!(plan.separates(j, i), "pair {j}-{i} not separated");
                }
            }
        }
    }

    #[test]
    fn seventh_colour_adds_an_extra_pair_cleanly() {
        // Seven small tiles packed within 16 px of every other tile form K7.
        let polys: Vec<Vec<Vec2>> = (0..7)
            .map(|i| {
                let x = f64::from(i % 4) * 6.0;
                let y = f64::from(i / 4) * 6.0;
                rect(x, y, x + 5.0, y + 5.0)
            })
            .collect();
        let plan = plan_codes(&polys, 50.0);
        assert_eq!(plan.colour_count, 7);
        assert_eq!(plan.pair_count, 5);
        for i in 0..7 {
            for j in (i + 1)..7 {
                assert!(plan.separates(i, j));
            }
        }
    }

    #[test]
    fn dual_inset_choice_picks_standard_narrow_and_too_narrow() {
        assert_eq!(
            InsetChoice::for_min_span(60.0),
            InsetChoice::Dual {
                near_px: 6.0,
                far_px: 14.0
            }
        );
        assert_eq!(
            InsetChoice::for_min_span(24.0),
            InsetChoice::Dual {
                near_px: 3.0,
                far_px: 6.0
            }
        );
        assert_eq!(InsetChoice::for_min_span(12.0), InsetChoice::TooNarrow);
    }

    #[test]
    fn zero_crossing_and_extrapolation_recover_true_edge_subpixel() {
        let true_edge = 10.35;
        let cam_per_proj = 0.5;
        let black = 0.04;
        let lit = 0.80;
        let (near_a, near_b) = step_profile(30, true_edge + 6.0 * cam_per_proj, black, lit);
        let (far_a, far_b) = step_profile(30, true_edge + 14.0 * cam_per_proj, black, lit);
        let plan = plan_codes(&[rect(0.0, 0.0, 100.0, 100.0)], MIN_GAP_PX);
        let surface = plan.surfaces[0];
        let interior: Vec<f64> = (0..plan.pair_count)
            .map(|p| if surface.is_lit_in(p) { 0.7 } else { -0.7 })
            .collect();
        let ok = decode_and_verify_side(
            surface,
            (&near_a, &near_b),
            (&far_a, &far_b),
            black,
            cam_per_proj,
            &interior,
            plan.pair_count,
        )
        .unwrap_or_else(|e| panic!("expected verified edge, got {e:?}"));
        assert!(
            (ok.position - true_edge).abs() < 0.08,
            "pos={} true={true_edge}",
            ok.position
        );
        assert!((ok.scale_ratio - 1.0).abs() < 0.05);
    }

    #[test]
    fn rejects_wrong_code_bad_scale_and_narrow_surface() {
        let plan = plan_codes(&[rect(0.0, 0.0, 100.0, 100.0)], MIN_GAP_PX);
        let surface = plan.surfaces[0];
        let (near_a, near_b) = step_profile(30, 12.0, 0.05, 0.7);
        let (far_a, far_b) = step_profile(30, 16.0, 0.05, 0.7);
        let wrong_code = vec![-0.5; plan.pair_count];
        assert_eq!(
            decode_and_verify_side(
                surface,
                (&near_a, &near_b),
                (&far_a, &far_b),
                0.05,
                0.5,
                &wrong_code,
                plan.pair_count
            ),
            Err(EdgeReject::CodeMismatch)
        );
        let good_code: Vec<f64> = (0..plan.pair_count)
            .map(|p| if surface.is_lit_in(p) { 0.5 } else { -0.5 })
            .collect();
        // Observed gap = 4.0, expected gap = 8.0 * 0.1 = 0.8 (ratio = 5.0 -> ScaleMismatch).
        assert_eq!(
            decode_and_verify_side(
                surface,
                (&near_a, &near_b),
                (&far_a, &far_b),
                0.05,
                0.1,
                &good_code,
                plan.pair_count
            ),
            Err(EdgeReject::ScaleMismatch)
        );
        let narrow = SurfaceCode {
            insets: InsetChoice::TooNarrow,
            ..surface
        };
        assert_eq!(
            decode_and_verify_side(
                narrow,
                (&near_a, &near_b),
                (&far_a, &far_b),
                0.05,
                0.5,
                &good_code,
                plan.pair_count
            ),
            Err(EdgeReject::TooNarrow)
        );
        assert_eq!(
            photo_progress_label(3, 8),
            "Checking every edge: photo 3 of 8"
        );
    }

    #[test]
    fn handles_non_finite_and_empty_inputs_safely() {
        assert_eq!(normalized_diff(f64::NAN, 0.5, 0.0), None);
        assert_eq!(normalized_diff(0.0, 0.0, 0.0), None);
        assert_eq!(extrapolate_zero_inset(1.0, 2.0, 6.0, 6.0), None);
        let empty = plan_codes(&[], MIN_GAP_PX);
        assert_eq!(empty.photo_count(), 0);
        assert!(empty.surfaces.is_empty());
    }
}
