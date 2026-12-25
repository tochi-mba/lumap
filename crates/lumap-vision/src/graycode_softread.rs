//! Sub-pixel Gray-code coordinate refinement from stripe grey values.
//!
//! After the rough bit-by-bit decode places each camera pixel within a stripe band, this module
//! compares the exposure-normalized pair differences `o_b = P_b/g_b - Q_b/h_b` against the
//! expected profile `m_b(p)` in `[-1, 1]`: each stripe's `+1/-1` square wave convolved with a
//! box one camera pixel wide (the local slope) and a Gaussian of the local blur estimated per
//! 32 px camera tile and per axis in [`crate::focus`].
//!
//! Searching quarter-pixel steps within `max(0.75 * band, 12)` projector pixels around the rough
//! reading using the positive normalized correlation
//! `c(p) = sum(w o m) / sqrt(sum(w m^2) * sum(w o^2))` with `w = 1 / noise^2` (zero weight for
//! clipped pairs and pairs that do not switch across the search window) refines the reading via a
//! parabola through the best three steps. Ambiguous, low-score, or rough-bit-disagreeing fits are
//! rejected so the rough reading stays intact.

use std::cell::OnceCell;

use crate::focus::{BLUR_LEVELS, BLUR_SIGMAS, BLUR_TILE};

/// Step size in projector pixels for the template lookup tables and search grid.
const STEP: f32 = 0.25;
/// Number of quarter-pixel samples per projector pixel.
const STEPS_PER_PX: usize = 4;
/// Minimum half-width of the local search window, in projector pixels.
const MIN_HALF_SEARCH: f32 = 12.0;
/// Fraction of the rough band width searched on each side of the rough reading.
const BAND_SEARCH_SHARE: f32 = 0.75;
/// Minimum positive normalized correlation required to accept a refined reading.
const ACCEPT_SCORE: f32 = 0.9;
/// Minimum distance in projector pixels between the best peak and a competing peak.
const SECOND_PEAK_DIST: f32 = 4.0;
/// Score margin a competing peak more than [`SECOND_PEAK_DIST`] away must stay below.
const SECOND_PEAK_MARGIN: f32 = 0.05;
/// Minimum peak-to-peak model swing across the search window for a pair to count as switching.
const SWITCH_SPAN: f32 = 0.05;
/// Highest bit index backed by a full periodic table; higher bits use the step-edge table.
const PERIODIC_MAX_BIT: usize = 5;
/// Fraction of direct contrast below which a switching pair counts as carrying grey information.
const SATURATED_RATIO: f32 = 0.95;
/// Raw pixel brightness at or above which a sensor pixel is considered clipped.
pub(crate) const CLIPPED: u8 = 250;
/// Minimum samples needed before trusting a tile's local pixel-width slope.
const MIN_SLOPE_SAMPLES: usize = 8;

/// Error function approximation (Abramowitz and Stegun 7.1.26, max error < 1.5e-7).
fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * ax);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
            * (-ax * ax).exp();
    sign * y
}

/// Antiderivative of `erf(v)`: `v * erf(v) + exp(-v^2) / sqrt(pi)`.
fn step_antideriv(v: f64) -> f64 {
    v * erf(v) + (-v * v).exp() * std::f64::consts::FRAC_2_SQRT_PI * 0.5
}

/// A `-1 -> +1` step at `0`, convolved with a Gaussian of std `sigma` and a box of width `box_w`.
pub(crate) fn step_box_gauss(u: f64, sigma: f64, box_w: f64) -> f64 {
    let h = 0.5 * box_w.max(0.0);
    let s = sigma.max(0.0) * std::f64::consts::SQRT_2;
    if s <= 1e-4 * h.max(1.0) {
        if h <= 1e-6 {
            return if u >= 0.0 { 1.0 } else { -1.0 };
        }
        return (u / h).clamp(-1.0, 1.0);
    }
    if h <= 1e-4 * s {
        return erf(u / s);
    }
    if u - h >= 4.5 * s {
        return 1.0;
    }
    if u + h <= -4.5 * s {
        return -1.0;
    }
    let f1 = step_antideriv((u + h) / s);
    let f2 = step_antideriv((u - h) / s);
    ((s / (2.0 * h)) * (f1 - f2)).clamp(-1.0, 1.0)
}

