//! The flowers of light: a breathing seed, a stem that climbs and leafs, and one of three
//! blooms at its end: a lotus seen from the side, lanterns that hang from an arched stem, or a
//! star of threads with a spark at the end of each.

use super::garden::Seed;
use super::paint::tone;
use crate::image::Rgba;
use crate::paint::light::{self, Light};
use lumap_core::geom::Vec2;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The green of a stem and its leaves.
const LEAF: [f32; 3] = [0.22, 1.0, 0.55];
/// The heart of a lotus.
const HEART: [f32; 3] = [1.0, 0.85, 0.45];
/// The joints of a stem.
const JOINTS: usize = 14;

/// A place in the frame, in pixels.
type At = [f32; 2];

fn v2(p: At) -> Vec2 {
    Vec2::new(f64::from(p[0]), f64::from(p[1]))
}

/// A bell of light: 1 at the middle, a third at `wide`.
fn bell(far: f32, wide: f32) -> f32 {
    let k = far / wide.max(1e-3);
    (-k * k).exp()
}

/// `v` from `from` to `to` as a soft step, 0 to 1.
pub(super) fn soft(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What every part of one flower is drawn with.
struct Brush<'a> {
    out: &'a mut Rgba,
    /// How many pixels a unit is, how bright the flower is, and its colour.
    unit: f32,
    alpha: f32,
    rgb: [f32; 3],
    /// The clock, and a number of the flower's own that keeps two from moving alike.
    t: f32,
    own: f32,
    /// How far the bloom has opened, 0 to 1, and how much bigger it is than at rest.
    open: f32,
    big: f32,
}

impl Brush<'_> {
    /// A line `wide` units thick at its bell's third.
    fn line(&mut self, a: At, b: At, wide: f32, rgb: [f32; 3], light: f32, white: f32) {
        let (wide, alpha) = ((wide * self.unit).max(0.45), self.alpha * light);
        light::segment(
            self.out,
            v2(a),
            v2(b),
            f64::from(wide * 2.4),
            true,
            |d, _| light::tint(rgb, alpha * bell(d as f32, wide), white),
        );
    }

    /// A round glow `wide` units across to its third, whiter in the middle.
    fn spot(&mut self, at: At, wide: f32, rgb: [f32; 3], light: f32, white: f32) {
        let (wide, alpha) = ((wide * self.unit).max(0.5), self.alpha * light);
        light::radial_add(self.out, v2(at), f64::from(wide * 2.4), |d, _| {
            let k = bell(d as f32, wide);
            light::tint(rgb, alpha * k, white * k)
        });
    }

    /// A leaf or a petal from `a` to its tip `b`, `wide` units to each side: a lit rim, a vein
    /// and a paler inside.
    fn petal(&mut self, a: At, b: At, wide: f32, rgb: [f32; 3], light: f32, white: f32) {
        let (wide, alpha) = (wide * self.unit, self.alpha * light);
        if (b[0] - a[0]).hypot(b[1] - a[1]) < 1.0 {
            return;
        }
        light::segment(
            self.out,
            v2(a),
            v2(b),
            f64::from(wide + 2.0),
            true,
            |d, u| {
                let (d, u) = (d as f32, u as f32);
                let half = wide * (PI * u.powf(0.75)).sin().max(0.0);
                let inside = (half - d + 0.6).clamp(0.0, 1.0);
                let rim = if half > 1.0 { bell(d - half, 1.0) } else { 0.0 };
                let vein = 0.5 * bell(d, 0.8);
                let lit = inside * (0.35 + 0.35 * u + vein) + 0.8 * rim;
                light::tint(rgb, alpha * lit, white + 0.4 * rim)
            },
        );
    }

    /// A lantern hanging `r` pixels round at `at`.
    fn lantern(&mut self, at: At, r: f32) {
        let (rgb, alpha) = (self.rgb, self.alpha);
        light::radial_add(self.out, v2(at), f64::from(r * 2.6), |d, off| -> Light {
            let (x, y) = (off.x as f32, off.y as f32);
            let flame = bell(x.hypot(y - r * 0.2), r * 0.55);
            let shell = (r - (x * 1.15).hypot(y * 0.9) + 0.7).clamp(0.0, 1.0);
            let lit = 0.75 * shell * (0.45 + 0.55 * flame) + 0.3 * bell(d as f32, r * 1.4);
            light::tint(rgb, alpha * lit, 0.75 * flame)
        });
    }

    /// A lotus: three rings of petals fanned round a golden heart.
    fn lotus(&mut self, h: At) {
        for (ring, (petals, long, wide, light)) in [
            (7, 23.0, 5.6, 0.36),
            (6, 18.0, 5.2, 0.5),
            (4, 12.0, 4.4, 0.7),
        ]
        .into_iter()
        .enumerate()
        {
            let r = ring as f32;
            let middle = (petals as f32 - 1.0) / 2.0;
            for i in 0..petals {
                let f = (i as f32 - middle) / middle;
                let sway = 0.03 * (self.t + r).sin();
                let turn = -FRAC_PI_2 + f * 1.45 * self.open * (1.0 - r * 0.13) + sway;
                let reach = long * self.unit * self.open * self.big * (1.0 - 0.12 * f.abs());
                let tip = [h[0] + reach * turn.cos(), h[1] + reach * turn.sin()];
                let white = 0.15 + 0.25 * r;
                self.petal(h, tip, wide * self.open, self.rgb, light, white);
            }
        }
        self.spot(h, 8.0, HEART, 0.25 * self.open, 0.0);
        self.spot(h, 2.6, HEART, 0.9 * self.open, 0.5);
    }

    /// Lanterns on an arched stem that leans to `side`.
    fn lanterns(&mut self, h: At, side: f32) {
        let (u, o) = (self.unit, self.open);
        let tip = [h[0] + side * 24.0 * u * o, h[1] + 3.0 * u];
        let mid = [h[0] + side * 13.0 * u * o, h[1] - 9.0 * u * o];
        let arch = |s: f32| -> At {
            std::array::from_fn(|k| {
                (1.0 - s).powi(2) * h[k] + 2.0 * s * (1.0 - s) * mid[k] + s * s * tip[k]
            })
        };
        for i in 0..8 {
            let (a, b) = (arch(i as f32 / 8.0), arch((i + 1) as f32 / 8.0));
            self.line(a, b, 0.8, LEAF, 0.7, 0.3);
        }
        for (m, s) in [0.375, 0.625, 1.0].into_iter().enumerate() {
            let m = m as f32;
            let a = arch(s);
            let swing = (self.t * 1.5 + m * 1.3 + self.own).sin() * 1.6 * u;
            let b = [a[0] + swing, a[1] + (9.0 + 4.0 * m) * u * o];
            self.line(a, b, 0.5, LEAF, 0.4, 0.3);
            let r = (5.6 - 0.5 * m) * u * o * self.big;
            self.lantern([b[0], b[1] + r], r);
        }
    }

    /// A star of threads.
    fn star(&mut self, h: At) {
        const THREADS: usize = 19;
        for i in 0..THREADS {
            let turn = i as f32 / THREADS as f32 * TAU + 0.1 * (self.t * 0.5).sin();
            let long = (20.0 + 4.0 * ((i * 7) % 3) as f32) * self.unit * self.open * self.big;
            let at = |far: f32| [h[0] + far * turn.cos(), h[1] + far * turn.sin()];
            let near = 3.0 * self.unit;
            self.line(
                at(near),
                at(near + (long - near) * 0.5),
                0.5,
                self.rgb,
                0.28,
                0.2,
            );
            self.line(
                at(near + (long - near) * 0.5),
                at(long),
                0.6,
                self.rgb,
                0.5,
                0.2,
            );
            self.spot(at(long), 1.3, self.rgb, 0.9, 0.65);
        }
        self.spot(h, 8.0, self.rgb, 0.2 * self.open, 0.0);
        self.spot(h, 3.0, self.rgb, 0.9 * self.open, 0.5);
    }
}

