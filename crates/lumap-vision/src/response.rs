//! Learns the camera's brightness response curve so edges are measured in true linear light.
//!
//! Uses two independent checks:
//! 1. An 8-piece continuous monotone curve `g(0)=0 .. g(255)=1` enforcing `g(P) + g(Q) = g(W) + g(B)`
//!    strictly on **half-lit** pixels (`0.20..=0.80` between black and white, leaving out `> 245`).
//! 2. The **swap test**: comparing the steepest edge location in a stripe photo and its inverse.
//!    Under a true curve the two agree; half their gap is the edge pull in pixels.
//!
//! When fewer than [`MIN_USABLE_EDGES`] edges exist, falls back cleanly to gamma `2.2` and reports
//! [`FALLBACK_NOTICE`].

use crate::image::{Gray, Rgba};

/// Number of piecewise-linear segments in the fitted brightness curve.
pub const PIECES: usize = 8;
/// Default gamma used when a scan lacks enough clear edges to measure the curve.
pub const FALLBACK_GAMMA: f64 = 2.2;
/// Minimum usable stripe edges required before trusting a measured curve.
pub const MIN_USABLE_EDGES: usize = 200;
/// Raw 8-bit values above this are left out of curve fitting to avoid highlight clipping.
pub const MAX_SAFE_LEVEL: u8 = 245;
/// Maximum disagreement (pixels) between least-squares curve and swap-test gamma before trusting
/// the swap test directly.
pub const DISAGREE_PX: f64 = 0.2;
/// Maximum edge-pull spread across the 4x3 grid before flagging local response variation.
pub const LOCAL_VARIATION_PX: f64 = 0.3;
/// Plain-English notice shown in scan details when the fallback gamma curve is used.
pub const FALLBACK_NOTICE: &str = "This room has few clear edges, so lumap guessed how your \
     camera sees brightness. Edges may be up to a pixel off.";

const SMOOTH_WEIGHT: f64 = 0.005;

/// How a [`CameraResponse`] curve was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseSource {
    /// Measured 8-piece curve from half-lit pixels, verified by the swap test.
    Measured,
    /// Power-law curve chosen directly by minimizing the swap-test pull.
    SwapTest,
    /// Default gamma 2.2 fallback when fewer than [`MIN_USABLE_EDGES`] edges were available.
    FallbackGamma,
}

/// Monotone brightness curve mapping encoded 8-bit camera values to linear light `[0.0, 1.0]`.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraResponse {
    /// Knot values at evenly spaced encoded levels `0, 255/8, ..., 255`.
    pub knots: [f64; PIECES + 1],
    /// Precomputed linear-light lookup table for all 256 encoded values.
    pub lut: [f32; 256],
    /// How this curve was determined.
    pub source: ResponseSource,
    /// Remaining median edge pull from the swap test, in camera pixels.
    pub edge_pull_px: f64,
    /// Number of usable edges seen by the swap test.
    pub usable_edges: usize,
    /// Optional 4x3 local gamma strengths when the picture's response varies > 0.3 px.
    pub local_strengths: Option<[f64; 12]>,
}

impl CameraResponse {
    /// Builds a power-law curve (`(v / 255)^gamma`).
    #[must_use]
    pub fn from_gamma(
        gamma: f64,
        source: ResponseSource,
        usable_edges: usize,
        edge_pull_px: f64,
    ) -> Self {
        let g = gamma.clamp(0.4, 5.0);
        let knots: [f64; PIECES + 1] = std::array::from_fn(|i| (i as f64 / PIECES as f64).powf(g));
        Self::from_knots(knots, source, usable_edges, edge_pull_px)
    }

    /// Builds a curve from 9 knots, clamping `knots[0] = 0.0`, `knots[8] = 1.0`, and monotonicity.
    #[must_use]
    pub fn from_knots(
        mut knots: [f64; PIECES + 1],
        source: ResponseSource,
        usable_edges: usize,
        edge_pull_px: f64,
    ) -> Self {
        knots[0] = 0.0;
        knots[PIECES] = 1.0;
        for i in 1..PIECES {
            knots[i] = knots[i].clamp(knots[i - 1], 1.0);
        }
        let lut: [f32; 256] = std::array::from_fn(|v| eval_knots(&knots, v as f64 / 255.0) as f32);
        Self {
            knots,
            lut,
            source,
            edge_pull_px,
            usable_edges,
            local_strengths: None,
        }
    }

    /// Identity (already linear) curve.
    #[must_use]
    pub fn linear() -> Self {
        Self::from_gamma(1.0, ResponseSource::Measured, 0, 0.0)
    }

    /// Standard gamma 2.2 fallback curve when too few edges are present.
    #[must_use]
    pub fn fallback(usable_edges: usize, edge_pull_px: f64) -> Self {
        Self::from_gamma(
            FALLBACK_GAMMA,
            ResponseSource::FallbackGamma,
            usable_edges,
            edge_pull_px,
        )
    }

