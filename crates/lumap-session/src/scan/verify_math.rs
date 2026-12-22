//! Thumbnail, exposure-gain, residual-statistics, and shift-scaling helpers for `verify`.

use super::sync;
use lumap_vision::exposure;
use lumap_vision::Gray;

/// Relative sum-rule error magnitude that alarms a thumbnail cell (15%).
pub(super) const ALARM_RESIDUAL: f64 = 0.15;
/// Minimum share of lit thumbnail cells that must alarm to trigger (2%).
pub(super) const ALARM_AREA: f64 = 0.02;
/// Minimum baseline sum `W/g_w + B/g_b` for a thumbnail cell to be judged.
const MIN_SUM: f64 = 24.0;
/// Minimum valid lit thumbnail cells required to run the check.
pub(super) const MIN_LIT_PIXELS: usize = 20;
/// Minimum share of positive and of negative alarms for a residual to count as both signs.
const MIN_EDGE_SIGN_SHARE: f64 = 0.20;
/// Minimum baseline gradient magnitude (levels) for an edge cell.
const MIN_EDGE_GRAD: f64 = 8.0;
/// Ratio of alarmed mean gradient to non-alarmed mean gradient indicating edge-aligned shift.
const EDGE_GRAD_RATIO: f64 = 1.8;
/// Share of alarmed cells sitting on strong baseline edges indicating shift.
const EDGE_OVERLAP_SHARE: f64 = 0.50;
/// Share of alarmed cells in the largest connected component for a compact blob.
const BLOB_DOMINANT_SHARE: f64 = 0.55;
/// Upper bound on lit-view share for a compact blob.
const BLOB_MAX_LIT_SHARE: f64 = 0.60;
/// Minimum bounding-box fill ratio for a compact blob.
const BLOB_MIN_FILL: f64 = 0.25;
/// Maximum neighbour-difference / mean-magnitude ratio for a smooth daylight residual.
const SMOOTH_RATIO_MAX: f64 = 0.38;
/// Minimum same-sign share for a smooth daylight residual.
const SMOOTH_SIGN_SHARE: f64 = 0.72;
/// Minimum fraction of cell pixels that must be below `CLIPPED` to count as unclipped.
const CLIP_CELL_NUM: usize = 10;

/// Box-averaged thumbnail with per-cell clipping flag.
#[derive(Debug, Clone)]
pub(super) struct Thumb {
    pub(super) gray: Gray,
    pub(super) clipped: Vec<bool>,
}

/// Active white/black baseline thumbnails and online exposure anchor state.
#[derive(Debug, Clone)]
pub(super) struct Baseline {
    pub(super) white: Thumb,
    pub(super) black: Thumb,
    pub(super) lit: Vec<bool>,
    pub(super) ring: Vec<bool>,
    pub(super) anchor: Vec<usize>,
    pub(super) g_w: f64,
    pub(super) g_b: f64,
    pub(super) clean_history: Vec<(Thumb, Thumb, bool)>,
}

/// Residual statistics computed over valid thumbnail cells.
pub(super) struct ResidualStats {
    pub(super) tw: usize,
    pub(super) th: usize,
    pub(super) e: Vec<f64>,
    pub(super) valid: Vec<bool>,
    pub(super) alarm: Vec<bool>,
    pub(super) lit_count: usize,
    pub(super) alarm_count: usize,
    pub(super) alarm_fraction: f64,
    pub(super) peak_error: f64,
    pub(super) mean_abs_e: f64,
    pub(super) smooth_same_sign: bool,
    pub(super) edge_aligned: bool,
}

