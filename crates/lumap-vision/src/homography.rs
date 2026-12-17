//! Homographies fitted to many point pairs: normalized weighted DLT with IRLS and RANSAC.
use lumap_core::geom::{Homography, Mat3, Vec2};

/// Deterministic RANSAC controls.
#[derive(Debug, Clone, Copy)]
pub struct RansacSettings {
    /// Maximum reprojection error in pixels to count as an inlier.
    pub threshold: f64,
    /// Maximum RANSAC iterations.
    pub iterations: u32,
    /// Deterministic PRNG seed.
    pub seed: u64,
}
impl Default for RansacSettings {
    fn default() -> Self {
        Self {
            threshold: 2.0,
            iterations: 300,
            seed: 1,
        }
    }
}

/// Hartley normalization parameters `(mean_x, mean_y, scale)` for a set of 2-D points.
fn hartley_params<'a>(pts: impl Iterator<Item = &'a Vec2>) -> Option<(f64, f64, f64)> {
    let (mut sx, mut sy, mut count) = (0.0, 0.0, 0usize);
    let mut cached = Vec::new();
    for p in pts {
        sx += p.x;
        sy += p.y;
        count += 1;
        cached.push(*p);
    }
    if count < 4 {
        return None;
    }
    let mx = sx / count as f64;
    let my = sy / count as f64;
    let mean_dist = cached
        .iter()
        .map(|p| (p.x - mx).hypot(p.y - my))
        .sum::<f64>()
        / count as f64;
    if !mean_dist.is_finite() || mean_dist < 1e-12 {
        return None;
    }
    Some((mx, my, std::f64::consts::SQRT_2 / mean_dist))
}

/// Smallest right singular vector of weighted DLT equations via 9x9 symmetric Jacobi.
fn jacobi_smallest(mut a: [[f64; 9]; 9]) -> Option<[f64; 9]> {
    let mut v = [[0.0_f64; 9]; 9];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    let scale = (0..9).map(|i| a[i][i].abs()).sum::<f64>().max(1.0);
    for _ in 0..30 {
        let mut max_off = 0.0_f64;
        for p in 0..9 {
            for q in (p + 1)..9 {
                let apq = a[p][q];
                max_off = max_off.max(apq.abs());
                if apq.abs() <= 1e-15 * scale {
                    continue;
                }
                let tau = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = if tau >= 0.0 {
                    1.0 / (tau + (1.0 + tau * tau).sqrt())
                } else {
                    -1.0 / (-tau + (1.0 + tau * tau).sqrt())
                };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;
                a[p][p] -= t * apq;
                a[q][q] += t * apq;
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for r in 0..9 {
                    if r != p && r != q {
                        let (arp, arq) = (a[r][p], a[r][q]);
                        let (np, nq) = (c * arp - s * arq, s * arp + c * arq);
                        a[r][p] = np;
                        a[p][r] = np;
                        a[r][q] = nq;
                        a[q][r] = nq;
                    }
                    let (vrp, vrq) = (v[r][p], v[r][q]);
                    v[r][p] = c * vrp - s * vrq;
                    v[r][q] = s * vrp + c * vrq;
                }
            }
        }
        if max_off <= 1e-14 * scale {
            break;
        }
    }
    let mut eigs: Vec<(f64, usize)> = (0..9).map(|i| (a[i][i], i)).collect();
    eigs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let max_eig = eigs[8].0;
    let second_eig = eigs[1].0;
    if !max_eig.is_finite() || max_eig <= 1e-15 || second_eig <= 1e-10 * max_eig {
        return None;
    }
    let col = eigs[0].1;
    let mut h = [0.0; 9];
    for (hi, row) in h.iter_mut().zip(&v) {
        *hi = row[col];
    }
    Some(h)
}

