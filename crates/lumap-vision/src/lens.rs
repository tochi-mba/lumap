//! Radial lens distortion estimation from a projector structured-light scan of a room
//! (jointly with the two-view epipolar rule across all faces, checked by straight photo edges,
//! and falling back to a flat-wall homography fit on planar scenes).

use crate::correspondence::Correspondence;
use crate::homography::{
    self, canonicalize_rule, capped_epipolar_loss, fit_fundamental_on_mask,
    fit_fundamental_weighted, fit_relief_plane, line_residual_and_grad, next_rng, ReadingRelief,
    TwoViewRule,
};
use crate::Gray;
use lumap_core::geom::{Homography, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod plumb;
#[cfg(test)]
mod tests;

/// Two-term radial lens distortion model centered near the optical center of the camera frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensDistortion {
    /// Quadratic radial distortion coefficient (`< 0` barrel, `> 0` pincushion).
    pub k1: f64,
    /// Quartic radial distortion coefficient.
    pub k2: f64,
    /// Distortion centre X in camera pixels.
    pub cx: f64,
    /// Distortion centre Y in camera pixels.
    pub cy: f64,
    /// Radius normalisation scale in camera pixels (`max(cam_w, cam_h) * 0.5`).
    pub scale: f64,
}

impl LensDistortion {
    /// Zero-distortion identity model for a camera image of size `cam_w x cam_h`.
    #[must_use]
    pub fn identity(cam_w: u32, cam_h: u32) -> Self {
        let (w, h) = (f64::from(cam_w.max(1)), f64::from(cam_h.max(1)));
        let (cx, cy, scale) = (w * 0.5, h * 0.5, w.max(h) * 0.5);
        Self {
            k1: 0.0,
            k2: 0.0,
            cx,
            cy,
            scale,
        }
    }

    /// True when both radial coefficients are negligibly small.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        self.k1.abs() < 1e-6 && self.k2.abs() < 1e-6
    }

    /// Applies radial distortion to an ideal (undistorted) camera coordinate.
    #[must_use]
    pub fn distort(&self, p: Vec2) -> Vec2 {
        if !p.is_finite() || self.scale <= 1e-9 || self.is_identity() {
            return p;
        }
        let (xn, yn) = ((p.x - self.cx) / self.scale, (p.y - self.cy) / self.scale);
        let r2 = (xn * xn + yn * yn).min(16.0);
        let f = (1.0 + self.k1 * r2 + self.k2 * r2 * r2).max(0.05) * self.scale;
        Vec2::new(self.cx + xn * f, self.cy + yn * f)
    }

    /// Removes radial distortion from an observed camera coordinate via 1D Newton-Raphson.
    #[must_use]
    pub fn undistort(&self, p: Vec2) -> Vec2 {
        if !p.is_finite() || self.scale <= 1e-9 || self.is_identity() {
            return p;
        }
        let (xdn, ydn) = ((p.x - self.cx) / self.scale, (p.y - self.cy) / self.scale);
        let rd = xdn.hypot(ydn);
        if !rd.is_finite() || rd < 1e-12 {
            return p;
        }
        let mut r = rd.min(4.0);
        for _ in 0..7 {
            let r2 = r * r;
            let f = r * (1.0 + self.k1 * r2 + self.k2 * r2 * r2) - rd;
            let df = (1.0 + 3.0 * self.k1 * r2 + 5.0 * self.k2 * r2 * r2).max(0.1);
            r = (r - f / df).clamp(0.0, 4.0);
        }
        let s = (r / rd) * self.scale;
        Vec2::new(self.cx + xdn * s, self.cy + ydn * s)
    }

    #[must_use]
    const fn with_k1(self, k1: f64) -> Self {
        Self { k1, ..self }
    }
}

/// Where a fitted [`LensDistortion`] estimate came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LensSource {
    /// Negligible radial distortion (`k1 = k2 = 0`), or none that explains the readings.
    #[default]
    Identity,
    /// Fitted jointly with the two-view room epipolar rule across all faces.
    TwoView,
    /// Fitted from long straight edges (plumb lines) in the camera photo.
    Edges,
    /// Inverse-variance weighted combination of two-view light and photo edge fits.
    Combined,
    /// Fallback flat-wall homography fit when the room has no clear second depth plane.
    FlatWall,
}

/// Result of estimating [`LensDistortion`] from a structured-light correspondence map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensFit {
    /// Best-fit radial distortion model (or identity when undistortion gave no improvement).
    pub lens: LensDistortion,
    /// Planar/epipolar RMS residual before undistortion.
    pub rms_before: f64,
    /// Planar/epipolar RMS residual after applying `lens`.
    pub rms_after: f64,
    /// Number of correspondence samples used for fitting.
    pub samples: usize,
    /// Estimated 1-sigma uncertainty of `k1` from the fit (`0.0` when identity).
    pub error: f64,
    /// How this lens distortion estimate was obtained.
    pub from: LensSource,
    /// Fitted two-view epipolar rule when depth relief separates planes in the room.
    pub rule: Option<TwoViewRule>,
}

