//! Share-based sub-pixel placement of depth-step edges from structured-light pairs.
//!
//! At a jump in the camera-to-projector map, pixels straddling the edge see a mixture of the
//! front surface and the back surface. For each stripe pair `b`, a pixel's observed balanced
//! signal follows:
//!
//! `o_b(x) = S(x) * A_F * m_b(p_F) + (1 - S(x)) * A_B * m_b(p_B)`
//!
//! where `S(x)` is the pixel's front-surface share in `[0, 1]`, `A_F`/`A_B` are the flat-part
//! swings, and `m_b(p_F)`/`m_b(p_B)` are the stripe values extrapolated onto each side of the
//! edge by a short one-sided linear fit. Summing the front shares across the edge window gives
//! the sub-pixel edge position `x_e`, even when front and wall share the same colour.
//!
//! This module is pure Rust with no external dependencies beyond `lumap_core::geom::Vec2`. It
//! refuses small steps, soft ramps, and windows without decisive stripe pairs honestly so
//! callers can fall back to the existing photo/grid edge.

use lumap_core::geom::Vec2;

/// Tuning parameters for share-based step placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepShareConfig {
    /// Minimum valid readings required for each one-sided linear extrapolation.
    pub min_fit_samples: usize,
    /// Minimum camera-pixel span recommended for one-sided extrapolation.
    pub fit_window_min_px: f64,
    /// Maximum camera-pixel span for one-sided extrapolation.
    pub fit_window_max_px: f64,
    /// Nominal edge-window width in camera pixels.
    pub edge_window_px: usize,
    /// Stripe value magnitude required for a pair to be considered well inside a stripe.
    pub min_stripe_abs: f64,
    /// Minimum projector-space jump (pixels) required to accept a step.
    pub min_step_proj_px: f64,
    /// Multiplier on combined reading uncertainty for candidate step detection.
    pub jump_sigma_mult: f64,
    /// Fraction of the weaker side's swing below which a pixel is treated as a shadow strip.
    pub shadow_swing_frac: f64,
    /// Maximum normalized residual RMS allowed before classifying an edge as a soft transition.
    pub max_fit_rms: f64,
}

impl Default for StepShareConfig {
    fn default() -> Self {
        Self {
            min_fit_samples: 5,
            fit_window_min_px: 5.0,
            fit_window_max_px: 14.0,
            edge_window_px: 11,
            min_stripe_abs: 0.9,
            min_step_proj_px: 8.0,
            jump_sigma_mult: 3.0,
            shadow_swing_frac: 0.12,
            max_fit_rms: 0.22,
        }
    }
}

/// One pixel sample inside the edge window across all structured-light pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgePixel {
    /// Pixel-centre coordinate along the scanline normal (camera pixels).
    pub x: f64,
    /// Observed balanced signal `o_b(x)` for each stripe pair.
    pub obs: Vec<f64>,
    /// Non-negative reliability weight for each stripe pair (empty means uniform `1.0`).
    pub weights: Vec<f64>,
    /// Local direct swing (amplitude) at this pixel for shadow-strip detection.
    pub swing: f64,
}

/// Input bundle describing one candidate edge crossing along a 1D scanline.
#[derive(Debug, Clone, PartialEq)]
pub struct StepWindowInput<'a> {
    /// Extrapolated projector coordinate on the front side of the edge.
    pub proj_front: Vec2,
    /// Extrapolated projector coordinate on the back side of the edge.
    pub proj_back: Vec2,
    /// True when front samples lie at smaller `x` than back samples.
    pub front_is_low: bool,
    /// Flat-part swing `A_F` on the front side.
    pub albedo_front: f64,
    /// Flat-part swing `A_B` on the back side.
    pub albedo_back: f64,
    /// Expected normalized stripe value `m_b(p_F)` in `[-1, 1]` per pair.
    pub pair_front_m: &'a [f64],
    /// Expected normalized stripe value `m_b(p_B)` in `[-1, 1]` per pair.
    pub pair_back_m: &'a [f64],
    /// Contiguous camera pixels crossing the edge, ordered by increasing `x`.
    pub pixels: &'a [EdgePixel],
}