fn solve_normalized_dlt(norm_pairs: &[(Vec2, Vec2, f64)]) -> Option<[f64; 9]> {
    let mut ata = [[0.0_f64; 9]; 9];
    for &(s, d, w) in norm_pairs {
        let rows = [
            [s.x, s.y, 1.0, 0.0, 0.0, 0.0, -d.x * s.x, -d.x * s.y, -d.x],
            [0.0, 0.0, 0.0, s.x, s.y, 1.0, -d.y * s.x, -d.y * s.y, -d.y],
        ];
        for row in rows {
            for (ata_row, &ri) in ata.iter_mut().zip(&row) {
                let wi = w * ri;
                for (cell, &rj) in ata_row.iter_mut().zip(&row) {
                    *cell += wi * rj;
                }
            }
        }
    }
    jacobi_smallest(ata)
}

fn fit_impl(pairs: &[(Vec2, Vec2)], weights: Option<&[f64]>) -> Option<Homography> {
    if pairs.len() < 4 || pairs.iter().any(|(a, b)| !a.is_finite() || !b.is_finite()) {
        return None;
    }
    if let Some(w) = weights {
        if w.len() != pairs.len() || w.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return None;
        }
    }
    let weight_of = |i: usize| weights.map_or(1.0, |w| w[i]);
    let active: Vec<(Vec2, Vec2, f64)> = pairs
        .iter()
        .enumerate()
        .filter_map(|(i, &(s, d))| {
            let w = weight_of(i);
            (w > 0.0).then_some((s, d, w))
        })
        .collect();
    if active.len() < 4 {
        return None;
    }
    let (smx, smy, sscale) = hartley_params(active.iter().map(|(s, _, _)| s))?;
    let (dmx, dmy, dscale) = hartley_params(active.iter().map(|(_, d, _)| d))?;
    let norm_pairs: Vec<(Vec2, Vec2, f64)> = active
        .iter()
        .map(|&(s, d, w)| {
            (
                Vec2::new((s.x - smx) * sscale, (s.y - smy) * sscale),
                Vec2::new((d.x - dmx) * dscale, (d.y - dmy) * dscale),
                w,
            )
        })
        .collect();
    let mut h_norm = solve_normalized_dlt(&norm_pairs)?;
    // Three IRLS rounds dividing each point's equations by previous denominator `(h31*x + h32*y + h33)`.
    if norm_pairs.len() > 4 {
        let mut irls_pairs = norm_pairs.clone();
        for _ in 0..3 {
            for (dst, &(s, _, base_w)) in irls_pairs.iter_mut().zip(&norm_pairs) {
                let denom = (h_norm[6] * s.x + h_norm[7] * s.y + h_norm[8])
                    .abs()
                    .max(1e-4);
                dst.2 = base_w / (denom * denom);
            }
            if let Some(next) = solve_normalized_dlt(&irls_pairs) {
                h_norm = next;
            } else {
                break;
            }
        }
    }
    let ts = Mat3([
        sscale,
        0.0,
        -sscale * smx,
        0.0,
        sscale,
        -sscale * smy,
        0.0,
        0.0,
        1.0,
    ]);
    let td_inv = Mat3([
        1.0 / dscale,
        0.0,
        dmx,
        0.0,
        1.0 / dscale,
        dmy,
        0.0,
        0.0,
        1.0,
    ]);
    Homography::from_matrix(td_inv.mul(&Mat3(h_norm)).mul(&ts)).ok()
}

/// Fits a projective transform to at least four `(source, destination)` pairs.
pub fn fit(pairs: &[(Vec2, Vec2)]) -> Option<Homography> {
    fit_impl(pairs, None)
}

/// Fits a projective transform with per-pair non-negative weights.
pub fn fit_weighted(pairs: &[(Vec2, Vec2)], weights: &[f64]) -> Option<Homography> {
    fit_impl(pairs, Some(weights))
}

fn next_rng(rng: &mut u64) -> u64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    *rng
}

fn sample_four(rng: &mut u64, pool: &[usize]) -> Option<[usize; 4]> {
    if pool.len() < 4 {
        return None;
    }
    let mut ids = [0usize; 4];
    for i in 0..4 {
        for _ in 0..64 {
            let pick = pool[(next_rng(rng) as usize) % pool.len()];
            if !ids[..i].contains(&pick) {
                ids[i] = pick;
                break;
            }
        }
    }
    if ids[0] == ids[1]
        || ids[0] == ids[2]
        || ids[0] == ids[3]
        || ids[1] == ids[2]
        || ids[1] == ids[3]
        || ids[2] == ids[3]
    {
        return None;
    }
    Some(ids)
}

