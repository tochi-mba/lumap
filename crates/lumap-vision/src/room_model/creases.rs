//! Exact crease and step joins so touching faces share one calculated line with zero gaps or
//! double-lit overlaps (`creases-and-steps-meet-exactly`).
//!
//! For every pair of touching faces:
//! - Near-zero relief difference along the border: **crease**, solved directly from both planes'
//!   intersection and combined by inverse-variance weight with the photo edge.
//! - Consistent relief difference over [`MAX_JOIN_SIGMA`] errors: **step**, owned by the nearer
//!   face (larger `k` toward the projector).
//! - Nearly-level planes or `> 3 sigma` disagreement with the photo edge: falls back to the photo
//!   line marked [`EDGE_GUESSED_LABEL`].
//! - Where three creases meet (such as a box corner), `solve_tri_corner` solves `m1 = m2 = m3`
//!   directly for an exact shared corner point.

use super::model::{LineKind, RoomLine, RoomModel};
use lumap_core::geom::Vec2;

/// Maximum disagreement (in combined error sigma) before rejecting a rule or join.
pub const MAX_JOIN_SIGMA: f64 = 3.0;
/// Maximum crease positional error (camera px) allowed before falling back to the photo edge.
pub const MAX_CREASE_ERROR_PX: f64 = 3.0;
/// Plain-English label attached when a join could not be solved cleanly.
pub const EDGE_GUESSED_LABEL: &str = "edge guessed";
/// Plain-English recovery step shown beside an unsure join.
pub const EDGE_GUESSED_HINT: &str = "Drag it to the real edge.";

/// Three-number plane `k(x, y) = c0 * x + c1 * y + c2` with optional `3 x 3` covariance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneCoeff {
    /// Coefficients `[a, b, c]` in `k(x, y) = a*x + b*y + c`.
    pub coeffs: [f64; 3],
    /// Optional `3 x 3` parameter covariance matrix.
    pub cov: Option<[[f64; 3]; 3]>,
}

impl PlaneCoeff {
    /// Creates a plane with coefficients `[a, b, c]` and optional covariance.
    #[must_use]
    pub const fn new(a: f64, b: f64, c: f64, cov: Option<[[f64; 3]; 3]>) -> Self {
        Self {
            coeffs: [a, b, c],
            cov,
        }
    }

    /// Evaluates `k` at point `p`.
    #[must_use]
    pub fn eval(&self, p: Vec2) -> f64 {
        self.coeffs[0] * p.x + self.coeffs[1] * p.y + self.coeffs[2]
    }

    /// Propagated 1-sigma uncertainty of `k` at `p` (`0.05` default when covariance is absent).
    #[must_use]
    pub fn sigma_at(&self, p: Vec2) -> f64 {
        let Some(c) = self.cov else {
            return 0.05;
        };
        let x = [p.x, p.y, 1.0];
        let mut q = 0.0_f64;
        for i in 0..3 {
            for j in 0..3 {
                q += x[i] * c[i][j] * x[j];
            }
        }
        q.max(0.0).sqrt()
    }
}

/// Classification of the shared border between two touching faces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinKind {
    /// Both faces share one plane (paint boundary, no crease or step).
    SamePlane,
    /// Two angled planes meet continuously along one calculated crease line.
    Crease,
    /// Depth jump where `nearer_face` stands in front of `far_face` and owns the edge.
    Step {
        /// Face closer to the projector (larger `k`), owning the edge.
        nearer_face: String,
        /// Face behind the step, clipped against the shared edge.
        far_face: String,
    },
    /// Planes were nearly level or disagreed with the photo edge by over 3 sigma.
    Unknown,
}

