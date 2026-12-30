//! Joint Cauchy-loss refinement of an upgraded un-pinholed 3x3 projector matrix, epipole, and
//! room planes (`Y ~ M r + (n_i . r) e`).
//!
//! Uses iteratively reweighted Levenberg-Marquardt with Cauchy weights `1 / (1 + (r / scale)^2)`
//! (corresponding to `log(1 + r^2 / 9)` at the final scale), narrowing smoothly across
//! `100 -> 30 -> 10 -> 3` projector pixels so outliers lose influence while inliers converge.

use crate::depth::{dot3, len3, norm3};
use lumap_core::geom::Vec2;

/// Narrowing Cauchy scale schedule in projector pixels.
pub const CAUCHY_SCALES_PX: [f64; 4] = [100.0, 30.0, 10.0, 3.0];
/// Maximum inner LM iterations per scale stage.
const ITERS_PER_SCALE: usize = 12;
/// Weak right-angle vote standard deviation (degrees).
const ORTHO_SIGMA_DEG: f64 = 1.0;
/// Drop right-angle vote if angle departs from 90 degrees by more than this (degrees).
const ORTHO_DROP_DEG: f64 = 3.0;

/// One correspondence reading assigned to a flat face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolishReading {
    /// Undistorted camera ray `K_cam^-1 [u, v, 1]`.
    pub ray: [f64; 3],
    /// Observed projector pixel `(x, y)`.
    pub proj: Vec2,
    /// Face index in `normals`.
    pub face: usize,
    /// Reading 1-sigma uncertainty in projector pixels.
    pub sigma_px: f64,
}

/// Joint model refined by [`polish_room`].
#[derive(Debug, Clone, PartialEq)]
pub struct PolishState {
    /// Row-major 3x3 un-pinholed projector matrix `M`.
    pub projector_matrix: [f64; 9],
    /// Camera center in homogeneous projector coordinates (`e`).
    pub epipole: [f64; 3],
    /// One plane vector `n_i` per face (`n_i . P = 1`).
    pub normals: Vec<[f64; 3]>,
}

impl PolishState {
    /// Predicts projector pixel for `ray` on face `face`.
    #[must_use]
    pub fn predict(&self, ray: [f64; 3], face: usize) -> Option<Vec2> {
        let n = *self.normals.get(face)?;
        let nr = dot3(n, ray);
        let h = [
            dot3(
                [
                    self.projector_matrix[0],
                    self.projector_matrix[1],
                    self.projector_matrix[2],
                ],
                ray,
            ) + nr * self.epipole[0],
            dot3(
                [
                    self.projector_matrix[3],
                    self.projector_matrix[4],
                    self.projector_matrix[5],
                ],
                ray,
            ) + nr * self.epipole[1],
            dot3(
                [
                    self.projector_matrix[6],
                    self.projector_matrix[7],
                    self.projector_matrix[8],
                ],
                ray,
            ) + nr * self.epipole[2],
        ];
        if !h[2].is_finite() || h[2].abs() < 1e-12 {
            return None;
        }
        let p = Vec2::new(h[0] / h[2], h[1] / h[2]);
        p.is_finite().then_some(p)
    }

    /// Angle (degrees in `0..=90`) between two faces in `normals`.
    #[must_use]
    pub fn angle_deg(&self, a: usize, b: usize) -> Option<f64> {
        let na = *self.normals.get(a)?;
        let nb = *self.normals.get(b)?;
        if len3(na) < 1e-12 || len3(nb) < 1e-12 {
            return None;
        }
        Some(
            dot3(norm3(na), norm3(nb))
                .abs()
                .clamp(0.0, 1.0)
                .acos()
                .to_degrees(),
        )
    }
}

