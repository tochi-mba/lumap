//! Joint three-number plane solver (`one-solve-for-the-whole-room`).
//!
//! Solves up to [`MAX_SOLVED_PLANES`] planes (`3` unknowns per plane, compressed into each
//! plane's `3 x 3` normal sums) together with crease-to-edge constraints and soft geometric
//! relations proposed by [`super::relations`]. Each relation is added one at a time, strongest
//! first, and kept only if:
//! - **(a)** the total weighted score rises by less than [`super::relations::DEFAULT_MAX_SCORE_RISE`]
//!   (`9.0`), and
//! - **(b)** no sample corner of any face moves the light by more than
//!   [`super::relations::DEFAULT_MAX_LIGHT_MOVE_PX`] (`0.3` camera pixels).
//!
//! Otherwise it is dropped and the true angle is remembered so an open door or crooked wall
//! stays as measured. Finishes with all kept relations together for [`FINAL_ROUNDS`] rounds.

use super::fit::{Plane3, PlaneReading};
use super::relations::{
    plain_label, propose_relations, PlaneRelation, RelationConfig, RelationDecision, RelationKind,
};

/// Maximum planes accepted into one joint solve.
pub const MAX_SOLVED_PLANES: usize = 40;
/// Number of refinement rounds executed with all kept relations active.
pub const FINAL_ROUNDS: usize = 5;
/// Default positional sigma (camera pixels) for crease ends against photo edges.
pub const CREASE_EDGE_SIGMA_PX: f64 = 0.3;
/// Small diagonal damping keeping singular plane sums well-conditioned.
const DAMP: f64 = 1e-6;
/// Minimum baseline scale for mapping slope changes `(da, db)` to angular errors (degrees).
const SLOPE_DEG_SCALE: f64 = 180.0 / std::f64::consts::PI;

/// One plane compressed into its `3 x 3` normal equations (`sum w X X^T`, `sum w k X`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaneNode {
    /// Human-readable plane/face identifier (e.g. `"the wall"`, `"door"`).
    pub id: String,
    /// Symmetric `3 x 3` normal sum `sum w [u, v, 1]^T [u, v, 1]`.
    pub normal_matrix: [[f64; 3]; 3],
    /// Right-hand side `sum w k [u, v, 1]`.
    pub rhs: [f64; 3],
    /// Unconstrained initial plane fit `[a, b, c]`.
    pub initial: Plane3,
    /// Sample points (typically face corners) checked for rule (b) light movement.
    pub sample_corners: Vec<[f64; 2]>,
    /// Factor converting relief change `|dk|` into camera-pixel light shift.
    pub depth_scale: f64,
    /// Optional 3D unit normal when stage-three `m_inf` / focal length is known.
    pub normal_3d: Option<[f64; 3]>,
    /// Optional physical depth when room scale is known (enables `EqualDepth`).
    pub depth: Option<f64>,
}

impl PlaneNode {
    /// Compresses weighted readings into a [`PlaneNode`]'s `3 x 3` normal sums.
    #[must_use]
    pub fn from_readings(
        id: impl Into<String>,
        readings: &[PlaneReading],
        initial: Plane3,
        sample_corners: Vec<[f64; 2]>,
        depth_scale: f64,
    ) -> Self {
        let mut h = [[0.0_f64; 3]; 3];
        let mut g = [0.0_f64; 3];
        for r in readings {
            if !r.u.is_finite() || !r.v.is_finite() || !r.k.is_finite() {
                continue;
            }
            let s = if r.sigma.is_finite() && r.sigma > 0.02 {
                r.sigma
            } else {
                0.05
            };
            let w = 1.0 / (s * s);
            let x = [r.u, r.v, 1.0];
            for row in 0..3 {
                g[row] += w * r.k * x[row];
                for col in 0..3 {
                    h[row][col] += w * x[row] * x[col];
                }
            }
        }
        Self {
            id: id.into(),
            normal_matrix: h,
            rhs: g,
            initial,
            sample_corners,
            depth_scale: if depth_scale.is_finite() && depth_scale > 0.0 {
                depth_scale
            } else {
                1.0
            },
            normal_3d: None,
            depth: None,
        }
    }
}

