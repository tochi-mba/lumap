//! How far the camera has moved since a scan: fast translation search and robust ECC
//! homography alignment.

use crate::Gray;
use lumap_core::geom::{Homography, Mat3, Vec2};

const COARSE: u32 = 240;
/// The least normalised correlation that counts as a translation match.
pub const SURE: f64 = 0.35;
/// Default minimum ECC correlation score to accept a camera homography.
pub const ECC_SURE: f64 = 0.40;

/// The camera's shift since the scan: what was at `(x, y)` in the scan's photo is at
/// `(x + dx, y + dy)` in the photo now, in camera pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shift {
    /// Across.
    pub dx: f64,
    /// Down.
    pub dy: f64,
    /// How well the pictures match at that shift, -1 to 1.
    pub score: f64,
}

impl Shift {
    /// How far, in camera pixels.
    pub fn distance(&self) -> f64 {
        self.dx.hypot(self.dy)
    }

    /// True when the pictures matched well enough to believe it.
    pub fn sure(&self) -> bool {
        self.score >= SURE
    }
}

/// Settings controlling [`ecc_homography`] and [`ecc_homography_masked`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EccSettings {
    /// Maximum translation search radius in camera pixels for coarse seeding.
    pub reach: u32,
    /// Maximum Gauss-Newton iterations per pyramid level.
    pub max_iters: usize,
    /// Minimum correlation score (`-1..=1`) required to accept the homography.
    pub min_score: f64,
    /// Whether to apply robust IRLS outlier downweighting (handles a person in frame).
    pub robust: bool,
    /// Minimum high-pass RMS texture energy required in the scan template.
    pub min_signal: f64,
}

impl Default for EccSettings {
    fn default() -> Self {
        Self {
            reach: 80,
            max_iters: 18,
            min_score: ECC_SURE,
            robust: true,
            min_signal: 1.0,
        }
    }
}

/// Result of ECC homography registration from `scan` camera coordinates to `now`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EccResult {
    /// Projective transform mapping scan camera pixels to current camera pixels.
    pub homography: Homography,
    /// Final ECC correlation score in `-1..=1`.
    pub score: f64,
    /// Baseline correlation score at the identity transform.
    pub initial_score: f64,
    /// Maximum displacement of the four image corners, in camera pixels.
    pub max_corner_shift: f64,
    /// Displacement of the image centre, in camera pixels.
    pub center_shift: f64,
    /// Fraction of active pixels consistent with the fitted homography.
    pub inlier_fraction: f64,
}

impl EccResult {
    /// True when the correlation score is strong enough to trust.
    pub fn sure(&self) -> bool {
        self.score >= ECC_SURE
    }

    /// True when any image corner moved by at least `min_px` camera pixels.
    pub fn moved(&self, min_px: f64) -> bool {
        self.max_corner_shift >= min_px
    }
}

/// The shift of `now` from `scan`, searched up to `reach` camera pixels either way.
pub fn estimate(scan: &Gray, now: &Gray, reach: u32) -> Option<Shift> {
    if scan.width != now.width
        || scan.height != now.height
        || scan.width < 8
        || scan.height < 8
        || !scan.is_consistent()
        || !now.is_consistent()
    {
        return None;
    }
    let factor = (scan.width.max(scan.height) / COARSE).max(1);
    let (a, w, h) = edges(&shrink(scan, factor));
    let (b, _, _) = edges(&shrink(now, factor));
    let r = i64::from(reach.div_ceil(factor)).min(i64::from(w.min(h)) / 3);
    let coarse_stride = if w.max(h) > 160 { 2 } else { 1 };
    let mut best: Option<(f64, i64, i64)> = None;
    for dy in -r..=r {
        for dx in -r..=r {
            if let Some(s) = ncc(&a, &b, w, h, dx, dy, coarse_stride) {
                if best.is_none_or(|(bs, ..)| s > bs) {
                    best = Some((s, dx, dy));
                }
            }
        }
    }
    let (_, cx, cy) = best?;
    if factor == 1 {
        return refine(&a, &b, (w, h), (cx, cy), 0, 1);
    }
    let (a, w, h) = edges(&shrink(scan, 1));
    let (b, _, _) = edges(&shrink(now, 1));
    let f = i64::from(factor);
    refine(&a, &b, (w, h), (cx * f, cy * f), f + 1, 2)
}

/// Warps `src` by `h` (`what was at p in src lands at h.map(p) in the output`).
pub fn warp_gray(src: &Gray, h: &Homography) -> Gray {
    if src.width == 0 || src.height == 0 || !src.is_consistent() {
        return src.clone();
    }
    Gray::from_fn(src.width, src.height, |x, y| {
        let dst_p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        match h.unmap(dst_p) {
            Some(p)
                if p.is_finite()
                    && p.x >= 0.0
                    && p.y >= 0.0
                    && p.x < f64::from(src.width)
                    && p.y < f64::from(src.height) =>
            {
                src.sample(p.x, p.y).round().clamp(0.0, 255.0) as u8
            }
            _ => 0,
        }
    })
}

