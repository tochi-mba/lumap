//! Automatic soft-rule discovery across a room's fitted lines and face loops.
//!
//! Inspects the unconstrained fit from [`super::lines::solve_room_lines`] and proposes:
//! - near-parallel opposite edges on four-sided faces,
//! - near-square (`90°`) adjacent edges around each face loop,
//! - shared corners where a third line from another face passes close to a corner intersection,
//! - horizontal/vertical alignment hints for user-facing explanations.
//!
//! Every proposed rule is soft: [`super::lines::solve_room_lines`] drops any rule that fights
//! the edge observations by more than `3 sigma`.

use super::lines::{intersect_lines, RoomConstraint, SolvedLine};
use std::collections::HashSet;
use std::f64::consts::{FRAC_PI_2, PI};

/// Default angular tolerance (degrees) for proposing a parallel rule.
pub const DEFAULT_PARALLEL_TOL_DEG: f64 = 2.0;
/// Default angular tolerance (degrees) for proposing a perpendicular (square) rule.
pub const DEFAULT_SQUARE_TOL_DEG: f64 = 2.0;
/// Default miss distance (pixels) for proposing a shared-corner rule.
pub const DEFAULT_CORNER_TOL_PX: f64 = 3.0;
/// Default angular sigma (degrees) assigned to discovered parallel/square rules.
pub const DEFAULT_RULE_SIGMA_DEG: f64 = 0.5;
/// Default positional sigma (pixels) assigned to discovered shared-corner rules.
pub const DEFAULT_CORNER_SIGMA_PX: f64 = 0.3;

/// One face defined as an ordered loop of line indices (`0..line_count`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceSpec {
    /// Stable face identifier (e.g. `"wall"`, `"door"`, `"frame"`).
    pub id: String,
    /// Ordered line indices around the face perimeter.
    pub edges: Vec<usize>,
}

/// A proposed soft geometric rule paired with a plain-English description.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleProposal {
    /// Constraint handed to [`super::lines::solve_room_lines`].
    pub constraint: RoomConstraint,
    /// Plain-English summary explaining what looks aligned.
    pub description: String,
}

/// Whether a line appears roughly horizontal or vertical in the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentKind {
    /// Nearly horizontal (`theta` near `90°`).
    Horizontal,
    /// Nearly vertical (`theta` near `0°` or `180°`).
    Vertical,
}

/// Informational alignment hint for a single solved line.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentHint {
    /// Line index.
    pub line: usize,
    /// Horizontal or vertical alignment.
    pub kind: AlignmentKind,
    /// Deviation from exact horizontal/vertical in degrees.
    pub offset_deg: f64,
    /// Plain-English description (e.g. `"Edge 0 looks horizontal"`).
    pub description: String,
}

/// Thresholds controlling automatic soft-rule discovery.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscoveryConfig {
    /// Maximum angle difference (degrees) to propose a parallel rule.
    pub parallel_tol_deg: f64,
    /// Maximum deviation from `90°` (degrees) to propose a perpendicular rule.
    pub square_tol_deg: f64,
    /// Maximum miss (pixels) to propose a three-line shared-corner rule.
    pub corner_tol_px: f64,
    /// Sigma (degrees) assigned to proposed parallel rules.
    pub parallel_sigma_deg: f64,
    /// Sigma (degrees) assigned to proposed perpendicular rules.
    pub square_sigma_deg: f64,
    /// Sigma (pixels) assigned to proposed shared-corner rules.
    pub corner_sigma_px: f64,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            parallel_tol_deg: DEFAULT_PARALLEL_TOL_DEG,
            square_tol_deg: DEFAULT_SQUARE_TOL_DEG,
            corner_tol_px: DEFAULT_CORNER_TOL_PX,
            parallel_sigma_deg: DEFAULT_RULE_SIGMA_DEG,
            square_sigma_deg: DEFAULT_RULE_SIGMA_DEG,
            corner_sigma_px: DEFAULT_CORNER_SIGMA_PX,
        }
    }
}

/// Discovers soft parallel, perpendicular, and shared-corner rules across `faces`.
#[must_use]
pub fn discover_rules(
    faces: &[FaceSpec],
    lines: &[SolvedLine],
    cfg: &DiscoveryConfig,
) -> Vec<RuleProposal> {
    let mut out = Vec::new();
    let mut seen_pairs: HashSet<(u8, usize, usize)> = HashSet::new();
    let mut seen_triples: HashSet<(usize, usize, usize)> = HashSet::new();

    for face in faces {
        discover_face_pairs(face, lines, cfg, &mut seen_pairs, &mut out);
    }
    discover_shared_corners(faces, lines, cfg, &mut seen_triples, &mut out);
    out
}

