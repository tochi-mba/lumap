//! Shared 2D room-line solver with soft geometric rules and Huber weighting.
//!
//! Each line is parameterised in homogeneous normal form `x cos(theta) + y sin(theta) = rho`
//! (`theta` in `[0, pi)`). All lines are fitted jointly by damped Gauss-Newton with a Huber limit
//! of [`HUBER_LIMIT`] on observation residuals. Soft rules ([`RoomConstraint`]) are evaluated
//! against the unconstrained data fit first and dropped with a plain-English verdict whenever
//! they fight the observations by more than [`MAX_RULE_SIGMA`] standard deviations.

use std::f64::consts::{FRAC_PI_2, PI};

/// Huber threshold (in units of point sigma) beyond which edge outliers are down-weighted.
pub const HUBER_LIMIT: f64 = 1.5;
/// Hard floor on per-observation positional error in camera pixels.
pub const MIN_POINT_SIGMA_PX: f64 = 0.3;
/// Hard floor on angle-rule sigma in degrees.
pub const MIN_RULE_SIGMA_DEG: f64 = 0.05;
/// Maximum disagreement (in sigma) before a soft geometric rule is dropped.
pub const MAX_RULE_SIGMA: f64 = 3.0;
/// Maximum Gauss-Newton iterations executed per solve.
pub const MAX_ITERATIONS: usize = 16;
/// Base Levenberg-Marquardt damping added to the diagonal of the normal matrix.
const BASE_DAMPING: f64 = 1e-6;
/// Minimum `|sin(theta_b - theta_a)|` required to intersect two lines reliably.
const MIN_SIN_ANGLE: f64 = 0.05;

/// One edge point observation belonging to a numbered room line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineObservation {
    /// Zero-based line index (`0..line_count`).
    pub line: usize,
    /// Undistorted camera x coordinate in pixels.
    pub x: f64,
    /// Undistorted camera y coordinate in pixels.
    pub y: f64,
    /// Estimated perpendicular error of this observation in pixels.
    pub sigma_px: f64,
}

/// Soft geometric rule tying lines together when the observations do not object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoomConstraint {
    /// Lines `a` and `b` run parallel within `sigma_deg` degrees.
    Parallel {
        /// First line index.
        a: usize,
        /// Second line index.
        b: usize,
        /// Allowed angular spread in degrees.
        sigma_deg: f64,
    },
    /// Lines `a` and `b` meet at a right angle within `sigma_deg` degrees.
    Perpendicular {
        /// First line index.
        a: usize,
        /// Second line index.
        b: usize,
        /// Allowed angular spread in degrees.
        sigma_deg: f64,
    },
    /// Three lines `a`, `b`, `c` share a single corner within `sigma_px` pixels.
    SharedCorner {
        /// First line defining the corner.
        a: usize,
        /// Second line defining the corner.
        b: usize,
        /// Third line passing through the corner.
        c: usize,
        /// Allowed perpendicular miss distance in pixels.
        sigma_px: f64,
    },
}

/// Fitted line parameters and marginal uncertainties after solving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolvedLine {
    /// Normal angle in radians, normalised to `[0, pi)`.
    pub theta: f64,
    /// Signed distance from the origin in pixels.
    pub rho: f64,
    /// Marginal angle uncertainty in radians.
    pub sigma_angle: f64,
    /// Marginal offset uncertainty in pixels.
    pub sigma_offset_px: f64,
    /// Number of valid observations attached to this line.
    pub observations: usize,
}

/// Plain-English verdict explaining whether one [`RoomConstraint`] was kept or dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleVerdict {
    /// `true` when the rule stayed in the joint solve.
    pub kept: bool,
    /// Human-readable explanation naming the lines and any disagreement.
    pub message: String,
}

/// Result of calling [`solve_room_lines`].
#[derive(Debug, Clone, PartialEq)]
pub struct SolveReport {
    /// Fitted lines in index order (`0..line_count`).
    pub lines: Vec<SolvedLine>,
    /// One verdict per input constraint, in input order.
    pub verdicts: Vec<RuleVerdict>,
    /// Number of Gauss-Newton iterations executed in the final joint solve.
    pub iterations: usize,
    /// Root-mean-square perpendicular residual over valid observations, in pixels.
    pub rms_px: f64,
}

