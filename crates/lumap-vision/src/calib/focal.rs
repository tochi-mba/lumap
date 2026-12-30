//! Learns a phone camera's focal length from three sources, combined by inverse variance:
//!
//! 1. The default phone guess (`0.70 * width` on 16:9, scaled by diagonal, 15% error).
//! 2. A pair of level vanishing directions roughly at a right angle (`f^2 = -(v1 . v2)` from the
//!    image middle), weighted with a 1 degree squareness floor and refused if a single pair
//!    disagrees with the guess by more than 2 errors.
//! 3. Two scans made with the same camera after turning it slightly while the projector stood
//!    still: shared `f`, shared `k1`, relative rotation (3) and translation direction (2) solved
//!    from camera-to-camera epipolar geometry only (never assuming zero translation). Accepted
//!    only when the misfit stays under 1 pixel per pair.
//!
//! Until `lenses-remembered` lands, callers key estimates by camera name and picture size via
//! [`LensKey`] so a crop, zoom, or resolution change is treated as a separate camera.

#[path = "focal_math.rs"]
mod math;

use super::directions::CameraIntrinsics;
use crate::depth::{add3, cross3, dot3, len3, norm3, scale3};
use crate::lens::LensDistortion;
use crate::stereo_fit::{median, mul_v, turn, M3};
use crate::stereo_pose::{Eye, Match, MIN_POINTS};
use lumap_core::geom::Vec2;
use math::{
    finite_diff_jacobian, has_coherent_projector_jump, huber_cost, is_radial_zoom_mismatch,
    least_norm, mul3, percentile_abs, pixel_ray, sampson_px, sandwich_focal_error, skew,
    solve_linear, spread_px, trimmed_rms,
};

/// Default one-sigma relative error of the phone focal-length guess.
pub const GUESS_ERROR_SHARE: f64 = 0.15;
/// Plain-English finish-sheet sentence once a scan has measured the camera's lens.
pub const KNOWN_LENS_SENTENCE: &str =
    "lumap now knows this camera's lens. Sizes are right to about 3 %.";
/// Plain-English scan-detail line when a turned-phone solve is refused because the projector moved.
pub const PROJECTOR_MOVED_DETAIL: &str =
    "The projector moved between the two scans, so the lens was not measured.";
/// Plain-English scan-detail line when a turned-phone solve succeeds.
pub const LEARNED_LENS_DETAIL: &str = "lumap learned this camera's lens from the two scans.";

/// Squareness uncertainty added to every right-angle vanishing-direction pair (degrees).
const SQUARENESS_DEG: f64 = 1.0;
/// Allowed angle range between two level directions for a right-angle focal estimate (degrees).
const MIN_RIGHT_ANGLE_DEG: f64 = 60.0;
const MAX_RIGHT_ANGLE_DEG: f64 = 120.0;
/// Maximum allowed discrepancy (in guess sigmas) for a single right-angle pair.
const MAX_SINGLE_PAIR_SIGMA: f64 = 2.0;

/// Maximum pairs kept during the turned-phone solve.
const MAX_PAIRS: usize = 1200;
/// Maximum radial distortion magnitude allowed for a phone lens solve.
const MAX_K1: f64 = 0.4;
/// Maximum allowed per-pair epipolar misfit (pixels) before refusing as projector-moved.
const MAX_MISFIT_PX: f64 = 1.0;
/// Maximum allowed one-sigma relative uncertainty in `ln(f)` for accepting a turned-phone solve.
const MAX_FOCAL_ERROR_SHARE: f64 = 0.05;
/// A second start counts as competitive when its trimmed RMS stays within this factor of the best.
const START_COMPETITIVE_FACTOR: f64 = 1.10;
/// All competitive starts must agree on focal length within this relative share (2%).
const START_AGREE_SHARE: f64 = 0.02;
/// Huber threshold in sigmas for the turned-phone solver.
const HUBER: f64 = 2.0;
/// Unknowns in the turned-phone solve: `ln(f)`, rotation (3), translation tangent (2), shared `k1`.
const UNKNOWNS: usize = 7;