/// Draws `seed`, `t` seconds on the clock and `since` seconds after the last big moment.
pub(super) fn draw(out: &mut Rgba, seed: &Seed, unit: f32, alpha: f32, t: f32, since: f32) {
    let g = seed.grown;
    let own = seed.at[0] * 0.13;
    let mut b = Brush {
        out,
        unit,
        alpha: alpha * seed.there,
        rgb: tone(seed.tone),
        t,
        own,
        open: soft(0.55, 1.0, g),
        big: (1.0 + 0.25 * (-since / 1.2).exp()) * (1.0 + 0.05 * (t * 2.1 + own).sin()),
    };
    let foot = [seed.at[0] * unit, seed.at[1] * unit];
    // The seed breathes, so there is somewhere to lead the water to.
    let breath = 0.5 + 0.5 * (t * 1.7 + own).sin();
    let bud = [foot[0], foot[1] - 3.0 * unit];
    b.spot(bud, 5.0, b.rgb, (0.10 + 0.10 * breath) * (1.0 - g), 0.0);
    b.spot(bud, 2.0, b.rgb, (0.35 + 0.4 * breath) * (1.0 - g), 0.35);
    if g <= 0.01 {
        return;
    }
    let grow = 1.0 - (1.0 - (g / 0.7).min(1.0)).powi(2);
    let side = if seed.tone.is_multiple_of(2) {
        -1.0
    } else {
        1.0
    };
    let tall = (46.0 + 5.0 * seed.kind as f32) * grow;
    let stem = |i: usize| -> At {
        let s = i as f32 / JOINTS as f32;
        let sway = (t * 1.1 + own + s * 1.8).sin() * 2.2 * s;
        [
            foot[0] + (side * 9.0 * (s * 2.4).sin() * grow + sway) * unit,
            foot[1] - tall * s * unit,
        ]
    };
    for i in 0..JOINTS {
        let s = i as f32 / JOINTS as f32;
        b.line(
            stem(i),
            stem(i + 1),
            1.5 - 0.7 * s,
            LEAF,
            0.75,
            0.15 + 0.25 * s,
        );
    }
    for (m, (joint, s)) in [(3, 0.18), (5, 0.34), (7, 0.5), (9, 0.66)]
        .into_iter()
        .enumerate()
    {
        let out = ((grow - s - 0.1) * 4.0).clamp(0.0, 1.0) * (1.0 - 0.5 * s);
        let way = if m.is_multiple_of(2) { -1.0 } else { 1.0 };
        let turn = -0.5 + 0.12 * (t * 1.3 + m as f32 + own).sin();
        let (p, long) = (stem(joint), 17.0 * unit * out);
        let tip = [p[0] + way * long * turn.cos(), p[1] + long * turn.sin()];
        if out > 0.0 {
            b.petal(p, tip, 4.2 * out, LEAF, 0.55, 0.1);
        }
    }
    let head = stem(JOINTS);
    if b.open <= 0.0 {
        b.spot(head, 2.4, b.rgb, 0.8, 0.4);
        return;
    }
    match seed.kind {
        0 => b.lotus(head),
        1 => b.lanterns(head, side),
        _ => b.star(head),
    }
}
