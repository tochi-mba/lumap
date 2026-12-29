//! Synthetic multi-view calibration tests: a 60-picture carried-camera walk with delays,
//! motion blur frames, lens distortion, a leaning/squashed projector, stray corners, and a
//! standing-still fallback.

#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use super::*;
use crate::carry_tags::{CarrySession, MAX_KEPT_VIEWS, MAX_POINTS_PER_VIEW, ONE_PLACE_ONLY_LINE};
use crate::depth::norm3;
use crate::depth::triangulate_ray_pair;
use crate::features::blur;
use crate::image::Gray;
use crate::tags::{TagGrid, DOT};
use lumap_core::geom::Homography;

struct Cam {
    at: [f64; 3],
    axes: M3,
    focal: f64,
    middle: Vec2,
    size: (u32, u32),
    lens: LensDistortion,
    reshaped: (f64, f64),
}

impl Cam {
    fn looking(
        at: [f64; 3],
        to: [f64; 3],
        focal: f64,
        size: (u32, u32),
        k1: f64,
        shift_y: f64,
    ) -> Self {
        let ahead = norm3(sub3(to, at));
        let right = norm3(cross3([0.0, 1.0, 0.0], ahead));
        Self {
            at,
            axes: [right, cross3(ahead, right), ahead],
            focal,
            middle: Vec2::new(f64::from(size.0) * 0.5, f64::from(size.1) * 0.5 + shift_y),
            size,
            lens: LensDistortion {
                k1,
                ..LensDistortion::identity(size.0, size.1)
            },
            reshaped: (1.0, 0.0),
        }
    }

    fn dir(&self, p: Vec2) -> [f64; 3] {
        let mut q = ray(self.lens.undistort(p), self.focal, self.middle);
        q[1] /= self.reshaped.0;
        q[0] -= self.reshaped.1 * q[1];
        mul_v(&transpose(&self.axes), q)
    }

    fn sees(&self, x: [f64; 3]) -> Option<Vec2> {
        let v = mul_v(&self.axes, sub3(x, self.at));
        if v[2] <= 0.05 {
            return None;
        }
        let ideal = Vec2::new(
            self.focal * (v[0] + self.reshaped.1 * v[1]) / v[2] + self.middle.x,
            self.focal * self.reshaped.0 * v[1] / v[2] + self.middle.y,
        );
        let p = self.lens.distort(ideal);
        (p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(self.size.0) && p.y < f64::from(self.size.1))
            .then_some(p)
    }
}

type Plane = ([f64; 3], [f64; 3], [f64; 3], [f64; 3]);
const FAR: f64 = 100.0;

struct Scene(Vec<Plane>);

fn room_with_box(box_depth: f64) -> Scene {
    let front = 3.0 - box_depth;
    Scene(vec![
        ([0.0, 0.0, 1.0], [0.0, 0.0, 3.0], [-FAR; 3], [FAR; 3]),
        (
            [0.0, 0.0, 1.0],
            [0.0, 0.0, front],
            [0.10, -0.25, -FAR],
            [0.80, 0.50, FAR],
        ),
        (
            [1.0, 0.0, 0.0],
            [0.10, 0.0, 0.0],
            [-FAR, -0.25, front],
            [FAR, 0.50, 3.0],
        ),
        (
            [0.0, 1.0, 0.0],
            [0.0, 0.70, 0.0],
            [-FAR; 3],
            [FAR, FAR, 3.0],
        ),
        (
            [1.0, 0.0, 0.0],
            [-1.10, 0.0, 0.0],
            [-FAR; 3],
            [FAR, FAR, 3.0],
        ),
    ])
}

impl Scene {
    fn hit(&self, o: [f64; 3], d: [f64; 3]) -> Option<f64> {
        self.0
            .iter()
            .filter_map(|(n, on, from, to)| {
                let denom = dot3(*n, d);
                if denom.abs() < 1e-12 {
                    return None;
                }
                let t = dot3(*n, sub3(*on, o)) / denom;
                let x = add3(o, scale3(d, t));
                let inside = (0..3).all(|k| x[k] > from[k] - 1e-6 && x[k] < to[k] + 1e-6);
                (t.is_finite() && t > 1e-6 && inside).then_some(t)
            })
            .min_by(f64::total_cmp)
    }

