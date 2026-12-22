//! Exposure normalization across structured-light scan photos.
//!
//! A phone streamed as a webcam shifts its exposure from photo to photo, sometimes by a factor of
//! two within one scan. This module recovers a relative gain `g_k` per photo from two independent
//! constraints so every photo can be divided by its gain in floating point before anything is
//! compared:
//! 1. **Unlit anchor:** pixels outside the projection (where `black` is 20..=240 and `white` is
//!    unclipped) keep a constant scene brightness; the lowest strong peak of `white / black`
//!    identifies them, and `photo_k / black` gives an initial gain.
//! 2. **Sum rule:** at every lit, unclipped pixel `x`, `P_k(x) / g_k + Q_k(x) / h_k = S(x)` holds
//!    with the same `S(x)` across every pattern/inverse pair (including `(white, black)`).
//!    Alternating median `S(x)` with robust least squares refines all gains even when bounced
//!    light reaches the anchor or when the projection fills the entire view.

use crate::Gray;

/// Raw pixel brightness at or above which a sensor pixel is considered clipped.
pub const CLIPPED: u8 = 250;
/// Minimum `black` brightness for an anchor pixel so sensor noise near zero does not blow up ratios.
const ANCHOR_MIN_BLACK: u8 = 20;
/// Maximum `black` brightness for an anchor pixel.
const ANCHOR_MAX_BLACK: u8 = 240;
/// Half-width around the histogram peak for selecting anchor pixels.
const ANCHOR_TOL: f64 = 0.04;
/// Minimum fraction of image pixels required for an anchor to be trusted on its own.
pub const MIN_ANCHOR_FRACTION: f64 = 0.01;
/// Maximum sum-rule relative spread tolerated before falling back when no anchor exists.
pub const MAX_NO_ANCHOR_SPREAD: f64 = 0.10;
/// Relative gain clamp bounds (`0.5 / 2.0 = 0.25` and `2.0 / 0.5 = 4.0` need margin).
const GAIN_MIN: f64 = 0.125;
const GAIN_MAX: f64 = 8.0;

/// Result of estimating per-photo exposure gains across a scan sequence.
#[derive(Debug, Clone, PartialEq)]
pub struct Exposure {
    /// Relative gain `g_k` for each photo slot (`black` at index 1 is `1.0`).
    pub gains: Vec<f64>,
    /// Share of camera pixels belonging to the unlit anchor (`0.0..=1.0`).
    pub anchor_fraction: f64,
    /// Robust relative spread (`1.4826 * median(|sum_k - S| / S)`) of the sum rule.
    pub spread: f64,
    /// True when the anchor was under 1% and the sum rule left > 10% spread, so balanced-pair
    /// fallback gains were used instead.
    pub fallback: bool,
}