/// Discovers plain-English horizontal and vertical alignment hints for `lines`.
#[must_use]
pub fn discover_alignment_hints(lines: &[SolvedLine], tol_deg: f64) -> Vec<AlignmentHint> {
    let tol = if tol_deg.is_finite() {
        tol_deg.max(0.0)
    } else {
        0.0
    };
    let mut hints = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if !line.theta.is_finite() {
            continue;
        }
        let off_h = angle_diff_deg(line.theta, FRAC_PI_2);
        let off_v = angle_diff_deg(line.theta, 0.0);
        if off_h <= tol && off_h <= off_v {
            hints.push(AlignmentHint {
                line: idx,
                kind: AlignmentKind::Horizontal,
                offset_deg: off_h,
                description: format!("Edge {idx} looks horizontal ({off_h:.1} deg off)."),
            });
        } else if off_v <= tol {
            hints.push(AlignmentHint {
                line: idx,
                kind: AlignmentKind::Vertical,
                offset_deg: off_v,
                description: format!("Edge {idx} looks vertical ({off_v:.1} deg off)."),
            });
        }
    }
    hints
}

fn discover_face_pairs(
    face: &FaceSpec,
    lines: &[SolvedLine],
    cfg: &DiscoveryConfig,
    seen: &mut HashSet<(u8, usize, usize)>,
    out: &mut Vec<RuleProposal>,
) {
    let n = face.edges.len();
    if n < 3 {
        return;
    }
    // Opposite edges on four-sided faces.
    if n == 4 {
        for (i, j) in [(0, 2), (1, 3)] {
            let (a, b) = (face.edges[i], face.edges[j]);
            if valid_pair(a, b, lines.len())
                && angle_diff_deg(lines[a].theta, lines[b].theta) <= cfg.parallel_tol_deg
            {
                let key = (0, a.min(b), a.max(b));
                if seen.insert(key) {
                    out.push(RuleProposal {
                        constraint: RoomConstraint::Parallel {
                            a: key.1,
                            b: key.2,
                            sigma_deg: cfg.parallel_sigma_deg,
                        },
                        description: format!(
                            "Edges {} and {} on {} look parallel.",
                            key.1, key.2, face.id
                        ),
                    });
                }
            }
        }
    }
    // Adjacent edges meeting near 90 degrees.
    for i in 0..n {
        let (a, b) = (face.edges[i], face.edges[(i + 1) % n]);
        if !valid_pair(a, b, lines.len()) {
            continue;
        }
        let sq_err = (90.0 - angle_diff_deg(lines[a].theta, lines[b].theta)).abs();
        if sq_err <= cfg.square_tol_deg {
            let key = (1, a.min(b), a.max(b));
            if seen.insert(key) {
                out.push(RuleProposal {
                    constraint: RoomConstraint::Perpendicular {
                        a: key.1,
                        b: key.2,
                        sigma_deg: cfg.square_sigma_deg,
                    },
                    description: format!(
                        "Edges {} and {} on {} look square.",
                        key.1, key.2, face.id
                    ),
                });
            }
        }
    }
}

fn discover_shared_corners(
    faces: &[FaceSpec],
    lines: &[SolvedLine],
    cfg: &DiscoveryConfig,
    seen: &mut HashSet<(usize, usize, usize)>,
    out: &mut Vec<RuleProposal>,
) {
    let tol = if cfg.corner_tol_px.is_finite() {
        cfg.corner_tol_px.max(0.0)
    } else {
        0.0
    };
    for face in faces {
        let n = face.edges.len();
        if n < 3 {
            continue;
        }
        for i in 0..n {
            let (a, b) = (face.edges[i], face.edges[(i + 1) % n]);
            if !valid_pair(a, b, lines.len()) {
                continue;
            }
            let Some(pt) = intersect_lines(&lines[a], &lines[b]) else {
                continue;
            };
            for other in faces {
                if other.id == face.id {
                    continue;
                }
                for &c in &other.edges {
                    if c >= lines.len() || c == a || c == b {
                        continue;
                    }
                    let (sc, cc) = lines[c].theta.sin_cos();
                    let miss = (pt[0] * cc + pt[1] * sc - lines[c].rho).abs();
                    if miss <= tol {
                        let key = sort3(a, b, c);
                        if seen.insert(key) {
                            out.push(RuleProposal {
                                constraint: RoomConstraint::SharedCorner {
                                    a,
                                    b,
                                    c,
                                    sigma_px: cfg.corner_sigma_px,
                                },
                                description: format!(
                                    "Shared corner between lines {a}, {b}, and {c} ({}).",
                                    other.id
                                ),
                            });
                        }
                    }
                }
            }
        }
    }
}

fn valid_pair(a: usize, b: usize, len: usize) -> bool {
    a != b && a < len && b < len
}

fn sort3(a: usize, b: usize, c: usize) -> (usize, usize, usize) {
    let mut s = [a, b, c];
    s.sort_unstable();
    (s[0], s[1], s[2])
}

/// Smallest unoriented angle between two normal angles, in `[0, 90]` degrees.
#[must_use]
pub fn angle_diff_deg(theta_a: f64, theta_b: f64) -> f64 {
    if !theta_a.is_finite() || !theta_b.is_finite() {
        return 90.0;
    }
    let mut d = (theta_a - theta_b + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
    if d < -FRAC_PI_2 {
        d += PI;
    }
    d.abs().to_degrees()
}