/// Registers `scan` onto `now` using multi-scale robust ECC homography optimization.
pub fn ecc_homography(scan: &Gray, now: &Gray, settings: &EccSettings) -> Option<EccResult> {
    ecc_homography_masked(scan, now, None, settings)
}

/// Masked variant of [`ecc_homography`] where `mask` marks valid pixels in `scan`.
pub fn ecc_homography_masked(
    scan: &Gray,
    now: &Gray,
    mask: Option<&[bool]>,
    settings: &EccSettings,
) -> Option<EccResult> {
    let (w, h) = (scan.width, scan.height);
    if w != now.width
        || h != now.height
        || w < 16
        || h < 16
        || !scan.is_consistent()
        || !now.is_consistent()
        || mask.is_some_and(|m| m.len() != (w * h) as usize)
    {
        return None;
    }
    let t_full: Vec<f32> = scan.data.iter().map(|&v| f32::from(v)).collect();
    let i_full: Vec<f32> = now.data.iter().map(|&v| f32::from(v)).collect();
    let pyramid = build_pyramid(&t_full, &i_full, mask, w, h);
    let top = pyramid.last()?;
    let (hp_t_top, hp_i_top) = (
        high_pass(&top.0, top.3, top.4),
        high_pass(&top.1, top.3, top.4),
    );
    if signal_rms(&hp_t_top, top.2.as_deref()) < settings.min_signal * 0.6
        && signal_rms(&high_pass(&t_full, w, h), mask) < settings.min_signal
    {
        return None;
    }
    let mut h_norm = seed_homography(
        scan,
        now,
        mask,
        &hp_t_top,
        &hp_i_top,
        (top.3, top.4),
        settings,
    );
    for (t_lvl, i_lvl, m_lvl, lw, lh) in pyramid.iter().rev() {
        let (hp_t, hp_i) = (high_pass(t_lvl, *lw, *lh), high_pass(i_lvl, *lw, *lh));
        if signal_rms(&hp_t, m_lvl.as_deref()) < settings.min_signal * 0.5
            || signal_rms(&hp_i, None) < settings.min_signal * 0.25
        {
            continue;
        }
        let stride = if (*lw).max(*lh) > 260 { 2 } else { 1 };
        h_norm = optimize_ecc_level(
            &hp_t,
            &hp_i,
            m_lvl.as_deref(),
            (*lw, *lh),
            h_norm,
            settings,
            stride,
        );
    }
    finalize_ecc(&t_full, &i_full, mask, (w, h), h_norm, settings)
}

fn seed_homography(
    scan: &Gray,
    now: &Gray,
    mask_full: Option<&[bool]>,
    hp_t: &[f32],
    hp_i: &[f32],
    size: (u32, u32),
    settings: &EccSettings,
) -> Mat3 {
    let mut best_h = Mat3::IDENTITY;
    let best_rho = eval_ecc_stats(hp_t, hp_i, None, size, &best_h, false).map_or(-1.0, |r| r.0);
    if best_rho >= 0.78 && mask_full.is_none() {
        return best_h;
    }
    let seeded = if let Some(m) = mask_full {
        Gray::from_fn(scan.width, scan.height, |x, y| {
            if m[y as usize * scan.width as usize + x as usize] {
                scan.get(x, y)
            } else {
                0
            }
        })
    } else {
        scan.clone()
    };
    if let Some(s) = estimate(&seeded, now, settings.reach).filter(|s| s.score >= 0.12) {
        let sc = f64::from(scan.width.max(scan.height)) * 0.5;
        let cand = Mat3([1.0, 0.0, s.dx / sc, 0.0, 1.0, s.dy / sc, 0.0, 0.0, 1.0]);
        if eval_ecc_stats(hp_t, hp_i, None, size, &cand, false).is_some_and(|r| r.0 > best_rho) {
            best_h = cand;
        }
    }
    best_h
}

