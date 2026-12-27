//! Checks 3D face normals from the two-scan depth solver against straight edges in the photo.
//!
//! Uses [`crate::calib::directions`] (ADR 0001) to extract straight lines, find room `up`, and
//! find each face's horizontal `level` ray. A vertical face's true normal is perpendicular to the
//! horizontal edge direction lying in it (`dot(n, level) == 0`). If the measured angle exceeds
//! [`MAX_EDGE_ANGLE_DEG`] (3 degrees), the depth answer is refused. Faces with no usable long
//! straight line are marked [`FaceEdgeStatus::NotChecked`], never wrong.

use crate::calib::directions::{
    extract_straight_lines, find_face_level_from_lines, find_room_up, CameraIntrinsics, Direction3,
    PhotoLine, ORTHO_TOL_DEG,
};
use crate::correspondence::ProjectorMap;
use crate::depth::{dot3, len3, norm3, sub3};
use crate::image::Gray;
use crate::lens::LensDistortion;
use crate::stereo_pose::StereoRoom;
use lumap_core::geom::Vec2;

/// Maximum allowed angle between a 3D face normal and a face's photo edges (degrees).
pub const MAX_EDGE_ANGLE_DEG: f64 = ORTHO_TOL_DEG;
/// Margin (pixels) when matching photo line midpoints to a face polygon.
const FACE_LINE_MARGIN_PX: f64 = 6.0;
/// Minimum 3D points on a dominant wall plane before checking it against photo edges.
const MIN_PLANE_POINTS: usize = 20;
/// Minimum inlier fraction for a single dominant plane fit before checking edges.
const MIN_DOMINANT_INLIERS: f64 = 0.70;

/// Plain-English scan message when depth is refused because faces disagree with photo edges.
pub const EDGES_DISAGREE_COPY: &str = "Depth not sure: the walls did not line up with the edges \
     in the photo. Shapes are kept flat. Scan again from another spot for depth.";

/// One 3D face to validate against straight lines in the camera photo.
#[derive(Debug, Clone, Copy)]
pub struct FaceDepth<'a> {
    /// Face normal in the first camera's frame (`x` right, `y` down, `z` forward).
    pub normal: [f64; 3],
    /// Face outline in undistorted camera pixels.
    pub polygon_cam: &'a [Vec2],
    /// Characteristic width of the face in camera pixels.
    pub width_px: f64,
}

/// Result of checking one face against the photo's straight edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaceEdgeStatus {
    /// Face normal agrees with the photo edges within [`MAX_EDGE_ANGLE_DEG`].
    Agreed {
        /// Departure from perpendicular between face normal and photo edge direction (degrees).
        angle_deg: f64,
    },
    /// Face normal disagrees with the photo edges by more than [`MAX_EDGE_ANGLE_DEG`].
    Disagreed {
        /// Departure from perpendicular between face normal and photo edge direction (degrees).
        angle_deg: f64,
    },
    /// No usable long straight edge was found on this face (never treated as wrong).
    NotChecked,
}

/// Summary of checking one or more 3D faces against the photo's straight edges.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeCheck {
    /// Per-face outcome in input order.
    pub faces: Vec<FaceEdgeStatus>,
    /// Largest angle measured across checked faces, if any face was checked.
    pub worst_deg: Option<f64>,
}

impl EdgeCheck {
    /// True when at least one checked face exceeded [`MAX_EDGE_ANGLE_DEG`].
    #[must_use]
    pub fn refused(&self) -> bool {
        self.faces
            .iter()
            .any(|s| matches!(s, FaceEdgeStatus::Disagreed { .. }))
    }

    /// Number of faces that had enough straight photo lines to be checked.
    #[must_use]
    pub fn checked_count(&self) -> usize {
        self.faces
            .iter()
            .filter(|s| !matches!(s, FaceEdgeStatus::NotChecked))
            .count()
    }
}