    /// Reconstructs a persisted response curve from saved scan metadata.
    #[must_use]
    pub fn from_persisted(
        knots: [f64; PIECES + 1],
        edge_pull_px: f64,
        usable_edges: usize,
        used_fallback: bool,
        local_strengths: Option<[f64; 12]>,
    ) -> Self {
        let source = if used_fallback {
            ResponseSource::FallbackGamma
        } else {
            ResponseSource::Measured
        };
        let mut resp = Self::from_knots(knots, source, usable_edges, edge_pull_px);
        resp.local_strengths = local_strengths;
        resp
    }

    /// Linearizes a single 8-bit encoded value using the global curve.
    #[must_use]
    pub fn linearize(&self, v: u8) -> f32 {
        self.lut[usize::from(v)]
    }

    /// Linearizes encoded value `v` at pixel `(x, y)` inside a `w x h` photo, honoring the 4x3
    /// local gamma grid when present.
    #[must_use]
    pub fn linearize_at(&self, v: u8, x: usize, y: usize, w: usize, h: usize) -> f32 {
        let Some(grid) = self.local_strengths else {
            return self.lut[usize::from(v)];
        };
        if w == 0 || h == 0 {
            return self.lut[usize::from(v)];
        }
        let col = (x.saturating_mul(4) / w).min(3);
        let row = (y.saturating_mul(3) / h).min(2);
        let gamma = grid[row * 4 + col];
        if !gamma.is_finite() || gamma <= 0.0 {
            return self.lut[usize::from(v)];
        }
        (f64::from(v) / 255.0).powf(gamma.clamp(0.4, 5.0)) as f32
    }

    /// Linearizes a grayscale photo into `f32` values in `[0.0, 1.0]`.
    #[must_use]
    pub fn linearize_gray(&self, g: &Gray) -> Vec<f32> {
        g.data.iter().map(|&v| self.lut[usize::from(v)]).collect()
    }

    /// Linearizes a grayscale photo into `0..=255` `f32` light values without rounding back to
    /// 8-bit, returning `(luma_f32, clipped)` where `clipped[i] == 1` for values `> 245`.
    #[must_use]
    pub fn linearize_gray_f32(&self, g: &Gray) -> (Vec<f32>, Vec<u16>) {
        let (w, h) = (g.width as usize, g.height as usize);
        let mut luma = Vec::with_capacity(g.data.len());
        let mut clipped = Vec::with_capacity(g.data.len());
        for (i, &v) in g.data.iter().enumerate() {
            let (x, y) = if w > 0 { (i % w, i / w) } else { (0, 0) };
            luma.push(self.linearize_at(v, x, y, w, h) * 255.0);
            clipped.push(u16::from(v > MAX_SAFE_LEVEL));
        }
        (luma, clipped)
    }

    /// Linearizes an RGBA photo into BT.709 `0..=255` `f32` luma without rounding back to 8-bit,
    /// returning `(luma_f32, clipped)` where `clipped[i] == 1` if any channel exceeds `245`.
    #[must_use]
    pub fn linearize_luma_f32(&self, rgb: &Rgba) -> (Vec<f32>, Vec<u16>) {
        let (w, h) = (rgb.width as usize, rgb.height as usize);
        let n = rgb.data.len() / 4;
        let mut luma = Vec::with_capacity(n);
        let mut clipped = Vec::with_capacity(n);
        for (i, px) in rgb.data.chunks_exact(4).enumerate() {
            let (x, y) = if w > 0 { (i % w, i / w) } else { (0, 0) };
            let r = self.linearize_at(px[0], x, y, w, h);
            let g = self.linearize_at(px[1], x, y, w, h);
            let b = self.linearize_at(px[2], x, y, w, h);
            luma.push((0.2126 * r + 0.7152 * g + 0.0722 * b) * 255.0);
            let is_clip =
                px[0] > MAX_SAFE_LEVEL || px[1] > MAX_SAFE_LEVEL || px[2] > MAX_SAFE_LEVEL;
            clipped.push(u16::from(is_clip));
        }
        (luma, clipped)
    }

    /// Linearizes an RGBA photo into RGB `f32` triples in `[0.0, 1.0]`.
    #[must_use]
    pub fn linearize_rgb(&self, rgb: &Rgba) -> Vec<[f32; 3]> {
        rgb.data
            .chunks_exact(4)
            .map(|px| {
                [
                    self.lut[usize::from(px[0])],
                    self.lut[usize::from(px[1])],
                    self.lut[usize::from(px[2])],
                ]
            })
            .collect()
    }

    /// Returns [`FALLBACK_NOTICE`] only when the fallback curve was used.
    #[must_use]
    pub const fn fallback_notice(&self) -> Option<&'static str> {
        match self.source {
            ResponseSource::FallbackGamma => Some(FALLBACK_NOTICE),
            ResponseSource::Measured | ResponseSource::SwapTest => None,
        }
    }
}

/// Evaluates an 8-piece continuous linear curve at `u` in `[0.0, 1.0]`.
fn eval_knots(knots: &[f64; PIECES + 1], u: f64) -> f64 {
    let t = u.clamp(0.0, 1.0) * PIECES as f64;
    let i = (t.floor() as usize).min(PIECES - 1);
    let f = t - i as f64;
    knots[i] * (1.0 - f) + knots[i + 1] * f
}