fn finalize_ecc(
    t_full: &[f32],
    i_full: &[f32],
    m_full: Option<&[bool]>,
    (w, h): (u32, u32),
    h_norm: Mat3,
    settings: &EccSettings,
) -> Option<EccResult> {
    let (hp_t, hp_i) = (high_pass(t_full, w, h), high_pass(i_full, w, h));
    if signal_rms(&hp_t, m_full) < settings.min_signal
        || signal_rms(&hp_i, None) < settings.min_signal * 0.35
    {
        return None;
    }
    let initial_score = eval_ecc_stats(&hp_t, &hp_i, m_full, (w, h), &Mat3::IDENTITY, false)?.0;
    let (score, inlier_fraction) = eval_ecc_stats(&hp_t, &hp_i, m_full, (w, h), &h_norm, true)?;
    let h_px = norm_to_px_homography(&h_norm, w, h)?;
    let id_res = || EccResult {
        homography: Homography::identity(),
        score: initial_score,
        initial_score,
        max_corner_shift: 0.0,
        center_shift: 0.0,
        inlier_fraction: 1.0,
    };
    if !is_sane_homography(&h_px, w, h, settings.reach) || score < settings.min_score {
        return (initial_score >= settings.min_score).then(id_res);
    }
    if score <= initial_score + 1e-5 && initial_score >= settings.min_score {
        return Some(id_res());
    }
    let (max_corner_shift, center_shift) = measure_shifts(&h_px, w, h);
    Some(EccResult {
        homography: h_px,
        score,
        initial_score,
        max_corner_shift,
        center_shift,
        inlier_fraction,
    })
}

type PyramidLevel = (Vec<f32>, Vec<f32>, Option<Vec<bool>>, u32, u32);

fn build_pyramid(t: &[f32], i: &[f32], m: Option<&[bool]>, w: u32, h: u32) -> Vec<PyramidLevel> {
    let mut levels = vec![(t.to_vec(), i.to_vec(), m.map(<[bool]>::to_vec), w, h)];
    while levels.len() < 3 {
        let Some((lt, li, lm, lw, lh)) = levels.last() else {
            break;
        };
        if (*lw).max(*lh) <= 160 || *lw < 32 || *lh < 32 {
            break;
        }
        let (nw, nh, wu) = (*lw / 2, *lh / 2, *lw as usize);
        let mut nt = Vec::with_capacity((nw * nh) as usize);
        let mut ni = Vec::with_capacity((nw * nh) as usize);
        let mut nm = lm.as_ref().map(|_| Vec::with_capacity((nw * nh) as usize));
        for y in 0..nh as usize {
            for x in 0..nw as usize {
                let idx = [
                    (2 * y) * wu + 2 * x,
                    (2 * y) * wu + 2 * x + 1,
                    (2 * y + 1) * wu + 2 * x,
                    (2 * y + 1) * wu + 2 * x + 1,
                ];
                nt.push(0.25 * idx.iter().map(|&k| lt[k]).sum::<f32>());
                ni.push(0.25 * idx.iter().map(|&k| li[k]).sum::<f32>());
                if let (Some(src_m), Some(dst_m)) = (lm.as_ref(), nm.as_mut()) {
                    dst_m.push(idx.iter().filter(|&&k| src_m[k]).count() >= 3);
                }
            }
        }
        levels.push((nt, ni, nm, nw, nh));
    }
    levels
}

pub(crate) fn high_pass(src: &[f32], w: u32, h: u32) -> Vec<f32> {
    let (r, wu, hu) = (
        (w.max(h) / 36).clamp(3, 12) as usize,
        w as usize,
        h as usize,
    );
    let (mut horiz, mut pre) = (vec![0.0f32; wu * hu], vec![0.0f64; wu.max(hu) + 1]);
    for y in 0..hu {
        for x in 0..wu {
            pre[x + 1] = pre[x] + f64::from(src[y * wu + x]);
        }
        for x in 0..wu {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(wu));
            horiz[y * wu + x] = ((pre[x1] - pre[x0]) / (x1 - x0) as f64) as f32;
        }
    }
    let mut hp = vec![0.0f32; wu * hu];
    for x in 0..wu {
        for y in 0..hu {
            pre[y + 1] = pre[y] + f64::from(horiz[y * wu + x]);
        }
        for y in 0..hu {
            let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(hu));
            hp[y * wu + x] = src[y * wu + x] - ((pre[y1] - pre[y0]) / (y1 - y0) as f64) as f32;
        }
    }
    if wu < 3 || hu < 3 {
        return hp;
    }
    let mut tmp = hp.clone();
    for y in 0..hu {
        for x in 1..wu - 1 {
            tmp[y * wu + x] =
                0.25 * hp[y * wu + x - 1] + 0.5 * hp[y * wu + x] + 0.25 * hp[y * wu + x + 1];
        }
    }
    let mut out = tmp.clone();
    for y in 1..hu - 1 {
        for x in 0..wu {
            out[y * wu + x] =
                0.25 * tmp[(y - 1) * wu + x] + 0.5 * tmp[y * wu + x] + 0.25 * tmp[(y + 1) * wu + x];
        }
    }
    out
}

