#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::correspondence::{Correspondence, ProjectorMap};
use crate::depth::{add3, cross3, dot3, norm3, scale3, sub3};
use crate::square::{square_on_wall, square_with_lens};
use crate::Gray;
use lumap_core::geom::Homography;

#[derive(Clone, Copy)]
struct Cam3D {
    origin: [f64; 3],
    right: [f64; 3],
    down: [f64; 3],
    forward: [f64; 3],
    k: CameraIntrinsics,
    lens: Option<LensDistortion>,
}

impl Cam3D {
    fn looking(
        origin: [f64; 3],
        target: [f64; 3],
        w: u32,
        h: u32,
        focal: f64,
        roll_deg: f64,
        lens: Option<LensDistortion>,
    ) -> Self {
        let forward = norm3(sub3(target, origin));
        let world_up = [0.0, 1.0, 0.0];
        let right0 = norm3(cross3(forward, world_up));
        let down0 = norm3(cross3(forward, right0));
        let (s, c) = roll_deg.to_radians().sin_cos();
        let right = add3(scale3(right0, c), scale3(down0, s));
        let down = add3(scale3(down0, c), scale3(right0, -s));
        Self {
            origin,
            right,
            down,
            forward,
            k: CameraIntrinsics {
                focal,
                cx: f64::from(w) * 0.5,
                cy: f64::from(h) * 0.5,
            },
            lens,
        }
    }

    fn project_undist(&self, p: [f64; 3]) -> Vec2 {
        let d = sub3(p, self.origin);
        let z = dot3(d, self.forward);
        assert!(z > 1e-4, "behind camera: {z}");
        Vec2::new(
            self.k.cx + self.k.focal * dot3(d, self.right) / z,
            self.k.cy + self.k.focal * dot3(d, self.down) / z,
        )
    }

    fn world_ray(&self, px_undist: Vec2) -> [f64; 3] {
        let r = self.k.ray(px_undist);
        norm3(add3(
            add3(scale3(self.right, r[0]), scale3(self.down, r[1])),
            scale3(self.forward, r[2]),
        ))
    }
}

struct WallScene {
    center: [f64; 3],
    u_axis: [f64; 3],
    v_axis: [f64; 3],
    normal: [f64; 3],
}

impl WallScene {
    fn turned(yaw_deg: f64, dist: f64) -> Self {
        let (s, c) = yaw_deg.to_radians().sin_cos();
        // World +X right, +Y up, +Z into room. Wall turned `yaw_deg` around +Y.
        let u_axis = [c, 0.0, s];
        let v_axis = [0.0, 1.0, 0.0];
        let normal = norm3(cross3(u_axis, v_axis));
        Self {
            center: [0.0, 0.0, dist],
            u_axis,
            v_axis,
            normal,
        }
    }

    fn at(&self, u: f64, v: f64) -> [f64; 3] {
        add3(
            self.center,
            add3(scale3(self.u_axis, u), scale3(self.v_axis, v)),
        )
    }

    fn intersect_ray(&self, origin: [f64; 3], ray: [f64; 3]) -> Option<[f64; 3]> {
        let denom = dot3(self.normal, ray);
        if denom.abs() < 1e-9 {
            return None;
        }
        let t = dot3(self.normal, sub3(self.center, origin)) / denom;
        (t > 1e-4).then(|| add3(origin, scale3(ray, t)))
    }
}

/// Renders dark rectangles on a bright wall into a grayscale photo (4x4 supersampled).
fn render_wall_photo(cam: &Cam3D, wall: &WallScene, w: u32, h: u32, rects_uv: &[[f64; 4]]) -> Gray {
    let rect_contains = |p: [f64; 3]| -> bool {
        let d = sub3(p, wall.center);
        let u = dot3(d, wall.u_axis);
        let v = dot3(d, wall.v_axis);
        rects_uv
            .iter()
            .any(|[u0, v0, u1, v1]| u >= *u0 && u <= *u1 && v >= *v0 && v <= *v1)
    };
    let active_lens = cam.lens.filter(|l| !l.is_identity());
    Gray::from_fn(w, h, |x, y| {
        let mut acc = 0.0_f64;
        for sy in 0..2 {
            for sx in 0..2 {
                let px = Vec2::new(
                    f64::from(x) + f64::midpoint(f64::from(sx), 0.5),
                    f64::from(y) + f64::midpoint(f64::from(sy), 0.5),
                );
                let pu = active_lens.map_or(px, |l| l.undistort(px));
                let ray = cam.world_ray(pu);
                let dark = wall
                    .intersect_ray(cam.origin, ray)
                    .is_some_and(rect_contains);
                acc += if dark { 45.0 } else { 215.0 };
            }
        }
        (acc / 4.0).round() as u8
    })
}

