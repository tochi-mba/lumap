//! Evidence A (stripe zero-crossings with depth-jump clearance) and bar-interior Evidence B
//! splitting for [`super`].
//!
//! At a zero-crossing of `o_k = P_k - Q_k`, the projected stripe edge `p_edge` is known exactly.
//! Fitting a local 2D plane to neighbouring valid pixels away from the crossing (where `|o_k|` is
//! strong, so pair `k` does not pull the estimate) gives the map coordinate `p_other` from all
//! other pairs and its gradient `g`. Along the unit direction `dir = g / |g|`, the pair's slide
//! obeys `d_k . dir = (p_other - p_edge) / |g|`.

use super::{EdgeEvidence, NodeObservation, SlideField, MAX_LOCAL_SHIFT_PX};
use crate::shift::sample_f32_bilinear;
use lumap_core::geom::Vec2;

/// Maximum evenly spaced Evidence A edge observations kept per pair.
const MAX_EDGES_PER_PAIR: usize = 2048;
/// Minimum radius around a zero-crossing for the leave-one-pair-out local plane.
const PLANE_RADIUS: i32 = 6;
/// Minimum neighbour count to accept a leave-one-pair-out quadratic surface fit.
const MIN_QUAD_NEIGHBOURS: usize = 12;
/// Minimum neighbour count to accept a leave-one-pair-out linear plane fit.
const MIN_PLANE_NEIGHBOURS: usize = 6;
/// Amplitude ratio above which both sides of a crossing are saturated (binary step, no subpixel info).
const SATURATED_STEP_RATIO: f32 = 0.95;
/// Minimum gradient magnitude (projector px per camera px) for a valid crossing.
const MIN_GRAD_PX: f64 = 0.05;
/// Maximum gradient magnitude (projector px per camera px) for a valid crossing.
const MAX_GRAD_PX: f64 = 24.0;
/// Minimum cosine alignment between the crossing segment and the coordinate gradient.
const MIN_SEG_ALIGN: f64 = 0.35;
/// Minimum contrast difference required across a balanced fold margin (projector px).
const FOLD_GUARD_PX: f64 = 2.0;

/// Describes one exposure-normalized stripe pair for Evidence A extraction.
#[derive(Debug, Clone, Copy)]
pub struct StripePairRef<'a> {
    /// Exposure-normalized pattern frame (`P_k / g_k`).
    pub p: &'a [f32],
    /// Exposure-normalized inverse frame (`Q_k / h_k`).
    pub q: &'a [f32],
    /// Projector axis: `0` for X (columns), `1` for Y (rows).
    pub axis: u8,
    /// Gray-code bit index (`0` = finest).
    pub bit: u32,
    /// Projector extent along `axis`, in pixels.
    pub axis_size: u32,
    /// Fold threshold `m` when this pair is a balanced coarsest pair.
    pub balance_fold: Option<u32>,
    /// Minimum `|o1 - o0|` swing required across a zero-crossing.
    pub min_diff: f32,
    /// Maximum plausible slide gap (camera px) accepted from one crossing.
    pub max_gap_px: f64,
}

/// Computes a camera-resolution mask marking pixels at least `clearance_px` away from every
/// depth jump and invalid-to-valid discontinuity in `proj`.
///
/// The image frame border itself is not treated as a depth jump unless a pixel has no reading.
#[must_use]
pub fn jump_clearance_mask(
    proj: &[[f32; 2]],
    width: u32,
    height: u32,
    clearance_px: f64,
) -> Vec<bool> {
    let (w, h) = (width as usize, height as usize);
    let n = w.saturating_mul(h);
    if w == 0 || h == 0 || proj.len() != n {
        return Vec::new();
    }
    let jump_limit = estimate_jump_limit(proj, w, h);
    let inf = u32::MAX / 4;
    let mut dist = vec![inf; n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let p = proj[i];
            if !p[0].is_finite() || !p[1].is_finite() || is_jump_pixel(proj, w, h, x, y, jump_limit)
            {
                dist[i] = 0;
            }
        }
    }
    chamfer_two_pass(&mut dist, w, h);
    let need = (clearance_px.max(0.0) * 2.0).ceil() as u32;
    dist.into_iter().map(|d| d >= need).collect()
}