/// Finds the unlit anchor pixel indices from raw `white` and `black` photos, returning
/// `(anchor_indices, anchor_fraction)`.
fn find_anchor(white: &Gray, black: &Gray) -> (Vec<usize>, f64) {
    const BINS: usize = 390;
    const BIN_W: f64 = 0.01;
    const R_MIN: f64 = 0.10;
    let n = white.data.len();
    if n == 0 || black.data.len() != n {
        return (Vec::new(), 0.0);
    }

    let mut ratios: Vec<(usize, f64)> = Vec::new();
    let mut hist = [0usize; BINS];
    for i in 0..n {
        let (w, b) = (white.data[i], black.data[i]);
        if (ANCHOR_MIN_BLACK..=ANCHOR_MAX_BLACK).contains(&b) && w < CLIPPED {
            let r = f64::from(w) / f64::from(b);
            if (R_MIN..R_MIN + BINS as f64 * BIN_W).contains(&r) {
                let bin = ((r - R_MIN) / BIN_W) as usize;
                hist[bin.min(BINS - 1)] += 1;
                ratios.push((i, r));
            }
        }
    }
    let min_count = (n / 100).max(8);
    if ratios.len() < min_count {
        return (Vec::new(), 0.0);
    }

    // Triangular kernel [1, 2, 3, 2, 1] preserves exact peak location without plateau ties.
    let mut smooth = [0usize; BINS];
    for (b, slot) in smooth.iter_mut().enumerate() {
        let mut s = 0usize;
        for (off, w) in [(-2isize, 1usize), (-1, 2), (0, 3), (1, 2), (2, 1)] {
            let j = b as isize + off;
            if (0..BINS as isize).contains(&j) {
                s += hist[j as usize] * w;
            }
        }
        *slot = s;
    }

    // Strongest low peak: first local maximum whose ±0.04 window covers at least 1% of the view,
    // refined to the local maximum within ±0.03.
    let window_sum = |center: usize| -> usize {
        let lo = center.saturating_sub(4);
        let hi = (center + 4).min(BINS - 1);
        hist[lo..=hi].iter().sum()
    };
    let mut first_low: Option<usize> = None;
    for b in 0..BINS {
        let prev = b.checked_sub(1).map_or(0, |j| smooth[j]);
        let next = if b + 1 < BINS { smooth[b + 1] } else { 0 };
        if smooth[b] >= prev && smooth[b] >= next && window_sum(b) >= min_count {
            first_low = Some(b);
            break;
        }
    }
    let Some(first) = first_low else {
        return (Vec::new(), 0.0);
    };
    let search_hi = (first + 3).min(BINS - 1);
    let peak_bin = (first..=search_hi)
        .max_by_key(|&b| smooth[b])
        .unwrap_or(first);

    // Refine peak centre from raw ratios in the core ±0.02 around `peak_bin`.
    let approx_r = R_MIN + (peak_bin as f64 + 0.5) * BIN_W;
    let mut core: Vec<f64> = ratios
        .iter()
        .filter(|&&(_, r)| (r - approx_r).abs() <= 0.025)
        .map(|&(_, r)| r)
        .collect();
    let peak_r = median_f64(&mut core).unwrap_or(approx_r);

    // Guard against a dark room where unlit pixels have black < 20 (excluded above) and only
    // lit objects fall in 20..=240: a ratio > 1.25 cannot be unlit if dark pixels show no lift.
    if peak_r > 1.25 {
        let dark_unlit = (0..n)
            .filter(|&i| black.data[i] < ANCHOR_MIN_BLACK && white.data[i] <= black.data[i] + 2)
            .count();
        if dark_unlit * 20 >= n {
            return (Vec::new(), 0.0);
        }
    }

    let anchor: Vec<usize> = ratios
        .into_iter()
        .filter(|&(_, r)| (r - peak_r).abs() <= ANCHOR_TOL)
        .map(|(i, _)| i)
        .collect();
    let frac = anchor.len() as f64 / n as f64;
    (anchor, frac)
}

/// Verifies that a candidate anchor really receives no projector stripes by checking whether
/// `P_k / Q_k` stays uniform across the anchor for the first few stripe pairs.
fn anchor_is_unlit(anchor: &[usize], photos: &[Option<Gray>], w: u32, h: u32) -> bool {
    if anchor.is_empty() {
        return false;
    }
    let step = (anchor.len() / 512).max(1);
    for pair in 1..=(photos.len() / 2 - 1).min(4) {
        let (Some(a), Some(b)) = (
            photos.get(2 * pair).and_then(Option::as_ref),
            photos.get(2 * pair + 1).and_then(Option::as_ref),
        ) else {
            continue;
        };
        if (a.width, a.height) != (w, h) || (b.width, b.height) != (w, h) {
            continue;
        }
        let mut r: Vec<f64> = anchor
            .iter()
            .step_by(step)
            .filter(|&&i| a.data[i] < CLIPPED && b.data[i] < CLIPPED && b.data[i] >= 8)
            .map(|&i| f64::from(a.data[i]) / f64::from(b.data[i]))
            .collect();
        if r.len() < 16 {
            continue;
        }
        r.sort_by(f64::total_cmp);
        let med = r[r.len() / 2].max(1e-6);
        let spread = (r[r.len() * 4 / 5] - r[r.len() / 5]) / med;
        if spread > 0.08 {
            return false;
        }
    }
    true
}

fn median_f64(vals: &mut [f64]) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    let mid = vals.len() / 2;
    let (_, m, _) = vals.select_nth_unstable_by(mid, f64::total_cmp);
    Some(*m)
}