/// Refines `initial` jointly against `readings` (and optional right-angle face pairs) using the
/// narrowing Cauchy scale schedule [`CAUCHY_SCALES_PX`].
#[must_use]
pub fn polish_room(
    initial: &PolishState,
    readings: &[PolishReading],
    ortho_pairs: &[(usize, usize)],
) -> PolishState {
    let mut state = initial.clone();
    let nf = state.normals.len();
    if nf == 0 || readings.len() < 12 + nf * 3 {
        return state;
    }
    let m0_norm = frobenius_norm(&state.projector_matrix).max(1e-9);
    let e0_norm = len3(state.epipole).max(1e-9);
    let dim = 12 + nf * 3;

    // Lock candidate right-angle pairs from `initial` so outlier-driven coarse steps cannot jump
    // across a discontinuous `ORTHO_DROP_DEG` cliff (`+4.5 -> 0.0`) and lose the 3-DoF gauge.
    let mut active_ortho = select_ortho_pairs(&state, ortho_pairs);
    let scales = effective_scales(&state, readings);
    for scale in scales {
        run_stage(
            &mut state,
            readings,
            &active_ortho,
            scale,
            dim,
            m0_norm,
            e0_norm,
        );
    }

    // Re-check locked right-angle pairs once outliers are suppressed at the final scale; if a
    // genuinely crooked wall pulled past `ORTHO_DROP_DEG`, drop it and re-polish cleanly.
    let kept = select_ortho_pairs(&state, &active_ortho);
    if kept.len() < active_ortho.len() {
        active_ortho = kept;
        let final_scale = *CAUCHY_SCALES_PX.last().unwrap_or(&3.0);
        run_stage(
            &mut state,
            readings,
            &active_ortho,
            final_scale,
            dim,
            m0_norm,
            e0_norm,
        );
    }
    state
}

fn select_ortho_pairs(state: &PolishState, ortho_pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    ortho_pairs
        .iter()
        .copied()
        .filter(|&(a, b)| {
            state
                .angle_deg(a, b)
                .is_some_and(|deg| (90.0 - deg).abs() <= ORTHO_DROP_DEG)
        })
        .collect()
}

/// Caps the opening Cauchy scale at `3 * MAD` of initial residuals (minimum final scale) so a
/// few large outliers cannot dominate coarse stages when `initial` is already near the room.
fn effective_scales(state: &PolishState, readings: &[PolishReading]) -> Vec<f64> {
    let mut errs: Vec<f64> = readings
        .iter()
        .filter(|r| r.ray.iter().all(|v| v.is_finite()) && r.proj.is_finite())
        .filter_map(|r| state.predict(r.ray, r.face).map(|p| p.distance(r.proj)))
        .filter(|d| d.is_finite())
        .collect();
    if errs.is_empty() {
        return CAUCHY_SCALES_PX.to_vec();
    }
    let mid = errs.len() / 2;
    let med = *errs.select_nth_unstable_by(mid, f64::total_cmp).1;
    let final_s = *CAUCHY_SCALES_PX.last().unwrap_or(&3.0);
    let cap = (3.0 * 1.4826 * med).max(final_s);
    let mut out: Vec<f64> = Vec::with_capacity(CAUCHY_SCALES_PX.len());
    for s in CAUCHY_SCALES_PX {
        let clamped = s.min(cap);
        if out.last().is_none_or(|prev| (*prev - clamped).abs() > 1e-6) {
            out.push(clamped);
        }
    }
    out
}

fn run_stage(
    state: &mut PolishState,
    readings: &[PolishReading],
    active_ortho: &[(usize, usize)],
    scale: f64,
    dim: usize,
    m0_norm: f64,
    e0_norm: f64,
) {
    let mut lambda = 1e-3_f64;
    for _ in 0..ITERS_PER_SCALE {
        let (h, g, cur_cost) = accumulate_system(state, readings, active_ortho, scale, dim, false);
        let Some(delta) = solve_damped(&h, &g, lambda) else {
            lambda = (lambda * 10.0).min(1e9);
            continue;
        };
        let mut trial = apply_delta(state, &delta);
        normalize_gauge(&mut trial, m0_norm, e0_norm);
        let trial_cost = eval_cost(&trial, readings, active_ortho, scale, false);
        if trial_cost < cur_cost && trial_cost.is_finite() {
            let rel = (cur_cost - trial_cost) / cur_cost.abs().max(1.0);
            *state = trial;
            lambda = (lambda * 0.3).max(1e-7);
            if rel < 1e-9 {
                break;
            }
        } else {
            lambda = (lambda * 5.0).min(1e9);
            if lambda >= 1e9 {
                break;
            }
        }
    }
}