/// Checks `faces` against pre-extracted straight photo `lines` given room `up` and intrinsics `k`.
#[must_use]
pub fn check_faces(
    faces: &[FaceDepth<'_>],
    lines: &[PhotoLine],
    up: &Direction3,
    k: &CameraIntrinsics,
) -> EdgeCheck {
    let mut statuses = Vec::with_capacity(faces.len());
    let mut worst_deg: Option<f64> = None;
    for face in faces {
        let n_len = len3(face.normal);
        if !n_len.is_finite() || n_len <= 1e-9 || face.polygon_cam.len() < 3 {
            statuses.push(FaceEdgeStatus::NotChecked);
            continue;
        }
        let n = norm3(face.normal);
        let on_face: Vec<PhotoLine> = lines
            .iter()
            .copied()
            .filter(|l| line_inside(l, face.polygon_cam, FACE_LINE_MARGIN_PX))
            .collect();
        let Some(level) = find_face_level_from_lines(&on_face, face.width_px, up, k) else {
            statuses.push(FaceEdgeStatus::NotChecked);
            continue;
        };
        if len3(level.ray) <= 1e-9 || !len3(level.ray).is_finite() {
            statuses.push(FaceEdgeStatus::NotChecked);
            continue;
        }
        let angle_deg = dot3(n, norm3(level.ray))
            .abs()
            .clamp(0.0, 1.0)
            .asin()
            .to_degrees();
        worst_deg = Some(worst_deg.map_or(angle_deg, |prev| prev.max(angle_deg)));
        if angle_deg > MAX_EDGE_ANGLE_DEG {
            statuses.push(FaceEdgeStatus::Disagreed { angle_deg });
        } else {
            statuses.push(FaceEdgeStatus::Agreed { angle_deg });
        }
    }
    EdgeCheck {
        faces: statuses,
        worst_deg,
    }
}

/// Extracts straight lines and room `up` from `photo`, then validates `faces`.
///
/// Returns all [`FaceEdgeStatus::NotChecked`] when no room `up` direction can be established.
#[must_use]
pub fn check_photo_faces(
    photo: &Gray,
    lens: Option<&LensDistortion>,
    k: &CameraIntrinsics,
    faces: &[FaceDepth<'_>],
) -> EdgeCheck {
    let lines = extract_straight_lines(photo, lens);
    let Some(up) = find_room_up(&lines, k) else {
        return EdgeCheck {
            faces: vec![FaceEdgeStatus::NotChecked; faces.len()],
            worst_deg: None,
        };
    };
    check_faces(faces, &lines, &up, k)
}

/// Validates a solved [`StereoRoom`] against the straight edges in `photo`.
///
/// Fits the dominant flat plane when the cloud is mostly one wall; multi-wall or sparse clouds
/// without a clear dominant plane return [`FaceEdgeStatus::NotChecked`] rather than falsely
/// refusing a good room.
#[must_use]
pub fn check_stereo_room(
    room: &StereoRoom,
    map: &ProjectorMap,
    photo: &Gray,
    lens: Option<&LensDistortion>,
    k: &CameraIntrinsics,
) -> EdgeCheck {
    let (w, h) = (room.cloud.width, room.cloud.height);
    let (pw, ph) = (f64::from(map.proj_w), f64::from(map.proj_h));
    if w == 0 || h == 0 || map.proj_w == 0 || map.proj_h == 0 {
        return EdgeCheck {
            faces: Vec::new(),
            worst_deg: None,
        };
    }
    let mut cam_pts = Vec::new();
    let mut world_pts = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let Some(world) = room.cloud.points[y as usize * w as usize + x as usize] else {
                continue;
            };
            let proj_p = Vec2::new(
                (f64::from(x) + 0.5) / f64::from(w) * pw,
                (f64::from(y) + 0.5) / f64::from(h) * ph,
            );
            let Some(raw_cam) = map.sample(proj_p) else {
                continue;
            };
            let cam = lens.map_or(raw_cam, |l| l.undistort(raw_cam));
            if cam.is_finite() && world.iter().all(|v| v.is_finite()) {
                cam_pts.push(cam);
                world_pts.push(world);
            }
        }
    }
    if world_pts.len() < MIN_PLANE_POINTS {
        return EdgeCheck {
            faces: vec![FaceEdgeStatus::NotChecked],
            worst_deg: None,
        };
    }
    let Some((normal, inlier_share)) = dominant_plane_normal(&world_pts) else {
        return EdgeCheck {
            faces: vec![FaceEdgeStatus::NotChecked],
            worst_deg: None,
        };
    };
    if inlier_share < MIN_DOMINANT_INLIERS {
        return EdgeCheck {
            faces: vec![FaceEdgeStatus::NotChecked],
            worst_deg: None,
        };
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &cam_pts {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    let poly = [
        Vec2::new(min_x, min_y),
        Vec2::new(max_x, min_y),
        Vec2::new(max_x, max_y),
        Vec2::new(min_x, max_y),
    ];
    let face = FaceDepth {
        normal,
        polygon_cam: &poly,
        width_px: (max_x - min_x).max(1.0),
    };
    check_photo_faces(photo, lens, k, &[face])
}

fn line_inside(line: &PhotoLine, poly: &[Vec2], margin: f64) -> bool {
    let mid = line.midpoint();
    if point_in_poly(mid, poly) {
        return true;
    }
    poly.iter()
        .zip(poly.iter().cycle().skip(1))
        .take(poly.len())
        .any(|(&a, &b)| point_to_segment(mid, a, b) <= margin)
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let mut j = poly.len().saturating_sub(1);
    for (i, &vi) in poly.iter().enumerate() {
        let vj = poly[j];
        let crosses = ((vi.y > p.y) != (vj.y > p.y))
            && (p.x
                < (vj.x - vi.x) * (p.y - vi.y) / (vj.y - vi.y).abs().max(1e-12)
                    * (vj.y - vi.y).signum()
                    + vi.x);
        if crosses {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn point_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let denom = ab.x * ab.x + ab.y * ab.y;
    if denom <= 1e-12 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / denom).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t))
}

/// Computes the TLS plane normal (smallest eigenvector of 3x3 covariance) and inlier share.
fn dominant_plane_normal(pts: &[[f64; 3]]) -> Option<([f64; 3], f64)> {
    let n = pts.len() as f64;
    let mean = pts.iter().fold([0.0; 3], |acc, p| {
        [acc[0] + p[0] / n, acc[1] + p[1] / n, acc[2] + p[2] / n]
    });
    let mut cov = [[0.0_f64; 3]; 3];
    let mut max_r2 = 0.0_f64;
    for p in pts {
        let d = sub3(*p, mean);
        max_r2 = max_r2.max(dot3(d, d));
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let normal = smallest_eigenvector_3x3(cov)?;
    let tol = max_r2.sqrt().max(1e-6) * 0.05;
    let inliers = pts
        .iter()
        .filter(|p| dot3(sub3(**p, mean), normal).abs() <= tol)
        .count();
    Some((normal, inliers as f64 / n))
}

/// Exact Jacobi eigen-decomposition for a 3x3 symmetric matrix; returns smallest eigenvector.
fn smallest_eigenvector_3x3(mut a: [[f64; 3]; 3]) -> Option<[f64; 3]> {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        let (mut p, mut q, mut best) = (0, 1, a[0][1].abs());
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > best {
                p = i;
                q = j;
                best = a[i][j].abs();
            }
        }
        if best <= 1e-18 {
            break;
        }
        let tau = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = tau.signum() / (tau.abs() + tau.hypot(1.0));
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;
        let (app, aqq, apq) = (a[p][p], a[q][q], a[p][q]);
        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for r in 0..3 {
            if r != p && r != q {
                let (arp, arq) = (a[r][p], a[r][q]);
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
            let (vrp, vrq) = (v[r][p], v[r][q]);
            v[r][p] = c * vrp - s * vrq;
            v[r][q] = s * vrp + c * vrq;
        }
    }
    let idx = (0..3).min_by(|&i, &j| a[i][i].total_cmp(&a[j][j]))?;
    let vec = [v[0][idx], v[1][idx], v[2][idx]];
    (len3(vec).is_finite() && len3(vec) > 1e-12).then(|| norm3(vec))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn test_k() -> CameraIntrinsics {
        CameraIntrinsics {
            focal: 900.0,
            cx: 640.0,
            cy: 360.0,
        }
    }

    fn up_dir() -> Direction3 {
        Direction3 {
            ray: [0.0, -1.0, 0.0],
            error_rad: 0.002,
            cov: [[0.0; 3]; 3],
            inliers: 4,
            total_length: 800.0,
        }
    }

    /// Builds horizontal lines belonging to a vertical wall with normal `(sin(yaw), 0, -cos(yaw))`.
    fn wall_lines(k: &CameraIntrinsics, yaw_deg: f64, poly: &[Vec2]) -> Vec<PhotoLine> {
        let yaw = yaw_deg.to_radians();
        let n = [yaw.sin(), 0.0, -yaw.cos()];
        let cx = 0.5 * (poly[0].x + poly[1].x);
        let y0 = poly[0].y;
        let h = poly[2].y - poly[0].y;
        let mut out = Vec::new();
        for frac in [0.2, 0.4, 0.6, 0.8] {
            let ym = y0 + frac * h;
            let p_a = Vec2::new(cx - 120.0, ym);
            let p_b = Vec2::new(cx + 120.0, ym);
            // Project endpoints onto the true wall plane through z = 3.0.
            let hit = |p: Vec2| {
                let r = k.ray(p);
                let t = -3.0 * yaw.cos() / dot3(n, r);
                [r[0] * t, r[1] * t, r[2] * t]
            };
            let wa = hit(p_a);
            let mut wb = hit(p_b);
            wb[1] = wa[1]; // Keep horizontal line at exact constant height y.
            let (Some(pa), Some(pb)) = (k.pixel(wa), k.pixel(wb)) else {
                continue;
            };
            out.push(PhotoLine::new(pa, pb, 80));
        }
        out
    }

    #[test]
    fn true_room_faces_pass_edge_check() {
        let k = test_k();
        let up = up_dir();
        let poly_a = [
            Vec2::new(80.0, 100.0),
            Vec2::new(560.0, 100.0),
            Vec2::new(560.0, 620.0),
            Vec2::new(80.0, 620.0),
        ];
        let poly_b = [
            Vec2::new(720.0, 100.0),
            Vec2::new(1200.0, 100.0),
            Vec2::new(1200.0, 620.0),
            Vec2::new(720.0, 620.0),
        ];
        let mut lines = wall_lines(&k, 0.0, &poly_a);
        lines.extend(wall_lines(&k, 35.0, &poly_b));
        let yaw_b = 35.0_f64.to_radians();
        let faces = [
            FaceDepth {
                normal: [0.0, 0.0, -1.0],
                polygon_cam: &poly_a,
                width_px: 480.0,
            },
            FaceDepth {
                normal: [yaw_b.sin(), 0.0, -yaw_b.cos()],
                polygon_cam: &poly_b,
                width_px: 480.0,
            },
        ];
        let res = check_faces(&faces, &lines, &up, &k);
        assert!(!res.refused(), "{res:?}");
        assert_eq!(res.checked_count(), 2);
        assert!(res.worst_deg.unwrap() < 1.0);
    }

    #[test]
    fn face_turned_five_degrees_is_refused() {
        let k = test_k();
        let up = up_dir();
        let poly = [
            Vec2::new(200.0, 100.0),
            Vec2::new(1080.0, 100.0),
            Vec2::new(1080.0, 620.0),
            Vec2::new(200.0, 620.0),
        ];
        let lines = wall_lines(&k, 0.0, &poly);
        let turn = 5.0_f64.to_radians();
        let face = FaceDepth {
            normal: [turn.sin(), 0.0, -turn.cos()],
            polygon_cam: &poly,
            width_px: 880.0,
        };
        let res = check_faces(&[face], &lines, &up, &k);
        assert!(res.refused(), "5 deg turn must be refused: {res:?}");
        match res.faces[0] {
            FaceEdgeStatus::Disagreed { angle_deg } => {
                assert!(angle_deg > 3.0 && angle_deg < 6.0, "got {angle_deg}");
            }
            other => panic!("expected Disagreed, got {other:?}"),
        }
    }

    #[test]
    fn featureless_face_is_not_checked_never_wrong() {
        let k = test_k();
        let up = up_dir();
        let poly = [
            Vec2::new(200.0, 100.0),
            Vec2::new(800.0, 100.0),
            Vec2::new(800.0, 600.0),
            Vec2::new(200.0, 600.0),
        ];
        let face = FaceDepth {
            normal: [0.0, 0.0, -1.0],
            polygon_cam: &poly,
            width_px: 600.0,
        };
        let res = check_faces(&[face], &[], &up, &k);
        assert!(!res.refused());
        assert_eq!(res.checked_count(), 0);
        assert_eq!(res.faces, vec![FaceEdgeStatus::NotChecked]);
    }
}