/// Box-averaged thumbnail matching `sync::THUMB` (clamped down for tiny images).
pub(super) fn box_thumb(src: &Gray) -> Thumb {
    let tw = src.width.min(sync::THUMB.0).max(1);
    let th = src.height.min(sync::THUMB.1).max(1);
    let (w, h) = (src.width.max(1), src.height.max(1));
    let mut data = Vec::with_capacity((tw * th) as usize);
    let mut clipped = Vec::with_capacity((tw * th) as usize);
    for ty in 0..th {
        let y0 = (u64::from(ty) * u64::from(h) / u64::from(th)) as u32;
        let y1 = ((u64::from(ty + 1) * u64::from(h) / u64::from(th)) as u32)
            .max(y0 + 1)
            .min(h);
        for tx in 0..tw {
            let x0 = (u64::from(tx) * u64::from(w) / u64::from(tw)) as u32;
            let x1 = ((u64::from(tx + 1) * u64::from(w) / u64::from(tw)) as u32)
                .max(x0 + 1)
                .min(w);
            let (mut sum, mut count, mut clip) = (0u64, 0usize, 0usize);
            for y in y0..y1 {
                let row = y as usize * src.width as usize;
                for x in x0..x1 {
                    let v = src.data.get(row + x as usize).copied().unwrap_or(0);
                    sum += u64::from(v);
                    count += 1;
                    if v >= exposure::CLIPPED {
                        clip += 1;
                    }
                }
            }
            let c = count.max(1) as u64;
            data.push(((sum + c / 2) / c).min(255) as u8);
            clipped.push(clip * CLIP_CELL_NUM > count);
        }
    }
    Thumb {
        gray: Gray {
            width: tw,
            height: th,
            data,
        },
        clipped,
    }
}

fn footprint_masks(footprint: &Gray, tw: u32, th: u32) -> (Vec<bool>, Vec<bool>) {
    let (w, h) = (footprint.width.max(1), footprint.height.max(1));
    let n = (tw * th) as usize;
    let mut lit = vec![false; n];
    let mut any = vec![false; n];
    for ty in 0..th {
        let y0 = (u64::from(ty) * u64::from(h) / u64::from(th)) as u32;
        let y1 = ((u64::from(ty + 1) * u64::from(h) / u64::from(th)) as u32)
            .max(y0 + 1)
            .min(h);
        for tx in 0..tw {
            let x0 = (u64::from(tx) * u64::from(w) / u64::from(tw)) as u32;
            let x1 = ((u64::from(tx + 1) * u64::from(w) / u64::from(tw)) as u32)
                .max(x0 + 1)
                .min(w);
            let (mut on, mut count) = (0usize, 0usize);
            for y in y0..y1 {
                let row = y as usize * footprint.width as usize;
                for x in x0..x1 {
                    if footprint.data.get(row + x as usize).copied().unwrap_or(0) > 0 {
                        on += 1;
                    }
                    count += 1;
                }
            }
            let i = ty as usize * tw as usize + tx as usize;
            lit[i] = on * 2 >= count.max(1);
            any[i] = on > 0;
        }
    }
    let mut ring = vec![false; n];
    let (twu, thu) = (tw as usize, th as usize);
    for y in 0..thu {
        for x in 0..twu {
            let i = y * twu + x;
            if lit[i] {
                continue;
            }
            let mut touches = any[i];
            if !touches {
                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        let (nx, ny) = (x as isize + dx, y as isize + dy);
                        if (0..twu as isize).contains(&nx)
                            && (0..thu as isize).contains(&ny)
                            && lit[ny as usize * twu + nx as usize]
                        {
                            touches = true;
                        }
                    }
                }
            }
            ring[i] = touches;
        }
    }
    (lit, ring)
}

pub(super) fn build_baseline(white: &Gray, black: &Gray, footprint: &Gray) -> Baseline {
    let wt = box_thumb(white);
    let bt = box_thumb(black);
    let (tw, th) = (wt.gray.width, wt.gray.height);
    let (lit, ring) = footprint_masks(footprint, tw, th);
    let mut g_w = 1.0;
    let mut anchor = Vec::new();
    if let Some(gw) = exposure::anchor_white_gain(&wt.gray, &bt.gray) {
        let mut idx = Vec::new();
        for i in 0..wt.gray.data.len() {
            let b = bt.gray.data[i];
            if !wt.clipped[i] && !bt.clipped[i] && (20..=240).contains(&b) {
                let r = f64::from(wt.gray.data[i]) / f64::from(b);
                if (r - gw).abs() <= 0.04 {
                    idx.push(i);
                }
            }
        }
        if idx.len() * 100 >= wt.gray.data.len() {
            g_w = gw;
            anchor = idx;
        }
    }
    Baseline {
        white: wt,
        black: bt,
        lit,
        ring,
        anchor,
        g_w,
        g_b: 1.0,
        clean_history: Vec::new(),
    }
}