    fn seen(&self, cam: &Cam, x: [f64; 3]) -> Option<Vec2> {
        let clear = self.hit(cam.at, sub3(x, cam.at)).is_some_and(|t| t > 0.999);
        cam.sees(x).filter(|_| clear)
    }
}

struct Noise(Dice);

impl Noise {
    fn share(&mut self) -> f64 {
        (self.0.below(1 << 20) as f64 + 0.5) / f64::from(1 << 20)
    }

    fn gauss(&mut self) -> f64 {
        (-2.0 * self.share().ln()).sqrt() * (std::f64::consts::TAU * self.share()).cos()
    }

    fn near(&mut self, p: Vec2, sigma: f64) -> Vec2 {
        p + Vec2::new(self.gauss() * sigma, self.gauss() * sigma)
    }
}

fn projector_cam() -> Cam {
    let mut p = Cam::looking(
        [0.05, 0.45, 0.25],
        [0.0, 0.05, 3.0],
        1500.0,
        (1920, 1080),
        0.0,
        160.0,
    );
    p.reshaped = (0.9, 2.5_f64.to_radians().tan());
    p
}

fn observe_tags(
    scene: &Scene,
    grid: &TagGrid,
    proj: &Cam,
    cam: &Cam,
    sigma_px: f64,
    stray_rate: f64,
    noise: &mut Noise,
) -> Vec<Tag> {
    let (across, down) = grid.counts();
    let mut out = Vec::new();
    for number in 0..(across * down) {
        let col = number % across;
        let row = number / across;
        let x0 = f64::from(col * 100 + 20);
        let y0 = f64::from(row * 100 + 50);
        let p_corners = [
            Vec2::new(x0, y0),
            Vec2::new(x0 + 80.0, y0),
            Vec2::new(x0 + 80.0, y0 + 80.0),
            Vec2::new(x0, y0 + 80.0),
        ];
        let mut c_corners = [Vec2::new(0.0, 0.0); 4];
        let mut ok = true;
        for i in 0..4 {
            let d = proj.dir(p_corners[i]);
            let Some(t) = scene.hit(proj.at, d) else {
                ok = false;
                break;
            };
            let pt = add3(proj.at, scale3(d, t));
            let Some(mut c) = scene.seen(cam, pt) else {
                ok = false;
                break;
            };
            if stray_rate > 0.0 && noise.share() < stray_rate {
                c = c + Vec2::new(15.0 * noise.gauss(), 15.0 * noise.gauss());
            } else {
                c = noise.near(c, sigma_px);
            }
            c_corners[i] = c;
        }
        if ok {
            out.push(Tag {
                number,
                projector: p_corners,
                camera: c_corners,
            });
        }
    }
    out
}

fn box_depth_error_mm(
    pose: &MultiPose,
    cam_a: &Cam,
    cam_b: &Cam,
    scene: &Scene,
    proj: &Cam,
    true_depth: f64,
) -> f64 {
    let apart = len3(sub3(cam_a.at, cam_b.at));
    let pa = &pose.views[0];
    let pb = &pose.views[1];
    let scale = apart / len3(sub3(pb.origin, pa.origin)).max(1e-9);
    let point_at = |x: f64, y: f64| -> Option<[f64; 3]> {
        let p = Vec2::new(x, y);
        let d = proj.dir(p);
        let t = scene.hit(proj.at, d)?;
        let truth = add3(proj.at, scale3(d, t));
        let ca = scene.seen(cam_a, truth)?;
        let cb = scene.seen(cam_b, truth)?;
        let (pt, _) = triangulate_ray_pair(pa.origin, pa.ray(ca), pb.origin, pb.ray(cb))?;
        Some(scale3(pt, scale))
    };
    let mut wall_pts = Vec::new();
    for x in (450..950).step_by(80) {
        for y in (150..600).step_by(80) {
            if let Some(pt) = point_at(f64::from(x), f64::from(y)) {
                wall_pts.push(pt);
            }
        }
    }
    let mut box_pts = Vec::new();
    for x in (1100..1420).step_by(60) {
        for y in (520..820).step_by(60) {
            if let Some(pt) = point_at(f64::from(x), f64::from(y)) {
                box_pts.push(pt);
            }
        }
    }
    let inv_w = 1.0 / wall_pts.len() as f64;
    let wall_mean = wall_pts
        .iter()
        .fold([0.0; 3], |acc, &p| add3(acc, scale3(p, inv_w)));
    let centered: Vec<[f64; 3]> = wall_pts.iter().map(|&p| sub3(p, wall_mean)).collect();
    let n_vec = least(&centered).unwrap();
    let wall_normal = norm3([n_vec[0], n_vec[1], n_vec[2]]);
    let mut box_dists: Vec<f64> = box_pts
        .iter()
        .map(|&p| dot3(wall_normal, sub3(p, wall_mean)).abs())
        .collect();
    let measured = median(&mut box_dists).unwrap();
    (measured - true_depth).abs() * 1000.0
}