/// Identifies a camera at one picture size so crop, zoom, or resolution changes stay separate.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LensKey {
    /// Camera device or slot name.
    pub camera: String,
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
}

impl LensKey {
    /// Builds a key for `camera` at `width x height`.
    #[must_use]
    pub fn new(camera: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            camera: camera.into(),
            width,
            height,
        }
    }
}

/// Where a [`FocalEstimate`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocalSource {
    /// Default phone guess from picture shape.
    Guess,
    /// Two roughly perpendicular level vanishing directions.
    RightAngle,
    /// Two scans with the same camera turned between them while the projector stood still.
    TurnedPhone,
    /// Inverse-variance combination of two or more estimates.
    Combined,
}

impl FocalSource {
    /// Short plain-English phrase describing the source.
    #[must_use]
    pub const fn phrase(self) -> &'static str {
        match self {
            Self::Guess => "from a guess",
            Self::RightAngle => "from a right angle",
            Self::TurnedPhone => "from a turned phone",
            Self::Combined => "combined",
        }
    }
}

/// A focal-length estimate with its one-sigma relative uncertainty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocalEstimate {
    /// Focal length in pixels.
    pub focal_px: f64,
    /// One-sigma uncertainty as a share of `focal_px` (for example `0.013` for 1.3%).
    pub error_share: f64,
    /// How this estimate was obtained.
    pub source: FocalSource,
    /// Shared radial distortion coefficient `k1` when solved alongside `focal_px`.
    pub k1: Option<f64>,
}

impl FocalEstimate {
    /// One-sigma uncertainty in pixels.
    #[must_use]
    pub fn sigma_px(&self) -> f64 {
        self.focal_px * self.error_share
    }

    /// True when the lens was measured from image evidence rather than only guessed.
    #[must_use]
    pub const fn is_measured(&self) -> bool {
        !matches!(self.source, FocalSource::Guess)
    }

    /// Plain-English line for the scan's finish sheet when the lens is known.
    #[must_use]
    pub const fn finish_sentence(&self) -> Option<&'static str> {
        if self.is_measured() {
            Some(KNOWN_LENS_SENTENCE)
        } else {
            None
        }
    }

    /// Expert detail line, avoiding technical jargon like "focal length".
    #[must_use]
    pub fn detail_line(&self) -> String {
        format!(
            "Lens: {:.0} px, +/- {:.1} %, {}",
            self.focal_px,
            self.error_share * 100.0,
            self.source.phrase()
        )
    }
}

/// Why a pair of scans did not yield a turned-phone lens measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocalRefused {
    /// Fewer shared projector points than needed to solve for the lens.
    TooFew,
    /// The two scans had different picture sizes (such as a zoom or crop change).
    DifferentSize,
    /// The projector moved between the two scans, so the lens was not measured.
    ProjectorMoved,
    /// The solve did not constrain the lens tightly enough to trust it.
    Unsure,
}

impl FocalRefused {
    /// Plain-English explanation for scan details.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::TooFew => {
                "Too few shared points were seen in both scans, so the lens was not measured."
            }
            Self::DifferentSize => {
                "The two scans had different picture sizes, so they were treated as different cameras."
            }
            Self::ProjectorMoved => PROJECTOR_MOVED_DETAIL,
            Self::Unsure => {
                "The two scans did not hold the lens steady enough to measure it reliably."
            }
        }
    }
}

/// Step 1: default phone guess (`0.70 * width` on 16:9, scaled by diagonal for other aspects).
#[must_use]
pub fn guess(cam_w: u32, cam_h: u32) -> FocalEstimate {
    FocalEstimate {
        focal_px: CameraIntrinsics::guess(cam_w, cam_h).focal,
        error_share: GUESS_ERROR_SHARE,
        source: FocalSource::Guess,
        k1: None,
    }
}

