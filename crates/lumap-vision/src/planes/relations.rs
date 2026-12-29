//! Plane-to-plane and world relation proposals and plain-English explanations for
//! [`super::solve`].
//!
//! Proposes parallel, right-angle, same-plane, equal-depth, upright, and level relations when
//! their angular deviation sits within `3 * sigma + 2` degrees. Every relation is soft: the joint
//! solver keeps it only when the fit score rises by less than `9.0` and no face corner moves the
//! light more than `0.3` camera pixels.

use super::solve::PlaneNode;
use std::f64::consts::FRAC_PI_2;

/// Default multiplier on angle uncertainty when proposing relations.
pub const DEFAULT_PROPOSE_SIGMA_MULT: f64 = 3.0;
/// Default extra angular slack (degrees) when proposing relations.
pub const DEFAULT_PROPOSE_EXTRA_DEG: f64 = 2.0;
/// Default angular sigma (degrees) for parallel, right-angle, upright, and level constraints.
pub const DEFAULT_ANGLE_SIGMA_DEG: f64 = 0.5;
/// Default maximum allowed score rise (test (a)) to keep a relation.
pub const DEFAULT_MAX_SCORE_RISE: f64 = 9.0;
/// Default maximum allowed light movement in camera pixels (test (b)) to keep a relation.
pub const DEFAULT_MAX_LIGHT_MOVE_PX: f64 = 0.3;
/// Maximum plane-offset gap for proposing a same-plane relation (relief units).
pub const DEFAULT_SAME_PLANE_TOL: f64 = 0.08;
/// Maximum depth gap for proposing an equal-depth relation (in caller's scale units).
pub const DEFAULT_EQUAL_DEPTH_TOL: f64 = 0.05;

/// Kind of geometric relation proposed between planes or against the room's vertical.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelationKind {
    /// Two planes have parallel 3D normals.
    Parallel,
    /// Two planes meet at a right angle (90 degrees).
    RightAngle,
    /// Two planes share the same 3-number equation `k(u, v) = a*u + b*v + c`.
    SamePlane,
    /// Two planes (e.g. a pair of shelves) sit at the same depth.
    EqualDepth,
    /// Plane normal is perpendicular to the room vertical (a wall or door).
    Upright,
    /// Plane normal is parallel to the room vertical (a floor, ceiling, or shelf top).
    Level,
}

/// One proposed soft relation between plane `a` and optional plane `b`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneRelation {
    /// First plane index.
    pub a: usize,
    /// Second plane index (`None` for single-plane `Upright` / `Level` relations).
    pub b: Option<usize>,
    /// Kind of relation.
    pub kind: RelationKind,
    /// Measured angle deviation (degrees) from the ideal relation before snapping.
    pub measured_deg: f64,
    /// Effective uncertainty (degrees) for this relation.
    pub sigma_deg: f64,
    /// Measured offset/depth gap for `SamePlane` or `EqualDepth`.
    pub offset_diff: f64,
}

impl PlaneRelation {
    /// Relative strength (smaller = closer to exact relation = tried first).
    #[must_use]
    pub fn strength_score(&self) -> f64 {
        let s = self.sigma_deg.max(0.05);
        match self.kind {
            RelationKind::SamePlane | RelationKind::EqualDepth => self.offset_diff.abs(),
            RelationKind::Parallel
            | RelationKind::RightAngle
            | RelationKind::Upright
            | RelationKind::Level => self.measured_deg.abs() / s,
        }
    }
}

/// Thresholds controlling relation proposal and keep/drop acceptance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelationConfig {
    /// Multiplier on uncertainty when proposing a relation (`3.0`).
    pub propose_sigma_mult: f64,
    /// Additional degrees of tolerance when proposing a relation (`2.0`).
    pub propose_extra_deg: f64,
    /// Angular standard deviation (degrees) for angle relations (`0.5`).
    pub angle_sigma_deg: f64,
    /// Maximum allowed objective rise (test (a): `< 9.0`).
    pub max_score_rise: f64,
    /// Maximum allowed corner light displacement in camera pixels (test (b): `<= 0.3`).
    pub max_light_move_px: f64,
    /// Same-plane coefficient tolerance.
    pub same_plane_tol: f64,
    /// Equal-depth tolerance.
    pub equal_depth_tol: f64,
}

