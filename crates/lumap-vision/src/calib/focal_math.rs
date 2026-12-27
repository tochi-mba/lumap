//! Pure geometry, residual, Jacobian, sandwich-covariance, and linear-algebra helpers for
//! [`super`] (`calib::focal`).

use super::{TurnedModel, HUBER, UNKNOWNS};
use crate::depth::dot3;
use crate::lens::LensDistortion;
use crate::stereo_fit::{median, mul_v, transpose, M3};
use crate::stereo_pose::Match;
use lumap_core::geom::Vec2;

pub(super) fn pixel_ray(p: Vec2, f: f64, middle: Vec2) -> [f64; 3] {
    [(p.x - middle.x) / f, (p.y - middle.y) / f, 1.0]
}

pub(super) fn skew(t: [f64; 3]) -> M3 {
    [[0.0, -t[2], t[1]], [t[2], 0.0, -t[0]], [-t[1], t[0], 0.0]]
}

pub(super) fn mul3(a: &M3, b: &M3) -> M3 {
    let bt = transpose(b);
    a.map(|row| [0, 1, 2].map(|j| dot3(row, bt[j])))
}

/// Sampson epipolar distance in camera pixels for a shared-focal pair.
pub(super) fn sampson_px(e: &M3, ra: [f64; 3], rb: [f64; 3], f: f64) -> f64 {
    let l = mul_v(e, ra);
    let m = mul_v(&transpose(e), rb);
    let inv_f2 = 1.0 / (f * f);
    let slope = (l[0] * l[0] + l[1] * l[1] + m[0] * m[0] + m[1] * m[1]) * inv_f2 + 1e-30;
    dot3(rb, l) / slope.sqrt()
}

/// Detects a coherent cluster of large same-sign epipolar residuals caused by a projector bump
/// or tilt, requiring both a thinned-grid outlier and a same-sign spatial cluster in `matches`.
pub(super) fn has_coherent_projector_jump(
    model: &TurnedModel<'_>,
    x: &[f64; UNKNOWNS],
    sigma: f64,
    matches: &[Match],
) -> bool {
    let Some((rot, way, k1)) = model.state(x) else {
        return false;
    };
    let f = x[0].exp();
    let lens = LensDistortion {
        k1,
        ..model.base_lens
    };
    let e = mul3(&skew(way), &rot);
    let (thresh, radius) = ((4.0 * sigma).max(1.5), 0.08 * model.width);
    let has_thinned_outlier = model.pairs.iter().any(|&(pa, pb)| {
        let ra = pixel_ray(lens.undistort(pa), f, model.middle);
        let rb = pixel_ray(lens.undistort(pb), f, model.middle);
        let r = sampson_px(&e, ra, rb, f);
        r.is_finite() && r.abs() > thresh
    });
    if !has_thinned_outlier {
        return false;
    }
    let mut bad: Vec<(Vec2, f64)> = Vec::new();
    for m in matches {
        if !m.a.is_finite() || !m.b.is_finite() {
            continue;
        }
        let ra = pixel_ray(lens.undistort(m.a), f, model.middle);
        let rb = pixel_ray(lens.undistort(m.b), f, model.middle);
        let r = sampson_px(&e, ra, rb, f);
        if r.is_finite() && r.abs() > thresh {
            bad.push((m.a, r));
            if bad.len() >= 256 {
                break;
            }
        }
    }
    let mut coherent_pairs = 0usize;
    for i in 0..bad.len() {
        for j in (i + 1)..bad.len() {
            if bad[i].1 * bad[j].1 > 0.0 && bad[i].0.distance(bad[j].0) <= radius {
                coherent_pairs += 1;
                if coherent_pairs >= 2 {
                    return true;
                }
            }
        }
    }
    false
}