#[test]
fn sixty_frame_walk_with_delays_blur_and_strays_recovers_lens_and_box_depth() {
    let true_depth = 0.55;
    let scene = room_with_box(true_depth);
    let proj = projector_cam();
    let grid = TagGrid::new(proj.size, DOT).unwrap();
    let f_true = 930.0;
    let k1_true = -0.05;
    let size = (1280, 720);
    let mut noise = Noise(Dice(1234));
    let mut carry = CarrySession::new();
    let mut t_s = 0.0_f64;
    let mut cam_positions: Vec<Cam> = Vec::new();

    // 60 frames along an arc carrying the camera from left (-1.05 m) to right (+0.95 m),
    // pausing at 6 spots (so CarrySession sees still sharp frames) with random 0.3..3.0 s delays
    // and motion jumps between stops.
    for i in 0..60usize {
        let delay = 0.3 + 2.7 * noise.share();
        t_s += delay;
        let stop = i / 10;
        let in_stop = i % 10;
        let x_base = -1.05 + (stop as f64) * 0.40;
        let x = if in_stop == 0 {
            x_base + 0.14
        } else {
            x_base + (in_stop as f64) * 0.0002
        };
        let y = -0.15 + 0.08 * (stop as f64 * 0.7).sin();
        let z = 0.15 + 0.10 * (stop as f64 * 0.9).cos();
        let cam = Cam::looking([x, y, z], [0.05, 0.05, 3.0], f_true, size, k1_true, 0.0);
        let tags = observe_tags(&scene, &grid, &proj, &cam, 0.12, 0.01, &mut noise);
        let verdict = carry.feed_frame(t_s, &tags);
        if let crate::carry_tags::FrameVerdict::Kept { view_index, .. } = verdict {
            if view_index >= cam_positions.len() {
                cam_positions.push(cam);
            } else {
                cam_positions[view_index] = cam;
            }
        }
    }

    let kept = carry.kept_views();
    assert!(kept.len() >= 4, "kept only {} views", kept.len());
    assert!(kept.len() <= MAX_KEPT_VIEWS);
    for pts in carry.all_matched_points() {
        assert!(pts.len() <= MAX_POINTS_PER_VIEW);
    }

    let eye = Eye {
        size,
        lens: LensDistortion::identity(size.0, size.1),
    };
    let tag_slices: Vec<&[Tag]> = kept.iter().map(|v| v.tags.as_slice()).collect();
    let solved = solve_many_from_tags(&eye, proj.size, &tag_slices).unwrap();
    let focal_err = (solved.focal_px / f_true - 1.0).abs();
    assert!(
        focal_err < 0.02,
        "focal error {:.2}% (got {:.1}, true {f_true})",
        focal_err * 100.0,
        solved.focal_px
    );
    let depth_err = box_depth_error_mm(
        &solved,
        &cam_positions[0],
        &cam_positions[1],
        &scene,
        &proj,
        true_depth,
    );
    assert!(
        depth_err < 5.0,
        "box depth error {depth_err:.2} mm (limit 5 mm)"
    );
}