/// Intersects two solved lines (`x cos t + y sin t = r`), returning `None` if nearly parallel.
#[must_use]
pub fn intersect_lines(a: &SolvedLine, b: &SolvedLine) -> Option<[f64; 2]> {
    intersect_params(a.theta, a.rho, b.theta, b.rho)
}

/// Solves all room lines jointly under Huber-weighted observations and soft [`RoomConstraint`]s.
#[must_use]
pub fn solve_room_lines(
    line_count: usize,
    observations: &[LineObservation],
    constraints: &[RoomConstraint],
) -> SolveReport {
    if line_count == 0 {
        return SolveReport {
            lines: Vec::new(),
            verdicts: constraints
                .iter()
                .map(|_| RuleVerdict {
                    kept: false,
                    message: "Dropped rule: no lines to solve.".to_string(),
                })
                .collect(),
            iterations: 0,
            rms_px: 0.0,
        };
    }

    let valid: Vec<LineObservation> = observations
        .iter()
        .copied()
        .filter(|o| o.line < line_count && o.x.is_finite() && o.y.is_finite())
        .collect();
    let mut counts = vec![0usize; line_count];
    for obs in &valid {
        counts[obs.line] += 1;
    }

    let mut params = vec![0.0_f64; line_count * 2];
    for i in 0..line_count {
        let (theta, rho) = initial_line(i, &valid);
        params[2 * i] = theta;
        params[2 * i + 1] = rho;
    }

    // 1. Unconstrained Huber fit so soft rules are judged strictly against the data.
    let _ = run_gauss_newton(line_count, &mut params, &valid, &[], &[]);

    // 2. Evaluate each rule against the free fit; drop any that fight data by > 3 sigma.
    let mut kept_flags = vec![false; constraints.len()];
    let mut verdicts = Vec::with_capacity(constraints.len());
    for (idx, rule) in constraints.iter().enumerate() {
        let verdict = evaluate_rule(*rule, &params, line_count, &counts);
        kept_flags[idx] = verdict.kept;
        verdicts.push(verdict);
    }

    // 3. Final joint damped Gauss-Newton solve with all kept rules active.
    let iterations = if kept_flags.iter().any(|&k| k) {
        run_gauss_newton(line_count, &mut params, &valid, constraints, &kept_flags)
    } else {
        1
    };

    let (sig_angle, sig_rho) =
        estimate_uncertainties(line_count, &params, &valid, constraints, &kept_flags);
    let mut lines = Vec::with_capacity(line_count);
    for i in 0..line_count {
        let (theta, rho) = normalise_line(params[2 * i], params[2 * i + 1]);
        lines.push(SolvedLine {
            theta,
            rho,
            sigma_angle: sig_angle[i],
            sigma_offset_px: sig_rho[i],
            observations: counts[i],
        });
    }
    let rms_px = compute_rms(&lines, &valid);
    SolveReport {
        lines,
        verdicts,
        iterations,
        rms_px,
    }
}

fn run_gauss_newton(
    line_count: usize,
    params: &mut [f64],
    valid: &[LineObservation],
    constraints: &[RoomConstraint],
    kept: &[bool],
) -> usize {
    let dim = line_count * 2;
    let mut iters = 0;
    let mut h = vec![0.0_f64; dim * dim];
    let mut g = vec![0.0_f64; dim];
    for iter in 0..MAX_ITERATIONS {
        iters = iter + 1;
        h.fill(0.0);
        g.fill(0.0);
        assemble_normal_equations(params, dim, valid, constraints, kept, &mut h, &mut g);
        for d in 0..dim {
            h[d * dim + d] += BASE_DAMPING;
        }
        let Some(step) = solve_linear(dim, &mut h, &mut g) else {
            break;
        };
        let mut max_delta = 0.0_f64;
        for d in 0..dim {
            let delta = if step[d].is_finite() { step[d] } else { 0.0 };
            params[d] += delta;
            max_delta = max_delta.max(delta.abs());
        }
        if max_delta < 1e-8 {
            break;
        }
    }
    iters
}