/// Step 2: focal length from two level vanishing directions relative to the image middle.
///
/// `v1` and `v2` are pixel offsets `(u - cx, v - cy)` from the optical center. Returns `None`
/// when the directions are outside 60 to 120 degrees apart (under `prior`), give a non-positive
/// `-(v1 . v2)`, or disagree with `prior` by more than 2 errors.
#[must_use]
pub fn from_right_angle(
    v1: Vec2,
    v2: Vec2,
    angle_err_rad: f64,
    prior: FocalEstimate,
) -> Option<FocalEstimate> {
    if !v1.is_finite()
        || !v2.is_finite()
        || !angle_err_rad.is_finite()
        || !prior.focal_px.is_finite()
        || !prior.error_share.is_finite()
        || prior.focal_px <= 1.0
        || prior.error_share <= 0.0
    {
        return None;
    }
    let ray1 = norm3([v1.x, v1.y, prior.focal_px]);
    let ray2 = norm3([v2.x, v2.y, prior.focal_px]);
    let between_deg = dot3(ray1, ray2).clamp(-1.0, 1.0).acos().to_degrees();
    if !(MIN_RIGHT_ANGLE_DEG..=MAX_RIGHT_ANGLE_DEG).contains(&between_deg) {
        return None;
    }
    let f_sq = -(v1.x * v2.x + v1.y * v2.y);
    if !f_sq.is_finite() || f_sq <= 1.0 {
        return None;
    }
    let focal_px = f_sq.sqrt();
    if (focal_px - prior.focal_px).abs() > MAX_SINGLE_PAIR_SIGMA * prior.sigma_px() {
        return None;
    }
    let len1 = (v1.x * v1.x + v1.y * v1.y + f_sq).sqrt();
    let len2 = (v2.x * v2.x + v2.y * v2.y + f_sq).sqrt();
    let sigma_theta = angle_err_rad.abs().hypot(SQUARENESS_DEG.to_radians());
    let error_share = (len1 * len2 / (2.0 * f_sq)) * sigma_theta;
    if !error_share.is_finite() || error_share <= 0.0 {
        return None;
    }
    Some(FocalEstimate {
        focal_px,
        error_share,
        source: FocalSource::RightAngle,
        k1: None,
    })
}

/// Step 6: combines two estimates by inverse variance (`1 / sigma^2`).
#[must_use]
pub fn combine(a: FocalEstimate, b: FocalEstimate) -> FocalEstimate {
    let sa = a.sigma_px().max(1e-6);
    let sb = b.sigma_px().max(1e-6);
    let wa = 1.0 / (sa * sa);
    let wb = 1.0 / (sb * sb);
    let total = wa + wb;
    let focal_px = (wa * a.focal_px + wb * b.focal_px) / total;
    let sigma = (1.0 / total).sqrt();
    FocalEstimate {
        focal_px,
        error_share: sigma / focal_px,
        source: FocalSource::Combined,
        k1: b.k1.or(a.k1),
    }
}