/// Extracts Evidence A stripe-edge observations for one pair using a leave-one-pair-out local
/// plane fit away from depth jumps (`clear_mask`).
#[must_use]
pub fn evidence_a_from_pair(
    pair: &StripePairRef<'_>,
    proj: &[[f32; 2]],
    clear_mask: &[bool],
    width: u32,
    height: u32,
) -> Vec<EdgeEvidence> {
    let (w, h) = (width as usize, height as usize);
    let n = w.saturating_mul(h);
    if w < 8
        || h < 8
        || pair.p.len() != n
        || pair.q.len() != n
        || proj.len() != n
        || clear_mask.len() != n
        || pair.axis > 1
        || pair.axis_size < 4
        || pair.bit >= 24
    {
        return Vec::new();
    }
    let obs: Vec<f32> = pair.p.iter().zip(pair.q).map(|(&a, &b)| a - b).collect();
    let amp = reference_amplitude(&obs, clear_mask);
    if amp < pair.min_diff.max(1.0) {
        return Vec::new();
    }
    let min_step_diff = pair.min_diff.max(0.15 * amp);
    let max_gap = pair.max_gap_px.clamp(0.5, MAX_LOCAL_SHIFT_PX);
    let half = f64::from(1u32 << pair.bit);
    let mut raw = Vec::new();
    let ctx = CrossingCtx {
        pair,
        obs: &obs,
        proj,
        clear: clear_mask,
        w,
        h,
        amp,
        min_step_diff,
        half,
        max_gap,
    };
    scan_axis_crossings(&ctx, true, &mut raw);
    scan_axis_crossings(&ctx, false, &mut raw);
    subsample_even(raw, MAX_EDGES_PER_PAIR)
}

/// Measures separate Evidence B shifts for pattern (`p`) and inverse (`q`) on flat stripe-bar
/// interiors where no stripe edge contaminates the local gradient.
#[must_use]
pub fn evidence_b_split_pair(
    p: &[f32],
    q: &[f32],
    white: &[f32],
    black: &[f32],
    width: u32,
    height: u32,
    spacing: f64,
) -> (Vec<NodeObservation>, Vec<NodeObservation>) {
    let (w, h) = (width as usize, height as usize);
    let n = w.saturating_mul(h);
    if w < 16 || h < 16 || p.len() != n || q.len() != n || white.len() != n || black.len() != n {
        return (Vec::new(), Vec::new());
    }
    let (ref_p, ref_q, mask) = build_bar_interior_refs(p, q, white, black, w, h);
    let s = spacing.max(16.0);
    let radius = (s * 0.65).round().clamp(8.0, 48.0) as i32;
    let cols = (f64::from(width) / s).ceil().max(1.0) as usize + 1;
    let rows = (f64::from(height) / s).ceil().max(1.0) as usize + 1;
    let stride = if width.max(height) >= 640 { 2 } else { 1 };
    let mut ev_p = Vec::new();
    let mut ev_q = Vec::new();
    for ry in 0..rows {
        for cx in 0..cols {
            let node = (cx as f64 * s, ry as f64 * s);
            if let Some(op) =
                masked_lk_tile(&ref_p, p, &mask, (width, height), node, radius, stride)
            {
                ev_p.push(op);
            }
            if let Some(oq) =
                masked_lk_tile(&ref_q, q, &mask, (width, height), node, radius, stride)
            {
                ev_q.push(oq);
            }
        }
    }
    (ev_p, ev_q)
}

