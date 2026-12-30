//! Three-number plane fitting `k(u, v) = a*u + b*v + c` with optional parent belief, Huber/Tukey
//! IRLS, `3 x 3` covariance propagation, and honest doubt reporting.
//!
//! Solves `min sum_i w_i (k_i - m . X_i)^2 + (m - m0)^T P (m - m0)` where `X_i = [u_i, v_i, 1]`.
//! With many readings the prior vanishes; with a dozen readings it steadies the lean; with zero
//! readings it falls back to the parent plane marked [`PlaneDoubt::PhotoOnly`]. If readings sit
//! over 3 sigma from a wrong parent belief, the prior is dropped and refitted freely.

/// A flat plane in three numbers: `k(u, v) = a * u + b * v + c`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane3 {
    /// Slope along `u`.
    pub a: f64,
    /// Slope along `v`.
    pub b: f64,
    /// Intercept at `(0, 0)`.
    pub c: f64,
}

impl Plane3 {
    /// Creates a plane from its three coefficients.
    #[must_use]
    pub const fn new(a: f64, b: f64, c: f64) -> Self {
        Self { a, b, c }
    }

    /// Evaluates the plane value at `(u, v)`.
    #[must_use]
    pub fn eval(&self, u: f64, v: f64) -> f64 {
        self.a * u + self.b * v + self.c
    }
}

/// One weighted observation `(u, v) -> k` with 1-sigma uncertainty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneReading {
    /// First plane coordinate (normalized or camera pixel).
    pub u: f64,
    /// Second plane coordinate (normalized or camera pixel).
    pub v: f64,
    /// Observed value (relief `k` or depth).
    pub k: f64,
    /// 1-sigma uncertainty of `k`.
    pub sigma: f64,
}

/// Starting belief from a parent plane with diagonal precision `[p_a, p_b, p_c]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanePrior {
    /// Parent plane parameters `m0`.
    pub plane: Plane3,
    /// Diagonal precision weights on `[a, b, c]` (larger = stronger pull toward `m0`).
    pub precision: [f64; 3],
}

impl PlanePrior {
    /// Gentle prior matching a parent wall: steadies lean while letting offset shift freely.
    #[must_use]
    pub const fn weak_wall(plane: Plane3) -> Self {
        Self {
            plane,
            precision: [4.0, 4.0, 0.05],
        }
    }
}

/// Plain-English reason a three-number plane fit is uncertain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaneDoubt {
    /// Zero readings available: placed purely from parent plane / photo outline.
    PhotoOnly,
    /// Fewer than four readings (without a strong parent belief).
    TooFewReadings,
    /// Readings are collinear or poorly spread across `(u, v)`.
    IllConditioned,
    /// Readings disagreed with the supplied parent plane by over 3 sigma (prior dropped).
    ParentRejected,
    /// Residual scatter exceeded the flat-plane tolerance.
    NonPlanar,
}

impl PlaneDoubt {
    /// Plain-English explanation shown in the scan summary and Map inspector.
    #[must_use]
    pub const fn plain(self) -> &'static str {
        match self {
            Self::PhotoOnly => "Placed by the photo only",
            Self::TooFewReadings => "Not sure of this one (few readings): look closer",
            Self::IllConditioned => "Not sure of this one (readings line up): look closer",
            Self::ParentRejected => "Readings did not match the wall behind it",
            Self::NonPlanar => "This shape does not look flat",
        }
    }
}

/// Finished three-number plane fit with covariance and honest doubt flags.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneFitResult {
    /// Fitted plane coefficients `[a, b, c]`.
    pub plane: Plane3,
    /// Inverse normal-matrix covariance `C = (sum w X X^T + P)^{-1}`.
    pub cov: [[f64; 3]; 3],
    /// Number of inlier readings carrying positive IRLS weight.
    pub inliers: usize,
    /// Weighted RMS residual across inliers.
    pub rms_residual: f64,
    /// Ratio of largest to smallest eigenvalue of the normal matrix.
    pub condition_number: f64,
    /// Honest uncertainty flag when data is weak, collinear, or rejected the parent prior.
    pub doubt: Option<PlaneDoubt>,
    /// True when the supplied parent prior was dropped due to `> 3 sigma` disagreement.
    pub parent_dropped: bool,
}