fn anchor_pair_gains(base: &Baseline, p: &Thumb, q: &Thumb) -> Option<(f64, f64)> {
    if base.anchor.is_empty() {
        return None;
    }
    let median_ratio = |img: &Thumb| -> Option<f64> {
        let mut ratios: Vec<f64> = base
            .anchor
            .iter()
            .filter(|&&i| {
                i < img.gray.data.len()
                    && !img.clipped[i]
                    && !base.black.clipped[i]
                    && base.black.gray.data[i] >= 16
            })
            .map(|&i| f64::from(img.gray.data[i]) / f64::from(base.black.gray.data[i]))
            .collect();
        if ratios.len() * 2 < base.anchor.len() || ratios.len() < 8 {
            return None;
        }
        ratios.sort_by(f64::total_cmp);
        let med = ratios[ratios.len() / 2];
        if !med.is_finite() || med <= 0.05 {
            return None;
        }
        let spread = (ratios[ratios.len() * 4 / 5] - ratios[ratios.len() / 5]) / med;
        (spread <= 0.12).then(|| med.clamp(0.125, 8.0))
    };
    Some((median_ratio(p)?, median_ratio(q)?))
}

pub(super) fn pair_gains(
    base: &Baseline,
    p: &Thumb,
    q: &Thumb,
    balanced: bool,
) -> (f64, f64, f64, f64, bool) {
    if let Some((gp, gq)) = anchor_pair_gains(base, p, q) {
        return (base.g_w, base.g_b, gp, gq, false);
    }
    let mut photos = Vec::with_capacity(4 + base.clean_history.len() * 2);
    let mut bal = Vec::with_capacity(4 + base.clean_history.len() * 2);
    photos.push(Some(base.white.gray.clone()));
    photos.push(Some(base.black.gray.clone()));
    bal.extend([false, false]);
    for (hp, hq, hb) in &base.clean_history {
        photos.push(Some(hp.gray.clone()));
        photos.push(Some(hq.gray.clone()));
        bal.extend([*hb, *hb]);
    }
    photos.push(Some(p.gray.clone()));
    photos.push(Some(q.gray.clone()));
    bal.extend([balanced, balanced]);
    // These are pairs as they came, of no one axis: nothing says which has the wider stripes. A
    // stripe wider than the picture is told by how the light falls off (`exposure_solve.rs`).
    let exp = exposure::solve(&photos, &bal, &[]);
    let n = exp.gains.len();
    let (gp, gq) = (
        exp.gains.get(n.saturating_sub(2)).copied().unwrap_or(1.0),
        exp.gains.get(n.saturating_sub(1)).copied().unwrap_or(1.0),
    );
    if exp.fallback {
        (base.g_w, base.g_b, gp, gq, true)
    } else {
        let gw = exp.gains.first().copied().unwrap_or(base.g_w);
        let gb = exp.gains.get(1).copied().unwrap_or(base.g_b);
        (gw, gb, gp, gq, false)
    }
}

