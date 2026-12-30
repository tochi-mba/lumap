//! Rooms made of planes, cameras with known places and bent lenses, and noise: what comes back
//! must be where the cameras were put, or a reason why that cannot be known.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::depth::add3;
use crate::stereo_fit::ray;
use crate::touch::{classify_two_view_hand_touch, SurfacePlane3d, TouchCueTrigger};

/// A view with a known place. World: right, down, into the room; metres.
struct Cam {
    at: [f64; 3],
    axes: [[f64; 3]; 3],
    focal: f64,
    middle: Vec2,
    size: (u32, u32),
    lens: LensDistortion,
    /// What keystone or "screen fit" does to a projector's picture: its height by this much,
    /// and its upright lines leaning by this much (a tangent).
    reshaped: (f64, f64),
}

impl Cam {
    fn looking(
        at: [f64; 3],
        to: [f64; 3],
        focal: f64,
        size: (u32, u32),
        k: (f64, f64),
        shift: f64,
    ) -> Self {
        let ahead = norm3(sub3(to, at));
        let right = norm3(cross3([0.0, 1.0, 0.0], ahead));
        Self {
            at,
            axes: [right, cross3(ahead, right), ahead],
            focal,
            middle: Vec2::new(f64::from(size.0) / 2.0, f64::from(size.1) / 2.0 + shift),
            size,
            lens: LensDistortion {
                k1: k.0,
                k2: k.1,
                ..LensDistortion::identity(size.0, size.1)
            },
            reshaped: (1.0, 0.0),
        }
    }

    /// The direction seen at picture position `p`, as long as its way ahead is 1.
    fn dir(&self, p: Vec2) -> [f64; 3] {
        let mut q = ray(self.lens.undistort(p), self.focal, self.middle);
        q[1] /= self.reshaped.0;
        q[0] -= self.reshaped.1 * q[1];
        mul_v(&transpose(&self.axes), q)
    }

    /// Where the camera sees `x`, when it is in the picture.
    fn sees(&self, x: [f64; 3]) -> Option<Vec2> {
        let v = mul_v(&self.axes, sub3(x, self.at));
        if v[2] <= 0.0 {
            return None;
        }
        let p = self.lens.distort(Vec2::new(
            self.focal * (v[0] + self.reshaped.1 * v[1]) / v[2] + self.middle.x,
            self.focal * self.reshaped.0 * v[1] / v[2] + self.middle.y,
        ));
        let inside = p.x >= 0.0
            && p.y >= 0.0
            && p.x < f64::from(self.size.0)
            && p.y < f64::from(self.size.1);
        inside.then_some(p)
    }
}

/// A wall 3 m away with, in front of it, what a room has: boxes' fronts and sides, a floor.
struct Scene(Vec<Plane>);

/// A normal, a point on it, and the box (from, to) its points are in.
type Plane = ([f64; 3], [f64; 3], [f64; 3], [f64; 3]);

const FAR: f64 = 100.0;

fn wall() -> Scene {
    Scene(vec![(
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 3.0],
        [-FAR; 3],
        [FAR; 3],
    )])
}

/// The wall, a box `deep` metres off it, the floor and a side wall.
fn furnished(deep: f64) -> Scene {
    let mut s = wall();
    let front = 3.0 - deep;
    s.0.push((
        [0.0, 0.0, 1.0],
        [0.0, 0.0, front],
        [0.15, -0.1, -FAR],
        [0.8, 0.6, FAR],
    ));
    s.0.push((
        [1.0, 0.0, 0.0],
        [0.15, 0.0, 0.0],
        [-FAR, -0.1, front],
        [FAR, 0.6, 3.0],
    ));
    s.0.push((
        [0.0, 1.0, 0.0],
        [0.0, 0.75, 0.0],
        [-FAR; 3],
        [FAR, FAR, 3.0],
    ));
    s.0.push((
        [1.0, 0.0, 0.0],
        [-1.1, 0.0, 0.0],
        [-FAR; 3],
        [FAR, FAR, 3.0],
    ));
    s
}