/// Basis weights on the 7 interior knots (`1..=7`) and constant offset on knot 8 for `v` in `0..=255`.
fn basis_at(v: f32) -> ([f64; PIECES - 1], f64) {
    let t = (f64::from(v) / 255.0).clamp(0.0, 1.0) * PIECES as f64;
    let i = (t.floor() as usize).min(PIECES - 1);
    let f = t - i as f64;
    let mut b = [0.0_f64; PIECES - 1];
    let mut c = 0.0;
    if (1..PIECES).contains(&i) {
        b[i - 1] += 1.0 - f;
    }
    if i + 1 >= 1 && i + 1 < PIECES {
        b[i] += f;
    } else if i + 1 == PIECES {
        c += f;
    }
    (b, c)
}

/// Fits the 8-piece curve solely on half-lit pixels (`0.2..=0.8` between black and white, raw
/// `<= 245`) assuming unit gains across all four photos.
#[must_use]
pub fn fit_half_lit_curve(p: &[f32], q: &[f32], white: &[f32], black: &[f32]) -> Option<[f64; 9]> {
    fit_half_lit_curve_with_gains(p, q, white, black, (1.0, 1.0, 1.0, 1.0))
}

/// Fits the 8-piece curve `g(P)/gain_p + g(Q)/gain_q = g(W)/gain_w + g(B)/gain_b` on raw encoded
/// pixel levels (`0..=255`). Clipping is checked on raw values (`<= MAX_SAFE_LEVEL`), and the
/// basis `g(v)` is evaluated on raw values rather than gain-divided values.
#[must_use]
pub fn fit_half_lit_curve_with_gains(
    p: &[f32],
    q: &[f32],
    white: &[f32],
    black: &[f32],
    (gain_p, gain_q, gain_w, gain_b): (f64, f64, f64, f64),
) -> Option<[f64; 9]> {
    const M: usize = PIECES - 1;
    if !([gain_p, gain_q, gain_w, gain_b]
        .iter()
        .all(|g| g.is_finite() && *g > 0.0))
    {
        return None;
    }
    let (ip, iq, iw, ib) = (1.0 / gain_p, 1.0 / gain_q, 1.0 / gain_w, 1.0 / gain_b);
    let n = p.len().min(q.len()).min(white.len()).min(black.len());
    let mut ata = [[0.0_f64; M]; M];
    let mut atb = [0.0_f64; M];
    let mut used = 0usize;
    let cap = f32::from(MAX_SAFE_LEVEL);
    for i in 0..n {
        let (pv, qv, wv, bv) = (p[i], q[i], white[i], black[i]);
        if !([pv, qv, wv, bv].iter().all(|v| v.is_finite()))
            || wv > cap
            || pv > cap
            || qv > cap
            || bv > cap
            || bv < 0.0
        {
            continue;
        }
        let (pl, ql, wl, bl) = (
            f64::from(pv) * ip,
            f64::from(qv) * iq,
            f64::from(wv) * iw,
            f64::from(bv) * ib,
        );
        let span = wl - bl;
        if span < 20.0 {
            continue;
        }
        let fp = (pl - bl) / span;
        let fq = (ql - bl) / span;
        if !(0.20..=0.80).contains(&fp) || !(0.20..=0.80).contains(&fq) {
            continue;
        }
        let (bp, cp) = basis_at(pv);
        let (bq, cq) = basis_at(qv);
        let (bw, cw) = basis_at(wv);
        let (bb, cb) = basis_at(bv);
        let row: [f64; M] =
            std::array::from_fn(|k| ip * bp[k] + iq * bq[k] - iw * bw[k] - ib * bb[k]);
        let rhs = -(ip * cp + iq * cq - iw * cw - ib * cb);
        for r in 0..M {
            for c in 0..M {
                ata[r][c] += row[r] * row[c];
            }
            atb[r] += row[r] * rhs;
        }
        used += 1;
    }
    if used < 50 {
        return None;
    }
    // Second-difference smoothness prior `sum (k_{i-1} - 2*k_i + k_{i+1})^2` so curved gamma
    // shapes are not pulled straight toward linear 0.5.
    let lam = SMOOTH_WEIGHT * used as f64;
    for i in 1..PIECES {
        let mut srow = [0.0_f64; M];
        let mut srhs = 0.0;
        for (j, coef) in [(i - 1, 1.0), (i, -2.0), (i + 1, 1.0)] {
            if (1..PIECES).contains(&j) {
                srow[j - 1] += coef;
            } else if j == PIECES {
                srhs -= coef;
            }
        }
        for r in 0..M {
            for c in 0..M {
                ata[r][c] += lam * srow[r] * srow[c];
            }
            atb[r] += lam * srow[r] * srhs;
        }
    }
    let interior = solve7(ata, atb)?;
    let mut knots = [0.0_f64; PIECES + 1];
    knots[PIECES] = 1.0;
    for (k, &v) in interior.iter().enumerate() {
        knots[k + 1] = v.clamp(knots[k], 1.0);
    }
    Some(knots)
}

