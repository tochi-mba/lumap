//! What Snow that settles, Cascade and pool, Room wave tank and Bioluminescent overgrowth share
//! besides the room effects' kit: smooth noise that is cheap to read, colours that go with the
//! tint, the frame on which a lamp's trigger is pulled, and dots smaller than a pixel.
//!
//! Colours are made from the tint and keep its saturation, so a show saved with a white tint
//! stays white.

use super::{Lamp, Lamps, MAX_LAMPS};
use crate::image::Rgba;
use crate::paint::light::{self, Light};
use crate::physics::rng::Rng;
use lumap_core::geom::Vec2;

/// The side of a [`Grain`], a power of two: it repeats after that many.
const SIDE: usize = 256;

/// Smooth noise from 0 to 1 over a plane, the same for the same seed.
#[derive(Debug, Clone)]
pub(super) struct Grain {
    cells: Vec<f32>,
}

impl Grain {
    pub(super) fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            cells: (0..SIDE * SIDE).map(|_| rng.unit() as f32).collect(),
        }
    }

    /// One line of the noise, to be read along with [`along`]. Lines beside each other have
    /// nothing in common.
    #[inline]
    pub(super) fn line(&self, k: i64) -> &[f32] {
        let from = (k & (SIDE as i64 - 1)) as usize * SIDE;
        &self.cells[from..from + SIDE]
    }

    /// The noise at `(x, y)`, smooth both ways.
    pub(super) fn at(&self, x: f32, y: f32) -> f32 {
        let k = x.floor();
        let t = x - k;
        let t = t * t * (3.0 - 2.0 * t);
        let (a, b) = (self.line(k as i64), self.line(k as i64 + 1));
        along(a, y) * (1.0 - t) + along(b, y) * t
    }

    /// The bare number of cell `(x, y)`.
    #[inline]
    pub(super) fn raw(&self, x: i64, y: i64) -> f32 {
        self.line(x)[(y & (SIDE as i64 - 1)) as usize]
    }
}

/// `line` read at `v`, smooth between its numbers.
#[inline]
pub(super) fn along(line: &[f32], v: f32) -> f32 {
    let k = v.floor();
    let t = v - k;
    let t = t * t * (3.0 - 2.0 * t);
    let i = k as i64 as usize & (SIDE - 1);
    line[i] * (1.0 - t) + line[(i + 1) & (SIDE - 1)] * t
}

/// `a` toward `b` by `t`.
#[inline]
pub(super) fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// `rgb` with its hue moved on by `turns`, as saturated and as bright as it was.
pub(super) fn turned(rgb: [f32; 3], turns: f64) -> [f32; 3] {
    let [r, g, b] = rgb;
    let top = r.max(g).max(b);
    let span = top - r.min(g).min(b);
    if span <= 1e-4 {
        return rgb;
    }
    let sixth = if top <= r {
        (g - b) / span
    } else if top <= g {
        2.0 + (b - r) / span
    } else {
        4.0 + (r - g) / span
    };
    light::hsv(f64::from(sixth) / 6.0 + turns, span / top, top)
}

/// `rgb` in its shade: deeper and more itself; white stays white.
pub(super) fn shade(rgb: [f32; 3]) -> [f32; 3] {
    rgb.map(|c| c.max(0.0).powi(4))
}

/// The colour a lamp gives: its light bar's at full brightness, white when that is dark.
pub(super) fn lamp_tone(lamp: &Lamp) -> [f32; 3] {
    let top = lamp.rgb.iter().copied().fold(0.0, f32::max);
    if top > 0.04 {
        lamp.rgb.map(|c| (c / top).clamp(0.06, 1.0))
    } else {
        [1.0; 3]
    }
}

/// `p` as the drawing calls take it.
#[inline]
pub(super) fn vec(p: [f32; 2]) -> Vec2 {
    Vec2::new(f64::from(p[0]), f64::from(p[1]))
}

/// Adds a dot about a pixel wide at `p`, shared between the four pixels it lies on, so one that
/// drifts slowly glides and does not hop.
pub(super) fn dot(out: &mut Rgba, p: [f32; 2], lit: Light) {
    let (fx, fy) = (p[0] - 0.5, p[1] - 0.5);
    if !fx.is_finite() || !fy.is_finite() {
        return;
    }
    let (x, y) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x, fy - y);
    for (dx, dy, k) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        light::add(out, x as i64 + dx, y as i64 + dy, lit.map(|v| v * k));
    }
}