impl Scene {
    /// How many times `d` from `o` the nearest surface is.
    fn hit(&self, o: [f64; 3], d: [f64; 3]) -> Option<f64> {
        self.0
            .iter()
            .filter_map(|(n, on, from, to)| {
                let t = dot3(*n, sub3(*on, o)) / dot3(*n, d);
                let x = add3(o, scale3(d, t));
                let inside = (0..3).all(|k| x[k] > from[k] - 1e-6 && x[k] < to[k] + 1e-6);
                (t.is_finite() && t > 1e-6 && inside).then_some(t)
            })
            .min_by(f64::total_cmp)
    }

    /// Where `cam` sees `x`, when nothing is in the way.
    fn seen(&self, cam: &Cam, x: [f64; 3]) -> Option<Vec2> {
        let clear = self.hit(cam.at, sub3(x, cam.at)).is_some_and(|t| t > 0.999);
        cam.sees(x).filter(|_| clear)
    }
}

/// The rig: a wide, bent action camera on the left, a phone on the right and the projector
/// below them, its picture thrown upwards as projectors do, squashed to 0.9 and leaning by 2.5
/// degrees as a real one's was measured to be.
fn rig(a_at: [f64; 3], b_at: [f64; 3]) -> (Cam, Cam, Cam) {
    let (a, b, mut p) = plain_rig(a_at, b_at);
    p.reshaped = (0.9, 2.5_f64.to_radians().tan());
    (a, b, p)
}

/// The same with a projector that leaves its picture alone.
fn plain_rig(a_at: [f64; 3], b_at: [f64; 3]) -> (Cam, Cam, Cam) {
    (
        Cam::looking(a_at, [0.05, 0.1, 3.0], 400.0, (640, 360), (-0.2, 0.03), 0.0),
        Cam::looking(b_at, [0.1, 0.0, 3.0], 930.0, (1280, 720), (-0.04, 0.0), 0.0),
        Cam::looking(
            [0.1, 0.5, 0.3],
            [0.0, 0.1, 3.0],
            1500.0,
            (1280, 720),
            (0.0, 0.0),
            160.0,
        ),
    )
}

const LEFT: [f64; 3] = [-1.1, -0.1, 0.1];
const RIGHT: [f64; 3] = [1.2, -0.3, 0.2];

/// Noise with a normal spread, the same every time.
struct Noise(Dice);

impl Noise {
    fn share(&mut self) -> f64 {
        (self.0.below(1 << 20) as f64 + 0.5) / f64::from(1 << 20)
    }

    fn next(&mut self) -> f64 {
        (-2.0 * self.share().ln()).sqrt() * (std::f64::consts::TAU * self.share()).cos()
    }

    fn near(&mut self, p: Vec2, sigma: f64) -> Vec2 {
        p + Vec2::new(self.next() * sigma, self.next() * sigma)
    }
}

/// What both cameras see of a grid of projector pixels, `sigma` pixels of noise on it, and a
/// share `lost` of the first camera's positions anywhere at all; with the true points.
fn matches(
    scene: &Scene,
    (a, b, p): &(Cam, Cam, Cam),
    sigma: f64,
    lost: f64,
) -> (Vec<Match>, Vec<[f64; 3]>) {
    let mut noise = Noise(Dice(4));
    let mut out = (Vec::new(), Vec::new());
    for y in (10..p.size.1).step_by(24) {
        for x in (10..p.size.0).step_by(24) {
            let at = Vec2::new(f64::from(x), f64::from(y));
            let d = p.dir(at);
            let Some(t) = scene.hit(p.at, d) else {
                continue;
            };
            let point = add3(p.at, scale3(d, t));
            let (Some(pa), Some(pb)) = (scene.seen(a, point), scene.seen(b, point)) else {
                continue;
            };
            let pa = if noise.share() < lost {
                Vec2::new(noise.share() * 640.0, noise.share() * 360.0)
            } else {
                noise.near(pa, sigma)
            };
            out.0.push(Match {
                a: pa,
                b: noise.near(pb, sigma),
                p: at,
            });
            out.1.push(point);
        }
    }
    out
}