impl Default for RelationConfig {
    fn default() -> Self {
        Self {
            propose_sigma_mult: DEFAULT_PROPOSE_SIGMA_MULT,
            propose_extra_deg: DEFAULT_PROPOSE_EXTRA_DEG,
            angle_sigma_deg: DEFAULT_ANGLE_SIGMA_DEG,
            max_score_rise: DEFAULT_MAX_SCORE_RISE,
            max_light_move_px: DEFAULT_MAX_LIGHT_MOVE_PX,
            same_plane_tol: DEFAULT_SAME_PLANE_TOL,
            equal_depth_tol: DEFAULT_EQUAL_DEPTH_TOL,
        }
    }
}

/// Keep/drop verdict for one proposed relation after testing it against the readings.
#[derive(Debug, Clone, PartialEq)]
pub struct RelationDecision {
    /// Relation that was tested.
    pub relation: PlaneRelation,
    /// `true` when both test (a) (`score_delta < 9`) and test (b) (`max_light_move_px <= 0.3`)
    /// passed.
    pub kept: bool,
    /// Increase in weighted score caused by adding this relation.
    pub score_delta: f64,
    /// Worst displacement of any face corner in camera pixels.
    pub max_light_move_px: f64,
    /// Plain-English explanation shown beside the surface.
    pub label: String,
}

/// Smallest unoriented angle between two 3D vectors, in degrees (`0..=90`).
#[must_use]
pub fn normal_angle_deg(a: [f64; 3], b: [f64; 3]) -> Option<f64> {
    let na = norm3(a)?;
    let nb = norm3(b)?;
    let dot = (na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2])
        .abs()
        .clamp(0.0, 1.0);
    Some(dot.acos().to_degrees())
}

/// Angle between a plane normal and the plane perpendicular to `vertical` (0 = upright), in
/// degrees.
#[must_use]
pub fn upright_error_deg(normal: [f64; 3], vertical: [f64; 3]) -> Option<f64> {
    let n = norm3(normal)?;
    let v = norm3(vertical)?;
    let dot = (n[0] * v[0] + n[1] * v[1] + n[2] * v[2])
        .abs()
        .clamp(0.0, 1.0);
    let ang_from_v = dot.acos();
    Some((FRAC_PI_2 - ang_from_v).abs().to_degrees())
}

fn norm3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len.is_finite() && len > 1e-9).then_some([v[0] / len, v[1] / len, v[2] / len])
}

/// Proposes candidate relations ranked strongest first.
///
/// Without 3D normals / vertical direction, only same-plane relations are proposed (paired with
/// creases and photo edges in [`super::solve`]).
#[must_use]
pub fn propose_relations(
    nodes: &[PlaneNode],
    vertical: Option<[f64; 3]>,
    cfg: &RelationConfig,
) -> Vec<PlaneRelation> {
    let angle_limit = cfg.propose_sigma_mult * cfg.angle_sigma_deg + cfg.propose_extra_deg;
    let mut out = Vec::new();
    for i in 0..nodes.len() {
        if let (Some(n), Some(v)) = (nodes[i].normal_3d, vertical) {
            if let Some(level_err) = normal_angle_deg(n, v) {
                if level_err <= angle_limit {
                    out.push(PlaneRelation {
                        a: i,
                        b: None,
                        kind: RelationKind::Level,
                        measured_deg: level_err,
                        sigma_deg: cfg.angle_sigma_deg,
                        offset_diff: 0.0,
                    });
                }
            }
            if let Some(up_err) = upright_error_deg(n, v) {
                if up_err <= angle_limit {
                    out.push(PlaneRelation {
                        a: i,
                        b: None,
                        kind: RelationKind::Upright,
                        measured_deg: up_err,
                        sigma_deg: cfg.angle_sigma_deg,
                        offset_diff: 0.0,
                    });
                }
            }
        }
        for j in (i + 1)..nodes.len() {
            propose_pair(nodes, i, j, angle_limit, cfg, &mut out);
        }
    }
    out.sort_by(|x, y| x.strength_score().total_cmp(&y.strength_score()));
    out
}