/// Measures the swap-test edge pull (pixels) and usable edge count between stripe `p` and `q`,
/// excluding pixels above [`MAX_SAFE_LEVEL`] and gating gradients in multiples of the noise.
#[must_use]
pub fn swap_test_pull(p: &Gray, q: &Gray, curve: &CameraResponse) -> (f64, usize) {
    swap_test_pull_with_noise(p, q, curve, 0.0)
}

/// Same as [`swap_test_pull`] with an explicit raw sensor noise estimate (0 estimates from data).
#[must_use]
pub fn swap_test_pull_with_noise(
    p: &Gray,
    q: &Gray,
    curve: &CameraResponse,
    noise_raw: f32,
) -> (f64, usize) {
    let (w, h) = (p.width as usize, p.height as usize);
    if w < 10 || h < 10 || p.width != q.width || p.height != q.height {
        return (0.0, 0);
    }
    let lp = curve.linearize_gray(p);
    let lq = curve.linearize_gray(q);
    let noise_lin = resolve_noise_lin(&lp, &lq, w, h, noise_raw);
    let (pull, _, count) =
        swap_test_region(&lp, &lq, &p.data, &q.data, (w, h), (0, 0, w, h), noise_lin);
    (pull, count)
}

/// Resolves linear-light noise (`[0.0, 1.0]`) from an explicit raw estimate or robust second
/// differences across the stripe pair.
fn resolve_noise_lin(lp: &[f32], lq: &[f32], w: usize, h: usize, noise_raw: f32) -> f32 {
    if noise_raw.is_finite() && noise_raw > 0.0 {
        return (noise_raw / 255.0).clamp(0.001, 0.08);
    }
    let mut diffs = Vec::new();
    let step_y = (h / 24).max(1);
    let step_x = (w / 32).max(1);
    for y in (1..h.saturating_sub(1)).step_by(step_y) {
        let row = y * w;
        for x in (1..w.saturating_sub(1)).step_by(step_x) {
            let d1 = (lp[row + x - 1] - 2.0 * lp[row + x] + lp[row + x + 1]).abs();
            let d2 = (lq[row + x - 1] - 2.0 * lq[row + x] + lq[row + x + 1]).abs();
            diffs.push(d1.min(d2));
        }
    }
    if diffs.len() < 16 {
        return 0.002;
    }
    diffs.sort_by(f32::total_cmp);
    // For Gaussian noise sigma, E[|x_{-1} - 2x_0 + x_1|] median ~= 0.6745 * sqrt(6) * sigma.
    let mad = diffs[diffs.len() / 2];
    (mad / 1.652).clamp(0.001, 0.08)
}

fn near_clipped(raw_p: &[u8], raw_q: &[u8], w: usize, x: usize, y: usize) -> bool {
    let cap = MAX_SAFE_LEVEL;
    let row = y * w;
    for dx in -2_isize..=2 {
        let j = (x as isize + dx) as usize;
        if raw_p[row + j] > cap || raw_q[row + j] > cap {
            return true;
        }
    }
    raw_p[(y - 1) * w + x] > cap
        || raw_p[(y + 1) * w + x] > cap
        || raw_q[(y - 1) * w + x] > cap
        || raw_q[(y + 1) * w + x] > cap
}

fn swap_test_region(
    lp: &[f32],
    lq: &[f32],
    raw_p: &[u8],
    raw_q: &[u8],
    (w, h): (usize, usize),
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    noise_lin: f32,
) -> (f64, f64, usize) {
    let xs = x0.max(4)..x1.min(w.saturating_sub(4));
    let ys = y0.max(2)..y1.min(h.saturating_sub(2));
    // Thresholds expressed in multiples of measured linear noise, with a floor for clean frames.
    let min_gp = (6.0 * noise_lin).max(0.06);
    let min_gq = (4.0 * noise_lin).max(0.04);
    let mut abs_pulls = Vec::new();
    let mut signed_pulls = Vec::new();
    for y in ys {
        for x in xs.clone() {
            let i = y * w + x;
            if near_clipped(raw_p, raw_q, w, x, y) {
                continue;
            }
            let dp = (lp[i + 1] - lp[i - 1]) * 0.5;
            let gp = dp.abs();
            let gv = (lp[i + w] - lp[i - w]).abs() * 0.5;
            if gp < min_gp || gp < gv * 1.5 {
                continue;
            }
            let (gl, gr) = (
                (lp[i] - lp[i - 2]).abs() * 0.5,
                (lp[i + 2] - lp[i]).abs() * 0.5,
            );
            if gp < gl || gp <= gr {
                continue;
            }
            let xp = x as f64 + parabola_offset(gl, gp, gr);
            // Locate q's own peak independently near x so a shifted edge cannot wrap its sign.
            let Some((xq, gq)) = local_peak_x(lq, y * w, x) else {
                continue;
            };
            if gq < min_gq {
                continue;
            }
            let signed = 0.5 * (xq - xp) * if dp >= 0.0 { 1.0 } else { -1.0 };
            let pull = signed.abs();
            if pull.is_finite() && pull <= 2.5 {
                abs_pulls.push(pull);
                signed_pulls.push(signed);
            }
        }
    }
    if abs_pulls.is_empty() {
        return (0.0, 0.0, 0);
    }
    abs_pulls.sort_by(f64::total_cmp);
    signed_pulls.sort_by(f64::total_cmp);
    (
        abs_pulls[abs_pulls.len() / 2],
        signed_pulls[signed_pulls.len() / 2],
        abs_pulls.len(),
    )
}

