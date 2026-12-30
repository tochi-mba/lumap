//! Whole-room joint solver coordinating [`super::rules`] and [`super::lines`].
//!
//! Runs an unconstrained line fit, discovers candidate soft rules across faces, executes the
//! joint damped Gauss-Newton solve (which drops any rule fighting the data by `> 3 sigma`), and
//! materialises face corners through a canonical `(min, max)` edge-pair cache so touching faces
//! receive **bit-identical** corner coordinates.

use super::lines::{
    intersect_lines, solve_room_lines, LineObservation, RoomConstraint, RuleVerdict, SolvedLine,
};
use super::planes::{CHECK_CLOSE_EDGES_MSG, GUESS_FACE_MSG};
use super::rules::{
    discover_alignment_hints, discover_rules, AlignmentHint, DiscoveryConfig, FaceSpec,
    RuleProposal,
};
use crate::planes::{solve_planes, CreaseConstraint, PlaneNode, PlaneSolveResult, RelationConfig};
use std::collections::HashMap;

/// One solved face with exact canonical corner coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedFace {
    /// Face identifier from [`FaceSpec::id`].
    pub id: String,
    /// Ordered line indices around the face perimeter.
    pub edges: Vec<usize>,
    /// Corner coordinates produced from consecutive line intersections.
    pub corners: Vec<[f64; 2]>,
    /// `true` when the face had fewer than 3 edges or any corner could not be intersected.
    pub guessed: bool,
    /// Optional plain-English note (e.g. `"A guess: drag the corners if it is off"`).
    pub note: Option<&'static str>,
}

/// Complete output of [`solve_whole_room`].
#[derive(Debug, Clone, PartialEq)]
pub struct RoomSolveResult {
    /// Jointly solved lines in index order.
    pub lines: Vec<SolvedLine>,
    /// Solved faces with bit-identical shared corners.
    pub faces: Vec<SolvedFace>,
    /// Soft rules proposed automatically before the joint solve.
    pub proposals: Vec<RuleProposal>,
    /// Per-rule verdicts (`kept` vs `dropped`) in order: `extra_constraints` then `proposals`.
    pub verdicts: Vec<RuleVerdict>,
    /// Horizontal/vertical alignment hints on the solved lines.
    pub alignment_hints: Vec<AlignmentHint>,
    /// Root-mean-square residual across valid observations, in pixels.
    pub rms_px: f64,
    /// Gauss-Newton iterations executed in the final solve.
    pub iterations: usize,
}

/// Combined output of the unified room solver joining planes and shared lines.
#[derive(Debug, Clone, PartialEq)]
pub struct UnifiedRoomSolve {
    /// Solved three-number planes and relation verdicts.
    pub planes: PlaneSolveResult,
    /// Solved shared lines and canonical face corner loops.
    pub geometry: RoomSolveResult,
    /// Plain-English notice when close edges were kept separate for review.
    pub close_edge_notes: Vec<&'static str>,
}

/// Runs the single unified room solve: first refines all planes with creases and relation tests,
/// then fits all shared room lines and builds bit-identical canonical face corners.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn solve_whole_room_with_planes(
    plane_nodes: &[PlaneNode],
    creases: &[CreaseConstraint],
    vertical: Option<[f64; 3]>,
    plane_cfg: &RelationConfig,
    line_count: usize,
    observations: &[LineObservation],
    faces: &[FaceSpec],
    extra_constraints: &[RoomConstraint],
    rule_cfg: &DiscoveryConfig,
) -> UnifiedRoomSolve {
    let planes = solve_planes(plane_nodes, creases, vertical, plane_cfg);
    let geometry = solve_whole_room(line_count, observations, faces, extra_constraints, rule_cfg);
    let close_edge_notes = find_close_edge_notes(&geometry.lines);
    UnifiedRoomSolve {
        planes,
        geometry,
        close_edge_notes,
    }
}

fn find_close_edge_notes(lines: &[SolvedLine]) -> Vec<&'static str> {
    let mut notes = Vec::new();
    for i in 0..lines.len() {
        for j in (i + 1)..lines.len() {
            let ang = super::rules::angle_diff_deg(lines[i].theta, lines[j].theta);
            let gap = (lines[i].rho - lines[j].rho).abs();
            if ang <= 1.0 && gap > 0.5 && gap <= 8.0 {
                notes.push(CHECK_CLOSE_EDGES_MSG);
                return notes;
            }
        }
    }
    notes
}

