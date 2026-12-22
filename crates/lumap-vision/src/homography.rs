//! Homographies fitted to many point pairs: normalized weighted DLT with IRLS and RANSAC.
use lumap_core::geom::{Homography, Mat3, Vec2};
use serde::{Deserialize, Serialize};

mod parallax;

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

/// Smallest eigenvector of an `N x N` symmetric matrix via Jacobi rotations.
/// Returns `(min_eig, second_eig, max_eig, min_vec)`.
fn jacobi_smallest_n<const N: usize>(
    mut a: [[f64; N]; N],
    sweeps: usize,
) -> (f64, f64, f64, [f64; N]) {
    let mut v = [[0.0_f64; N]; N];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    let scale = (0..N).map(|i| a[i][i].abs()).sum::<f64>().max(1.0);
    for _ in 0..sweeps {
        let mut max_off = 0.0_f64;
        for p in 0..N {
            for q in (p + 1)..N {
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
                for r in 0..N {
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
    let mut eigs: [(f64, usize); N] = std::array::from_fn(|i| (a[i][i], i));
    eigs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let col = eigs[0].1;
    let vec = std::array::from_fn(|r| v[r][col]);
    (eigs[0].0, eigs[1].0, eigs[N - 1].0, vec)
}

/// Smallest right singular vector of weighted DLT equations via 9x9 symmetric Jacobi.
fn jacobi_smallest(a: &[[f64; 9]; 9]) -> Option<[f64; 9]> {
    let (_, second_eig, max_eig, vec) = jacobi_smallest_n(*a, 30);
    if !max_eig.is_finite() || max_eig <= 1e-15 || second_eig <= 1e-10 * max_eig {
        return None;
    }
    Some(vec)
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
    jacobi_smallest(&ata)
}

struct NormSetup {
    pairs: Vec<(Vec2, Vec2, f64)>,
    src: (f64, f64, f64),
    dst: (f64, f64, f64),
}

fn hartley_mat(mx: f64, my: f64, scale: f64) -> Mat3 {
    Mat3([
        scale,
        0.0,
        -scale * mx,
        0.0,
        scale,
        -scale * my,
        0.0,
        0.0,
        1.0,
    ])
}

fn normalized_active_pairs(
    pairs: &[(Vec2, Vec2)],
    weights: Option<&[f64]>,
    min_count: usize,
) -> Option<NormSetup> {
    if pairs.len() < min_count || pairs.iter().any(|(a, b)| !a.is_finite() || !b.is_finite()) {
        return None;
    }
    if let Some(w) = weights {
        if w.len() != pairs.len() || w.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return None;
        }
    }
    let active: Vec<(Vec2, Vec2, f64)> = pairs
        .iter()
        .enumerate()
        .filter_map(|(i, &(s, d))| {
            let w = weights.map_or(1.0, |ws| ws[i]);
            (w > 0.0).then_some((s, d, w))
        })
        .collect();
    if active.len() < min_count {
        return None;
    }
    let src = hartley_params(active.iter().map(|(s, _, _)| s))?;
    let dst = hartley_params(active.iter().map(|(_, d, _)| d))?;
    let norm = active
        .iter()
        .map(|&(s, d, w)| {
            (
                Vec2::new((s.x - src.0) * src.2, (s.y - src.1) * src.2),
                Vec2::new((d.x - dst.0) * dst.2, (d.y - dst.1) * dst.2),
                w,
            )
        })
        .collect();
    Some(NormSetup {
        pairs: norm,
        src,
        dst,
    })
}

fn fit_impl(pairs: &[(Vec2, Vec2)], weights: Option<&[f64]>) -> Option<Homography> {
    let setup = normalized_active_pairs(pairs, weights, 4)?;
    let norm_pairs = setup.pairs;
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
    let ts = hartley_mat(setup.src.0, setup.src.1, setup.src.2);
    let (dmx, dmy, dscale) = setup.dst;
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

pub(crate) fn next_rng(rng: &mut u64) -> u64 {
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

fn undistort_pairs(
    pairs: &[(Vec2, Vec2)],
    lens: &crate::lens::LensDistortion,
) -> Vec<(Vec2, Vec2)> {
    pairs
        .iter()
        .map(|&(cam, dst)| (lens.undistort(cam), dst))
        .collect()
}

/// Fits a homography from `(camera, destination)` pairs after removing `lens` radial distortion.
pub fn fit_undistorted(
    pairs: &[(Vec2, Vec2)],
    lens: &crate::lens::LensDistortion,
) -> Option<Homography> {
    fit(&undistort_pairs(pairs, lens))
}

/// Weighted undistorted homography fit.
pub fn fit_undistorted_weighted(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    lens: &crate::lens::LensDistortion,
) -> Option<Homography> {
    fit_weighted(&undistort_pairs(pairs, lens), weights)
}

/// Robustly fits a homography after removing `lens` radial distortion from each camera point.
pub fn ransac_undistorted(
    pairs: &[(Vec2, Vec2)],
    lens: &crate::lens::LensDistortion,
    s: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    ransac(&undistort_pairs(pairs, lens), s)
}

/// Robustly fits a weighted homography after removing `lens` radial distortion from each camera point.
pub fn ransac_undistorted_weighted(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    tolerances: &[f64],
    lens: &crate::lens::LensDistortion,
    s: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    ransac_weighted(&undistort_pairs(pairs, lens), weights, tolerances, s)
}

/// Fitted two-view epipolar rule (`Y^T F X = 0`) between undistorted camera pixels `X`
/// and projector pixels `Y`, with camera epipole `e` and reference matrix `S = -[e]_x F`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TwoViewRule {
    /// Rank-2 fundamental matrix mapping undistorted camera pixels to projector epipolar lines.
    pub f: [f64; 9],
    /// Unit camera epipole in projector homogeneous coordinates (`e^T F = 0`).
    pub e: [f64; 3],
    /// Reference matrix `S = -[e]_x F` satisfying `[e]_x S = F`.
    pub s: [f64; 9],
    /// Median perpendicular distance of clean fine readings from their epipolar lines (projector px).
    pub median_err_px: f64,
    /// Median epipolar distance in units of per-reading `sigma`.
    pub median_sigma: f64,
    /// Share of fine spatial cells lying off the dominant plane by more than `3 * sigma`.
    pub off_plane_fraction: f64,
    /// Share of active fine readings flagged as misreads (`> 3 * sigma` off their line).
    pub misread_fraction: f64,
    /// Number of active fine readings used to refine and verify the rule.
    pub samples: usize,
}

/// Depth-relief value and uncertainty derived from [`TwoViewRule`] for one correspondence reading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadingRelief {
    /// Projective depth relief scalar `k` (`Y ~ S X + k e`), linear on every flat 3-D plane.
    pub k: f64,
    /// Sensitivity `|dk / d_proj_px|` along the epipolar line.
    pub g: f64,
    /// 1-sigma uncertainty of `k` (`g * band_sigma`).
    pub error: f64,
    /// Signed perpendicular distance to the epipolar line in projector pixels.
    pub line_err_px: f64,
    /// True when `|line_err_px| > 3 * band_sigma` (likely bounce or stripe misread).
    pub misread: bool,
}

fn norm3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot3(v, v).sqrt();
    (len.is_finite() && len >= 1e-12).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

/// Fits a rank-2 fundamental matrix `(F, e, S)` to at least 8 weighted `(cam_undist, proj)` pairs.
pub fn fit_fundamental_weighted(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
) -> Option<([f64; 9], [f64; 3], [f64; 9])> {
    let setup = normalized_active_pairs(pairs, Some(weights), 8)?;
    let f_norm = solve_fundamental_dlt(&setup.pairs)?;
    let (f2_norm, e_norm) = enforce_rank2_and_epipole(f_norm)?;
    let ts = hartley_mat(setup.src.0, setup.src.1, setup.src.2);
    let (dmx, dmy, dscale) = setup.dst;
    let tp = hartley_mat(dmx, dmy, dscale).0;
    let tp_t = Mat3([
        tp[0], tp[3], tp[6], tp[1], tp[4], tp[7], tp[2], tp[5], tp[8],
    ]);
    let f_raw = tp_t.mul(&Mat3(f2_norm)).mul(&ts).0;
    let fn_norm = f_raw.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !fn_norm.is_finite() || fn_norm < 1e-12 {
        return None;
    }
    let f = f_raw.map(|v| v / fn_norm);
    let e = norm3([
        e_norm[0] / dscale + dmx * e_norm[2],
        e_norm[1] / dscale + dmy * e_norm[2],
        e_norm[2],
    ])?;
    Some((f, e, s_from_ef(e, &f)))
}

pub(crate) fn mul3v(m: &[f64; 9], v: [f64; 3]) -> [f64; 3] {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}
pub(crate) fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Fits linear relief plane `k = m0 * x + m1 * y + m2` to `(cam_undist, k)` samples.
pub fn fit_relief_plane(pts: &[(Vec2, f64)]) -> Option<[f64; 3]> {
    if pts.len() < 3 {
        return None;
    }
    let (mut ata, mut atb) = ([0.0_f64; 9], [0.0_f64; 3]);
    for &(p, k) in pts {
        let v = [p.x, p.y, 1.0];
        for r in 0..3 {
            atb[r] += v[r] * k;
            for c in 0..3 {
                ata[r * 3 + c] += v[r] * v[c];
            }
        }
    }
    let inv = Mat3(ata).inverse()?;
    Some(mul3v(&inv.0, atb))
}

fn enforce_rank2_and_epipole(f: [f64; 9]) -> Option<([f64; 9], [f64; 3])> {
    let mut fft = [[0.0_f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            fft[r][c] = (0..3).map(|k| f[r * 3 + k] * f[c * 3 + k]).sum();
        }
    }
    let (_, _, _, e_raw) = jacobi_smallest_n(fft, 20);
    let len = dot3(e_raw, e_raw).sqrt();
    if !len.is_finite() || len < 1e-12 {
        return None;
    }
    let e = [e_raw[0] / len, e_raw[1] / len, e_raw[2] / len];
    let et_f = [
        e[0] * f[0] + e[1] * f[3] + e[2] * f[6],
        e[0] * f[1] + e[1] * f[4] + e[2] * f[7],
        e[0] * f[2] + e[1] * f[5] + e[2] * f[8],
    ];
    let mut f2 = [0.0_f64; 9];
    for r in 0..3 {
        for c in 0..3 {
            f2[r * 3 + c] = f[r * 3 + c] - e[r] * et_f[c];
        }
    }
    let fn_norm = f2.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !fn_norm.is_finite() || fn_norm < 1e-12 {
        return None;
    }
    for v in &mut f2 {
        *v /= fn_norm;
    }
    Some((f2, e))
}

fn s_from_ef(e: [f64; 3], f: &[f64; 9]) -> [f64; 9] {
    let neg_skew_e = Mat3([0.0, e[2], -e[1], -e[2], 0.0, e[0], e[1], -e[0], 0.0]);
    neg_skew_e.mul(&Mat3(*f)).0
}

impl TwoViewRule {
    /// Rebuilds `e` and `S` from a stored rank-2 fundamental matrix `f` and summary metrics.
    pub fn from_matrix(
        f: [f64; 9],
        median_err_px: f64,
        median_sigma: f64,
        off_plane_fraction: f64,
        misread_fraction: f64,
        samples: usize,
    ) -> Option<Self> {
        if !f.iter().all(|v| v.is_finite()) {
            return None;
        }
        let (f2, e) = enforce_rank2_and_epipole(f)?;
        let s = s_from_ef(e, &f2);
        Some(Self {
            f: f2,
            e,
            s,
            median_err_px,
            median_sigma,
            off_plane_fraction,
            misread_fraction,
            samples,
        })
    }

    /// Signed perpendicular distance from `proj` to the epipolar line `F * cam_undist` (projector px).
    pub fn epipolar_error_px(&self, cam_undist: Vec2, proj: Vec2) -> Option<f64> {
        if !cam_undist.is_finite() || !proj.is_finite() {
            return None;
        }
        let l = mul3v(&self.f, [cam_undist.x, cam_undist.y, 1.0]);
        let g = l[0].hypot(l[1]);
        (g.is_finite() && g > 1e-12).then(|| (l[0] * proj.x + l[1] * proj.y + l[2]) / g)
    }

    /// Converts one `(cam_undist, proj)` reading with `band` into projective relief `k` and error `g`.
    pub fn relief(&self, cam_undist: Vec2, proj: Vec2, band: u8) -> Option<ReadingRelief> {
        if !cam_undist.is_finite() || !proj.is_finite() {
            return None;
        }
        let x = [cam_undist.x, cam_undist.y, 1.0];
        let l = mul3v(&self.f, x);
        let nl = l[0].hypot(l[1]);
        if !nl.is_finite() || nl < 1e-12 {
            return None;
        }
        let line_err_px = (l[0] * proj.x + l[1] * proj.y + l[2]) / nl;
        let y_line = [
            proj.x - line_err_px * l[0] / nl,
            proj.y - line_err_px * l[1] / nl,
            1.0,
        ];
        let sx = mul3v(&self.s, x);
        let w = cross3(self.e, y_line);
        let w2 = dot3(w, w);
        if !w2.is_finite() || w2 < 1e-24 {
            return None;
        }
        let k = dot3(cross3(y_line, sx), w) / w2;
        let lambda = sx[2] + k * self.e[2];
        let u = [-l[1] / nl, l[0] / nl, 0.0];
        let uy = cross3(u, y_line);
        let g = (lambda.abs() * dot3(uy, uy).sqrt() / w2.sqrt()).max(1e-12);
        let sigma_p = crate::correspondence::Correspondence::band_sigma(band);
        Some(ReadingRelief {
            k,
            g,
            error: g * sigma_p,
            line_err_px,
            misread: line_err_px.abs() > 3.0 * sigma_p,
        })
    }
}

fn solve_fundamental_dlt(norm_pairs: &[(Vec2, Vec2, f64)]) -> Option<[f64; 9]> {
    let mut ata = [[0.0_f64; 9]; 9];
    for &(s, d, w) in norm_pairs {
        let row = [
            d.x * s.x,
            d.x * s.y,
            d.x,
            d.y * s.x,
            d.y * s.y,
            d.y,
            s.x,
            s.y,
            1.0,
        ];
        for (ata_row, &ri) in ata.iter_mut().zip(&row) {
            let wi = w * ri;
            for (cell, &rj) in ata_row.iter_mut().zip(&row) {
                *cell += wi * rj;
            }
        }
    }
    jacobi_smallest(&ata)
}

pub(crate) fn line_residual_and_grad(f: &[f64; 9], cam: Vec2, proj: Vec2) -> Option<(f64, f64)> {
    let l = mul3v(f, [cam.x, cam.y, 1.0]);
    let g = l[0].hypot(l[1]);
    (g.is_finite() && g > 1e-12).then(|| ((l[0] * proj.x + l[1] * proj.y + l[2]) / g, g))
}

pub(crate) fn capped_epipolar_loss(
    cam: &[Vec2],
    proj: &[Vec2],
    sigmas: &[f64],
    indices: &[usize],
    f: &[f64; 9],
    cap_sigma: f64,
) -> (f64, usize) {
    let cap2 = cap_sigma * cap_sigma;
    let (mut sum, mut inliers) = (0.0, 0usize);
    for &i in indices {
        let u2 = line_residual_and_grad(f, cam[i], proj[i])
            .map_or(cap2, |(err, _)| (err / sigmas[i]).powi(2));
        if u2 <= cap2 {
            inliers += 1;
            sum += u2;
        } else {
            sum += cap2;
        }
    }
    (sum / indices.len().max(1) as f64, inliers)
}

pub(crate) fn canonicalize_rule(
    cam: &[Vec2],
    proj: &[Vec2],
    (mut f, e, mut s): ([f64; 9], [f64; 3], [f64; 9]),
) -> ([f64; 9], [f64; 3], [f64; 9]) {
    let (mut pos, mut neg) = (0usize, 0usize);
    for i in (0..cam.len()).step_by(cam.len().div_ceil(128).max(1)) {
        let sx = mul3v(&s, [cam[i].x, cam[i].y, 1.0]);
        let y = [proj[i].x, proj[i].y, 1.0];
        let w = cross3(e, y);
        let w2 = dot3(w, w);
        if w2 > 1e-18 {
            let k = dot3(cross3(y, sx), w) / w2;
            if sx[2] + k * e[2] > 0.0 {
                pos += 1;
            } else {
                neg += 1;
            }
        }
    }
    if neg > pos {
        for v in &mut f {
            *v = -*v;
        }
        for v in &mut s {
            *v = -*v;
        }
    }
    (f, e, s)
}

pub(crate) fn fit_fundamental_on_mask(
    cam: &[Vec2],
    proj: &[Vec2],
    sigmas: &[f64],
    mask: &[bool],
    ref_f: &[f64; 9],
) -> Option<([f64; 9], f64)> {
    let mut sub_pairs = Vec::new();
    let mut weights = Vec::new();
    let mut sub_idx = Vec::new();
    for (i, &keep) in mask.iter().enumerate() {
        if !keep {
            continue;
        }
        let (_, g) = line_residual_and_grad(ref_f, cam[i], proj[i])?;
        let denom = (sigmas[i] * g).max(1e-6);
        sub_pairs.push((cam[i], proj[i]));
        weights.push(1.0 / (denom * denom));
        sub_idx.push(i);
    }
    let (f, _, _) = fit_fundamental_weighted(&sub_pairs, &weights)?;
    let mut rss = 0.0;
    for i in sub_idx {
        let (err, _) = line_residual_and_grad(&f, cam[i], proj[i])?;
        rss += (err / sigmas[i]).powi(2);
    }
    Some((f, rss))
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

    #[test]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    fn fundamental_fit_gives_linear_relief_on_each_plane() {
        let p_cam = [0.45_f64, 0.05, 0.0];
        let (f_cam, f_proj, cw, ch) = (320.0_f64, 520.0_f64, 320.0_f64, 180.0_f64);
        let mut pairs = Vec::new();
        let mut weights = Vec::new();
        let mut front_pts = Vec::new();
        for gy in 0..10 {
            for gx in 0..12 {
                let cx = 30.0 + f64::from(gx) * 24.0;
                let cy = 20.0 + f64::from(gy) * 15.0;
                let in_box = (4..8).contains(&gx) && (3..7).contains(&gy);
                let z = if in_box { 1.8 } else { 3.0 };
                let wx = p_cam[0] + (cx - cw * 0.5) * z / f_cam;
                let wy = p_cam[1] - (cy - ch * 0.5) * z / f_cam;
                let p = Vec2::new(320.0 + f_proj * wx / z, 180.0 - f_proj * wy / z);
                pairs.push((Vec2::new(cx, cy), p));
                weights.push(1.0);
                if in_box {
                    front_pts.push((Vec2::new(cx, cy), p));
                }
            }
        }
        let (f, e, _) = fit_fundamental_weighted(&pairs, &weights).expect("fundamental fit");
        for c in 0..3 {
            let prod = e[0] * f[c] + e[1] * f[3 + c] + e[2] * f[6 + c];
            assert!(prod.abs() < 1e-10, "e^T F != 0: {prod}");
        }
        let rule = TwoViewRule::from_matrix(f, 0.0, 0.0, 0.2, 0.0, pairs.len()).unwrap();
        let front_k: Vec<_> = front_pts
            .iter()
            .map(|&(c, p)| (c, rule.relief(c, p, 0).unwrap().k))
            .collect();
        let m = fit_relief_plane(&front_k).expect("plane fit");
        let max_res = front_k
            .iter()
            .map(|&(c, k)| (k - (m[0] * c.x + m[1] * c.y + m[2])).abs())
            .fold(0.0_f64, f64::max);
        assert!(max_res < 1e-6, "plane relief residual {max_res}");
    }
}