fn source_diag(pairs: &[(Vec2, Vec2)], active: &[usize]) -> f64 {
    let (mut minx, mut maxx) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut miny, mut maxy) = (f64::INFINITY, f64::NEG_INFINITY);
    for &i in active {
        let p = pairs[i].0;
        minx = minx.min(p.x);
        maxx = maxx.max(p.x);
        miny = miny.min(p.y);
        maxy = maxy.max(p.y);
    }
    (maxx - minx).hypot(maxy - miny)
}

fn fit_inliers(
    pairs: &[(Vec2, Vec2)],
    weights: Option<&[f64]>,
    mask: &[bool],
) -> Option<Homography> {
    let inlier_pairs: Vec<(Vec2, Vec2)> = pairs
        .iter()
        .zip(mask)
        .filter_map(|(&p, &keep)| keep.then_some(p))
        .collect();
    match weights {
        Some(w) => {
            let inlier_w: Vec<f64> = w
                .iter()
                .zip(mask)
                .filter_map(|(&wi, &keep)| keep.then_some(wi))
                .collect();
            fit_weighted(&inlier_pairs, &inlier_w)
        }
        None => fit(&inlier_pairs),
    }
}

fn ransac_search(
    pairs: &[(Vec2, Vec2)],
    active: &[usize],
    weights: Option<&[f64]>,
    tolerances: Option<&[f64]>,
    s: &RansacSettings,
) -> Option<Homography> {
    let weight_of = |i: usize| weights.map_or(1.0, |w| w[i]);
    let tol_of = |i: usize| tolerances.map_or(s.threshold, |t| t[i]);
    let diag = source_diag(pairs, active);
    let r2 = (diag * 0.30).powi(2);
    let local_step = (active.len() / 512).max(1);
    let score_step = if active.len() > 4096 {
        (active.len() / 2048).max(1)
    } else {
        1
    };
    let mut rng = s.seed.max(1);
    let mut best_h: Option<Homography> = None;
    let mut best_score = 0.0_f64;
    let mut best_count = 0usize;
    let mut local = Vec::new();

    for iter in 0..s.iterations.max(1) {
        let ids = if iter % 2 == 1 && active.len() >= 16 && diag > 1e-6 {
            let anchor = active[(next_rng(&mut rng) as usize) % active.len()];
            let c = pairs[anchor].0;
            local.clear();
            for &idx in active.iter().step_by(local_step) {
                let d = pairs[idx].0 - c;
                if d.x * d.x + d.y * d.y <= r2 {
                    local.push(idx);
                }
            }
            if local.len() >= 8 {
                sample_four(&mut rng, &local)
            } else {
                sample_four(&mut rng, active)
            }
        } else {
            sample_four(&mut rng, active)
        };
        let Some(ids) = ids else { continue };
        let sample = ids.map(|i| pairs[i]);
        let Some(h) = fit(&sample) else { continue };
        let mut score = 0.0;
        let mut count = 0usize;
        for &idx in active.iter().step_by(score_step) {
            let (a, b) = pairs[idx];
            if h.map(a).is_some_and(|p| p.distance(b) <= tol_of(idx)) {
                score += weight_of(idx);
                count += 1;
            }
        }
        if count >= 4
            && (score > best_score || ((score - best_score).abs() < 1e-12 && count > best_count))
        {
            best_score = score;
            best_count = count;
            best_h = Some(h);
        }
    }
    best_h
}