fn local_peak_x(arr: &[f32], row: usize, x: usize) -> Option<(f64, f32)> {
    let mut best_x = x;
    let mut best_g = -1.0_f32;
    for dx in -2_isize..=2 {
        let j = (x as isize + dx) as usize;
        let g = (arr[row + j + 1] - arr[row + j - 1]).abs() * 0.5;
        if g > best_g {
            best_g = g;
            best_x = j;
        }
    }
    let gl = (arr[row + best_x] - arr[row + best_x - 2]).abs() * 0.5;
    let gr = (arr[row + best_x + 2] - arr[row + best_x]).abs() * 0.5;
    let pos = best_x as f64 + parabola_offset(gl, best_g, gr);
    pos.is_finite().then_some((pos, best_g))
}

fn parabola_offset(left: f32, mid: f32, right: f32) -> f64 {
    let denom = f64::from(left) - 2.0 * f64::from(mid) + f64::from(right);
    if denom.abs() < 1e-6 {
        0.0
    } else {
        (0.5 * (f64::from(left) - f64::from(right)) / denom).clamp(-0.5, 0.5)
    }
}

/// Searches power-law gamma on `0.8..=3.2` to minimize swap-test edge pull.
#[must_use]
pub fn best_swap_gamma(p: &Gray, q: &Gray) -> (f64, f64, usize) {
    best_swap_gamma_with_noise(p, q, 0.0)
}

/// Searches power-law gamma on `0.8..=3.2` using an explicit raw sensor noise estimate.
#[must_use]
pub fn best_swap_gamma_with_noise(p: &Gray, q: &Gray, noise_raw: f32) -> (f64, f64, usize) {
    let (w, h) = (p.width as usize, p.height as usize);
    best_swap_gamma_region(p, q, (0, 0, w, h), noise_raw)
}

fn best_swap_gamma_region(
    p: &Gray,
    q: &Gray,
    region: (usize, usize, usize, usize),
    noise_raw: f32,
) -> (f64, f64, usize) {
    let (w, h) = (p.width as usize, p.height as usize);
    if w < 10 || h < 10 || p.width != q.width || p.height != q.height {
        return (FALLBACK_GAMMA, f64::INFINITY, 0);
    }
    let mut best = (FALLBACK_GAMMA, f64::INFINITY, 0usize);
    for step in 0..=24 {
        let g = 0.8 + f64::from(step) * 0.1;
        let curve = CameraResponse::from_gamma(g, ResponseSource::SwapTest, 0, 0.0);
        let lp = curve.linearize_gray(p);
        let lq = curve.linearize_gray(q);
        let noise_lin = resolve_noise_lin(&lp, &lq, w, h, noise_raw);
        let (pull, _, count) =
            swap_test_region(&lp, &lq, &p.data, &q.data, (w, h), region, noise_lin);
        if count > 0 && pull < best.1 {
            best = (g, pull, count);
        }
    }
    best
}

/// Evaluates swap-test pull on a 4x3 grid; returns `(pulls, varies_over_0_3_px)`.
#[must_use]
pub fn swap_test_grid(p: &Gray, q: &Gray, curve: &CameraResponse) -> ([f64; 12], bool) {
    swap_test_grid_with_noise(p, q, curve, 0.0)
}

fn swap_test_grid_with_noise(
    p: &Gray,
    q: &Gray,
    curve: &CameraResponse,
    noise_raw: f32,
) -> ([f64; 12], bool) {
    let (w, h) = (p.width as usize, p.height as usize);
    if w < 10 || h < 10 || p.width != q.width || p.height != q.height {
        return ([0.0_f64; 12], false);
    }
    let lp = curve.linearize_gray(p);
    let lq = curve.linearize_gray(q);
    let noise_lin = resolve_noise_lin(&lp, &lq, w, h, noise_raw);
    let mut pulls = [0.0_f64; 12];
    let (mut min_s, mut max_s) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut cells_ok = 0usize;
    for row in 0..3 {
        for col in 0..4 {
            let region = (
                col * w / 4,
                row * h / 3,
                (col + 1) * w / 4,
                (row + 1) * h / 3,
            );
            let (pull, signed, count) =
                swap_test_region(&lp, &lq, &p.data, &q.data, (w, h), region, noise_lin);
            pulls[row * 4 + col] = pull;
            if count >= 12 {
                min_s = min_s.min(signed);
                max_s = max_s.max(signed);
                cells_ok += 1;
            }
        }
    }
    (pulls, cells_ok >= 3 && max_s - min_s > LOCAL_VARIATION_PX)
}