/// Exact periodic Gray-code bit profile (`-1` / `+1`) smoothed by Gaussian `sigma` and box `box_w`.
pub(crate) fn periodic_wave(p: f64, bit: u32, sigma: f64, box_w: f64) -> f64 {
    let half = f64::from(1u32 << bit.min(20));
    let bar = 2.0 * half;
    let period = 2.0 * bar;
    let pr = p.rem_euclid(period);
    let reach = 4.5 * sigma.max(0.0) * std::f64::consts::SQRT_2 + 0.5 * box_w.max(0.0);
    let pairs = ((reach / period).ceil() as i64).max(1) + 1;
    let mut sum = -1.0f64;
    for m in (-2 * pairs)..(2 * pairs) {
        let edge = half + m as f64 * bar;
        let sign = if m.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
        sum += sign * step_box_gauss(pr - edge, sigma, box_w);
    }
    sum.clamp(-1.0, 1.0)
}

/// Quarter-pixel lookup tables for one `(sigma, box_w)` blur level.
pub(crate) struct BlurProfile {
    /// Periodic tables for bits `0..=5` (`bar = 2..=64 px`).
    periodic: [Vec<f32>; PERIODIC_MAX_BIT + 1],
    /// Isolated step-edge table centered at index `step_half_idx`, used for bits `>= 6`.
    step: Vec<f32>,
    /// Index in `step` corresponding to offset `0.0`.
    step_half_idx: usize,
}

/// Expected 80th-percentile `|m_b|` for `focus::WIDTHS = [4, 8, 16, 32]` (bits `1..=4`) over a
/// [`BlurProfile`]'s quarter-pixel samples.
///
/// `|m_b|` only grows from a stripe's edge to its middle, so the percentile is its value at one
/// distance from an edge, and no table has to be built to know it.
fn expected_p80(sigma: f32, box_w: f32) -> [f32; 4] {
    std::array::from_fn(|k| {
        let bit = k as u32 + 1;
        let half = 1usize << bit;
        // A period is four half stripes. In order of size, its samples are two on an edge, then
        // four at each quarter pixel from it.
        let rank = ((4 * half * STEPS_PER_PX - 1) * 4) / 5;
        let from_edge = (rank + 2) / 4;
        let p = half as f64 + from_edge as f64 / STEPS_PER_PX as f64;
        periodic_wave(p, bit, f64::from(sigma), f64::from(box_w)).abs() as f32
    })
}

impl BlurProfile {
    fn build(sigma: f32, box_w: f32) -> Self {
        let sig = f64::from(sigma.max(0.0));
        let bw = f64::from(box_w.max(0.0));
        let periodic: [Vec<f32>; PERIODIC_MAX_BIT + 1] = std::array::from_fn(|bit| {
            let period = 1usize << (bit + 2);
            let n = period * STEPS_PER_PX;
            (0..n)
                .map(|i| periodic_wave(i as f64 / STEPS_PER_PX as f64, bit as u32, sig, bw) as f32)
                .collect()
        });
        let half_px = (4.5 * sig * std::f64::consts::SQRT_2 + 0.5 * bw)
            .ceil()
            .max(1.0) as usize;
        let step_half_idx = half_px * STEPS_PER_PX;
        let step_len = 2 * step_half_idx + 1;
        let step: Vec<f32> = (0..step_len)
            .map(|i| {
                let d = (i as f64 - step_half_idx as f64) / STEPS_PER_PX as f64;
                step_box_gauss(d, sig, bw) as f32
            })
            .collect();
        Self {
            periodic,
            step,
            step_half_idx,
        }
    }

    #[inline]
    fn eval_step(&self, d: f32) -> f32 {
        if self.step.is_empty() {
            return if d >= 0.0 { 1.0 } else { -1.0 };
        }
        let idx_f = d * STEPS_PER_PX as f32 + self.step_half_idx as f32;
        if idx_f <= 0.0 {
            -1.0
        } else if idx_f >= (self.step.len() - 1) as f32 {
            1.0
        } else {
            self.step[idx_f.round() as usize]
        }
    }