/// Refuses a degenerate forward-dolly fit (`|way.z| > 0.85`) masking a large radial zoom
/// difference between two unrelated cameras (`median(|rb_xy| / |ra_xy|)` far from `1.0`).
pub(super) fn is_radial_zoom_mismatch(model: &TurnedModel<'_>, x: &[f64; UNKNOWNS]) -> bool {
    let Some((rot, way, k1)) = model.state(x) else {
        return false;
    };
    if way[2].abs() <= 0.85 {
        return false;
    }
    let f = x[0].exp();
    let lens = LensDistortion {
        k1,
        ..model.base_lens
    };
    let mut ratios: Vec<f64> = model
        .pairs
        .iter()
        .filter_map(|(pa, pb)| {
            let ra = mul_v(&rot, pixel_ray(lens.undistort(*pa), f, model.middle));
            let rb = pixel_ray(lens.undistort(*pb), f, model.middle);
            if ra[2] <= 0.1 || rb[2] <= 0.1 {
                return None;
            }
            let la = (ra[0] / ra[2]).hypot(ra[1] / ra[2]);
            let lb = (rb[0] / rb[2]).hypot(rb[1] / rb[2]);
            (la >= 0.08 && la.is_finite() && lb.is_finite()).then_some(lb / la)
        })
        .collect();
    ratios.len() >= 12 && median(&mut ratios).is_some_and(|m| (m - 1.0).abs() > 0.15)
}

pub(super) fn spread_px(r: &[f64]) -> Option<f64> {
    let mut abs_r: Vec<f64> = r.iter().map(|v| v.abs()).collect();
    median(&mut abs_r).map(|m| (1.4826 * m).max(1e-3))
}

pub(super) fn trimmed_rms(r: &[f64], keep_share: f64) -> f64 {
    if r.is_empty() {
        return f64::INFINITY;
    }
    let mut sq: Vec<f64> = r.iter().map(|v| v * v).collect();
    sq.sort_by(f64::total_cmp);
    let keep = ((sq.len() as f64 * keep_share).ceil() as usize).clamp(1, sq.len());
    (sq[..keep].iter().sum::<f64>() / keep as f64).sqrt()
}

pub(super) fn percentile_abs(r: &[f64], share: f64) -> f64 {
    if r.is_empty() {
        return f64::INFINITY;
    }
    let mut abs_r: Vec<f64> = r.iter().map(|v| v.abs()).collect();
    abs_r.sort_by(f64::total_cmp);
    let idx = ((abs_r.len() as f64 * share) as usize).min(abs_r.len() - 1);
    abs_r[idx]
}

pub(super) fn huber_cost(r: &[f64], sigma: f64) -> f64 {
    r.iter()
        .map(|v| {
            let e = v.abs() / sigma;
            if e < HUBER {
                e * e
            } else {
                2.0 * HUBER * e - HUBER * HUBER
            }
        })
        .sum()
}

pub(super) fn finite_diff_jacobian(
    model: &TurnedModel<'_>,
    x: &[f64; UNKNOWNS],
    r: &[f64],
) -> Vec<Vec<f64>> {
    (0..UNKNOWNS)
        .map(|k| {
            let mut up_x = *x;
            let mut dn_x = *x;
            up_x[k] += 1e-6;
            dn_x[k] -= 1e-6;
            match (model.errors(&up_x), model.errors(&dn_x)) {
                (Some(u), Some(d)) => u.iter().zip(&d).map(|(a, b)| (a - b) / 2e-6).collect(),
                (Some(u), None) => u.iter().zip(r).map(|(a, b)| (a - b) / 1e-6).collect(),
                (None, Some(d)) => r.iter().zip(&d).map(|(a, b)| (a - b) / 1e-6).collect(),
                (None, None) => vec![0.0; r.len()],
            }
        })
        .collect()
}

