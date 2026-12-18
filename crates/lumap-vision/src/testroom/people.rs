//! People, pets, TVs, mirrors, truth extraction and imperfect camera simulation for [`super::DrawnRoom`].

use super::{add, dot, grain, sub, unit, DrawnRoom, P3};
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;

/// An axis-aligned ellipsoid representing a body part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipsoid {
    /// Centre in room metres.
    pub center: P3,
    /// Semi-axes `[rx, ry, rz]` in metres.
    pub radii: P3,
    /// Surface reflectance in `0..=1`.
    pub tone: f64,
    /// True for the head/face ellipsoid.
    pub is_face: bool,
}

impl Ellipsoid {
    fn new(center: P3, radii: P3, tone: f64, is_face: bool) -> Self {
        Self {
            center,
            radii,
            tone,
            is_face,
        }
    }
}

/// 3D joint positions of a person in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Joints {
    /// Head centre.
    pub head: P3,
    /// Torso centre.
    pub body: P3,
    /// `[left, right]` fingertip positions.
    pub hands: [P3; 2],
    /// `[left, right]` foot positions.
    pub feet: [P3; 2],
}

/// A person walking or standing in the room, made of ellipsoids.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    /// Person identifier.
    pub id: u32,
    /// Standing height in metres.
    pub height: f64,
    /// Shirt reflectance (`0.05`, `0.50`, `0.80`).
    pub shirt_tone: f64,
    /// Time-stamped floor positions `(time_s, [x, y_floor, z])`.
    pub path: Vec<(f64, P3)>,
    /// Optional explicit fingertip targets `[left, right]` in room metres.
    pub hand_reach: Option<[P3; 2]>,
}

impl Person {
    /// Creates a person moving along `path`.
    #[must_use]
    pub fn new(id: u32, height: f64, shirt_tone: f64, path: Vec<(f64, P3)>) -> Self {
        Self {
            id,
            height,
            shirt_tone,
            path,
            hand_reach: None,
        }
    }

    /// 3D joint positions at time `t` seconds.
    #[must_use]
    pub fn joints_at(&self, t: f64) -> Joints {
        let ((b, spd), s) = (sample_path(&self.path, t), self.height / 1.75);
        let st = if spd > 0.05 {
            (t * 5.0).sin() * 0.16 * s
        } else {
            0.0
        };
        let h = |x, q| {
            [
                b[0] + x * 0.28 * s,
                b[1] + 0.92 * s,
                b[2] - 0.08 * s + q * 0.6,
            ]
        };
        let f = |x, q| [b[0] + x * 0.10 * s, b[1] + 0.42 * s, b[2] + q];
        Joints {
            head: [b[0], b[1] + 1.61 * s, b[2]],
            body: [b[0], b[1] + 1.14 * s, b[2]],
            hands: self.hand_reach.unwrap_or([h(-1.0, -st), h(1.0, st)]),
            feet: [f(-1.0, st), f(1.0, -st)],
        }
    }

    /// Six ellipsoids (head, torso, two legs, two arms) at time `t` seconds.
    #[must_use]
    pub fn ellipsoids_at(&self, t: f64) -> [Ellipsoid; 6] {
        let (j, s, ts) = (self.joints_at(t), self.height / 1.75, self.shirt_tone);
        let arm = |dx: f64, h: P3| {
            Ellipsoid::new(
                [
                    (j.body[0] + dx * s + h[0]) * 0.5,
                    (j.body[1] + 0.20 * s + h[1]) * 0.5,
                    (j.body[2] + h[2]) * 0.5,
                ],
                [0.06 * s, 0.18 * s, 0.06 * s],
                ts,
                false,
            )
        };
        [
            Ellipsoid::new(j.head, [0.09 * s, 0.11 * s, 0.10 * s], 0.55, true),
            Ellipsoid::new(j.body, [0.20 * s, 0.26 * s, 0.13 * s], ts, false),
            Ellipsoid::new(j.feet[0], [0.08 * s, 0.42 * s, 0.09 * s], 0.22, false),
            Ellipsoid::new(j.feet[1], [0.08 * s, 0.42 * s, 0.09 * s], 0.22, false),
            arm(-0.20, j.hands[0]),
            arm(0.20, j.hands[1]),
        ]
    }
}

/// A cat or low pet moving on a floor path.
#[derive(Debug, Clone, PartialEq)]
pub struct Cat {
    /// Time-stamped floor positions `(time_s, [x, y_floor, z])`.
    pub path: Vec<(f64, P3)>,
    /// Coat reflectance in `0..=1`.
    pub tone: f64,
}