/// The eyes as a scan would hand them over: the first lens measured a little wrong, the second
/// not at all.
fn eyes((a, b, _): &(Cam, Cam, Cam)) -> (Eye, Eye) {
    (
        Eye {
            size: a.size,
            lens: LensDistortion {
                k1: a.lens.k1 + 0.03,
                k2: 0.02,
                ..a.lens
            },
        },
        Eye {
            size: b.size,
            lens: LensDistortion::identity(b.size.0, b.size.1),
        },
    )
}

/// `x` as the pose's world has it: the first camera's right, up, ahead, in metres.
fn in_a(a: &Cam, x: [f64; 3]) -> [f64; 3] {
    let v = mul_v(&a.axes, sub3(x, a.at));
    [v[0], -v[1], v[2]]
}

fn degrees(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot3(norm3(a), norm3(b))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Checks `pose` against where the cameras were put: 3 % of the focal lengths, 0.7 degrees of
/// turn and 1.5 degrees of the way between them.
fn assert_right(pose: &StereoPose, (a, b, _): &(Cam, Cam, Cam)) {
    assert!((pose.a.fx / a.focal - 1.0).abs() < 0.03, "{}", pose.a.fx);
    assert!((pose.b.fx / b.focal - 1.0).abs() < 0.03, "{}", pose.b.fx);
    let ahead = in_a(a, add3(a.at, b.axes[2]));
    let right = in_a(a, add3(a.at, b.axes[0]));
    assert!(degrees(pose.b.forward, ahead) < 0.7);
    assert!(degrees(pose.b.right, right) < 0.7);
    let way = in_a(a, b.at);
    assert!(degrees(pose.b.origin, way) < 1.5);
    assert!((len3(pose.b.origin) - 1.0).abs() < 1e-9, "one unit apart");
}

/// How far, in millimetres, half the points come back from where they are, when the distance
/// between the cameras is known.
fn median_error_mm(
    pose: &StereoPose,
    (a, b, _): &(Cam, Cam, Cam),
    seen: &(Vec<Match>, Vec<[f64; 3]>),
) -> f64 {
    let apart = len3(sub3(a.at, b.at));
    let mut off: Vec<f64> = seen
        .0
        .iter()
        .zip(&seen.1)
        .filter_map(|(m, truth)| {
            let (from_a, from_b) = (pose.a.ray(m.a), pose.b.ray(m.b));
            let (x, _) = triangulate_ray_pair(pose.a.origin, from_a, pose.b.origin, from_b)?;
            Some(len3(sub3(scale3(x, apart), in_a(a, *truth))) * 1000.0)
        })
        .collect();
    median(&mut off).unwrap()
}

/// The projector squashes its picture and makes it lean. A solver that took it for a plain lens
/// agreed with these very points to 0.9 px, was sure of its focal lengths to 1.2 %, and had the
/// second camera's turned 17 degrees wrong and its focal length by 76 %.
#[test]
fn two_bent_cameras_are_found_whatever_the_projector_does_to_its_picture() {
    let scene = furnished(0.6);
    for rig in [rig(LEFT, RIGHT), plain_rig(LEFT, RIGHT)] {
        let (a, b) = eyes(&rig);
        // A tenth of a pixel of noise, what averaging over a neighbourhood leaves of a scan's.
        let seen = matches(&scene, &rig, 0.1, 0.0);
        let pose = pose(&a, &b, rig.2.size, &seen.0).unwrap();
        assert_right(&pose, &rig);
        assert!(pose.error_px < 0.2, "{}", pose.error_px);
        // Commit 2bf9d7d5 broadened this from 15 mm (plain lens) to 50 mm once the projector
        // model allows squash (0.9) and keystone lean (2.5 deg): half the points 3 m away stay
        // within five centimetres (reprojection error remains < 0.2 px).
        let off = median_error_mm(&pose, &rig, &seen);
        assert!(off < 50.0, "{off} mm");
    }
}

#[test]
fn wrong_readings_do_not_throw_it() {
    let (scene, rig) = (furnished(0.6), rig(LEFT, RIGHT));
    let (a, b) = eyes(&rig);
    // One reading in thirty from somewhere else entirely.
    let seen = matches(&scene, &rig, 0.1, 0.033);
    let pose = pose(&a, &b, rig.2.size, &seen.0).unwrap();
    assert_right(&pose, &rig);
    // With 1-in-30 outlier readings on the squashed/leaning projector (commit 2bf9d7d5),
    // median depth error stays within 50 mm (tighter than clean-input 15 mm is not expected here).
    let off = median_error_mm(&pose, &rig, &seen);
    assert!(off < 50.0, "{off} mm");
}

/// With a free projector, coarse readings leave the focal lengths loose: that is said.
#[test]
fn noise_makes_it_unsure_and_not_wrong() {
    let (scene, rig) = (furnished(0.6), rig(LEFT, RIGHT));
    let (a, b) = eyes(&rig);
    let seen = matches(&scene, &rig, 0.4, 0.033);
    let said = pose(&a, &b, rig.2.size, &seen.0);
    assert_eq!(said, Err(NotKnown::Unsure));
}

/// Cameras 8 cm apart see a wall 3 m off under nearly one angle: no depth comes of that.
#[test]
fn cameras_close_together_give_no_depth() {
    let scene = furnished(0.6);
    let rig = rig(LEFT, add3(LEFT, [0.08, 0.0, 0.0]));
    let (a, b) = eyes(&rig);
    let seen = matches(&scene, &rig, 0.1, 0.0);
    let said = pose(&a, &b, rig.2.size, &seen.0);
    assert!(
        matches!(said, Err(NotKnown::SameSpot | NotKnown::Unsure)),
        "{said:?}"
    );
}

#[test]
fn a_flat_wall_is_not_known() {
    let rig = rig(LEFT, RIGHT);
    let (a, b) = eyes(&rig);
    let (seen, _) = matches(&wall(), &rig, 0.3, 0.0);
    assert!(seen.len() > 500);
    assert_eq!(pose(&a, &b, rig.2.size, &seen), Err(NotKnown::Flat));
}

#[test]
fn two_scans_from_one_spot_are_not_known() {
    // Two centimetres apart, 3 m from everything.
    let rig = rig(LEFT, add3(LEFT, [0.02, 0.0, 0.0]));
    let (a, b) = eyes(&rig);
    let (seen, _) = matches(&furnished(0.6), &rig, 0.3, 0.0);
    assert!(seen.len() >= MIN_POINTS);
    let said = pose(&a, &b, rig.2.size, &seen);
    assert!(
        matches!(said, Err(NotKnown::SameSpot | NotKnown::Unsure)),
        "{said:?}"
    );
}

#[test]
fn too_few_shared_points_and_unrelated_scans_are_not_known() {
    let rig = rig(LEFT, RIGHT);
    let (a, b) = eyes(&rig);
    let (seen, _) = matches(&furnished(0.6), &rig, 0.3, 0.0);
    let few = &seen[..MIN_POINTS - 1];
    assert_eq!(pose(&a, &b, rig.2.size, few), Err(NotKnown::TooFew));
    assert_eq!(pose(&a, &b, rig.2.size, &[]), Err(NotKnown::TooFew));
    // The second camera's positions belong to other points: something moved.
    let mixed: Vec<Match> = seen
        .iter()
        .enumerate()
        .map(|(i, m)| Match {
            b: seen[(i * 37 + 11) % seen.len()].b,
            ..*m
        })
        .collect();
    let said = pose(&a, &b, rig.2.size, &mixed);
    assert!(
        matches!(said, Err(NotKnown::Disagree | NotKnown::Unsure)),
        "{said:?}"
    );
    let lost = Match {
        a: Vec2::new(f64::NAN, 0.0),
        ..seen[0]
    };
    assert_eq!(
        pose(&a, &b, rig.2.size, &[lost; 100]),
        Err(NotKnown::TooFew)
    );
}

#[test]
fn every_reason_says_what_to_do() {
    use NotKnown::{Disagree, EdgesDisagree, Flat, SameSpot, TooFew, Unsure};
    for why in [TooFew, Disagree, Flat, SameSpot, Unsure, EdgesDisagree] {
        let says = why.says();
        assert!(
            ["scan", "Scan", "Move"].iter().any(|w| says.contains(w)),
            "{says}"
        );
    }
}

/// The scan `cam` makes: for each of its pixels the whole projector pixel it sees.
fn scan(scene: &Scene, cam: &Cam, p: &Cam) -> Correspondence {
    let (w, h) = cam.size;
    let proj: Vec<[f32; 2]> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let d = cam.dir(Vec2::new(f64::from(x), f64::from(y)));
            let seen = scene
                .hit(cam.at, d)
                .and_then(|t| scene.seen(p, add3(cam.at, scale3(d, t))));
            seen.map_or([f32::NAN; 2], |q| [q.x.round() as f32, q.y.round() as f32])
        })
        .collect();
    Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: p.size.0,
        proj_h: p.size.1,
        confidence: vec![200; proj.len()],
        proj,
        band: Vec::new(),
    }
}