/// Which physical boundary a placed edge represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepEdgeKind {
    /// Direct front-to-back jump with no intervening shadow strip.
    Step,
    /// Front surface meeting the dark shadow strip cast behind it.
    FrontToShadow,
    /// Shadow strip meeting the background wall (front outline as the projector sees it).
    ShadowToWall,
}

/// A sub-pixel edge point produced by share-based placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepEdgePoint {
    /// Edge position along the scanline normal (camera pixels).
    pub x_edge: f64,
    /// Camera-space 2D position (populated by [`place_step_edge_2d`]).
    pub cam_pos: Vec2,
    /// Extrapolated projector coordinate on the front side.
    pub proj_front: Vec2,
    /// Extrapolated projector coordinate on the back side.
    pub proj_back: Vec2,
    /// True when the front surface lies on the lower-`x` side of the edge.
    pub front_is_low: bool,
    /// Estimated 1-sigma placement error (camera pixels) from decisive-pair spread.
    pub sigma_px: f64,
    /// Normalized residual RMS across decisive pairs (low for crisp steps, high for cushions).
    pub fit_rms: f64,
    /// Number of decisive stripe pairs used to compute the share profile.
    pub decisive_pairs: usize,
    /// Boundary classification (direct step or one side of a shadow strip).
    pub kind: StepEdgeKind,
}

/// Placement outcome for a single candidate step crossing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StepPlacement {
    /// Crisp direct step between front and back surfaces.
    Single(StepEdgePoint),
    /// Shadow strip found between front and back, producing both boundaries.
    WithShadow {
        /// Front surface ending at the shadow strip.
        front_to_shadow: StepEdgePoint,
        /// Shadow strip ending at the wall behind.
        shadow_to_wall: StepEdgePoint,
    },
}

/// Why share-based placement declined to emit an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepRefusal {
    /// Empty, mismatched, non-finite, or non-positive input values.
    InvalidInput,
    /// Fewer than `min_fit_samples` valid readings available on one side.
    TooFewSamples,
    /// Projector-space jump is below `min_step_proj_px`.
    SmallStep,
    /// No stripe pair had both sides well inside opposite-signed stripes.
    NoDecisivePairs,
    /// Residual fit error exceeded `max_fit_rms` (soft cushion or ramp, not a crisp step).
    SoftTransition,
}

/// Summary error metrics comparing two edge estimators (e.g. share-based vs first-pixel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ErrorSummary {
    /// Number of valid error samples.
    pub count: usize,
    /// Root mean square error in camera pixels.
    pub rms_px: f64,
    /// Mean signed bias in camera pixels.
    pub bias_px: f64,
    /// 95th percentile ("worst twentieth") absolute error in camera pixels.
    pub p95_abs_px: f64,
}

/// Linear one-sided fit `p(x) = value_at_edge + slope * (x - x_edge)` for one projector axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OneSidedFit {
    /// Extrapolated projector position at `x_edge`.
    pub value: Vec2,
    /// Slope `dp/dx` along the scanline normal (projector pixels per camera pixel).
    pub slope: Vec2,
    /// Number of samples used in the fit.
    pub samples: usize,
}

/// Checks whether neighbouring readings differ by more than `jump_sigma_mult * sigma + slope`.
#[must_use]
pub fn is_step_candidate(
    proj_a: Vec2,
    proj_b: Vec2,
    sigma_a: f64,
    sigma_b: f64,
    local_slope_px: f64,
    config: &StepShareConfig,
) -> bool {
    if !proj_a.is_finite()
        || !proj_b.is_finite()
        || !sigma_a.is_finite()
        || !sigma_b.is_finite()
        || !local_slope_px.is_finite()
    {
        return false;
    }
    let jump = proj_a.distance(proj_b);
    let combined_sigma = (sigma_a.max(0.0).powi(2) + sigma_b.max(0.0).powi(2)).sqrt();
    let threshold = (config.jump_sigma_mult * combined_sigma + local_slope_px.abs())
        .max(config.min_step_proj_px);
    jump > threshold
}