fn make_fit(
    lens: LensDistortion,
    rms: (f64, f64),
    samples: usize,
    error: f64,
    from: LensSource,
    rule: Option<TwoViewRule>,
) -> LensFit {
    LensFit {
        lens,
        rms_before: rms.0,
        rms_after: rms.1,
        samples,
        error,
        from,
        rule,
    }
}

/// Per-camera-pixel relief map computed from a [`Correspondence`] and [`TwoViewRule`].
#[derive(Debug, Clone, PartialEq)]
pub struct ReliefMap {
    /// Camera image width in pixels.
    pub cam_w: u32,
    /// Camera image height in pixels.
    pub cam_h: u32,
    /// The unified two-view rule this relief map was derived from.
    pub rule: TwoViewRule,
    /// Projective relief `k` per camera pixel (`NaN` where unread or undefined).
    pub k: Vec<f32>,
    /// 1-sigma uncertainty of `k` per camera pixel (`NaN` where unread or undefined).
    pub error: Vec<f32>,
    /// True at camera pixels whose reading lies over `3 * sigma` off its epipolar line.
    pub misread: Vec<bool>,
}

impl ReliefMap {
    /// Computes per-pixel relief `k`, uncertainty, and misread flags for `corr` under `rule`.
    #[must_use]
    pub fn from_corr(
        corr: &Correspondence,
        lens: Option<&LensDistortion>,
        rule: TwoViewRule,
    ) -> Self {
        let (cw, ch, n) = (
            corr.cam_w,
            corr.cam_h,
            corr.cam_w as usize * corr.cam_h as usize,
        );
        let (mut k, mut error, mut misread) =
            (vec![f32::NAN; n], vec![f32::NAN; n], vec![false; n]);
        for i in 0..n {
            let (x, y) = ((i % cw as usize) as u32, (i / cw as usize) as u32);
            let Some(proj) = corr.get(x, y) else { continue };
            let cam = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let u = lens.map_or(cam, |l| l.undistort(cam));
            if let Some(r) = rule.relief(u, proj, corr.band(i)) {
                (k[i], error[i], misread[i]) = (r.k as f32, r.error as f32, r.misread);
            }
        }
        Self {
            cam_w: cw,
            cam_h: ch,
            rule,
            k,
            error,
            misread,
        }
    }

    /// Reads `(k, error, misread)` at camera pixel `(x, y)`.
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> Option<ReadingRelief> {
        let ok = x < self.cam_w && y < self.cam_h;
        let i = ok.then(|| y as usize * self.cam_w as usize + x as usize)?;
        self.k[i].is_finite().then(|| ReadingRelief {
            k: f64::from(self.k[i]),
            g: 0.0,
            error: f64::from(self.error[i]),
            line_err_px: 0.0,
            misread: self.misread[i],
        })
    }

    /// Renders wall-flattened relief `k` to grayscale (`0` where unread or misread).
    #[must_use]
    pub fn picture(&self) -> Gray {
        let (w, step) = (self.cam_w as usize, (self.cam_w / 48).max(1) as usize);
        let xy = |i: usize| Vec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
        let mut pts = Vec::new();
        for y in (0..self.cam_h as usize).step_by(step) {
            for x in (0..w).step_by(step) {
                let i = y * w + x;
                if !self.misread[i] && self.k[i].is_finite() {
                    pts.push((xy(i), f64::from(self.k[i])));
                }
            }
        }
        let pl = fit_relief_plane(&pts).unwrap_or([0.0; 3]);
        let (mut flat, mut vals) = (vec![f32::NAN; self.k.len()], Vec::new());
        for (i, (&v, &bad)) in self.k.iter().zip(&self.misread).enumerate() {
            if !bad && v.is_finite() {
                let p = xy(i);
                flat[i] = (f64::from(v) - (pl[0] * p.x + pl[1] * p.y + pl[2])) as f32;
                vals.push(flat[i]);
            }
        }
        if vals.is_empty() {
            return Gray::new(self.cam_w, self.cam_h);
        }
        vals.sort_by(f32::total_cmp);
        let (lo, hi) = (
            vals[vals.len() * 2 / 100],
            vals[(vals.len() * 98 / 100).min(vals.len() - 1)],
        );
        let span = (hi - lo).max(1e-6);
        let px = |v: f32| {
            if v.is_finite() {
                (((v - lo) / span).clamp(0.0, 1.0) * 208.0 + 32.0).round() as u8
            } else {
                0
            }
        };
        Gray {
            width: self.cam_w,
            height: self.cam_h,
            data: flat.into_iter().map(px).collect(),
        }
    }
}

type FModel = ([f64; 9], [f64; 3], [f64; 9]);
struct FineSamples {
    cam: Vec<Vec2>,
    proj: Vec<Vec2>,
    sigmas: Vec<f64>,
    cells: Vec<Vec<usize>>,
}

