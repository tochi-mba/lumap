//! 50-seed honesty, multi-start agreement, moved-projector, and unrelated-camera tests for
//! [`super::from_turned_phone`].

#![allow(clippy::unwrap_used)]

use super::*;
use crate::depth::sub3;
use crate::stereo_fit::{transpose, Dice};

#[derive(Clone, Copy)]
struct Box3 {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Box3 {
    fn hit(&self, from: [f64; 3], dir: [f64; 3]) -> Option<f64> {
        let (mut near, mut far) = (0.05_f64, 1e9_f64);
        for k in 0..3 {
            if dir[k].abs() < 1e-12 {
                if from[k] < self.lo[k] || from[k] > self.hi[k] {
                    return None;
                }
            } else {
                let (t0, t1) = (
                    (self.lo[k] - from[k]) / dir[k],
                    (self.hi[k] - from[k]) / dir[k],
                );
                near = near.max(t0.min(t1));
                far = far.min(t0.max(t1));
            }
        }
        (far > near).then_some(near)
    }
}

struct Scene {
    wall: f64,
    boxes: Vec<Box3>,
}

impl Scene {
    fn furnished() -> Self {
        Self {
            wall: 3.0,
            boxes: vec![
                Box3 {
                    lo: [-0.9, -0.5, 2.3],
                    hi: [-0.3, 0.4, 3.0],
                },
                Box3 {
                    lo: [0.25, -0.25, 2.45],
                    hi: [0.85, 0.5, 3.0],
                },
                Box3 {
                    lo: [-0.25, 0.25, 2.6],
                    hi: [0.2, 0.65, 3.0],
                },
            ],
        }
    }

    fn hit(&self, from: [f64; 3], dir: [f64; 3]) -> Option<f64> {
        let mut best = (dir[2] > 1e-9)
            .then(|| (self.wall - from[2]) / dir[2])
            .filter(|t| *t > 0.05);
        for b in &self.boxes {
            if let Some(t) = b.hit(from, dir) {
                if best.is_none_or(|prev| t < prev) {
                    best = Some(t);
                }
            }
        }
        best
    }

    fn see(&self, cam: &Cam, world: [f64; 3]) -> Option<Vec2> {
        let d = sub3(world, cam.at);
        let dist = len3(d);
        let dir = scale3(d, 1.0 / dist.max(1e-12));
        let hit = self.hit(cam.at, dir)?;
        if (hit - dist).abs() > 0.02 {
            return None;
        }
        cam.project(world)
    }
}

#[derive(Clone, Copy)]
struct Cam {
    at: [f64; 3],
    axes: M3,
    f: f64,
    size: (u32, u32),
    lens: LensDistortion,
}

impl Cam {
    fn looking(at: [f64; 3], to: [f64; 3], f: f64, size: (u32, u32), k1: f64) -> Self {
        let fwd = norm3(sub3(to, at));
        let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
        let down = cross3(fwd, right);
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        Self {
            at,
            axes: [right, down, fwd],
            f,
            size,
            lens: LensDistortion {
                k1,
                k2: 0.0,
                cx: w * 0.5,
                cy: h * 0.5,
                scale: w.max(h) * 0.5,
            },
        }
    }

    fn dir(&self, px: Vec2) -> [f64; 3] {
        let u = self.lens.undistort(px);
        let v = [
            (u.x - self.lens.cx) / self.f,
            (u.y - self.lens.cy) / self.f,
            1.0,
        ];
        norm3(mul_v(&transpose(&self.axes), v))
    }