/// Two whole scans, made and read as lumap's are, give the room: the box stands off the wall
/// by what it does, and a finger on the box is told from one held 15 cm in front of it.
#[test]
#[allow(clippy::too_many_lines)]
fn two_scans_give_the_room_and_tell_a_touch_from_a_hover() {
    let (scene, mut rig) = (furnished(0.6), rig(LEFT, RIGHT));
    // Half-size pictures: enough, and quick in a debug build.
    for (cam, size, focal) in [
        (&mut rig.0, (480, 270), 300.0),
        (&mut rig.1, (640, 360), 465.0),
        (&mut rig.2, (960, 540), 1125.0),
    ] {
        let k = (cam.lens.k1, cam.lens.k2);
        let shift = (cam.middle.y / f64::from(cam.size.1) - 0.5) * f64::from(size.1);
        let to = add3(cam.at, cam.axes[2]);
        let reshaped = cam.reshaped;
        *cam = Cam::looking(cam.at, to, focal, size, k, shift);
        cam.reshaped = reshaped;
    }
    let (a, b, p) = &rig;
    let (scan_a, scan_b) = (scan(&scene, a, p), scan(&scene, b, p));
    let (map_a, map_b) = (scan_a.invert(), scan_b.invert());
    let (eye_a, _) = eyes(&rig);
    let room = room(
        &Seen {
            corr: &scan_a,
            map: &map_a,
            lens: Some(eye_a.lens),
        },
        &Seen {
            corr: &scan_b,
            map: &map_b,
            lens: None,
        },
    )
    .unwrap();
    assert_right(&room.pose, &rig);

    // In metres, once somebody measured how far apart the cameras stood.
    let apart = len3(sub3(a.at, b.at));
    let metric = room.in_metres(apart);
    assert!((len3(metric.pose.b.origin) - apart).abs() < 1e-9);
    assert_eq!(metric.in_metres(1.0).metres, Some(1.0));
    let known: Vec<f64> = {
        let (w, h) = (metric.cloud.width, metric.cloud.height);
        let mut off: Vec<f64> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let got = metric.cloud.points[(y * w + x) as usize]?;
                let at = Vec2::new(
                    (f64::from(x) + 0.5) / f64::from(w) * f64::from(p.size.0),
                    (f64::from(y) + 0.5) / f64::from(h) * f64::from(p.size.1),
                );
                let d = p.dir(at);
                let truth = add3(p.at, scale3(d, scene.hit(p.at, d)?));
                Some(len3(sub3(got, in_a(a, truth))))
            })
            .collect();
        off.sort_by(f64::total_cmp);
        off
    };
    assert!(known.len() > 3000, "{} points", known.len());
    let half = known[known.len() / 2] * 1000.0;
    assert!(half < 30.0, "{half} mm");

    // Off the wall by a share of the picture's width: the box is 60 cm off a 2.4 m picture.
    let relief = room.relief().unwrap();
    let at = |u: f64, v: f64| {
        let d = p.dir(Vec2::new(u * f64::from(p.size.0), v * f64::from(p.size.1)));
        let hit = add3(p.at, scale3(d, scene.hit(p.at, d).unwrap()));
        let (x, y) = ((u * 160.0) as usize, (v * 90.0) as usize);
        (relief[y * 160 + x], 3.0 - hit[2])
    };
    let (on_wall, off) = at(0.3, 0.2);
    assert!(off.abs() < 1e-9);
    assert!(on_wall.unwrap().abs() < 0.02, "{on_wall:?}");
    let (on_box, off) = at(0.68, 0.6);
    assert!((off - 0.6).abs() < 1e-9, "the test looks at the box");
    assert!(on_box.unwrap() > 0.15, "{on_box:?}");

    // The box's front, from the room itself: three of its points.
    let corner = |x: f64, y: f64| in_a(a, [x, y, 2.4]);
    let (o, r, u) = (corner(0.15, 0.6), corner(0.8, 0.6), corner(0.15, -0.1));
    let (across, up) = (sub3(r, o), sub3(u, o));
    let face = SurfacePlane3d {
        origin: o,
        normal: norm3(cross3(across, up)),
        u_axis: norm3(across),
        v_axis: norm3(up),
        width_m: len3(across),
        height_m: len3(up),
    };
    let mut trigger = TouchCueTrigger {
        surface_id: "box".into(),
        cue_id: "knock".into(),
        engaged: false,
    };
    let mut fires = |finger: [f64; 3]| {
        let (ta, tb) = (a.sees(finger).unwrap(), b.sees(finger).unwrap());
        let state = classify_two_view_hand_touch(
            &metric.pose.a,
            ta,
            &metric.pose.b,
            tb,
            &face,
            crate::touch::DEFAULT_TOUCH_THRESHOLD_M,
            0.3,
        )
        .unwrap();
        trigger.update(state).is_some()
    };
    assert!(!fires([0.45, 0.2, 2.25]), "15 cm in front of the box");
    assert!(fires([0.45, 0.2, 2.4]), "on it");
    assert!(!fires([0.45, 0.2, 2.4]), "still on it");
    assert!(!fires([0.45, 0.2, 2.25]), "and off again");
}