fn sample_clean_corr(corr: &Correspondence, max_across: u32) -> Option<Vec<(Vec2, Vec2, u8)>> {
    if corr.cam_w < 8 || corr.cam_h < 8 {
        return None;
    }
    let clean = corr.clean();
    let step = (clean.cam_w / max_across).max(1) as usize;
    let mut raw = Vec::new();
    for y in (0..clean.cam_h).step_by(step) {
        for x in (0..clean.cam_w).step_by(step) {
            if let Some(p) = clean.get(x, y).filter(|&p| clean.agrees(x, y, p)) {
                raw.push((
                    Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5),
                    p,
                    clean.band(y as usize * clean.cam_w as usize + x as usize),
                ));
            }
        }
    }
    (raw.len() >= 24).then_some(raw)
}

fn extract_fine_samples(corr: &Correspondence) -> Option<FineSamples> {
    let raw = sample_clean_corr(corr, 240)?;
    let mut bands: Vec<u8> = raw.iter().map(|r| r.2).collect();
    bands.sort_unstable();
    let b40 = bands[(bands.len() * 2 / 5).min(bands.len() - 1)];
    let cut = if raw.iter().filter(|r| r.2 <= 4).count() >= 24 {
        4
    } else {
        b40
    };
    let fine: Vec<_> = raw.into_iter().filter(|r| r.2 <= cut).collect();
    if fine.len() < 24 {
        return None;
    }
    let step = fine.len().div_ceil(5000).max(1);
    let kept: Vec<_> = fine.into_iter().step_by(step).collect();
    let (cam, proj): (Vec<_>, Vec<_>) = kept.iter().map(|r| (r.0, r.1)).unzip();
    let sigmas: Vec<f64> = kept
        .iter()
        .map(|r| Correspondence::band_sigma(r.2))
        .collect();
    let (cw, ch, mut buckets) = (
        f64::from(corr.cam_w),
        f64::from(corr.cam_h),
        vec![Vec::new(); 384],
    );
    for (i, &p) in cam.iter().enumerate() {
        let cy = ((p.y / ch) * 16.0).floor().clamp(0.0, 15.0) as usize;
        let cx = ((p.x / cw) * 24.0).floor().clamp(0.0, 23.0) as usize;
        buckets[cy * 24 + cx].push(i);
    }
    Some(FineSamples {
        cam,
        proj,
        sigmas,
        cells: buckets.into_iter().filter(|c| !c.is_empty()).collect(),
    })
}

fn search_fundamental_seed(
    cam: &[Vec2],
    proj: &[Vec2],
    sig: &[f64],
    cells: &[Vec<usize>],
    draws: u32,
) -> Option<FModel> {
    let eval_ids: Vec<usize> = (0..cam.len())
        .step_by(cam.len().div_ceil(1200).max(1))
        .collect();
    let (mut rng, mut best_loss, mut best) = (7_u64, f64::INFINITY, None);
    let (ones, mut sample) = ([1.0_f64; 14], [(Vec2::ZERO, Vec2::ZERO); 14]);
    'draw: for _ in 0..draws.max(1) {
        let mut chosen = [usize::MAX; 14];
        for (slot, dst) in sample.iter_mut().enumerate() {
            let idx = if cells.len() >= 14 {
                let mut r = || (next_rng(&mut rng) as usize) % cells.len();
                let Some(c) = (0..64).map(|_| r()).find(|c| !chosen[..slot].contains(c)) else {
                    continue 'draw;
                };
                chosen[slot] = c;
                cells[c][(next_rng(&mut rng) as usize) % cells[c].len()]
            } else {
                (next_rng(&mut rng) as usize) % cam.len()
            };
            *dst = (cam[idx], proj[idx]);
        }
        let Some(m) = fit_fundamental_weighted(&sample, &ones) else {
            continue;
        };
        let (loss, inl) = capped_epipolar_loss(cam, proj, sig, &eval_ids, &m.0, 2.5);
        if inl >= 14 && loss < best_loss {
            (best_loss, best) = (loss, Some(m));
        }
    }
    best
}

fn refine_fundamental_irls(
    cam: &[Vec2],
    proj: &[Vec2],
    sig: &[f64],
    init: FModel,
    rounds: usize,
) -> FModel {
    let ids: Vec<usize> = (0..cam.len())
        .step_by(cam.len().div_ceil(5000).max(1))
        .collect();
    let pairs: Vec<(Vec2, Vec2)> = ids.iter().map(|&i| (cam[i], proj[i])).collect();
    let (mut w, mut best, mut cur) = (vec![0.0_f64; ids.len()], init, init);
    let mut best_loss = capped_epipolar_loss(cam, proj, sig, &ids, &best.0, 2.0).0;
    for round in 0..rounds.max(1) {
        let cap = if rounds <= 1 {
            2.0
        } else {
            4.0 - 2.0 * (round as f64 / (rounds - 1) as f64)
        };
        for (dst, &i) in w.iter_mut().zip(&ids) {
            *dst = match line_residual_and_grad(&cur.0, cam[i], proj[i]) {
                Some((e, g)) if e.abs() <= cap * sig[i] => 1.0 / (sig[i] * g).max(1e-6).powi(2),
                _ => 0.0,
            };
        }
        let Some(next) = fit_fundamental_weighted(&pairs, &w) else {
            break;
        };
        cur = next;
        let (loss, inl) = capped_epipolar_loss(cam, proj, sig, &ids, &cur.0, 2.0);
        if inl >= 14 && loss <= best_loss + 1e-12 {
            (best_loss, best) = (loss, cur);
        }
    }
    canonicalize_rule(cam, proj, best)
}