pub(crate) fn signal_rms(hp: &[f32], mask: Option<&[bool]>) -> f64 {
    let (mut sum_sq, mut count) = (0.0f64, 0usize);
    for (idx, &v) in hp.iter().enumerate() {
        if mask.is_none_or(|m| m[idx]) {
            sum_sq += f64::from(v) * f64::from(v);
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        (sum_sq / count as f64).sqrt()
    }
}

fn norm_to_px_homography(h_norm: &Mat3, w: u32, h: u32) -> Option<Homography> {
    let (s, cx, cy) = (
        f64::from(w.max(h)) * 0.5,
        f64::from(w) * 0.5,
        f64::from(h) * 0.5,
    );
    let to_norm = Mat3([1.0 / s, 0.0, -cx / s, 0.0, 1.0 / s, -cy / s, 0.0, 0.0, 1.0]);
    let to_px = Mat3([s, 0.0, cx, 0.0, s, cy, 0.0, 0.0, 1.0]);
    Homography::from_matrix(to_px.mul(h_norm).mul(&to_norm)).ok()
}

pub(crate) fn sample_f32_bilinear(img: &[f32], w: u32, h: u32, x: f64, y: f64) -> Option<f64> {
    let (fx, fy) = (x - 0.5, y - 0.5);
    if !fx.is_finite()
        || !fy.is_finite()
        || fx < 0.0
        || fy < 0.0
        || fx >= f64::from(w - 1)
        || fy >= f64::from(h - 1)
    {
        return None;
    }
    let (x0, y0, wu) = (fx.floor() as usize, fy.floor() as usize, w as usize);
    let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
    let top = f64::from(img[y0 * wu + x0]) * (1.0 - tx) + f64::from(img[y0 * wu + x0 + 1]) * tx;
    let bot = f64::from(img[(y0 + 1) * wu + x0]) * (1.0 - tx)
        + f64::from(img[(y0 + 1) * wu + x0 + 1]) * tx;
    Some(top * (1.0 - ty) + bot * ty)
}

struct EccSample {
    t: f64,
    w_img: f64,
    jac: [f64; 8],
}

fn collect_ecc_samples(
    hp_t: &[f32],
    hp_i: &[f32],
    mask: Option<&[bool]>,
    (w, h): (u32, u32),
    h_norm: &Mat3,
    stride: usize,
    samples: &mut Vec<EccSample>,
) -> bool {
    samples.clear();
    let (wu, scale, cx, cy) = (
        w as usize,
        f64::from(w.max(h)) * 0.5,
        f64::from(w) * 0.5,
        f64::from(h) * 0.5,
    );
    let mut active = 0usize;
    for y in (1..h.saturating_sub(1)).step_by(stride) {
        for x in (1..w.saturating_sub(1)).step_by(stride) {
            let idx = y as usize * wu + x as usize;
            if mask.is_some_and(|m| !m[idx]) {
                continue;
            }
            active += 1;
            let (u, v) = (
                (f64::from(x) + 0.5 - cx) / scale,
                (f64::from(y) + 0.5 - cy) / scale,
            );
            let Some(uv_now) = h_norm.apply(Vec2::new(u, v)) else {
                continue;
            };
            let Some(w_img) =
                sample_f32_bilinear(hp_i, w, h, uv_now.x * scale + cx, uv_now.y * scale + cy)
            else {
                continue;
            };
            let (gx, gy) = (
                0.5 * f64::from(hp_t[idx + 1] - hp_t[idx - 1]) * scale,
                0.5 * f64::from(hp_t[idx + wu] - hp_t[idx - wu]) * scale,
            );
            let ug_vg = gx * u + gy * v;
            samples.push(EccSample {
                t: f64::from(hp_t[idx]),
                w_img,
                jac: [
                    gx * u,
                    gx * v,
                    gx,
                    gy * u,
                    gy * v,
                    gy,
                    -u * ug_vg,
                    -v * ug_vg,
                ],
            });
        }
    }
    samples.len() >= 16 && samples.len() * 5 >= active * 2
}

fn eval_ecc_stats(
    hp_t: &[f32],
    hp_i: &[f32],
    mask: Option<&[bool]>,
    (w, h): (u32, u32),
    h_norm: &Mat3,
    need_inliers: bool,
) -> Option<(f64, f64)> {
    let (wu, scale, cx, cy) = (
        w as usize,
        f64::from(w.max(h)) * 0.5,
        f64::from(w) * 0.5,
        f64::from(h) * 0.5,
    );
    let stride = if w.max(h) > 260 { 2 } else { 1 };
    let (mut n, mut st, mut sw, mut stt, mut sww, mut stw) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut vals = if need_inliers {
        Vec::with_capacity((wu * h as usize) / (stride * stride).max(1))
    } else {
        Vec::new()
    };
    for y in (1..h.saturating_sub(1)).step_by(stride) {
        for x in (1..w.saturating_sub(1)).step_by(stride) {
            let idx = y as usize * wu + x as usize;
            if mask.is_some_and(|m| !m[idx]) {
                continue;
            }
            let (u, v) = (
                (f64::from(x) + 0.5 - cx) / scale,
                (f64::from(y) + 0.5 - cy) / scale,
            );
            if let Some(wv) = h_norm
                .apply(Vec2::new(u, v))
                .and_then(|q| sample_f32_bilinear(hp_i, w, h, q.x * scale + cx, q.y * scale + cy))
            {
                let tv = f64::from(hp_t[idx]);
                n += 1.0;
                st += tv;
                sw += wv;
                stt += tv * tv;
                sww += wv * wv;
                stw += tv * wv;
                if need_inliers {
                    vals.push((tv, wv));
                }
            }
        }
    }
    if n < 16.0 {
        return None;
    }
    let (tt, ww) = (stt - st * st / n, sww - sw * sw / n);
    if tt <= 1e-9 || ww <= 1e-9 {
        return None;
    }
    let rho = (stw - st * sw / n) / (tt * ww).sqrt();
    if !need_inliers {
        return Some((rho, 1.0));
    }
    let (mt, mw, inv_nt, inv_nw, sn) = (st / n, sw / n, 1.0 / tt.sqrt(), 1.0 / ww.sqrt(), n.sqrt());
    let inliers = vals
        .iter()
        .filter(|&&(t, wv)| (((wv - mw) * inv_nw - (t - mt) * inv_nt).abs() * sn) <= 2.5)
        .count();
    Some((rho, inliers as f64 / n))
}

fn weighted_moments(
    samples: &[EccSample],
    weights: &[f64],
) -> Option<(f64, f64, f64, f64, f64, f64, [f64; 8])> {
    let w_sum: f64 = weights.iter().sum();
    if w_sum <= 1e-9 {
        return None;
    }
    let (mut mt, mut mw, mut mj) = (0.0, 0.0, [0.0; 8]);
    for (s, &wt) in samples.iter().zip(weights) {
        mt += wt * s.t;
        mw += wt * s.w_img;
        for (m, &j) in mj.iter_mut().zip(&s.jac) {
            *m += wt * j;
        }
    }
    mt /= w_sum;
    mw /= w_sum;
    for v in &mut mj {
        *v /= w_sum;
    }
    let (mut tt, mut ww, mut tw) = (0.0, 0.0, 0.0);
    for (s, &wt) in samples.iter().zip(weights) {
        let (dt, dw) = (s.t - mt, s.w_img - mw);
        tt += wt * dt * dt;
        ww += wt * dw * dw;
        tw += wt * dt * dw;
    }
    (tt > 1e-9 && ww > 1e-9).then_some((w_sum, mt, mw, tt, ww, tw, mj))
}

fn ecc_step(samples: &[EccSample], weights: &[f64], damping: f64) -> Option<([f64; 8], f64)> {
    let (_, mt, mw, tt, ww, tw, mj) = weighted_moments(samples, weights)?;
    let (inv_nt, inv_nw) = (1.0 / tt.sqrt(), 1.0 / ww.sqrt());
    let rho = tw * inv_nt * inv_nw;
    let (mut hess, mut gt, mut gw) = ([[0.0; 8]; 8], [0.0; 8], [0.0; 8]);
    for (s, &wt) in samples.iter().zip(weights) {
        let (th, wh) = ((s.t - mt) * inv_nt, (s.w_img - mw) * inv_nw);
        let mut g = [0.0; 8];
        for k in 0..8 {
            g[k] = (s.jac[k] - mj[k]) * inv_nt;
            gt[k] += wt * g[k] * th;
            gw[k] += wt * g[k] * wh;
        }
        for r in 0..8 {
            let wr = wt * g[r];
            for c in r..8 {
                hess[r][c] += wr * g[c];
            }
        }
    }
    for r in 0..8 {
        let (upper, lower) = hess.split_at_mut(r);
        for (c, row_c) in upper.iter().enumerate() {
            lower[0][c] = row_c[r];
        }
        hess[r][r] += damping * hess[r][r].max(1e-6);
    }
    let inv_h_gt = solve_8x8(hess, gt)?;
    let dot = |a: &[f64; 8], b: &[f64; 8]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let (num, den) = (1.0 - dot(&gt, &inv_h_gt), rho - dot(&gw, &inv_h_gt));
    let lam = if den > 1e-5 && num > 0.0 {
        (num / den).clamp(0.5, 4.0)
    } else {
        (1.0 / rho.max(0.25)).clamp(0.5, 4.0)
    };
    let mut rhs = [0.0; 8];
    for k in 0..8 {
        rhs[k] = lam * gw[k] - gt[k];
    }
    solve_8x8(hess, rhs).map(|dp| (dp, rho))
}

fn optimize_ecc_level(
    hp_t: &[f32],
    hp_i: &[f32],
    mask: Option<&[bool]>,
    (w, h): (u32, u32),
    mut h_norm: Mat3,
    settings: &EccSettings,
    stride: usize,
) -> Mat3 {
    let (mut lambda, mut samples, mut weights) = (1e-3, Vec::new(), Vec::new());
    for iter in 0..settings.max_iters {
        if !collect_ecc_samples(hp_t, hp_i, mask, (w, h), &h_norm, stride, &mut samples) {
            break;
        }
        weights.resize(samples.len(), 1.0);
        if settings.robust && iter >= 4 && samples.len() >= 32 {
            if let Some((w_sum, mt, mw, tt, ww, _, _)) = weighted_moments(&samples, &weights) {
                let (inv_nt, inv_nw, scale) = (1.0 / tt.sqrt(), 1.0 / ww.sqrt(), w_sum.sqrt());
                for (s, wt) in samples.iter().zip(weights.iter_mut()) {
                    let err = ((s.w_img - mw) * inv_nw - (s.t - mt) * inv_nt).abs() * scale;
                    *wt = if err <= 2.0 {
                        1.0
                    } else {
                        (2.0 / err).powi(2).max(0.02)
                    };
                }
            }
        }
        let Some((dp, rho)) = ecc_step(&samples, &weights, lambda) else {
            lambda *= 4.0;
            if lambda > 1e4 {
                break;
            }
            continue;
        };
        if dp.iter().fold(0.0_f64, |m, v| m.max(v.abs())) < 1e-4 {
            break;
        }
        let m_inc = Mat3([
            1.0 + dp[0],
            dp[1],
            dp[2],
            dp[3],
            1.0 + dp[4],
            dp[5],
            dp[6],
            dp[7],
            1.0,
        ]);
        let Some(m_inv) = m_inc.inverse() else {
            lambda *= 4.0;
            continue;
        };
        let cand = h_norm.mul(&m_inv).normalised();
        if eval_ecc_stats(hp_t, hp_i, mask, (w, h), &cand, false).is_some_and(|r| r.0 + 1e-6 >= rho)
        {
            h_norm = cand;
            lambda = (lambda * 0.5).max(1e-6);
        } else {
            lambda *= 4.0;
            if lambda > 1e4 {
                break;
            }
        }
    }
    h_norm
}

fn solve_8x8(mut a: [[f64; 8]; 8], mut b: [f64; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let (mut pivot, mut max_v) = (col, a[col][col].abs());
        for (row, r_vals) in a.iter().enumerate().skip(col + 1) {
            if r_vals[col].abs() > max_v {
                (max_v, pivot) = (r_vals[col].abs(), row);
            }
        }
        if !max_v.is_finite() || max_v < 1e-12 {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let inv = 1.0 / a[col][col];
        let (head, tail) = a.split_at_mut(col + 1);
        let pivot_row = &head[col];
        for (r, dst) in tail.iter_mut().enumerate() {
            let factor = dst[col] * inv;
            if factor.abs() >= 1e-18 {
                for (d, &p) in dst[col..].iter_mut().zip(&pivot_row[col..]) {
                    *d -= factor * p;
                }
                b[col + 1 + r] -= factor * b[col];
            }
        }
    }
    let mut x = [0.0; 8];
    for row in (0..8).rev() {
        let mut sum = b[row];
        for c in (row + 1)..8 {
            sum -= a[row][c] * x[c];
        }
        x[row] = sum / a[row][row];
        if !x[row].is_finite() {
            return None;
        }
    }
    Some(x)
}

pub(crate) fn image_corners(w: u32, h: u32) -> [Vec2; 4] {
    [
        Vec2::ZERO,
        Vec2::new(f64::from(w), 0.0),
        Vec2::new(f64::from(w), f64::from(h)),
        Vec2::new(0.0, f64::from(h)),
    ]
}

pub(crate) fn is_sane_homography(h: &Homography, w: u32, h_img: u32, reach: u32) -> bool {
    let corners = image_corners(w, h_img);
    let Some(mapped) = corners
        .iter()
        .map(|&p| h.map(p))
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    let max_move = f64::from(reach) * 1.75 + 48.0;
    if mapped.iter().any(|p| !p.is_finite())
        || corners
            .iter()
            .zip(&mapped)
            .any(|(a, b)| a.distance(*b) > max_move)
    {
        return false;
    }
    if (0..4).any(|i| {
        (mapped[(i + 1) % 4] - mapped[i]).cross(mapped[(i + 2) % 4] - mapped[(i + 1) % 4]) <= 0.0
    }) {
        return false;
    }
    let area: f64 = (0..4).map(|i| mapped[i].cross(mapped[(i + 1) % 4])).sum();
    (0.35..=2.8).contains(&((area.abs() * 0.5) / (f64::from(w) * f64::from(h_img)).max(1.0)))
}

pub(crate) fn measure_shifts(h: &Homography, w: u32, h_img: u32) -> (f64, f64) {
    let max_corner = image_corners(w, h_img)
        .iter()
        .filter_map(|&c| h.map(c).map(|m| c.distance(m)))
        .fold(0.0, f64::max);
    let center = Vec2::new(f64::from(w) * 0.5, f64::from(h_img) * 0.5);
    (
        max_corner,
        h.map(center).map_or(0.0, |m| center.distance(m)),
    )
}

fn refine(
    a: &[f32],
    b: &[f32],
    (w, h): (u32, u32),
    (cx, cy): (i64, i64),
    span: i64,
    stride: usize,
) -> Option<Shift> {
    let at = |dx: i64, dy: i64| ncc(a, b, w, h, dx, dy, stride);
    let mut best: Option<(f64, i64, i64)> = None;
    for dy in cy - span..=cy + span {
        for dx in cx - span..=cx + span {
            if let Some(s) = at(dx, dy).filter(|&s| best.is_none_or(|(bs, ..)| s > bs)) {
                best = Some((s, dx, dy));
            }
        }
    }
    let (score, x, y) = best?;
    let part = |minus: Option<f64>, plus: Option<f64>| match (minus, plus) {
        (Some(m), Some(p)) if m - 2.0 * score + p < -1e-9 => {
            (0.5 * (m - p) / (m - 2.0 * score + p)).clamp(-0.5, 0.5)
        }
        _ => 0.0,
    };
    Some(Shift {
        dx: x as f64 + part(at(x - 1, y), at(x + 1, y)),
        dy: y as f64 + part(at(x, y - 1), at(x, y + 1)),
        score,
    })
}

fn shrink(g: &Gray, factor: u32) -> (Vec<f32>, u32, u32) {
    let f = factor.max(1);
    if f == 1 {
        return (
            g.data.iter().map(|&v| f32::from(v)).collect(),
            g.width,
            g.height,
        );
    }
    let (w, h) = (g.width / f, g.height / f);
    let mut out = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            for j in 0..f {
                for i in 0..f {
                    sum += u32::from(g.get(x * f + i, y * f + j));
                }
            }
            out.push(sum as f32 / (f * f) as f32);
        }
    }
    (out, w, h)
}