impl PlaneFitResult {
    /// Propagated 1-sigma prediction uncertainty at `(u, v)`: `sqrt(X^T C X)`.
    #[must_use]
    pub fn sigma_at(&self, u: f64, v: f64) -> f64 {
        let x = [u, v, 1.0];
        let mut q = 0.0_f64;
        for i in 0..3 {
            for j in 0..3 {
                q += x[i] * self.cov[i][j] * x[j];
            }
        }
        q.max(0.0).sqrt()
    }

    /// Conservative quoted error (twice [`Self::sigma_at`]).
    #[must_use]
    pub fn quoted_error_at(&self, u: f64, v: f64) -> f64 {
        2.0 * self.sigma_at(u, v)
    }
}

const HUBER_K: f64 = 1.5;
const TUKEY_C: f64 = 4.685;
const IRLS_ROUNDS: usize = 6;
const MAX_COND: f64 = 1.0e5;
const MAX_NONPLANAR_RMS: f64 = 2.5;
const MIN_SIGMA: f64 = 0.05;

/// Signed residual `k - (a*u + b*v + c)` for one reading against `plane`.
#[must_use]
pub fn residual_px(plane: &Plane3, reading: &PlaneReading) -> f64 {
    reading.k - plane.eval(reading.u, reading.v)
}

/// Evaluates whether a fitted plane needs an honest doubt flag.
#[must_use]
pub fn honest_plane_doubt(
    inliers: usize,
    condition_number: f64,
    rms_residual: f64,
    has_prior: bool,
    parent_dropped: bool,
) -> Option<PlaneDoubt> {
    if inliers == 0 {
        return has_prior.then_some(PlaneDoubt::PhotoOnly);
    }
    if parent_dropped {
        return Some(PlaneDoubt::ParentRejected);
    }
    if !condition_number.is_finite() || condition_number > MAX_COND {
        return Some(PlaneDoubt::IllConditioned);
    }
    if inliers < 4 && !has_prior {
        return Some(PlaneDoubt::TooFewReadings);
    }
    if rms_residual > MAX_NONPLANAR_RMS {
        return Some(PlaneDoubt::NonPlanar);
    }
    None
}

/// Computes the `3 x 3` covariance matrix `(sum w X X^T + P)^{-1}` for `readings` and `prior`.
#[must_use]
pub fn plane_cov(readings: &[PlaneReading], prior: Option<&PlanePrior>) -> Option<[[f64; 3]; 3]> {
    let (a, _) = build_normal_system(readings, prior, &vec![1.0; readings.len()]);
    invert_3x3(a)
}