/// Estimates `white`'s relative gain against `black` from the unlit anchor alone, when an anchor
/// covering at least 1% of the picture exists. Returns `None` otherwise.
#[must_use]
pub fn anchor_white_gain(white: &Gray, black: &Gray) -> Option<f64> {
    let (anchor, frac) = find_anchor(white, black);
    // Without stripe pairs, an anchor covering ~100% of the view is indistinguishable from a
    // uniformly lit wall (e.g. uniform daylight + faint projector): require a lit region too.
    if !(MIN_ANCHOR_FRACTION..=0.98).contains(&frac) {
        return None;
    }
    let mut ratios: Vec<f64> = anchor
        .iter()
        .map(|&i| f64::from(white.data[i]) / f64::from(black.data[i].max(1)))
        .collect();
    median_f64(&mut ratios).map(|g| g.clamp(GAIN_MIN, GAIN_MAX))
}

/// Divides `raw` by `gain` in `f32`, clamping negative/NaN values to `0.0` (never clamping
/// highlights to `255.0`).
#[must_use]
pub fn divide_f32(raw: &Gray, gain: f64) -> Vec<f32> {
    let inv = 1.0 / gain.max(1e-6) as f32;
    raw.data.iter().map(|&v| f32::from(v) * inv).collect()
}

/// The white and the black photo at one exposure, as 8-bit pictures to keep. Dividing by the
/// gains alone puts a wall the camera turned its exposure down for far above 255, and cut there
/// it is one flat white. When anything would pass 255 both pictures are given at the lower of
/// the two exposures instead: the white is then the photo as it was taken, the black is darker
/// by as much, and every difference between two places is kept.
#[must_use]
pub fn at_one_exposure(
    white: &Gray,
    black: &Gray,
    white_gain: f64,
    black_gain: f64,
) -> (Gray, Gray) {
    let (w, b) = (divide_f32(white, white_gain), divide_f32(black, black_gain));
    let top = w.iter().chain(&b).copied().fold(0.0f32, f32::max);
    let scale = if top > 255.0 {
        white_gain.min(black_gain) as f32
    } else {
        1.0
    };
    let kept = |photo: &Gray, levels: &[f32]| Gray {
        width: photo.width,
        height: photo.height,
        data: levels
            .iter()
            .map(|&v| (v * scale).round().clamp(0.0, 255.0) as u8)
            .collect(),
    };
    (kept(white, &w), kept(black, &b))
}

/// Selects up to `limit` lit, unclipped sample pixel indices deterministically.
fn sample_lit_pixels(
    photos: &[Option<Gray>],
    init_gains: &[f64],
    anchor: &[usize],
    limit: usize,
) -> Vec<usize> {
    let Some(white) = photos.first().and_then(Option::as_ref) else {
        return Vec::new();
    };
    let Some(black) = photos.get(1).and_then(Option::as_ref) else {
        return Vec::new();
    };
    let n = white.data.len();
    if black.data.len() != n || n == 0 {
        return Vec::new();
    }
    let mut in_anchor = vec![false; n];
    for &i in anchor {
        in_anchor[i] = true;
    }
    let gw = init_gains.first().copied().unwrap_or(1.0);
    let gb = init_gains.get(1).copied().unwrap_or(1.0);

    let mut candidates = Vec::new();
    let step = (n / (limit * 4)).max(1);
    for i in (0..n).step_by(step) {
        if in_anchor[i] {
            continue;
        }
        let wb_diff = (f64::from(white.data[i]) / gw - f64::from(black.data[i]) / gb).abs();
        let mut lit = wb_diff >= 12.0;
        if !lit {
            for k in 1..photos.len() / 2 {
                let (Some(a), Some(b)) = (
                    photos.get(2 * k).and_then(Option::as_ref),
                    photos.get(2 * k + 1).and_then(Option::as_ref),
                ) else {
                    continue;
                };
                if a.data.len() == n && b.data.len() == n {
                    let ga = init_gains[2 * k];
                    let gb2 = init_gains[2 * k + 1];
                    if (f64::from(a.data[i]) / ga - f64::from(b.data[i]) / gb2).abs() >= 12.0 {
                        lit = true;
                        break;
                    }
                }
            }
        }
        if lit {
            candidates.push(i);
        }
    }
    if candidates.len() < 64 {
        candidates.clear();
        for i in (0..n).step_by(step) {
            if !in_anchor[i] && (white.data[i] < CLIPPED || black.data[i] >= 12) {
                candidates.push(i);
            }
        }
    }
    if candidates.len() <= limit {
        return candidates;
    }
    let pick_step = candidates.len() / limit;
    candidates
        .into_iter()
        .step_by(pick_step.max(1))
        .take(limit)
        .collect()
}