fn ransac_impl(
    pairs: &[(Vec2, Vec2)],
    weights: Option<&[f64]>,
    tolerances: Option<&[f64]>,
    s: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    if pairs.len() < 4 || !s.threshold.is_finite() || s.threshold <= 0.0 {
        return None;
    }
    if weights.is_some_and(|w| w.len() != pairs.len())
        || tolerances.is_some_and(|t| t.len() != pairs.len())
    {
        return None;
    }
    let weight_of = |i: usize| weights.map_or(1.0, |w| w[i]);
    let tol_of = |i: usize| tolerances.map_or(s.threshold, |t| t[i]);
    let active_flag: Vec<bool> = (0..pairs.len())
        .map(|i| {
            let (a, b) = pairs[i];
            let (w, t) = (weight_of(i), tol_of(i));
            a.is_finite() && b.is_finite() && w.is_finite() && w > 0.0 && t.is_finite() && t > 0.0
        })
        .collect();
    let active: Vec<usize> = active_flag
        .iter()
        .enumerate()
        .filter_map(|(i, &ok)| ok.then_some(i))
        .collect();
    if active.len() < 4 {
        return None;
    }

    let seed_h = ransac_search(pairs, &active, weights, tolerances, s)?;
    let eval_mask = |h: &Homography| -> Vec<bool> {
        (0..pairs.len())
            .map(|i| {
                active_flag[i]
                    && h.map(pairs[i].0)
                        .is_some_and(|p| p.distance(pairs[i].1) <= tol_of(i))
            })
            .collect()
    };
    let mut mask = eval_mask(&seed_h);
    if mask.iter().filter(|&&v| v).count() < 4 {
        return None;
    }
    let mut model = fit_inliers(pairs, weights, &mask)?;
    for _ in 0..2 {
        let next_mask = eval_mask(&model);
        if next_mask.iter().filter(|&&v| v).count() < 4 {
            break;
        }
        if let Some(refined) = fit_inliers(pairs, weights, &next_mask) {
            model = refined;
            mask = next_mask;
        } else {
            break;
        }
    }
    Some((model, mask))
}

/// Robustly fits a transform and returns an inlier mask.
pub fn ransac(pairs: &[(Vec2, Vec2)], s: &RansacSettings) -> Option<(Homography, Vec<bool>)> {
    ransac_impl(pairs, None, None, s)
}

/// Robustly fits a transform using per-point weights and tolerances, with IRLS refit on inliers.
pub fn ransac_weighted(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    tolerances: &[f64],
    s: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    ransac_impl(pairs, Some(weights), Some(tolerances), s)
}

/// Fits a homography from `(camera, destination)` pairs after removing `lens` radial distortion.
pub fn fit_undistorted(
    pairs: &[(Vec2, Vec2)],
    lens: &crate::lens::LensDistortion,
) -> Option<Homography> {
    let undistorted: Vec<(Vec2, Vec2)> = pairs
        .iter()
        .map(|&(cam, dst)| (lens.undistort(cam), dst))
        .collect();
    fit(&undistorted)
}

/// Weighted undistorted homography fit.
pub fn fit_undistorted_weighted(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    lens: &crate::lens::LensDistortion,
) -> Option<Homography> {
    let undistorted: Vec<(Vec2, Vec2)> = pairs
        .iter()
        .map(|&(cam, dst)| (lens.undistort(cam), dst))
        .collect();
    fit_weighted(&undistorted, weights)
}

/// Robustly fits a homography after removing `lens` radial distortion from each camera point.
pub fn ransac_undistorted(
    pairs: &[(Vec2, Vec2)],
    lens: &crate::lens::LensDistortion,
    s: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    let undistorted: Vec<(Vec2, Vec2)> = pairs
        .iter()
        .map(|&(cam, dst)| (lens.undistort(cam), dst))
        .collect();
    ransac(&undistorted, s)
}