fn evaluate_rule_gate(
    cam: &[Vec2],
    proj: &[Vec2],
    sig: &[f64],
    cells: &[Vec<usize>],
    m: FModel,
) -> Option<TwoViewRule> {
    let (mut px, mut sx, mut mis) = (Vec::new(), Vec::new(), 0usize);
    for i in 0..cam.len() {
        if let Some((e, _)) = line_residual_and_grad(&m.0, cam[i], proj[i]) {
            let s = e.abs() / sig[i];
            px.push(e.abs());
            sx.push(s);
            mis += usize::from(s > 3.0);
        }
    }
    if sx.len() < 24 {
        return None;
    }
    px.sort_by(f64::total_cmp);
    sx.sort_by(f64::total_cmp);
    let (median_err_px, median_sigma) = (px[px.len() / 2], sx[sx.len() / 2]);
    if median_sigma >= 1.0 {
        return None;
    }
    let mut reps = Vec::with_capacity(cells.len());
    for pool in cells {
        let mut best: Option<(usize, f64, f64)> = None;
        for &i in pool {
            if let Some((e, _)) = line_residual_and_grad(&m.0, cam[i], proj[i]) {
                let s = e.abs() / sig[i];
                if s <= 3.0 && best.is_none_or(|b| (sig[i], s) < (b.1, b.2)) {
                    best = Some((i, sig[i], s));
                }
            }
        }
        if let Some((i, _, _)) = best {
            reps.push(i);
        }
    }
    if reps.len() < 12 {
        return None;
    }
    let rp: Vec<_> = reps.iter().map(|&i| (cam[i], proj[i])).collect();
    let rw: Vec<_> = reps.iter().map(|&i| 1.0 / (sig[i] * sig[i])).collect();
    let rt: Vec<_> = reps.iter().map(|&i| 3.0 * sig[i]).collect();
    let cfg = homography::RansacSettings {
        threshold: 3.0,
        iterations: 250,
        seed: 7,
    };
    let (h, _) = homography::ransac_weighted(&rp, &rw, &rt, &cfg)?;
    let off = reps
        .iter()
        .filter(|&&i| {
            h.map(cam[i])
                .is_none_or(|p| p.distance(proj[i]) > 3.0 * sig[i])
        })
        .count();
    let off_plane = off as f64 / reps.len() as f64;
    let mis_f = mis as f64 / sx.len() as f64;
    (off_plane > 0.10).then_some(TwoViewRule {
        f: m.0,
        e: m.1,
        s: m.2,
        median_err_px,
        median_sigma,
        off_plane_fraction: off_plane,
        misread_fraction: mis_f,
        samples: sx.len(),
    })
}

fn fit_rule_model(
    s: &FineSamples,
    lens: LensDistortion,
    draws: u32,
    rounds: usize,
) -> Option<(Vec<Vec2>, FModel)> {
    let undist: Vec<Vec2> = s.cam.iter().map(|&p| lens.undistort(p)).collect();
    let init = search_fundamental_seed(&undist, &s.proj, &s.sigmas, &s.cells, draws)?;
    let refined = refine_fundamental_irls(&undist, &s.proj, &s.sigmas, init, rounds);
    Some((undist, refined))
}

/// Fits the unified two-view camera-projector rule to `corr` using optional `lens`.
/// Returns `None` when the room is effectively one flat plane or baseline is negligible.
#[must_use]
pub fn fit_two_view_rule(
    corr: &Correspondence,
    lens: Option<&LensDistortion>,
) -> Option<TwoViewRule> {
    let samples = extract_fine_samples(corr)?;
    let base = LensDistortion::identity(corr.cam_w, corr.cam_h);
    let (undist, refined) = fit_rule_model(&samples, lens.copied().unwrap_or(base), 400, 8)?;
    evaluate_rule_gate(
        &undist,
        &samples.proj,
        &samples.sigmas,
        &samples.cells,
        refined,
    )
}

fn f_test_1pct(rss_base: f64, rss_ext: f64, n: usize, p_base: usize, q: usize) -> bool {
    if n <= p_base + q + 4 || rss_ext <= 1e-12 || rss_ext >= rss_base {
        return false;
    }
    let df2 = (n - p_base - q) as f64;
    let f_stat = ((rss_base - rss_ext) / q as f64) / (rss_ext / df2);
    f_stat.is_finite()
        && f_stat
            > if q == 1 {
                6.635 + 18.0 / df2
            } else {
                4.605 + 14.0 / df2
            }
}