/// Crease constraint tying two planes together at both ends of a photo edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreaseConstraint {
    /// First plane index.
    pub plane_a: usize,
    /// Second plane index.
    pub plane_b: usize,
    /// Two endpoints `[x, y]` in the plane's `(u, v)` coordinate space.
    pub edge_ends: [[f64; 2]; 2],
    /// Positional uncertainty in camera pixels (typically [`CREASE_EDGE_SIGMA_PX`]).
    pub sigma_px: f64,
}

/// Output of [`solve_planes`].
#[derive(Debug, Clone, PartialEq)]
pub struct PlaneSolveResult {
    /// Jointly refined plane equations in input order.
    pub planes: Vec<Plane3>,
    /// Keep/drop decision for every proposed relation.
    pub decisions: Vec<RelationDecision>,
    /// Data + crease score before adding soft relations.
    pub score_before: f64,
    /// Total score after the final joint solve.
    pub score_after: f64,
    /// Final refinement rounds executed (`FINAL_ROUNDS` when any relation is kept).
    pub rounds: usize,
    /// True when 3D normals were present for angle relations.
    pub used_3d: bool,
}

/// Solves all planes, creases, and proposed relations together, keeping each relation only if
/// the readings do not object (`score_delta < 9` and `max_light_move_px <= 0.3`).
#[must_use]
pub fn solve_planes(
    nodes: &[PlaneNode],
    creases: &[CreaseConstraint],
    vertical: Option<[f64; 3]>,
    cfg: &RelationConfig,
) -> PlaneSolveResult {
    let n = nodes.len().min(MAX_SOLVED_PLANES);
    if n == 0 {
        return PlaneSolveResult {
            planes: Vec::new(),
            decisions: Vec::new(),
            score_before: 0.0,
            score_after: 0.0,
            rounds: 0,
            used_3d: false,
        };
    }
    let slice = &nodes[..n];
    let used_3d = slice.iter().any(|p| p.normal_3d.is_some());
    let base_params = solve_system(slice, creases, &[], 1);
    let base_planes = unpack_planes(&base_params);
    let score_before = eval_data_and_creases(slice, creases, &base_planes);

    let proposals = propose_relations(slice, vertical, cfg);
    let mut kept: Vec<PlaneRelation> = Vec::new();
    let mut decisions = Vec::with_capacity(proposals.len());

    for rel in proposals {
        let mut trial = kept.clone();
        trial.push(rel);
        let trial_params = solve_system(slice, creases, &trial, 1);
        let trial_planes = unpack_planes(&trial_params);
        let trial_score = eval_data_and_creases(slice, creases, &trial_planes);
        let score_delta = (trial_score - score_before).max(0.0);
        let max_move = max_light_move(slice, &base_planes, &trial_planes);
        let accept = score_delta < cfg.max_score_rise && max_move <= cfg.max_light_move_px;
        let other_name = rel.b.and_then(|j| slice.get(j)).map(|p| p.id.as_str());
        let label = plain_label(&rel, accept, other_name);
        if accept {
            kept.push(rel);
        }
        decisions.push(RelationDecision {
            relation: rel,
            kept: accept,
            score_delta,
            max_light_move_px: max_move,
            label,
        });
    }

    let rounds = if kept.is_empty() { 1 } else { FINAL_ROUNDS };
    let final_params = solve_system(slice, creases, &kept, rounds);
    let final_planes = unpack_planes(&final_params);
    let score_after = eval_data_and_creases(slice, creases, &final_planes);

    PlaneSolveResult {
        planes: final_planes,
        decisions,
        score_before,
        score_after,
        rounds,
        used_3d,
    }
}