fn assemble_normal_equations(
    params: &[f64],
    dim: usize,
    valid: &[LineObservation],
    constraints: &[RoomConstraint],
    kept: &[bool],
    h: &mut [f64],
    g: &mut [f64],
) {
    for obs in valid {
        let i = obs.line;
        let (t, r) = (params[2 * i], params[2 * i + 1]);
        let (st, ct) = t.sin_cos();
        let sigma = clean_sigma(obs.sigma_px, MIN_POINT_SIGMA_PX);
        let err = obs.x * ct + obs.y * st - r;
        let scaled = (err / sigma).abs();
        let huber = if scaled <= HUBER_LIMIT {
            1.0
        } else {
            HUBER_LIMIT / scaled
        };
        let w = huber / (sigma * sigma);
        let jt = -obs.x * st + obs.y * ct;
        add_row_2(h, g, dim, (2 * i, jt), (2 * i + 1, -1.0), err, w);
    }

    for (rule, &is_kept) in constraints.iter().zip(kept.iter()) {
        if !is_kept {
            continue;
        }
        add_rule_row(*rule, params, dim, h, g);
    }
}

fn add_rule_row(rule: RoomConstraint, params: &[f64], dim: usize, h: &mut [f64], g: &mut [f64]) {
    match rule {
        RoomConstraint::Parallel { a, b, sigma_deg } => {
            let sigma = clean_sigma(sigma_deg, MIN_RULE_SIGMA_DEG).to_radians();
            let err = wrap_half_pi(params[2 * a] - params[2 * b]);
            let w = 1.0 / (sigma * sigma);
            add_row_2(h, g, dim, (2 * a, 1.0), (2 * b, -1.0), err, w);
        }
        RoomConstraint::Perpendicular { a, b, sigma_deg } => {
            let sigma = clean_sigma(sigma_deg, MIN_RULE_SIGMA_DEG).to_radians();
            let err = wrap_half_pi(params[2 * a] - params[2 * b] - FRAC_PI_2);
            let w = 1.0 / (sigma * sigma);
            add_row_2(h, g, dim, (2 * a, 1.0), (2 * b, -1.0), err, w);
        }
        RoomConstraint::SharedCorner { a, b, c, sigma_px } => {
            let Some(err) = corner_miss(params, a, b, c) else {
                return;
            };
            let sigma = clean_sigma(sigma_px, 0.005);
            let w = 1.0 / (sigma * sigma);
            let cols = [2 * a, 2 * a + 1, 2 * b, 2 * b + 1, 2 * c, 2 * c + 1];
            let mut jac = [0.0_f64; 6];
            for (k, &col) in cols.iter().enumerate() {
                let eps = if col % 2 == 0 { 1e-6 } else { 1e-4 };
                let mut plus = params.to_vec();
                let mut minus = params.to_vec();
                plus[col] += eps;
                minus[col] -= eps;
                if let (Some(fp), Some(fm)) =
                    (corner_miss(&plus, a, b, c), corner_miss(&minus, a, b, c))
                {
                    jac[k] = (fp - fm) / (2.0 * eps);
                }
            }
            for r_i in 0..6 {
                g[cols[r_i]] -= w * jac[r_i] * err;
                for c_i in 0..6 {
                    h[cols[r_i] * dim + cols[c_i]] += w * jac[r_i] * jac[c_i];
                }
            }
        }
    }
}

fn add_row_2(
    h: &mut [f64],
    g: &mut [f64],
    dim: usize,
    (c0, j0): (usize, f64),
    (c1, j1): (usize, f64),
    err: f64,
    w: f64,
) {
    h[c0 * dim + c0] += w * j0 * j0;
    h[c0 * dim + c1] += w * j0 * j1;
    h[c1 * dim + c0] += w * j1 * j0;
    h[c1 * dim + c1] += w * j1 * j1;
    g[c0] -= w * j0 * err;
    g[c1] -= w * j1 * err;
}