#[allow(clippy::too_many_lines)]
pub(super) fn residual_stats(
    base: &Baseline,
    p: &Thumb,
    q: &Thumb,
    (g_w, g_b, g_p, g_q): (f64, f64, f64, f64),
) -> ResidualStats {
    let (tw, th) = (
        base.white.gray.width as usize,
        base.white.gray.height as usize,
    );
    let n = tw * th;
    let mut s0 = vec![0.0f64; n];
    for (i, value) in s0.iter_mut().enumerate().take(n) {
        *value =
            f64::from(base.white.gray.data[i]) / g_w + f64::from(base.black.gray.data[i]) / g_b;
    }
    let mut grad = vec![0.0f64; n];
    for y in 0..th {
        for x in 0..tw {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(tw - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(th - 1);
            let gx = (s0[y * tw + x1] - s0[y * tw + x0]).abs();
            let gy = (s0[y1 * tw + x] - s0[y0 * tw + x]).abs();
            grad[y * tw + x] = gx.hypot(gy);
        }
    }
    let mut valid = vec![false; n];
    let mut e = vec![0.0f64; n];
    let mut alarm = vec![false; n];
    let (mut lit_count, mut alarm_count, mut pos_count, mut neg_count) =
        (0usize, 0usize, 0usize, 0usize);
    let (mut peak_error, mut sum_abs_e) = (0.0f64, 0.0f64);
    let mut grads_valid = Vec::with_capacity(n);
    for i in 0..n {
        if base.white.clipped[i]
            || base.black.clipped[i]
            || p.clipped[i]
            || q.clipped[i]
            || s0[i] < MIN_SUM
        {
            continue;
        }
        let in_lit = base.lit[i];
        let in_ring = base.ring[i] && grad[i] >= MIN_EDGE_GRAD;
        if !in_lit && !in_ring {
            continue;
        }
        valid[i] = true;
        let val = (f64::from(p.gray.data[i]) / g_p + f64::from(q.gray.data[i]) / g_q) / s0[i] - 1.0;
        e[i] = val;
        let ae = val.abs();
        if in_lit {
            lit_count += 1;
            sum_abs_e += ae;
            grads_valid.push(grad[i]);
        }
        if ae >= ALARM_RESIDUAL {
            alarm[i] = true;
            alarm_count += 1;
            if val > 0.0 {
                pos_count += 1;
            } else {
                neg_count += 1;
            }
            if ae > peak_error {
                peak_error = ae;
            }
        }
    }
    let alarm_fraction = if lit_count == 0 {
        0.0
    } else {
        alarm_count as f64 / lit_count as f64
    };
    let mean_abs_e = if lit_count == 0 {
        0.0
    } else {
        sum_abs_e / lit_count as f64
    };
    let smooth_same_sign = is_smooth_same_sign(
        tw,
        th,
        &e,
        &valid,
        alarm_count,
        pos_count,
        neg_count,
        mean_abs_e,
    );
    let edge_aligned = is_edge_aligned(
        &grad,
        &grads_valid,
        &valid,
        &alarm,
        alarm_count,
        pos_count,
        neg_count,
    );
    ResidualStats {
        tw,
        th,
        e,
        valid,
        alarm,
        lit_count,
        alarm_count,
        alarm_fraction,
        peak_error,
        mean_abs_e,
        smooth_same_sign,
        edge_aligned,
    }
}

#[allow(clippy::too_many_arguments)]
fn is_smooth_same_sign(
    tw: usize,
    th: usize,
    e: &[f64],
    valid: &[bool],
    alarm_count: usize,
    pos_count: usize,
    neg_count: usize,
    mean_abs_e: f64,
) -> bool {
    if mean_abs_e <= 1e-4 {
        return false;
    }
    let (mut diff_sum, mut diff_n) = (0.0f64, 0usize);
    for y in 0..th {
        for x in 0..tw {
            let i = y * tw + x;
            if !valid[i] {
                continue;
            }
            if x + 1 < tw && valid[i + 1] {
                diff_sum += (e[i] - e[i + 1]).abs();
                diff_n += 1;
            }
            if y + 1 < th && valid[i + tw] {
                diff_sum += (e[i] - e[i + tw]).abs();
                diff_n += 1;
            }
        }
    }
    let smooth = diff_n > 0 && (diff_sum / diff_n as f64) <= mean_abs_e * SMOOTH_RATIO_MAX;
    let same_sign = if alarm_count > 0 {
        pos_count.max(neg_count) as f64 / alarm_count as f64 >= SMOOTH_SIGN_SHARE
    } else {
        let (mut p, mut m) = (0usize, 0usize);
        for (&v, &ok) in e.iter().zip(valid) {
            if ok && v.abs() >= 0.02 {
                if v > 0.0 {
                    p += 1;
                } else {
                    m += 1;
                }
            }
        }
        p + m == 0 || p.max(m) as f64 / (p + m) as f64 >= SMOOTH_SIGN_SHARE
    };
    smooth && same_sign
}

fn is_edge_aligned(
    grad: &[f64],
    grads_valid: &[f64],
    valid: &[bool],
    alarm: &[bool],
    alarm_count: usize,
    pos_count: usize,
    neg_count: usize,
) -> bool {
    if alarm_count < 4 || grads_valid.len() < MIN_LIT_PIXELS {
        return false;
    }
    let pos_share = pos_count as f64 / alarm_count as f64;
    let neg_share = neg_count as f64 / alarm_count as f64;
    if pos_share < MIN_EDGE_SIGN_SHARE || neg_share < MIN_EDGE_SIGN_SHARE {
        return false;
    }
    let mut sorted = grads_valid.to_vec();
    sorted.sort_by(f64::total_cmp);
    let strong_thr = sorted[sorted.len() * 3 / 4].max(MIN_EDGE_GRAD);
    let (mut g_alarm, mut g_other, mut n_other, mut on_edge) = (0.0f64, 0.0f64, 0usize, 0usize);
    for i in 0..valid.len() {
        if !valid[i] {
            continue;
        }
        if alarm[i] {
            g_alarm += grad[i];
            if grad[i] >= strong_thr {
                on_edge += 1;
            }
        } else {
            g_other += grad[i];
            n_other += 1;
        }
    }
    let mean_alarm = g_alarm / alarm_count as f64;
    let mean_other = if n_other == 0 {
        0.0
    } else {
        g_other / n_other as f64
    };
    let overlap = on_edge as f64 / alarm_count as f64;
    mean_alarm >= MIN_EDGE_GRAD
        && (overlap >= EDGE_OVERLAP_SHARE || mean_alarm >= mean_other.max(1.0) * EDGE_GRAD_RATIO)
}

pub(super) fn is_compact_blob(stats: &ResidualStats) -> bool {
    if stats.alarm_count == 0 || stats.lit_count == 0 {
        return false;
    }
    let (tw, th) = (stats.tw, stats.th);
    let mut seen = vec![false; tw * th];
    let mut stack = Vec::new();
    let mut best = (0usize, 0usize);
    for start in 0..tw * th {
        if !stats.alarm[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut count, mut min_x, mut max_x, mut min_y, mut max_y) =
            (0usize, tw, 0usize, th, 0usize);
        while let Some(idx) = stack.pop() {
            let (x, y) = (idx % tw, idx / tw);
            count += 1;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < tw && ny < th {
                    let ni = ny * tw + nx;
                    if stats.alarm[ni] && !seen[ni] {
                        seen[ni] = true;
                        stack.push(ni);
                    }
                }
            }
        }
        if count > best.0 {
            let bbox = (max_x - min_x + 1) * (max_y - min_y + 1);
            best = (count, bbox);
        }
    }
    let (largest, bbox) = best;
    largest as f64 / stats.alarm_count as f64 >= BLOB_DOMINANT_SHARE
        && largest as f64 / stats.lit_count as f64 <= BLOB_MAX_LIT_SHARE
        && largest as f64 / bbox.max(1) as f64 >= BLOB_MIN_FILL
}