/// Computes per-cell local gamma strengths on the 4x3 grid when response varies spatially,
/// falling back to `default_gamma` for cells with fewer than 12 usable edges.
fn local_gamma_grid(p: &Gray, q: &Gray, default_gamma: f64, noise_raw: f32) -> [f64; 12] {
    let (w, h) = (p.width as usize, p.height as usize);
    let mut gammas = [default_gamma; 12];
    for row in 0..3 {
        for col in 0..4 {
            let region = (
                col * w / 4,
                row * h / 3,
                (col + 1) * w / 4,
                (row + 1) * h / 3,
            );
            let (cell_g, _, count) = best_swap_gamma_region(p, q, region, noise_raw);
            if count >= 12 {
                gammas[row * 4 + col] = cell_g;
            }
        }
    }
    gammas
}

/// Fits the camera response from a scan's exposure-corrected white, black, and stripe pair(s).
#[must_use]
pub fn fit_response(
    p: &Gray,
    q: &Gray,
    white: &Gray,
    black: &Gray,
    gains: (f64, f64, f64, f64),
) -> CameraResponse {
    fit_response_with_noise(p, q, white, black, gains, 0.0)
}

/// Fits the camera response using an explicit raw sensor noise estimate (0 estimates from data).
#[must_use]
pub fn fit_response_with_noise(
    p: &Gray,
    q: &Gray,
    white: &Gray,
    black: &Gray,
    (gain_p, gain_q, gain_w, gain_b): (f64, f64, f64, f64),
    noise_raw: f32,
) -> CameraResponse {
    let (best_g, swap_pull, usable) = best_swap_gamma_with_noise(p, q, noise_raw);
    if usable < MIN_USABLE_EDGES {
        return CameraResponse::fallback(usable, swap_pull);
    }
    let swap_curve =
        CameraResponse::from_gamma(best_g, ResponseSource::SwapTest, usable, swap_pull);
    let raw_f32 = |g: &Gray| -> Vec<f32> { g.data.iter().map(|&v| f32::from(v)).collect() };
    let pf = raw_f32(p);
    let qf = raw_f32(q);
    let wf = raw_f32(white);
    let bf = raw_f32(black);
    let ls_curve_opt =
        fit_half_lit_curve_with_gains(&pf, &qf, &wf, &bf, (gain_p, gain_q, gain_w, gain_b));
    let mut chosen = if let Some(knots) = ls_curve_opt {
        let ls_curve = CameraResponse::from_knots(knots, ResponseSource::Measured, usable, 0.0);
        let (ls_pull, _) = swap_test_pull_with_noise(p, q, &ls_curve, noise_raw);
        if ls_pull > swap_pull + DISAGREE_PX
            || (!spans_response_range(&pf, &qf) && ls_pull > swap_pull + 0.02)
        {
            swap_curve.clone()
        } else {
            CameraResponse::from_knots(knots, ResponseSource::Measured, usable, ls_pull)
        }
    } else {
        swap_curve.clone()
    };
    let varies = swap_test_grid_with_noise(p, q, &chosen, noise_raw).1
        || swap_test_grid_with_noise(p, q, &swap_curve, noise_raw).1;
    if varies {
        chosen.local_strengths = Some(local_gamma_grid(p, q, best_g, noise_raw));
    }
    chosen
}