fn evaluate_rule(
    rule: RoomConstraint,
    params: &[f64],
    line_count: usize,
    counts: &[usize],
) -> RuleVerdict {
    match rule {
        RoomConstraint::Parallel { a, b, sigma_deg } => {
            if a >= line_count || b >= line_count || a == b || counts[a] == 0 || counts[b] == 0 {
                return dropped(format!(
                    "Dropped parallel rule ({a}, {b}): insufficient observations."
                ));
            }
            let sigma = clean_sigma(sigma_deg, MIN_RULE_SIGMA_DEG);
            let diff_deg = wrap_half_pi(params[2 * a] - params[2 * b])
                .to_degrees()
                .abs();
            if diff_deg / sigma > MAX_RULE_SIGMA {
                dropped(format!(
                    "Dropped parallel rule between lines {a} and {b} (off by {diff_deg:.1} deg, over {MAX_RULE_SIGMA:.0} sigma)."
                ))
            } else {
                kept(format!("Kept parallel rule between lines {a} and {b}."))
            }
        }
        RoomConstraint::Perpendicular { a, b, sigma_deg } => {
            if a >= line_count || b >= line_count || a == b || counts[a] == 0 || counts[b] == 0 {
                return dropped(format!(
                    "Dropped perpendicular rule ({a}, {b}): insufficient observations."
                ));
            }
            let sigma = clean_sigma(sigma_deg, MIN_RULE_SIGMA_DEG);
            let diff_deg = wrap_half_pi(params[2 * a] - params[2 * b] - FRAC_PI_2)
                .to_degrees()
                .abs();
            if diff_deg / sigma > MAX_RULE_SIGMA {
                dropped(format!(
                    "Dropped square rule between lines {a} and {b} (off by {diff_deg:.1} deg, over {MAX_RULE_SIGMA:.0} sigma)."
                ))
            } else {
                kept(format!("Kept square rule between lines {a} and {b}."))
            }
        }
        RoomConstraint::SharedCorner { a, b, c, sigma_px } => {
            if a >= line_count || b >= line_count || c >= line_count || a == b || b == c || a == c {
                return dropped(format!(
                    "Dropped shared-corner rule ({a}, {b}, {c}): invalid lines."
                ));
            }
            if counts[a] == 0 || counts[b] == 0 || counts[c] == 0 {
                return dropped(format!(
                    "Dropped shared-corner rule ({a}, {b}, {c}): insufficient observations."
                ));
            }
            let Some(miss) = corner_miss(params, a, b, c).map(f64::abs) else {
                return dropped(format!(
                    "Dropped shared-corner rule ({a}, {b}, {c}): lines are nearly parallel."
                ));
            };
            let sigma = clean_sigma(sigma_px, 0.005);
            if miss / sigma > MAX_RULE_SIGMA {
                dropped(format!(
                    "Dropped shared-corner rule ({a}, {b}, {c}) (miss {miss:.2} px, over {MAX_RULE_SIGMA:.0} sigma)."
                ))
            } else {
                kept(format!("Kept shared-corner rule ({a}, {b}, {c})."))
            }
        }
    }
}

fn estimate_uncertainties(
    line_count: usize,
    params: &[f64],
    valid: &[LineObservation],
    constraints: &[RoomConstraint],
    kept: &[bool],
) -> (Vec<f64>, Vec<f64>) {
    let dim = line_count * 2;
    let mut h = vec![0.0_f64; dim * dim];
    let mut g = vec![0.0_f64; dim];
    assemble_normal_equations(params, dim, valid, constraints, kept, &mut h, &mut g);
    let mut sig_a = vec![0.0_f64; line_count];
    let mut sig_r = vec![0.0_f64; line_count];
    for i in 0..line_count {
        let ha = h[(2 * i) * dim + (2 * i)];
        let hr = h[(2 * i + 1) * dim + (2 * i + 1)];
        sig_a[i] = if ha > 1e-12 && ha.is_finite() {
            (1.0 / ha).sqrt()
        } else {
            PI
        };
        sig_r[i] = if hr > 1e-12 && hr.is_finite() {
            (1.0 / hr).sqrt()
        } else {
            0.0
        };
    }
    (sig_a, sig_r)
}

