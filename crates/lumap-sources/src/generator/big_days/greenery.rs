//! What a mantel is dressed with at Christmas: a garland of fir in swags along its shelf, a
//! wreath over it where there is wall enough, and the small warm lights wound through both.

use super::sheet::{chance, edge, lay, swing, times, At, Rgb, Sheet};
use std::f32::consts::{PI, TAU};

/// The colour of its lights, and of its berries and ribbon.
const LIGHT: Rgb = [1.0, 0.66, 0.26];
const RED: Rgb = [0.85, 0.07, 0.06];

/// The garland and the wreath of one mantel.
#[derive(Debug, Clone, Default)]
pub(super) struct Greenery {
    /// Where its lights are.
    lights: Vec<At>,
}

/// Fir twigs along a path: `at` says where it is at a share of its length `long`, and which
/// way it runs there.
fn twigs(on: &mut Sheet<Rgb>, long: f32, thick: f32, at: impl Fn(f32) -> (At, f32)) {
    let count = (long / 0.0045) as usize;
    for i in 0..count {
        let share = (i as f32 + chance(i, 1, 31)) / count as f32;
        let (from, way) = at(share);
        let off = (chance(i, 2, 31) - 0.5) * thick;
        let from = (from.0 - way.sin() * off, from.1 + way.cos() * off);
        let lean =
            way + 0.5 + 1.1 * chance(i, 3, 31) * if i.is_multiple_of(2) { 1.0 } else { -1.9 };
        let size = 0.026 + 0.022 * chance(i, 4, 31);
        let light = 0.35 + 0.65 * chance(i, 5, 31);
        let to = (from.0 + lean.cos() * size, from.1 + lean.sin() * size);
        let green = times([0.24, 0.52, 0.27], light);
        on.stroke(from, to, (0.0026, 0.0008), green, 0.95);
    }
}

/// A red berry.
fn berry(on: &mut Sheet<Rgb>, at: At, r: f32) {
    let px = on.px();
    on.near(at, r * 1.2, |p, x, y| {
        let (u, v) = ((x - at.0) / r, (y - at.1) / r);
        let share = edge((1.0 - u.hypot(v)) * r, px);
        let lit = 0.45 + 0.75 * (1.0 - (u + 0.35).hypot(v + 0.4)).max(0.0);
        lay(p, times(RED, lit), share);
    });
}

/// A ribbon tied in a bow at `at`, `size` across each loop.
fn bow(on: &mut Sheet<Rgb>, at: At, size: f32) {
    for side in [-1.0_f32, 1.0] {
        let tail = (at.0 + side * size * 0.55, at.1 + size * 1.5);
        let ends = (size * 0.10, size * 0.16);
        on.stroke(at, tail, ends, times(RED, 0.62), 1.0);
        let looped = |a: f32| {
            (
                at.0 + side * size * a.sin(),
                at.1 - size * 0.55 * (a * 2.0).sin() * if a < PI * 0.5 { 1.0 } else { 0.6 },
            )
        };
        for i in 0..14_u8 {
            let a = f32::from(i) / 14.0 * PI;
            let light = 0.70 + 0.35 * (a * 2.0).cos();
            let r = size * 0.13;
            on.stroke(
                looped(a),
                looped(a + PI / 14.0),
                (r, r),
                times(RED, light),
                1.0,
            );
        }
    }
    on.disc(at, size * 0.17, on.px(), times(RED, 0.95), 1.0);
}

impl Greenery {
    /// Hangs a garland from `from` to `to` (across) along a shelf at `shelf`, on what the wall
    /// reflects, and a wreath over its middle where `above` short sides of wall are free.
    pub(super) fn hung(on: &mut Sheet<Rgb>, from: f32, to: f32, shelf: f32, above: f32) -> Self {
        let mut lights = Vec::new();
        let wide = to - from;
        let swags = (wide / 0.42).round().max(1.0);
        let path = |share: f32| {
            let along = share * swags;
            let in_swag = along - along.floor();
            let deep = 0.055;
            let at = (
                from + wide * share,
                shelf + 0.010 + deep * 4.0 * in_swag * (1.0 - in_swag),
            );
            let slope = deep * 4.0 * (1.0 - 2.0 * in_swag) * swags / wide;
            (at, slope.atan())
        };
        twigs(on, wide * 1.7, 0.034, path);
        let count = (wide / 0.045) as usize;
        for i in 0..count {
            let share = (i as f32 + 0.5) / count as f32;
            let (at, _) = path(share);
            let off = (chance(i, 6, 31) - 0.5) * 0.030;
            if i % 3 == 1 {
                berry(on, (at.0, at.1 - off), 0.0085);
            }
            lights.push((at.0 + 0.012, at.1 + off));
        }
        for i in 0..=swags as usize {
            let x = from + wide * i as f32 / swags;
            bow(on, (x.clamp(from + 0.05, to - 0.05), shelf + 0.012), 0.036);
        }
        if above > 0.55 {
            let middle = ((from + to) * 0.5, shelf - above * 0.52);
            let r = (above * 0.30).min(0.23);
            let round = |share: f32| {
                let a = share * TAU;
                let at = (middle.0 + r * a.cos(), middle.1 + r * a.sin());
                (at, a + PI * 0.5)
            };
            twigs(on, TAU * r * 2.6, r * 0.30, round);
            for i in 0..18_usize {
                let (at, way) = round((i as f32 + 0.3) / 18.0);
                let off = (chance(i, 7, 31) - 0.5) * r * 0.24;
                let at = (at.0 - way.sin() * off, at.1 + way.cos() * off);
                if i.is_multiple_of(3) {
                    berry(on, (at.0 + 0.014, at.1), 0.0085);
                }
                lights.push(at);
            }
            bow(on, (middle.0, middle.1 + r * 1.02), r * 0.36);
        }
        Self { lights }
    }

    /// Lights its lights: `glow` gets what they throw round them and `air` the lights
    /// themselves. They shimmer slowly, and with the beat.
    pub(super) fn light(&self, glow: &mut Sheet<Rgb>, air: &mut Sheet<Rgb>, t: f64, beat: f32) {
        for (i, at) in self.lights.iter().enumerate() {
            let rate = 0.8 + 1.1 * f64::from(chance(i, 8, 31));
            let v = 0.72 + 0.28 * swing(t, rate, i as f32 * 2.4) + 0.4 * beat;
            glow.light(*at, 0.085, times(LIGHT, 0.75 * v));
            air.light(*at, 0.017, times(LIGHT, 0.45 * v));
            air.light(*at, 0.0068, LIGHT.map(|c| v * (0.45 + 0.8 * c)));
        }
    }
}