/// Steps 3 to 5: solves shared `f`, shared `k1`, rotation (3) and translation direction (2) from
/// camera-to-camera pairs linked through projector pixels.
///
/// Requires both scans to have the same picture size. Accepts only if the epipolar misfit stays
/// under 1 pixel per pair (confirming the projector stood still).
pub fn from_turned_phone(
    a: &Eye,
    b: &Eye,
    matches: &[Match],
) -> Result<FocalEstimate, FocalRefused> {
    if a.size != b.size || a.size.0 == 0 || a.size.1 == 0 {
        return Err(FocalRefused::DifferentSize);
    }
    let finite: Vec<(Vec2, Vec2)> = matches
        .iter()
        .filter(|m| m.a.is_finite() && m.b.is_finite())
        .map(|m| (m.a, m.b))
        .collect();
    if finite.len() < MIN_POINTS {
        return Err(FocalRefused::TooFew);
    }
    let thin = finite.len().div_ceil(MAX_PAIRS);
    let pairs: Vec<(Vec2, Vec2)> = finite.into_iter().step_by(thin).collect();
    let w = f64::from(a.size.0);
    let h = f64::from(a.size.1);
    let middle = a.middle();
    let base_lens = LensDistortion {
        k1: f64::midpoint(a.lens.k1, b.lens.k1).clamp(-MAX_K1, MAX_K1),
        k2: f64::midpoint(a.lens.k2, b.lens.k2),
        cx: middle.x,
        cy: middle.y,
        scale: w.max(h) * 0.5,
    };
    let (du, dv) = median_shift(&pairs).ok_or(FocalRefused::TooFew)?;
    let f_guess = guess(a.size.0, a.size.1).focal_px;
    let candidates = collect_turned_starts(w, middle, base_lens, &pairs, f_guess, du, dv);
    let best = candidates
        .iter()
        .min_by(|x, y| {
            let sx = cauchy_score(
                &TurnedModel::new(w, middle, base_lens, &pairs, x.1, x.2),
                x.0.x[0],
                x.3,
            );
            let sy = cauchy_score(
                &TurnedModel::new(w, middle, base_lens, &pairs, y.1, y.2),
                y.0.x[0],
                y.3,
            );
            sx.total_cmp(&sy)
        })
        .ok_or(FocalRefused::Unsure)?;
    let (first_fit, final_r, final_way, _) = (best.0.clone(), best.1, best.2, best.3);
    let first_rms = first_fit.rms_95;
    let final_model = TurnedModel::new(w, middle, base_lens, &pairs, final_r, final_way);
    let final_x0 = [first_fit.x[0], 0.0, 0.0, 0.0, 0.0, 0.0, first_fit.x[6]];
    let (fit, eval_x) = match refine_turned(&final_model, final_x0, 80) {
        Some(f) => {
            let x = f.x;
            (f, x)
        }
        None => (first_fit, final_x0),
    };
    if fit.sigma >= MAX_MISFIT_PX
        || fit.rms_95 >= MAX_MISFIT_PX
        || fit.p90 >= MAX_MISFIT_PX
        || has_coherent_projector_jump(&final_model, &eval_x, fit.sigma, matches)
    {
        return Err(FocalRefused::ProjectorMoved);
    }
    let (focal_px, k1) = (eval_x[0].exp(), eval_x[6]);
    let base_err = fit
        .unsure(0)
        .max(sandwich_focal_error(&final_model, &eval_x).unwrap_or(f64::INFINITY));
    let start_spread = competitive_focal_spread(&candidates, focal_px, first_rms);
    let error_share = (base_err * 1.20).hypot(0.5 * start_spread);
    if !focal_px.is_finite()
        || !k1.is_finite()
        || !error_share.is_finite()
        || error_share <= 0.0
        || error_share > MAX_FOCAL_ERROR_SHARE
        || !starts_agree(&candidates, focal_px, first_rms)
        || is_radial_zoom_mismatch(&final_model, &eval_x)
    {
        return Err(FocalRefused::Unsure);
    }
    Ok(FocalEstimate {
        focal_px,
        error_share,
        source: FocalSource::TurnedPhone,
        k1: (k1.abs() >= 1e-6 || !base_lens.is_identity()).then_some(k1),
    })
}

/// Largest relative focal-length disagreement across converged competitive starts.
fn competitive_focal_spread(
    candidates: &[(TurnedFit, M3, [f64; 3], f64)],
    best_f: f64,
    best_rms: f64,
) -> f64 {
    let limit = (best_rms * START_COMPETITIVE_FACTOR).clamp(1e-4, MAX_MISFIT_PX);
    let mut spread = 0.0_f64;
    for (fit, _, _, _) in candidates {
        if fit.rms_95 <= limit && fit.rms_95.is_finite() {
            let f = fit.x[0].exp();
            if f.is_finite() {
                spread = spread.max((f / best_f - 1.0).abs());
            }
        }
    }
    spread
}