fn initial_line(line: usize, valid: &[LineObservation]) -> (f64, f64) {
    let mut n = 0.0_f64;
    let (mut mx, mut my) = (0.0_f64, 0.0_f64);
    for o in valid.iter().filter(|o| o.line == line) {
        n += 1.0;
        mx += o.x;
        my += o.y;
    }
    if n < 1.0 {
        return (0.0, 0.0);
    }
    mx /= n;
    my /= n;
    let (mut sxx, mut sxy, mut syy) = (0.0_f64, 0.0_f64, 0.0_f64);
    for o in valid.iter().filter(|o| o.line == line) {
        let (dx, dy) = (o.x - mx, o.y - my);
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    let principal = 0.5 * sxy.atan2(0.5 * (sxx - syy));
    let theta = principal + FRAC_PI_2;
    let (st, ct) = theta.sin_cos();
    let rho = mx * ct + my * st;
    normalise_line(theta, rho)
}

fn corner_miss(params: &[f64], a: usize, b: usize, c: usize) -> Option<f64> {
    let [x, y] = intersect_params(
        params[2 * a],
        params[2 * a + 1],
        params[2 * b],
        params[2 * b + 1],
    )?;
    let (sc, cc) = params[2 * c].sin_cos();
    let miss = x * cc + y * sc - params[2 * c + 1];
    miss.is_finite().then_some(miss)
}

fn intersect_params(ta: f64, ra: f64, tb: f64, rb: f64) -> Option<[f64; 2]> {
    let (sa, ca) = ta.sin_cos();
    let (sb, cb) = tb.sin_cos();
    let det = ca * sb - sa * cb;
    if !det.is_finite() || det.abs() < MIN_SIN_ANGLE {
        return None;
    }
    let x = (ra * sb - rb * sa) / det;
    let y = (rb * ca - ra * cb) / det;
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

fn solve_linear(n: usize, a: &mut [f64], b: &mut [f64]) -> Option<Vec<f64>> {
    for col in 0..n {
        let mut pivot = col;
        let mut best = a[col * n + col].abs();
        for row in (col + 1)..n {
            let v = a[row * n + col].abs();
            if v > best {
                best = v;
                pivot = row;
            }
        }
        if !best.is_finite() || best < 1e-12 {
            return None;
        }
        if pivot != col {
            for k in col..n {
                a.swap(col * n + k, pivot * n + k);
            }
            b.swap(col, pivot);
        }
        let diag = a[col * n + col];
        for row in (col + 1)..n {
            let f = a[row * n + col] / diag;
            a[row * n + col] = 0.0;
            for k in (col + 1)..n {
                a[row * n + k] -= f * a[col * n + k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0_f64; n];
    for row in (0..n).rev() {
        let mut sum = b[row];
        for k in (row + 1)..n {
            sum -= a[row * n + k] * x[k];
        }
        let val = sum / a[row * n + row];
        if !val.is_finite() {
            return None;
        }
        x[row] = val;
    }
    Some(x)
}

fn normalise_line(mut theta: f64, mut rho: f64) -> (f64, f64) {
    if !theta.is_finite() || !rho.is_finite() {
        return (0.0, 0.0);
    }
    theta = theta.rem_euclid(2.0 * PI);
    if theta >= PI {
        theta -= PI;
        rho = -rho;
    }
    (theta, rho)
}

fn wrap_half_pi(angle: f64) -> f64 {
    let mut d = (angle + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
    if d < -FRAC_PI_2 {
        d += PI;
    }
    d
}

fn clean_sigma(sigma: f64, floor: f64) -> f64 {
    if sigma.is_finite() {
        sigma.max(floor)
    } else {
        floor.max(1.0)
    }
}

fn compute_rms(lines: &[SolvedLine], valid: &[LineObservation]) -> f64 {
    if valid.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = valid
        .iter()
        .map(|o| {
            let l = &lines[o.line];
            let (st, ct) = l.theta.sin_cos();
            let r = o.x * ct + o.y * st - l.rho;
            r * r
        })
        .sum();
    (sum_sq / valid.len() as f64).sqrt()
}

fn kept(message: String) -> RuleVerdict {
    RuleVerdict {
        kept: true,
        message,
    }
}

fn dropped(message: String) -> RuleVerdict {
    RuleVerdict {
        kept: false,
        message,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn line_pts(
        line: usize,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        n: usize,
        sigma: f64,
    ) -> Vec<LineObservation> {
        (0..n)
            .map(|k| {
                let t = k as f64 / (n.saturating_sub(1).max(1)) as f64;
                LineObservation {
                    line,
                    x: x0 + (x1 - x0) * t,
                    y: y0 + (y1 - y0) * t,
                    sigma_px: sigma,
                }
            })
            .collect()
    }

    #[test]
    fn shared_corner_keeps_touching_faces_connected_under_0_05_px() {
        let mut obs = Vec::new();
        // Vertical x = 100, horizontal y = 200, diagonal through (100, 200) shifted by ~0.14 px.
        obs.extend(line_pts(0, 100.0, 20.0, 100.0, 180.0, 12, 0.4));
        obs.extend(line_pts(1, 120.0, 200.0, 280.0, 200.0, 12, 0.4));
        obs.extend(line_pts(2, 140.1, 160.1, 220.1, 80.1, 12, 0.6));
        let rules = [RoomConstraint::SharedCorner {
            a: 0,
            b: 1,
            c: 2,
            sigma_px: 0.05,
        }];
        let report = solve_room_lines(3, &obs, &rules);
        assert!(report.verdicts[0].kept, "{:?}", report.verdicts);
        let corner = intersect_lines(&report.lines[0], &report.lines[1]).unwrap();
        let l2 = &report.lines[2];
        let (st, ct) = l2.theta.sin_cos();
        let miss = (corner[0] * ct + corner[1] * st - l2.rho).abs();
        assert!(miss < 0.05, "shared corner missed by {miss} px");
        assert!(report
            .lines
            .iter()
            .all(|l| l.sigma_offset_px.is_finite() && l.sigma_angle.is_finite()));
    }

    #[test]
    fn nearly_parallel_wall_snaps_straight_while_leaning_door_is_dropped() {
        let mut obs = Vec::new();
        // Line 0: vertical reference (0 deg).
        obs.extend(line_pts(0, 50.0, 0.0, 50.0, 200.0, 20, 1.2));
        // Line 1: tilted only 0.4 deg (2.67 * 0.15 deg -> kept and snapped close to parallel).
        let dx1 = 200.0 * 0.4_f64.to_radians().tan();
        obs.extend(line_pts(1, 150.0, 0.0, 150.0 + dx1, 200.0, 20, 1.2));
        // Line 2: genuinely leaning door at 4.0 deg (26.7 sigma -> dropped, stays leaning).
        let dx2 = 200.0 * 4.0_f64.to_radians().tan();
        obs.extend(line_pts(2, 260.0, 0.0, 260.0 + dx2, 200.0, 20, 1.2));

        let rules = [
            RoomConstraint::Parallel {
                a: 0,
                b: 1,
                sigma_deg: 0.15,
            },
            RoomConstraint::Parallel {
                a: 0,
                b: 2,
                sigma_deg: 0.15,
            },
        ];
        let report = solve_room_lines(3, &obs, &rules);
        assert!(report.verdicts[0].kept, "{:?}", report.verdicts[0]);
        assert!(!report.verdicts[1].kept, "{:?}", report.verdicts[1]);
        assert!(report.verdicts[1].message.contains("Dropped"));
        let diff_1 = wrap_half_pi(report.lines[0].theta - report.lines[1].theta)
            .to_degrees()
            .abs();
        let diff_2 = wrap_half_pi(report.lines[0].theta - report.lines[2].theta)
            .to_degrees()
            .abs();
        assert!(diff_1 < 0.25, "line 1 did not snap: {diff_1} deg");
        assert!(
            (diff_2 - 4.0).abs() < 0.35,
            "door was forced shut: {diff_2} deg"
        );
    }

    #[test]
    fn degenerate_inputs_produce_no_nan_and_do_not_panic() {
        let empty = solve_room_lines(
            0,
            &[],
            &[RoomConstraint::Parallel {
                a: 0,
                b: 1,
                sigma_deg: 1.0,
            }],
        );
        assert!(empty.lines.is_empty());
        assert!(!empty.verdicts[0].kept);

        let junk = [
            LineObservation {
                line: 0,
                x: f64::NAN,
                y: 1.0,
                sigma_px: 0.0,
            },
            LineObservation {
                line: 0,
                x: 5.0,
                y: f64::INFINITY,
                sigma_px: -1.0,
            },
            LineObservation {
                line: 99,
                x: 1.0,
                y: 2.0,
                sigma_px: 0.5,
            },
            LineObservation {
                line: 1,
                x: 10.0,
                y: 20.0,
                sigma_px: 0.5,
            },
        ];
        let report = solve_room_lines(
            2,
            &junk,
            &[RoomConstraint::Perpendicular {
                a: 0,
                b: 1,
                sigma_deg: f64::NAN,
            }],
        );
        assert_eq!(report.lines.len(), 2);
        assert!(!report.verdicts[0].kept);
        for l in &report.lines {
            assert!(l.theta.is_finite() && l.rho.is_finite());
            assert!(l.sigma_angle.is_finite() && l.sigma_offset_px.is_finite());
        }
        assert!(report.rms_px.is_finite());
    }
}