fn edges((v, w, h): &(Vec<f32>, u32, u32)) -> (Vec<f32>, u32, u32) {
    let (w, h) = (*w as usize, *h as usize);
    let mut out = vec![0.0f32; w * h];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            out[y * w + x] = (v[y * w + x + 1] - v[y * w + x - 1])
                .hypot(v[(y + 1) * w + x] - v[(y - 1) * w + x]);
        }
    }
    (out, w as u32, h as u32)
}

fn ncc(a: &[f32], b: &[f32], w: u32, h: u32, dx: i64, dy: i64, stride: usize) -> Option<f64> {
    let (w, h) = (i64::from(w), i64::from(h));
    let (x0, x1, y0, y1) = ((-dx).max(0), (w - dx).min(w), (-dy).max(0), (h - dy).min(h));
    if (x1 - x0) * (y1 - y0) * 2 < w * h {
        return None;
    }
    let (mut n, mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
    for y in (y0..y1).step_by(stride) {
        let (ra, rb) = ((y * w) as usize, ((y + dy) * w) as usize);
        for x in (x0..x1).step_by(stride) {
            let (va, vb) = (
                f64::from(a[ra + x as usize]),
                f64::from(b[rb + (x + dx) as usize]),
            );
            n += 1.0;
            sa += va;
            sb += vb;
            saa += va * va;
            sbb += vb * vb;
            sab += va * vb;
        }
    }
    let (va, vb) = (saa - sa * sa / n, sbb - sb * sb / n);
    (va > 1e-6 * n && vb > 1e-6 * n).then(|| (sab - sa * sb / n) / (va * vb).sqrt())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn room(w: u32, h: u32, shift: (i64, i64), gain: f64, lift: f64) -> Gray {
        Gray::from_fn(w, h, |x, y| {
            let (x, y) = (i64::from(x) - shift.0, i64::from(y) - shift.1);
            let block = ((x.div_euclid(37) * 7 + y.div_euclid(29) * 13) % 5) as f64 * 30.0;
            let mut s = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u64;
            s ^= s >> 13;
            (lift + gain * (40.0 + block + (s % 23) as f64)).clamp(0.0, 255.0) as u8
        })
    }

    fn wall_sig(x: f64, y: f64) -> f64 {
        let mut v = 95.0 + 35.0 * (x * 0.045).sin() * (y * 0.055).cos();
        if (80.0..180.0).contains(&x) && (40.0..200.0).contains(&y) {
            v += 55.0;
        }
        if (210.0..300.0).contains(&x) && (70.0..105.0).contains(&y) {
            v -= 30.0;
        }
        v
    }

    #[test]
    fn a_nudged_camera_is_found_under_different_light() {
        let scan = room(640, 360, (0, 0), 1.0, 0.0);
        let s = estimate(&scan, &room(640, 360, (7, -4), 0.6, 20.0), 40).unwrap();
        assert!((s.dx - 7.0).abs() < 0.6 && (s.dy + 4.0).abs() < 0.6 && s.sure());
        assert!((s.distance() - 65f64.sqrt()).abs() < 0.8);
        let still = estimate(&scan, &scan, 40).unwrap();
        assert!(still.distance() < 0.5 && still.score > 0.99);
        let small = estimate(
            &room(120, 80, (0, 0), 1.0, 0.0),
            &room(120, 80, (3, 2), 1.0, 0.0),
            10,
        )
        .unwrap();
        assert!((small.dx - 3.0).abs() < 0.6 && (small.dy - 2.0).abs() < 0.6);
    }

    #[test]
    fn nothing_to_match_gives_no_answer() {
        let (blank, scan) = (
            Gray::from_fn(320, 180, |_, _| 90),
            room(320, 180, (0, 0), 1.0, 0.0),
        );
        assert_eq!(estimate(&scan, &blank, 20), None);
        assert_eq!(estimate(&scan, &Gray::new(160, 90), 20), None);
        assert_eq!(estimate(&Gray::new(4, 4), &Gray::new(4, 4), 2), None);
        let other = Gray::from_fn(320, 180, |x, y| ((x * 7 + y * 3) % 251) as u8);
        if let Some(s) = estimate(&scan, &other, 20) {
            assert!(!s.sure(), "{s:?}");
        }
    }

    #[test]
    fn ecc_recovers_homography_under_daylight_and_person_occlusion() {
        let (w, h) = (320u32, 220u32);
        let scan = Gray::from_fn(w, h, |x, y| {
            wall_sig(f64::from(x) + 0.5, f64::from(y) + 0.5).clamp(0.0, 255.0) as u8
        });
        let dst = [
            Vec2::new(10.0, -5.0),
            Vec2::new(333.8, -1.0),
            Vec2::new(332.0, 215.3),
            Vec2::new(7.0, 214.0),
        ];
        let truth = Homography::from_points(image_corners(w, h), dst).unwrap();
        let now = Gray::from_fn(w, h, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if fx > 220.0 && fy > 135.0 {
                return (35 + (x * 3 + y * 5) % 11) as u8;
            }
            let p = truth.unmap(Vec2::new(fx, fy)).unwrap();
            (0.75 * wall_sig(p.x, p.y) + 20.0 + 25.0 * (fx / 320.0) - 10.0 * (fy / 220.0))
                .clamp(0.0, 255.0) as u8
        });
        let res = ecc_homography(&scan, &now, &EccSettings::default()).unwrap();
        assert!(res.sure(), "{res:?}");
        for (x, y) in [(40.0, 40.0), (160.0, 110.0), (260.0, 60.0), (80.0, 180.0)] {
            let pt = Vec2::new(x, y);
            assert!(
                res.homography
                    .map(pt)
                    .unwrap()
                    .distance(truth.map(pt).unwrap())
                    < 0.75
            );
        }
    }

    #[test]
    fn ecc_leaves_unmoved_daylight_room_at_identity_and_rejects_blank() {
        let (w, h) = (320u32, 220u32);
        let scan = Gray::from_fn(w, h, |x, y| {
            wall_sig(f64::from(x) + 0.5, f64::from(y) + 0.5).clamp(0.0, 255.0) as u8
        });
        let daylight = Gray::from_fn(w, h, |x, y| {
            (0.65 * wall_sig(f64::from(x) + 0.5, f64::from(y) + 0.5)
                + 30.0
                + 35.0 * f64::from(x) / 320.0)
                .clamp(0.0, 255.0) as u8
        });
        let res = ecc_homography(&scan, &daylight, &EccSettings::default()).unwrap();
        assert!(!res.moved(1.0), "{res:?}");
        let blank = Gray::from_fn(w, h, |_, _| 120);
        assert_eq!(
            ecc_homography(&blank, &daylight, &EccSettings::default()),
            None
        );
        assert_eq!(ecc_homography(&scan, &blank, &EccSettings::default()), None);
        let unrelated = Gray::from_fn(w, h, |x, y| (((x * 13 + y * 29) % 200) + 20) as u8);
        assert_eq!(
            ecc_homography(&scan, &unrelated, &EccSettings::default()),
            None
        );
    }
}