/// Fits a three-number plane `k(u, v) = a*u + b*v + c` using Huber/Tukey IRLS and optional
/// parent belief.
#[must_use]
pub fn fit_plane_three_numbers(
    readings: &[PlaneReading],
    prior: Option<&PlanePrior>,
) -> Option<PlaneFitResult> {
    let valid: Vec<PlaneReading> = readings
        .iter()
        .copied()
        .filter(|r| r.u.is_finite() && r.v.is_finite() && r.k.is_finite() && r.sigma.is_finite())
        .collect();
    if valid.is_empty() {
        let p = prior?;
        let cov = [
            [1.0 / p.precision[0].max(1e-6), 0.0, 0.0],
            [0.0, 1.0 / p.precision[1].max(1e-6), 0.0],
            [0.0, 0.0, 1.0 / p.precision[2].max(1e-6)],
        ];
        return Some(PlaneFitResult {
            plane: p.plane,
            cov,
            inliers: 0,
            rms_residual: 0.0,
            condition_number: 1.0,
            doubt: Some(PlaneDoubt::PhotoOnly),
            parent_dropped: false,
        });
    }
    let mut use_prior = prior;
    let mut parent_dropped = false;
    if let Some(p) = prior {
        if valid.len() >= 4 && disagrees_with_parent(&valid, p) {
            use_prior = None;
            parent_dropped = true;
        }
    }
    if use_prior.is_none() && valid.len() < 3 {
        return None;
    }
    let mut mult = vec![1.0_f64; valid.len()];
    let (mut plane, mut cov, mut cond) = solve_once(&valid, use_prior, &mult)?;
    for round in 1..IRLS_ROUNDS {
        let mut abs_r: Vec<f64> = valid.iter().map(|r| residual_px(&plane, r).abs()).collect();
        abs_r.sort_by(f64::total_cmp);
        let scale = (1.4826 * abs_r[abs_r.len() / 2]).max(MIN_SIGMA);
        for (m, r) in mult.iter_mut().zip(&valid) {
            let res = residual_px(&plane, r).abs();
            if round < 3 {
                let lim = HUBER_K * r.sigma.max(MIN_SIGMA).max(scale);
                *m = if res <= lim { 1.0 } else { lim / res };
            } else {
                let u = res / (TUKEY_C * scale);
                *m = if u < 1.0 {
                    let t = 1.0 - u * u;
                    t * t
                } else {
                    0.0
                };
            }
        }
        let Some((next_plane, next_cov, next_cond)) = solve_once(&valid, use_prior, &mult) else {
            break;
        };
        plane = next_plane;
        cov = next_cov;
        cond = next_cond;
    }
    let (mut w_sum, mut w_r2, mut inliers) = (0.0, 0.0, 0usize);
    for (r, &m) in valid.iter().zip(&mult) {
        if m > 0.0 {
            inliers += 1;
            let base_w = 1.0 / r.sigma.max(MIN_SIGMA).powi(2);
            let w = base_w * m;
            let e = residual_px(&plane, r);
            w_sum += w;
            w_r2 += w * e * e;
        }
    }
    let rms_residual = if w_sum > 0.0 {
        (w_r2 / w_sum).sqrt()
    } else {
        0.0
    };
    let doubt = honest_plane_doubt(
        inliers,
        cond,
        rms_residual,
        use_prior.is_some(),
        parent_dropped,
    );
    Some(PlaneFitResult {
        plane,
        cov,
        inliers,
        rms_residual,
        condition_number: cond,
        doubt,
        parent_dropped,
    })
}

fn disagrees_with_parent(readings: &[PlaneReading], prior: &PlanePrior) -> bool {
    let mut z_scores: Vec<f64> = readings
        .iter()
        .map(|r| residual_px(&prior.plane, r).abs() / r.sigma.max(MIN_SIGMA))
        .collect();
    z_scores.sort_by(f64::total_cmp);
    z_scores[z_scores.len() / 2] > 3.0
}

fn build_normal_system(
    readings: &[PlaneReading],
    prior: Option<&PlanePrior>,
    mult: &[f64],
) -> ([[f64; 3]; 3], [f64; 3]) {
    let mut a = [[0.0_f64; 3]; 3];
    let mut b = [0.0_f64; 3];
    for (r, &m) in readings.iter().zip(mult) {
        if m <= 0.0 {
            continue;
        }
        let w = m / r.sigma.max(MIN_SIGMA).powi(2);
        let x = [r.u, r.v, 1.0];
        for i in 0..3 {
            b[i] += w * x[i] * r.k;
            for j in 0..3 {
                a[i][j] += w * x[i] * x[j];
            }
        }
    }
    if let Some(p) = prior {
        let m0 = [p.plane.a, p.plane.b, p.plane.c];
        for i in 0..3 {
            let pr = p.precision[i].max(0.0);
            a[i][i] += pr;
            b[i] += pr * m0[i];
        }
    }
    (a, b)
}

fn solve_once(
    readings: &[PlaneReading],
    prior: Option<&PlanePrior>,
    mult: &[f64],
) -> Option<(Plane3, [[f64; 3]; 3], f64)> {
    let (a, b) = build_normal_system(readings, prior, mult);
    let cov = invert_3x3(a)?;
    let mut m = [0.0_f64; 3];
    for i in 0..3 {
        m[i] = (0..3).map(|j| cov[i][j] * b[j]).sum();
    }
    if !m.iter().all(|v| v.is_finite()) {
        return None;
    }
    let cond = estimate_condition(&a, &cov);
    Some((Plane3::new(m[0], m[1], m[2]), cov, cond))
}

fn estimate_condition(a: &[[f64; 3]; 3], inv: &[[f64; 3]; 3]) -> f64 {
    let frob = |m: &[[f64; 3]; 3]| {
        m.iter()
            .flat_map(|row| row.iter())
            .map(|v| v * v)
            .sum::<f64>()
            .sqrt()
    };
    frob(a) * frob(inv)
}