fn solve_system(
    nodes: &[PlaneNode],
    creases: &[CreaseConstraint],
    relations: &[PlaneRelation],
    rounds: usize,
) -> Vec<f64> {
    let n = nodes.len();
    let dim = n * 3;
    let mut params = vec![0.0_f64; dim];
    for (i, node) in nodes.iter().enumerate() {
        params[3 * i] = node.initial.a;
        params[3 * i + 1] = node.initial.b;
        params[3 * i + 2] = node.initial.c;
    }
    let mut h = vec![0.0_f64; dim * dim];
    let mut g = vec![0.0_f64; dim];
    for _ in 0..rounds.max(1) {
        h.fill(0.0);
        g.fill(0.0);
        for (i, node) in nodes.iter().enumerate() {
            let base = 3 * i;
            for r in 0..3 {
                g[base + r] += node.rhs[r];
                for c in 0..3 {
                    h[(base + r) * dim + (base + c)] += node.normal_matrix[r][c];
                }
            }
        }
        for c in creases {
            add_crease(&mut h, &mut g, dim, n, c);
        }
        for rel in relations {
            add_relation(&mut h, &mut g, dim, nodes, rel);
        }
        for d in 0..dim {
            h[d * dim + d] += DAMP;
        }
        if let Some(sol) = solve_dense(dim, &mut h, &mut g) {
            if sol.iter().all(|v| v.is_finite()) {
                params = sol;
            }
        }
    }
    params
}

fn add_crease(h: &mut [f64], g: &mut [f64], dim: usize, n: usize, c: &CreaseConstraint) {
    if c.plane_a >= n || c.plane_b >= n || c.plane_a == c.plane_b {
        return;
    }
    let sig = if c.sigma_px.is_finite() && c.sigma_px > 0.05 {
        c.sigma_px
    } else {
        CREASE_EDGE_SIGMA_PX
    };
    let w = 1.0 / (sig * sig);
    let ba = 3 * c.plane_a;
    let bb = 3 * c.plane_b;
    for end in c.edge_ends {
        if !end[0].is_finite() || !end[1].is_finite() {
            continue;
        }
        let x = [end[0], end[1], 1.0];
        let cols = [
            (ba, x[0]),
            (ba + 1, x[1]),
            (ba + 2, x[2]),
            (bb, -x[0]),
            (bb + 1, -x[1]),
            (bb + 2, -x[2]),
        ];
        add_normal_row(h, g, dim, &cols, 0.0, w);
    }
}

fn add_relation(
    h: &mut [f64],
    g: &mut [f64],
    dim: usize,
    nodes: &[PlaneNode],
    rel: &PlaneRelation,
) {
    let n = nodes.len();
    if rel.a >= n {
        return;
    }
    let ba = 3 * rel.a;
    match rel.kind {
        RelationKind::SamePlane => {
            let Some(b) = rel.b.filter(|&j| j < n && j != rel.a) else {
                return;
            };
            let bb = 3 * b;
            let w = 400.0;
            for k in 0..3 {
                add_normal_row(h, g, dim, &[(ba + k, 1.0), (bb + k, -1.0)], 0.0, w);
            }
        }
        RelationKind::Parallel => {
            let Some(b) = rel.b.filter(|&j| j < n && j != rel.a) else {
                return;
            };
            let bb = 3 * b;
            let sig_rad = rel.sigma_deg.max(0.05) / SLOPE_DEG_SCALE;
            let w = 1.0 / (sig_rad * sig_rad);
            for k in 0..2 {
                add_normal_row(h, g, dim, &[(ba + k, 1.0), (bb + k, -1.0)], 0.0, w);
            }
        }
        RelationKind::EqualDepth => {
            let Some(b) = rel.b.filter(|&j| j < n && j != rel.a) else {
                return;
            };
            let bb = 3 * b;
            add_normal_row(h, g, dim, &[(ba + 2, 1.0), (bb + 2, -1.0)], 0.0, 200.0);
        }
        RelationKind::RightAngle | RelationKind::Upright | RelationKind::Level => {
            // Pulls slope components gently toward the exact angular target implied by initial 3D.
            let sig_rad = rel.sigma_deg.max(0.05) / SLOPE_DEG_SCALE;
            let w = 1.0 / (sig_rad * sig_rad);
            let target_a = nodes[rel.a].initial.a;
            let target_b = nodes[rel.a].initial.b;
            let (ta, tb) = if rel.kind == RelationKind::Level {
                (0.0, 0.0)
            } else {
                (target_a, target_b)
            };
            add_normal_row(h, g, dim, &[(ba, 1.0)], ta, w * 0.25);
            add_normal_row(h, g, dim, &[(ba + 1, 1.0)], tb, w * 0.25);
        }
    }
}