/// Pearson correlation between neighbouring edge residuals of the same pair after subtracting
/// `field`. Values under `0.2` indicate edges no longer err together.
#[must_use]
pub fn edge_residual_correlation(edges: &[EdgeEvidence], field: &SlideField) -> f64 {
    if edges.len() < 4 {
        return 0.0;
    }
    let res: Vec<f64> = edges
        .iter()
        .map(|e| {
            let d = field.at(e.x, e.y);
            d.x * e.dir.x + d.y * e.dir.y - e.gap_px
        })
        .collect();
    let (mut sx, mut sy, mut sxx, mut syy, mut sxy, mut m) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for pair in res.chunks_exact(2) {
        let (a, b) = (pair[0], pair[1]);
        sx += a;
        sy += b;
        sxx += a * a;
        syy += b * b;
        sxy += a * b;
        m += 1.0;
    }
    let vx = sxx - sx * sx / m;
    let vy = syy - sy * sy / m;
    if vx <= 1e-12 || vy <= 1e-12 {
        return 0.0;
    }
    ((sxy - sx * sy / m) / (vx * vy).sqrt()).clamp(-1.0, 1.0)
}

struct CrossingCtx<'a> {
    pair: &'a StripePairRef<'a>,
    obs: &'a [f32],
    proj: &'a [[f32; 2]],
    clear: &'a [bool],
    w: usize,
    h: usize,
    amp: f32,
    min_step_diff: f32,
    half: f64,
    max_gap: f64,
}

fn scan_axis_crossings(ctx: &CrossingCtx<'_>, horiz: bool, out: &mut Vec<EdgeEvidence>) {
    let y_end = if horiz {
        ctx.h
    } else {
        ctx.h.saturating_sub(1)
    };
    let x_end = if horiz {
        ctx.w.saturating_sub(1)
    } else {
        ctx.w
    };
    let step_idx = if horiz { 1 } else { ctx.w };
    let seg_dir = if horiz {
        Vec2::new(1.0, 0.0)
    } else {
        Vec2::new(0.0, 1.0)
    };
    for y in 0..y_end {
        for x in 0..x_end {
            let i0 = y * ctx.w + x;
            let i1 = i0 + step_idx;
            if !ctx.clear[i0] || !ctx.clear[i1] {
                continue;
            }
            let (o0, o1) = (ctx.obs[i0], ctx.obs[i1]);
            let crosses = (o0 < 0.0 && o1 >= 0.0) || (o0 > 0.0 && o1 <= 0.0);
            if !crosses || (o1 - o0).abs() < ctx.min_step_diff {
                continue;
            }
            let sat = ctx.amp * SATURATED_STEP_RATIO;
            if o0.abs() >= sat && o1.abs() >= sat {
                continue;
            }
            let t = f64::from(-o0 / (o1 - o0)).clamp(0.0, 1.0);
            let xc = x as f64 + 0.5 + if horiz { t } else { 0.0 };
            let yc = y as f64 + 0.5 + if horiz { 0.0 } else { t };
            if let Some(ev) = evaluate_crossing(ctx, xc, yc, seg_dir, (o1 - o0).abs()) {
                out.push(ev);
            }
        }
    }
}

fn evaluate_crossing(
    ctx: &CrossingCtx<'_>,
    xc: f64,
    yc: f64,
    seg_dir: Vec2,
    diff_mag: f32,
) -> Option<EdgeEvidence> {
    let (a, gx, gy) = fit_local_plane_other(ctx, xc, yc)?;
    let gmag = gx.hypot(gy);
    if !gmag.is_finite() || !(MIN_GRAD_PX..=MAX_GRAD_PX).contains(&gmag) {
        return None;
    }
    let dir = Vec2::new(gx / gmag, gy / gmag);
    if (dir.x * seg_dir.x + dir.y * seg_dir.y).abs() < MIN_SEG_ALIGN {
        return None;
    }
    let half = ctx.half;
    let edge_idx = ((a / half - 1.0) * 0.5).round();
    let p_edge = (2.0 * edge_idx + 1.0) * half;
    let axis_len = f64::from(ctx.pair.axis_size);
    if !p_edge.is_finite() || p_edge <= 0.0 || p_edge >= axis_len {
        return None;
    }
    if let Some(m_fold) = ctx.pair.balance_fold {
        let k = half;
        let r = if p_edge < k {
            p_edge
        } else {
            (2.0 * k - 1.0) - p_edge
        };
        if (r - f64::from(m_fold)).abs() <= FOLD_GUARD_PX {
            return None;
        }
    }
    let miss = a - p_edge;
    if miss.abs() > half * 0.5 {
        return None;
    }
    let gap_px = miss / gmag;
    if !gap_px.is_finite() || gap_px.abs() > ctx.max_gap {
        return None;
    }
    let weight = f64::from(diff_mag / ctx.amp).clamp(0.25, 2.0);
    Some(EdgeEvidence {
        x: xc,
        y: yc,
        dir,
        gap_px,
        weight,
    })
}