fn search_1d(
    mut bx: f64,
    lo: f64,
    hi: f64,
    grid: &[f64],
    steps: &[f64],
    mut eval: impl FnMut(f64) -> Option<f64>,
) -> f64 {
    let mut bv = if grid.is_empty() {
        eval(bx).unwrap_or(f64::INFINITY)
    } else {
        f64::INFINITY
    };
    for &x in grid {
        if let Some(v) = eval(x).filter(|&v| v < bv) {
            (bv, bx) = (v, x);
        }
    }
    for &s in steps {
        for cand in [(bx - s).clamp(lo, hi), (bx + s).clamp(lo, hi)] {
            if let Some(v) = eval(cand).filter(|&v| v + 1e-8 < bv) {
                (bv, bx) = (v, cand);
            }
        }
    }
    bx
}

fn curv_se(
    k1: f64,
    rss_best: f64,
    df: usize,
    floor: f64,
    mut rss_at: impl FnMut(f64) -> f64,
) -> f64 {
    let d = 0.005;
    let (rp, rm) = (
        rss_at((k1 + d).clamp(-0.65, 0.65)),
        rss_at((k1 - d).clamp(-0.65, 0.65)),
    );
    d * ((rss_best / df.max(1) as f64).max(floor) / ((rp + rm) * 0.5 - rss_best).max(1e-12)).sqrt()
}

/// How many readings the kept ones (`mask`) are worth, once those that err together count as one.
///
/// A reading is off by where it falls in its stripe. Along a wall square to the camera that is the
/// same for a whole row of the picture (a whole column when the projector is above or below), so
/// a moved centre could follow the stripes and pass a test that took every reading as erring
/// alone. Each line's misses are added up and squared: errors that are each their own give the
/// sum of their squares, and ones shared by `m` readings give `m` times that.
fn count_apart(
    s: &FineSamples,
    lens: LensDistortion,
    mask: &[bool],
    ref_f: &[f64; 9],
) -> Option<usize> {
    let u: Vec<Vec2> = s.cam.iter().map(|&p| lens.undistort(p)).collect();
    let (f, _) = fit_fundamental_on_mask(&u, &s.proj, &s.sigmas, mask, ref_f)?;
    let mut rows = BTreeMap::<usize, f64>::new();
    let mut columns = BTreeMap::<usize, f64>::new();
    let (mut alone, mut n) = (0.0_f64, 0.0_f64);
    for i in (0..u.len()).filter(|&i| mask[i]) {
        let miss = line_residual_and_grad(&f, u[i], s.proj[i])?.0 / s.sigmas[i];
        *rows.entry(s.cam[i].y as usize).or_insert(0.0) += miss;
        *columns.entry(s.cam[i].x as usize).or_insert(0.0) += miss;
        (alone, n) = (alone + miss * miss, n + 1.0);
    }
    let shared = |lines: &BTreeMap<usize, f64>| lines.values().map(|v| v * v).sum::<f64>();
    let together = shared(&rows).max(shared(&columns)) / alone.max(1e-12);
    Some((n / together.max(1.0)) as usize)
}

fn refine_lens_f_tests(
    s: &FineSamples,
    base: LensDistortion,
    k1: f64,
    mask: &[bool],
    ref_f: &[f64; 9],
) -> Option<(LensDistortion, f64)> {
    let n_in = mask.iter().filter(|&&v| v).count();
    let rss = |lens: LensDistortion| {
        let u: Vec<Vec2> = s.cam.iter().map(|&p| lens.undistort(p)).collect();
        fit_fundamental_on_mask(&u, &s.proj, &s.sigmas, mask, ref_f).map(|t| t.1)
    };
    let (rss0, rss1) = (rss(base)?, rss(base.with_k1(k1))?);
    let se_k1 = curv_se(k1, rss1, n_in.saturating_sub(8), 1.0, |k| {
        rss(base.with_k1(k)).unwrap_or(rss1)
    });
    let mut lens = if f_test_1pct(rss0, rss1, n_in, 7, 1) && k1.abs() > 2.0 * se_k1 {
        base.with_k1(k1)
    } else {
        base
    };
    let mut cur = if lens.is_identity() { rss0 } else { rss1 };
    let bk2 = search_1d(0.0, -0.30, 0.30, &[], &[0.06, 0.03, 0.015, 0.0075], |k2| {
        rss(LensDistortion { k2, ..lens })
    });
    if let Some(r2) =
        rss(LensDistortion { k2: bk2, ..lens }).filter(|&r| f_test_1pct(cur, r, n_in, 8, 1))
    {
        (lens.k2, cur) = (bk2, r2);
    }
    if !lens.is_identity() {
        let (mut bcx, mut bcy, mut br) = (lens.cx, lens.cy, cur);
        for &f in &[0.06, 0.03, 0.015] {
            let st = base.scale * f;
            for (dx, dy) in [(st, 0.0), (-st, 0.0), (0.0, st), (0.0, -st)] {
                let cx = (bcx + dx).clamp(base.cx - 0.15 * base.scale, base.cx + 0.15 * base.scale);
                let cy = (bcy + dy).clamp(base.cy - 0.15 * base.scale, base.cy + 0.15 * base.scale);
                if let Some(r) = rss(LensDistortion { cx, cy, ..lens }).filter(|&r| r < br) {
                    (br, bcx, bcy) = (r, cx, cy);
                }
            }
        }
        let moved = LensDistortion {
            cx: bcx,
            cy: bcy,
            ..lens
        };
        // Only the centre is counted this way: stripes alone have not been seen to pass for `k1` or
        // `k2`, and the smaller count would refuse real bends as slight as 0.01.
        if f_test_1pct(cur, br, count_apart(s, moved, mask, ref_f)?, 9, 2) {
            lens = moved;
        }
    }
    Some((lens, se_k1))
}