/// Robust IRLS 2-variable linear least squares solving `alpha * a + beta * b = target`.
fn robust_pair_fit(
    a_vals: &[f64],
    b_vals: &[f64],
    targets: &[f64],
    init: (f64, f64),
) -> Option<(f64, f64)> {
    let m = a_vals.len();
    if m < 16 {
        return None;
    }
    let (mut alpha, mut beta) = init;
    let delta = 8.0;
    for _ in 0..3 {
        let (mut m00, mut m01, mut m11, mut r0, mut r1) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for i in 0..m {
            let res = (alpha * a_vals[i] + beta * b_vals[i] - targets[i]).abs();
            let w = if res <= delta { 1.0 } else { delta / res };
            let (a, b, y) = (a_vals[i], b_vals[i], targets[i]);
            m00 += w * a * a;
            m01 += w * a * b;
            m11 += w * b * b;
            r0 += w * a * y;
            r1 += w * b * y;
        }
        let det = m00 * m11 - m01 * m01;
        if m00 <= 1e-3 || m11 <= 1e-3 || det <= 2e-3 * m00 * m11 {
            return None;
        }
        let na = (m11 * r0 - m01 * r1) / det;
        let nb = (m00 * r1 - m01 * r0) / det;
        if !na.is_finite() || !nb.is_finite() || na <= 0.05 || nb <= 0.05 {
            return None;
        }
        alpha = na;
        beta = nb;
    }
    Some((alpha, beta))
}

/// Robust 1D ratio `alpha * a = target`.
fn robust_1d_fit(a_vals: &[f64], targets: &[f64], init: f64) -> Option<f64> {
    if a_vals.len() < 16 {
        return None;
    }
    let mut alpha = init;
    let delta = 8.0;
    for _ in 0..3 {
        let (mut num, mut den) = (0.0, 0.0);
        for i in 0..a_vals.len() {
            let res = (alpha * a_vals[i] - targets[i]).abs();
            let w = if res <= delta { 1.0 } else { delta / res };
            num += w * a_vals[i] * targets[i];
            den += w * a_vals[i] * a_vals[i];
        }
        if den <= 1e-3 {
            return None;
        }
        let next = num / den;
        if !next.is_finite() || next <= 0.05 {
            return None;
        }
        alpha = next;
    }
    Some(alpha)
}