/// Fits a local quadratic surface `p(x, y) = a + gx*(x - xc) + gy*(y - yc) + ...` (falling back
/// to a linear plane when too few samples are available) to valid clear neighbours well inside the
/// flat stripe bars of pair `k` (`|o_k|` large) so pair `k` does not pull `a` and lens or
/// perspective curvature does not bias the intercept.
fn fit_local_plane_other(ctx: &CrossingCtx<'_>, xc: f64, yc: f64) -> Option<(f64, f64, f64)> {
    let axis = usize::from(ctx.pair.axis);
    let cx = xc.floor() as i32;
    let cy = yc.floor() as i32;
    let x0 = (cx - PLANE_RADIUS).max(0) as usize;
    let x1 = (cx + PLANE_RADIUS).min(ctx.w as i32 - 1) as usize;
    let y0 = (cy - PLANE_RADIUS).max(0) as usize;
    let y1 = (cy + PLANE_RADIUS).min(ctx.h as i32 - 1) as usize;
    let inv_r = 1.0 / f64::from(PLANE_RADIUS);
    for min_ratio in [0.6_f32, 0.35_f32] {
        let thresh = ctx.amp * min_ratio;
        let mut m = [[0.0_f64; 6]; 6];
        let mut rhs = [0.0_f64; 6];
        let mut count = 0usize;
        let mut saw_pos = false;
        let mut saw_neg = false;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let i = y * ctx.w + x;
                if !ctx.clear[i] {
                    continue;
                }
                let o = ctx.obs[i];
                if o.abs() < thresh {
                    continue;
                }
                let v = f64::from(ctx.proj[i][axis]);
                if !v.is_finite() {
                    continue;
                }
                let ratio = f64::from((o.abs() / ctx.amp).min(1.0));
                let wt = ratio * ratio;
                let ux = (x as f64 + 0.5 - xc) * inv_r;
                let uy = (y as f64 + 0.5 - yc) * inv_r;
                let row = [1.0, ux, uy, ux * ux, ux * uy, uy * uy];
                for r in 0..6 {
                    rhs[r] += wt * row[r] * v;
                    for c in 0..6 {
                        m[r][c] += wt * row[r] * row[c];
                    }
                }
                if o > 0.0 {
                    saw_pos = true;
                } else {
                    saw_neg = true;
                }
                count += 1;
            }
        }
        if count >= MIN_QUAD_NEIGHBOURS && saw_pos && saw_neg {
            if let Some(sol) = solve_6x6(m, rhs) {
                return Some((sol[0], sol[1] * inv_r, sol[2] * inv_r));
            }
        }
        if count >= MIN_PLANE_NEIGHBOURS && saw_pos && saw_neg {
            let m3 = [
                [m[0][0], m[0][1], m[0][2]],
                [m[1][0], m[1][1], m[1][2]],
                [m[2][0], m[2][1], m[2][2]],
            ];
            let rhs3 = [rhs[0], rhs[1], rhs[2]];
            if let Some(sol) = solve_3x3(m3, rhs3) {
                return Some((sol[0], sol[1] * inv_r, sol[2] * inv_r));
            }
        }
    }
    None
}