/// True when stripe photos span enough of `[0, 255]` (shadows and highlights) for the
/// 8-piece half-lit least-squares fit to be well-identified without extrapolating end knots.
fn spans_response_range(p: &[f32], q: &[f32]) -> bool {
    let (mut lo, mut hi) = (255.0_f32, 0.0_f32);
    for &v in p.iter().chain(q.iter()) {
        if v.is_finite() && v <= f32::from(MAX_SAFE_LEVEL) {
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    lo <= 40.0 && hi >= 215.0
}

fn solve7(mut a: [[f64; 7]; 7], mut b: [f64; 7]) -> Option<[f64; 7]> {
    for col in 0..7 {
        let pivot = (col..7).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 || !a[pivot][col].is_finite() {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..7 {
            let f = a[row][col] / a[col][col];
            let top = a[col];
            for (v, u) in a[row].iter_mut().zip(top).skip(col) {
                *v -= f * u;
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0_f64; 7];
    for row in (0..7).rev() {
        let rest: f64 = (row + 1..7).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - rest) / a[row][row];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(linear: f64, gamma: f64) -> u8 {
        (linear.clamp(0.0, 1.0).powf(1.0 / gamma) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    }

    fn stripe_ramp_scene(gamma: f64) -> (Gray, Gray, Gray, Gray) {
        let (w, h) = (160u32, 80u32);
        let b_lin = 0.08;
        let w_lin = 0.85;
        let ramp = |x: u32| -> f64 {
            let cycle = f64::from(x % 32);
            let t = if cycle < 16.0 {
                (cycle - 8.0) / 3.0
            } else {
                (24.0 - cycle) / 3.0
            };
            let s = 1.0 / (1.0 + (-t * 2.2).exp());
            if cycle < 16.0 {
                s
            } else {
                1.0 - s
            }
        };
        let p = Gray::from_fn(w, h, |x, _| {
            encode(b_lin + (w_lin - b_lin) * ramp(x), gamma)
        });
        let q = Gray::from_fn(w, h, |x, _| {
            encode(b_lin + (w_lin - b_lin) * (1.0 - ramp(x)), gamma)
        });
        let white = Gray::from_fn(w, h, |_, _| encode(w_lin, gamma));
        let black = Gray::from_fn(w, h, |_, _| encode(b_lin, gamma));
        (p, q, white, black)
    }

    #[test]
    fn gamma_22_and_18_cameras_recover_curve_and_drop_edge_pull() {
        for true_g in [2.2_f64, 1.8_f64] {
            let (p, q, white, black) = stripe_ramp_scene(true_g);
            let linear_pull = swap_test_pull(&p, &q, &CameraResponse::linear()).0;
            let resp = fit_response(&p, &q, &white, &black, (1.0, 1.0, 1.0, 1.0));
            assert_ne!(resp.source, ResponseSource::FallbackGamma);
            assert!(resp.edge_pull_px <= linear_pull + 1e-6);
            assert!(
                resp.edge_pull_px < 0.25,
                "gamma {true_g}: pull {}",
                resp.edge_pull_px
            );
            let mid_got = f64::from(resp.linearize(128));
            let mid_want = (128.0_f64 / 255.0).powf(true_g);
            assert!(
                (mid_got - mid_want).abs() < 0.12,
                "gamma {true_g}: mid got {mid_got:.3} vs want {mid_want:.3}"
            );
        }
    }

    #[test]
    fn too_few_edges_falls_back_to_gamma_22_with_notice() {
        let flat = Gray::from_fn(32, 32, |_, _| 120);
        let resp = fit_response(&flat, &flat, &flat, &flat, (1.0, 1.0, 1.0, 1.0));
        assert_eq!(resp.source, ResponseSource::FallbackGamma);
        assert_eq!(resp.fallback_notice(), Some(FALLBACK_NOTICE));
        assert!((resp.linearize(128) - (128.0_f32 / 255.0).powf(2.2)).abs() < 0.01);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn half_lit_curve_enforces_monotonicity_and_bounds() {
        let curve = CameraResponse::from_knots(
            [0.4, 0.2, 0.1, 0.35, 0.3, 0.55, 0.72, 0.9, 0.8],
            ResponseSource::Measured,
            300,
            0.05,
        );
        assert_eq!(curve.linearize(0), 0.0);
        assert_eq!(curve.linearize(255), 1.0);
        for w in curve.lut.windows(2) {
            assert!(w[1] >= w[0], "LUT must be monotone non-decreasing");
        }
    }

    fn sharpen_gray(g: &Gray, amount: f64) -> Gray {
        let (w, h) = (g.width as usize, g.height as usize);
        let mut out = g.clone();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                let c = f64::from(g.data[i]);
                let avg = 0.25
                    * (f64::from(g.data[i - 1])
                        + f64::from(g.data[i + 1])
                        + f64::from(g.data[i - w])
                        + f64::from(g.data[i + w]));
                out.data[i] = (c + amount * (c - avg)).round().clamp(0.0, 255.0) as u8;
            }
        }
        out
    }

    #[test]
    fn sharpened_gamma_camera_recovers_curve_under_015_px_pull() {
        let (p_raw, q_raw, white, black) = stripe_ramp_scene(2.2);
        let p = sharpen_gray(&p_raw, 0.5);
        let q = sharpen_gray(&q_raw, 0.5);
        let resp = fit_response(&p, &q, &white, &black, (1.0, 1.0, 1.0, 1.0));
        assert_ne!(resp.source, ResponseSource::FallbackGamma);
        assert!(
            resp.edge_pull_px < 0.15,
            "expected pull < 0.15 px with sharpening, got {:.3}",
            resp.edge_pull_px
        );
    }

    #[test]
    fn white_and_black_boxes_measure_equal_in_true_light() {
        // Equal 20-px wide white box on dark wall and dark box on white wall, blurred with
        // Gaussian sigma ~1.2 px and encoded with gamma 2.2.
        let gamma = 2.2_f64;
        let width_at_half = |profile: &[f64]| -> f64 {
            let (lo, hi) = (
                profile.iter().copied().fold(f64::INFINITY, f64::min),
                profile.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            );
            let mid = 0.5 * (lo + hi);
            let cross = |indices: &[usize]| -> f64 {
                for w in indices.windows(2) {
                    let (a, b) = (profile[w[0]], profile[w[1]]);
                    if (a - mid) * (b - mid) <= 0.0 && (b - a).abs() > 1e-9 {
                        let t = (mid - a) / (b - a);
                        return w[0] as f64 + t * (w[1] as f64 - w[0] as f64);
                    }
                }
                0.0
            };
            let left: Vec<usize> = (0..32).collect();
            let right: Vec<usize> = (32..64).collect();
            cross(&right) - cross(&left)
        };
        let blur_row = |sig: &[f64]| -> Vec<f64> {
            let mut out = vec![0.0_f64; sig.len()];
            for (i, sample) in out.iter_mut().enumerate() {
                let (mut s, mut wt) = (0.0, 0.0);
                for k in -4_isize..=4 {
                    let j = (i as isize + k).clamp(0, sig.len() as isize - 1) as usize;
                    let w = (-(k * k) as f64 / (2.0 * 1.2 * 1.2)).exp();
                    s += w * sig[j];
                    wt += w;
                }
                *sample = s / wt;
            }
            out
        };
        let box_lin = |bright_box: bool| -> Vec<f64> {
            let raw: Vec<f64> = (0..64)
                .map(|x| {
                    let inside = (22..42).contains(&x);
                    if inside == bright_box {
                        0.85
                    } else {
                        0.08
                    }
                })
                .collect();
            blur_row(&raw)
        };
        let enc_w: Vec<u8> = box_lin(true).iter().map(|&v| encode(v, gamma)).collect();
        let enc_b: Vec<u8> = box_lin(false).iter().map(|&v| encode(v, gamma)).collect();
        let curved_w = width_at_half(&enc_w.iter().map(|&v| f64::from(v)).collect::<Vec<_>>());
        let curved_b = width_at_half(&enc_b.iter().map(|&v| f64::from(v)).collect::<Vec<_>>());
        assert!(
            (curved_w - curved_b).abs() > 0.5,
            "expected curved brightness bias: white={curved_w:.2}, black={curved_b:.2}"
        );
        let resp = CameraResponse::from_gamma(gamma, ResponseSource::Measured, 300, 0.02);
        let lin_w = width_at_half(
            &enc_w
                .iter()
                .map(|&v| f64::from(resp.linearize(v)))
                .collect::<Vec<_>>(),
        );
        let lin_b = width_at_half(
            &enc_b
                .iter()
                .map(|&v| f64::from(resp.linearize(v)))
                .collect::<Vec<_>>(),
        );
        assert!(
            (lin_w - lin_b).abs() < 0.2,
            "expected equal widths in true light: white={lin_w:.3}, black={lin_b:.3}"
        );
    }

    #[test]
    fn swap_test_excludes_clipped_pixels_above_245() {
        let (p, q, _, _) = stripe_ramp_scene(2.2);
        let resp = CameraResponse::from_gamma(2.2, ResponseSource::Measured, 300, 0.0);
        let (_, base_count) = swap_test_pull(&p, &q, &resp);
        assert!(base_count >= MIN_USABLE_EDGES);
        let clipped_p = Gray::from_fn(p.width, p.height, |x, y| {
            if y < p.height / 2 {
                250
            } else {
                p.get(x, y)
            }
        });
        let (_, clipped_count) = swap_test_pull(&clipped_p, &q, &resp);
        assert!(clipped_count < base_count);
    }

    #[test]
    fn spatially_varying_gamma_populates_local_gamma_strengths() {
        let (w, h) = (256u32, 96u32);
        let ramp = |x: u32| -> f64 {
            let cycle = f64::from(x % 32);
            let t = if cycle < 16.0 {
                (cycle - 8.0) / 3.0
            } else {
                (24.0 - cycle) / 3.0
            };
            let s = 1.0 / (1.0 + (-t * 2.2).exp());
            if cycle < 16.0 {
                s
            } else {
                1.0 - s
            }
        };
        let p = Gray::from_fn(w, h, |x, _| {
            let g = if x < w / 2 { 1.0 } else { 2.8 };
            encode(0.08 + 0.77 * ramp(x), g)
        });
        let q = Gray::from_fn(w, h, |x, _| {
            let g = if x < w / 2 { 1.0 } else { 2.8 };
            encode(0.08 + 0.77 * (1.0 - ramp(x)), g)
        });
        let white = Gray::from_fn(w, h, |x, _| {
            let g = if x < w / 2 { 1.0 } else { 2.8 };
            encode(0.85, g)
        });
        let black = Gray::from_fn(w, h, |x, _| {
            let g = if x < w / 2 { 1.0 } else { 2.8 };
            encode(0.08, g)
        });
        let resp = fit_response(&p, &q, &white, &black, (1.0, 1.0, 1.0, 1.0));
        let locals = resp
            .local_strengths
            .unwrap_or_else(|| panic!("expected local gamma grid for split-gamma scene"));
        assert!(
            locals[7] > locals[4] + 0.5,
            "expected right-half local gamma > left-half local gamma: {locals:?}"
        );
        // linearize_at honors the per-cell gamma curve instead of a global curve.
        assert!(
            resp.linearize_at(128, w as usize - 1, 0, w as usize, h as usize)
                < resp.linearize_at(128, 0, 0, w as usize, h as usize)
        );
    }

    #[test]
    fn from_persisted_and_linearize_luma_f32_work_without_rounding() {
        let knots = [0.0, 0.02, 0.07, 0.16, 0.28, 0.43, 0.61, 0.80, 1.0];
        let locals = Some([1.8; 12]);
        let resp = CameraResponse::from_persisted(knots, 0.07, 420, false, locals);
        assert_eq!(resp.source, ResponseSource::Measured);
        assert_eq!(resp.local_strengths, locals);
        assert_eq!(resp.fallback_notice(), None);
        let rgba = Rgba::from_fn(4, 1, |x, _| match x {
            0 => [100, 100, 100, 255],
            1 => [101, 101, 101, 255],
            _ => [248, 120, 120, 255],
        });
        let (luma, clipped) = resp.linearize_luma_f32(&rgba);
        assert!(luma[1] > luma[0]);
        assert_eq!(clipped, vec![0, 0, 1, 1]);
    }
}