/// Smooth Cauchy score at 2 px scale: sees small side walls without letting outliers dominate.
fn cauchy_score(model: &TurnedModel<'_>, f_ln: f64, k1: f64) -> f64 {
    let Some(r) = model.errors(&[f_ln, 0.0, 0.0, 0.0, 0.0, 0.0, k1]) else {
        return f64::INFINITY;
    };
    r.iter()
        .map(|v| {
            let s = v * v;
            s / (s + 4.0)
        })
        .sum()
}

fn refine_recentered(
    w: f64,
    middle: Vec2,
    base_lens: LensDistortion,
    pairs: &[(Vec2, Vec2)],
    r0: M3,
    way0: [f64; 3],
    f_seed: f64,
) -> Option<(TurnedFit, M3, [f64; 3], f64)> {
    let m1 = TurnedModel::new(w, middle, base_lens, pairs, r0, way0);
    let first = refine_turned(
        &m1,
        [f_seed.ln(), 0.0, 0.0, 0.0, 0.0, 0.0, base_lens.k1],
        80,
    )?;
    let (mid_r, mid_way, mid_k1) = m1.state(&first.x).unwrap_or((r0, way0, base_lens.k1));
    let m2 = TurnedModel::new(w, middle, base_lens, pairs, mid_r, mid_way);
    match refine_turned(&m2, [first.x[0], 0.0, 0.0, 0.0, 0.0, 0.0, mid_k1], 60) {
        Some(fit) => {
            let (br, bw, bk) = m2.state(&fit.x).unwrap_or((mid_r, mid_way, mid_k1));
            Some((fit, br, bw, bk))
        }
        None => Some((first, mid_r, mid_way, mid_k1)),
    }
}

fn collect_turned_starts(
    w: f64,
    middle: Vec2,
    base_lens: LensDistortion,
    pairs: &[(Vec2, Vec2)],
    f_guess: f64,
    du: f64,
    dv: f64,
) -> Vec<(TurnedFit, M3, [f64; 3], f64)> {
    let init_r = initial_rotation(pairs, &base_lens, middle, f_guess, du, dv);
    let mut way_seeds = vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    if let Some(way_lin) = initial_way(pairs, &base_lens, middle, f_guess, &init_r) {
        way_seeds.insert(0, way_lin);
    }
    let mut way_best: Option<(f64, [f64; 3])> = None;
    let mut candidates = Vec::new();
    for way in way_seeds {
        if let Some((fit, br, bw, bk)) =
            refine_recentered(w, middle, base_lens, pairs, init_r, way, f_guess)
        {
            let score = cauchy_score(
                &TurnedModel::new(w, middle, base_lens, pairs, br, bw),
                fit.x[0],
                bk,
            );
            if way_best.is_none_or(|(prev, _)| score < prev) {
                way_best = Some((score, bw));
            }
        }
    }
    let Some((_, primary_way)) = way_best else {
        return Vec::new();
    };
    for f_seed in [f_guess * 0.78, f_guess, f_guess * 1.28] {
        let r_seed = initial_rotation(pairs, &base_lens, middle, f_seed, du, dv);
        let mut best: Option<(f64, (TurnedFit, M3, [f64; 3], f64))> = None;
        let mut ways = vec![primary_way];
        if let Some(w_lin) = initial_way(pairs, &base_lens, middle, f_seed, &r_seed) {
            if dot3(w_lin, primary_way).abs() < 0.90 {
                ways.push(w_lin);
            }
        }
        for way in ways {
            if let Some(c) = refine_recentered(w, middle, base_lens, pairs, r_seed, way, f_seed) {
                let score = cauchy_score(
                    &TurnedModel::new(w, middle, base_lens, pairs, c.1, c.2),
                    c.0.x[0],
                    c.3,
                );
                if best.as_ref().is_none_or(|(prev, _)| score < *prev) {
                    best = Some((score, c));
                }
            }
        }
        if let Some((_, c)) = best {
            candidates.push(c);
        }
    }
    candidates
}