/// Fits a 1D linear trend to one side's readings and extrapolates to `x_edge`.
///
/// Only samples within `[fit_window_min_px, fit_window_max_px]` are normally selected by the
/// caller, but this helper accepts any finite slice with at least `min_fit_samples` entries.
pub fn fit_one_sided(
    samples: &[(f64, Vec2)],
    x_edge: f64,
    config: &StepShareConfig,
) -> Result<OneSidedFit, StepRefusal> {
    if !x_edge.is_finite() {
        return Err(StepRefusal::InvalidInput);
    }
    let valid: Vec<(f64, Vec2)> = samples
        .iter()
        .copied()
        .filter(|(x, p)| x.is_finite() && p.is_finite())
        .collect();
    if valid.len() < config.min_fit_samples {
        return Err(StepRefusal::TooFewSamples);
    }

    let (vx, sx) = fit_line_1d(&valid, x_edge, true).ok_or(StepRefusal::InvalidInput)?;
    let (vy, sy) = fit_line_1d(&valid, x_edge, false).ok_or(StepRefusal::InvalidInput)?;
    Ok(OneSidedFit {
        value: Vec2::new(vx, vy),
        slope: Vec2::new(sx, sy),
        samples: valid.len(),
    })
}

fn fit_line_1d(samples: &[(f64, Vec2)], x_edge: f64, use_x: bool) -> Option<(f64, f64)> {
    let n = samples.len() as f64;
    let mut sum_t = 0.0;
    let mut sum_y = 0.0;
    for &(x, p) in samples {
        sum_t += x - x_edge;
        sum_y += if use_x { p.x } else { p.y };
    }
    let mean_t = sum_t / n;
    let mean_y = sum_y / n;

    let mut s_tt = 0.0;
    let mut s_ty = 0.0;
    for &(x, p) in samples {
        let dt = (x - x_edge) - mean_t;
        let dy = (if use_x { p.x } else { p.y }) - mean_y;
        s_tt += dt * dt;
        s_ty += dt * dy;
    }
    if s_tt <= 1e-12 {
        return None;
    }
    let slope = s_ty / s_tt;
    let intercept = mean_y - slope * mean_t;
    if intercept.is_finite() && slope.is_finite() {
        Some((intercept, slope))
    } else {
        None
    }
}

/// Returns indices of stripe pairs where both sides are well inside opposite-signed stripes.
#[must_use]
pub fn decisive_pair_indices(
    pair_front_m: &[f64],
    pair_back_m: &[f64],
    min_stripe_abs: f64,
) -> Vec<usize> {
    let n = pair_front_m.len().min(pair_back_m.len());
    let mut out = Vec::new();
    for i in 0..n {
        let mf = pair_front_m[i];
        let mb = pair_back_m[i];
        if mf.is_finite()
            && mb.is_finite()
            && mf.abs() > min_stripe_abs
            && mb.abs() > min_stripe_abs
            && mf * mb < 0.0
        {
            out.push(i);
        }
    }
    out
}

/// Solves the front-surface share `S(x)` in `[0, 1]` for one edge pixel using weighted least
/// squares across `decisive` stripe pairs.
#[must_use]
pub fn solve_pixel_share(
    pixel: &EdgePixel,
    decisive: &[usize],
    pair_front_m: &[f64],
    pair_back_m: &[f64],
    albedo_front: f64,
    albedo_back: f64,
) -> Option<f64> {
    let mut num = 0.0;
    let mut den = 0.0;
    for &i in decisive {
        let obs = *pixel.obs.get(i)?;
        if !obs.is_finite() {
            continue;
        }
        let w = pixel.weights.get(i).copied().unwrap_or(1.0);
        if !w.is_finite() || w <= 0.0 {
            continue;
        }
        let front_sig = albedo_front * pair_front_m[i];
        let back_sig = albedo_back * pair_back_m[i];
        let a = front_sig - back_sig;
        let b = obs - back_sig;
        num += w * a * b;
        den += w * a * a;
    }
    if den <= 1e-12 {
        return None;
    }
    Some((num / den).clamp(0.0, 1.0))
}