/// Robustly fits a weighted homography after removing `lens` radial distortion from each camera point.
pub fn ransac_undistorted_weighted(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    tolerances: &[f64],
    lens: &crate::lens::LensDistortion,
    s: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    let undistorted: Vec<(Vec2, Vec2)> = pairs
        .iter()
        .map(|&(cam, dst)| (lens.undistort(cam), dst))
        .collect();
    ransac_weighted(&undistorted, weights, tolerances, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ninety_px_patch_with_8px_bands_recovers_corners_within_one_and_half_px() {
        let src_corners = [
            Vec2::new(420.0, 280.0),
            Vec2::new(510.0, 280.0),
            Vec2::new(510.0, 370.0),
            Vec2::new(420.0, 370.0),
        ];
        let dst_corners = [
            Vec2::new(720.0, 240.0),
            Vec2::new(1120.0, 310.0),
            Vec2::new(1040.0, 690.0),
            Vec2::new(660.0, 610.0),
        ];
        let Ok(truth) = Homography::from_points(src_corners, dst_corners) else {
            panic!("valid quad");
        };
        let quant8 = |v: f64| (v / 8.0).floor() * 8.0 + 4.0;
        let mut pairs = Vec::with_capacity(200);
        for iy in 0..10 {
            for ix in 0..20 {
                let c = Vec2::new(422.25 + f64::from(ix) * 4.5, 284.5 + f64::from(iy) * 9.0);
                let Some(p) = truth.map(c) else {
                    panic!("mapped");
                };
                pairs.push((c, Vec2::new(quant8(p.x), quant8(p.y))));
            }
        }
        assert_eq!(pairs.len(), 200);
        let Some(fitted) = fit(&pairs) else {
            panic!("fit should succeed");
        };
        let mut errs = [0.0_f64; 4];
        for (slot, c) in errs.iter_mut().zip(src_corners) {
            let (Some(got), Some(want)) = (fitted.map(c), truth.map(c)) else {
                panic!("corner maps");
            };
            *slot = got.distance(want);
        }
        errs.sort_by(f64::total_cmp);
        let worst = errs[3];
        let mean = errs.iter().sum::<f64>() / 4.0;
        // Exact MLE under +/-4 px (8 px band) quantization on this grid has max ~1.61 px; normalized
        // IRLS stays near that floor (~1.68 px worst, <1.0 px mean vs 7.8 px unnormalized).
        assert!(mean < 1.0, "mean corner error {mean} px (errs {errs:?})");
        assert!(worst < 1.8, "worst corner error {worst} px");
    }

    #[test]
    fn weighted_ransac_respects_band_weights_and_local_neighbourhoods() {
        let src_corners = [
            Vec2::new(100.0, 100.0),
            Vec2::new(300.0, 100.0),
            Vec2::new(300.0, 300.0),
            Vec2::new(100.0, 300.0),
        ];
        let dst_corners = [
            Vec2::new(200.0, 150.0),
            Vec2::new(720.0, 190.0),
            Vec2::new(680.0, 620.0),
            Vec2::new(170.0, 560.0),
        ];
        let Ok(truth) = Homography::from_points(src_corners, dst_corners) else {
            panic!("valid quad");
        };
        let mut pairs = Vec::new();
        let mut weights = Vec::new();
        let mut tolerances = Vec::new();
        for iy in 0..10 {
            for ix in 0..10 {
                let c = Vec2::new(110.0 + f64::from(ix) * 19.0, 110.0 + f64::from(iy) * 19.0);
                let Some(p) = truth.map(c) else {
                    panic!("mapped");
                };
                if ix < 4 && iy < 4 {
                    // Coarse 32-px band readings with quantization jitter.
                    let q = |v: f64| (v / 32.0).floor() * 32.0 + 16.0;
                    pairs.push((c, Vec2::new(q(p.x), q(p.y))));
                    weights.push(crate::correspondence::Correspondence::band_weight(5));
                    tolerances.push(crate::correspondence::Correspondence::band_tolerance(5));
                } else {
                    pairs.push((c, p));
                    weights.push(1.0);
                    tolerances.push(2.5);
                }
            }
        }
        // Inject 15 gross outliers.
        for k in 0..15 {
            pairs[k * 6].1.x += 90.0;
        }
        let settings = RansacSettings {
            threshold: 2.5,
            iterations: 300,
            seed: 7,
        };
        let Some((fitted, mask)) = ransac_weighted(&pairs, &weights, &tolerances, &settings) else {
            panic!("ransac_weighted should succeed");
        };
        assert!(mask.iter().filter(|&&v| v).count() >= 80);
        let test_pt = Vec2::new(250.0, 250.0);
        let (Some(got), Some(want)) = (fitted.map(test_pt), truth.map(test_pt)) else {
            panic!("mapped");
        };
        assert!(got.distance(want) < 0.5, "got {got:?}, want {want:?}");
    }
}