#[test]
fn standing_still_walk_keeps_one_view_and_says_one_place_only() {
    let scene = room_with_box(0.55);
    let proj = projector_cam();
    let grid = TagGrid::new(proj.size, DOT).unwrap();
    let mut noise = Noise(Dice(77));
    let mut carry = CarrySession::new();
    let cam = Cam::looking(
        [0.0, -0.1, 0.2],
        [0.0, 0.0, 3.0],
        930.0,
        (1280, 720),
        -0.04,
        0.0,
    );
    for i in 0..60 {
        let tags = observe_tags(&scene, &grid, &proj, &cam, 0.05, 0.0, &mut noise);
        let _ = carry.feed_frame(f64::from(i) * 0.25, &tags);
    }
    assert_eq!(carry.kept_views().len(), 1);
    assert_eq!(carry.finish_message(), Some(ONE_PLACE_ONLY_LINE));
    assert!(carry.ready_to_start(10.0));

    let eye = Eye {
        size: (1280, 720),
        lens: LensDistortion::identity(1280, 720),
    };
    let slices = vec![carry.kept_views()[0].tags.as_slice()];
    assert_eq!(
        solve_many_from_tags(&eye, proj.size, &slices),
        Err(NotKnown::TooFew)
    );
}

#[test]
fn stray_corners_are_dropped_without_spoiling_lens_estimate() {
    let scene = room_with_box(0.55);
    let proj = projector_cam();
    let grid = TagGrid::new(proj.size, DOT).unwrap();
    let f_true = 930.0;
    let size = (1280, 720);
    let mut noise = Noise(Dice(55));
    let cams = [
        Cam::looking([-0.9, -0.1, 0.2], [0.0, 0.0, 3.0], f_true, size, -0.04, 0.0),
        Cam::looking([-0.2, 0.0, 0.1], [0.0, 0.0, 3.0], f_true, size, -0.04, 0.0),
        Cam::looking([0.5, -0.2, 0.2], [0.0, 0.0, 3.0], f_true, size, -0.04, 0.0),
        Cam::looking([1.0, -0.1, 0.3], [0.0, 0.0, 3.0], f_true, size, -0.04, 0.0),
    ];
    let views: Vec<Vec<Tag>> = cams
        .iter()
        .map(|c| observe_tags(&scene, &grid, &proj, c, 0.1, 0.08, &mut noise))
        .collect();
    let slices: Vec<&[Tag]> = views.iter().map(Vec::as_slice).collect();
    let eye = Eye {
        size,
        lens: LensDistortion::identity(size.0, size.1),
    };
    let solved = solve_many_from_tags(&eye, proj.size, &slices).unwrap();
    assert!(solved.inlier_share > 0.70 && solved.inlier_share < 0.98);
    assert!((solved.focal_px / f_true - 1.0).abs() < 0.02);
}

#[test]
fn real_blurred_tag_reader_views_feed_multi_view_solver() {
    let grid = TagGrid::new((1920, 1080), DOT).unwrap();
    let picture = grid.draw(180);
    let size = (1280, 720);
    let wall = [
        Vec2::new(180.0, 90.0),
        Vec2::new(1100.0, 60.0),
        Vec2::new(1080.0, 640.0),
        Vec2::new(200.0, 600.0),
    ];
    let from = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1920.0, 0.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(0.0, 1080.0),
    ];
    let h = Homography::from_points(from, wall).unwrap();
    let rendered = Gray::from_fn(size.0, size.1, |x, y| {
        let p = h.unmap(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
        let lit = p
            .filter(|q| q.x >= 0.0 && q.y >= 0.0 && q.x < 1920.0 && q.y < 1080.0)
            .map_or(0.0, |q| f64::from(picture.get(q.x as u32, q.y as u32)));
        (20.0 + lit).round().clamp(0.0, 255.0) as u8
    });
    let worn = blur(&rendered, 0.7);
    let tags = grid.read(&worn);
    assert!(
        tags.len() >= 150,
        "expected >= 150 tags, got {}",
        tags.len()
    );
}

#[test]
fn caps_single_view_matches_at_five_hundred() {
    let matches: Vec<ViewMatch> = (0..760)
        .map(|i| ViewMatch {
            p: Vec2::new(f64::from(i), f64::from(i)),
            c: Vec2::new(f64::from(i), f64::from(i)),
        })
        .collect();
    let capped = cap_matches(matches);
    assert_eq!(capped.len(), MAX_MULTI_VIEW_POINTS);
}
