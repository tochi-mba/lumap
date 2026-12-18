//! Squaring a surface to the object it is on.
//!
//! Four corners dragged onto an object by eye rarely make a rectangle on it: a picture drawn
//! in them leans and narrows. The scan knows, for the projector pixels under the surface, where
//! the camera sees them; on a flat face those pairs fit one projective map, the face's plane.
//! Through that map the surface's corners are seen by the camera, made into a rectangle there
//! (keeping the surface's own tilt, width, height and middle) and carried back to the
//! projector. Put the camera where the audience sits and the picture is square to them.

use crate::calib::directions::{CameraIntrinsics, FacePlane};
use crate::correspondence::{Correspondence, ProjectorMap};
use crate::homography::{self, RansacSettings};
use crate::lens::LensDistortion;
use lumap_core::geom::{Homography, Vec2};

/// The fewest seen points a plane is fitted to.
const LEAST: usize = 12;
/// How far, as a share of the projector's longer side, a point may sit off the plane.
const ON_PLANE: f64 = 0.006;

/// A surface squared up.
#[derive(Debug, Clone, PartialEq)]
pub struct Squared {
    /// Its new corners in projector pixels: top-left, top-right, bottom-right, bottom-left.
    pub corners: [Vec2; 4],
    /// The rectangle the camera sees, in camera pixels, in the same order.
    pub in_camera: [Vec2; 4],
    /// The share of the surface's seen points on the plane, 0 to 1: low when the surface
    /// spans more than one face and squaring it means little.
    pub flat: f64,
}

/// A surface's face as the camera sees it: the plane fitted to what the camera saw under the
/// surface with `corners` (projector pixels, in order round it), the corners seen through it
/// (camera pixels, even where the camera did not read them), and the share of seen points on
/// that plane. `None` when the camera saw too little of it, or the corners make no quad.
pub fn seen(map: &ProjectorMap, corners: [Vec2; 4]) -> Option<(Homography, [Vec2; 4], f64)> {
    seen_with_lens(map, corners, None)
}

/// Robust plane fit to `(camera, projector)` pairs, the camera points straightened through
/// `lens` first when there is one.
fn fit_plane(
    pairs: &[(Vec2, Vec2)],
    lens: Option<&LensDistortion>,
    settings: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    match lens.filter(|l| !l.is_identity()) {
        Some(l) => homography::ransac_undistorted(pairs, l, settings),
        None => homography::ransac(pairs, settings),
    }
}

fn fit_plane_weighted(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    tolerances: &[f64],
    lens: Option<&LensDistortion>,
    settings: &RansacSettings,
) -> Option<(Homography, Vec<bool>)> {
    match lens.filter(|l| !l.is_identity()) {
        Some(l) => homography::ransac_undistorted_weighted(pairs, weights, tolerances, l, settings),
        None => homography::ransac_weighted(pairs, weights, tolerances, settings),
    }
}