fn frobenius_norm(m: &[f64; 9]) -> f64 {
    m.iter().map(|v| v * v).sum::<f64>().sqrt()
}

fn normalize_gauge(state: &mut PolishState, m0_norm: f64, e0_norm: f64) {
    let mn = frobenius_norm(&state.projector_matrix);
    if mn > 1e-12 && mn.is_finite() {
        let s = m0_norm / mn;
        for v in &mut state.projector_matrix {
            *v *= s;
        }
        for v in &mut state.epipole {
            *v *= s;
        }
    }
    let en = len3(state.epipole);
    if en > 1e-12 && en.is_finite() {
        let se = e0_norm / en;
        let inv = 1.0 / se;
        for v in &mut state.epipole {
            *v *= se;
        }
        for n in &mut state.normals {
            n[0] *= inv;
            n[1] *= inv;
            n[2] *= inv;
        }
    }
}

fn apply_delta(state: &PolishState, delta: &[f64]) -> PolishState {
    let mut next = state.clone();
    for (entry, step) in next.projector_matrix.iter_mut().zip(delta) {
        *entry += step;
    }
    for (entry, step) in next.epipole.iter_mut().zip(&delta[9..]) {
        *entry += step;
    }
    for (f, n) in next.normals.iter_mut().enumerate() {
        let off = 12 + f * 3;
        n[0] += delta[off];
        n[1] += delta[off + 1];
        n[2] += delta[off + 2];
    }
    next
}

fn eval_cost(
    state: &PolishState,
    readings: &[PolishReading],
    ortho_pairs: &[(usize, usize)],
    scale: f64,
    enforce_drop: bool,
) -> f64 {
    let s2 = (scale * scale).max(1e-6);
    let mut cost = 0.0;
    for r in readings {
        if !(r.ray.iter().all(|v| v.is_finite()) && r.proj.is_finite()) {
            continue;
        }
        let inv_sig2 = 1.0 / (r.sigma_px * r.sigma_px).max(0.01);
        if let Some(p) = state.predict(r.ray, r.face) {
            let err2 = (p.x - r.proj.x).powi(2) + (p.y - r.proj.y).powi(2);
            cost += 0.5 * inv_sig2 * s2 * (1.0 + err2 / s2).ln();
        } else {
            cost += 0.5 * inv_sig2 * s2 * 10.0;
        }
    }
    let sig_rad = ORTHO_SIGMA_DEG.to_radians();
    for &(a, b) in ortho_pairs {
        if let (Some(deg), Some(&na), Some(&nb)) = (
            state.angle_deg(a, b),
            state.normals.get(a),
            state.normals.get(b),
        ) {
            if (!enforce_drop || (90.0 - deg).abs() <= ORTHO_DROP_DEG)
                && len3(na) >= 1e-12
                && len3(nb) >= 1e-12
            {
                let c = dot3(norm3(na), norm3(nb));
                cost += 0.5 * (c / sig_rad).powi(2);
            }
        }
    }
    cost
}