fn build_wall_map(
    cam: &Cam3D,
    wall: &WallScene,
    cw: u32,
    ch: u32,
    pw: u32,
    ph: u32,
) -> (ProjectorMap, Homography) {
    let proj_cam = Cam3D::looking(
        [-0.25, 0.05, 0.0],
        wall.center,
        pw,
        ph,
        f64::from(pw) * 0.85,
        2.5,
        None,
    );
    let wall_quad_3d = [
        wall.at(-1.2, 0.8),
        wall.at(1.2, 0.8),
        wall.at(1.2, -0.8),
        wall.at(-1.2, -0.8),
    ];
    let cam_pts = wall_quad_3d.map(|p| cam.project_undist(p));
    let proj_pts = wall_quad_3d.map(|p| proj_cam.project_undist(p));
    let cam_to_proj = Homography::from_points(cam_pts, proj_pts).unwrap();
    let active_lens = cam.lens.filter(|l| !l.is_identity());
    let proj: Vec<[f32; 2]> = (0..ch)
        .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)))
        .map(|px| {
            let pu = active_lens.map_or(px, |l| l.undistort(px));
            match cam_to_proj.map(pu) {
                Some(p)
                    if (0.0..f64::from(pw)).contains(&p.x)
                        && (0.0..f64::from(ph)).contains(&p.y) =>
                {
                    [p.x as f32, p.y as f32]
                }
                _ => [f32::NAN, f32::NAN],
            }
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
    (corr.invert(), cam_to_proj)
}

#[test]
fn lines_over_40_px_keep_endpoint_uncertainty_and_straighten_under_lens() {
    let (w, h) = (640_u32, 360_u32);
    let mut lens = LensDistortion::identity(w, h);
    lens.k1 = 0.03;
    let cam = Cam3D::looking(
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 3.0],
        w,
        h,
        0.70 * f64::from(w),
        0.0,
        Some(lens),
    );
    let wall = WallScene::turned(25.0, 3.0);
    let rects = [[-1.0, -0.5, -0.2, 0.5], [0.2, -0.4, 0.9, 0.4]];
    let photo = render_wall_photo(&cam, &wall, w, h, &rects);
    let lines = extract_straight_lines(&photo, Some(&lens));
    assert!(lines.len() >= 6, "got {} lines", lines.len());
    for l in &lines {
        assert!(l.length() > MIN_LINE_LENGTH);
        let expected_err = 0.3 / (l.points as f64).sqrt();
        assert!((l.endpoint_error - expected_err).abs() < 1e-12);
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn synthetic_1m_square_on_walls_0_to_60_deg_within_1pct_exact_and_3pct_with_5pct_focal_error() {
    let (w, h) = (640_u32, 360_u32);
    let f_true = 0.70 * f64::from(w);
    let mut lens = LensDistortion::identity(w, h);
    lens.k1 = 0.03;

    // Wall features around and including a 1m x 1m square centered on the wall.
    // Separate vertical posts and horizontal shelves + the 1m x 1m square [-0.5..0.5]^2.
    let rects = [
        [-1.1, -0.65, -0.85, 0.65], // left vertical panel
        [0.85, -0.65, 1.1, 0.65],   // right vertical panel
        [-0.7, 0.55, 0.7, 0.72],    // top shelf
        [-0.7, -0.72, 0.7, -0.55],  // bottom shelf
        [-0.5, -0.5, 0.5, 0.5],     // 1m x 1m central square
    ];

    for yaw in [0.0_f64, 0.5, 15.0, 30.0, 45.0, 60.0] {
        let wall = WallScene::turned(yaw, 3.2);
        // Pitch camera slightly (4 deg) and roll 2 deg so perspective is nontrivial even at 0 deg.
        let cam = Cam3D::looking(
            [0.0, 0.2, 0.0],
            [0.0, 0.0, 3.2],
            w,
            h,
            f_true,
            2.0,
            Some(lens),
        );
        let photo = render_wall_photo(&cam, &wall, w, h, &rects);
        let lines = extract_straight_lines(&photo, Some(&lens));
        let wall_poly_cam = [
            wall.at(-1.2, 0.8),
            wall.at(1.2, 0.8),
            wall.at(1.2, -0.8),
            wall.at(-1.2, -0.8),
        ]
        .map(|p| cam.project_undist(p));
        let face_width_px = 0.5
            * (wall_poly_cam[0].distance(wall_poly_cam[1])
                + wall_poly_cam[3].distance(wall_poly_cam[2]));

        // True 1m x 1m square corners in undistorted camera pixels.
        let sq_cam = [
            wall.at(-0.5, 0.5),
            wall.at(0.5, 0.5),
            wall.at(0.5, -0.5),
            wall.at(-0.5, -0.5),
        ]
        .map(|p| cam.project_undist(p));

        // 1. Exact focal length -> within 1% across 0..=60 deg (including straight-on 0 and 0.5 deg).
        let k_exact = CameraIntrinsics {
            focal: f_true,
            cx: lens.cx,
            cy: lens.cy,
        };
        let up = find_room_up(&lines, &k_exact).expect("room up");
        let level = find_face_level(&lines, &wall_poly_cam, face_width_px, &up, &k_exact)
            .expect("face level");
        let ortho_deg = dot3(up.ray, level.ray).abs().asin().to_degrees();
        assert!(
            ortho_deg <= ORTHO_TOL_DEG + 1e-6,
            "yaw {yaw}: ortho_deg={ortho_deg}"
        );

        let center =
            (wall_poly_cam[0] + wall_poly_cam[1] + wall_poly_cam[2] + wall_poly_cam[3]).scale(0.25);
        let plane = FacePlane::from_directions(&k_exact, level.ray, up.ray, center).unwrap();
        let shape = plane.measure_quad(&k_exact, sq_cam).expect("measure quad");
        assert!(shape.width.is_finite() && shape.height.is_finite());
        let aspect_err = (shape.aspect - 1.0).abs();
        let diag_err = (shape.diagonals[0] / shape.diagonals[1] - 1.0).abs();
        assert!(
            aspect_err < 0.01 && diag_err < 0.01 && shape.max_angle_err_deg < 0.6,
            "yaw {yaw} exact focal: aspect_err={aspect_err:.4}, diag_err={diag_err:.4}, ang={:.2}",
            shape.max_angle_err_deg
        );

        // Also test `square_on_wall` on a skewed/tilted quad on the wall via ProjectorMap.
        let (map, cam_to_proj) = build_wall_map(&cam, &wall, w, h, w, h);
        // Slightly tilt the 1m square by 20 degrees on the wall so `square_with_lens` fails badly.
        let tilt = 20.0_f64.to_radians();
        let rot = |u: f64, v: f64| {
            wall.at(
                u * tilt.cos() - v * tilt.sin(),
                u * tilt.sin() + v * tilt.cos(),
            )
        };
        let tilted_cam = [
            rot(-0.45, 0.45),
            rot(0.45, 0.45),
            rot(0.45, -0.45),
            rot(-0.45, -0.45),
        ]
        .map(|p| cam.project_undist(p));
        let tilted_proj = tilted_cam.map(|c| cam_to_proj.map(c).unwrap());
        let squared = square_on_wall(&map, tilted_proj, Some(&lens), &k_exact, &plane).unwrap();
        let squared_undist = squared.in_camera.map(|c| lens.undistort(c));
        let on_wall = plane.measure_quad(&k_exact, squared_undist).unwrap();
        assert!(
            (on_wall.aspect - 1.0).abs() < 0.01 && on_wall.max_angle_err_deg < 0.6,
            "yaw {yaw} square_on_wall: {on_wall:?}"
        );
        if yaw >= 40.0 {
            let in_pic = square_with_lens(&map, tilted_proj, Some(&lens)).unwrap();
            let in_pic_undist = in_pic.in_camera.map(|c| lens.undistort(c));
            // Measured on the true wall plane, "square in picture" is ~23%+ distorted at 40..60 deg.
            let true_wall = {
                let n = wall.normal;
                let pts = in_pic_undist.map(|c| {
                    let ray = cam.world_ray(c);
                    wall.intersect_ray(cam.origin, ray).unwrap()
                });
                let top = len3(sub3(pts[1], pts[0]));
                let left = len3(sub3(pts[3], pts[0]));
                let d0 = len3(sub3(pts[2], pts[0]));
                let d1 = len3(sub3(pts[3], pts[1]));
                assert!(dot3(n, n) > 0.5);
                ((top / left) - 1.0).abs().max((d0 / d1 - 1.0).abs())
            };
            assert!(
                true_wall > 0.15,
                "yaw {yaw}: expected square_with_lens wall error > 15%, got {true_wall}"
            );
        }

        // 2. 5% focal error -> aspect within 3% up to 45 deg and 4.2% at 60 deg with the guess kept,
        // as a level camera or an outline's surface keeps it; within 3% at every turn once polished
        // from this one wall's own edges, which takes the camera's 4 degrees of tilt.
        for factor in [0.95_f64, 1.05] {
            let k_off = CameraIntrinsics {
                focal: f_true * factor,
                cx: lens.cx,
                cy: lens.cy,
            };
            let up_kept = find_room_up(&lines, &k_off).expect("up with the guess kept");
            let level_kept =
                find_face_level(&lines, &wall_poly_cam, face_width_px, &up_kept, &k_off)
                    .expect("level with the guess kept");
            let plane_kept =
                FacePlane::from_directions(&k_off, level_kept.ray, up_kept.ray, center).unwrap();
            let shape_kept = plane_kept.measure_quad(&k_off, sq_cam).unwrap();
            let limit = if yaw <= 50.0 { 0.03 } else { 0.042 };
            assert!(
                (shape_kept.aspect - 1.0).abs() < limit,
                "yaw {yaw} factor {factor}, guess kept: aspect={:.4} vs limit {limit}",
                shape_kept.aspect
            );

            let polished = polish_directions(&lines, &[(&wall_poly_cam, face_width_px)], &k_off);
            let k_off = polished.intrinsics;
            let up_off = polished.up.expect("up with 5% focal error");
            let level_off = polished.levels[0].expect("level with 5% focal error");
            let plane_off =
                FacePlane::from_directions(&k_off, level_off.ray, up_off.ray, center).unwrap();
            let shape_off = plane_off.measure_quad(&k_off, sq_cam).unwrap();
            let half_diff =
                (shape_off.width - shape_off.height).abs() / (shape_off.width + shape_off.height);
            assert!(
                half_diff < 0.03,
                "yaw {yaw} factor {factor}: half_diff={half_diff:.4}, aspect={:.4}",
                shape_off.aspect
            );
            let diag_off = shape_off.diagonals[0] / shape_off.diagonals[1];
            assert!(
                (shape_off.aspect - 1.0).abs() < 0.03 && (diag_off - 1.0).abs() < 0.03,
                "yaw {yaw} factor {factor}: aspect={:.4}, diagonals={diag_off:.4}",
                shape_off.aspect
            );
        }
    }
}

#[test]
fn insufficient_or_crooked_lines_return_none_for_face_level() {
    let k = CameraIntrinsics::guess(960, 540);
    let up = Direction3 {
        ray: [0.0, -1.0, 0.0],
        error_rad: 0.002,
        cov: [[0.0; 3]; 3],
        inliers: 4,
        total_length: 800.0,
    };
    let face_poly = [
        Vec2::new(100.0, 80.0),
        Vec2::new(800.0, 80.0),
        Vec2::new(800.0, 460.0),
        Vec2::new(100.0, 460.0),
    ];
    let face_w = 700.0;

    // Only 2 short horizontal lines (< 3 lines AND 120 px < 25% of 700 px = 175 px).
    let two_short = [
        PhotoLine::new(Vec2::new(200.0, 180.0), Vec2::new(260.0, 180.0), 60),
        PhotoLine::new(Vec2::new(400.0, 320.0), Vec2::new(460.0, 320.0), 60),
    ];
    assert_eq!(
        find_face_level(&two_short, &face_poly, face_w, &up, &k),
        None
    );

    // 4 parallel slanted book lines tilted 18 deg (violate 3-deg orthogonality to `up`).
    let slope = 18.0_f64.to_radians().tan();
    let slanted: Vec<PhotoLine> = (0..4)
        .map(|i| {
            let y0 = 150.0 + f64::from(i) * 50.0;
            PhotoLine::new(
                Vec2::new(220.0, y0),
                Vec2::new(320.0, y0 + 100.0 * slope),
                90,
            )
        })
        .collect();
    assert_eq!(find_face_level(&slanted, &face_poly, face_w, &up, &k), None);

    // 3 short horizontal lines (>= 3 lines even if < 25% width) -> succeeds!
    let three_short = [
        PhotoLine::new(Vec2::new(200.0, 180.0), Vec2::new(255.0, 180.0), 55),
        PhotoLine::new(Vec2::new(400.0, 260.0), Vec2::new(455.0, 260.0), 55),
        PhotoLine::new(Vec2::new(550.0, 340.0), Vec2::new(605.0, 340.0), 55),
    ];
    assert!(find_face_level(&three_short, &face_poly, face_w, &up, &k).is_some());

    // 1 long horizontal line (>= 25% of 700 px = 175 px) -> succeeds!
    let one_long = [PhotoLine::new(
        Vec2::new(200.0, 240.0),
        Vec2::new(420.0, 240.0),
        200,
    )];
    assert!(find_face_level(&one_long, &face_poly, face_w, &up, &k).is_some());
}

#[test]
fn polish_directions_combines_two_orthogonal_walls_to_improve_focal() {
    let (w, h) = (960_u32, 540_u32);
    let f_true = 820.0; // noticeably different from default 0.70 * 960 = 672
    let cam = Cam3D::looking([0.0, 0.0, 0.0], [0.0, 0.0, 3.0], w, h, f_true, 0.0, None);
    let left_wall = WallScene {
        center: [-0.9, 0.0, 3.0],
        u_axis: norm3([1.0, 0.0, -0.85]),
        v_axis: [0.0, 1.0, 0.0],
        normal: norm3(cross3(norm3([1.0, 0.0, -0.85]), [0.0, 1.0, 0.0])),
    };
    let right_wall = WallScene {
        center: [0.9, 0.0, 3.0],
        u_axis: norm3([0.85, 0.0, 1.0]),
        v_axis: [0.0, 1.0, 0.0],
        normal: norm3(cross3(norm3([0.85, 0.0, 1.0]), [0.0, 1.0, 0.0])),
    };
    let mut lines = Vec::new();
    // Vertical lines across the room.
    for x in [-1.2, -0.4, 0.4, 1.2] {
        let p0 = cam.project_undist([x, -0.9, 3.0]);
        let p1 = cam.project_undist([x, 0.9, 3.0]);
        lines.push(PhotoLine::new(p0, p1, 200));
    }
    let add_wall_horizontals = |wall: &WallScene, lines: &mut Vec<PhotoLine>| -> Vec<Vec2> {
        for v in [-0.5, 0.0, 0.5] {
            let p0 = cam.project_undist(wall.at(-0.7, v));
            let p1 = cam.project_undist(wall.at(0.7, v));
            lines.push(PhotoLine::new(p0, p1, 180));
        }
        [
            wall.at(-0.9, 0.7),
            wall.at(0.9, 0.7),
            wall.at(0.9, -0.7),
            wall.at(-0.9, -0.7),
        ]
        .map(|p| cam.project_undist(p))
        .to_vec()
    };
    let p_left = add_wall_horizontals(&left_wall, &mut lines);
    let p_right = add_wall_horizontals(&right_wall, &mut lines);
    let guess = CameraIntrinsics::guess(w, h);
    let polished = polish_directions(&lines, &[(&p_left, 320.0), (&p_right, 320.0)], &guess);
    assert!(polished.up.is_some());
    assert!(polished.levels[0].is_some() && polished.levels[1].is_some());
    assert!(
        (polished.intrinsics.focal - f_true).abs() < (guess.focal - f_true).abs() * 0.4,
        "guess={} polished={} true={f_true}",
        guess.focal,
        polished.intrinsics.focal
    );
}

#[test]
fn one_wall_moves_a_tilted_cameras_focal_a_little_and_leaves_a_level_one_its_guess() {
    let (w, h) = (960_u32, 540_u32);
    let f_true = 700.0;
    let wall = WallScene::turned(60.0, 3.0);
    // The focal polished from a 5% low guess, seen from `height` above the wall's middle.
    let polished_from = |height: f64| {
        let cam = Cam3D::looking([0.0, height, 0.0], wall.center, w, h, f_true, 0.0, None);
        let line = |a: [f64; 3], b: [f64; 3]| {
            PhotoLine::new(cam.project_undist(a), cam.project_undist(b), 200)
        };
        let mut lines = Vec::new();
        for t in [-0.6, 0.0, 0.6] {
            lines.push(line(wall.at(t, -0.6), wall.at(t, 0.6)));
            lines.push(line(wall.at(-0.8, t), wall.at(0.8, t)));
        }
        let face = [
            wall.at(-0.9, 0.7),
            wall.at(0.9, 0.7),
            wall.at(0.9, -0.7),
            wall.at(-0.9, -0.7),
        ]
        .map(|p| cam.project_undist(p));
        let guess = CameraIntrinsics {
            focal: f_true * 0.95,
            ..cam.k
        };
        let polished = polish_directions(&lines, &[(&face, 300.0)], &guess);
        assert!(polished.up.is_some() && polished.levels[0].is_some());
        polished.intrinsics.focal / f_true
    };
    // Level: `up` is at infinity in the picture, so nothing about the focal can be read.
    let level = polished_from(0.0);
    assert!((level - 0.95).abs() < 0.001, "{level}");
    // Looking down 10 degrees: the right way, and only as far as changes a shape by 1%.
    let tilted = polished_from(3.0 * 10.0_f64.to_radians().tan());
    assert!((0.958..0.968).contains(&tilted), "{tilted}");
}

#[test]
fn crooked_edges_on_one_wall_cost_a_right_focal_guess_no_more_than_1pct() {
    let (w, h) = (640_u32, 360_u32);
    // Degrees out of level of a wall's four level edges, and out of plumb of its four uprights.
    let rooms = [
        ([1.0; 4], [0.0; 4]),
        ([-1.0; 4], [0.0; 4]),
        ([2.0; 4], [0.0; 4]),
        ([-2.0; 4], [0.0; 4]),
        ([1.3, 1.1, 0.3, 1.4], [0.7, -0.9, 0.9, 0.5]),
    ];
    for yaw in [0.0, 15.0, 30.0, 45.0, 60.0] {
        for down in [2.0_f64, 4.0, 7.0, 10.0] {
            let wall = WallScene::turned(yaw, 3.2);
            let eye = [0.0, 3.2 * down.to_radians().tan(), 0.0];
            let cam = Cam3D::looking(eye, wall.center, w, h, 448.0, 0.0, None);
            let seen = |u: f64, v: f64| cam.project_undist(wall.at(u, v));
            let face = [
                seen(-1.0, 0.8),
                seen(1.0, 0.8),
                seen(1.0, -0.8),
                seen(-1.0, -0.8),
            ];
            let width = face[0].distance(face[1]);
            let center = (face[0] + face[1] + face[2] + face[3]).scale(0.25);
            // A square, and one on its point.
            let squares = [
                [(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)],
                [(0.0, 0.6), (0.6, 0.0), (0.0, -0.6), (-0.6, 0.0)],
            ]
            .map(|q| q.map(|(u, v)| seen(u, v)));
            let errors = |k: &CameraIntrinsics, level: &Direction3, up: &Direction3| {
                let plane = FacePlane::from_directions(k, level.ray, up.ray, center).unwrap();
                squares.map(|q| {
                    let shape = plane.measure_quad(k, q).unwrap();
                    [shape.aspect, shape.diagonals[0] / shape.diagonals[1]]
                        .map(|ratio| (ratio - 1.0).abs())
                })
            };
            for (level_out, plumb_out) in rooms {
                let mut lines = Vec::new();
                for (i, t) in [-0.6, -0.3, 0.3, 0.6].into_iter().enumerate() {
                    let lean = 0.6 * f64::to_radians(plumb_out[i]).tan();
                    let rise = 0.7 * f64::to_radians(level_out[i]).tan();
                    lines.push(PhotoLine::new(
                        seen(t - lean, -0.6),
                        seen(t + lean, 0.6),
                        200,
                    ));
                    lines.push(PhotoLine::new(
                        seen(-0.7, t - rise),
                        seen(0.7, t + rise),
                        200,
                    ));
                }
                let up = find_room_up(&lines, &cam.k).unwrap();
                let level = find_face_level(&lines, &face, width, &up, &cam.k).unwrap();
                let kept = errors(&cam.k, &level, &up);
                let polished = polish_directions(&lines, &[(&face, width)], &cam.k);
                let after = errors(
                    &polished.intrinsics,
                    &polished.levels[0].unwrap(),
                    &polished.up.unwrap(),
                );
                for (was, is) in kept.iter().flatten().zip(after.iter().flatten()) {
                    assert!(
                        *is <= was + 0.01,
                        "wall {yaw}, camera {down}, edges {level_out:?}: {was:.4} became {is:.4}"
                    );
                }
            }
        }
    }
}