pub(super) fn signed_diff(
    p: &Thumb,
    q: &Thumb,
    base: &Baseline,
    (g_w, g_b, g_p, g_q): (f64, f64, f64, f64),
) -> Vec<f64> {
    let n = base.white.gray.data.len();
    let mut out = vec![0.0f64; n];
    for (i, value) in out.iter_mut().enumerate().take(n) {
        let s = f64::from(base.white.gray.data[i]) / g_w + f64::from(base.black.gray.data[i]) / g_b;
        if s >= MIN_SUM {
            *value = (f64::from(p.gray.data[i]) / g_p - f64::from(q.gray.data[i]) / g_q) / s;
        }
    }
    out
}

pub(super) fn abs_corr(a: &[f64], b: &[f64], valid: &[bool]) -> f64 {
    if a.len() != b.len() || a.len() != valid.len() {
        return 0.0;
    }
    let (mut n, mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..valid.len() {
        if !valid[i] {
            continue;
        }
        let (va, vb) = (a[i], b[i]);
        n += 1.0;
        sa += va;
        sb += vb;
        saa += va * va;
        sbb += vb * vb;
        sab += va * vb;
    }
    if n < f64::from(MIN_LIT_PIXELS as u32) {
        return 0.0;
    }
    let va = saa - sa * sa / n;
    let vb = sbb - sb * sb / n;
    if va <= 1e-6 || vb <= 1e-6 {
        return 0.0;
    }
    ((sab - sa * sb / n) / (va * vb).sqrt()).abs()
}

pub(super) fn max_pair_sum(a: &Gray, ga: f64, b: &Gray, gb: f64) -> f64 {
    let (inv_a, inv_b) = (1.0 / ga.max(1e-6), 1.0 / gb.max(1e-6));
    a.data
        .iter()
        .zip(&b.data)
        .map(|(&pa, &pb)| f64::from(pa) * inv_a + f64::from(pb) * inv_b)
        .fold(0.0, f64::max)
}

pub(super) fn scaled_sum_gray(a: &Gray, ga: f64, b: &Gray, gb: f64, scale: f64) -> Gray {
    let (inv_a, inv_b) = (scale / ga.max(1e-6), scale / gb.max(1e-6));
    Gray {
        width: a.width,
        height: a.height,
        data: a
            .data
            .iter()
            .zip(&b.data)
            .map(|(&pa, &pb)| {
                (f64::from(pa) * inv_a + f64::from(pb) * inv_b)
                    .round()
                    .clamp(0.0, 255.0) as u8
            })
            .collect(),
    }
}