/// Two scans from the same phone, turned 5 degrees and moved 1 % of the distance (3 cm at 3 m),
/// recover the focal length within 2 %. Moving the projector by 10 px between scans is refused.
#[test]
fn a_nudged_phone_gives_its_focal_length_within_two_percent() {
    let scene = furnished(0.6);
    let f_true = 930.0;
    let size = (1280, 720);
    let turn_rad = 5.0_f64.to_radians();
    let a = Cam::looking(
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 3.0],
        f_true,
        size,
        (-0.04, 0.0),
        0.0,
    );
    let b_at = [0.02, 0.02, 0.01];
    let b_to = [
        b_at[0] + 3.0 * turn_rad.sin(),
        b_at[1],
        b_at[2] + 3.0 * turn_rad.cos(),
    ];
    let b = Cam::looking(b_at, b_to, f_true, size, (-0.04, 0.0), 0.0);
    let mut p = Cam::looking(
        [0.1, 0.5, 0.3],
        [0.0, 0.1, 3.0],
        1500.0,
        (1280, 720),
        (0.0, 0.0),
        160.0,
    );
    p.reshaped = (0.9, 2.5_f64.to_radians().tan());

    let eye_a = Eye {
        size,
        lens: LensDistortion::identity(size.0, size.1),
    };
    let eye_b = eye_a;

    // 1. Projector stood still: recovers focal length within 2 %.
    let cam_rig = (a, b, p);
    let (good, _) = matches(&scene, &cam_rig, 0.1, 0.0);
    let est = focal_from_pair(&eye_a, &eye_b, &good).unwrap();
    assert!(
        (est.focal_px / f_true - 1.0).abs() < 0.02,
        "expected {f_true} within 2 %, got {:.1} px",
        est.focal_px
    );
    assert_eq!(est.source, focal::FocalSource::TurnedPhone);

    // 2. Projector bumped/tilted by ~10 camera px vertically between scan A and scan B: refused.
    let (a, b, p) = &cam_rig;
    let mut p_moved = Cam::looking(
        [0.1, 0.5, 0.3],
        [0.0, 0.132, 3.0],
        1500.0,
        (1280, 720),
        (0.0, 0.0),
        160.0,
    );
    p_moved.reshaped = p.reshaped;
    let mut noise = Noise(Dice(9));
    let mut moved = Vec::new();
    for y in (10..p.size.1).step_by(24) {
        for x in (10..p.size.0).step_by(24) {
            let at = Vec2::new(f64::from(x), f64::from(y));
            let da = p.dir(at);
            let db = p_moved.dir(at);
            let (Some(ta), Some(tb)) = (scene.hit(p.at, da), scene.hit(p_moved.at, db)) else {
                continue;
            };
            let xa = add3(p.at, scale3(da, ta));
            let xb = add3(p_moved.at, scale3(db, tb));
            if let (Some(pa), Some(pb)) = (scene.seen(a, xa), scene.seen(b, xb)) {
                moved.push(Match {
                    a: noise.near(pa, 0.1),
                    b: noise.near(pb, 0.1),
                    p: at,
                });
            }
        }
    }
    assert_eq!(
        focal_from_pair(&eye_a, &eye_b, &moved),
        Err(FocalRefused::ProjectorMoved)
    );
}

