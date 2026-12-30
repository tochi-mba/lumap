//! What stands between the sun and the window: a branch whose leaves stir in the wind, and
//! now and then somebody or something passing by. All of it is only ever seen as a soft
//! shadow in the window's light.

#![allow(clippy::decimal_bitwise_operands)]
#![allow(clippy::verbose_bit_mask, clippy::decimal_literal_representation)]
use crate::room_fields::Field;
use crate::room_fx::light_kit::unit;
use crate::room_fx::wonder_kit::{between, hash01, noise};
use std::f32::consts::{PI, TAU};

/// Who passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Passer {
    /// Somebody walking by.
    Walker,
    /// A cat along the sill.
    Cat,
    /// Three birds.
    Birds,
    /// Somebody on a bicycle.
    Cyclist,
    /// A hot-air balloon, far off.
    Balloon,
}

/// The order they come in.
pub(super) const PASSERS: [Passer; 5] = [
    Passer::Cat,
    Passer::Walker,
    Passer::Birds,
    Passer::Balloon,
    Passer::Cyclist,
];

impl Passer {
    /// Seconds each takes from one side to the other.
    pub(super) fn takes(self) -> f32 {
        match self {
            Self::Walker => 7.0,
            Self::Cat => 9.0,
            Self::Birds => 4.5,
            Self::Cyclist => 4.0,
            Self::Balloon => 13.0,
        }
    }
}

/// The window's patch of light on the wall, in the cells of the shadow grid: its middle, how
/// wide and high it is, and how far it leans across for each cell down.
#[derive(Debug, Clone, Copy)]
pub(super) struct Patch {
    pub(super) centre: [f32; 2],
    pub(super) size: [f32; 2],
    pub(super) shear: f32,
}

/// A place in the window: across from its left side and down from its top, both in heights of
/// the window, so a circle is round.
type At = [f32; 2];

/// What lets the light through: 1 everywhere to begin with, 0 where something stands in it.
pub(super) struct Shade<'a> {
    pub(super) through: &'a mut Field,
    pub(super) patch: Patch,
}

