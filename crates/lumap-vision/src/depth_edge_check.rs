//! External sanity check comparing solved depth faces against straight edges in the photo.
//!
//! A two-scan solver can be confident in its own reprojection error and still return a tilted
//! wall. This module compares each solved face against the long straight lines visible on it
//! in the photo (or against shared 3D upright/level axes), refusing depth when any checked face
//! disagrees by more than [`MAX_FACE_EDGE_ANGLE_DEG`] (3 degrees). A face with no long line
//! reports [`FaceCheck::NotChecked`], never wrong.
//!
//! Physical two-scan rig tests and wiring into `lumap-session/src/scan/room3d.rs` remain
//! outside this module.

use lumap_core::geom::Vec2;

/// Maximum allowed angular disagreement (degrees) between a face and its photo edges.
pub const MAX_FACE_EDGE_ANGLE_DEG: f64 = 3.0;

/// Exact plain-English message shown when the photo-edge check refuses solved depth.
pub const DEPTH_NOT_SURE_MSG: &str = "Depth not sure: the walls did not line up with the edges in the photo. Shapes are kept flat. Scan again from another spot for depth.";

/// One long straight edge observed in the photo on a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoLine {
    /// First endpoint in photo coordinates.
    pub a: Vec2,
    /// Second endpoint in photo coordinates.
    pub b: Vec2,
    /// Relative confidence weight (for example edge length in pixels).
    pub weight: f64,
}

impl PhotoLine {
    /// Unit undirected direction along the line, or `None` for degenerate/non-finite lines.
    #[must_use]
    pub fn dir(&self) -> Option<Vec2> {
        if !self.a.is_finite()
            || !self.b.is_finite()
            || !self.weight.is_finite()
            || self.weight <= 0.0
        {
            return None;
        }
        let d = self.b - self.a;
        let len = d.length();
        (len.is_finite() && len >= 1e-6).then_some(d * (1.0 / len))
    }
}

/// One solved face passed into [`check_room_depth`].
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedFace {
    /// Stable identifier for reporting which face disagreed.
    pub id: String,
    /// Solved face outline (closed polygon in photo coordinates).
    pub outline: Vec<Vec2>,
    /// Long straight photo lines lying on this face.
    pub lines_on_face: Vec<PhotoLine>,
}

/// Per-face outcome of the photo-edge agreement check.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaceCheck {
    /// Face aligned with the photo's straight edges within the tolerance.
    Agrees {
        /// Weighted median/worst disagreement angle in degrees.
        angle_deg: f64,
    },
    /// Face had no usable long photo lines, so it could not be checked (never called wrong).
    NotChecked,
    /// Face disagreed with the photo's straight edges beyond the tolerance.
    Disagrees {
        /// Disagreement angle in degrees.
        angle_deg: f64,
    },
}

/// Room-level verdict across all solved faces.
#[derive(Debug, Clone, PartialEq)]
pub enum RoomDepthCheck {
    /// At least one face was checked and every checked face agreed within tolerance.
    Accepted {
        /// Number of faces checked against photo edges.
        checked_faces: usize,
        /// Number of faces with no long photo lines.
        unchecked_faces: usize,
        /// Worst disagreement angle across checked faces (degrees).
        worst_angle_deg: f64,
    },
    /// No face had a usable long photo line (nothing was refused).
    Unchecked {
        /// Total faces present.
        unchecked_faces: usize,
    },
    /// One or more faces disagreed past [`MAX_FACE_EDGE_ANGLE_DEG`]; drop depth and keep flat.
    Refused {
        /// `(face_id, angle_deg)` for each refusing face.
        bad_faces: Vec<(String, f64)>,
        /// Plain-English explanation matching [`DEPTH_NOT_SURE_MSG`].
        message: &'static str,
    },
}

impl RoomDepthCheck {
    /// True when solved depth should be dropped in favour of a flat / single-scan answer.
    #[must_use]
    pub const fn is_refused(&self) -> bool {
        matches!(self, Self::Refused { .. })
    }
}

/// Returns the undirected angle (degrees, `0.0..=90.0`) between two 2D unit directions.
#[must_use]
pub fn undirected_angle_deg(a: Vec2, b: Vec2) -> f64 {
    let dot = a.dot(b).abs().clamp(0.0, 1.0);
    dot.acos().to_degrees()
}

/// Checks one solved face outline against the long straight photo lines observed on it.
#[must_use]
pub fn check_face_against_edges(face: &SolvedFace, max_angle_deg: f64) -> FaceCheck {
    let limit = if max_angle_deg.is_finite() && max_angle_deg > 0.0 {
        max_angle_deg
    } else {
        MAX_FACE_EDGE_ANGLE_DEG
    };
    let face_dirs = outline_edge_dirs(&face.outline);
    if face_dirs.is_empty() || face.lines_on_face.is_empty() {
        return FaceCheck::NotChecked;
    }
    let mut weighted_sum = 0.0;
    let mut weight_total = 0.0;
    for line in &face.lines_on_face {
        let Some(ld) = line.dir() else {
            continue;
        };
        let best_angle = face_dirs
            .iter()
            .map(|&fd| undirected_angle_deg(ld, fd))
            .fold(90.0f64, f64::min);
        weighted_sum += best_angle * line.weight;
        weight_total += line.weight;
    }
    if weight_total <= 1e-9 {
        return FaceCheck::NotChecked;
    }
    let angle_deg = weighted_sum / weight_total;
    if angle_deg > limit {
        FaceCheck::Disagrees { angle_deg }
    } else {
        FaceCheck::Agrees { angle_deg }
    }
}

