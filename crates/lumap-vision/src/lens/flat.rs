//! Flat-wall radial lens estimation, optionally weighted by per-reading errors.

use super::{curv_se, make_fit, sample_clean_corr, search_1d, LensDistortion, LensFit, LensSource};
use crate::correspondence::Correspondence;
use crate::homography::{self, Limit};
use crate::{reading_error, Rgba};
use lumap_core::geom::{Homography, Vec2};

/// The most of the misfit a bend may leave and still be what caused it: at 0.8 it has explained
/// a good third of the squared error.
const MOST_LEFT: f64 = 0.8;

struct FlatInliers {
    pairs: Vec<(Vec2, Vec2)>,
    weights: Vec<f64>,
    pure_weights: Vec<f64>,
    tols: Vec<f64>,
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

fn filter_flat_inliers(
    data: &FlatInliers,
    tol: f64,
    lens: Option<LensDistortion>,
) -> Option<FlatInliers> {
    let rev: Vec<_> = data
        .pairs
        .iter()
        .map(|&(c, p)| (p, lens.map_or(c, |l| l.undistort(c))))
        .collect();
    let cfg = homography::RansacSettings {
        threshold: tol,
        iterations: 120,
        seed: 7,
    };
    let (_, inl) = homography::ransac_weighted(&rev, &data.weights, &data.tols, &cfg)?;
    let (mut pairs, mut weights, mut pure_weights, mut tols) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (idx, &keep) in inl.iter().enumerate() {
        if keep {
            pairs.push(data.pairs[idx]);
            weights.push(data.weights[idx]);
            pure_weights.push(data.pure_weights[idx]);
            tols.push(data.tols[idx]);
        }
    }
    (pairs.len() >= 24).then_some(FlatInliers {
        pairs,
        weights,
        pure_weights,
        tols,
    })
}

/// How far off the readings themselves are, in camera pixels: their stripes' width over how many
/// projector pixels one camera pixel spans.
pub(super) fn own_error(pairs: &[(Vec2, Vec2)], weights: &[f64]) -> f64 {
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

/// Whether bending the lens explains what the camera saw: the fit gains something, it takes away
/// a fair share of the misfit, and what it leaves is what the readings are off by themselves
/// (`own`, camera pixels, in a picture `dim` pixels wide). One that still misses by far more took
/// a room with depth for a bent lens, and one that hardly changes the misfit measured nothing,
/// however coarse the readings are. Both are refused: the lens stays unknown.
pub(super) fn explains(rms_before: f64, rms_after: f64, own: f64, dim: f64) -> bool {
    let most = (3.0 * own).max(1.5).max(dim * 0.0015);
    rms_before - rms_after >= 0.12 && rms_after <= MOST_LEFT * rms_before && rms_after <= most
}

/// The flat wall's fit for a room that is not flat and whose two-view fit failed. Its bend was
/// fitted to the readings that lie on one plane, so it is kept only while they are most of the
/// room (`off_plane` is the share that is not); otherwise the lens stays unknown.
pub(super) fn flat_fit_of_a_room(flat: &LensFit, base: LensDistortion, off_plane: f64) -> LensFit {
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

fn gather_samples(
    corr: &Correspondence,
    raw: &[(Vec2, Vec2, u8)],
    errors: Option<&Rgba>,
) -> FlatInliers {
    let errors = errors.filter(|e| (e.width, e.height) == (corr.cam_w, corr.cam_h));
    let (mut pairs, mut weights, mut pure_weights, mut tols) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for &(c, p, b) in raw {
        pairs.push((c, p));
        let idx =
            ((c.y - 0.5).max(0.0) as usize) * corr.cam_w as usize + ((c.x - 0.5).max(0.0) as usize);
        if let Some(layer) = errors {
            if let Some(re) = reading_error::error_at(layer, corr, idx)
                .filter(|re| re.kind() != reading_error::KIND_OLD)
            {
                if let Some(trust) = reading_error::trust_at(Some(layer), corr, idx, 0.0) {
                    let lim = match trust.limit {
                        Limit::Round(r) => r,
                        Limit::Axes([lx, ly]) => lx.max(ly),
                    };
                    weights.push(trust.both());
                    // Pure 1 / sigma^2 (without PLANE_PX = 0.5) so `own_error` never double-counts.
                    pure_weights.push(re.weight(0).min(re.weight(1)));
                    tols.push(lim);
                    continue;
                }
            }
        }
        let bw = Correspondence::band_weight(b);
        weights.push(bw);
        pure_weights.push(bw);
        tols.push(Correspondence::band_tolerance(b));
    }
    FlatInliers {
        pairs,
        weights,
        pure_weights,
        tols,
    }
}

/// Fits a flat-wall radial lens model and homography, optionally weighted by per-reading errors.
pub(super) fn fit_flat_wall_inner(
    corr: &Correspondence,
    errors: Option<&Rgba>,
) -> Option<(LensFit, Homography)> {
    let raw = sample_clean_corr(corr, 28)?;
    let dim = f64::from(corr.cam_w.max(corr.cam_h));
    let tol0 = (dim * 0.18).max(24.0);
    let tol = (dim * 0.025).max(6.0);
    let mut data = gather_samples(corr, &raw, errors);
    let wide = FlatInliers {
        pairs: data.pairs.clone(),
        weights: data.weights.clone(),
        pure_weights: data.pure_weights.clone(),
        tols: data.tols.iter().map(|t| t.max(tol0)).collect(),
    };
    if let Some(kept) = filter_flat_inliers(&wide, tol0, None) {
        data = kept;
    }
    let base = LensDistortion::identity(corr.cam_w, corr.cam_h);
    let (mut bk1, mut bk2, mut best_rms) = search_flat_k1_k2(&data.pairs, &data.weights, base)?;
    let tight = FlatInliers {
        pairs: data.pairs.clone(),
        weights: data.weights.clone(),
        pure_weights: data.pure_weights.clone(),
        tols: data.tols.iter().map(|t| t.max(tol)).collect(),
    };
    let cand_lens = LensDistortion {
        k1: bk1,
        k2: bk2,
        ..base
    };
    if let Some(kept) = filter_flat_inliers(&tight, tol, Some(cand_lens)) {
        if kept.pairs.len() < data.pairs.len() {
            data = kept;
            (bk1, bk2, best_rms) = search_flat_k1_k2(&data.pairs, &data.weights, base)?;
        }
    }
    let rms_before = evaluate_flat_rms(&data.pairs, &data.weights, base)?;
    let n = data.pairs.len();
    let own = own_error(&data.pairs, &data.pure_weights);
    let (lens, from, rms_after, error) = if explains(rms_before, best_rms, own, dim) {
        let ws: f64 = data.weights.iter().sum();
        let err = curv_se(
            bk1,
            ws * best_rms * best_rms,
            n.saturating_sub(10),
            0.04,
            |k1| {
                ws * evaluate_flat_rms(
                    &data.pairs,
                    &data.weights,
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
    let u2p: Vec<(Vec2, Vec2)> = data
        .pairs
        .iter()
        .map(|&(c, p)| (lens.undistort(c), p))
        .collect();
    let h = homography::fit_weighted(&u2p, &data.weights)?;
    Some((
        make_fit(lens, (rms_before, rms_after), n, error, from, None),
        h,
    ))
}