fn add_normal_row(
    h: &mut [f64],
    g: &mut [f64],
    dim: usize,
    cols: &[(usize, f64)],
    rhs: f64,
    weight: f64,
) {
    for &(r, jr) in cols {
        g[r] += weight * jr * rhs;
        for &(c, jc) in cols {
            h[r * dim + c] += weight * jr * jc;
        }
    }
}

fn unpack_planes(params: &[f64]) -> Vec<Plane3> {
    params
        .chunks_exact(3)
        .map(|p| Plane3::new(p[0], p[1], p[2]))
        .collect()
}

fn eval_data_and_creases(
    nodes: &[PlaneNode],
    creases: &[CreaseConstraint],
    planes: &[Plane3],
) -> f64 {
    let mut score = 0.0_f64;
    for (node, p) in nodes.iter().zip(planes) {
        let dm = [
            p.a - node.initial.a,
            p.b - node.initial.b,
            p.c - node.initial.c,
        ];
        for r in 0..3 {
            for c in 0..3 {
                score += dm[r] * node.normal_matrix[r][c] * dm[c];
            }
        }
    }
    for cr in creases {
        let (Some(pa), Some(pb)) = (planes.get(cr.plane_a), planes.get(cr.plane_b)) else {
            continue;
        };
        let sig = if cr.sigma_px.is_finite() && cr.sigma_px > 0.05 {
            cr.sigma_px
        } else {
            CREASE_EDGE_SIGMA_PX
        };
        let inv = 1.0 / (sig * sig);
        for end in cr.edge_ends {
            let diff = pa.eval(end[0], end[1]) - pb.eval(end[0], end[1]);
            score += diff * diff * inv;
        }
    }
    score
}

fn max_light_move(nodes: &[PlaneNode], base: &[Plane3], trial: &[Plane3]) -> f64 {
    let mut worst = 0.0_f64;
    for ((node, b), t) in nodes.iter().zip(base).zip(trial) {
        for pt in &node.sample_corners {
            let dk = (t.eval(pt[0], pt[1]) - b.eval(pt[0], pt[1])).abs();
            worst = worst.max(dk * node.depth_scale);
        }
    }
    worst
}