fn accumulate_system(
    state: &PolishState,
    readings: &[PolishReading],
    ortho_pairs: &[(usize, usize)],
    scale: f64,
    dim: usize,
    enforce_drop: bool,
) -> (Vec<f64>, Vec<f64>, f64) {
    let mut h = vec![0.0_f64; dim * dim];
    let mut g = vec![0.0_f64; dim];
    let s2 = (scale * scale).max(1e-6);
    let mut cost = 0.0_f64;
    let mut ju = vec![0.0_f64; dim];
    let mut jv = vec![0.0_f64; dim];

    for r in readings {
        if !(r.ray.iter().all(|v| v.is_finite()) && r.proj.is_finite()) {
            continue;
        }
        let Some(&n) = state.normals.get(r.face) else {
            continue;
        };
        let nr = dot3(n, r.ray);
        let h0 = dot3(
            [
                state.projector_matrix[0],
                state.projector_matrix[1],
                state.projector_matrix[2],
            ],
            r.ray,
        ) + nr * state.epipole[0];
        let h1 = dot3(
            [
                state.projector_matrix[3],
                state.projector_matrix[4],
                state.projector_matrix[5],
            ],
            r.ray,
        ) + nr * state.epipole[1];
        let h2 = dot3(
            [
                state.projector_matrix[6],
                state.projector_matrix[7],
                state.projector_matrix[8],
            ],
            r.ray,
        ) + nr * state.epipole[2];
        if !h2.is_finite() || h2.abs() < 1e-9 {
            continue;
        }
        let inv_z = 1.0 / h2;
        let inv_z2 = inv_z * inv_z;
        let ru = h0 * inv_z - r.proj.x;
        let rv = h1 * inv_z - r.proj.y;
        let err2 = ru * ru + rv * rv;
        let inv_sig2 = 1.0 / (r.sigma_px * r.sigma_px).max(0.01);
        cost += 0.5 * inv_sig2 * s2 * (1.0 + err2 / s2).ln();
        let w = (1.0 / (1.0 + err2 / s2)) * inv_sig2;

        ju.fill(0.0);
        jv.fill(0.0);
        fill_jacobian(&mut ju, &mut jv, state, r, nr, h0, h1, inv_z, inv_z2);
        add_outer(&mut h, &mut g, &ju, ru, w, dim);
        add_outer(&mut h, &mut g, &jv, rv, w, dim);
    }
    add_ortho_votes_with_mode(
        &mut h,
        &mut g,
        &mut cost,
        state,
        ortho_pairs,
        dim,
        enforce_drop,
    );
    (h, g, cost)
}

#[allow(clippy::too_many_arguments)]
fn fill_jacobian(
    ju: &mut [f64],
    jv: &mut [f64],
    state: &PolishState,
    r: &PolishReading,
    nr: f64,
    h0: f64,
    h1: f64,
    inv_z: f64,
    inv_z2: f64,
) {
    let du_z = -h0 * inv_z2;
    let dv_z = -h1 * inv_z2;
    for c in 0..3 {
        ju[c] = r.ray[c] * inv_z;
        ju[6 + c] = r.ray[c] * du_z;
        jv[3 + c] = r.ray[c] * inv_z;
        jv[6 + c] = r.ray[c] * dv_z;
    }
    ju[9] = nr * inv_z;
    ju[11] = nr * du_z;
    jv[10] = nr * inv_z;
    jv[11] = nr * dv_z;
    let off = 12 + r.face * 3;
    let e = state.epipole;
    for c in 0..3 {
        ju[off + c] = r.ray[c] * (e[0] * inv_z + e[2] * du_z);
        jv[off + c] = r.ray[c] * (e[1] * inv_z + e[2] * dv_z);
    }
}

#[cfg(test)]
fn add_ortho_votes(
    h: &mut [f64],
    g: &mut [f64],
    cost: &mut f64,
    state: &PolishState,
    ortho_pairs: &[(usize, usize)],
    dim: usize,
) {
    add_ortho_votes_with_mode(h, g, cost, state, ortho_pairs, dim, true);
}

