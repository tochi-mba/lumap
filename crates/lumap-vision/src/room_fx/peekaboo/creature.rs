//! What hides in the room: five kinds of creature, each with its own size and colour, drawn
//! only as far as it has come out from behind its edge, with paws curled over it.

use super::Place;
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fx::light_kit::{tinted, unit};
use crate::room_fx::wonder_kit::{hash01, mix, v2};
use std::f32::consts::PI;

/// The kinds there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Round and shaggy, two eyes.
    Shaggy,
    /// One great eye, with lashes.
    Cyclops,
    /// Pointed ears and slit pupils.
    Cat,
    /// Two stalks with a light at the end of each.
    Snail,
    /// Three eyes and horns.
    Imp,
}

const KINDS: [Kind; 5] = [
    Kind::Shaggy,
    Kind::Cat,
    Kind::Cyclops,
    Kind::Snail,
    Kind::Imp,
];
/// Their colours: lilac, amber, sea green, rose, sky blue and lime.
const COATS: [[f32; 3]; 6] = [
    [0.66, 0.36, 1.0],
    [1.0, 0.56, 0.12],
    [0.1, 0.95, 0.68],
    [1.0, 0.3, 0.55],
    [0.2, 0.62, 1.0],
    [0.68, 1.0, 0.2],
];

/// One of them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Creature {
    kind: Kind,
    /// Its size, 1 for the smallest.
    pub(super) size: f32,
    coat: [f32; 3],
    /// What tells it apart from others of its kind.
    seed: u32,
}

/// What it is doing in a frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pose {
    /// How far it is out, 0 hidden to 1.
    pub(super) up: f32,
    /// How far its lids are closed, 0 to 1.
    pub(super) shut: f32,
    /// The place it looks at.
    pub(super) look: [f32; 2],
    /// How far a beat has it down, 0 to 1.
    pub(super) bob: f32,
}

/// An eye: where on the head (in heads) and how large.
type Eye = ([f32; 2], f32);

impl Creature {
    /// The one that lives at hiding place `n`.
    pub(super) fn new(n: usize, seed: u32) -> Self {
        let n = n as u32;
        let first = (seed % 5) as usize;
        Self {
            kind: KINDS[(n as usize + first) % KINDS.len()],
            size: 1.0 + 0.75 * hash01(n, 61, seed),
            coat: COATS[(n as usize * 5 + first) % COATS.len()],
            seed: seed ^ n,
        }
    }