/// Solved shared join linking two touching faces.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedJoin {
    /// First face identifier.
    pub face_a: String,
    /// Second face identifier.
    pub face_b: String,
    /// Join classification.
    pub kind: JoinKind,
    /// Canonical shared line (`angle in [0, PI)`), used bit-for-bit by both faces.
    pub line: RoomLine,
    /// Estimated positional error of the shared line (camera pixels).
    pub error_px: f64,
    /// Border segment endpoints projected onto `line`.
    pub ends: [Vec2; 2],
    /// True when the join fell back and should be marked `"edge guessed"`.
    pub guessed: bool,
    /// Optional plain-English status label (`Some(EDGE_GUESSED_LABEL)` when guessed).
    pub note: Option<&'static str>,
}

/// Exact corner where three planes meet (`m1 = m2 = m3`).
#[derive(Debug, Clone, PartialEq)]
pub struct TriCorner {
    /// Three participating face identifiers.
    pub faces: [String; 3],
    /// Exact intersection point where all three planes agree.
    pub point: Vec2,
    /// Maximum pairwise `k` disagreement at `point` (near zero for valid solutions).
    pub residual_px: f64,
    /// True when the three-plane system was well-conditioned and solved cleanly.
    pub snapped: bool,
}

/// One correspondence reading sampled across a candidate step boundary.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepRunSample {
    /// Sample camera position.
    pub pos: Vec2,
    /// Expected unit direction along which projector coordinates jump across a step.
    pub jump_dir: Vec2,
    /// Decoded projector coordinate at `pos`.
    pub proj_coord: Vec2,
}

/// Detected step discontinuity along the projector's jump direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepBreak {
    /// Camera position halfway between the two samples flanking the break.
    pub pos: Vec2,
    /// Signed coordinate jump along `jump_dir` (projector pixels).
    pub jump_signed: f64,
    /// True when the sample after the break lies in front (positive jump).
    pub front_is_positive: bool,
}

fn project_onto_line(line: &RoomLine, p: Vec2) -> Vec2 {
    let d = line.signed_distance(p);
    p - line.normal().scale(d)
}

fn combine_parallel_lines(a: &RoomLine, sa: f64, b: &RoomLine, sb: f64) -> (RoomLine, f64) {
    let (mut ba, mut bo) = (b.angle, b.offset);
    if a.normal().dot(b.normal()) < 0.0 {
        ba += std::f64::consts::PI;
        bo = -bo;
    }
    let wa = 1.0 / sa.max(0.05).powi(2);
    let wb = 1.0 / sb.max(0.05).powi(2);
    let wsum = wa + wb;
    let angle = (wa * a.angle + wb * ba) / wsum;
    let offset = (wa * a.offset + wb * bo) / wsum;
    let (canon_a, canon_o) = RoomLine::canonical(angle, offset);
    let mut out = a.clone();
    out.angle = canon_a;
    out.offset = canon_o;
    let sigma = (1.0 / wsum).sqrt();
    (out, sigma)
}

fn fallback_join(
    face_a: &str,
    face_b: &str,
    border_ends: [Vec2; 2],
    photo_line: Option<(&RoomLine, f64)>,
) -> SharedJoin {
    let (line, error_px) = if let Some((pl, pe)) = photo_line {
        (pl.clone(), pe)
    } else {
        let (angle, offset) =
            RoomLine::from_points(border_ends[0], border_ends[1]).unwrap_or((0.0, 0.0));
        (
            RoomLine {
                id: format!("join-{face_a}-{face_b}"),
                angle,
                offset,
                error: [[0.0; 2]; 2],
                kind: LineKind::Colour,
                plane: face_a.to_string(),
                behind: None,
                seen: 0.0,
                from: Vec::new(),
            },
            MAX_CREASE_ERROR_PX,
        )
    };
    let ends = [
        project_onto_line(&line, border_ends[0]),
        project_onto_line(&line, border_ends[1]),
    ];
    SharedJoin {
        face_a: face_a.to_string(),
        face_b: face_b.to_string(),
        kind: JoinKind::Unknown,
        line,
        error_px,
        ends,
        guessed: true,
        note: Some(EDGE_GUESSED_LABEL),
    }
}