fn add_ortho_votes_with_mode(
    h: &mut [f64],
    g: &mut [f64],
    cost: &mut f64,
    state: &PolishState,
    ortho_pairs: &[(usize, usize)],
    dim: usize,
    enforce_drop: bool,
) {
    let sig_rad = ORTHO_SIGMA_DEG.to_radians();
    let w = 1.0 / (sig_rad * sig_rad);
    let mut j = vec![0.0_f64; dim];
    for &(a, b) in ortho_pairs {
        let (Some(deg), Some(&na), Some(&nb)) = (
            state.angle_deg(a, b),
            state.normals.get(a),
            state.normals.get(b),
        ) else {
            continue;
        };
        if enforce_drop && (90.0 - deg).abs() > ORTHO_DROP_DEG {
            continue;
        }
        let la = len3(na).max(1e-12);
        let lb = len3(nb).max(1e-12);
        let ua = norm3(na);
        let ub = norm3(nb);
        let c = dot3(ua, ub);
        *cost += 0.5 * (c / sig_rad).powi(2);
        j.fill(0.0);
        let oa = 12 + a * 3;
        let ob = 12 + b * 3;
        for k in 0..3 {
            j[oa + k] = (ub[k] - c * ua[k]) / la;
            j[ob + k] = (ua[k] - c * ub[k]) / lb;
        }
        add_outer(h, g, &j, c, w, dim);
    }
}

fn add_outer(h: &mut [f64], g: &mut [f64], j: &[f64], res: f64, w: f64, dim: usize) {
    for r in 0..dim {
        let jr = j[r];
        if jr == 0.0 {
            continue;
        }
        let wjr = w * jr;
        g[r] -= wjr * res;
        let row = &mut h[r * dim..(r + 1) * dim];
        for c in 0..dim {
            if j[c] != 0.0 {
                row[c] += wjr * j[c];
            }
        }
    }
}