    /// [`Self::eval`] read linearly between its quarter-pixel samples. The search only ever asks
    /// at a sample, but a refined coordinate lies between them, and on a sharp stripe an eighth
    /// of a pixel moves the expected value by a tenth of its swing: a remainder the reading's
    /// error must not take for misfit (`graycode_error`).
    pub(crate) fn eval_between(&self, bit: u32, p: f32) -> f32 {
        let q = p * STEPS_PER_PX as f32;
        let lo = q.floor();
        let t = q - lo;
        let a = self.eval(bit, lo / STEPS_PER_PX as f32);
        let b = self.eval(bit, (lo + 1.0) / STEPS_PER_PX as f32);
        a + (b - a) * t
    }

    /// Evaluates the expected stripe value in `[-1, 1]` for `bit` at projector coordinate `p`.
    #[inline]
    pub(crate) fn eval(&self, bit: u32, p: f32) -> f32 {
        if (bit as usize) <= PERIODIC_MAX_BIT {
            let table = &self.periodic[bit as usize];
            let n = table.len() as i64;
            let idx = (p * STEPS_PER_PX as f32).round() as i64;
            return table[idx.rem_euclid(n) as usize];
        }
        let half = f64::from(1u32 << bit.min(20));
        let bar = 2.0 * half;
        let period = 2.0 * bar;
        let pr = f64::from(p).rem_euclid(period);
        let wrap = |d: f64| {
            if d > bar {
                d - period
            } else if d < -bar {
                d + period
            } else {
                d
            }
        };
        let dr = wrap(pr - half);
        let df = wrap(pr - (half + bar));
        if dr.abs() <= df.abs() {
            self.eval_step(dr as f32)
        } else {
            -self.eval_step(df as f32)
        }
    }
}

/// Every [`BLUR_SIGMAS`] level for one quantized camera-pixel width `box_w`. A level's profile is
/// built when a tile first uses it: most of them never are.
struct BlurTableSet {
    /// The camera-pixel width, projector pixels.
    box_w: f32,
    /// Profiles indexed as [`BLUR_SIGMAS`].
    profiles: Vec<OnceCell<BlurProfile>>,
    /// Expected 80th-percentile contrasts per blur level for `focus::WIDTHS`.
    expected_p80: [[f32; 4]; BLUR_LEVELS],
}

impl BlurTableSet {
    fn new(box_w: f32) -> Self {
        Self {
            box_w,
            profiles: (0..BLUR_LEVELS).map(|_| OnceCell::new()).collect(),
            expected_p80: BLUR_SIGMAS.map(|sigma| expected_p80(sigma, box_w)),
        }
    }
}

/// Cache of [`BlurTableSet`] keyed by `box_w` quantized to 0.5 projector pixel steps.
#[derive(Default)]
pub(crate) struct ProfileCache {
    entries: Vec<(u32, BlurTableSet)>,
}

impl ProfileCache {
    pub(crate) fn get_or_build_indexed(&mut self, box_w: f32) -> (usize, &[[f32; 4]]) {
        let key = (box_w.clamp(0.5, 16.0) * 2.0).round() as u32;
        let idx = if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            pos
        } else {
            let bw = key as f32 * 0.5;
            self.entries.push((key, BlurTableSet::new(bw)));
            self.entries.len() - 1
        };
        (idx, &self.entries[idx].1.expected_p80)
    }

    #[inline]
    pub(crate) fn profile(&self, cache_idx: usize, sigma_idx: usize) -> &BlurProfile {
        let set = &self.entries[cache_idx].1;
        set.profiles[sigma_idx]
            .get_or_init(|| BlurProfile::build(BLUR_SIGMAS[sigma_idx], set.box_w))
    }
}

