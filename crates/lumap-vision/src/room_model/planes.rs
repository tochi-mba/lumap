//! Same-line Bayesian merging, per-plane squareness, and shared-crease homographies
//! (`H_G = H_F + e l^T`) for `room_model` (`one-solve-for-the-whole-room`).

use super::lines::LineObservation;
use super::rules::angle_diff_deg;
use std::f64::consts::{FRAC_PI_2, PI};

/// Maximum perpendicular gap (pixels) to test merging two line pieces into one unknown.
pub const SAME_LINE_DIST_PX: f64 = 3.0;
/// Maximum angular difference (degrees) to test merging two line pieces into one unknown.
pub const SAME_LINE_ANGLE_DEG: f64 = 1.0;
/// Plain-English warning when two close edges could not be safely merged.
pub const CHECK_CLOSE_EDGES_MSG: &str = "Check this side: two edges are close together here";
/// Plain-English warning when a face has fewer than three good lines.
pub const GUESS_FACE_MSG: &str = "A guess: drag the corners if it is off";

/// Outcome of testing whether two edge pieces belong to the same room line.
#[derive(Debug, Clone, PartialEq)]
pub struct SameLineDecision {
    /// First line index.
    pub a: usize,
    /// Second line index.
    pub b: usize,
    /// `true` when the Bayesian rule (`delta_chi2 < 2 * ln(n)`) merged them into one line.
    pub merged: bool,
    /// Increase in weighted squared misfit from merging.
    pub delta_chi2: f64,
    /// Bayesian threshold `2 * ln(n)`.
    pub threshold: f64,
    /// Optional plain-English note (e.g. [`CHECK_CLOSE_EDGES_MSG`]) when kept separate.
    pub note: Option<&'static str>,
}

/// Evaluates the Bayesian same-line rule for two sets of observations.
///
/// Merges when within [`SAME_LINE_DIST_PX`] and [`SAME_LINE_ANGLE_DEG`] and the increase in
/// squared misfit (in units of point sigma) is less than `2 * ln(n)`.
#[must_use]
pub fn should_merge_same_line(
    a_idx: usize,
    b_idx: usize,
    obs_a: &[LineObservation],
    obs_b: &[LineObservation],
) -> SameLineDecision {
    let n = obs_a.len() + obs_b.len();
    let threshold = if n >= 2 { 2.0 * (n as f64).ln() } else { 0.0 };
    let (Some((ta, ra, chi_a)), Some((tb, rb, chi_b))) = (fit_line(obs_a), fit_line(obs_b)) else {
        return SameLineDecision {
            a: a_idx,
            b: b_idx,
            merged: false,
            delta_chi2: 0.0,
            threshold,
            note: Some(CHECK_CLOSE_EDGES_MSG),
        };
    };
    let ang_deg = angle_diff_deg(ta, tb);
    let mid_b = mean_xy(obs_b);
    let (sa, ca) = ta.sin_cos();
    let dist_px = (mid_b[0] * ca + mid_b[1] * sa - ra).abs();

    let mut both = Vec::with_capacity(n);
    both.extend_from_slice(obs_a);
    both.extend_from_slice(obs_b);
    let chi_both = fit_line(&both).map_or(f64::INFINITY, |(_, _, c)| c);
    let delta_chi2 = (chi_both - (chi_a + chi_b)).max(0.0);

    let close = ang_deg <= SAME_LINE_ANGLE_DEG && dist_px <= SAME_LINE_DIST_PX;
    let merged = close && n >= 2 && delta_chi2 < threshold;
    let close_unmerged = !merged && ang_deg <= 2.0 * SAME_LINE_ANGLE_DEG && dist_px <= 8.0;
    let _ = rb;
    SameLineDecision {
        a: a_idx,
        b: b_idx,
        merged,
        delta_chi2,
        threshold,
        note: close_unmerged.then_some(CHECK_CLOSE_EDGES_MSG),
    }
}