fn solve_6x6(mut a: [[f64; 6]; 6], mut b: [f64; 6]) -> Option<[f64; 6]> {
    for col in 0..6 {
        let mut pivot = col;
        let mut best = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            let v = row[col].abs();
            if v > best {
                best = v;
                pivot = r;
            }
        }
        if !best.is_finite() || best < 1e-9 {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let diag = a[col][col];
        let pivot_row = a[col];
        for r in (col + 1)..6 {
            let factor = a[r][col] / diag;
            a[r][col] = 0.0;
            for (dst, src) in a[r][(col + 1)..6].iter_mut().zip(&pivot_row[(col + 1)..6]) {
                *dst -= factor * *src;
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = [0.0_f64; 6];
    for r in (0..6).rev() {
        let mut sum = b[r];
        for (coeff, val) in a[r][(r + 1)..6].iter().zip(&x[(r + 1)..6]) {
            sum -= *coeff * *val;
        }
        let val = sum / a[r][r];
        if !val.is_finite() {
            return None;
        }
        x[r] = val;
    }
    Some(x)
}

fn solve_3x3(m: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let c00 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let c01 = -(m[1][0] * m[2][2] - m[1][2] * m[2][0]);
    let c02 = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det = m[0][0] * c00 + m[0][1] * c01 + m[0][2] * c02;
    if !det.is_finite() || det.abs() < 1e-9 {
        return None;
    }
    let c10 = -(m[0][1] * m[2][2] - m[0][2] * m[2][1]);
    let c11 = m[0][0] * m[2][2] - m[0][2] * m[2][0];
    let c12 = -(m[0][0] * m[2][1] - m[0][1] * m[2][0]);
    let c20 = m[0][1] * m[1][2] - m[0][2] * m[1][1];
    let c21 = -(m[0][0] * m[1][2] - m[0][2] * m[1][0]);
    let c22 = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    let x0 = (c00 * b[0] + c10 * b[1] + c20 * b[2]) / det;
    let x1 = (c01 * b[0] + c11 * b[1] + c21 * b[2]) / det;
    let x2 = (c02 * b[0] + c12 * b[1] + c22 * b[2]) / det;
    (x0.is_finite() && x1.is_finite() && x2.is_finite()).then_some([x0, x1, x2])
}

fn estimate_jump_limit(proj: &[[f32; 2]], w: usize, h: usize) -> f64 {
    let mut steps = Vec::new();
    let stride = (w.max(h) / 128).max(1);
    for y in (0..h).step_by(stride) {
        for x in (0..w.saturating_sub(1)).step_by(stride) {
            let (a, b) = (proj[y * w + x], proj[y * w + x + 1]);
            if a[0].is_finite() && a[1].is_finite() && b[0].is_finite() && b[1].is_finite() {
                let d = f64::from(b[0] - a[0]).hypot(f64::from(b[1] - a[1]));
                if d > 0.05 && d < 32.0 {
                    steps.push(d);
                }
            }
        }
    }
    for y in (0..h.saturating_sub(1)).step_by(stride) {
        for x in (0..w).step_by(stride) {
            let (a, b) = (proj[y * w + x], proj[(y + 1) * w + x]);
            if a[0].is_finite() && a[1].is_finite() && b[0].is_finite() && b[1].is_finite() {
                let d = f64::from(b[0] - a[0]).hypot(f64::from(b[1] - a[1]));
                if d > 0.05 && d < 32.0 {
                    steps.push(d);
                }
            }
        }
    }
    if steps.len() < 16 {
        return 6.0;
    }
    let mid = steps.len() / 2;
    let (_, &mut med, _) = steps.select_nth_unstable_by(mid, f64::total_cmp);
    (med * 3.0).max(4.0)
}

fn is_jump_pixel(proj: &[[f32; 2]], w: usize, h: usize, x: usize, y: usize, limit: f64) -> bool {
    let p = proj[y * w + x];
    for (nx, ny) in [
        (x.wrapping_sub(1), y),
        (x + 1, y),
        (x, y.wrapping_sub(1)),
        (x, y + 1),
    ] {
        if nx >= w || ny >= h {
            continue;
        }
        let q = proj[ny * w + nx];
        if !q[0].is_finite() || !q[1].is_finite() {
            return true;
        }
        let step = f64::from(q[0] - p[0]).hypot(f64::from(q[1] - p[1]));
        if step > limit {
            return true;
        }
    }
    false
}

fn chamfer_two_pass(dist: &mut [u32], w: usize, h: usize) {
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut best = dist[i];
            if x > 0 {
                best = best.min(dist[i - 1].saturating_add(2));
            }
            if y > 0 {
                let up = (y - 1) * w + x;
                best = best.min(dist[up].saturating_add(2));
                if x > 0 {
                    best = best.min(dist[up - 1].saturating_add(3));
                }
                if x + 1 < w {
                    best = best.min(dist[up + 1].saturating_add(3));
                }
            }
            dist[i] = best;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut best = dist[i];
            if x + 1 < w {
                best = best.min(dist[i + 1].saturating_add(2));
            }
            if y + 1 < h {
                let dn = (y + 1) * w + x;
                best = best.min(dist[dn].saturating_add(2));
                if x > 0 {
                    best = best.min(dist[dn - 1].saturating_add(3));
                }
                if x + 1 < w {
                    best = best.min(dist[dn + 1].saturating_add(3));
                }
            }
            dist[i] = best;
        }
    }
}

fn reference_amplitude(obs: &[f32], clear: &[bool]) -> f32 {
    let mut vals = Vec::new();
    let step = (obs.len() / 4096).max(1);
    for i in (0..obs.len()).step_by(step) {
        if clear[i] && obs[i].is_finite() && obs[i].abs() > 1.0 {
            vals.push(obs[i].abs());
        }
    }
    if vals.len() < 8 {
        return 0.0;
    }
    let idx = (vals.len() * 9) / 10;
    let idx = idx.min(vals.len() - 1);
    let (_, &mut amp, _) = vals.select_nth_unstable_by(idx, f32::total_cmp);
    amp
}

fn subsample_even(items: Vec<EdgeEvidence>, limit: usize) -> Vec<EdgeEvidence> {
    if items.len() <= limit || limit == 0 {
        return items;
    }
    (0..limit)
        .map(|k| items[(k * items.len()) / limit])
        .collect()
}

fn build_bar_interior_refs(
    p: &[f32],
    q: &[f32],
    white: &[f32],
    black: &[f32],
    w: usize,
    h: usize,
) -> (Vec<f32>, Vec<f32>, Vec<bool>) {
    let n = w * h;
    let mut ref_p = vec![0.0_f32; n];
    let mut ref_q = vec![0.0_f32; n];
    let mut mask = vec![false; n];
    for y in 2..h.saturating_sub(2) {
        for x in 2..w.saturating_sub(2) {
            let i = y * w + x;
            let contrast = white[i] - black[i];
            if contrast < 12.0 {
                continue;
            }
            let diff = p[i] - q[i];
            if diff.abs() < 0.65 * contrast {
                continue;
            }
            let sign = diff > 0.0;
            let interior = [i - 2, i + 2, i - 2 * w, i + 2 * w].into_iter().all(|j| {
                let d = p[j] - q[j];
                (d > 0.0) == sign && d.abs() >= 0.55 * (white[j] - black[j]).max(12.0)
            });
            if !interior {
                continue;
            }
            mask[i] = true;
            if sign {
                ref_p[i] = white[i];
                ref_q[i] = black[i];
            } else {
                ref_p[i] = black[i];
                ref_q[i] = white[i];
            }
        }
    }
    (ref_p, ref_q, mask)
}

fn masked_lk_tile(
    reference: &[f32],
    target: &[f32],
    mask: &[bool],
    (w, h): (u32, u32),
    (nx, ny): (f64, f64),
    radius: i32,
    stride: usize,
) -> Option<NodeObservation> {
    let wu = w as usize;
    let x0 = (nx.round() as i32 - radius).max(3) as usize;
    let x1 = (nx.round() as i32 + radius).min(w as i32 - 4) as usize;
    let y0 = (ny.round() as i32 - radius).max(3) as usize;
    let y1 = (ny.round() as i32 + radius).min(h as i32 - 4) as usize;
    if x1 <= x0 + 6 || y1 <= y0 + 6 {
        return None;
    }
    let stride_sq = f64::from((stride * stride) as u32);
    let min_lam = 25.0 / stride_sq;
    let min_used = 24 / (stride * stride).max(1);
    let (mut dx, mut dy) = (0.0_f64, 0.0_f64);
    for _ in 0..4 {
        let (mut a00, mut a01, mut a11, mut b0, mut b1) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut used = 0usize;
        for y in (y0..=y1).step_by(stride) {
            for x in (x0..=x1).step_by(stride) {
                let i = y * wu + x;
                if !(mask[i] && mask[i - 1] && mask[i + 1] && mask[i - wu] && mask[i + wu]) {
                    continue;
                }
                let gx = 0.5 * f64::from(reference[i + 1] - reference[i - 1]);
                let gy = 0.5 * f64::from(reference[i + wu] - reference[i - wu]);
                let Some(tv) =
                    sample_f32_bilinear(target, w, h, x as f64 + 0.5 + dx, y as f64 + 0.5 + dy)
                else {
                    continue;
                };
                let dt = tv - f64::from(reference[i]);
                a00 += gx * gx;
                a01 += gx * gy;
                a11 += gy * gy;
                b0 += gx * dt;
                b1 += gy * dt;
                used += 1;
            }
        }
        if used < min_used {
            return None;
        }
        let trace = a00 + a11;
        let det = a00 * a11 - a01 * a01;
        let disc = ((a00 - a11) * (a00 - a11) + 4.0 * a01 * a01).sqrt();
        let lam_min = 0.5 * (trace - disc);
        let lam_max = 0.5 * (trace + disc);
        if lam_min < min_lam || det <= 1e-6 || lam_max / lam_min.max(1e-9) > 25.0 {
            return None;
        }
        let sx = -(a11 * b0 - a01 * b1) / det;
        let sy = -(-a01 * b0 + a00 * b1) / det;
        if !sx.is_finite() || !sy.is_finite() {
            return None;
        }
        dx += sx;
        dy += sy;
        if dx.hypot(dy) > MAX_LOCAL_SHIFT_PX {
            return None;
        }
        if sx.hypot(sy) < 1e-3 {
            break;
        }
    }
    Some(NodeObservation {
        x: nx,
        y: ny,
        dx,
        dy,
        weight: 1.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graycode::softread::periodic_wave;
    use crate::shift::steady::{fit_and_validate_pair, should_split_pair, MIN_JUMP_CLEARANCE_PX};

    #[test]
    fn jump_clearance_mask_protects_depth_step_by_8px() {
        let (w, h) = (96u32, 48u32);
        let mut proj = vec![[0.0_f32; 2]; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let px = if x < 48 {
                    x as f32 + 0.5
                } else {
                    x as f32 + 40.5
                };
                proj[(y * w + x) as usize] = [px, y as f32 + 0.5];
            }
        }
        let mask = jump_clearance_mask(&proj, w, h, MIN_JUMP_CLEARANCE_PX);
        assert!(mask[(24 * w + 10) as usize]);
        assert!(mask[(24 * w + 85) as usize]);
        assert!(mask[(24 * w + 39) as usize]);
        assert!(mask[(24 * w + 56) as usize]);
        for x in 40..=55 {
            assert!(
                !mask[(24 * w + x) as usize],
                "pixel x={x} should stay masked near depth step"
            );
        }
    }

    #[test]
    fn evidence_a_recovers_slide_on_textureless_wall_and_decorrelates_edges() {
        let (w, h) = (256u32, 96u32);
        let (wf, hf) = (f64::from(w), f64::from(h));
        let proj: Vec<[f32; 2]> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| [x as f32 + 0.5, y as f32 + 0.5])
            .collect();
        let clear = jump_clearance_mask(&proj, w, h, MIN_JUMP_CLEARANCE_PX);
        let slide = |x: f64, y: f64| {
            0.45 * (std::f64::consts::PI * x / wf).sin()
                * (0.6 + 0.4 * (std::f64::consts::PI * y / hf).sin())
        };
        let mut p = vec![0.0_f32; (w * h) as usize];
        let mut q = vec![0.0_f32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let m = periodic_wave(fx - slide(fx, fy), 4, 1.5, 1.0);
                let i = (y * w + x) as usize;
                p[i] = (80.0 + 60.0 * m) as f32;
                q[i] = (80.0 - 60.0 * m) as f32;
            }
        }
        let pair = StripePairRef {
            p: &p,
            q: &q,
            axis: 0,
            bit: 4,
            axis_size: w,
            balance_fold: None,
            min_diff: 6.0,
            max_gap_px: 2.5,
        };
        let ev_a = evidence_a_from_pair(&pair, &proj, &clear, w, h);
        assert!(ev_a.len() >= 100, "got only {} edges", ev_a.len());
        let outcome = fit_and_validate_pair(w, h, &ev_a, &[]);
        assert!(outcome.applied(), "{outcome:?}");
        let corr_before = edge_residual_correlation(&ev_a, &SlideField::identity(w, h, 64.0));
        let noisy_edges: Vec<EdgeEvidence> = ev_a
            .iter()
            .enumerate()
            .map(|(k, e)| {
                let jitter = ((k as u64)
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1)
                    >> 33) as f64
                    / f64::from(u32::MAX);
                EdgeEvidence {
                    gap_px: e.gap_px + (jitter - 0.5) * 0.08,
                    ..*e
                }
            })
            .collect();
        let corr_after = edge_residual_correlation(&noisy_edges, outcome.field());
        assert!(
            corr_before > 0.5,
            "expected correlated slide, got {corr_before:.3}"
        );
        assert!(
            corr_after < 0.2,
            "residual correlation still {corr_after:.3}"
        );
        let mut sq = 0.0;
        let mut n = 0usize;
        for y in (16..h - 16).step_by(8) {
            for x in (16..w - 16).step_by(8) {
                let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let err = outcome.field().at(fx, fy).x - slide(fx, fy);
                sq += err * err;
                n += 1;
            }
        }
        let rms = (sq / n as f64).sqrt();
        assert!(rms < 0.15, "remaining slide RMS too large: {rms:.4}");
    }

    #[test]
    fn evidence_b_split_pair_detects_mid_pair_motion_and_ignores_steady_pair() {
        let (w, h) = (256u32, 128u32);
        let tex = |x: f64, y: f64| -> f32 {
            (115.0 + 45.0 * (x * 0.16).sin() * (y * 0.13).cos() + 30.0 * ((x - y) * 0.11).cos())
                as f32
        };
        let mut white = vec![0.0_f32; (w * h) as usize];
        let mut black = vec![0.0_f32; (w * h) as usize];
        let mut p_same = vec![0.0_f32; (w * h) as usize];
        let mut q_same = vec![0.0_f32; (w * h) as usize];
        let mut q_moved = vec![0.0_f32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let i = (y * w + x) as usize;
                let on = ((x / 32) % 2) == 0;
                white[i] = tex(fx, fy);
                black[i] = 20.0 + 0.18 * (tex(fx, fy) - 115.0);
                let (sp, sq) = (tex(fx - 0.1, fy), tex(fx - 0.1, fy));
                let sqm = tex(fx - 0.65, fy);
                p_same[i] = if on { sp } else { 20.0 + 0.18 * (sp - 115.0) };
                q_same[i] = if on { 20.0 + 0.18 * (sq - 115.0) } else { sq };
                q_moved[i] = if on { 20.0 + 0.18 * (sqm - 115.0) } else { sqm };
            }
        }
        let (ep0, eq0) = evidence_b_split_pair(&p_same, &q_same, &white, &black, w, h, 64.0);
        assert!(!ep0.is_empty() && !eq0.is_empty());
        assert!(!should_split_pair(&ep0, &eq0));
        let (ep1, eq1) = evidence_b_split_pair(&p_same, &q_moved, &white, &black, w, h, 64.0);
        assert!(should_split_pair(&ep1, &eq1));
    }
}