impl Shade<'_> {
    /// How wide the window is, in its own heights.
    fn wide(&self) -> f32 {
        self.patch.size[0] / self.patch.size[1].max(1.0)
    }

    /// A rounded stroke from `a` to `b`, `ra` thick at one end and `rb` at the other, letting
    /// `less` of the light less through, its rim `soft`.
    fn stroke(&mut self, a: At, b: At, (ra, rb): (f32, f32), less: f32, soft: f32) {
        let Patch {
            centre,
            size,
            shear,
        } = self.patch;
        let high = size[1].max(1.0);
        let left = -0.5 * self.wide();
        // In cells round the middle of the window, unsheared.
        let place = |p: At| [(p[0] + left) * high, (p[1] - 0.5) * high];
        let (p, q) = (place(a), place(b));
        let (ra, rb, soft) = (ra * high, rb * high, (soft * high).max(1.25));
        let most = ra.max(rb) + soft;
        let (w, h) = (self.through.width as f32, self.through.height as f32);
        let y0 = (centre[1] + p[1].min(q[1]) - most).max(0.0) as u32;
        let y1 = (centre[1] + p[1].max(q[1]) + most + 1.0).clamp(0.0, h) as u32;
        let way = [q[0] - p[0], q[1] - p[1]];
        let len2 = (way[0] * way[0] + way[1] * way[1]).max(1e-6);
        for y in y0..y1 {
            let v = y as f32 + 0.5 - centre[1];
            let lean = centre[0] + shear * v;
            let x0 = (lean + p[0].min(q[0]) - most).max(0.0) as u32;
            let x1 = (lean + p[0].max(q[0]) + most + 1.0).clamp(0.0, w) as u32;
            for x in x0..x1 {
                let u = x as f32 + 0.5 - lean;
                let k = unit(((u - p[0]) * way[0] + (v - p[1]) * way[1]) / len2);
                let off = (u - p[0] - way[0] * k).hypot(v - p[1] - way[1] * k);
                let r = ra + (rb - ra) * k;
                let dark = less * unit((r - off) / soft + 0.5);
                if dark > 0.0 {
                    let i = (y * self.through.width + x) as usize;
                    let v = &mut self.through.data[i];
                    *v = v.min(1.0 - dark);
                }
            }
        }
    }

    /// A round shape.
    fn ball(&mut self, at: At, r: f32, less: f32, soft: f32) {
        self.stroke(at, at, (r, r), less, soft);
    }

    /// The branch in the window's upper right, its leaves stirring at `t` seconds.
    pub(super) fn branch(&mut self, t: f32, gust: f32, seed: u32) {
        let wide = self.wide();
        let wind = |k: f32| (noise(t * 0.5 + k, 3.0, seed) - 0.5) * (0.05 + 0.12 * gust);
        for b in 0..3u32 {
            let k = b as f32;
            // Each comes in from the side and droops, further out the more it moves.
            let from = [wide + 0.06, 0.02 + 0.13 * k];
            let long = 0.62 - 0.12 * k;
            let droop = 0.12 + 0.05 * k + wind(k * 3.0);
            let point = |s: f32| {
                [
                    from[0] - long * s,
                    from[1] + droop * s * s + wind(k * 3.0 + s) * s,
                ]
            };
            for j in 0..4u8 {
                let s = |j: u8| f32::from(j) / 4.0;
                let thick = 0.009 * (1.0 - 0.7 * s(j));
                self.stroke(point(s(j)), point(s(j + 1)), (thick, thick), 0.78, 0.032);
            }
            for leaf in 0..15u32 {
                let own = |m: u32| hash01(leaf + 20 * b, m, seed ^ 77);
                let s = (leaf as f32 + 0.6 + 0.5 * own(1)) / 15.6;
                let side = if leaf % 2 == 0 { 1.0 } else { -1.0 };
                let flutter = (t * (1.7 + 2.0 * own(2)) + own(3) * TAU).sin();
                let angle = PI + side * (0.75 + 0.4 * own(4)) + flutter * (0.12 + 0.35 * gust);
                let long = 0.055 + 0.035 * own(5);
                let at = point(s);
                let stem = [
                    at[0] + angle.cos() * long * 0.35,
                    at[1] - angle.sin() * long * 0.35,
                ];
                let tip = [
                    at[0] + angle.cos() * long * 1.3,
                    at[1] - angle.sin() * long * 1.3,
                ];
                let middle = between(stem, tip, 0.45);
                // Turning in the wind, a leaf is now broad, now narrow.
                let broad = 0.02 * (0.55 + 0.45 * flutter.abs());
                self.stroke(stem, middle, (0.004, broad), 0.70, 0.036);
                self.stroke(middle, tip, (broad, 0.002), 0.70, 0.036);
            }
        }
    }

    /// `who` passing, `k` (0 to 1) of the way across, to the right when `right`.
    pub(super) fn pass(&mut self, who: Passer, k: f32, right: bool) {
        let wide = self.wide();
        let reach = if who == Passer::Walker { 0.35 } else { 0.5 };
        let run = -reach + k * (wide + 2.0 * reach);
        let (x, way) = if right {
            (run, 1.0)
        } else {
            (wide - run, -1.0)
        };
        let t = k * who.takes();
        match who {
            Passer::Walker => self.walker(x, way, t),
            Passer::Cat => self.cat(x, way, t),
            Passer::Birds => {
                for (dx, dy, late) in [(0.0, 0.3, 0.0), (-0.3, 0.42, 0.9), (-0.42, 0.24, 2.0)] {
                    let y = dy + 0.03 * (t * 2.0 + late).sin();
                    self.bird([x + way * dx, y], way, t * 11.0 + late);
                }
            }
            Passer::Cyclist => self.cyclist(x, way, t),
            Passer::Balloon => {
                let y = 0.34 - 0.1 * k + 0.012 * (t * 1.1).sin();
                self.ball([x, y], 0.15, 0.8, 0.03);
                self.stroke([x, y + 0.08], [x, y + 0.2], (0.11, 0.035), 0.8, 0.03);
                self.stroke(
                    [x - 0.02, y + 0.27],
                    [x + 0.02, y + 0.27],
                    (0.03, 0.03),
                    0.9,
                    0.02,
                );
                for side in [-0.028, 0.028] {
                    let to = [x + side, y + 0.26];
                    self.stroke([x + side * 1.2, y + 0.2], to, (0.003, 0.003), 0.6, 0.015);
                }
            }
        }
    }

    /// Somebody seen from the waist up, a hat on, their arms swinging.
    fn walker(&mut self, x: f32, way: f32, t: f32) {
        let step = (t * 5.2).sin();
        let y = 0.36 + 0.014 * (t * 10.4).cos();
        let (less, soft) = (0.92, 0.03);
        self.ball([x, y], 0.085, less, soft);
        // The hat, tipped forward.
        self.stroke(
            [x - 0.13, y - 0.05],
            [x + 0.13, y - 0.06],
            (0.012, 0.012),
            less,
            soft,
        );
        self.stroke([x, y - 0.06], [x, y - 0.12], (0.08, 0.065), less, soft);
        self.stroke([x, y + 0.08], [x, y + 0.14], (0.035, 0.05), less, soft);
        self.stroke(
            [x, y + 0.24],
            [x - way * 0.01, 1.1],
            (0.125, 0.14),
            less,
            soft,
        );
        for side in [-1.0, 1.0] {
            let swing = side * step * 0.12;
            let elbow = [x + swing * 0.6 + side * 0.05, y + 0.42];
            let hand = [x + swing * 1.6 + way * 0.05, y + 0.6];
            self.stroke([x + side * 0.05, y + 0.2], elbow, (0.05, 0.04), less, soft);
            self.stroke(elbow, hand, (0.04, 0.028), less, soft);
        }
    }

    /// A cat walking along the sill, its tail up.
    fn cat(&mut self, x: f32, way: f32, t: f32) {
        let (less, soft) = (0.95, 0.018);
        let y = 0.8 + 0.006 * (t * 9.0).sin();
        let at = |dx: f32, dy: f32| [x + way * dx, y + dy];
        self.stroke(at(-0.13, 0.0), at(0.1, -0.008), (0.062, 0.056), less, soft);
        let nod = 0.008 * (t * 4.5).sin();
        self.stroke(
            at(0.12, -0.03),
            at(0.19, -0.075 + nod),
            (0.045, 0.05),
            less,
            soft,
        );
        self.ball(at(0.205, -0.085 + nod), 0.052, less, soft);
        self.stroke(
            at(0.23, -0.075 + nod),
            at(0.255, -0.07 + nod),
            (0.028, 0.018),
            less,
            soft,
        );
        for ear in [0.175, 0.222] {
            self.stroke(
                at(ear, -0.12 + nod),
                at(ear - 0.004, -0.17 + nod),
                (0.02, 0.001),
                less,
                soft,
            );
        }
        for (n, leg) in [-0.13f32, -0.095, 0.075, 0.11].into_iter().enumerate() {
            let phase = [0.0, PI, PI * 0.5, PI * 1.5][n];
            let swing = (t * 6.5 + phase).sin();
            let lift = (t * 6.5 + phase).cos().max(0.0) * 0.018;
            let knee = at(leg + swing * 0.02, 0.09);
            self.stroke(at(leg, 0.03), knee, (0.026, 0.017), less, soft);
            self.stroke(
                knee,
                at(leg + swing * 0.045, 0.16 - lift),
                (0.017, 0.013),
                less,
                soft,
            );
        }
        // The tail, curling as it goes.
        let mut from = at(-0.17, -0.03);
        for j in 1..=6u8 {
            let s = f32::from(j) / 6.0;
            let curl = 0.05 * (t * 2.2 - s * 3.0).sin() * s;
            let to = at(-0.19 - 0.05 * (s * PI).sin() + curl, -0.03 - 0.24 * s);
            self.stroke(from, to, (0.015, 0.014), less, soft);
            from = to;
        }
    }

    /// A bird, its wings where `beat` has them.
    fn bird(&mut self, at: At, way: f32, beat: f32) {
        let (less, soft) = (0.85, 0.018);
        let flap = beat.sin();
        self.stroke(
            [at[0] - way * 0.055, at[1] + 0.004],
            [at[0] + way * 0.045, at[1]],
            (0.008, 0.017),
            less,
            soft,
        );
        for (span, back) in [(1.0, 0.0), (0.82, 0.02)] {
            let elbow = [at[0] - way * back, at[1] - flap * 0.055 * span];
            let tip = [
                at[0] - way * (0.05 + back),
                at[1] - flap * 0.12 * span + 0.012,
            ];
            self.stroke(at, elbow, (0.02, 0.015), less, soft);
            self.stroke(elbow, tip, (0.015, 0.002), less, soft);
        }
    }

    /// Somebody riding past on a bicycle.
    fn cyclist(&mut self, x: f32, way: f32, t: f32) {
        let (less, soft) = (0.9, 0.016);
        let at = |dx: f32, dy: f32| [x + way * dx, dy];
        for wheel in [-0.17f32, 0.17] {
            for j in 0..18u8 {
                let a = |j: u8| f32::from(j) / 18.0 * TAU;
                let rim = |j: u8| at(wheel + 0.115 * a(j).cos(), 0.84 + 0.115 * a(j).sin());
                self.stroke(rim(j), rim(j + 1), (0.006, 0.006), less, soft);
            }
        }
        let (saddle, bars, crank) = (at(-0.08, 0.66), at(0.12, 0.64), at(-0.01, 0.85));
        for (a, b) in [
            (saddle, crank),
            (crank, bars),
            (saddle, bars),
            (crank, at(-0.17, 0.84)),
            (bars, at(0.17, 0.84)),
        ] {
            self.stroke(a, b, (0.007, 0.007), less, soft);
        }
        let (hip, shoulder) = (at(-0.075, 0.62), at(0.045, 0.42));
        self.stroke(hip, shoulder, (0.045, 0.05), less, soft);
        self.ball(at(0.085, 0.32), 0.05, less, soft);
        self.stroke(shoulder, bars, (0.024, 0.016), less, soft);
        for turn in [0.0, PI] {
            let a = t * 8.0 + turn;
            let foot = at(-0.01 + 0.045 * a.cos(), 0.85 + 0.045 * a.sin());
            let knee = at(0.05 + 0.02 * a.cos(), 0.73 + 0.028 * a.sin());
            self.stroke(hip, knee, (0.034, 0.026), less, soft);
            self.stroke(knee, foot, (0.026, 0.016), less, soft);
        }
    }
}
