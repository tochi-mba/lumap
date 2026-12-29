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
use crate::depth::{cross3, dot3, len3, norm3, sub3};
use crate::image::Gray;
use crate::lens::LensDistortion;
use crate::stereo_pose::StereoRoom;
use lumap_core::geom::Vec2;

/// Maximum allowed angle between a 3D face normal and a face's photo edges (degrees).
pub const MAX_EDGE_ANGLE_DEG: f64 = ORTHO_TOL_DEG;
/// Margin (pixels) when matching photo line midpoints to a face polygon.
const FACE_LINE_MARGIN_PX: f64 = 6.0;
/// Minimum 3D points on a fitted wall plane before checking it against photo edges.
const MIN_PLANE_POINTS: usize = 20;
/// Maximum number of distinct 3D plane faces extracted from a stereo room cloud.
const MAX_FACES: usize = 6;
/// Minimum share of valid cloud points a fitted face must hold to be checked.
const MIN_FACE_SHARE: f64 = 0.05;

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
/// Extracts up to [`MAX_FACES`] flat 3D faces from the room cloud, converts each face normal from
/// world axes (`y` up) into camera axes (`y` down), and checks it against straight photo edges
/// lying inside that face's convex hull. Faces with no usable long lines report
/// [`FaceEdgeStatus::NotChecked`] rather than falsely refusing a good room.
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
    let mut pairs = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let Some(world) = room
                .cloud
                .points
                .get(y as usize * w as usize + x as usize)
                .copied()
                .flatten()
            else {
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
                pairs.push((cam, world));
            }
        }
    }
    let extracted = extract_face_planes(&pairs);
    if extracted.is_empty() {
        return EdgeCheck {
            faces: vec![FaceEdgeStatus::NotChecked],
            worst_deg: None,
        };
    }
    let mut hulls: Vec<([f64; 3], Vec<Vec2>, f64)> = Vec::with_capacity(extracted.len());
    for (world_normal, cam_pts) in extracted {
        let hull = convex_hull(&cam_pts);
        if hull.len() < 3 {
            continue;
        }
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &hull {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
        }
        // StereoRoom uses world axes (x right, y up, z forward); CameraIntrinsics uses y down.
        let normal_cam = [world_normal[0], -world_normal[1], world_normal[2]];
        hulls.push((normal_cam, hull, (max_x - min_x).max(1.0)));
    }
    if hulls.is_empty() {
        return EdgeCheck {
            faces: vec![FaceEdgeStatus::NotChecked],
            worst_deg: None,
        };
    }
    let faces: Vec<FaceDepth<'_>> = hulls
        .iter()
        .map(|(normal, poly, width_px)| FaceDepth {
            normal: *normal,
            polygon_cam: poly.as_slice(),
            width_px: *width_px,
        })
        .collect();
    check_photo_faces(photo, lens, k, &faces)
}

/// Deterministic LCG matching `stereo_fit::Dice`.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 32) as usize) % n
    }
}

/// Iteratively extracts up to [`MAX_FACES`] flat 3D planes from `(cam_pt, world_pt)` pairs.
fn extract_face_planes(pairs: &[(Vec2, [f64; 3])]) -> Vec<([f64; 3], Vec<Vec2>)> {
    if pairs.len() < MIN_PLANE_POINTS {
        return Vec::new();
    }
    let mut depths: Vec<f64> = pairs.iter().map(|(_, w)| len3(*w)).collect();
    depths.sort_by(f64::total_cmp);
    let tol = (depths[depths.len() / 2] * 0.015).max(1e-5);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let min_keep = MIN_PLANE_POINTS.max((pairs.len() as f64 * MIN_FACE_SHARE) as usize);

    let mut remaining = pairs.to_vec();
    let mut out = Vec::new();
    let mut rng = Lcg(0x5EED_CAFE);
    for _ in 0..MAX_FACES {
        if remaining.len() < min_keep {
            break;
        }
        let Some((ransac_n, inliers)) = fit_best_plane(&remaining, tol, &mut rng) else {
            break;
        };
        if inliers.len() < min_keep {
            break;
        }
        let mut mask = vec![false; remaining.len()];
        for idx in inliers {
            mask[idx] = true;
        }
        let mut face_cam = Vec::new();
        let mut face_world = Vec::new();
        let mut next = Vec::new();
        for (i, item) in remaining.into_iter().enumerate() {
            if mask[i] {
                face_cam.push(item.0);
                face_world.push(item.1);
            } else {
                next.push(item);
            }
        }
        remaining = next;
        let refined = dominant_plane_normal(&face_world).map_or(ransac_n, |(n, _)| n);
        out.push((refined, face_cam));
    }
    out
}