/// Sees each lamp's trigger being pulled.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pulls {
    held: [bool; MAX_LAMPS],
}

impl Pulls {
    /// Which of `lamps`, in their order, were pulled since the last frame: once for a pull,
    /// however long it is held.
    pub(super) fn step(&mut self, lamps: &Lamps) -> [bool; MAX_LAMPS] {
        let mut now = [false; MAX_LAMPS];
        let mut pulled = [false; MAX_LAMPS];
        for (i, lamp) in lamps.iter().enumerate() {
            let n = usize::from(lamp.number) % MAX_LAMPS;
            // Let go of only well below where it fires, so a trembling finger fires once.
            now[n] = lamp.trigger > if self.held[n] { 0.3 } else { 0.5 };
            pulled[i] = now[n] && !self.held[n];
        }
        self.held = now;
        pulled
    }
}

/// The bit that names `lamp` to what makes the controllers rumble.
pub(super) fn bit(lamp: &Lamp) -> u32 {
    1 << (lamp.number % 32)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_repeats_for_a_seed_and_is_smooth() {
        let (a, b) = (Grain::new(3), Grain::new(3));
        let mut last = a.at(-4.0, 2.5);
        for i in 0..2000 {
            let x = -4.0 + i as f32 * 0.02;
            let v = a.at(x, 2.5);
            assert_eq!(v, b.at(x, 2.5));
            assert!((0.0..=1.0).contains(&v));
            assert!((v - last).abs() < 0.05, "a jump at {x}");
            last = v;
        }
        assert_eq!(a.at(0.0, 0.0), a.raw(0, 0));
        assert_eq!(a.raw(-1, 5), a.raw(255, 5), "it repeats");
    }

    #[test]
    fn colours_that_go_with_the_tint_leave_white_white() {
        assert_eq!(turned([1.0; 3], 0.4), [1.0; 3]);
        assert_eq!(shade([1.0; 3]), [1.0; 3]);
        let green = turned([1.0, 0.0, 0.0], 1.0 / 3.0);
        assert!(green[1] > 0.99 && green[0] < 0.01, "{green:?}");
        let back = turned(turned([0.2, 0.65, 1.0], 0.3), -0.3);
        assert!((back[0] - 0.2).abs() < 1e-3 && (back[1] - 0.65).abs() < 1e-3);
        let dim = Lamp {
            rgb: [0.0, 0.0, 0.5],
            ..Lamp::default()
        };
        assert_eq!(lamp_tone(&dim)[2], 1.0);
        assert_eq!(lamp_tone(&Lamp::default()), [1.0; 3]);
    }

    #[test]
    fn a_pull_counts_once_for_each_lamp() {
        let lamps = |a: f32, b: f32| -> Lamps {
            [(0, a), (3, b)]
                .into_iter()
                .map(|(number, trigger)| Lamp {
                    number,
                    trigger,
                    ..Lamp::default()
                })
                .collect()
        };
        let mut pulls = Pulls::default();
        assert_eq!(pulls.step(&lamps(0.0, 1.0))[..2], [false, true]);
        assert_eq!(pulls.step(&lamps(1.0, 0.4))[..2], [true, false]);
        assert_eq!(pulls.step(&lamps(1.0, 0.0))[..2], [false, false]);
        assert_eq!(pulls.step(&lamps(0.0, 0.9))[..2], [false, true]);
        let lamp = Lamp {
            number: 5,
            ..Lamp::default()
        };
        assert_eq!(bit(&lamp), 0b10_0000);
    }

    #[test]
    fn a_dot_shares_its_light_between_the_pixels_it_lies_on() {
        let mut out = Rgba::default();
        light::begin(&mut out, 4, 4);
        dot(&mut out, [1.5, 1.5], [1.0; 4]);
        assert_eq!(out.get(1, 1), [255; 4]);
        light::begin(&mut out, 4, 4);
        dot(&mut out, [2.0, 1.5], [1.0; 4]);
        assert_eq!((out.get(1, 1)[3], out.get(2, 1)[3]), (128, 128));
        dot(&mut out, [f32::NAN, 1.0], [1.0; 4]);
        dot(&mut out, [-9.0, 99.0], [1.0; 4]);
    }
}