/// Huber M-estimator sandwich 1-sigma uncertainty for `ln(f)` at the converged `x`.
///
/// Uses `Cov(x) = (n / (n - p)) * B^-1 (J^T diag(r_clamped^2) J) B^-1` with
/// `B = J^T diag(psi'(r / sigma)) J`, naturally handling residual heteroskedasticity,
/// tail clamping, and finite-sample degrees of freedom.
pub(super) fn sandwich_focal_error(model: &TurnedModel<'_>, x: &[f64; UNKNOWNS]) -> Option<f64> {
    let r = model.errors(x)?;
    let n = r.len();
    if n <= UNKNOWNS + 2 {
        return None;
    }
    let sigma = spread_px(&r)?;
    let limit = HUBER * sigma;
    let slopes = finite_diff_jacobian(model, x, &r);
    let mut bread = vec![vec![0.0_f64; UNKNOWNS]; UNKNOWNS];
    for (idx, &rv) in r.iter().enumerate() {
        if rv.abs() >= limit {
            continue;
        }
        for i in 0..UNKNOWNS {
            let si = slopes[i][idx];
            for j in 0..UNKNOWNS {
                bread[i][j] += si * slopes[j][idx];
            }
        }
    }
    let d: Vec<f64> = (0..UNKNOWNS)
        .map(|i| bread[i][i].max(0.0).sqrt() + 1e-30)
        .collect();
    for (i, row) in bread.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v /= d[i] * d[j];
        }
        row[i] += 1e-12;
    }
    let mut unit = vec![0.0_f64; UNKNOWNS];
    unit[0] = 1.0;
    let v = solve_linear(&bread, &unit)?;
    let w: Vec<f64> = (0..UNKNOWNS).map(|i| v[i] / (d[i] * d[0])).collect();
    let mut var_0 = 0.0_f64;
    for (idx, &rv) in r.iter().enumerate() {
        let rc = rv.clamp(-limit, limit);
        let jw: f64 = (0..UNKNOWNS).map(|j| slopes[j][idx] * w[j]).sum();
        var_0 += (rc * jw) * (rc * jw);
    }
    var_0 *= n as f64 / (n - UNKNOWNS) as f64;
    (var_0.is_finite() && var_0 >= 0.0).then(|| var_0.sqrt())
}

pub(super) fn least_norm(rows: &[[f64; 3]]) -> Option<[f64; 3]> {
    let mut m = vec![vec![0.0_f64; 3]; 3];
    for row in rows {
        for (line, x) in m.iter_mut().zip(row) {
            for (v, y) in line.iter_mut().zip(row) {
                *v += x * y;
            }
        }
    }
    let trace = m[0][0] + m[1][1] + m[2][2];
    if !trace.is_finite() || trace <= 1e-18 {
        return None;
    }
    for (i, row) in m.iter_mut().enumerate() {
        row[i] += trace * 1e-12;
    }
    let mut v = vec![1.0, 1.1, 1.2];
    for _ in 0..8 {
        v = solve_linear(&m, &v)?;
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if !len.is_finite() || len <= 1e-18 {
            return None;
        }
        for x in &mut v {
            *x /= len;
        }
    }
    Some([v[0], v[1], v[2]])
}

pub(super) fn solve_linear(m: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = b.len();
    let mut m = m.to_vec();
    let mut b = b.to_vec();
    for c in 0..n {
        let best = (c..n).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if m[best][c].abs() < 1e-300 || !m[best][c].is_finite() {
            return None;
        }
        m.swap(c, best);
        b.swap(c, best);
        let (top, rest) = m.split_at_mut(c + 1);
        let pivot = &top[c];
        let rhs = b[c];
        for (row, val) in rest.iter_mut().zip(&mut b[c + 1..]) {
            let factor = row[c] / pivot[c];
            for (v, p) in row.iter_mut().zip(pivot).skip(c) {
                *v -= factor * p;
            }
            *val -= factor * rhs;
        }
    }
    for c in (0..n).rev() {
        let sum: f64 = (c + 1..n).map(|k| m[c][k] * b[k]).sum();
        b[c] = (b[c] - sum) / m[c][c];
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}