/// One stripe pair's exposure-normalized difference and inverse-variance weight.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PairObs {
    /// Gray-code bit index (`0` = finest).
    pub bit: u32,
    /// `P_b / g_b - Q_b / h_b` in exposure-normalized brightness units.
    pub obs: f32,
    /// Inverse-variance weight (`1 / noise^2`), or `0.0` for clipped/missing pairs.
    pub weight: f32,
}

/// Parameters describing the rough reading and search limits for one pixel axis.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AxisQuery {
    /// Rough projector coordinate from the bit-by-bit decoder.
    pub rough_coord: f32,
    /// Rough integer coordinate (or transition boundary if `rough_on_edge`).
    pub rough_value: u32,
    /// Lowest unresolved bit index from the rough decoder.
    pub rough_unknown: u32,
    /// True when the rough decoder recovered a verified stripe transition.
    pub rough_on_edge: bool,
    /// Projector extent along this axis in pixels.
    pub axis_size: u32,
    /// Estimated direct light amplitude `d` at this pixel (used for saturation checks).
    pub direct: f32,
}

/// Refines one axis of a camera pixel using positive normalized correlation against `profile`.
///
/// Returns `Some(refined_coord)` only when the peak exceeds [`ACCEPT_SCORE`], no second peak
/// more than [`SECOND_PEAK_DIST`] away comes close, and the refined position agrees with the
/// rough reading's bits. Otherwise returns `None` so the caller keeps the rough reading.
pub(crate) fn refine_axis(
    profile: &BlurProfile,
    query: AxisQuery,
    pairs: &[PairObs],
    scores: &mut Vec<f32>,
) -> Option<f32> {
    refine_axis_scored(profile, query, pairs, scores).map(|r| r.coord)
}

/// Projector pixels from the peak beyond which the fit's posterior counts as "elsewhere".
const FAR_PX: f32 = 2.0;

/// A refined axis with what its fit says about being elsewhere (see `graycode_error`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Refined {
    /// The refined projector coordinate.
    pub coord: f32,
    /// The fit's posterior chance that the true place is over [`FAR_PX`] from its peak, over
    /// the search window, with a flat prior: each step weighs `exp(-chi2 / 2)`, where a step's
    /// `chi2` above the peak's is `oo (c_peak^2 - c^2) / 2` (`oo = sum(w o^2)` with
    /// `w = 1 / noise^2` a photo; a pair's difference carries twice that variance).
    pub far: f32,
    /// Half the search window, projector pixels: places nearer than this are weighed by `far`.
    pub window: f32,
}