/// Solves relative exposure gains `g_k` for every photo in `photos` (`0` = white, `1` = black,
/// followed by pattern/inverse pairs). `balanced[k]` is used only for legacy fallback on balanced
/// stripe pairs.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn solve(photos: &[Option<Gray>], balanced: &[bool]) -> Exposure {
    let n_photos = photos.len();
    let legacy = legacy_gains(photos, balanced);
    let (Some(white), Some(black)) = (
        photos.first().and_then(Option::as_ref),
        photos.get(1).and_then(Option::as_ref),
    ) else {
        return Exposure {
            gains: legacy,
            anchor_fraction: 0.0,
            spread: 0.0,
            fallback: false,
        };
    };
    let (w, h) = (white.width, white.height);
    let total = white.data.len();
    if total == 0 || black.width != w || black.height != h {
        return Exposure {
            gains: legacy,
            anchor_fraction: 0.0,
            spread: 0.0,
            fallback: false,
        };
    }

    let (mut anchor, mut anchor_fraction) = find_anchor(white, black);
    if anchor_fraction >= MIN_ANCHOR_FRACTION && !anchor_is_unlit(&anchor, photos, w, h) {
        anchor.clear();
        anchor_fraction = 0.0;
    }
    let has_anchor = anchor_fraction >= MIN_ANCHOR_FRACTION;
    let mut gains = vec![1.0; n_photos];
    if has_anchor {
        for (k, slot) in photos.iter().enumerate() {
            if k == 1 {
                gains[k] = 1.0;
                continue;
            }
            let Some(p) = slot.as_ref().filter(|g| g.width == w && g.height == h) else {
                continue;
            };
            let mut ratios: Vec<f64> = anchor
                .iter()
                .filter(|&&i| p.data[i] < CLIPPED)
                .map(|&i| f64::from(p.data[i]) / f64::from(black.data[i].max(1)))
                .collect();
            if ratios.len() * 2 >= anchor.len() {
                if let Some(m) = median_f64(&mut ratios) {
                    gains[k] = m.clamp(GAIN_MIN, GAIN_MAX);
                }
            }
        }
    }

    let pairs: Vec<(usize, usize)> = (0..n_photos / 2)
        .filter_map(|p| {
            let (ia, ib) = (2 * p, 2 * p + 1);
            let a = photos.get(ia)?.as_ref()?;
            let b = photos.get(ib)?.as_ref()?;
            ((a.width, a.height) == (w, h) && (b.width, b.height) == (w, h)).then_some((ia, ib))
        })
        .collect();
    if pairs.len() < 2 {
        return Exposure {
            gains,
            anchor_fraction,
            spread: 0.0,
            fallback: false,
        };
    }

    let samples = sample_lit_pixels(photos, &gains, &anchor, 4096);
    if samples.len() < 32 {
        return Exposure {
            gains,
            anchor_fraction,
            spread: 0.0,
            fallback: false,
        };
    }

    let mut s_vals = vec![0.0f64; samples.len()];
    let mut sum_buf = Vec::with_capacity(pairs.len());
    let (mut a_buf, mut b_buf, mut t_buf) = (
        Vec::with_capacity(samples.len()),
        Vec::with_capacity(samples.len()),
        Vec::with_capacity(samples.len()),
    );

    for iter in 0..8 {
        // Step A: S(x) = median over unclipped pairs of P_k(x)/g_k + Q_k(x)/h_k.
        for (si, &px) in samples.iter().enumerate() {
            sum_buf.clear();
            // On the first iteration without an anchor, exclude (white, black) from S(x) if
            // stripe pairs exist so stripe pairs establish S(x) consistently.
            let start_pair = usize::from(iter == 0 && !has_anchor && pairs.len() > 2);
            for &(ia, ib) in &pairs[start_pair..] {
                let pa = photos[ia].as_ref().map_or(255, |g| g.data[px]);
                let pb = photos[ib].as_ref().map_or(255, |g| g.data[px]);
                if pa < CLIPPED && pb < CLIPPED {
                    sum_buf.push(f64::from(pa) / gains[ia] + f64::from(pb) / gains[ib]);
                }
            }
            s_vals[si] = if sum_buf.len() >= 2 {
                median_f64(&mut sum_buf).unwrap_or(0.0)
            } else {
                0.0
            };
        }

        // Step B: Update stripe pairs (k >= 1) via robust 2-variable least squares.
        for &(ia, ib) in pairs.iter().skip(1) {
            let (Some(ga), Some(gb)) = (photos[ia].as_ref(), photos[ib].as_ref()) else {
                continue;
            };
            a_buf.clear();
            b_buf.clear();
            t_buf.clear();
            for (si, &px) in samples.iter().enumerate() {
                if s_vals[si] > 8.0 && ga.data[px] < CLIPPED && gb.data[px] < CLIPPED {
                    a_buf.push(f64::from(ga.data[px]));
                    b_buf.push(f64::from(gb.data[px]));
                    t_buf.push(s_vals[si]);
                }
            }
            if let Some((alpha, beta)) =
                robust_pair_fit(&a_buf, &b_buf, &t_buf, (1.0 / gains[ia], 1.0 / gains[ib]))
            {
                gains[ia] = (1.0 / alpha).clamp(GAIN_MIN, GAIN_MAX);
                gains[ib] = (1.0 / beta).clamp(GAIN_MIN, GAIN_MAX);
            }
        }

        // Update (white, black) pair (0, 1).
        a_buf.clear();
        b_buf.clear();
        t_buf.clear();
        for (si, &px) in samples.iter().enumerate() {
            if s_vals[si] > 8.0 && white.data[px] < CLIPPED && black.data[px] < CLIPPED {
                a_buf.push(f64::from(white.data[px]));
                b_buf.push(f64::from(black.data[px]));
                t_buf.push(s_vals[si]);
            }
        }
        if has_anchor {
            // Anchor fixes black's scale at 1.0; refine white from W/g_W = S - B.
            let target_w: Vec<f64> = t_buf.iter().zip(&b_buf).map(|(s, b)| s - b).collect();
            if let Some(alpha) = robust_1d_fit(&a_buf, &target_w, 1.0 / gains[0]) {
                gains[0] = (1.0 / alpha).clamp(GAIN_MIN, GAIN_MAX);
            }
            gains[1] = 1.0;
        } else {
            // No anchor: try 2x2 fit for (white, black), falling back to coarse-stripe bounds
            // when white and black are collinear (e.g. a completely uniform wall).
            let solved_wb =
                robust_pair_fit(&a_buf, &b_buf, &t_buf, (1.0 / gains[0], 1.0 / gains[1]))
                    .map(|(aw, bb)| (1.0 / aw, 1.0 / bb));
            let (gw, gb) = solved_wb.unwrap_or_else(|| {
                estimate_wb_from_coarse(photos, &pairs, &gains, &samples, white, black)
            });
            let scale = gb.clamp(GAIN_MIN, GAIN_MAX);
            gains[0] = gw.clamp(GAIN_MIN, GAIN_MAX);
            gains[1] = scale;
            for g in &mut gains {
                *g = (*g / scale).clamp(GAIN_MIN, GAIN_MAX);
            }
        }
    }

    // Recompute S(x) and measure relative sum-rule spread.
    let mut rel_errs = Vec::new();
    for &px in &samples {
        sum_buf.clear();
        for &(ia, ib) in &pairs {
            let pa = photos[ia].as_ref().map_or(255, |g| g.data[px]);
            let pb = photos[ib].as_ref().map_or(255, |g| g.data[px]);
            if pa < CLIPPED && pb < CLIPPED {
                sum_buf.push(f64::from(pa) / gains[ia] + f64::from(pb) / gains[ib]);
            }
        }
        if sum_buf.len() >= 2 {
            let s = median_f64(&mut sum_buf).unwrap_or(0.0);
            if s > 10.0 {
                for &val in &sum_buf {
                    rel_errs.push((val - s).abs() / s);
                }
            }
        }
    }
    let spread = median_f64(&mut rel_errs).map_or(0.0, |m| 1.4826 * m);
    let fallback = !has_anchor && spread > MAX_NO_ANCHOR_SPREAD;
    Exposure {
        gains: if fallback { legacy } else { gains },
        anchor_fraction,
        spread,
        fallback,
    }
}