fn build_step_join(
    face_a: &str,
    face_b: &str,
    dk_mid: f64,
    sig_mid: f64,
    border_ends: [Vec2; 2],
    photo_line: Option<(&RoomLine, f64)>,
) -> SharedJoin {
    let (nearer, far) = if dk_mid >= 0.0 {
        (face_a.to_string(), face_b.to_string())
    } else {
        (face_b.to_string(), face_a.to_string())
    };
    let (mut line, err) = if let Some((pl, pe)) = photo_line {
        (pl.clone(), pe)
    } else {
        let (angle, offset) =
            RoomLine::from_points(border_ends[0], border_ends[1]).unwrap_or((0.0, 0.0));
        (
            RoomLine {
                id: format!("step-{nearer}-{far}"),
                angle,
                offset,
                ..RoomLine::default()
            },
            sig_mid,
        )
    };
    line.kind = LineKind::Step;
    line.plane.clone_from(&nearer);
    let ends = [
        project_onto_line(&line, border_ends[0]),
        project_onto_line(&line, border_ends[1]),
    ];
    SharedJoin {
        face_a: face_a.to_string(),
        face_b: face_b.to_string(),
        kind: JoinKind::Step {
            nearer_face: nearer,
            far_face: far,
        },
        line,
        error_px: err,
        ends,
        guessed: false,
        note: None,
    }
}

/// Classifies the join between `face_a` and `face_b` and computes their exact shared line.
///
/// `scale_g` converts relief difference `delta_k` into camera pixels. When `photo_line` is
/// supplied (`(line, sigma_px)`), creases are combined by inverse-variance weighting and flagged
/// [`JoinKind::Unknown`] if they disagree by over [`MAX_JOIN_SIGMA`] combined errors.
#[must_use]
pub fn classify_and_solve_join(
    face_a: &str,
    plane_a: &PlaneCoeff,
    face_b: &str,
    plane_b: &PlaneCoeff,
    border_ends: [Vec2; 2],
    scale_g: f64,
    photo_line: Option<(&RoomLine, f64)>,
) -> SharedJoin {
    let scale = scale_g.max(1e-6);
    let mid = border_ends[0].lerp(border_ends[1], 0.5);
    let diff = [
        plane_a.coeffs[0] - plane_b.coeffs[0],
        plane_a.coeffs[1] - plane_b.coeffs[1],
        plane_a.coeffs[2] - plane_b.coeffs[2],
    ];
    let steep = diff[0].hypot(diff[1]);
    let dk0 = (plane_a.eval(border_ends[0]) - plane_b.eval(border_ends[0])) * scale;
    let dk1 = (plane_a.eval(border_ends[1]) - plane_b.eval(border_ends[1])) * scale;
    let dk_mid = (plane_a.eval(mid) - plane_b.eval(mid)) * scale;
    let sig0 = plane_a
        .sigma_at(border_ends[0])
        .hypot(plane_b.sigma_at(border_ends[0]))
        * scale;
    let sig1 = plane_a
        .sigma_at(border_ends[1])
        .hypot(plane_b.sigma_at(border_ends[1]))
        * scale;
    let sig_mid = plane_a.sigma_at(mid).hypot(plane_b.sigma_at(mid)) * scale;

    // Constant significant step across the whole border -> Step owned by nearer face (larger k).
    if dk0.abs() > MAX_JOIN_SIGMA * sig0.max(0.05)
        && dk1.abs() > MAX_JOIN_SIGMA * sig1.max(0.05)
        && dk0 * dk1 > 0.0
    {
        return build_step_join(face_a, face_b, dk_mid, sig_mid, border_ends, photo_line);
    }

    // Nearly identical parallel planes -> SamePlane.
    if steep < 1e-6 {
        if dk_mid.abs() <= MAX_JOIN_SIGMA * sig_mid.max(0.05) {
            let (angle, offset) =
                RoomLine::from_points(border_ends[0], border_ends[1]).unwrap_or((0.0, 0.0));
            let line = RoomLine {
                id: format!("same-{face_a}-{face_b}"),
                angle,
                offset,
                kind: LineKind::Colour,
                plane: face_a.to_string(),
                seen: 1.0,
                ..RoomLine::default()
            };
            return SharedJoin {
                face_a: face_a.to_string(),
                face_b: face_b.to_string(),
                kind: JoinKind::SamePlane,
                ends: [
                    project_onto_line(&line, border_ends[0]),
                    project_onto_line(&line, border_ends[1]),
                ],
                line,
                error_px: sig_mid,
                guessed: false,
                note: None,
            };
        }
        return fallback_join(face_a, face_b, border_ends, photo_line);
    }

    // Exact crease intersection line: (diff[0]*x + diff[1]*y + diff[2]) = 0.
    let (canon_angle, canon_offset) = RoomLine::canonical(diff[1].atan2(diff[0]), -diff[2] / steep);
    let crease_err = (sig_mid / steep).max(0.05);
    if !crease_err.is_finite() || crease_err > MAX_CREASE_ERROR_PX {
        return fallback_join(face_a, face_b, border_ends, photo_line);
    }
    let mut line = RoomLine {
        id: format!("crease-{face_a}-{face_b}"),
        angle: canon_angle,
        offset: canon_offset,
        error: [[0.0, 0.0], [0.0, crease_err * crease_err]],
        kind: LineKind::Crease,
        plane: face_a.to_string(),
        behind: None,
        seen: 1.0,
        from: vec![face_a.to_string(), face_b.to_string()],
    };
    let mut final_err = crease_err;
    if let Some((pl, photo_err)) = photo_line {
        let gap = pl.signed_distance(project_onto_line(&line, mid)).abs();
        let combined = crease_err.hypot(photo_err.max(0.05));
        if gap > MAX_JOIN_SIGMA * combined {
            return fallback_join(face_a, face_b, border_ends, Some((pl, photo_err)));
        }
        let (merged, merged_err) = combine_parallel_lines(&line, crease_err, pl, photo_err);
        line = merged;
        final_err = merged_err;
    }
    let ends = [
        project_onto_line(&line, border_ends[0]),
        project_onto_line(&line, border_ends[1]),
    ];
    SharedJoin {
        face_a: face_a.to_string(),
        face_b: face_b.to_string(),
        kind: JoinKind::Crease,
        line,
        error_px: final_err,
        ends,
        guessed: false,
        note: None,
    }
}