/// [`refine_axis`], also returning what the fit says about being elsewhere.
pub(crate) fn refine_axis_scored(
    profile: &BlurProfile,
    query: AxisQuery,
    pairs: &[PairObs],
    scores: &mut Vec<f32>,
) -> Option<Refined> {
    if query.axis_size < 2 || pairs.is_empty() || !query.rough_coord.is_finite() {
        return None;
    }
    let band_w = (1u32 << query.rough_unknown.min(20)) as f32;
    let half_search = (BAND_SEARCH_SHARE * band_w).max(MIN_HALF_SEARCH);
    let max_p = (query.axis_size as f32 - 0.5).max(0.5);
    let lo_raw = (query.rough_coord - half_search).max(0.5);
    let hi_raw = (query.rough_coord + half_search).min(max_p);
    let k_lo = (lo_raw * STEPS_PER_PX as f32).ceil() as i64;
    let k_hi = (hi_raw * STEPS_PER_PX as f32).floor() as i64;
    if k_hi < k_lo + 2 {
        return None;
    }
    let n_steps = (k_hi - k_lo + 1) as usize;

    let (active, n_active, oo, has_grey) =
        select_active_pairs(profile, pairs, query.axis_size, query.direct, k_lo, k_hi)?;
    if query.rough_unknown >= 2 && !has_grey {
        return None;
    }
    if oo <= 1e-6 {
        return None;
    }

    scores.clear();
    scores.reserve(n_steps);
    let mut best_i = 0usize;
    let mut best_c = 0.0f32;
    for step in 0..n_steps {
        let p = (k_lo + step as i64) as f32 * STEP;
        let mut dot = 0.0f32;
        let mut mm = 0.0f32;
        for &(bit, obs, w) in &active[..n_active] {
            let m = profile.eval(bit, p);
            dot += w * obs * m;
            mm += w * m * m;
        }
        let c = if dot > 0.0 && mm > 1e-6 {
            (dot / (mm * oo).sqrt()).min(1.0)
        } else {
            0.0
        };
        if c > best_c {
            best_c = c;
            best_i = step;
        }
        scores.push(c);
    }
    if best_c <= ACCEPT_SCORE {
        return None;
    }

    let min_away_steps = (SECOND_PEAK_DIST * STEPS_PER_PX as f32).ceil() as usize;
    let rival_limit = best_c - SECOND_PEAK_MARGIN;
    for (i, &c) in scores.iter().enumerate() {
        if i.abs_diff(best_i) > min_away_steps && c >= rival_limit {
            return None;
        }
    }
    let far_steps = (FAR_PX * STEPS_PER_PX as f32).round() as usize;
    let (mut near_mass, mut far_mass) = (0.0f64, 0.0f64);
    for (i, &c) in scores.iter().enumerate() {
        let d_chi2 = f64::from(oo) * f64::from(best_c * best_c - c * c).max(0.0) / 2.0;
        let mass = (-d_chi2 / 2.0).exp();
        if i.abs_diff(best_i) > far_steps {
            far_mass += mass;
        } else {
            near_mass += mass;
        }
    }
    let far = (far_mass / (near_mass + far_mass).max(1e-300)) as f32;

    let mut refined = (k_lo + best_i as i64) as f32 * STEP;
    if best_i > 0 && best_i + 1 < scores.len() {
        let ym = scores[best_i - 1];
        let y0 = scores[best_i];
        let yp = scores[best_i + 1];
        let denom = ym - 2.0 * y0 + yp;
        if denom < -1e-9 {
            let delta = (0.5 * (ym - yp) / denom).clamp(-0.5, 0.5);
            refined += delta * STEP;
        }
    }
    let refined = refined.clamp(0.5, max_p);

    let (agree_lo, agree_hi) = agreement_bounds(query, band_w);
    (refined >= agree_lo && refined <= agree_hi).then_some(Refined {
        coord: refined,
        far,
        window: half_search,
    })
}

type ActivePairs = ([(u32, f32, f32); 20], usize, f32, bool);

fn select_active_pairs(
    profile: &BlurProfile,
    pairs: &[PairObs],
    axis_size: u32,
    direct: f32,
    k_lo: i64,
    k_hi: i64,
) -> Option<ActivePairs> {
    let mut active = [(0u32, 0.0f32, 0.0f32); 20];
    let mut n_active = 0usize;
    let mut oo = 0.0f32;
    let mut has_grey = false;
    let mut first_const: Option<(u32, f32, f32)> = None;

    for p in pairs {
        if p.weight <= 0.0 || !p.obs.is_finite() {
            continue;
        }
        if (1u64 << p.bit.min(31)) >= u64::from(axis_size) {
            continue;
        }
        let mut m_min = f32::INFINITY;
        let mut m_max = f32::NEG_INFINITY;
        let mut k = k_lo;
        while k <= k_hi {
            let m = profile.eval(p.bit, k as f32 * STEP);
            m_min = m_min.min(m);
            m_max = m_max.max(m);
            k += 2;
        }
        let m_end = profile.eval(p.bit, k_hi as f32 * STEP);
        m_min = m_min.min(m_end);
        m_max = m_max.max(m_end);
        if m_max - m_min > SWITCH_SPAN {
            if n_active < active.len() {
                active[n_active] = (p.bit, p.obs, p.weight);
                n_active += 1;
                oo += p.weight * p.obs * p.obs;
                if direct > 0.0 {
                    let r = p.obs.abs() / direct;
                    if r > 0.05 && r < SATURATED_RATIO {
                        has_grey = true;
                    }
                }
            }
        } else if first_const.is_none() {
            first_const = Some((p.bit, p.obs, p.weight));
        }
    }
    if n_active == 0 {
        return None;
    }
    // A single switching pair yields a flat correlation plateau unless paired with one unclipped
    // non-switching anchor pair to fix the amplitude scale.
    if n_active == 1 {
        let anchor = first_const?;
        active[n_active] = anchor;
        n_active += 1;
        oo += anchor.2 * anchor.1 * anchor.1;
    }
    Some((active, n_active, oo, has_grey))
}