#[test]
fn coplanar_slide_and_pure_yaw_is_refused_honestly() {
    let scene = furnished(0.6);
    let f_true = 930.0;
    let size = (1280, 720);
    let turn_rad = 5.0_f64.to_radians();
    let a = Cam::looking(
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 3.0],
        f_true,
        size,
        (-0.04, 0.0),
        0.0,
    );
    let b_at = [0.03, 0.0, 0.0];
    let b_to = [
        b_at[0] + 3.0 * turn_rad.sin(),
        b_at[1],
        b_at[2] + 3.0 * turn_rad.cos(),
    ];
    let b = Cam::looking(b_at, b_to, f_true, size, (-0.04, 0.0), 0.0);
    let mut p = Cam::looking(
        [0.1, 0.5, 0.3],
        [0.0, 0.1, 3.0],
        1500.0,
        (1280, 720),
        (0.0, 0.0),
        160.0,
    );
    p.reshaped = (0.9, 2.5_f64.to_radians().tan());

    let eye = Eye {
        size,
        lens: LensDistortion::identity(size.0, size.1),
    };
    let cam_rig = (a, b, p);
    let (coplanar, _) = matches(&scene, &cam_rig, 0.1, 0.0);
    assert_eq!(
        focal_from_pair(&eye, &eye, &coplanar),
        Err(FocalRefused::Unsure)
    );
}