/// Solves the exact corner where three planes meet (`m1(x, y) = m2(x, y) = m3(x, y)`).
#[must_use]
pub fn solve_tri_corner(faces: [&str; 3], planes: [&PlaneCoeff; 3]) -> Option<TriCorner> {
    let d12 = [
        planes[0].coeffs[0] - planes[1].coeffs[0],
        planes[0].coeffs[1] - planes[1].coeffs[1],
        planes[0].coeffs[2] - planes[1].coeffs[2],
    ];
    let d13 = [
        planes[0].coeffs[0] - planes[2].coeffs[0],
        planes[0].coeffs[1] - planes[2].coeffs[1],
        planes[0].coeffs[2] - planes[2].coeffs[2],
    ];
    let det = d12[0] * d13[1] - d12[1] * d13[0];
    if !det.is_finite() || det.abs() < 1e-9 {
        return None;
    }
    let x = (d12[1] * d13[2] - d12[2] * d13[1]) / det;
    let y = (d12[2] * d13[0] - d12[0] * d13[2]) / det;
    let point = Vec2::new(x, y);
    if !point.is_finite() {
        return None;
    }
    let k0 = planes[0].eval(point);
    let k1 = planes[1].eval(point);
    let k2 = planes[2].eval(point);
    let residual_px = (k0 - k1).abs().max((k0 - k2).abs()).max((k1 - k2).abs());
    Some(TriCorner {
        faces: faces.map(ToString::to_string),
        point,
        residual_px,
        snapped: true,
    })
}