/// Jointly fits all room lines, applies discovered + extra soft rules (dropping contradictions),
/// and builds face corner loops with bit-identical shared corners.
#[must_use]
pub fn solve_whole_room(
    line_count: usize,
    observations: &[LineObservation],
    faces: &[FaceSpec],
    extra_constraints: &[RoomConstraint],
    cfg: &DiscoveryConfig,
) -> RoomSolveResult {
    let initial = solve_room_lines(line_count, observations, &[]);
    let proposals = discover_rules(faces, &initial.lines, cfg);

    let mut all_constraints = Vec::with_capacity(extra_constraints.len() + proposals.len());
    all_constraints.extend_from_slice(extra_constraints);
    for prop in &proposals {
        all_constraints.push(prop.constraint);
    }

    let report = solve_room_lines(line_count, observations, &all_constraints);
    let mut corner_cache: HashMap<(usize, usize), [f64; 2]> = HashMap::new();
    let solved_faces = faces
        .iter()
        .map(|face| build_solved_face(face, &report.lines, &mut corner_cache))
        .collect();
    let alignment_hints = discover_alignment_hints(&report.lines, cfg.parallel_tol_deg);

    RoomSolveResult {
        lines: report.lines,
        faces: solved_faces,
        proposals,
        verdicts: report.verdicts,
        alignment_hints,
        rms_px: report.rms_px,
        iterations: report.iterations,
    }
}

/// Computes the canonical intersection of lines `a` and `b`, keyed by `(min(a, b), max(a, b))`
/// so reversed winding order yields the exact same `f64` bit pattern.
#[must_use]
pub fn canonical_corner<S: std::hash::BuildHasher>(
    a: usize,
    b: usize,
    lines: &[SolvedLine],
    cache: &mut HashMap<(usize, usize), [f64; 2], S>,
) -> Option<[f64; 2]> {
    if a == b || a >= lines.len() || b >= lines.len() {
        return None;
    }
    let key = (a.min(b), a.max(b));
    if let Some(&hit) = cache.get(&key) {
        return Some(hit);
    }
    let pt = intersect_lines(&lines[key.0], &lines[key.1])?;
    cache.insert(key, pt);
    Some(pt)
}