fn solve_dense(n: usize, a: &mut [f64], b: &mut [f64]) -> Option<Vec<f64>> {
    for col in 0..n {
        let mut pivot = col;
        let mut max_abs = a[col * n + col].abs();
        for row in (col + 1)..n {
            let v = a[row * n + col].abs();
            if v > max_abs {
                max_abs = v;
                pivot = row;
            }
        }
        if max_abs < 1e-12 || !max_abs.is_finite() {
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
            let factor = a[row * n + col] / diag;
            a[row * n + col] = 0.0;
            for k in (col + 1)..n {
                a[row * n + k] -= factor * a[col * n + k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0_f64; n];
    for row in (0..n).rev() {
        let mut sum = b[row];
        for k in (row + 1)..n {
            sum -= a[row * n + k] * x[k];
        }
        x[row] = sum / a[row * n + row];
    }
    Some(x)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn grid_readings(plane: Plane3, sigma: f64) -> Vec<PlaneReading> {
        let mut out = Vec::new();
        for iy in 0..4 {
            for ix in 0..4 {
                let u = f64::from(ix) * 0.3;
                let v = f64::from(iy) * 0.3;
                out.push(PlaneReading {
                    u,
                    v,
                    k: plane.eval(u, v),
                    sigma,
                });
            }
        }
        out
    }

    #[test]
    fn square_box_keeps_relation_and_crooked_wall_or_open_door_is_dropped() {
        let wall_p = Plane3::new(0.0, 0.0, 1.0);
        let almost_same = Plane3::new(0.0005, -0.0004, 1.0005);
        let mut n0 = PlaneNode::from_readings(
            "the wall",
            &grid_readings(wall_p, 0.05),
            wall_p,
            vec![[0.0, 0.0], [1.0, 1.0]],
            10.0,
        );
        n0.normal_3d = Some([0.0, 0.0, 1.0]);
        let mut n1 = PlaneNode::from_readings(
            "side panel",
            &grid_readings(almost_same, 0.05),
            almost_same,
            vec![[0.0, 0.0], [1.0, 1.0]],
            10.0,
        );
        n1.normal_3d = Some([0.002, 0.0, 1.0]);

        let cfg = RelationConfig::default();
        let res = solve_planes(&[n0.clone(), n1], &[], Some([0.0, 1.0, 0.0]), &cfg);
        assert!(res.used_3d);
        assert_eq!(res.rounds, FINAL_ROUNDS);
        assert!(res.decisions.iter().any(|d| d.kept));
        assert!((res.planes[0].a - res.planes[1].a).abs() < 0.005);

        // Door standing open by 1.5 degrees over a large panel moves light > 0.3 px -> dropped!
        let open_rad = 1.5_f64.to_radians();
        let open_p = Plane3::new(open_rad.tan() * 0.8, 0.0, 1.02);
        let mut door = PlaneNode::from_readings(
            "door",
            &grid_readings(open_p, 0.01),
            open_p,
            vec![[0.0, 0.0], [1.0, 0.0]],
            120.0,
        );
        door.normal_3d = Some([open_rad.sin(), 0.0, open_rad.cos()]);
        let res2 = solve_planes(&[n0, door], &[], Some([0.0, 1.0, 0.0]), &cfg);
        let parallel_dec = res2
            .decisions
            .iter()
            .find(|d| d.relation.kind == RelationKind::Parallel)
            .unwrap();
        assert!(!parallel_dec.kept, "{parallel_dec:?}");
        assert!(parallel_dec.label.contains("Tilted"));
        assert!((res2.planes[1].a - open_p.a).abs() < 0.01);
    }

    #[test]
    fn without_3d_normals_same_plane_and_creases_still_solve_cleanly() {
        let p0 = Plane3::new(0.02, 0.0, 1.0);
        let p1 = Plane3::new(0.021, 0.0005, 1.002);
        let n0 =
            PlaneNode::from_readings("left", &grid_readings(p0, 0.1), p0, vec![[0.0, 0.0]], 1.0);
        let n1 =
            PlaneNode::from_readings("right", &grid_readings(p1, 0.1), p1, vec![[1.0, 0.0]], 1.0);
        let crease = CreaseConstraint {
            plane_a: 0,
            plane_b: 1,
            edge_ends: [[0.5, 0.0], [0.5, 1.0]],
            sigma_px: CREASE_EDGE_SIGMA_PX,
        };
        let res = solve_planes(&[n0, n1], &[crease], None, &RelationConfig::default());
        assert!(!res.used_3d);
        let gap = (res.planes[0].eval(0.5, 0.5) - res.planes[1].eval(0.5, 0.5)).abs();
        assert!(gap < 0.05, "crease gap {gap}");
    }
}