fn invert_3x3(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let out = [
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * inv,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv,
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * inv,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv,
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * inv,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv,
        ],
    ];
    out.iter()
        .flat_map(|r| r.iter())
        .all(|v| v.is_finite())
        .then_some(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn noisy_wall_with_outliers_and_tilted_box_recover_exact_plane() {
        let truth = Plane3::new(0.02, -0.01, 1.5);
        let mut wall = Vec::new();
        for iy in 0..5 {
            for ix in 0..5 {
                let u = f64::from(ix) * 0.25;
                let v = f64::from(iy) * 0.25;
                let noise = if (ix + iy) % 2 == 0 { 0.01 } else { -0.01 };
                wall.push(PlaneReading {
                    u,
                    v,
                    k: truth.eval(u, v) + noise,
                    sigma: 0.05,
                });
            }
        }
        // Inject two gross outlier readings.
        wall[3].k += 5.0;
        wall[17].k -= 4.0;
        let fit = fit_plane_three_numbers(&wall, None).unwrap();
        assert!((fit.plane.a - truth.a).abs() < 0.03, "{fit:?}");
        assert!((fit.plane.b - truth.b).abs() < 0.03, "{fit:?}");
        assert!((fit.plane.c - truth.c).abs() < 0.03, "{fit:?}");
        assert_eq!(fit.doubt, None);
        assert!(fit.quoted_error_at(0.5, 0.5) >= 2.0 * fit.sigma_at(0.5, 0.5) - 1e-9);

        // Tilted box from exactly 12 readings.
        let box_truth = Plane3::new(0.25, -0.15, 2.2);
        let mut box_pts = Vec::new();
        for iy in 0..3 {
            for ix in 0..4 {
                let u = f64::from(ix) * 0.3;
                let v = f64::from(iy) * 0.3;
                box_pts.push(PlaneReading {
                    u,
                    v,
                    k: box_truth.eval(u, v),
                    sigma: 0.05,
                });
            }
        }
        let bfit = fit_plane_three_numbers(&box_pts, None).unwrap();
        assert!((bfit.plane.a - box_truth.a).abs() < 1e-4);
        assert!((bfit.plane.b - box_truth.b).abs() < 1e-4);
        assert!((bfit.plane.c - box_truth.c).abs() < 1e-4);
    }

    #[test]
    fn collinear_insufficient_and_wrong_parent_handled_honestly() {
        assert!(fit_plane_three_numbers(&[], None).is_none());

        let parent = PlanePrior::weak_wall(Plane3::new(0.0, 0.0, 1.0));
        let photo_only = fit_plane_three_numbers(&[], Some(&parent)).unwrap();
        assert_eq!(photo_only.doubt, Some(PlaneDoubt::PhotoOnly));
        assert_eq!(photo_only.plane, parent.plane);

        // Collinear points without prior cannot define a 2D plane.
        let line_pts: Vec<PlaneReading> = (0..8)
            .map(|i| {
                let u = f64::from(i) * 0.1;
                PlaneReading {
                    u,
                    v: 0.5 * u,
                    k: 1.0 + u,
                    sigma: 0.05,
                }
            })
            .collect();
        assert!(fit_plane_three_numbers(&line_pts, None).is_none());

        // Readings displaced > 3 sigma from a wrong parent drop the prior and recover cleanly.
        let plate = Plane3::new(0.05, 0.02, 2.5);
        let plate_pts: Vec<PlaneReading> = (0..12)
            .map(|i| {
                let u = f64::from(i % 4) * 0.25;
                let v = f64::from(i / 4) * 0.25;
                PlaneReading {
                    u,
                    v,
                    k: plate.eval(u, v),
                    sigma: 0.05,
                }
            })
            .collect();
        let res = fit_plane_three_numbers(&plate_pts, Some(&parent)).unwrap();
        assert!(res.parent_dropped);
        assert_eq!(res.doubt, Some(PlaneDoubt::ParentRejected));
        assert!((res.plane.c - plate.c).abs() < 1e-4);
        assert!(plane_cov(&plate_pts, None).is_some());
    }
}