/// Requires at least two converged competitive starts agreeing on focal length within 2%.
fn starts_agree(candidates: &[(TurnedFit, M3, [f64; 3], f64)], best_f: f64, best_rms: f64) -> bool {
    let limit = (best_rms * START_COMPETITIVE_FACTOR).clamp(1e-4, MAX_MISFIT_PX);
    let mut competitive = 0usize;
    for (fit, _, _, _) in candidates {
        if fit.rms_95 <= limit && fit.rms_95.is_finite() {
            competitive += 1;
            let f = fit.x[0].exp();
            if !f.is_finite() || (f / best_f - 1.0).abs() > START_AGREE_SHARE {
                return false;
            }
        }
    }
    competitive >= 2
}

fn median_shift(pairs: &[(Vec2, Vec2)]) -> Option<(f64, f64)> {
    let mut dxs: Vec<f64> = pairs.iter().map(|(a, b)| b.x - a.x).collect();
    let mut dys: Vec<f64> = pairs.iter().map(|(a, b)| b.y - a.y).collect();
    Some((median(&mut dxs)?, median(&mut dys)?))
}

/// Refines a pure-rotation seed `R0` starting from the median pixel shift `(du, dv)`.
///
/// Only used to initialize the 7-unknown solve; translation is always solved jointly afterwards.
fn initial_rotation(
    pairs: &[(Vec2, Vec2)],
    lens: &LensDistortion,
    middle: Vec2,
    f: f64,
    du: f64,
    dv: f64,
) -> M3 {
    let r_seed = turn([-dv.atan2(f), du.atan2(f), 0.0]);
    let rays: Vec<([f64; 3], Vec2)> = pairs
        .iter()
        .step_by(pairs.len().div_ceil(180))
        .map(|(a, b)| (pixel_ray(lens.undistort(*a), f, middle), lens.undistort(*b)))
        .collect();
    let eval = |w: [f64; 3]| -> Option<Vec<f64>> {
        let r = mul3(&turn(w), &r_seed);
        let mut out = Vec::with_capacity(rays.len() * 2);
        for (ra, pb) in &rays {
            let q = mul_v(&r, *ra);
            if q[2] <= 0.1 {
                return None;
            }
            out.push(middle.x + f * q[0] / q[2] - pb.x);
            out.push(middle.y + f * q[1] / q[2] - pb.y);
        }
        Some(out)
    };
    let mut w = [0.0; 3];
    let Some(mut err) = eval(w) else {
        return r_seed;
    };
    for _ in 0..8 {
        let Some(sigma) = spread_px(&err) else { break };
        let was = huber_cost(&err, sigma);
        let mut jac: Vec<Vec<f64>> = Vec::with_capacity(3);
        for k in 0..3 {
            let mut up = w;
            let mut dn = w;
            up[k] += 1e-6;
            dn[k] -= 1e-6;
            let (eu, ed) = (eval(up), eval(dn));
            let col = match (eu, ed) {
                (Some(u), Some(d)) => u.iter().zip(&d).map(|(a, b)| (a - b) / 2e-6).collect(),
                _ => vec![0.0; err.len()],
            };
            jac.push(col);
        }
        let weights: Vec<f64> = err
            .iter()
            .map(|v| (HUBER * sigma / v.abs().max(1e-300)).min(1.0))
            .collect();
        let wdot = |a: &[f64], b: &[f64]| -> f64 {
            weights
                .iter()
                .zip(a.iter().zip(b))
                .map(|(wt, (av, bv))| wt * av * bv)
                .sum()
        };
        let mut normal: Vec<Vec<f64>> = jac
            .iter()
            .map(|a| jac.iter().map(|b| wdot(a, b)).collect())
            .collect();
        for (i, row) in normal.iter_mut().enumerate() {
            row[i] += 1e-3 * row[i].max(1e-9);
        }
        let pull: Vec<f64> = jac.iter().map(|a| wdot(a, &err)).collect();
        let Some(step) = solve_linear(&normal, &pull) else {
            break;
        };
        let next_w = [w[0] - step[0], w[1] - step[1], w[2] - step[2]];
        if let Some(next_err) = eval(next_w) {
            let now = huber_cost(&next_err, sigma);
            if now < was {
                let gained = (was - now) / was.max(1e-12);
                w = next_w;
                err = next_err;
                if gained < 1e-5 {
                    break;
                }
            } else {
                break;
            }
        } else {
            break;
        }
    }
    mul3(&turn(w), &r_seed)
}