impl Cat {
    /// Ellipsoid representing the cat at `t` seconds.
    #[must_use]
    pub fn ellipsoid_at(&self, t: f64) -> Ellipsoid {
        let p = sample_path(&self.path, t).0;
        Ellipsoid::new(
            [p[0], p[1] + 0.13, p[2]],
            [0.19, 0.13, 0.11],
            self.tone,
            false,
        )
    }
}

/// A flickering television beside the wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Television {
    /// `[left, bottom, right, top]` in metres.
    pub area: [f64; 4],
    /// Distance in front of the wall in metres.
    pub z: f64,
}

/// A mirror patch on the wall (`z = 0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mirror {
    /// `[left, bottom, right, top]` in metres.
    pub area: [f64; 4],
}

/// Ground truth from the projector's viewpoint at one instant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoomTruth {
    /// Each person's `(id, Joints)` at that instant.
    pub joints: Vec<(u32, Joints)>,
    /// Sampled projector pixels `(px, py)` that strike a body ellipsoid.
    pub body_pixels: Vec<[u32; 2]>,
    /// Sampled projector pixels `(px, py)` that strike a face ellipsoid.
    pub face_pixels: Vec<[u32; 2]>,
    /// Sampled projector pixels `(px, py)` blocked before reaching the wall.
    pub shadow_pixels: Vec<[u32; 2]>,
}

/// Timed camera failure modes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraFault {
    /// Freezes at the picture taken at `t_s`.
    FreezeAt(f64),
    /// Outputs solid black from `t_s` onwards.
    GoBlackAt(f64),
    /// Shifts the image by `(dx, dy)` pixels from `(at, dx, dy)` onwards.
    NudgeAt(f64, f64, f64),
    /// Tilts/shakes smoothly from `t_s` onwards.
    PickedUpAt(f64),
    /// Stops delivering frames from `t_s` onwards.
    UnplugAt(f64),
}

/// Imperfect camera model wrapping a [`super::Pinhole`] for time-stepped room tests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimCamera {
    /// Base camera geometry.
    pub pinhole: super::Pinhole,
    /// Radial lens distortion coefficient.
    pub k1: f64,
    /// Mean delay in seconds (`room` is drawn as it was `delay_s` ago).
    pub delay_s: f64,
    /// Jitter amplitude in seconds.
    pub jitter_s: f64,
    /// Exposure hunting amplitude (0 = steady).
    pub exposure_hunt: f64,
    /// Response curve exponent (1.0 = linear).
    pub gamma: f64,
    /// Additive grain scale (0 = noiseless).
    pub noise: f64,
    /// Apply 8x8 block averaging (simulated compression).
    pub block_8x8: bool,
    /// Flip horizontally (selfie mirror).
    pub mirrored: bool,
    /// Quarter-turns clockwise (`0..=3`).
    pub quarter_turns: u8,
    /// Optional timed fault.
    pub fault: Option<CameraFault>,
}

impl SimCamera {
    /// Default clean camera around `pinhole`.
    #[must_use]
    pub fn new(pinhole: super::Pinhole) -> Self {
        Self {
            pinhole,
            k1: 0.0,
            delay_s: 0.0,
            jitter_s: 0.0,
            exposure_hunt: 0.0,
            gamma: 1.0,
            noise: 1.0,
            block_8x8: false,
            mirrored: false,
            quarter_turns: 0,
            fault: None,
        }
    }