    fn eyes(&self) -> &'static [Eye] {
        match self.kind {
            Kind::Shaggy => &[([-0.62, 0.2], 0.56), ([0.62, 0.2], 0.56)],
            Kind::Cyclops => &[([0.0, 0.15], 0.86)],
            Kind::Cat => &[([-0.66, 0.05], 0.5), ([0.66, 0.05], 0.5)],
            Kind::Snail => &[([-0.5, 0.1], 0.44), ([0.5, 0.1], 0.44)],
            Kind::Imp => &[
                ([-0.78, -0.05], 0.38),
                ([0.0, 0.38], 0.46),
                ([0.78, -0.05], 0.38),
            ],
        }
    }

    /// Draws it at `place`, `r` pixels to a head's half height, `a0` bright.
    pub(super) fn draw(
        &self,
        out: &mut Rgba,
        place: &Place,
        r: f32,
        pose: Pose,
        (rgb, a0): ([f32; 3], f32),
    ) {
        if pose.up <= 0.01 {
            return;
        }
        let r = r * self.size;
        let o = place.out;
        let side = [-o[1], o[0]];
        // The middle of its head, along the way out: from right behind the edge to nearly all
        // of it over.
        let rise = -1.5 + pose.up * (2.15 - 0.45 * pose.bob);
        let coat = tinted(self.coat, rgb, 0.6);
        let head = [place.at[0] + o[0] * rise * r, place.at[1] + o[1] * rise * r];
        let to = [pose.look[0] - head[0], pose.look[1] - head[1]];
        let len = to[0].hypot(to[1]).max(1e-3);
        // Where it looks, across and along its head, further the further off it is.
        let far = unit(len / (r * 3.0));
        let gaze = [
            (to[0] * side[0] + to[1] * side[1]) / len * far,
            (to[0] * o[0] + to[1] * o[1]) / len * far,
        ];
        let pixel = 1.0 / r;
        light::radial(out, v2(head), f64::from(r) * 3.0, |_, off| {
            let off = [off.x as f32, off.y as f32];
            let u = (off[0] * side[0] + off[1] * side[1]) / r;
            let v = (off[0] * o[0] + off[1] * o[1]) / r;
            // Only what is out from behind the edge shows.
            let over = unit((v + rise) / pixel + 0.5);
            if over <= 0.0 {
                return [0.0; 4];
            }
            let [red, green, blue, a] = self.shade([u, v], gaze, pose.shut, pixel, coat);
            let k = a0 * over;
            [red * k, green * k, blue * k, a * k]
        });
        if pose.up > 0.35 {
            self.paws(out, place, r, unit((pose.up - 0.35) * 3.0), (coat, a0));
        }
    }

    /// The light at `(u, v)` of its head, in heads, `v` toward the way out.
    fn shade(
        &self,
        [u, v]: [f32; 2],
        gaze: [f32; 2],
        shut: f32,
        pixel: f32,
        coat: [f32; 3],
    ) -> light::Light {
        for &([eu, ev], er) in self.eyes() {
            let (x, y) = ((u - eu) / er, (v - ev) / er);
            let d = x.hypot(y);
            if d < 1.0 + pixel / er {
                return self.eye([x, y], gaze, shut, pixel / er, coat);
            }
            if self.kind == Kind::Cyclops && d < 1.42 && y > 0.35 {
                // Its lashes, fanned out over the lid.
                let fan = (x.atan2(y) * 7.0).cos();
                if fan > 0.72 {
                    return light::tint(coat, 0.95, 0.35);
                }
            }
        }
        let angle = u.atan2(v);
        let mut edge = 1.0;
        if self.kind == Kind::Shaggy {
            edge += 0.07 * (angle * 23.0).sin() + 0.04 * (angle * 41.0 + 1.0).sin();
        }
        let d = (u / 1.5).hypot(v / 1.12) / edge;
        let mut a = 0.0f32;
        if d < 1.0 {
            // A dim body, brighter to its rim.
            a = 0.2 + 0.75 * (-((1.0 - d) / 0.13).powi(2)).exp();
        }
        a = a.max(self.crown(u, v, pixel));
        light::tint(coat, a, 0.25 * unit(a - 0.6))
    }

    /// Its ears, stalks or horns at `(u, v)`.
    fn crown(&self, u: f32, v: f32, pixel: f32) -> f32 {
        let x = u.abs();
        match self.kind {
            Kind::Cat => {
                // A triangle each side, with a dark inside.
                let k = (v - 0.55) / 1.05;
                let half = 0.42 * (1.0 - k);
                let off = (x - 0.85 - 0.12 * k).abs();
                if !(0.0..1.0).contains(&k) || off > half {
                    0.0
                } else if off < half * 0.5 && k < 0.6 {
                    0.35
                } else {
                    0.95
                }
            }
            Kind::Snail => {
                let bend = 0.35 + 0.28 * (v - 0.8);
                let stalk = if (0.8..1.75).contains(&v) {
                    unit(1.0 - (x - bend).abs() / (0.05 + pixel))
                } else {
                    0.0
                };
                let bulb = (x - 0.62).hypot(v - 1.8);
                stalk.max(unit((0.2 - bulb) / pixel.max(0.05) + 0.5))
            }
            Kind::Imp => {
                let k = (v - 0.75) / 0.8;
                let middle = 0.75 + 0.35 * k * k;
                if (0.0..1.0).contains(&k) {
                    unit((0.19 * (1.0 - k) - (x - middle).abs()) / pixel.max(0.03) + 0.5)
                } else {
                    0.0
                }
            }
            Kind::Shaggy | Kind::Cyclops => 0.0,
        }
    }

    /// The light at `(x, y)` of an eye of radius 1.
    fn eye(
        &self,
        [x, y]: [f32; 2],
        gaze: [f32; 2],
        shut: f32,
        pixel: f32,
        coat: [f32; 3],
    ) -> light::Light {
        let d = x.hypot(y);
        // The lids: the upper comes down most of the way, the lower up a little. A lid is
        // drawn with a bright line along its edge.
        let resting = if self.kind == Kind::Cat { 0.2 } else { 0.1 };
        let shut = resting + (1.0 - resting) * shut;
        let (top, bottom) = (1.0 - 1.45 * shut, -1.0 + 0.55 * shut);
        let curve = 0.25 * (1.0 - x * x);
        let (upper, lower) = (y - (top + curve * shut), (bottom - curve * shut) - y);
        let lid = upper.max(lower);
        if lid > 0.0 {
            let line = unit(1.0 - lid / (0.12 + pixel));
            return light::tint(coat, 0.35 + 0.6 * line, 0.3 * line);
        }
        let (px, py) = (x - gaze[0] * 0.42, y - gaze[1] * 0.42);
        // A light in it.
        if (px + 0.2).hypot(py - 0.22) < 0.15 {
            return [1.0; 4];
        }
        let narrow = if self.kind == Kind::Cat { 2.4 } else { 1.0 };
        let pupil = (px * narrow).hypot(py * if narrow > 1.0 { 0.75 } else { 1.0 });
        if pupil < 0.34 {
            return [0.0; 4];
        }
        let iris = px.hypot(py);
        if iris < 0.6 {
            // Its coat's colour turned round, brighter at the rim.
            let own = mix([coat[1], coat[2], coat[0]], [1.0, 0.95, 0.4], 0.25);
            return light::tint(own, 0.7 + 0.3 * iris / 0.6, 0.1);
        }
        let rim = unit((1.0 - d) / pixel.max(0.02) + 0.5);
        light::tint([1.0, 1.0, 0.96], rim, 0.6)
    }

    /// Two paws over the edge, three fingers each, `held` of the way over it.
    fn paws(&self, out: &mut Rgba, place: &Place, r: f32, held: f32, (coat, a0): ([f32; 3], f32)) {
        let o = place.out;
        let side = [-o[1], o[0]];
        let point = |u: f32, v: f32| {
            [
                place.at[0] + (side[0] * u + o[0] * v) * r,
                place.at[1] + (side[1] * u + o[1] * v) * r,
            ]
        };
        let thick = f64::from(r * 0.15);
        for paw in [-1.0f32, 1.0] {
            for f in 0..3u8 {
                let across = f32::from(f) - 1.0;
                let u = paw * 1.95 + across * 0.36;
                // The middle finger is the longest, and each drums a little of its own.
                let own = hash01(u32::from(f), 3, self.seed);
                let long = (0.5 + 0.1 * (across * PI * 0.5).cos() + 0.06 * own) * held;
                let (from, to) = (point(u, 0.2), point(u, 0.2 - long));
                light::segment(out, v2(from), v2(to), thick + 1.5, true, |d, _| {
                    let inside = light::disc(d, thick);
                    let rim = light::glow(d - thick * 0.75, thick * 0.4) * inside;
                    light::tint(coat, a0 * inside * (0.6 + 0.4 * rim), 0.35 * rim)
                });
            }
        }
    }
}