    fn project(&self, world: [f64; 3]) -> Option<Vec2> {
        let c = mul_v(&self.axes, sub3(world, self.at));
        if c[2] <= 0.1 {
            return None;
        }
        let u = Vec2::new(
            self.lens.cx + self.f * c[0] / c[2],
            self.lens.cy + self.f * c[1] / c[2],
        );
        let p = self.lens.distort(u);
        (p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(self.size.0) && p.y < f64::from(self.size.1))
            .then_some(p)
    }
}

fn gaussian(rng: &mut Dice, sigma: f64) -> f64 {
    let mut sum = 0.0;
    for _ in 0..12 {
        sum += rng.below(1_000_000) as f64 / 1_000_000.0;
    }
    (sum - 6.0) * sigma
}

fn make_matches(
    scene: &Scene,
    a: &Cam,
    b: &Cam,
    proj_a: &Cam,
    proj_b: &Cam,
    seed: u32,
    noise_px: f64,
) -> Vec<Match> {
    let mut rng = Dice(seed);
    let mut out = Vec::new();
    for y in (20..proj_a.size.1).step_by(28) {
        for x in (20..proj_a.size.0).step_by(28) {
            let p = Vec2::new(f64::from(x), f64::from(y));
            let (da, db) = (proj_a.dir(p), proj_b.dir(p));
            let (Some(ta), Some(tb)) = (scene.hit(proj_a.at, da), scene.hit(proj_b.at, db)) else {
                continue;
            };
            let xa = add3(proj_a.at, scale3(da, ta));
            let xb = add3(proj_b.at, scale3(db, tb));
            if let (Some(pa), Some(pb)) = (scene.see(a, xa), scene.see(b, xb)) {
                out.push(Match {
                    a: Vec2::new(
                        pa.x + gaussian(&mut rng, noise_px),
                        pa.y + gaussian(&mut rng, noise_px),
                    ),
                    b: Vec2::new(
                        pb.x + gaussian(&mut rng, noise_px),
                        pb.y + gaussian(&mut rng, noise_px),
                    ),
                    p,
                });
            }
        }
    }
    out
}

fn make_turned_pair(f_a: f64, f_b: f64) -> (Cam, Cam, Cam) {
    let size = (1280, 720);
    let turn_rad = 5.0_f64.to_radians();
    let a = Cam::looking([0.0, 0.0, 0.0], [0.0, 0.0, 3.0], f_a, size, -0.04);
    let b_at = [0.02, 0.02, 0.01];
    let b_to = [
        b_at[0] + 3.0 * turn_rad.sin(),
        b_at[1],
        b_at[2] + 3.0 * turn_rad.cos(),
    ];
    let b = Cam::looking(b_at, b_to, f_b, size, -0.04);
    let p = Cam::looking([0.1, 0.5, 0.3], [0.0, 0.1, 3.0], 1500.0, size, 0.0);
    (a, b, p)
}

#[test]
fn fifty_seed_turned_phone_is_accurate_and_honest() {
    let scene = Scene::furnished();
    let f_true = 930.0;
    let (a, b, p) = make_turned_pair(f_true, f_true);
    let eye = Eye {
        size: a.size,
        lens: LensDistortion::identity(a.size.0, a.size.1),
    };
    let mut answered = 0usize;
    let mut within_2sigma = 0usize;
    for seed in 1..=50u32 {
        let pairs = make_matches(&scene, &a, &b, &p, &p, seed, 0.1);
        let Ok(est) = from_turned_phone(&eye, &eye, &pairs) else {
            continue;
        };
        answered += 1;
        let err = (est.focal_px - f_true).abs();
        assert!(
            err / f_true <= 0.02,
            "seed {seed}: focal {:.1} off by {:.2}% (> 2%)",
            est.focal_px,
            100.0 * err / f_true
        );
        if err <= 2.0 * est.error_share * est.focal_px {
            within_2sigma += 1;
        }
    }
    assert!(
        answered >= 40,
        "only {answered}/50 seeds produced a focal estimate"
    );
    assert!(
        within_2sigma * 100 >= answered * 95,
        "honest error failed: {within_2sigma}/{answered} within 2 sigma"
    );
}

#[test]
fn moved_projector_and_unrelated_cameras_are_refused() {
    let scene = Scene::furnished();
    let (a, b, p) = make_turned_pair(930.0, 930.0);
    // Projector bumped 15 cm sideways and tilted ~2.1 deg: non-epipolar box-vs-wall parallax.
    let p_moved = Cam::looking([0.25, 0.5, 0.3], [0.15, 0.2, 3.0], 1500.0, p.size, 0.0);
    let eye = Eye {
        size: a.size,
        lens: LensDistortion::identity(a.size.0, a.size.1),
    };
    let moved = make_matches(&scene, &a, &b, &p, &p_moved, 9, 0.1);
    assert_eq!(
        from_turned_phone(&eye, &eye, &moved),
        Err(FocalRefused::ProjectorMoved)
    );

    // Two unrelated cameras with different focal lengths at the same picture size.
    let (ua, ub, up) = make_turned_pair(650.0, 1100.0);
    let unrelated = make_matches(&scene, &ua, &ub, &up, &up, 17, 0.1);
    assert!(
        from_turned_phone(&eye, &eye, &unrelated).is_err(),
        "unrelated cameras must never return a focal estimate"
    );

    let small_eye = Eye {
        size: (960, 540),
        lens: LensDistortion::identity(960, 540),
    };
    assert_eq!(
        from_turned_phone(&eye, &small_eye, &moved),
        Err(FocalRefused::DifferentSize)
    );
}

#[test]
fn starts_agree_requires_two_close_competitive_starts() {
    let make = |f: f64, rms: f64| {
        let mut x = [0.0; UNKNOWNS];
        x[0] = f.ln();
        (
            TurnedFit {
                x,
                sigma: rms,
                rms_95: rms,
                p90: rms,
                normal: vec![vec![1.0; UNKNOWNS]; UNKNOWNS],
            },
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [1.0, 0.0, 0.0],
            0.0,
        )
    };
    assert!(!starts_agree(&[make(930.0, 0.10)], 930.0, 0.10));
    assert!(starts_agree(
        &[make(930.0, 0.10), make(940.0, 0.11)],
        930.0,
        0.10
    ));
    assert!(!starts_agree(
        &[make(930.0, 0.10), make(970.0, 0.11)],
        930.0,
        0.10
    ));
    // A far-worse non-competitive start does not veto agreeing starts.
    assert!(starts_agree(
        &[make(930.0, 0.10), make(935.0, 0.105), make(1400.0, 0.50)],
        930.0,
        0.10
    ));
}

#[test]
fn guess_matches_16_by_9_and_scales_by_diagonal() {
    let g = guess(1280, 720);
    assert!((g.focal_px - 0.70 * 1280.0).abs() < 1e-6);
    assert!((g.error_share - 0.15).abs() < 1e-12);
    assert_eq!(g.source, FocalSource::Guess);
    assert!(!g.is_measured());
    assert_eq!(g.finish_sentence(), None);

    let g43 = guess(1024, 768);
    let expected = 0.70 * 1280.0 * (1024.0_f64.hypot(768.0) / 1280.0_f64.hypot(720.0));
    assert!((g43.focal_px - expected).abs() < 1e-6);
}

#[test]
fn right_angle_recovers_focal_and_rejects_outliers_or_acute_pairs() {
    let prior = guess(1280, 720);
    let f_true = 900.0;
    let est = from_right_angle(
        Vec2::new(-f_true, 0.0),
        Vec2::new(f_true, 0.0),
        0.005,
        prior,
    )
    .unwrap();
    assert!((est.focal_px - f_true).abs() < 1e-6);
    assert_eq!(est.source, FocalSource::RightAngle);
    assert!(est.error_share >= SQUARENESS_DEG.to_radians());

    // Single pair off from guess by more than 2 errors (2 * 15% = 30%), inside 60..120 deg.
    let bad = from_right_angle(
        Vec2::new(-1250.0, 0.0),
        Vec2::new(1250.0, 0.0),
        0.005,
        prior,
    );
    assert_eq!(bad, None);

    // Directions far from 60..120 degrees apart are rejected.
    let acute = from_right_angle(Vec2::new(-100.0, 0.0), Vec2::new(-120.0, 0.0), 0.005, prior);
    assert_eq!(acute, None);

    // Same-side directions inside 60..120 degrees yield a non-positive -(v1 . v2) and are rejected.
    let same_side = from_right_angle(Vec2::new(100.0, 0.0), Vec2::new(3000.0, 0.0), 0.005, prior);
    assert_eq!(same_side, None);

    // Invalid prior error shares cannot bypass the 2-sigma outlier guard.
    for bad_err in [f64::NAN, 0.0, -0.15] {
        let bad_prior = FocalEstimate {
            error_share: bad_err,
            ..prior
        };
        assert_eq!(
            from_right_angle(
                Vec2::new(-f_true, 0.0),
                Vec2::new(f_true, 0.0),
                0.005,
                bad_prior
            ),
            None
        );
    }

    // A realistic slightly non-square room pair (763 px vs 896 px guess) stays within 2 sigma.
    let room =
        from_right_angle(Vec2::new(-763.0, 0.0), Vec2::new(763.0, 0.0), 0.005, prior).unwrap();
    assert!((room.focal_px - 763.0).abs() < 1e-6);
}

#[test]
fn combine_uses_inverse_variance_weighting_and_formats_plain_copy() {
    let g = guess(1280, 720);
    let t = FocalEstimate {
        focal_px: 911.0,
        error_share: 0.013,
        source: FocalSource::TurnedPhone,
        k1: Some(-0.03),
    };
    let c = combine(g, t);
    assert!((c.focal_px - 911.0).abs() < 0.5);
    assert!(c.error_share < t.error_share);
    assert_eq!(c.source, FocalSource::Combined);
    assert_eq!(c.k1, Some(-0.03));
    assert_eq!(
        t.detail_line(),
        "Lens: 911 px, +/- 1.3 %, from a turned phone"
    );
    assert_eq!(t.finish_sentence(), Some(KNOWN_LENS_SENTENCE));
    assert!(!KNOWN_LENS_SENTENCE.contains('\u{2014}'));
    assert!(!PROJECTOR_MOVED_DETAIL.contains('\u{2014}'));
}

#[test]
fn lens_key_separates_different_picture_sizes() {
    let a = LensKey::new("Phone", 1280, 720);
    let b = LensKey::new("Phone", 1280, 720);
    let c = LensKey::new("Phone", 960, 540);
    let d = LensKey::new("Other", 1280, 720);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_ne!(a, d);
}