fn solve_damped(h: &[f64], g: &[f64], lambda: f64) -> Option<Vec<f64>> {
    let n = g.len();
    let mut a = h.to_vec();
    let mut b = g.to_vec();
    for i in 0..n {
        let diag = a[i * n + i].max(1e-6);
        a[i * n + i] += lambda * diag + 1e-6;
    }
    // Jacobi-precondition so M, e, and normal blocks share unit diagonal scale.
    let inv: Vec<f64> = (0..n)
        .map(|i| 1.0 / a[i * n + i].max(1e-12).sqrt())
        .collect();
    for r in 0..n {
        for c in 0..n {
            a[r * n + c] *= inv[r] * inv[c];
        }
        b[r] *= inv[r];
    }
    for c in 0..n {
        let best = (c..n).max_by(|&i, &j| a[i * n + c].abs().total_cmp(&a[j * n + c].abs()))?;
        if a[best * n + c].abs() < 1e-14 || !a[best * n + c].is_finite() {
            return None;
        }
        if best != c {
            for k in c..n {
                a.swap(c * n + k, best * n + k);
            }
            b.swap(c, best);
        }
        let piv = a[c * n + c];
        for r in c + 1..n {
            let f = a[r * n + c] / piv;
            for k in c..n {
                a[r * n + k] -= f * a[c * n + k];
            }
            b[r] -= f * b[c];
        }
    }
    for c in (0..n).rev() {
        let mut s = b[c];
        for k in c + 1..n {
            s -= a[c * n + k] * b[k];
        }
        b[c] = s / a[c * n + c];
        if !b[c].is_finite() {
            return None;
        }
    }
    for i in 0..n {
        b[i] *= inv[i];
        if !b[i].is_finite() {
            return None;
        }
    }
    Some(b)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::scan_bench::room::Rng;

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn cauchy_scale_schedule_matches_spec() {
        assert_eq!(CAUCHY_SCALES_PX, [100.0, 30.0, 10.0, 3.0]);
    }

    #[test]
    fn reshaped_projector_25_seeds_recovers_angle_and_reprojection() {
        let fx = 900.0;
        let fy = 900.0 * 0.90;
        let lean = 2.5_f64.to_radians().tan() * fx;
        let true_m = [fx, lean, 480.0, 0.0, fy, 270.0 * 1.14, 0.0, 0.0, 1.0];
        let true_e = [0.22 * fx, 0.04 * fy, 0.02];
        // Three mutually orthogonal faces meeting in a room corner.
        let true_normals = [
            [0.0, 0.0, 1.0 / 2.8],
            [1.0 / 2.6, 0.0, 0.0],
            [0.0, 1.0 / 2.2, 0.0],
        ];
        let truth = PolishState {
            projector_matrix: true_m,
            epipole: true_e,
            normals: true_normals.to_vec(),
        };
        let mut passed = 0usize;
        let seeds = 25usize;
        for seed in 0..seeds {
            let mut rng = Rng::new(100 + seed as u64);
            let mut readings = Vec::new();
            for face in 0..3usize {
                for iy in 0..6 {
                    for ix in 0..6 {
                        let u = (f64::from(ix) - 2.5) * 0.10;
                        let v = (f64::from(iy) - 2.5) * 0.08;
                        let ray = match face {
                            0 => [u, v, 1.0],
                            1 => [0.55 + u * 0.25, v, 0.75 + u * 0.25],
                            _ => [u, 0.45 + v * 0.2, 0.8 + v * 0.25],
                        };
                        let Some(mut p) = truth.predict(ray, face) else {
                            continue;
                        };
                        if rng.unit() < 0.05 {
                            p.x += rng.bell() * 35.0;
                            p.y += rng.bell() * 35.0;
                        } else {
                            p.x += rng.bell() * 0.5;
                            p.y += rng.bell() * 0.5;
                        }
                        readings.push(PolishReading {
                            ray,
                            proj: p,
                            face,
                            sigma_px: 0.5,
                        });
                    }
                }
            }
            let mut init = truth.clone();
            init.projector_matrix[0] *= 1.0 + 0.008 * rng.bell();
            init.projector_matrix[1] += 2.0 * rng.bell();
            init.projector_matrix[5] += 3.0 * rng.bell();
            init.epipole[0] += 1.5 * rng.bell();
            for n in &mut init.normals {
                n[0] += 0.004 * rng.bell();
                n[1] += 0.004 * rng.bell();
            }
            let refined = polish_room(&init, &readings, &[(0, 1), (0, 2), (1, 2)]);
            let angles_ok = [(0, 1), (0, 2), (1, 2)].into_iter().all(|(a, b)| {
                refined
                    .angle_deg(a, b)
                    .is_some_and(|deg| (deg - 90.0).abs() <= 1.0)
            });
            let mut sq = 0.0;
            let mut count = 0usize;
            for r in &readings {
                if let (Some(tp), Some(rp)) =
                    (truth.predict(r.ray, r.face), refined.predict(r.ray, r.face))
                {
                    let d = tp.distance(rp);
                    sq += d * d;
                    count += 1;
                }
            }
            let rms = (sq / count.max(1) as f64).sqrt();
            if angles_ok && rms <= 1.0 {
                passed += 1;
            }
        }
        assert!(
            passed * 100 >= seeds * 95,
            "passed {passed}/{seeds} reshaped-projector rooms"
        );
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn non_square_wall_drops_right_angle_vote() {
        let fx = 900.0;
        let fy = 900.0;
        let skew_rad = 84.0_f64.to_radians();
        let state = PolishState {
            projector_matrix: [fx, 0.0, 480.0, 0.0, fy, 270.0, 0.0, 0.0, 1.0],
            epipole: [0.22 * fx, 0.04 * fy, 0.02],
            normals: vec![
                [0.0, 0.0, 1.0 / 2.8],
                [skew_rad.sin() / 2.6, 0.0, skew_rad.cos() / 2.6],
            ],
        };
        let mut h = vec![0.0_f64; 18 * 18];
        let mut g = vec![0.0_f64; 18];
        let mut cost = 0.0;
        add_ortho_votes(&mut h, &mut g, &mut cost, &state, &[(0, 1)], 18);
        assert_eq!(cost, 0.0);
        assert!(g.iter().all(|&v| v == 0.0));
    }
}