/// Linear initial estimate of translation direction `t` from `t . ((R0 ra) x rb) = 0`.
fn initial_way(
    pairs: &[(Vec2, Vec2)],
    lens: &LensDistortion,
    middle: Vec2,
    f: f64,
    r0: &M3,
) -> Option<[f64; 3]> {
    let rows: Vec<[f64; 3]> = pairs
        .iter()
        .map(|(a, b)| {
            let ra = pixel_ray(lens.undistort(*a), f, middle);
            let rb = pixel_ray(lens.undistort(*b), f, middle);
            cross3(mul_v(r0, ra), rb)
        })
        .collect();
    let v = least_norm(&rows)?;
    let len = len3([v[0], v[1], v[2]]);
    (len > 1e-9).then(|| norm3([v[0], v[1], v[2]]))
}

struct TurnedModel<'a> {
    width: f64,
    middle: Vec2,
    base_lens: LensDistortion,
    pairs: &'a [(Vec2, Vec2)],
    first_r: M3,
    first_way: [f64; 3],
    across: ([f64; 3], [f64; 3]),
}

impl<'a> TurnedModel<'a> {
    fn new(
        width: f64,
        middle: Vec2,
        base_lens: LensDistortion,
        pairs: &'a [(Vec2, Vec2)],
        first_r: M3,
        first_way: [f64; 3],
    ) -> Self {
        let first_way = norm3(first_way);
        let aside = if first_way[0].abs() < 0.7 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let e1 = norm3(cross3(first_way, aside));
        let e2 = cross3(first_way, e1);
        Self {
            width,
            middle,
            base_lens,
            pairs,
            first_r,
            first_way,
            across: (e1, e2),
        }
    }

    fn state(&self, x: &[f64; UNKNOWNS]) -> Option<(M3, [f64; 3], f64)> {
        let f = x[0].exp();
        let k1 = x[6];
        if !f.is_finite()
            || f < 0.35 * self.width
            || f > 2.5 * self.width
            || !k1.is_finite()
            || k1.abs() > MAX_K1
        {
            return None;
        }
        let rot = mul3(&turn([x[1], x[2], x[3]]), &self.first_r);
        let bend = add3(scale3(self.across.0, x[4]), scale3(self.across.1, x[5]));
        let way = norm3(add3(self.first_way, bend));
        Some((rot, way, k1))
    }

    fn errors(&self, x: &[f64; UNKNOWNS]) -> Option<Vec<f64>> {
        let (rot, way, k1) = self.state(x)?;
        let f = x[0].exp();
        let lens = LensDistortion {
            k1,
            ..self.base_lens
        };
        let e = mul3(&skew(way), &rot);
        let mut out = Vec::with_capacity(self.pairs.len());
        for (pa, pb) in self.pairs {
            let ra = pixel_ray(lens.undistort(*pa), f, self.middle);
            let rb = pixel_ray(lens.undistort(*pb), f, self.middle);
            let r = sampson_px(&e, ra, rb, f);
            if !r.is_finite() {
                return None;
            }
            out.push(r);
        }
        Some(out)
    }
}