fn edge_from_shares(pixels: &[EdgePixel], shares: &[f64], front_is_low: bool) -> Option<f64> {
    if pixels.is_empty() || pixels.len() != shares.len() {
        return None;
    }
    let sum_s: f64 = shares.iter().sum();
    if front_is_low {
        Some((pixels[0].x - 0.5) + sum_s)
    } else {
        Some((pixels[pixels.len() - 1].x + 0.5) - sum_s)
    }
}

#[allow(clippy::too_many_arguments)]
fn estimate_sigma_and_rms(
    pixels: &[EdgePixel],
    shares: &[f64],
    decisive: &[usize],
    pair_front_m: &[f64],
    pair_back_m: &[f64],
    albedo_front: f64,
    albedo_back: f64,
    front_is_low: bool,
) -> (f64, f64) {
    let mut sum_sq_res = 0.0;
    let mut count_res = 0_usize;
    let mut per_pair_edges = Vec::with_capacity(decisive.len());

    for &i in decisive {
        let front_sig = albedo_front * pair_front_m[i];
        let back_sig = albedo_back * pair_back_m[i];
        let a = front_sig - back_sig;
        if a.abs() <= 1e-9 {
            continue;
        }
        let mut pair_sum_s = 0.0;
        let mut pair_ok = true;
        for (px, &s) in pixels.iter().zip(shares) {
            let Some(&obs) = px.obs.get(i) else {
                pair_ok = false;
                break;
            };
            if !obs.is_finite() {
                pair_ok = false;
                break;
            }
            let pred = s * front_sig + (1.0 - s) * back_sig;
            let norm_err = (obs - pred) / a.abs();
            sum_sq_res += norm_err * norm_err;
            count_res += 1;
            pair_sum_s += ((obs - back_sig) / a).clamp(0.0, 1.0);
        }
        if pair_ok {
            let x_e = if front_is_low {
                (pixels[0].x - 0.5) + pair_sum_s
            } else {
                (pixels[pixels.len() - 1].x + 0.5) - pair_sum_s
            };
            per_pair_edges.push(x_e);
        }
    }

    let fit_rms = if count_res == 0 {
        f64::INFINITY
    } else {
        (sum_sq_res / count_res as f64).sqrt()
    };
    let sigma_px = if per_pair_edges.len() < 2 {
        0.0
    } else {
        let n = per_pair_edges.len() as f64;
        let mean = per_pair_edges.iter().sum::<f64>() / n;
        let var = per_pair_edges
            .iter()
            .map(|&v| (v - mean).powi(2))
            .sum::<f64>()
            / (n - 1.0);
        (var / n).sqrt()
    };
    (sigma_px, fit_rms)
}