/// Runs deterministic RANSAC to find the plane with the most inliers within `tol`.
fn fit_best_plane(
    pts: &[(Vec2, [f64; 3])],
    tol: f64,
    rng: &mut Lcg,
) -> Option<([f64; 3], Vec<usize>)> {
    if pts.len() < 3 {
        return None;
    }
    let step = pts.len().div_ceil(400);
    let sample: Vec<[f64; 3]> = pts.iter().step_by(step).map(|(_, w)| *w).collect();
    if sample.len() < 3 {
        return None;
    }
    let mut best: Option<(usize, [f64; 3], [f64; 3])> = None;
    for _ in 0..160 {
        let p = sample[rng.below(sample.len())];
        let q = sample[rng.below(sample.len())];
        let r = sample[rng.below(sample.len())];
        let c = cross3(sub3(q, p), sub3(r, p));
        if len3(c) <= 1e-9 {
            continue;
        }
        let n = norm3(c);
        let count = sample
            .iter()
            .filter(|s| dot3(n, sub3(**s, p)).abs() <= tol)
            .count();
        if best.is_none_or(|(b, _, _)| count > b) {
            best = Some((count, n, p));
        }
    }
    let (_, n, on) = best?;
    let inliers: Vec<usize> = pts
        .iter()
        .enumerate()
        .filter_map(|(i, (_, w))| (dot3(n, sub3(*w, on)).abs() <= tol).then_some(i))
        .collect();
    Some((n, inliers))
}

fn cross2(o: Vec2, a: Vec2, b: Vec2) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