fn propose_pair(
    nodes: &[PlaneNode],
    i: usize,
    j: usize,
    angle_limit: f64,
    cfg: &RelationConfig,
    out: &mut Vec<PlaneRelation>,
) {
    let pi = nodes[i].initial;
    let pj = nodes[j].initial;
    let diff = (pi.a - pj.a)
        .abs()
        .max((pi.b - pj.b).abs())
        .max((pi.c - pj.c).abs());
    if diff <= cfg.same_plane_tol {
        out.push(PlaneRelation {
            a: i,
            b: Some(j),
            kind: RelationKind::SamePlane,
            measured_deg: 0.0,
            sigma_deg: cfg.angle_sigma_deg,
            offset_diff: diff,
        });
    }
    if let (Some(di), Some(dj)) = (nodes[i].depth, nodes[j].depth) {
        let gap = (di - dj).abs();
        if gap <= cfg.equal_depth_tol {
            out.push(PlaneRelation {
                a: i,
                b: Some(j),
                kind: RelationKind::EqualDepth,
                measured_deg: 0.0,
                sigma_deg: cfg.angle_sigma_deg,
                offset_diff: gap,
            });
        }
    }
    if let (Some(ni), Some(nj)) = (nodes[i].normal_3d, nodes[j].normal_3d) {
        if let Some(ang) = normal_angle_deg(ni, nj) {
            let right_err = (90.0 - ang).abs();
            if ang <= angle_limit {
                out.push(PlaneRelation {
                    a: i,
                    b: Some(j),
                    kind: RelationKind::Parallel,
                    measured_deg: ang,
                    sigma_deg: cfg.angle_sigma_deg,
                    offset_diff: 0.0,
                });
            } else if right_err <= angle_limit {
                out.push(PlaneRelation {
                    a: i,
                    b: Some(j),
                    kind: RelationKind::RightAngle,
                    measured_deg: right_err,
                    sigma_deg: cfg.angle_sigma_deg,
                    offset_diff: 0.0,
                });
            }
        }
    }
}

/// Formats a plain-English label for one relation decision.
#[must_use]
pub fn plain_label(relation: &PlaneRelation, kept: bool, other_name: Option<&str>) -> String {
    let target = other_name.unwrap_or("the wall");
    match (relation.kind, kept) {
        (RelationKind::RightAngle, true) => format!("Square to {target}"),
        (RelationKind::RightAngle, false) => {
            format!(
                "Stands open by {:.0} degrees",
                relation.measured_deg.round()
            )
        }
        (RelationKind::Parallel, true) => format!("Parallel to {target}"),
        (RelationKind::Parallel, false) => {
            format!("Tilted by {:.1} degrees", relation.measured_deg)
        }
        (RelationKind::SamePlane, true) => format!("On the same plane as {target}"),
        (RelationKind::SamePlane, false) => format!("Offset from {target}"),
        (RelationKind::EqualDepth, true) => format!("Same depth as {target}"),
        (RelationKind::EqualDepth, false) => format!("Different depth from {target}"),
        (RelationKind::Upright, true) => "Upright".to_string(),
        (RelationKind::Upright, false) => {
            format!("Leans by {:.1} degrees", relation.measured_deg)
        }
        (RelationKind::Level, true) => "Level".to_string(),
        (RelationKind::Level, false) => {
            format!("Slopes by {:.1} degrees", relation.measured_deg)
        }
    }
}