fn find_shadow_span(pixels: &[EdgePixel], threshold: f64) -> Option<(usize, usize)> {
    let mut start = None;
    let mut best: Option<(usize, usize)> = None;
    for (i, px) in pixels.iter().enumerate() {
        let in_shadow = px.swing.is_finite() && px.swing < threshold;
        match (in_shadow, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if best.is_none_or(|(bs, be)| i - s > be - bs) {
                    best = Some((s, i));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        let e = pixels.len();
        if best.is_none_or(|(bs, be)| e - s > be - bs) {
            best = Some((s, e));
        }
    }
    // Require non-empty margins on both sides of the shadow strip.
    best.filter(|&(s, e)| s >= 1 && e < pixels.len())
}

#[allow(clippy::too_many_arguments)]
fn solve_segment(
    pixels: &[EdgePixel],
    decisive: &[usize],
    pair_front_m: &[f64],
    pair_back_m: &[f64],
    albedo_front: f64,
    albedo_back: f64,
    front_is_low: bool,
    proj_front: Vec2,
    proj_back: Vec2,
    kind: StepEdgeKind,
    config: &StepShareConfig,
) -> Result<StepEdgePoint, StepRefusal> {
    if pixels.is_empty() {
        return Err(StepRefusal::InvalidInput);
    }
    let mut shares = Vec::with_capacity(pixels.len());
    for px in pixels {
        let s = solve_pixel_share(
            px,
            decisive,
            pair_front_m,
            pair_back_m,
            albedo_front,
            albedo_back,
        )
        .ok_or(StepRefusal::NoDecisivePairs)?;
        shares.push(s);
    }
    let x_edge =
        edge_from_shares(pixels, &shares, front_is_low).ok_or(StepRefusal::InvalidInput)?;
    let (sigma_px, fit_rms) = estimate_sigma_and_rms(
        pixels,
        &shares,
        decisive,
        pair_front_m,
        pair_back_m,
        albedo_front,
        albedo_back,
        front_is_low,
    );
    if !fit_rms.is_finite() || fit_rms > config.max_fit_rms {
        return Err(StepRefusal::SoftTransition);
    }
    Ok(StepEdgePoint {
        x_edge,
        cam_pos: Vec2::new(x_edge, 0.0),
        proj_front,
        proj_back,
        front_is_low,
        sigma_px,
        fit_rms,
        decisive_pairs: decisive.len(),
        kind,
    })
}

/// Places a step edge (or front-to-shadow + shadow-to-wall pair) across `input.pixels`.
pub fn place_step_window(
    input: &StepWindowInput<'_>,
    config: &StepShareConfig,
) -> Result<StepPlacement, StepRefusal> {
    if !input.proj_front.is_finite()
        || !input.proj_back.is_finite()
        || !input.albedo_front.is_finite()
        || !input.albedo_back.is_finite()
        || input.albedo_front <= 0.0
        || input.albedo_back <= 0.0
        || input.pixels.len() < 2
        || input.pair_front_m.len() != input.pair_back_m.len()
    {
        return Err(StepRefusal::InvalidInput);
    }
    if input.proj_front.distance(input.proj_back) < config.min_step_proj_px {
        return Err(StepRefusal::SmallStep);
    }
    let decisive =
        decisive_pair_indices(input.pair_front_m, input.pair_back_m, config.min_stripe_abs);
    if decisive.is_empty() {
        return Err(StepRefusal::NoDecisivePairs);
    }

    let shadow_thresh = config.shadow_swing_frac * input.albedo_front.min(input.albedo_back);
    if let Some((s, e)) = find_shadow_span(input.pixels, shadow_thresh) {
        let mid = usize::midpoint(s, e);
        let left = &input.pixels[..mid.max(s + 1).min(input.pixels.len() - 1)];
        let right = &input.pixels[mid.min(e - 1).max(1)..];
        let (front_slice, back_slice) = if input.front_is_low {
            (left, right)
        } else {
            (right, left)
        };
        let front_to_shadow = solve_segment(
            front_slice,
            &decisive,
            input.pair_front_m,
            input.pair_back_m,
            input.albedo_front,
            0.0,
            input.front_is_low,
            input.proj_front,
            input.proj_back,
            StepEdgeKind::FrontToShadow,
            config,
        )?;
        let shadow_to_wall = solve_segment(
            back_slice,
            &decisive,
            input.pair_front_m,
            input.pair_back_m,
            0.0,
            input.albedo_back,
            input.front_is_low,
            input.proj_front,
            input.proj_back,
            StepEdgeKind::ShadowToWall,
            config,
        )?;
        return Ok(StepPlacement::WithShadow {
            front_to_shadow,
            shadow_to_wall,
        });
    }

    let edge = solve_segment(
        input.pixels,
        &decisive,
        input.pair_front_m,
        input.pair_back_m,
        input.albedo_front,
        input.albedo_back,
        input.front_is_low,
        input.proj_front,
        input.proj_back,
        StepEdgeKind::Step,
        config,
    )?;
    Ok(StepPlacement::Single(edge))
}

/// Convenience wrapper converting scalar `x_edge` values into 2D camera coordinates along
/// `origin + normal * x_edge`.
pub fn place_step_edge_2d(
    origin: Vec2,
    normal: Vec2,
    input: &StepWindowInput<'_>,
    config: &StepShareConfig,
) -> Result<StepPlacement, StepRefusal> {
    let len = normal.length();
    if !origin.is_finite() || !normal.is_finite() || len <= 1e-12 {
        return Err(StepRefusal::InvalidInput);
    }
    let dir = normal.scale(1.0 / len);
    let map = |mut e: StepEdgePoint| {
        e.cam_pos = origin + dir.scale(e.x_edge);
        e
    };
    match place_step_window(input, config)? {
        StepPlacement::Single(e) => Ok(StepPlacement::Single(map(e))),
        StepPlacement::WithShadow {
            front_to_shadow,
            shadow_to_wall,
        } => Ok(StepPlacement::WithShadow {
            front_to_shadow: map(front_to_shadow),
            shadow_to_wall: map(shadow_to_wall),
        }),
    }
}

/// Computes RMS, signed bias, and 95th-percentile ("worst twentieth") absolute error for a
/// slice of signed placement residuals (`estimated - truth`, camera pixels).
#[must_use]
pub fn summarize_errors(signed_errors: &[f64]) -> ErrorSummary {
    let valid: Vec<f64> = signed_errors
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    if valid.is_empty() {
        return ErrorSummary {
            count: 0,
            rms_px: 0.0,
            bias_px: 0.0,
            p95_abs_px: 0.0,
        };
    }
    let n = valid.len() as f64;
    let bias_px = valid.iter().sum::<f64>() / n;
    let rms_px = (valid.iter().map(|e| e * e).sum::<f64>() / n).sqrt();
    let mut abs_sorted: Vec<f64> = valid.iter().map(|e| e.abs()).collect();
    abs_sorted.sort_by(f64::total_cmp);
    let idx = (((abs_sorted.len() - 1) as f64) * 0.95).round() as usize;
    let p95_abs_px = abs_sorted[idx.min(abs_sorted.len() - 1)];
    ErrorSummary {
        count: valid.len(),
        rms_px,
        bias_px,
        p95_abs_px,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_window(
        true_edge: f64,
        albedo_front: f64,
        albedo_back: f64,
        pair_front_m: &[f64],
        pair_back_m: &[f64],
        front_is_low: bool,
        noise_amp: f64,
    ) -> Vec<EdgePixel> {
        let n_px = 11_usize;
        let mut pixels = Vec::with_capacity(n_px);
        for k in 0..n_px {
            let x = k as f64 + 0.5;
            let share_low = (true_edge - k as f64).clamp(0.0, 1.0);
            let s = if front_is_low {
                share_low
            } else {
                1.0 - share_low
            };
            let mut obs = Vec::with_capacity(pair_front_m.len());
            for (b, (&mf, &mb)) in pair_front_m.iter().zip(pair_back_m).enumerate() {
                let jitter = if noise_amp == 0.0 {
                    0.0
                } else {
                    noise_amp * (((k * 7 + b * 13) as f64).sin())
                };
                obs.push(s * albedo_front * mf + (1.0 - s) * albedo_back * mb + jitter);
            }
            let swing = s * albedo_front + (1.0 - s) * albedo_back;
            pixels.push(EdgePixel {
                x,
                obs,
                weights: vec![1.0; pair_front_m.len()],
                swing,
            });
        }
        pixels
    }

    #[test]
    fn alike_and_high_contrast_steps_place_sub_pixel_without_bias() {
        let cfg = StepShareConfig::default();
        let pf = [0.98, -0.96, 0.95, 0.20];
        let pb = [-0.97, 0.99, -0.94, 0.95];

        for (af, ab) in [(1.0, 1.0), (1.0, 0.25), (0.3, 1.0)] {
            for &front_is_low in &[true, false] {
                let true_edge = 5.37;
                let pixels = synth_window(true_edge, af, ab, &pf, &pb, front_is_low, 0.0);
                let input = StepWindowInput {
                    proj_front: Vec2::new(100.0, 200.0),
                    proj_back: Vec2::new(124.0, 200.0),
                    front_is_low,
                    albedo_front: af,
                    albedo_back: ab,
                    pair_front_m: &pf,
                    pair_back_m: &pb,
                    pixels: &pixels,
                };
                let placed = place_step_window(&input, &cfg);
                assert!(matches!(placed, Ok(StepPlacement::Single(_))));
                if let Ok(StepPlacement::Single(edge)) = placed {
                    assert!(
                        (edge.x_edge - true_edge).abs() < 1e-6,
                        "af={af} ab={ab} front_is_low={front_is_low}: got {}",
                        edge.x_edge
                    );
                    assert_eq!(edge.decisive_pairs, 3);
                    assert_eq!(edge.kind, StepEdgeKind::Step);
                }
            }
        }
    }

    #[test]
    fn small_step_and_non_decisive_pairs_are_refused() {
        let cfg = StepShareConfig::default();
        let pf = [0.98, -0.96];
        let pb = [-0.97, 0.99];
        let pixels = synth_window(5.5, 1.0, 1.0, &pf, &pb, true, 0.0);

        let small = StepWindowInput {
            proj_front: Vec2::new(100.0, 50.0),
            proj_back: Vec2::new(105.0, 50.0),
            front_is_low: true,
            albedo_front: 1.0,
            albedo_back: 1.0,
            pair_front_m: &pf,
            pair_back_m: &pb,
            pixels: &pixels,
        };
        assert_eq!(place_step_window(&small, &cfg), Err(StepRefusal::SmallStep));

        let same_sign = StepWindowInput {
            proj_back: Vec2::new(120.0, 50.0),
            pair_front_m: &[0.95, 0.50],
            pair_back_m: &[0.96, -0.95],
            ..small
        };
        assert_eq!(
            place_step_window(&same_sign, &cfg),
            Err(StepRefusal::NoDecisivePairs)
        );
    }

    #[test]
    fn shadow_strip_reports_front_to_shadow_and_shadow_to_wall() {
        let cfg = StepShareConfig::default();
        let pf = [0.98, -0.97];
        let pb = [-0.98, 0.97];
        let mut pixels = Vec::new();
        for k in 0..11_usize {
            let x = k as f64 + 0.5;
            let (s_front, s_back, swing) = if k < 3 {
                (1.0, 0.0, 1.0)
            } else if k == 3 {
                (0.4, 0.0, 0.4)
            } else if k < 7 {
                (0.0, 0.0, 0.02)
            } else if k == 7 {
                (0.0, 0.6, 0.6)
            } else {
                (0.0, 1.0, 1.0)
            };
            let obs = vec![
                s_front * pf[0] + s_back * pb[0],
                s_front * pf[1] + s_back * pb[1],
            ];
            pixels.push(EdgePixel {
                x,
                obs,
                weights: vec![1.0, 1.0],
                swing,
            });
        }
        let input = StepWindowInput {
            proj_front: Vec2::new(40.0, 80.0),
            proj_back: Vec2::new(64.0, 80.0),
            front_is_low: true,
            albedo_front: 1.0,
            albedo_back: 1.0,
            pair_front_m: &pf,
            pair_back_m: &pb,
            pixels: &pixels,
        };
        let placed = place_step_window(&input, &cfg);
        assert!(matches!(placed, Ok(StepPlacement::WithShadow { .. })));
        if let Ok(StepPlacement::WithShadow {
            front_to_shadow,
            shadow_to_wall,
        }) = placed
        {
            assert_eq!(front_to_shadow.kind, StepEdgeKind::FrontToShadow);
            assert_eq!(shadow_to_wall.kind, StepEdgeKind::ShadowToWall);
            assert!((front_to_shadow.x_edge - 3.4).abs() < 1e-6);
            assert!((shadow_to_wall.x_edge - 7.4).abs() < 1e-6);
        }
    }

    #[test]
    fn soft_cushion_fails_residual_check() {
        let cfg = StepShareConfig::default();
        let pf = [0.98, -0.97];
        let pb = [-0.98, 0.97];
        // Pair 0 sees one ramp while pair 1 disagrees heavily (non-step cushion/mix).
        let mut pixels = synth_window(5.5, 1.0, 1.0, &pf, &pb, true, 0.0);
        for (k, px) in pixels.iter_mut().enumerate() {
            px.obs[0] = if k < 5 { 0.98 } else { -0.98 };
            px.obs[1] = if k < 5 { 0.80 } else { -0.80 };
        }
        let input = StepWindowInput {
            proj_front: Vec2::new(10.0, 10.0),
            proj_back: Vec2::new(30.0, 10.0),
            front_is_low: true,
            albedo_front: 1.0,
            albedo_back: 1.0,
            pair_front_m: &pf,
            pair_back_m: &pb,
            pixels: &pixels,
        };
        assert_eq!(
            place_step_window(&input, &cfg),
            Err(StepRefusal::SoftTransition)
        );
    }

    #[test]
    fn one_sided_fit_and_candidate_check_work() {
        let cfg = StepShareConfig::default();
        let samples: Vec<(f64, Vec2)> = (1..=6)
            .map(|i| {
                let x = f64::from(i);
                (x, Vec2::new(100.0 + 1.5 * x, 50.0 - 0.5 * x))
            })
            .collect();
        let fit = fit_one_sided(&samples, 0.0, &cfg);
        assert!(fit.is_ok());
        if let Ok(f) = fit {
            assert!((f.value.x - 100.0).abs() < 1e-6);
            assert!((f.value.y - 50.0).abs() < 1e-6);
            assert!((f.slope.x - 1.5).abs() < 1e-6);
        }
        assert_eq!(
            fit_one_sided(&samples[..3], 0.0, &cfg),
            Err(StepRefusal::TooFewSamples)
        );
        assert!(!is_step_candidate(
            Vec2::new(100.0, 50.0),
            Vec2::new(102.0, 50.0),
            0.5,
            0.5,
            1.5,
            &cfg
        ));
        assert!(is_step_candidate(
            Vec2::new(100.0, 50.0),
            Vec2::new(120.0, 50.0),
            0.5,
            0.5,
            1.5,
            &cfg
        ));
    }

    #[test]
    fn noisy_white_on_dark_edge_stays_within_budget_and_summarizes() {
        let cfg = StepShareConfig::default();
        let pf = [0.98, -0.96, 0.95];
        let pb = [-0.97, 0.99, -0.94];
        let mut errs = Vec::new();
        for idx in 0..12_usize {
            let truth = 4.2 + idx as f64 * 0.23;
            let pixels = synth_window(truth, 1.0, 0.35, &pf, &pb, true, 0.02);
            let input = StepWindowInput {
                proj_front: Vec2::new(80.0, 40.0),
                proj_back: Vec2::new(104.0, 40.0),
                front_is_low: true,
                albedo_front: 1.0,
                albedo_back: 0.35,
                pair_front_m: &pf,
                pair_back_m: &pb,
                pixels: &pixels,
            };
            let placed =
                place_step_edge_2d(Vec2::new(10.0, 20.0), Vec2::new(1.0, 0.0), &input, &cfg);
            assert!(placed.is_ok());
            if let Ok(StepPlacement::Single(edge)) = placed {
                errs.push(edge.x_edge - truth);
                assert!((edge.cam_pos.x - (10.0 + edge.x_edge)).abs() < 1e-6);
                assert!((edge.cam_pos.y - 20.0).abs() < 1e-6);
            }
        }
        let summary = summarize_errors(&errs);
        assert_eq!(summary.count, 12);
        assert!(summary.rms_px < 0.25, "rms={}", summary.rms_px);
        assert!(summary.p95_abs_px < 0.35, "p95={}", summary.p95_abs_px);
    }
}