/// Checks whether two vanishing directions `(v1, v2)` on a plane are square for focal length
/// `f_px` (measured from the picture centre): `v1x v2x + v1y v2y + f^2 v1z v2z = 0`.
#[must_use]
pub fn directions_are_square_f(v1: [f64; 3], v2: [f64; 3], f_px: f64, tol: f64) -> bool {
    if !f_px.is_finite() || f_px <= 0.0 {
        return false;
    }
    let dot = v1[0] * v2[0] + v1[1] * v2[1] + f_px * f_px * v1[2] * v2[2];
    let n1 = (v1[0] * v1[0] + v1[1] * v1[1] + f_px * f_px * v1[2] * v1[2]).sqrt();
    let n2 = (v2[0] * v2[0] + v2[1] * v2[1] + f_px * f_px * v2[2] * v2[2]).sqrt();
    if n1 < 1e-9 || n2 < 1e-9 {
        return false;
    }
    (dot / (n1 * n2)).abs() <= tol.max(0.0)
}

/// Applies a row-major `3 x 3` homography `h` to a 2D point `[x, y]`.
#[must_use]
pub fn project_homography(h: &[f64; 9], p: [f64; 2]) -> Option<[f64; 2]> {
    let x = h[0] * p[0] + h[1] * p[1] + h[2];
    let y = h[3] * p[0] + h[4] * p[1] + h[5];
    let w = h[6] * p[0] + h[7] * p[1] + h[8];
    if !w.is_finite() || w.abs() < 1e-12 {
        return None;
    }
    let out = [x / w, y / w];
    (out[0].is_finite() && out[1].is_finite()).then_some(out)
}

/// Builds `H_G = H_F + e * l^T` from a parent homography `h_f`, epipole vector `e`, and crease
/// line `l = [a, b, c]` (`l . [x, y, 1] = 0`).
///
/// Every point on the crease maps to the exact same projector coordinates under `H_F` and `H_G`.
#[must_use]
pub fn compose_shared_homography(h_f: &[f64; 9], e: [f64; 3], l: [f64; 3]) -> [f64; 9] {
    [
        h_f[0] + e[0] * l[0],
        h_f[1] + e[0] * l[1],
        h_f[2] + e[0] * l[2],
        h_f[3] + e[1] * l[0],
        h_f[4] + e[1] * l[1],
        h_f[5] + e[1] * l[2],
        h_f[6] + e[2] * l[0],
        h_f[7] + e[2] * l[1],
        h_f[8] + e[2] * l[2],
    ]
}

/// Solves for the 3-number epipole vector `e` in `H_G = H_F + e * l^T` given correspondences
/// `(cam_xy, proj_xy)` on joined face `G`.
///
/// On the crease `l . [x, y, 1] = 0`, `H_G` agrees identically with `H_F`.
#[must_use]
pub fn shared_edge_homography(
    h_f: &[f64; 9],
    crease: [f64; 3],
    samples: &[([f64; 2], [f64; 2])],
) -> Option<[f64; 9]> {
    let mut ata = [[0.0_f64; 3]; 3];
    let mut atb = [0.0_f64; 3];
    let mut used = 0usize;
    for &(cam, proj) in samples {
        let s = crease[0] * cam[0] + crease[1] * cam[1] + crease[2];
        if !s.is_finite() || s.abs() < 1e-6 {
            continue;
        }
        let fx = h_f[0] * cam[0] + h_f[1] * cam[1] + h_f[2];
        let fy = h_f[3] * cam[0] + h_f[4] * cam[1] + h_f[5];
        let fw = h_f[6] * cam[0] + h_f[7] * cam[1] + h_f[8];
        let (u, v) = (proj[0], proj[1]);
        // Equation 1: s * e0 - u * s * e2 = u * fw - fx
        let r1 = [s, 0.0, -u * s];
        let b1 = u * fw - fx;
        // Equation 2: s * e1 - v * s * e2 = v * fw - fy
        let r2 = [0.0, s, -v * s];
        let b2 = v * fw - fy;
        accumulate_3x3(&mut ata, &mut atb, r1, b1);
        accumulate_3x3(&mut ata, &mut atb, r2, b2);
        used += 1;
    }
    if used < 2 {
        return None;
    }
    for (d, row) in ata.iter_mut().enumerate() {
        row[d] += 1e-8;
    }
    let e = solve_3x3(ata, atb)?;
    Some(compose_shared_homography(h_f, e, crease))
}