/// Checks a solved 3D unit face normal against shared room axes (such as upright and level
/// directions from vanishing lines).
///
/// A face aligned with the room lies either parallel to an axis (angle near 0) or perpendicular
/// to it (angle near 90); returns [`FaceCheck::NotChecked`] when `room_axes` is empty.
#[must_use]
pub fn check_face_normal_against_axes(
    normal: [f64; 3],
    room_axes: &[[f64; 3]],
    max_angle_deg: f64,
) -> FaceCheck {
    let Some(n) = unit3(normal) else {
        return FaceCheck::NotChecked;
    };
    if room_axes.is_empty() {
        return FaceCheck::NotChecked;
    }
    let limit = if max_angle_deg.is_finite() && max_angle_deg > 0.0 {
        max_angle_deg
    } else {
        MAX_FACE_EDGE_ANGLE_DEG
    };
    let mut worst_err: Option<f64> = None;
    for &axis in room_axes {
        let Some(a) = unit3(axis) else {
            continue;
        };
        let dot = (n[0] * a[0] + n[1] * a[1] + n[2] * a[2])
            .abs()
            .clamp(0.0, 1.0);
        let angle = dot.acos().to_degrees();
        // Either parallel (0 deg) or perpendicular (90 deg) agrees with an orthogonal room frame.
        let err = angle.min((90.0 - angle).abs());
        worst_err = Some(worst_err.map_or(err, |prev| prev.max(err)));
    }
    let Some(best_err) = worst_err else {
        return FaceCheck::NotChecked;
    };
    if best_err > limit {
        FaceCheck::Disagrees {
            angle_deg: best_err,
        }
    } else {
        FaceCheck::Agrees {
            angle_deg: best_err,
        }
    }
}

/// Evaluates every face of a solved room and returns whether depth passes or must be dropped.
#[must_use]
pub fn check_room_depth(faces: &[SolvedFace], max_angle_deg: f64) -> RoomDepthCheck {
    let mut checked_faces = 0usize;
    let mut unchecked_faces = 0usize;
    let mut worst_angle_deg = 0.0f64;
    let mut bad_faces = Vec::new();

    for face in faces {
        match check_face_against_edges(face, max_angle_deg) {
            FaceCheck::Agrees { angle_deg } => {
                checked_faces += 1;
                worst_angle_deg = worst_angle_deg.max(angle_deg);
            }
            FaceCheck::NotChecked => {
                unchecked_faces += 1;
            }
            FaceCheck::Disagrees { angle_deg } => {
                checked_faces += 1;
                bad_faces.push((face.id.clone(), angle_deg));
            }
        }
    }
    if !bad_faces.is_empty() {
        return RoomDepthCheck::Refused {
            bad_faces,
            message: DEPTH_NOT_SURE_MSG,
        };
    }
    if checked_faces == 0 {
        return RoomDepthCheck::Unchecked { unchecked_faces };
    }
    RoomDepthCheck::Accepted {
        checked_faces,
        unchecked_faces,
        worst_angle_deg,
    }
}

/// Smooth snap weight (`0.0..=1.0`) decaying from `1.0` at exact alignment to `0.0` at
/// `max_angle_deg`.
#[must_use]
pub fn edge_snap_weight(angle_deg: f64, max_angle_deg: f64) -> f64 {
    if !angle_deg.is_finite() || !max_angle_deg.is_finite() || max_angle_deg <= 0.0 {
        return 0.0;
    }
    let t = 1.0 - (angle_deg.abs() / max_angle_deg);
    if t <= 0.0 {
        0.0
    } else {
        let c = t.clamp(0.0, 1.0);
        c * c * (3.0 - 2.0 * c)
    }
}

fn outline_edge_dirs(poly: &[Vec2]) -> Vec<Vec2> {
    if poly.len() < 2 {
        return Vec::new();
    }
    let mut dirs = Vec::with_capacity(poly.len());
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        let d = b - a;
        let len = d.length();
        if len.is_finite() && len >= 1e-6 {
            dirs.push(d * (1.0 / len));
        }
    }
    dirs
}