fn build_solved_face(
    face: &FaceSpec,
    lines: &[SolvedLine],
    cache: &mut HashMap<(usize, usize), [f64; 2]>,
) -> SolvedFace {
    let n = face.edges.len();
    if n < 3 {
        return SolvedFace {
            id: face.id.clone(),
            edges: face.edges.clone(),
            corners: Vec::new(),
            guessed: true,
            note: Some(GUESS_FACE_MSG),
        };
    }
    let mut corners = Vec::with_capacity(n);
    let mut guessed = false;
    for i in 0..n {
        let a = face.edges[i];
        let b = face.edges[(i + 1) % n];
        if let Some(pt) = canonical_corner(a, b, lines, cache) {
            corners.push(pt);
        } else {
            guessed = true;
            corners.push([0.0, 0.0]);
        }
    }
    SolvedFace {
        id: face.id.clone(),
        edges: face.edges.clone(),
        corners,
        guessed,
        note: guessed.then_some(GUESS_FACE_MSG),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::rules::angle_diff_deg;
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    fn seg(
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
                let t = k as f64 / n.saturating_sub(1).max(1) as f64;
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
    fn canonical_corner_cache_returns_bit_identical_coords_regardless_of_winding() {
        let lines = [
            SolvedLine {
                theta: 0.13,
                rho: 120.5,
                sigma_angle: 0.01,
                sigma_offset_px: 0.2,
                observations: 10,
            },
            SolvedLine {
                theta: 1.48,
                rho: 240.25,
                sigma_angle: 0.01,
                sigma_offset_px: 0.2,
                observations: 10,
            },
        ];
        let mut cache = HashMap::new();
        let ab = canonical_corner(0, 1, &lines, &mut cache).unwrap();
        let ba = canonical_corner(1, 0, &lines, &mut cache).unwrap();
        assert_eq!(ab[0].to_bits(), ba[0].to_bits());
        assert_eq!(ab[1].to_bits(), ba[1].to_bits());
    }

    #[test]
    fn synthetic_wall_door_frame_and_leaning_ramp_share_corners_and_preserve_ramp() {
        let mut obs = Vec::new();
        // Wall: lines 0 (top y=0), 1 (right x=400), 2 (bottom y=300), 3 (left x=0).
        obs.extend(seg(0, 20.0, 0.0, 380.0, 0.0, 12, 0.5));
        obs.extend(seg(1, 400.0, 20.0, 400.0, 280.0, 12, 0.5));
        obs.extend(seg(2, 20.0, 300.0, 380.0, 300.0, 12, 0.5));
        obs.extend(seg(3, 0.0, 20.0, 0.0, 280.0, 12, 0.5));

        // Door sharing wall edges 0 (top), 2 (bottom), 3 (left) plus its own right edge 4 (x=120).
        obs.extend(seg(4, 120.0, 20.0, 120.0, 280.0, 12, 0.5));

        // Picture frame inside wall: lines 5 (y=60), 6 (x=310), 7 (y=160), 8 (x=210).
        obs.extend(seg(5, 220.0, 60.0, 300.0, 60.0, 10, 0.5));
        obs.extend(seg(6, 310.0, 70.0, 310.0, 150.0, 10, 0.5));
        obs.extend(seg(7, 220.0, 160.0, 300.0, 160.0, 10, 0.5));
        obs.extend(seg(8, 210.0, 70.0, 210.0, 150.0, 10, 0.5));

        // Genuinely leaning ramp tilted 6.0 deg from horizontal (line 9).
        let dy = 200.0 * 6.0_f64.to_radians().tan();
        obs.extend(seg(9, 150.0, 240.0, 350.0, 240.0 + dy, 16, 0.5));

        let faces = [
            FaceSpec {
                id: "wall".into(),
                edges: vec![0, 1, 2, 3],
            },
            FaceSpec {
                id: "door".into(),
                edges: vec![0, 4, 2, 3],
            },
            FaceSpec {
                id: "frame".into(),
                edges: vec![5, 6, 7, 8],
            },
        ];
        // Explicitly ask to make the ramp parallel to the horizontal top wall edge -> must drop!
        let extra = [RoomConstraint::Parallel {
            a: 0,
            b: 9,
            sigma_deg: 0.5,
        }];
        let res = solve_whole_room(10, &obs, &faces, &extra, &DiscoveryConfig::default());

        assert_eq!(res.faces.len(), 3);
        assert!(res.faces.iter().all(|f| !f.guessed && f.corners.len() == 4));
        // Wall corner (2, 3) and Door corner (2, 3) must match bit-identically.
        let wall_bl = res.faces[0].corners[2];
        let door_bl = res.faces[1].corners[2];
        assert_eq!(wall_bl[0].to_bits(), door_bl[0].to_bits());
        assert_eq!(wall_bl[1].to_bits(), door_bl[1].to_bits());
        // Wall corner (3, 0) and Door corner (3, 0) must match bit-identically.
        let wall_tl = res.faces[0].corners[3];
        let door_tl = res.faces[1].corners[3];
        assert_eq!(wall_tl[0].to_bits(), door_tl[0].to_bits());
        assert_eq!(wall_tl[1].to_bits(), door_tl[1].to_bits());

        // Forced horizontal rule on the 6-degree ramp is dropped and ramp stays leaning.
        assert!(!res.verdicts[0].kept, "{:?}", res.verdicts[0]);
        assert!(res.verdicts[0].message.contains("Dropped"));
        let ramp_deg = angle_diff_deg(res.lines[9].theta, FRAC_PI_2);
        assert!(
            (ramp_deg - 6.0).abs() < 0.35,
            "ramp angle changed to {ramp_deg}"
        );
        assert!(!res.proposals.is_empty());
        assert!(!res.alignment_hints.is_empty());
        assert!(res.rms_px.is_finite());
    }

    #[test]
    fn degenerate_face_is_marked_guessed_without_panicking() {
        let faces = [
            FaceSpec {
                id: "tiny".into(),
                edges: vec![0, 1],
            },
            FaceSpec {
                id: "oob".into(),
                edges: vec![0, 99, 2],
            },
        ];
        let res = solve_whole_room(3, &[], &faces, &[], &DiscoveryConfig::default());
        assert!(res.faces[0].guessed);
        assert_eq!(res.faces[0].note, Some(GUESS_FACE_MSG));
        assert!(res.faces[1].guessed);
        assert_eq!(res.faces[1].note, Some(GUESS_FACE_MSG));
        assert!(res
            .lines
            .iter()
            .all(|l| l.theta.is_finite() && l.rho.is_finite()));
    }

    #[test]
    fn unified_solver_joins_planes_and_shared_lines_and_flags_close_edges() {
        use crate::planes::{Plane3, PlaneReading};
        let p = Plane3::new(0.0, 0.0, 1.0);
        let readings = vec![
            PlaneReading {
                u: 0.0,
                v: 0.0,
                k: 1.0,
                sigma: 0.05,
            },
            PlaneReading {
                u: 1.0,
                v: 0.0,
                k: 1.0,
                sigma: 0.05,
            },
            PlaneReading {
                u: 0.0,
                v: 1.0,
                k: 1.0,
                sigma: 0.05,
            },
            PlaneReading {
                u: 1.0,
                v: 1.0,
                k: 1.0,
                sigma: 0.05,
            },
        ];
        let node =
            PlaneNode::from_readings("wall", &readings, p, vec![[0.0, 0.0], [1.0, 1.0]], 1.0);
        let mut obs = Vec::new();
        obs.extend(seg(0, 10.0, 0.0, 200.0, 0.0, 10, 0.5));
        obs.extend(seg(1, 200.0, 10.0, 200.0, 150.0, 10, 0.5));
        obs.extend(seg(2, 10.0, 150.0, 200.0, 150.0, 10, 0.5));
        obs.extend(seg(3, 0.0, 10.0, 0.0, 150.0, 10, 0.5));
        // Close parallel edge 5 px away from top edge (door frame vs door).
        obs.extend(seg(4, 10.0, 5.0, 200.0, 5.0, 10, 0.5));
        let faces = [FaceSpec {
            id: "wall".into(),
            edges: vec![0, 1, 2, 3],
        }];
        let out = solve_whole_room_with_planes(
            &[node],
            &[],
            None,
            &RelationConfig::default(),
            5,
            &obs,
            &faces,
            &[],
            &DiscoveryConfig::default(),
        );
        assert_eq!(out.planes.planes.len(), 1);
        assert!(!out.geometry.faces[0].guessed);
        assert_eq!(out.close_edge_notes, vec![CHECK_CLOSE_EDGES_MSG]);
    }
}