/// Searches a run of readings strictly along each sample's epipolar `jump_dir` for the strongest
/// depth-step discontinuity. Orthogonal jumps are ignored as misreadings.
#[must_use]
pub fn find_step_along_jump(samples: &[StepRunSample], min_jump_px: f64) -> Option<StepBreak> {
    if samples.len() < 2 {
        return None;
    }
    let mut best: Option<(f64, StepBreak)> = None;
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let jlen = a.jump_dir.length();
        if !jlen.is_finite() || jlen < 1e-6 {
            continue;
        }
        let dir = a.jump_dir.scale(1.0 / jlen);
        let delta = b.proj_coord - a.proj_coord;
        let along = delta.dot(dir);
        let perp = delta.cross(dir).abs();
        // Reject jumps mostly perpendicular to the allowed epipolar line.
        if along.abs() < min_jump_px || perp > 0.5 * along.abs() {
            continue;
        }
        if best.is_none_or(|(prev, _)| along.abs() > prev) {
            best = Some((
                along.abs(),
                StepBreak {
                    pos: a.pos.lerp(b.pos, 0.5),
                    jump_signed: along,
                    front_is_positive: along > 0.0,
                },
            ));
        }
    }
    best.map(|(_, brk)| brk)
}

/// Writes every non-guessed [`SharedJoin`] line into `model.line` and replaces each
/// participating face's matching edge reference with that exact shared line ID.
pub fn snap_model_joins(model: &mut RoomModel, joins: &[SharedJoin]) -> usize {
    let mut updated = 0usize;
    for join in joins {
        if join.guessed || join.kind == JoinKind::Unknown {
            continue;
        }
        let shared_id = join.line.id.clone();
        if let Some(existing) = model.line.iter_mut().find(|l| l.id == shared_id) {
            *existing = join.line.clone();
        } else {
            model.line.push(join.line.clone());
        }
        let mid = join.ends[0].lerp(join.ends[1], 0.5);
        for target_id in [&join.face_a, &join.face_b] {
            let Some(face_idx) = model.face.iter().position(|f| &f.id == target_id) else {
                continue;
            };
            let closest = model.face[face_idx]
                .line_loop
                .iter()
                .enumerate()
                .filter_map(|(edge_idx, lid)| {
                    let line = model.line(lid)?;
                    let dist = line.signed_distance(mid).abs();
                    (dist <= 5.0).then_some((dist, edge_idx))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, edge_idx)) = closest {
                model.face[face_idx].line_loop[edge_idx].clone_from(&shared_id);
                updated += 1;
            }
        }
    }
    updated
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::room_model::{build_model, CandidateFace, EdgeHint};

    fn rect_cand(id: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> CandidateFace {
        CandidateFace {
            id: Some(id.into()),
            outline: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
            curve: None,
            kind: "box".into(),
            name: id.into(),
            name_from: "bench".into(),
            size: Some([x1 - x0, y1 - y0]),
            sure: 0.95,
            plane_fit: None,
            edge_hints: vec![
                EdgeHint {
                    kind: LineKind::Crease,
                    seen: 1.0,
                    from: vec!["camera.png".into()],
                    behind: None,
                };
                4
            ],
        }
    }

    #[test]
    fn two_touching_box_faces_share_exact_crease_line() {
        // Plane A: k = 1.0; Plane B: k = 1.0 + 0.05 * (x - 120) -> crease exactly at x = 120.
        let pa = PlaneCoeff::new(0.0, 0.0, 1.0, None);
        let pb = PlaneCoeff::new(0.05, 0.0, -5.0, None);
        let join = classify_and_solve_join(
            "left",
            &pa,
            "right",
            &pb,
            [Vec2::new(120.0, 40.0), Vec2::new(120.0, 140.0)],
            1.0,
            None,
        );
        assert_eq!(join.kind, JoinKind::Crease);
        assert!(!join.guessed);
        assert!(join.line.signed_distance(Vec2::new(120.0, 90.0)).abs() < 1e-6);

        let mut model = build_model(
            "s",
            None,
            vec![
                rect_cand("left", 40.0, 40.0, 120.0, 140.0),
                rect_cand("right", 120.0, 40.0, 200.0, 140.0),
            ],
        );
        let count = snap_model_joins(&mut model, std::slice::from_ref(&join));
        assert_eq!(count, 2);
        assert!(model
            .face("left")
            .unwrap()
            .line_loop
            .contains(&join.line.id));
        assert!(model
            .face("right")
            .unwrap()
            .line_loop
            .contains(&join.line.id));
    }

    #[test]
    fn three_plane_box_corner_solves_exactly() {
        let p0 = PlaneCoeff::new(0.0, 0.0, 1.0, None);
        let p1 = PlaneCoeff::new(0.1, 0.0, -9.0, None); // meets p0 at x = 100
        let p2 = PlaneCoeff::new(0.0, 0.2, -15.0, None); // meets p0 at y = 80
        let corner = solve_tri_corner(["top", "left", "front"], [&p0, &p1, &p2]).unwrap();
        assert!(corner.snapped);
        assert!(corner.point.distance(Vec2::new(100.0, 80.0)) < 1e-6);
        assert!(corner.residual_px < 1e-6);
    }

    #[test]
    fn step_owner_and_epipolar_jump_detection() {
        let front = PlaneCoeff::new(0.0, 0.0, 3.0, None);
        let wall = PlaneCoeff::new(0.0, 0.0, 1.0, None);
        let join = classify_and_solve_join(
            "box",
            &front,
            "wall",
            &wall,
            [Vec2::new(80.0, 40.0), Vec2::new(80.0, 120.0)],
            1.0,
            None,
        );
        assert_eq!(
            join.kind,
            JoinKind::Step {
                nearer_face: "box".into(),
                far_face: "wall".into()
            }
        );

        let dir = Vec2::new(1.0, 0.0);
        let samples = vec![
            StepRunSample {
                pos: Vec2::new(78.0, 80.0),
                jump_dir: dir,
                proj_coord: Vec2::new(160.0, 160.0),
            },
            StepRunSample {
                pos: Vec2::new(79.0, 80.0),
                jump_dir: dir,
                proj_coord: Vec2::new(161.0, 190.0), // Orthogonal noise jump: ignored.
            },
            StepRunSample {
                pos: Vec2::new(80.0, 80.0),
                jump_dir: dir,
                proj_coord: Vec2::new(190.0, 190.0), // Real +29 px jump along dir.
            },
        ];
        let brk = find_step_along_jump(&samples, 8.0).unwrap();
        assert!(brk.front_is_positive);
        assert!((brk.jump_signed - 29.0).abs() < 1e-6);
    }

    #[test]
    fn nearly_level_planes_and_photo_conflict_mark_edge_guessed() {
        let pa = PlaneCoeff::new(0.0, 0.0, 1.0, None);
        let pb = PlaneCoeff::new(0.002, 0.0, 0.76, None); // Very shallow slope -> huge error.
        let level_join = classify_and_solve_join(
            "a",
            &pa,
            "b",
            &pb,
            [Vec2::new(120.0, 40.0), Vec2::new(120.0, 120.0)],
            1.0,
            None,
        );
        assert_eq!(level_join.kind, JoinKind::Unknown);
        assert!(level_join.guessed);
        assert_eq!(level_join.note, Some(EDGE_GUESSED_LABEL));

        // Conflicting photo line 20 px off crease -> Unknown / edge guessed.
        let pc = PlaneCoeff::new(0.05, 0.0, -5.0, None);
        let conflict_photo = RoomLine {
            id: "photo-edge".into(),
            angle: 0.0,
            offset: 140.0,
            ..RoomLine::default()
        };
        let conflict = classify_and_solve_join(
            "a",
            &pa,
            "b",
            &pc,
            [Vec2::new(120.0, 40.0), Vec2::new(120.0, 120.0)],
            1.0,
            Some((&conflict_photo, 0.3)),
        );
        assert_eq!(conflict.kind, JoinKind::Unknown);
        assert!(conflict.guessed);
    }
}