fn unit3(v: [f64; 3]) -> Option<[f64; 3]> {
    if v.iter().any(|c| !c.is_finite()) {
        return None;
    }
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len.is_finite() && len >= 1e-9).then_some([v[0] / len, v[1] / len, v[2] / len])
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn rotate(poly: &[Vec2], deg: f64) -> Vec<Vec2> {
        let r = deg.to_radians();
        let (s, c) = (r.sin(), r.cos());
        poly.iter()
            .map(|p| Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c))
            .collect()
    }

    fn wall_quad() -> Vec<Vec2> {
        vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(200.0, 0.0),
            Vec2::new(200.0, 120.0),
            Vec2::new(0.0, 120.0),
        ]
    }

    #[test]
    fn true_room_passes_within_three_degrees() {
        let face = SolvedFace {
            id: "back_wall".into(),
            outline: wall_quad(),
            lines_on_face: vec![
                PhotoLine {
                    a: Vec2::new(10.0, 20.0),
                    b: Vec2::new(190.0, 20.0),
                    weight: 180.0,
                },
                PhotoLine {
                    a: Vec2::new(50.0, 10.0),
                    b: Vec2::new(50.0, 110.0),
                    weight: 100.0,
                },
            ],
        };
        let verdict = check_room_depth(&[face], MAX_FACE_EDGE_ANGLE_DEG);
        assert_eq!(
            verdict,
            RoomDepthCheck::Accepted {
                checked_faces: 1,
                unchecked_faces: 0,
                worst_angle_deg: 0.0,
            }
        );
        assert!(!verdict.is_refused());
    }

    #[test]
    fn face_turned_five_degrees_is_refused_with_plain_message() {
        let turned = SolvedFace {
            id: "left_wall".into(),
            outline: rotate(&wall_quad(), 5.0),
            lines_on_face: vec![PhotoLine {
                a: Vec2::new(0.0, 50.0),
                b: Vec2::new(180.0, 50.0),
                weight: 180.0,
            }],
        };
        let RoomDepthCheck::Refused { bad_faces, message } =
            check_room_depth(&[turned], MAX_FACE_EDGE_ANGLE_DEG)
        else {
            panic!("expected Refused when face is turned 5 degrees");
        };
        assert_eq!(bad_faces.len(), 1);
        assert_eq!(bad_faces[0].0, "left_wall");
        assert!((bad_faces[0].1 - 5.0).abs() < 1e-6);
        assert_eq!(message, DEPTH_NOT_SURE_MSG);

        // 3D normal check catches the same 5-degree tilt against room axes.
        let r = 5.0_f64.to_radians();
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let FaceCheck::Disagrees { angle_deg } =
            check_face_normal_against_axes([r.sin(), 0.0, r.cos()], &axes, MAX_FACE_EDGE_ANGLE_DEG)
        else {
            panic!("expected Disagrees for 5-degree tilted 3D normal");
        };
        assert!((angle_deg - 5.0).abs() < 1e-6);
    }

    #[test]
    fn face_with_no_long_line_reports_not_checked_never_wrong() {
        let bare = SolvedFace {
            id: "blank_wall".into(),
            outline: wall_quad(),
            lines_on_face: Vec::new(),
        };
        assert_eq!(
            check_face_against_edges(&bare, MAX_FACE_EDGE_ANGLE_DEG),
            FaceCheck::NotChecked
        );
        let verdict = check_room_depth(&[bare], MAX_FACE_EDGE_ANGLE_DEG);
        assert_eq!(verdict, RoomDepthCheck::Unchecked { unchecked_faces: 1 });
        assert!(!verdict.is_refused());
    }

    #[test]
    fn mixed_room_with_one_good_and_one_unchecked_face_accepts() {
        let good = SolvedFace {
            id: "wall_a".into(),
            outline: wall_quad(),
            lines_on_face: vec![PhotoLine {
                a: Vec2::new(10.0, 30.0),
                b: Vec2::new(180.0, 33.0), // ~0.95 deg off level
                weight: 170.0,
            }],
        };
        let bare = SolvedFace {
            id: "wall_b".into(),
            outline: wall_quad(),
            lines_on_face: Vec::new(),
        };
        let RoomDepthCheck::Accepted {
            checked_faces,
            unchecked_faces,
            worst_angle_deg,
        } = check_room_depth(&[good, bare], MAX_FACE_EDGE_ANGLE_DEG)
        else {
            panic!("expected Accepted");
        };
        assert_eq!(checked_faces, 1);
        assert_eq!(unchecked_faces, 1);
        assert!(worst_angle_deg < MAX_FACE_EDGE_ANGLE_DEG);
    }

    #[test]
    fn non_finite_lines_and_snap_weight_behave_safely() {
        let bad = PhotoLine {
            a: Vec2::new(f64::NAN, 0.0),
            b: Vec2::new(10.0, 0.0),
            weight: 10.0,
        };
        assert_eq!(bad.dir(), None);
        assert_eq!(edge_snap_weight(0.0, 3.0), 1.0);
        assert_eq!(edge_snap_weight(3.0, 3.0), 0.0);
        assert_eq!(edge_snap_weight(5.0, 3.0), 0.0);
        assert_eq!(edge_snap_weight(f64::NAN, 3.0), 0.0);
    }
}