fn fit_joint_room(s: &FineSamples, base: LensDistortion) -> Option<LensFit> {
    let ids: Vec<usize> = (0..s.cam.len()).collect();
    let grid = [-0.42, -0.24, -0.12, 0.0, 0.12, 0.24, 0.42];
    let steps = [0.06, 0.03, 0.015, 0.0075, 0.003, 0.0015];
    let mut rms0 = f64::INFINITY;
    let best_k1 = search_1d(0.0, -0.65, 0.65, &grid, &steps, |k1| {
        let (u, m) = fit_rule_model(s, base.with_k1(k1), 110, 6)?;
        if k1 == 0.0 {
            let (mut sq, mut cnt) = (0.0, 0usize);
            for (&point, &projected) in u.iter().zip(&s.proj) {
                if let Some((e, _)) = line_residual_and_grad(&m.0, point, projected) {
                    (sq, cnt) = (sq + e * e, cnt + 1);
                }
            }
            if cnt > 0 {
                rms0 = (sq / cnt as f64).sqrt();
            }
        }
        Some(capped_epipolar_loss(&u, &s.proj, &s.sigmas, &ids, &m.0, 2.5).0)
    });
    let (u1, m1) = fit_rule_model(s, base.with_k1(best_k1), 400, 8)?;
    let mask: Vec<bool> = (0..u1.len())
        .map(|i| {
            line_residual_and_grad(&m1.0, u1[i], s.proj[i])
                .is_some_and(|(e, _)| e.abs() <= 3.0 * s.sigmas[i])
        })
        .collect();
    if mask.iter().filter(|&&v| v).count() < 24 {
        return None;
    }
    let (lens, se_k1) = refine_lens_f_tests(s, base, best_k1, &mask, &m1.0)?;
    let (uf, mf) = fit_rule_model(s, lens, 400, 8)?;
    let rule = evaluate_rule_gate(&uf, &s.proj, &s.sigmas, &s.cells, mf)?;
    let (from, error) = if lens.is_identity() {
        (LensSource::Identity, 0.0)
    } else {
        (LensSource::TwoView, se_k1)
    };
    Some(make_fit(
        lens,
        (rms0, rule.median_err_px),
        rule.samples,
        error,
        from,
        Some(rule),
    ))
}

fn evaluate_flat_rms(pairs: &[(Vec2, Vec2)], weights: &[f64], lens: LensDistortion) -> Option<f64> {
    let mut p2c = Vec::with_capacity(pairs.len());
    for &(cam, proj) in pairs {
        let u = lens.undistort(cam);
        if !u.is_finite() {
            return None;
        }
        p2c.push((proj, u));
    }
    let h = homography::fit_weighted(&p2c, weights)?;
    let (mut err_sq, mut w_sum) = (0.0, 0.0);
    for (&(cam, proj), &w) in pairs.iter().zip(weights) {
        let d = lens.distort(h.map(proj)?);
        if !d.is_finite() {
            return None;
        }
        (err_sq, w_sum) = (
            err_sq + w * ((d.x - cam.x).powi(2) + (d.y - cam.y).powi(2)),
            w_sum + w,
        );
    }
    (w_sum > 0.0).then(|| (err_sq / w_sum).sqrt())
}

fn search_flat_k1_k2(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    base: LensDistortion,
) -> Option<(f64, f64, f64)> {
    let eval = |k1, k2| evaluate_flat_rms(pairs, weights, LensDistortion { k1, k2, ..base });
    let (mut bk1, mut bk2, mut bv) = (0.0, 0.0, f64::INFINITY);
    for &k1 in &[-0.48, -0.32, -0.18, -0.08, 0.0, 0.08, 0.18, 0.32, 0.48] {
        for &k2 in &[-0.12, 0.0, 0.12] {
            if let Some(v) = eval(k1, k2).filter(|&v| v < bv) {
                (bv, bk1, bk2) = (v, k1, k2);
            }
        }
    }
    if !bv.is_finite() {
        return None;
    }
    for &step in &[0.08, 0.04, 0.02, 0.01, 0.005, 0.0025] {
        bk1 = search_1d(bk1, -0.65, 0.65, &[], &[step], |k1| eval(k1, bk2));
        bk2 = search_1d(bk2, -0.35, 0.35, &[], &[step * 0.75], |k2| eval(bk1, k2));
        bk1 = search_1d(bk1, -0.65, 0.65, &[], &[step], |k1| eval(k1, bk2));
    }
    Some((bk1, bk2, eval(bk1, bk2)?))
}