/// One-parameter variant when camera epipole direction `e_dir` is known: solves only for its
/// scalar length `alpha` in `H_G = H_F + (alpha * e_dir) * l^T`.
#[must_use]
pub fn shared_edge_homography_along_epipole(
    h_f: &[f64; 9],
    crease: [f64; 3],
    e_dir: [f64; 3],
    samples: &[([f64; 2], [f64; 2])],
) -> Option<[f64; 9]> {
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for &(cam, proj) in samples {
        let s = crease[0] * cam[0] + crease[1] * cam[1] + crease[2];
        if !s.is_finite() || s.abs() < 1e-6 {
            continue;
        }
        let fx = h_f[0] * cam[0] + h_f[1] * cam[1] + h_f[2];
        let fy = h_f[3] * cam[0] + h_f[4] * cam[1] + h_f[5];
        let fw = h_f[6] * cam[0] + h_f[7] * cam[1] + h_f[8];
        let (u, v) = (proj[0], proj[1]);
        let a1 = s * (e_dir[0] - u * e_dir[2]);
        let b1 = u * fw - fx;
        let a2 = s * (e_dir[1] - v * e_dir[2]);
        let b2 = v * fw - fy;
        num += a1 * b1 + a2 * b2;
        den += a1 * a1 + a2 * a2;
    }
    if !den.is_finite() || den < 1e-12 {
        return None;
    }
    let alpha = num / den;
    let e = [e_dir[0] * alpha, e_dir[1] * alpha, e_dir[2] * alpha];
    Some(compose_shared_homography(h_f, e, crease))
}

/// Carries a depth-step edge defined by two camera endpoints on the front object through the
/// front object's own homography so the object outline and wall cut share the exact same line.
#[must_use]
pub fn carry_step_edge_line(front_h: &[f64; 9], edge_ends: [[f64; 2]; 2]) -> Option<[[f64; 2]; 2]> {
    let p0 = project_homography(front_h, edge_ends[0])?;
    let p1 = project_homography(front_h, edge_ends[1])?;
    Some([p0, p1])
}

fn accumulate_3x3(ata: &mut [[f64; 3]; 3], atb: &mut [f64; 3], row: [f64; 3], rhs: f64) {
    for r in 0..3 {
        atb[r] += row[r] * rhs;
        for c in 0..3 {
            ata[r][c] += row[r] * row[c];
        }
    }
}

fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot = col;
        let mut best = a[col][col].abs();
        for (row, coefficients) in a.iter().enumerate().skip(col + 1) {
            let v = coefficients[col].abs();
            if v > best {
                best = v;
                pivot = row;
            }
        }
        if best < 1e-12 || !best.is_finite() {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let coefficients = a[col];
        let pivot_value = b[col];
        let diag = coefficients[col];
        for (row, value) in a.iter_mut().zip(&mut b).skip(col + 1) {
            let factor = row[col] / diag;
            for (coefficient, pivot_coefficient) in row.iter_mut().zip(coefficients).skip(col + 1) {
                *coefficient -= factor * pivot_coefficient;
            }
            *value -= factor * pivot_value;
        }
    }
    let mut x = [0.0_f64; 3];
    for row in (0..3).rev() {
        let mut s = b[row];
        for k in (row + 1)..3 {
            s -= a[row][k] * x[k];
        }
        x[row] = s / a[row][row];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

fn mean_xy(obs: &[LineObservation]) -> [f64; 2] {
    if obs.is_empty() {
        return [0.0, 0.0];
    }
    let (sx, sy) = obs
        .iter()
        .fold((0.0_f64, 0.0_f64), |(ax, ay), o| (ax + o.x, ay + o.y));
    let n = obs.len() as f64;
    [sx / n, sy / n]
}

fn fit_line(obs: &[LineObservation]) -> Option<(f64, f64, f64)> {
    if obs.len() < 2 {
        return None;
    }
    let mut sw = 0.0_f64;
    let (mut mx, mut my) = (0.0_f64, 0.0_f64);
    for o in obs {
        let s = o.sigma_px.max(0.3);
        let w = 1.0 / (s * s);
        sw += w;
        mx += w * o.x;
        my += w * o.y;
    }
    if sw <= 0.0 {
        return None;
    }
    mx /= sw;
    my /= sw;
    let (mut sxx, mut sxy, mut syy) = (0.0_f64, 0.0_f64, 0.0_f64);
    for o in obs {
        let s = o.sigma_px.max(0.3);
        let w = 1.0 / (s * s);
        let (dx, dy) = (o.x - mx, o.y - my);
        sxx += w * dx * dx;
        sxy += w * dx * dy;
        syy += w * dy * dy;
    }
    // Smallest eigenvector of the 2x2 covariance is perpendicular to the tangent angle.
    let theta = (0.5 * (2.0 * sxy).atan2(sxx - syy) + FRAC_PI_2).rem_euclid(PI);
    let (st, ct) = theta.sin_cos();
    let rho = mx * ct + my * st;
    let mut chi2 = 0.0_f64;
    for o in obs {
        let s = o.sigma_px.max(0.3);
        let d = o.x * ct + o.y * st - rho;
        chi2 += (d * d) / (s * s);
    }
    Some((theta, rho, chi2))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn horiz(line: usize, y: f64, n: usize, sigma: f64) -> Vec<LineObservation> {
        (0..n)
            .map(|i| LineObservation {
                line,
                x: f64::from(i as u32) * 10.0,
                y,
                sigma_px: sigma,
            })
            .collect()
    }

    #[test]
    fn bayesian_same_line_merges_collinear_and_rejects_door_frame_6px_apart() {
        let a = horiz(0, 100.0, 12, 0.5);
        let b = horiz(1, 100.2, 12, 0.5);
        let d_merge = should_merge_same_line(0, 1, &a, &b);
        assert!(d_merge.merged, "{d_merge:?}");

        let frame = horiz(2, 106.0, 12, 0.5);
        let d_sep = should_merge_same_line(0, 2, &a, &frame);
        assert!(!d_sep.merged, "{d_sep:?}");
        assert_eq!(d_sep.note, Some(CHECK_CLOSE_EDGES_MSG));
    }

    #[test]
    fn shared_edge_homography_preserves_crease_identically_and_recovers_1param_epipole() {
        let h_f = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let crease = [1.0, 0.0, -50.0]; // Vertical crease x = 50.
        let true_e = [0.25, -0.1, 0.001];
        let h_g_true = compose_shared_homography(&h_f, true_e, crease);

        let samples: Vec<([f64; 2], [f64; 2])> =
            [[80.0, 20.0], [110.0, 60.0], [90.0, 120.0], [140.0, 100.0]]
                .into_iter()
                .map(|cam| (cam, project_homography(&h_g_true, cam).unwrap()))
                .collect();

        let h_g = shared_edge_homography(&h_f, crease, &samples).unwrap();
        // On crease x = 50, H_F and H_G map identically.
        for y in [0.0, 50.0, 150.0] {
            let pf = project_homography(&h_f, [50.0, y]).unwrap();
            let pg = project_homography(&h_g, [50.0, y]).unwrap();
            assert!((pf[0] - pg[0]).abs() < 1e-12);
            assert!((pf[1] - pg[1]).abs() < 1e-12);
        }
        // Away from crease, recovered H_G matches truth.
        let got = project_homography(&h_g, [120.0, 80.0]).unwrap();
        let want = project_homography(&h_g_true, [120.0, 80.0]).unwrap();
        assert!((got[0] - want[0]).abs() < 1e-4);
        assert!((got[1] - want[1]).abs() < 1e-4);

        // One-parameter known-epipole recovery works even from 1 reading.
        let h_g_1 =
            shared_edge_homography_along_epipole(&h_f, crease, true_e, &samples[..1]).unwrap();
        let got1 = project_homography(&h_g_1, [120.0, 80.0]).unwrap();
        assert!((got1[0] - want[0]).abs() < 1e-4);
        assert!((got1[1] - want[1]).abs() < 1e-4);

        // Step-edge carrier produces exact endpoints through front H.
        let carried = carry_step_edge_line(&h_f, [[10.0, 20.0], [10.0, 90.0]]).unwrap();
        assert_eq!(carried, [[10.0, 20.0], [10.0, 90.0]]);

        // Per-plane squareness check.
        assert!(directions_are_square_f(
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            800.0,
            1e-6
        ));
        assert!(!directions_are_square_f(
            [1.0, 0.2, 0.0],
            [1.0, 0.3, 0.0],
            800.0,
            0.01
        ));
    }
}