fn agreement_bounds(query: AxisQuery, band_w: f32) -> (f32, f32) {
    if query.rough_on_edge {
        let half = (1u32 << query.rough_unknown.clamp(1, 20)) as f32 * 0.5;
        let margin = half.max(1.0);
        (
            query.rough_value as f32 - margin,
            query.rough_value as f32 + margin,
        )
    } else if query.rough_unknown == 0 {
        let v = query.rough_value as f32;
        (v - 1.0, v + 2.0)
    } else {
        let low = (1u32 << query.rough_unknown.min(20)) - 1;
        let b_lo = (query.rough_value & !low) as f32;
        (b_lo - 0.5, b_lo + band_w + 0.5)
    }
}

/// Estimates local camera-pixel width (`|dp/dx|` and `|dp/dy|`, in projector pixels) per 32 px
/// camera tile from the rough coordinate map.
pub(crate) fn estimate_tile_slopes(
    proj: &[[f32; 2]],
    cw: u32,
    ch: u32,
    proj_w: u32,
    proj_h: u32,
) -> (Vec<f32>, Vec<f32>) {
    let cols = cw.div_ceil(BLUR_TILE);
    let rows = ch.div_ceil(BLUR_TILE);
    let n_tiles = cols as usize * rows as usize;
    let fallback_x = (proj_w as f32 / cw.max(1) as f32).clamp(0.5, 16.0);
    let fallback_y = (proj_h as f32 / ch.max(1) as f32).clamp(0.5, 16.0);
    if n_tiles == 0 || cw == 0 || ch == 0 {
        return (vec![fallback_x; n_tiles], vec![fallback_y; n_tiles]);
    }
    let mut xs: Vec<Vec<f32>> = (0..n_tiles).map(|_| Vec::new()).collect();
    let mut ys: Vec<Vec<f32>> = (0..n_tiles).map(|_| Vec::new()).collect();
    let mut all_x = Vec::new();
    let mut all_y = Vec::new();
    let w = cw as usize;
    for y in 0..ch {
        for x in 0..cw {
            let i = y as usize * w + x as usize;
            let p = proj[i];
            if !p[0].is_finite() || !p[1].is_finite() {
                continue;
            }
            let tidx = ((y / BLUR_TILE) * cols + (x / BLUR_TILE)) as usize;
            if x + 1 < cw {
                let q = proj[i + 1];
                if q[0].is_finite() {
                    let d = (q[0] - p[0]).abs();
                    if (0.25..=16.0).contains(&d) {
                        xs[tidx].push(d);
                        if all_x.len() < 4096 {
                            all_x.push(d);
                        }
                    }
                }
            }
            if y + 1 < ch {
                let q = proj[i + w];
                if q[1].is_finite() {
                    let d = (q[1] - p[1]).abs();
                    if (0.25..=16.0).contains(&d) {
                        ys[tidx].push(d);
                        if all_y.len() < 4096 {
                            all_y.push(d);
                        }
                    }
                }
            }
        }
    }
    let med = |vals: &mut [f32], fb: f32| {
        if vals.len() < MIN_SLOPE_SAMPLES {
            return fb;
        }
        let mid = vals.len() / 2;
        let (_, &mut v, _) = vals.select_nth_unstable_by(mid, f32::total_cmp);
        v.clamp(0.5, 16.0)
    };
    let gx = med(&mut all_x, fallback_x);
    let gy = med(&mut all_y, fallback_y);
    let tx = xs.iter_mut().map(|v| med(v, gx)).collect();
    let ty = ys.iter_mut().map(|v| med(v, gy)).collect();
    (tx, ty)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::focus::{bit_of, pixel, TileContrast};
    use crate::graycode::{Axis, DecodeSettings, Decoder, GrayCode, PatternFrame};
    use crate::Gray;

    #[test]
    fn erf_and_step_box_gauss_match_analytic_values() {
        assert!(erf(0.0).abs() < 1e-6);
        assert!((erf(1.0) - 0.842_700_8).abs() < 1e-5);
        assert!((erf(-1.0) + 0.842_700_8).abs() < 1e-5);
        assert!(step_box_gauss(0.0, 2.0, 1.0).abs() < 1e-6);
        assert!((step_box_gauss(10.0, 2.0, 1.0) - 1.0).abs() < 1e-3);
        assert!((step_box_gauss(-10.0, 2.0, 1.0) + 1.0).abs() < 1e-3);
        assert!((step_box_gauss(0.25, 0.0, 1.0) - 0.5).abs() < 1e-6);
        // Periodic wave matches Gray-code bit 0 and bit 1 bar centres and seams.
        assert!(periodic_wave(1.0, 0, 0.5, 0.5).abs() < 1e-4);
        assert!(periodic_wave(2.0, 0, 0.5, 0.5) > 0.7);
        assert!(periodic_wave(4.0, 0, 0.5, 0.5) < -0.7);
        assert!(periodic_wave(2.0, 1, 0.5, 0.5).abs() < 1e-4);
    }

    /// The blur level the readers choose for one tile's axis, as `refine_subpixel` does.
    fn chosen_sigma(observed: [Option<f32>; 4], slope: f32) -> f32 {
        let mut cache = ProfileCache::default();
        let (_, expected) = cache.get_or_build_indexed(slope);
        BLUR_SIGMAS[TileContrast::best_sigma_index(observed, [None; 4], expected)]
    }

    #[test]
    fn a_blur_between_the_old_levels_is_read_as_itself() {
        // One 32 px tile, 1.6 px of blur across and 2.5 px down: about halfway between the old
        // levels (1.25, 2 and 3 px), and read as one of those when there were no others.
        let kept = |cam: u32, blur: f64| {
            let p = 10.3 + 1.03 * f64::from(cam);
            pixel(
                |width| Some(100.0 * periodic_wave(p, bit_of(width), blur, 1.03).abs()),
                10.0,
            )
        };
        let mut tiles = TileContrast::new(BLUR_TILE, BLUR_TILE);
        for y in 0..BLUR_TILE {
            for x in 0..BLUR_TILE {
                tiles.push_pixel(x, y, kept(x, 1.6), kept(y, 2.5));
            }
        }
        for (is_y, blur) in [(false, 1.6f32), (true, 2.5)] {
            let got = chosen_sigma(tiles.tile_p80(0, 0, is_y), 1.03);
            assert!((got - blur).abs() <= 0.1, "{blur} px of blur read as {got}");
        }
    }

    #[test]
    fn a_blur_on_an_old_level_keeps_its_level() {
        for box_w in [1.0f32, 2.0, 4.0] {
            for sigma in [0.25f32, 0.75, 1.25, 2.0, 3.0, 4.5, 7.0, 11.0] {
                // The percentile taken the long way, over the profile's own samples.
                let profile = BlurProfile::build(sigma, box_w);
                let sampled: [f32; 4] = std::array::from_fn(|k| {
                    let mut mags: Vec<f32> =
                        profile.periodic[k + 1].iter().map(|v| v.abs()).collect();
                    mags.sort_by(f32::total_cmp);
                    mags[((mags.len() - 1) * 4) / 5]
                });
                for (a, b) in sampled.iter().zip(expected_p80(sigma, box_w)) {
                    assert!((a - b).abs() < 1e-5, "{sigma} px, box {box_w}: {a} {b}");
                }
                assert_eq!(chosen_sigma(sampled.map(Some), box_w), sigma);
            }
        }
    }

    #[test]
    fn synthetic_wall_blur_2px_exposure_1pct_hits_subpixel_target() {
        // 256 x 64 projector seen by a 200 x 32 camera at non-integer stride so every sub-pixel
        // phase is exercised, with blur sigma = 2.0 projector px, exposure jitter up to 1%, and
        // fresh pseudo-Gaussian noise per photo.
        let (pw, ph) = (256u32, 64u32);
        let (cw, ch) = (200u32, 32u32);
        let code = GrayCode::new(pw, ph);
        let mut dec = Decoder::new(&code, cw, ch);
        let true_px = |cx: u32| 20.3f64 + 1.03 * f64::from(cx);
        let true_py = |cy: u32| 10.2f64 + 1.03 * f64::from(cy);
        let mut rng = 0x1234_5678_9abc_def0u64;
        let mut next_u01 = || -> f64 {
            rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((rng >> 11) as f64) / ((1u64 << 53) as f64)
        };
        let mut next_gauss = || -> f64 {
            let u1 = next_u01().max(1e-9);
            let u2 = next_u01();
            (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
        };
        for (k, frame) in code.frames().iter().enumerate() {
            let gain = 1.0 + 0.01 * (k as f64 * 1.7).sin();
            let mut photo = Gray::new(cw, ch);
            for y in 0..ch {
                for x in 0..cw {
                    let px = true_px(x);
                    let py = true_py(y);
                    let base = match *frame {
                        PatternFrame::White => 140.0,
                        PatternFrame::Black => 20.0,
                        PatternFrame::Bit {
                            axis,
                            bit,
                            inverted,
                        } => {
                            let p = if axis == Axis::X { px } else { py };
                            let mut m = periodic_wave(p, bit, 2.0, 1.03);
                            if inverted {
                                m = -m;
                            }
                            20.0 + 60.0 * (1.0 + m)
                        }
                    };
                    let n = 0.5 * next_gauss();
                    photo.set(x, y, (base * gain + n).round().clamp(0.0, 255.0) as u8);
                }
            }
            dec.add(k, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        let mut errs = Vec::new();
        for y in 4..ch - 4 {
            for x in 10..cw - 10 {
                if let Some(got) = scan.correspondence.get(x, y) {
                    errs.push(got.x - true_px(x));
                }
            }
        }
        assert!(errs.len() > 2000, "only {} readings", errs.len());
        let within = errs.iter().filter(|e| e.abs() <= 0.15).count();
        let share = within as f64 / errs.len() as f64;
        let mean_shift = errs.iter().sum::<f64>() / errs.len() as f64;
        assert!(
            share >= 0.68,
            "only {:.1}% within 0.15 px (mean shift {mean_shift:+.4})",
            share * 100.0
        );
        assert!(mean_shift.abs() < 0.05, "mean shift {mean_shift:+.4}");
    }

    #[test]
    fn bounced_light_and_ambiguous_peaks_are_rejected() {
        let profile = BlurProfile::build(2.0, 1.0);
        let mut scores = Vec::new();
        let query = AxisQuery {
            rough_coord: 100.5,
            rough_value: 100,
            rough_unknown: 1,
            rough_on_edge: false,
            axis_size: 256,
            direct: 100.0,
        };
        // Corrupted observations: flip sign on half the switching bits so score stays low.
        let bad: Vec<PairObs> = (0..8u32)
            .map(|bit| {
                let sign = if bit % 2 == 0 { 1.0 } else { -1.0 };
                PairObs {
                    bit,
                    obs: 100.0 * sign * profile.eval(bit, 100.5),
                    weight: 1.0,
                }
            })
            .collect();
        assert_eq!(refine_axis(&profile, query, &bad, &mut scores), None);

        // Only a single saturated coarse pair (no grey info) inside a wide band is rejected.
        let coarse_query = AxisQuery {
            rough_coord: 100.0,
            rough_value: 96,
            rough_unknown: 3,
            rough_on_edge: false,
            axis_size: 256,
            direct: 100.0,
        };
        let binary_only: Vec<PairObs> = (3..8u32)
            .map(|bit| PairObs {
                bit,
                obs: if bit % 2 == 0 { 100.0 } else { -100.0 },
                weight: 1.0,
            })
            .collect();
        assert_eq!(
            refine_axis(&profile, coarse_query, &binary_only, &mut scores),
            None
        );
    }
}