type FlatInliers = (Vec<(Vec2, Vec2)>, Vec<f64>, Vec<f64>);

fn filter_flat_inliers(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    tols: &[f64],
    tol: f64,
    lens: Option<LensDistortion>,
) -> Option<FlatInliers> {
    let rev: Vec<_> = pairs
        .iter()
        .map(|&(c, p)| (p, lens.map_or(c, |l| l.undistort(c))))
        .collect();
    let cfg = homography::RansacSettings {
        threshold: tol,
        iterations: 120,
        seed: 7,
    };
    let (_, inl) = homography::ransac_weighted(&rev, weights, tols, &cfg)?;
    let (mut kp, mut kw, mut kt) = (Vec::new(), Vec::new(), Vec::new());
    for ((&p, &w), (&t, &keep)) in pairs.iter().zip(weights).zip(tols.iter().zip(&inl)) {
        if keep {
            kp.push(p);
            kw.push(w);
            kt.push(t);
        }
    }
    (kp.len() >= 24).then_some((kp, kw, kt))
}

/// How far off the readings themselves are, in camera pixels: their stripes' width over how many
/// projector pixels one camera pixel spans.
fn own_error(pairs: &[(Vec2, Vec2)], weights: &[f64]) -> f64 {
    let n = pairs.len().max(1) as f64;
    let (mut c0, mut p0) = (Vec2::ZERO, Vec2::ZERO);
    for &(c, p) in pairs {
        c0 = Vec2::new(c0.x + c.x / n, c0.y + c.y / n);
        p0 = Vec2::new(p0.x + p.x / n, p0.y + p.y / n);
    }
    let (mut across_c, mut across_p) = (0.0, 0.0);
    for &(c, p) in pairs {
        across_c += c.distance(c0).powi(2);
        across_p += p.distance(p0).powi(2);
    }
    let spans = (across_p / across_c.max(1e-9)).sqrt().max(1e-6);
    let weight: f64 = weights.iter().sum();
    (n / weight.max(1e-9)).sqrt() / spans
}

/// The most of the misfit a bend may leave and still be what caused it: at 0.8 it has explained
/// a good third of the squared error.
const MOST_LEFT: f64 = 0.8;

/// Whether bending the lens explains what the camera saw: the fit gains something, it takes away
/// a fair share of the misfit, and what it leaves is what the readings are off by themselves
/// (`own`, camera pixels, in a picture `dim` pixels wide). One that still misses by far more took
/// a room with depth for a bent lens, and one that hardly changes the misfit measured nothing,
/// however coarse the readings are. Both are refused: the lens stays unknown.
fn explains(rms_before: f64, rms_after: f64, own: f64, dim: f64) -> bool {
    let most = (3.0 * own).max(1.5).max(dim * 0.0015);
    rms_before - rms_after >= 0.12 && rms_after <= MOST_LEFT * rms_before && rms_after <= most
}

/// The flat wall's fit for a room that is not flat and whose two-view fit failed. Its bend was
/// fitted to the readings that lie on one plane, so it is kept only while they are most of the
/// room (`off_plane` is the share that is not); otherwise the lens stays unknown.
fn flat_fit_of_a_room(flat: &LensFit, base: LensDistortion, off_plane: f64) -> LensFit {
    if off_plane <= 0.5 {
        return *flat;
    }
    LensFit {
        lens: base,
        rms_after: flat.rms_before,
        error: 0.0,
        from: LensSource::Identity,
        ..*flat
    }
}

fn fit_flat_wall_inner(corr: &Correspondence) -> Option<(LensFit, Homography)> {
    let raw = sample_clean_corr(corr, 28)?;
    let dim = f64::from(corr.cam_w.max(corr.cam_h));
    let tol0 = (dim * 0.18).max(24.0);
    let tol = (dim * 0.025).max(6.0);
    let (mut pairs, mut weights, mut tols) = (Vec::new(), Vec::new(), Vec::new());
    for &(c, p, b) in &raw {
        pairs.push((c, p));
        weights.push(Correspondence::band_weight(b));
        tols.push(Correspondence::band_tolerance(b));
    }
    let wide_tols: Vec<f64> = tols.iter().map(|t| t.max(tol0)).collect();
    if let Some(kept) = filter_flat_inliers(&pairs, &weights, &wide_tols, tol0, None) {
        (pairs, weights, tols) = kept;
    }
    let base = LensDistortion::identity(corr.cam_w, corr.cam_h);
    let (mut bk1, mut bk2, mut best_rms) = search_flat_k1_k2(&pairs, &weights, base)?;
    let tight_tols: Vec<f64> = tols.iter().map(|t| t.max(tol)).collect();
    let cand_lens = LensDistortion {
        k1: bk1,
        k2: bk2,
        ..base
    };
    if let Some(kept) = filter_flat_inliers(&pairs, &weights, &tight_tols, tol, Some(cand_lens)) {
        if kept.0.len() < pairs.len() {
            (pairs, weights, _) = kept;
            (bk1, bk2, best_rms) = search_flat_k1_k2(&pairs, &weights, base)?;
        }
    }
    let rms_before = evaluate_flat_rms(&pairs, &weights, base)?;
    let n = pairs.len();
    let own = own_error(&pairs, &weights);
    let (lens, from, rms_after, error) = if explains(rms_before, best_rms, own, dim) {
        let ws: f64 = weights.iter().sum();
        let err = curv_se(
            bk1,
            ws * best_rms * best_rms,
            n.saturating_sub(10),
            0.04,
            |k1| {
                ws * evaluate_flat_rms(
                    &pairs,
                    &weights,
                    LensDistortion {
                        k1,
                        k2: bk2,
                        ..base
                    },
                )
                .unwrap_or(best_rms)
                .powi(2)
            },
        );
        (
            LensDistortion {
                k1: bk1,
                k2: bk2,
                ..base
            },
            LensSource::FlatWall,
            best_rms,
            err,
        )
    } else {
        (base, LensSource::Identity, rms_before, 0.0)
    };
    let u2p: Vec<(Vec2, Vec2)> = pairs.iter().map(|&(c, p)| (lens.undistort(c), p)).collect();
    let h = homography::fit_weighted(&u2p, &weights)?;
    Some((
        make_fit(lens, (rms_before, rms_after), n, error, from, None),
        h,
    ))
}