/// Andrew's monotone chain convex hull in 2D camera pixels.
fn convex_hull(points: &[Vec2]) -> Vec<Vec2> {
    let mut pts: Vec<Vec2> = points.iter().copied().filter(|p| p.is_finite()).collect();
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6);
    if pts.len() < 3 {
        return pts;
    }
    let mut lower: Vec<Vec2> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            let _ = lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Vec2> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            let _ = upper.pop();
        }
        upper.push(p);
    }
    let _ = lower.pop();
    let _ = upper.pop();
    lower.extend(upper);
    lower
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

    /// Synthesizes a `StereoRoom` on a plane with `normal_world` (y up) mapped onto a flat photo.
    fn synth_room_for_plane(
        w: u32,
        h: u32,
        normal_world: [f64; 3],
        k: &CameraIntrinsics,
    ) -> (StereoRoom, ProjectorMap) {
        use crate::correspondence::Correspondence;
        use crate::depth::{CameraPose, StereoRoomCloud};
        use crate::stereo_pose::StereoPose;

        let n = norm3(normal_world);
        let on = [0.0, 0.0, 3.0];
        let mut proj = vec![[f32::NAN; 2]; (w * h) as usize];
        let mut points = vec![None; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                proj[(y * w + x) as usize] = [x as f32, y as f32];
                let r = k.ray(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
                let r_world = [r[0], -r[1], r[2]];
                let denom = dot3(n, r_world);
                if denom.abs() > 1e-6 {
                    let t = dot3(n, on) / denom;
                    if t > 0.1 {
                        points[(y * w + x) as usize] =
                            Some([r_world[0] * t, r_world[1] * t, r_world[2] * t]);
                    }
                }
            }
        }
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        };
        let pose = CameraPose {
            origin: [0.0; 3],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: k.focal,
            fy: k.focal,
            cx: k.cx,
            cy: k.cy,
            lens: None,
        };
        let room = StereoRoom {
            pose: StereoPose {
                a: pose,
                b: pose,
                error_px: 0.1,
            },
            cloud: StereoRoomCloud {
                width: w,
                height: h,
                points,
            },
            metres: None,
        };
        (room, corr.invert())
    }

    #[test]
    fn check_stereo_room_respects_world_y_up_and_refuses_five_degree_turn() {
        let (w, h) = (320u32, 180u32);
        let k = CameraIntrinsics {
            focal: 260.0,
            cx: 160.0,
            cy: 90.0,
        };
        // Crisp striped panel in the photo: vertical and horizontal edges for ADR 0001.
        let photo = Gray::from_fn(w, h, |x, y| {
            let inside = (40..280).contains(&x) && (20..160).contains(&y);
            if !inside {
                return 20;
            }
            if (60..80).contains(&y) || (110..130).contains(&y) {
                40
            } else {
                220
            }
        });
        let (good_room, map) = synth_room_for_plane(w, h, [0.0, 0.0, -1.0], &k);
        let good = check_stereo_room(&good_room, &map, &photo, None, &k);
        assert!(!good.refused(), "{good:?}");
        assert_eq!(good.checked_count(), 1);

        let turn = 5.0_f64.to_radians();
        let (bad_room, map) = synth_room_for_plane(w, h, [turn.sin(), 0.0, -turn.cos()], &k);
        let bad = check_stereo_room(&bad_room, &map, &photo, None, &k);
        assert!(bad.refused(), "5 deg yaw must be refused: {bad:?}");

        // Blank photo gives NotChecked, never refused.
        let blank = Gray::from_fn(w, h, |_, _| 120);
        let unchecked = check_stereo_room(&bad_room, &map, &blank, None, &k);
        assert!(!unchecked.refused());
        assert_eq!(unchecked.checked_count(), 0);
    }

    #[test]
    fn check_stereo_room_handles_rolled_camera_y_sign_and_multi_wall_rooms() {
        let (w, h) = (320u32, 180u32);
        let k = CameraIntrinsics {
            focal: 260.0,
            cx: 160.0,
            cy: 90.0,
        };
        // Roll 20 deg and yaw 35 deg so normal_cam has a large Y component:
        // without world-Y->camera-Y flipping, dot(normal_world, level_cam) is ~6.3 deg (> 3 deg).
        let roll = 20.0_f64.to_radians();
        let yaw = 35.0_f64.to_radians();
        let (sr, cr) = (roll.sin(), roll.cos());
        let (sy, cy) = (yaw.sin(), yaw.cos());
        let up_cam = [sr, -cr, 0.0];
        let level_cam = [cy * cr, cy * sr, sy];
        let normal_cam = [sy * cr, sy * sr, -cy];
        let center = [0.0, 0.0, 3.0];
        let photo = Gray::from_fn(w, h, |x, y| {
            let r = k.ray(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
            let denom = dot3(normal_cam, r);
            if denom.abs() < 1e-6 {
                return 20;
            }
            let t = dot3(normal_cam, center) / denom;
            if t <= 0.1 {
                return 20;
            }
            let rel = [
                r[0] * t - center[0],
                r[1] * t - center[1],
                r[2] * t - center[2],
            ];
            let u = dot3(rel, level_cam);
            let v = dot3(rel, up_cam);
            if u.abs() < 1.1 && v.abs() < 0.7 {
                if (v + 0.35).abs() < 0.12 || (v - 0.25).abs() < 0.12 {
                    40
                } else {
                    220
                }
            } else {
                20
            }
        });
        let n_world = [normal_cam[0], -normal_cam[1], normal_cam[2]];
        let (good_room, map) = synth_room_for_plane(w, h, n_world, &k);
        let rolled = check_stereo_room(&good_room, &map, &photo, None, &k);
        assert!(
            !rolled.refused(),
            "Y-flip must accept rolled+yawed wall: {rolled:?}"
        );
        assert_eq!(rolled.checked_count(), 1);

        // Multi-wall room: replace right half with a second wall rotated 30 deg from the first
        // so neither plane holds >= 70% of points.
        let mut multi_room = good_room;
        let yaw_r = 30.0_f64.to_radians();
        let n2_cam = [
            normal_cam[0] * yaw_r.cos() + normal_cam[2] * yaw_r.sin(),
            normal_cam[1],
            -normal_cam[0] * yaw_r.sin() + normal_cam[2] * yaw_r.cos(),
        ];
        let n2_world = [n2_cam[0], -n2_cam[1], n2_cam[2]];
        let (right_room, _) = synth_room_for_plane(w, h, n2_world, &k);
        for y in 0..h {
            for x in (w / 2)..w {
                let idx = (y * w + x) as usize;
                multi_room.cloud.points[idx] = right_room.cloud.points[idx];
            }
        }
        let multi = check_stereo_room(&multi_room, &map, &photo, None, &k);
        assert!(
            multi.checked_count() >= 1,
            "expected multi-wall check: {multi:?}"
        );
        assert!(
            multi
                .faces
                .iter()
                .any(|s| matches!(s, FaceEdgeStatus::Agreed { .. })),
            "expected matching wall face to agree in multi-wall room: {multi:?}"
        );
    }

    #[test]
    fn boundary_around_three_degrees_and_truncated_cloud_are_safe() {
        let k = test_k();
        let up = up_dir();
        let poly = [
            Vec2::new(200.0, 100.0),
            Vec2::new(1080.0, 100.0),
            Vec2::new(1080.0, 620.0),
            Vec2::new(200.0, 620.0),
        ];
        let lines = wall_lines(&k, 0.0, &poly);
        let under = 2.5_f64.to_radians();
        let ok = check_faces(
            &[FaceDepth {
                normal: [under.sin(), 0.0, -under.cos()],
                polygon_cam: &poly,
                width_px: 880.0,
            }],
            &lines,
            &up,
            &k,
        );
        assert!(!ok.refused(), "2.5 deg should pass: {ok:?}");
        let over = 3.5_f64.to_radians();
        let bad = check_faces(
            &[FaceDepth {
                normal: [over.sin(), 0.0, -over.cos()],
                polygon_cam: &poly,
                width_px: 880.0,
            }],
            &lines,
            &up,
            &k,
        );
        assert!(bad.refused(), "3.5 deg should refuse: {bad:?}");

        // Truncated cloud must return NotChecked instead of panicking on out-of-bounds index.
        let (mut room, map) = synth_room_for_plane(64, 36, [0.0, 0.0, -1.0], &k);
        room.cloud.points.truncate(10);
        let blank = Gray::from_fn(64, 36, |_, _| 120);
        let res = check_stereo_room(&room, &map, &blank, None, &k);
        assert!(!res.refused());
        assert_eq!(res.checked_count(), 0);
    }
}