    /// Draws the room at wall-clock time `t` (with delay, faults and imperfections). `None` if unplugged.
    #[must_use]
    pub fn render(&self, room: &DrawnRoom, projected: &Gray, t: f64, frame: u64) -> Option<Rgba> {
        let (w, h) = self.pinhole.size;
        let (mut dx, mut dy, mut t_eff) = (0.0, 0.0, t);
        match self.fault {
            Some(CameraFault::UnplugAt(a)) if t >= a => return None,
            Some(CameraFault::GoBlackAt(a)) if t >= a => {
                return Some(Rgba::from_fn(w, h, |_, _| [0, 0, 0, 255]))
            }
            Some(CameraFault::FreezeAt(a)) if t >= a => t_eff = a,
            Some(CameraFault::NudgeAt(a, x, y)) if t >= a => (dx, dy) = (x, y),
            Some(CameraFault::PickedUpAt(a)) if t >= a => {
                (dx, dy) = (40.0 * ((t - a) * 2.1).sin(), 25.0 * ((t - a) * 1.7).cos());
            }
            _ => {}
        }
        let j = grain(frame as u32, 1, 9) * 0.5 * self.jitter_s;
        let (t_r, exp) = (
            (t_eff - self.delay_s - j).max(0.0),
            1.0 + self.exposure_hunt * (t_eff * 0.9).sin(),
        );
        let (fw, fh) = (f64::from(w), f64::from(h));
        let mut out = Rgba::from_fn(w, h, |x, y| {
            let (mut sx, mut sy) = (
                f64::from(if self.mirrored { w - 1 - x } else { x }) + 0.5 - dx,
                f64::from(y) + 0.5 - dy,
            );
            if self.k1.abs() > 1e-6 {
                let (nx, ny) = ((sx - fw * 0.5) / fw, (sy - fh * 0.5) / fw);
                let s = 1.0 + self.k1 * (nx * nx + ny * ny);
                (sx, sy) = (
                    fw * 0.5 + (sx - fw * 0.5) * s,
                    fh * 0.5 + (sy - fh * 0.5) * s,
                );
            }
            room.hit_at(self.pinhole.at, self.pinhole.ray(Vec2::new(sx, sy)), t_r, 0)
                .map_or([0, 0, 0, 255], |hit| {
                    let (amb, beam, _) = room.lit_with(&hit, Some(projected), t_r);
                    let lin = ((amb + beam + hit.emissive) * exp / 255.0).clamp(0.0, 1.0);
                    let g = if self.noise > 0.0 {
                        grain(x, y, frame as u32 + 1) * 0.5 * self.noise
                    } else {
                        0.0
                    };
                    let v = (lin.powf(1.0 / self.gamma.max(0.1)) * 255.0 + g)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    [
                        v,
                        (f64::from(v) * 0.97) as u8,
                        (f64::from(v) * 0.92) as u8,
                        255,
                    ]
                })
        });
        if self.block_8x8 {
            apply_block_8x8(&mut out);
        }
        Some(rotate_quarters(out, self.quarter_turns))
    }
}

pub(super) fn sample_path(path: &[(f64, P3)], t: f64) -> (P3, f64) {
    if path.is_empty() {
        return ([0.0, 0.0, 1.0], 0.0);
    }
    if path.len() == 1 || t <= path[0].0 {
        return (path[0].1, 0.0);
    }
    for w in path.windows(2) {
        if t <= w[1].0 && w[1].0 > w[0].0 {
            let d = sub(w[1].1, w[0].1);
            return (
                add(w[0].1, d, (t - w[0].0) / (w[1].0 - w[0].0)),
                dot(d, d).sqrt() / (w[1].0 - w[0].0),
            );
        }
    }
    (path.last().map_or([0.0; 3], |p| p.1), 0.0)
}

pub(super) fn hit_e(e: &Ellipsoid, from: P3, dir: P3) -> Option<(f64, P3)> {
    let div = |v: P3| [v[0] / e.radii[0], v[1] / e.radii[1], v[2] / e.radii[2]];
    let (o, d) = (div(sub(from, e.center)), div(dir));
    let (a, b, c) = (dot(d, d), 2.0 * dot(o, d), dot(o, o) - 1.0);
    let disc = b * b - 4.0 * a * c;
    let t = (disc >= 0.0 && a >= 1e-12)
        .then(|| (-b - disc.sqrt()) / (2.0 * a))
        .filter(|&t| t > 1e-6)?;
    let (h, r) = (sub(add(from, dir, t), e.center), e.radii);
    Some((
        t,
        unit([
            h[0] / (r[0] * r[0]),
            h[1] / (r[1] * r[1]),
            h[2] / (r[2] * r[2]),
        ]),
    ))
}

fn apply_block_8x8(out: &mut Rgba) {
    let (w, h) = (out.width, out.height);
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let (xs, ys, mut s, mut n) =
                (bx..(bx + 8).min(w), by..(by + 8).min(h), [0u32; 3], 0u32);
            for yy in ys.clone() {
                for xx in xs.clone() {
                    let p = out.get(xx, yy);
                    (0..3).for_each(|c| s[c] += u32::from(p[c]));
                    n += 1;
                }
            }
            let a = [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8];
            for yy in ys {
                for xx in xs.clone() {
                    let p = out.get(xx, yy);
                    let m = [
                        u8::midpoint(p[0], a[0]),
                        u8::midpoint(p[1], a[1]),
                        u8::midpoint(p[2], a[2]),
                        255,
                    ];
                    out.set(xx, yy, m);
                }
            }
        }
    }
}

fn rotate_quarters(img: Rgba, turns: u8) -> Rgba {
    let (w, h) = (img.width, img.height);
    match turns % 4 {
        1 => Rgba::from_fn(h, w, |x, y| img.get(y, h - 1 - x)),
        2 => Rgba::from_fn(w, h, |x, y| img.get(w - 1 - x, h - 1 - y)),
        3 => Rgba::from_fn(h, w, |x, y| img.get(w - 1 - y, x)),
        _ => img,
    }
}