/// Fallback for a completely uniform view with no anchor where `(W, B)` are collinear:
/// reads `W_true` and `B_true` from the first few coarse stripe pairs.
fn estimate_wb_from_coarse(
    photos: &[Option<Gray>],
    pairs: &[(usize, usize)],
    gains: &[f64],
    samples: &[usize],
    white: &Gray,
    black: &Gray,
) -> (f64, f64) {
    let mut w_ratios = Vec::new();
    let mut b_ratios = Vec::new();
    for &(ia, ib) in pairs.iter().skip(1).take(3) {
        let (Some(ga), Some(gb)) = (photos[ia].as_ref(), photos[ib].as_ref()) else {
            continue;
        };
        for &px in samples {
            if ga.data[px] < CLIPPED && gb.data[px] < CLIPPED {
                let va = f64::from(ga.data[px]) / gains[ia];
                let vb = f64::from(gb.data[px]) / gains[ib];
                let (lo, hi) = if va < vb { (va, vb) } else { (vb, va) };
                if hi - lo > 10.0 {
                    if white.data[px] < CLIPPED {
                        w_ratios.push(f64::from(white.data[px]) / hi);
                    }
                    if black.data[px] < CLIPPED && lo >= 4.0 {
                        b_ratios.push(f64::from(black.data[px]) / lo);
                    }
                }
            }
        }
    }
    let gw = median_f64(&mut w_ratios).unwrap_or(gains[0]);
    let gb = median_f64(&mut b_ratios).unwrap_or(1.0);
    (gw, gb)
}