fn reading_pairs_in_polygon(map: &ProjectorMap, poly: &[Vec2]) -> Option<Vec<(Vec2, Vec2)>> {
    if poly.len() < 3 || map.proj_w == 0 || map.proj_h == 0 {
        return None;
    }
    let (lo, hi) = poly.iter().fold(
        (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)),
        |(lo, hi), p| {
            (
                Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
                Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    if !lo.is_finite() || !hi.is_finite() {
        return None;
    }
    let x0 = lo.x.floor().clamp(0.0, f64::from(map.proj_w)) as u32;
    let y0 = lo.y.floor().clamp(0.0, f64::from(map.proj_h)) as u32;
    let x1 = hi.x.ceil().clamp(0.0, f64::from(map.proj_w)) as u32;
    let y1 = hi.y.ceil().clamp(0.0, f64::from(map.proj_h)) as u32;
    let mut pairs = Vec::new();
    for py in y0..y1 {
        for px in x0..x1 {
            let p = Vec2::new(f64::from(px) + 0.5, f64::from(py) + 0.5);
            if !inside(poly, p) {
                continue;
            }
            if let Some(c) = map.reading(px, py).filter(|c| c.is_finite()) {
                pairs.push((c, p));
            }
        }
    }
    Some(pairs)
}

/// [`seen`] through a camera whose `lens` bends its picture: the plane is fitted to the
/// straightened camera pixels, and the corners are given in them, where a flat face is one
/// projective map.
pub fn seen_with_lens(
    map: &ProjectorMap,
    corners: [Vec2; 4],
    lens: Option<&LensDistortion>,
) -> Option<(Homography, [Vec2; 4], f64)> {
    let _ = Homography::unit_square_to(corners).ok()?;
    let pairs = reading_pairs_in_polygon(map, &corners)?;
    if pairs.len() < LEAST {
        return None;
    }
    let settings = RansacSettings {
        threshold: f64::from(map.proj_w.max(map.proj_h)) * ON_PLANE,
        iterations: 300,
        seed: 11,
    };
    let (plane, inliers) = fit_plane(&pairs, lens, &settings)?;
    let flat = inliers.iter().filter(|i| **i).count() as f64 / pairs.len() as f64;
    // The surface as the camera sees it on that plane.
    let seen: Vec<Vec2> = corners
        .iter()
        .map(|p| plane.unmap(*p).filter(|c| c.is_finite()))
        .collect::<Option<_>>()?;
    Some((plane, [seen[0], seen[1], seen[2], seen[3]], flat))
}

/// Squares the surface with `corners` (projector pixels, in order round it). `None` when the
/// camera saw too little of it, or the corners do not make a quad.
pub fn square(map: &ProjectorMap, corners: [Vec2; 4]) -> Option<Squared> {
    square_with_lens(map, corners, None)
}

fn rect_from_quad(pts: [Vec2; 4], align_axes: bool) -> Option<[Vec2; 4]> {
    let (top, bottom) = (pts[1] - pts[0], pts[2] - pts[3]);
    let (left, right) = (pts[3] - pts[0], pts[2] - pts[1]);
    let (u, v) = if align_axes {
        let u = if top.x + bottom.x < 0.0 {
            Vec2::new(-1.0, 0.0)
        } else {
            Vec2::new(1.0, 0.0)
        };
        let v = if left.y + right.y < 0.0 {
            Vec2::new(0.0, -1.0)
        } else {
            Vec2::new(0.0, 1.0)
        };
        (u, v)
    } else {
        let along =
            top.scale(1.0 / top.length().max(1e-9)) + bottom.scale(1.0 / bottom.length().max(1e-9));
        if along.length() < 1e-9 {
            return None;
        }
        let u = along.scale(1.0 / along.length());
        let v0 = Vec2::new(-u.y, u.x);
        let v = if left.dot(v0) < 0.0 {
            v0.scale(-1.0)
        } else {
            v0
        };
        (u, v)
    };
    let width = 0.5 * (top.dot(u).abs() + bottom.dot(u).abs());
    let height = 0.5 * (left.dot(v).abs() + right.dot(v).abs());
    if !width.is_finite() || !height.is_finite() || width < 1e-9 || height < 1e-9 {
        return None;
    }
    let middle = (pts[0] + pts[1] + pts[2] + pts[3]).scale(0.25);
    let (hu, hv) = (u.scale(width * 0.5), v.scale(height * 0.5));
    Some([
        middle - hu - hv,
        middle + hu - hv,
        middle + hu + hv,
        middle - hu + hv,
    ])
}

fn finish_squared(
    plane: &Homography,
    in_camera_undist: [Vec2; 4],
    lens: Option<&LensDistortion>,
    flat: f64,
) -> Option<Squared> {
    let back: Vec<Vec2> = in_camera_undist
        .iter()
        .map(|c| plane.map(*c).filter(|p| p.is_finite()))
        .collect::<Option<_>>()?;
    let bend = |c: Vec2| lens.map_or(c, |l| l.distort(c));
    Some(Squared {
        corners: [back[0], back[1], back[2], back[3]],
        in_camera: in_camera_undist.map(bend),
        flat,
    })
}

/// [`square`] through a camera whose `lens` bends its picture: the surface is made a rectangle
/// in the straightened picture, the one a person standing at the camera sees, rather than in
/// the bent one. `in_camera` is then the camera's own pixels, bent with the lens.
pub fn square_with_lens(
    map: &ProjectorMap,
    corners: [Vec2; 4],
    lens: Option<&LensDistortion>,
) -> Option<Squared> {
    let (plane, seen, flat) = seen_with_lens(map, corners, lens)?;
    let in_camera = rect_from_quad(seen, false)?;
    finish_squared(&plane, in_camera, lens, flat)
}

fn rectify_on_wall(
    map: &ProjectorMap,
    corners: [Vec2; 4],
    lens: Option<&LensDistortion>,
    intrinsics: &CameraIntrinsics,
    face: &FacePlane,
    align_to_wall_axes: bool,
) -> Option<Squared> {
    let (plane, seen, flat) = seen_with_lens(map, corners, lens)?;
    let mut on_wall = [Vec2::ZERO; 4];
    for (slot, c) in on_wall.iter_mut().zip(seen) {
        *slot = face.project_to_plane(intrinsics, c)?;
    }
    let wall_rect = rect_from_quad(on_wall, align_to_wall_axes)?;
    let mut in_camera = [Vec2::ZERO; 4];
    for (slot, w) in in_camera.iter_mut().zip(wall_rect) {
        *slot = face.unproject_from_plane(intrinsics, w)?;
    }
    finish_squared(&plane, in_camera, lens, flat)
}

/// Squares the surface with `corners` **on the wall** defined by `face` (`n = K^-1 v_level x
/// K^-1 v_up`) under `intrinsics`, keeping its own tilt, width, height, and middle on that
/// wall plane rather than in the camera's view.
pub fn square_on_wall(
    map: &ProjectorMap,
    corners: [Vec2; 4],
    lens: Option<&LensDistortion>,
    intrinsics: &CameraIntrinsics,
    face: &FacePlane,
) -> Option<Squared> {
    rectify_on_wall(map, corners, lens, intrinsics, face, false)
}

/// Levels and squares the surface with `corners` to the wall plane's horizontal (`level`) and
/// vertical (`up`) axes under `intrinsics`.
pub fn level_on_wall(
    map: &ProjectorMap,
    corners: [Vec2; 4],
    lens: Option<&LensDistortion>,
    intrinsics: &CameraIntrinsics,
    face: &FacePlane,
) -> Option<Squared> {
    rectify_on_wall(map, corners, lens, intrinsics, face, true)
}

/// A face's stretch beyond the main wall's this many times is too shallow to map: the
/// projector's light grazes it, every pixel smears into a long streak, and a picture on it
/// reads as smudges. (On a test rig the side of a box seen nearly edge-on by the projector
/// was found as a surface; nothing drawn on it was legible.)
pub const SHALLOW: f64 = 2.5;

/// The plane of the face inside `outline` (projector pixels, any shape): camera pixels to
/// projector pixels, fitted to what the camera saw there, with the share of points on it.
pub fn face(map: &ProjectorMap, outline: &[Vec2]) -> Option<(Homography, f64)> {
    face_with_lens(map, outline, None)
}

/// [`face`] through a camera whose `lens` bends its picture: the plane maps straightened
/// camera pixels to projector pixels.
pub fn face_with_lens(
    map: &ProjectorMap,
    outline: &[Vec2],
    lens: Option<&LensDistortion>,
) -> Option<(Homography, f64)> {
    let pairs = reading_pairs_in_polygon(map, outline)?;
    if pairs.len() < LEAST {
        return None;
    }
    let settings = RansacSettings {
        threshold: f64::from(map.proj_w.max(map.proj_h)) * ON_PLANE,
        iterations: 300,
        seed: 13,
    };
    let (plane, inliers) = fit_plane(&pairs, lens, &settings)?;
    let flat = inliers.iter().filter(|i| **i).count() as f64 / pairs.len() as f64;
    Some((plane, flat))
}

/// Like [`face_with_lens`], fitting directly against cleaned [`Correspondence`] readings inside
/// `outline` with band-precision weights and tolerances.
pub fn face_from_scan(
    corr: &Correspondence,
    outline: &[Vec2],
    lens: Option<&LensDistortion>,
) -> Option<(Homography, f64)> {
    if outline.len() < 3 || corr.cam_w == 0 || corr.cam_h == 0 {
        return None;
    }
    let clean = corr.clean();
    let base_tol = f64::from(clean.proj_w.max(clean.proj_h)) * ON_PLANE;
    let mut pairs = Vec::new();
    let mut weights = Vec::new();
    let mut tols = Vec::new();
    for y in 0..clean.cam_h {
        for x in 0..clean.cam_w {
            let Some(p) = clean.get(x, y) else {
                continue;
            };
            if !inside(outline, p) {
                continue;
            }
            let b = clean.band(y as usize * clean.cam_w as usize + x as usize);
            pairs.push((Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5), p));
            weights.push(Correspondence::band_weight(b));
            tols.push(if b > 0 {
                base_tol.max(Correspondence::band_tolerance(b))
            } else {
                base_tol
            });
        }
    }
    if pairs.len() < LEAST {
        return None;
    }
    let settings = RansacSettings {
        threshold: base_tol,
        iterations: 300,
        seed: 13,
    };
    let (plane, inliers) = fit_plane_weighted(&pairs, &weights, &tols, lens, &settings)?;
    let flat = inliers.iter().filter(|i| **i).count() as f64 / pairs.len() as f64;
    Some((plane, flat))
}

/// How unevenly a plane (camera pixels to projector pixels) spreads a projector pixel at `at`
/// as the camera sees it: the longer axis of its footprint over the shorter, 1 for a face the
/// projector and camera see alike. Large where the projector's light grazes the face.
pub fn stretch(plane: &Homography, at: Vec2) -> Option<f64> {
    let c = plane.unmap(at)?;
    let dx = plane.unmap(at + Vec2::new(1.0, 0.0))? - c;
    let dy = plane.unmap(at + Vec2::new(0.0, 1.0))? - c;
    // Singular values of the 2x2 [dx dy]: the square roots of J^T J's eigenvalues.
    let (a, b, d) = (dx.dot(dx), dx.dot(dy), dy.dot(dy));
    let mean = f64::midpoint(a, d);
    let spread = (((a - d) / 2.0).powi(2) + b * b).sqrt();
    let (big, small) = (mean + spread, (mean - spread).max(0.0));
    (small > 1e-12 && big.is_finite()).then(|| (big / small).sqrt())
}

/// Point in polygon (even-odd).
fn inside(poly: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::correspondence::Correspondence;

    /// A flat wall the camera sees from the side: camera 320x180, projector 320x180.
    fn leaning() -> (ProjectorMap, Homography) {
        let in_camera = [
            Vec2::new(30.0, 20.0),
            Vec2::new(290.0, 5.0),
            Vec2::new(300.0, 175.0),
            Vec2::new(20.0, 150.0),
        ];
        let frame = [
            Vec2::new(0.0, 0.0),
            Vec2::new(320.0, 0.0),
            Vec2::new(320.0, 180.0),
            Vec2::new(0.0, 180.0),
        ];
        let to_projector = Homography::from_points(in_camera, frame).unwrap();
        let (cw, ch) = (320u32, 180u32);
        let proj: Vec<[f32; 2]> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)))
            .map(|c| match to_projector.map(c) {
                Some(p) if (0.0..320.0).contains(&p.x) && (0.0..180.0).contains(&p.y) => {
                    [p.x as f32, p.y as f32]
                }
                _ => [f32::NAN, f32::NAN],
            })
            .collect();
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 320,
            proj_h: 180,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };
        (corr.invert(), to_projector)
    }

    #[test]
    fn a_leaning_surface_becomes_a_rectangle_to_the_camera() {
        let (map, to_projector) = leaning();
        // A projector-space rectangle: on the leaning wall, a trapezoid to the camera.
        let corners = [
            Vec2::new(100.0, 50.0),
            Vec2::new(220.0, 50.0),
            Vec2::new(220.0, 130.0),
            Vec2::new(100.0, 130.0),
        ];
        let s = square(&map, corners).unwrap();
        assert!(s.flat > 0.95, "{}", s.flat);
        // Seen by the camera it is now a rectangle: square corners, opposite sides equal.
        let c = s.in_camera;
        let (top, left) = (c[1] - c[0], c[3] - c[0]);
        assert!(top.dot(left).abs() < 1e-6 * top.length() * left.length() + 1e-6);
        assert!(((c[2] - c[3]).length() - top.length()).abs() < 1e-6);
        // And the projector corners are where the camera's rectangle lands.
        for (p, cam) in s.corners.iter().zip(&c) {
            let q = to_projector.map(*cam).unwrap();
            assert!(q.distance(*p) < 1.5, "{p:?} vs {q:?}");
        }
        // About the same place and size as before.
        let middle = |q: &[Vec2; 4]| (q[0] + q[1] + q[2] + q[3]).scale(0.25);
        assert!(middle(&s.corners).distance(Vec2::new(160.0, 90.0)) < 12.0);
        // Squaring a squared surface changes nothing.
        let again = square(&map, s.corners).unwrap();
        for (a, b) in again.corners.iter().zip(&s.corners) {
            assert!(a.distance(*b) < 1.0, "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_grazed_face_stretches_far_more_than_a_square_one() {
        let (map, _) = leaning();
        let tri = [
            Vec2::new(60.0, 40.0),
            Vec2::new(260.0, 40.0),
            Vec2::new(160.0, 150.0),
        ];
        let (plane, flat) = face(&map, &tri).unwrap();
        assert!(flat > 0.95);
        let wall = stretch(&plane, Vec2::new(160.0, 90.0)).unwrap();
        assert!((1.0..2.0).contains(&wall), "{wall}");
        // A face the projector's light grazes: its pixels spread six times wider one way.
        let grazed = Homography::from_matrix(lumap_core::geom::Mat3([
            6.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0,
        ]))
        .unwrap();
        let s = stretch(&grazed, Vec2::new(10.0, 10.0)).unwrap();
        assert!((s / wall) > SHALLOW, "{s} vs {wall}");
        // Too little seen, or no shape.
        assert!(face(&map, &tri[..2]).is_none());
        let off = [
            Vec2::new(400.0, 300.0),
            Vec2::new(500.0, 300.0),
            Vec2::new(450.0, 400.0),
        ];
        assert!(face(&map, &off).is_none());
    }

    /// A flat wall seen through a wide-angle camera that bends it (barrel distortion): the
    /// map, the camera-to-projector plane of the straightened picture, and the lens.
    fn barrel() -> (ProjectorMap, Homography, LensDistortion) {
        let (cw, ch, pw, ph) = (320u32, 180u32, 320u32, 180u32);
        let wall_in_cam = [
            Vec2::new(20.0, 12.0),
            Vec2::new(300.0, 8.0),
            Vec2::new(306.0, 172.0),
            Vec2::new(14.0, 166.0),
        ];
        let frame = [
            Vec2::new(0.0, 0.0),
            Vec2::new(f64::from(pw), 0.0),
            Vec2::new(f64::from(pw), f64::from(ph)),
            Vec2::new(0.0, f64::from(ph)),
        ];
        let ideal = Homography::from_points(wall_in_cam, frame).unwrap();
        let lens = LensDistortion {
            k1: -0.25,
            k2: 0.05,
            cx: f64::from(cw) * 0.5,
            cy: f64::from(ch) * 0.5,
            scale: f64::from(cw.max(ch)) * 0.5,
        };
        let proj: Vec<[f32; 2]> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)))
            .map(|c| match ideal.map(lens.undistort(c)) {
                Some(p) if (0.0..320.0).contains(&p.x) && (0.0..180.0).contains(&p.y) => {
                    [p.x as f32, p.y as f32]
                }
                _ => [f32::NAN, f32::NAN],
            })
            .collect();
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };
        (corr.invert(), ideal, lens)
    }

    /// How far squared `corners` are from a rectangle in the straightened picture: the worst
    /// corner's cosine plus how unequal opposite sides are, as a share.
    fn out_of_square(corners: &[Vec2; 4], ideal: &Homography) -> f64 {
        let c: Vec<Vec2> = corners.iter().map(|p| ideal.unmap(*p).unwrap()).collect();
        let mut worst: f64 = 0.0;
        for i in 0..4 {
            let (a, b) = (c[(i + 1) % 4] - c[i], c[(i + 3) % 4] - c[i]);
            worst = worst.max((a.dot(b) / (a.length() * b.length())).abs());
        }
        let sides = |i: usize, j: usize| {
            let (a, b) = ((c[i + 1] - c[i]).length(), (c[(j + 1) % 4] - c[j]).length());
            (a - b).abs() / a.max(b)
        };
        worst + sides(0, 2).max(sides(1, 3))
    }

    #[test]
    fn a_bent_lens_is_straightened_before_squaring() {
        let (map, ideal, lens) = barrel();
        let corners = [
            Vec2::new(20.0, 15.0),
            Vec2::new(300.0, 15.0),
            Vec2::new(300.0, 165.0),
            Vec2::new(20.0, 165.0),
        ];
        let bent = square(&map, corners).unwrap();
        let straight = square_with_lens(&map, corners, Some(&lens)).unwrap();
        let (before, after) = (
            out_of_square(&bent.corners, &ideal),
            out_of_square(&straight.corners, &ideal),
        );
        assert!(after < 0.01, "{after}");
        assert!(after < before, "{after} vs {before}");
        // Straightened, every point of the face is on its plane.
        assert!(straight.flat > 0.95, "{}", straight.flat);
        assert!(straight.flat >= bent.flat);
        // No lens is the plain squaring.
        assert_eq!(square_with_lens(&map, corners, None), Some(bent));
        let (_, flat) = face_with_lens(&map, &corners, Some(&lens)).unwrap();
        assert!(flat > 0.95, "{flat}");
    }

    #[test]
    fn a_surface_the_camera_did_not_see_is_left_alone() {
        let (map, _) = leaning();
        let off = [
            Vec2::new(400.0, 300.0),
            Vec2::new(500.0, 300.0),
            Vec2::new(500.0, 400.0),
            Vec2::new(400.0, 400.0),
        ];
        assert_eq!(square(&map, off), None);
        assert_eq!(square(&map, [Vec2::new(10.0, 10.0); 4]), None);
    }

    #[test]
    fn face_with_lens_uses_all_readings_inside_outline_even_between_coarse_grid_points() {
        let (mut map, to_projector) = leaning();
        // Fill everything inside [80..200, 50..130] EXCEPT a 12x12 patch [100..112, 60..72]
        // (smaller than one 16x16 grid cell on a 120x80 box, yet holding 144 real readings).
        map.filled = vec![true; (map.proj_w * map.proj_h) as usize];
        for py in 60..72 {
            for px in 100..112 {
                map.filled[(py * map.proj_w + px) as usize] = false;
            }
        }
        let outline = [
            Vec2::new(80.0, 50.0),
            Vec2::new(200.0, 50.0),
            Vec2::new(200.0, 130.0),
            Vec2::new(80.0, 130.0),
        ];
        let Some((plane, flat)) = face_with_lens(&map, &outline, None) else {
            panic!("all 144 readings inside outline should suffice");
        };
        assert!(flat > 0.95, "flat {flat}");
        let c = Vec2::new(106.0, 66.0);
        let (Some(cam), Some(got)) = (to_projector.unmap(c), plane.unmap(c)) else {
            panic!("unmap succeeds");
        };
        assert!(cam.distance(got) < 1.0, "cam {cam:?} vs got {got:?}");
    }

    #[test]
    fn square_on_wall_removes_45_degree_wall_foreshortening() {
        let (cw, ch, pw, ph) = (640_u32, 360_u32, 640_u32, 360_u32);
        let k = CameraIntrinsics::guess(cw, ch);
        // Wall turned 45 degrees around Y (`up = [0, -1, 0]`, `level = [cos 45, 0, sin 45]`).
        let yaw = 45.0_f64.to_radians();
        let (s, c) = yaw.sin_cos();
        let u_axis = [c, 0.0, s];
        let v_axis = [0.0, -1.0, 0.0];
        let cam_at = |u: f64, v: f64| -> Vec2 {
            let p = [
                u_axis[0] * u + v_axis[0] * v,
                u_axis[1] * u + v_axis[1] * v,
                3.0 + u_axis[2] * u + v_axis[2] * v,
            ];
            k.pixel(p).unwrap()
        };
        let wall_in_cam = [
            cam_at(-1.0, 0.7),
            cam_at(1.0, 0.7),
            cam_at(1.0, -0.7),
            cam_at(-1.0, -0.7),
        ];
        let frame = [
            Vec2::new(0.0, 0.0),
            Vec2::new(f64::from(pw), 0.0),
            Vec2::new(f64::from(pw), f64::from(ph)),
            Vec2::new(0.0, f64::from(ph)),
        ];
        let to_proj = Homography::from_points(wall_in_cam, frame).unwrap();
        let proj: Vec<[f32; 2]> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)))
            .map(|cam| match to_proj.map(cam) {
                Some(p)
                    if (0.0..f64::from(pw)).contains(&p.x)
                        && (0.0..f64::from(ph)).contains(&p.y) =>
                {
                    [p.x as f32, p.y as f32]
                }
                _ => [f32::NAN, f32::NAN],
            })
            .collect();
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };
        let map = corr.invert();
        let face =
            FacePlane::from_directions(&k, u_axis, [0.0, -1.0, 0.0], Vec2::new(320.0, 180.0))
                .unwrap();
        // A 45-degree tilted diamond of side 1.0 on the wall looks squeezed in the camera picture.
        let r = std::f64::consts::FRAC_1_SQRT_2 * 0.5;
        let sq_proj = [
            to_proj.map(cam_at(0.0, r)).unwrap(),
            to_proj.map(cam_at(r, 0.0)).unwrap(),
            to_proj.map(cam_at(0.0, -r)).unwrap(),
            to_proj.map(cam_at(-r, 0.0)).unwrap(),
        ];
        let on_wall = square_on_wall(&map, sq_proj, None, &k, &face).unwrap();
        let shape = face.measure_quad(&k, on_wall.in_camera).unwrap();
        assert!((shape.aspect - 1.0).abs() < 0.01, "{shape:?}");
        assert!(shape.max_angle_err_deg < 0.5, "{shape:?}");

        let as_seen = square_with_lens(&map, sq_proj, None).unwrap();
        let seen_on_wall = face.measure_quad(&k, as_seen.in_camera).unwrap();
        assert!(seen_on_wall.max_angle_err_deg > 10.0, "{seen_on_wall:?}");
    }
}