#[derive(Clone)]
struct TurnedFit {
    x: [f64; UNKNOWNS],
    sigma: f64,
    rms_95: f64,
    p90: f64,
    normal: Vec<Vec<f64>>,
}

impl TurnedFit {
    fn unsure(&self, k: usize) -> f64 {
        let n = UNKNOWNS;
        let d: Vec<f64> = (0..n).map(|i| self.normal[i][i].sqrt() + 1e-30).collect();
        let mut m = self.normal.clone();
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v /= d[i] * d[j];
            }
            row[i] += 1e-12;
        }
        let mut unit = vec![0.0; n];
        unit[k] = 1.0;
        solve_linear(&m, &unit).map_or(f64::INFINITY, |v| self.sigma * v[k].max(0.0).sqrt() / d[k])
    }
}

fn refine_turned(
    model: &TurnedModel<'_>,
    mut x: [f64; UNKNOWNS],
    max_iters: usize,
) -> Option<TurnedFit> {
    let mut r = model.errors(&x)?;
    let mut damping = 1e-6_f64;
    let mut best_fit = None;
    for _ in 0..max_iters {
        let sigma = spread_px(&r)?;
        let was = huber_cost(&r, sigma);
        let slopes = finite_diff_jacobian(model, &x, &r);
        let weights: Vec<f64> = r
            .iter()
            .map(|v| (HUBER * sigma / v.abs().max(1e-300)).min(1.0))
            .collect();
        let wdot = |a: &[f64], b: &[f64]| -> f64 {
            weights
                .iter()
                .zip(a.iter().zip(b))
                .map(|(wt, (av, bv))| wt * av * bv)
                .sum()
        };
        let normal: Vec<Vec<f64>> = slopes
            .iter()
            .map(|a| slopes.iter().map(|b| wdot(a, b)).collect())
            .collect();
        let pull: Vec<f64> = slopes.iter().map(|a| wdot(a, &r)).collect();
        let scale: Vec<f64> = (0..UNKNOWNS)
            .map(|i| normal[i][i].max(0.0).sqrt().max(1e-12))
            .collect();
        let mut gained = 0.0;
        let mut step_max = 0.0_f64;
        let mut accepted = false;
        for _ in 0..12 {
            let mut damped: Vec<Vec<f64>> = (0..UNKNOWNS)
                .map(|i| {
                    (0..UNKNOWNS)
                        .map(|j| normal[i][j] / (scale[i] * scale[j]))
                        .collect()
                })
                .collect();
            for (i, row) in damped.iter_mut().enumerate() {
                row[i] += damping + 1e-12;
            }
            let scaled_pull: Vec<f64> = (0..UNKNOWNS).map(|i| pull[i] / scale[i]).collect();
            let next = solve_linear(&damped, &scaled_pull).and_then(|d| {
                let step: [f64; UNKNOWNS] = std::array::from_fn(|i| d[i] / scale[i]);
                let y: [f64; UNKNOWNS] = std::array::from_fn(|i| x[i] - step[i]);
                let errors = model.errors(&y)?;
                Some((y, errors, step))
            });
            if let Some((y, errors, step)) = next {
                let now = huber_cost(&errors, sigma);
                if now < was {
                    gained = (was - now) / was.max(1e-12);
                    step_max = step.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
                    x = y;
                    r = errors;
                    damping = (damping * 0.3).max(1e-12);
                    accepted = true;
                    break;
                }
            }
            damping = (damping * 5.0).min(1e9);
        }
        best_fit = Some(TurnedFit {
            x,
            sigma,
            rms_95: trimmed_rms(&r, 0.95),
            p90: percentile_abs(&r, 0.90),
            normal,
        });
        if !accepted || (gained < 1e-10 && step_max < 1e-7) {
            break;
        }
    }
    best_fit
}

#[cfg(test)]
#[path = "focal_turned_tests.rs"]
mod turned_tests;