fn off_plane_fraction_h(s: &FineSamples, lens: &LensDistortion, h_c2p: &Homography) -> f64 {
    let (mut off, mut total) = (0usize, 0usize);
    for pool in &s.cells {
        let mut best: Option<(f64, f64)> = None;
        for &i in pool {
            let err = h_c2p
                .map(lens.undistort(s.cam[i]))
                .map_or(f64::INFINITY, |p| p.distance(s.proj[i]));
            if best.is_none_or(|b| (s.sigmas[i], err) < b) {
                best = Some((s.sigmas[i], err));
            }
        }
        if let Some((sig, err)) = best {
            total += 1;
            off += usize::from(!err.is_finite() || err > 3.0 * sig);
        }
    }
    if total == 0 {
        1.0
    } else {
        off as f64 / total as f64
    }
}

/// Fits radial lens distortion and the unified two-view room rule from `corr`, optionally
/// checking straight photo edges (`photo`) via plumb-line estimation.
#[must_use]
pub fn fit_from_scan_with_photo(corr: &Correspondence, photo: Option<&Gray>) -> Option<LensFit> {
    let base = LensDistortion::identity(corr.cam_w, corr.cam_h);
    let samples = extract_fine_samples(corr);
    let flat = fit_flat_wall_inner(corr);
    let mut fit = if let (Some(s), Some((ff, h_flat))) = (samples.as_ref(), flat.as_ref()) {
        let off_plane = off_plane_fraction_h(s, &ff.lens, h_flat);
        if off_plane <= 0.10 {
            *ff
        } else {
            fit_joint_room(s, base).unwrap_or_else(|| flat_fit_of_a_room(ff, base, off_plane))
        }
    } else {
        samples
            .as_ref()
            .and_then(|s| fit_joint_room(s, base))
            .or_else(|| flat.map(|f| f.0))?
    };
    let Some(plumb) =
        photo.and_then(|g| plumb::fit_plumb_line(g, LensDistortion::identity(g.width, g.height)))
    else {
        return Some(fit);
    };
    if fit.from == LensSource::Identity && plumb.k1.abs() <= 2.0 * plumb.error {
        return Some(fit);
    }
    let (se_l, se_e) = (fit.error.max(1e-4), plumb.error.max(1e-4));
    (fit.lens.k1, fit.error, fit.from) = if fit.from == LensSource::Identity {
        (plumb.k1, plumb.error, LensSource::Edges)
    } else if (fit.lens.k1 - plumb.k1).abs() > 3.0 * se_l.hypot(se_e) {
        if plumb.spread_parts >= 3 {
            (plumb.k1, plumb.error, LensSource::Edges)
        } else {
            return Some(fit);
        }
    } else {
        let (w1, w2) = (1.0 / (se_l * se_l), 1.0 / (se_e * se_e));
        (
            (w1 * fit.lens.k1 + w2 * plumb.k1) / (w1 + w2),
            (1.0 / (w1 + w2)).sqrt(),
            LensSource::Combined,
        )
    };
    if let (Some(s), true) = (samples.as_ref(), fit.rule.is_some()) {
        if let Some((u, m)) = fit_rule_model(s, fit.lens, 200, 8) {
            if let Some(rule) = evaluate_rule_gate(&u, &s.proj, &s.sigmas, &s.cells, m) {
                (fit.rms_after, fit.rule) = (rule.median_err_px, Some(rule));
            }
        }
    }
    Some(fit)
}

/// Fits a camera's radial distortion (and two-view room rule when non-planar) directly from a
/// structured-light [`Correspondence`]. Falls back to a flat-wall homography fit on flat rooms.
#[must_use]
pub fn fit_from_scan(corr: &Correspondence) -> Option<LensFit> {
    fit_from_scan_with_photo(corr, None)
}