/// Previous balanced-pair mean-ratio gains: `black` and `white` stay `1.0`; each balanced pair's
/// inverse gets `mean(pattern) / mean(inverse)` relative to the pattern's `1.0`.
fn legacy_gains(photos: &[Option<Gray>], balanced: &[bool]) -> Vec<f64> {
    let means: Vec<f64> = photos
        .iter()
        .map(|p| {
            p.as_ref().map_or(0.0, |g| {
                g.data.iter().map(|&v| f64::from(v)).sum::<f64>() / g.data.len().max(1) as f64
            })
        })
        .collect();
    let mut gains = vec![1.0; photos.len()];
    for pair in 0..photos.len() / 2 {
        let at = 2 * pair;
        if balanced.get(at).copied().unwrap_or(false) {
            let (a, b) = (means[at], means[at + 1]);
            if a > 1.0 && b > 1.0 {
                // In the old decoder `b` was multiplied by `a / b`, which equals dividing `b` by `b / a`.
                gains[at + 1] = (b / a).clamp(0.25, 4.0);
            }
        }
    }
    gains
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graycode::{GrayCode, PatternFrame};

    fn make_scan_photos(
        w: u32,
        h: u32,
        ambient_fn: impl Fn(u32, u32) -> f64,
        lit_fn: impl Fn(u32, u32) -> Option<f64>,
        true_gains: &[f64],
    ) -> (GrayCode, Vec<Option<Gray>>) {
        let code = GrayCode::new(w, h);
        let frames = code.frames();
        let photos = frames
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let g = true_gains.get(k).copied().unwrap_or(1.0);
                let img = match *f {
                    PatternFrame::White => Gray::from_fn(w, h, |x, y| {
                        let base = ambient_fn(x, y) + lit_fn(x, y).unwrap_or(0.0);
                        (base * g).round().clamp(0.0, 255.0) as u8
                    }),
                    PatternFrame::Black => Gray::from_fn(w, h, |x, y| {
                        (ambient_fn(x, y) * g).round().clamp(0.0, 255.0) as u8
                    }),
                    PatternFrame::Bit { .. } => {
                        let pat = code.render(f);
                        Gray::from_fn(w, h, |x, y| {
                            let on = pat.get(x, y) > 0;
                            let base = ambient_fn(x, y)
                                + if on { lit_fn(x, y).unwrap_or(0.0) } else { 0.0 };
                            (base * g).round().clamp(0.0, 255.0) as u8
                        })
                    }
                };
                Some(img)
            })
            .collect();
        (code, photos)
    }

    #[test]
    fn anchor_and_sum_rule_recover_varying_gains_including_unbalanced_pairs() {
        let (w, h) = (64, 48);
        let gains: Vec<f64> = (0..30)
            .map(|k| 0.5 + 1.1 * f64::from((k * 7 + 3) % 13) / 12.0)
            .collect();
        let (_, photos) = make_scan_photos(
            w,
            h,
            |_, _| 40.0,
            |x, y| {
                ((12..52).contains(&x) && (8..40).contains(&y)).then(|| 70.0 + f64::from(x) * 0.5)
            },
            &gains,
        );
        let balanced = vec![true; photos.len()];
        let exp = solve(&photos, &balanced);
        assert!(!exp.fallback);
        assert!(exp.anchor_fraction > 0.3, "{}", exp.anchor_fraction);
        assert!(exp.spread < 0.03, "spread={}", exp.spread);
        let g_black = gains[1];
        for (k, (&got, &want)) in exp.gains.iter().zip(&gains).enumerate() {
            let rel_want = want / g_black;
            assert!(
                (got - rel_want).abs() / rel_want < 0.04,
                "photo {k}: got {got:.3}, want {rel_want:.3}"
            );
        }
    }

    #[test]
    fn no_anchor_projection_filling_view_still_recovers_gains_via_sum_rule() {
        let (w, h) = (64, 32);
        let gains: Vec<f64> = (0..26)
            .map(|k| 0.55 + 0.9 * f64::from((k * 5 + 1) % 11) / 10.0)
            .collect();
        let (_, photos) = make_scan_photos(
            w,
            h,
            |x, _| 25.0 + 0.3 * f64::from(x),
            |x, y| Some(65.0 + 0.6 * f64::from(x) + 0.4 * f64::from(y)),
            &gains,
        );
        let balanced = vec![true; photos.len()];
        let exp = solve(&photos, &balanced);
        assert!(!exp.fallback);
        assert!(exp.anchor_fraction < 0.01, "{}", exp.anchor_fraction);
        assert!(exp.spread < 0.03, "spread={}", exp.spread);
        let g_black = gains[1];
        for (k, (&got, &want)) in exp.gains.iter().zip(&gains).enumerate() {
            let rel_want = want / g_black;
            assert!(
                (got - rel_want).abs() / rel_want < 0.05,
                "photo {k}: got {got:.3}, want {rel_want:.3}"
            );
        }
    }

    #[test]
    fn a_wall_the_camera_turned_down_for_keeps_its_differences() {
        // The camera turns its exposure down to 0.4 for white. The wall is 200 to 560 levels
        // bright at the black photo's exposure, so white reads 80 to 224 as photographed.
        let (w, h) = (64, 48);
        let mut gains = vec![0.45; 26];
        (gains[0], gains[1]) = (0.4, 1.0);
        let inside = |x: u32, y: u32| (12..52).contains(&x) && (8..40).contains(&y);
        let (code, photos) = make_scan_photos(
            w,
            h,
            |_, _| 40.0,
            |x, y| inside(x, y).then(|| 160.0 + f64::from(x - 12) * 8.0),
            &gains,
        );
        assert_eq!(code.frames().len(), photos.len());
        let mut decoder = crate::graycode::Decoder::new(&code, w, h);
        for (i, photo) in photos.iter().enumerate() {
            if let Some(photo) = photo {
                decoder.add(i, photo);
            }
        }
        let scan = decoder.finish(&crate::graycode::DecodeSettings::default());
        // Every place reads as it was photographed. Cut at 255, all from x = 20 on were alike.
        assert_eq!(scan.white.data, scan.raw_white.data);
        assert_eq!(scan.white.get(20, 20), 106);
        assert_eq!(scan.white.get(50, 20), 202);
        // Where the projector does not reach, white and black still agree.
        let (white, black) = (scan.white.get(4, 4), scan.black.get(4, 4));
        assert!(white.abs_diff(black) <= 2, "{white} and {black}");
        // Nothing passes 255: the pictures are the photos divided by their gains, as before.
        let dim = Gray::from_fn(4, 4, |x, _| 40 + x as u8 * 10);
        let (white, black) = at_one_exposure(&dim, &dim, 0.5, 1.0);
        assert_eq!(white.data[..4], [80, 100, 120, 140]);
        assert_eq!(black.data, dim.data);
    }

    #[test]
    fn spatially_varying_gain_with_no_anchor_triggers_fallback() {
        let (w, h) = (64, 32);
        let code = GrayCode::new(w, h);
        let photos: Vec<Option<Gray>> = code
            .frames()
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let pat = code.render(f);
                Some(Gray::from_fn(w, h, |x, y| {
                    let base = 20.0 + 100.0 * f64::from(pat.get(x, y)) / 255.0;
                    // Continuous spatial gain shifts direction per frame -> violates sum rule.
                    let (fx, fy) = (f64::from(x) / f64::from(w), f64::from(y) / f64::from(h));
                    let gain = match k {
                        0 => 1.0,
                        _ if k % 4 == 1 => 0.45 + 1.45 * fx,
                        _ if k % 4 == 2 => 1.90 - 1.45 * fx,
                        _ if k % 4 == 3 => 0.45 + 1.45 * fy,
                        _ => 1.90 - 1.45 * fy,
                    };
                    (base * gain).round().clamp(0.0, 255.0) as u8
                }))
            })
            .collect();
        let exp = solve(&photos, &vec![true; photos.len()]);
        assert!(exp.anchor_fraction < 0.01);
        assert!(exp.spread > MAX_NO_ANCHOR_SPREAD, "spread={}", exp.spread);
        assert!(exp.fallback);
    }
}
