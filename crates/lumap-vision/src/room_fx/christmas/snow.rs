//! The snow: flakes that catch the lights they pass, and drifts on every real ledge that grow
//! slowly, never past a cap, and slide off now and then. A fixed number of flakes and of
//! powder, however long it runs.

use super::super::light_kit::Rng;
use super::super::nature::person_at;
use super::canvas::{hash, plus, scaled, smooth, times, Canvas, Rgb};
use super::decor::speck;
use super::plan::P2;
use crate::image::Gray;
use std::f32::consts::TAU;

/// The most flakes in the air, and the most powder off a ledge.
pub(super) const FLAKES: usize = 240;
pub(super) const POWDER: usize = 160;
/// Flakes nearer than this drift past close to the eye, large and out of focus.
const CLOSE: f32 = 0.88;
/// How long a drift takes to grow to its full height again, in seconds.
const GROWS: f32 = 150.0;
/// How long until a drift slides by itself, at the least and the most, in seconds.
const SLIDES: (f32, f32) = (70.0, 260.0);
/// Gold, for the snow of the big moment.
const GOLD: Rgb = [1.0, 0.70, 0.26];

#[derive(Debug, Clone, Copy)]
struct Flake {
    at: P2,
    /// How near it is, 0 far to 1 close to the eye, and where in its sway.
    near: f32,
    sway: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Powder {
    at: P2,
    v: P2,
    left: f32,
}

/// The snow on one ledge.
#[derive(Debug, Clone)]
struct Drift {
    from: P2,
    to: P2,
    /// How high it lies when it is full, and what share of that lies there now.
    full: Vec<f32>,
    lies: Vec<f32>,
    /// Seconds until it slides, and where along it.
    slides: f32,
}

/// All the snow in the room.
#[derive(Debug, Clone)]
pub(super) struct Snow {
    flakes: Vec<Flake>,
    powder: Vec<Powder>,
    next: usize,
    drifts: Vec<Drift>,
    rng: Rng,
    /// How much falls, 0 to 1.
    much: f32,
    wind: f64,
}

/// How the snow is lit this frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Snowlight {
    pub(super) c: Rgb,
    /// How much of its own light it keeps, and how golden it is.
    pub(super) own: f32,
    pub(super) gold: f32,
}

impl Snow {
    /// Snow for a frame of `w` by `h` with these `ledges`; they lie white from the start.
    pub(super) fn new(ledges: &[[P2; 2]], (w, h): (f32, f32), u: f32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let flakes = (0..FLAKES)
            .map(|_| Flake {
                at: [rng.unit() * w, rng.unit() * h],
                near: rng.unit(),
                sway: rng.unit() * TAU,
            })
            .collect();
        let drift = |(i, [a, b]): (usize, &[P2; 2])| {
            let n = ((b[0] - a[0]).max(2.0)) as usize;
            let high = |x: usize| {
                let (k, x) = (i as f32, x as f32);
                let waves = 1.7 * (x / (17.0 * u) + k).sin()
                    + 1.2 * (x / (7.3 * u) + 2.0 * k).sin()
                    + 0.6 * (x / (3.1 * u)).sin();
                let end = (x.min(n as f32 - 1.0 - x) / (6.0 * u)).clamp(0.0, 1.0);
                ((4.2 + waves) * u * 1.25 * end.sqrt()).max(0.0)
            };
            Drift {
                from: *a,
                to: *b,
                full: (0..n).map(high).collect(),
                lies: vec![1.0; n],
                slides: SLIDES.0 + (SLIDES.1 - SLIDES.0) * hash(i as u32, 5),
            }
        };
        Self {
            flakes,
            powder: vec![Powder::default(); POWDER],
            next: 0,
            drifts: ledges.iter().enumerate().map(drift).collect(),
            rng,
            much: 1.0,
            wind: 0.0,
        }
    }

    /// Moves it on by `dt` seconds: `much` of it falls (0 to 1), faster while it is gold.
    pub(super) fn step(&mut self, dt: f32, much: f32, (w, h): (f32, f32), u: f32, gold: f32) {
        self.much = much;
        self.wind += f64::from(dt);
        let gust = (self.wind * 0.05 + 1.0).sin() as f32;
        for f in &mut self.flakes {
            f.sway = (f.sway + dt * 0.35).rem_euclid(TAU);
            let fall = (8.0 + 28.0 * f.near.powf(1.5)) * u * (1.0 + 0.25 * gold);
            let side = (4.0 * (f.near + 0.3) * gust + 3.4 * (1.0 + f.near) * f.sway.cos()) * u;
            f.at = [
                (f.at[0] + side * dt).rem_euclid(w.max(1.0)),
                f.at[1] + fall * dt,
            ];
            if f.at[1] > h + 12.0 * u {
                f.at = [self.rng.unit() * w, -12.0 * u];
            }
        }
        for i in 0..self.drifts.len() {
            let d = &mut self.drifts[i];
            for v in &mut d.lies {
                *v = (*v + dt / GROWS).min(1.0);
            }
            d.slides -= dt;
            if d.slides <= 0.0 {
                let at = self.rng.unit();
                self.slide(i, at, u);
            }
        }
        for p in self.powder.iter_mut().filter(|p| p.left > 0.0) {
            p.left -= dt;
            p.v = [p.v[0] * (-1.4 * dt).exp(), p.v[1] + 90.0 * u * dt];
            p.at = [p.at[0] + p.v[0] * dt, p.at[1] + p.v[1] * dt];
        }
    }

    /// A stretch of the snow on ledge `i` slides off, a share `at` of the way along it.
    fn slide(&mut self, i: usize, at: f32, u: f32) {
        let Some(d) = self.drifts.get_mut(i) else {
            return;
        };
        d.slides = SLIDES.0 + (SLIDES.1 - SLIDES.0) * self.rng.unit();
        let n = d.lies.len();
        let (middle, half) = (at * n as f32, 24.0 * u);
        for (k, v) in d.lies.iter_mut().enumerate() {
            let off = (k as f32 - middle).abs();
            *v *= smooth(0.45 * half, half, off);
        }
        if self.much <= 0.0 {
            return;
        }
        let y = d.from[1] + (d.to[1] - d.from[1]) * at;
        let x = d.from[0] + middle;
        for _ in 0..44 {
            let side = self.rng.signed();
            self.powder[self.next] = Powder {
                at: [x + side * half * 0.8, y - 2.0 * u * self.rng.unit()],
                v: [side * 9.0 * u, 14.0 * u * self.rng.unit()],
                left: 0.9 + 0.8 * self.rng.unit(),
            };
            self.next = (self.next + 1) % POWDER;
        }
    }

    /// Shakes the snow off the ledge nearest `p`, when one is within `reach`. Whether one was.
    pub(super) fn shake(&mut self, p: P2, reach: f32, u: f32) -> bool {
        let mut best: Option<(f32, usize, f32)> = None;
        for (i, d) in self.drifts.iter().enumerate() {
            let long = (d.to[0] - d.from[0]).max(1.0);
            let at = ((p[0] - d.from[0]) / long).clamp(0.0, 1.0);
            let q = [
                d.from[0] + long * at,
                d.from[1] + (d.to[1] - d.from[1]) * at,
            ];
            let far = (p[0] - q[0]).hypot(p[1] - q[1]);
            if far < reach && best.is_none_or(|(b, _, _)| far < b) {
                best = Some((far, i, at));
            }
        }
        if let Some((_, i, at)) = best {
            self.slide(i, at, u);
        }
        best.is_some()
    }

    /// Draws the flakes far off, or the few that pass close to the eye. A flake over
    /// somebody's shadow is left out: it lies behind them.
    pub(super) fn flakes(&self, on: &mut Canvas, light: &Snowlight, close: bool, people: &Gray) {
        let u = on.u;
        let falls = (FLAKES as f32 * self.much).round() as usize;
        let gold = 1.0 + 1.3 * light.gold;
        let mine = |f: &&Flake| (f.near > CLOSE) == close;
        for f in self.flakes.iter().take(falls).filter(mine) {
            if person_at(people, f.at) {
                continue;
            }
            let near = on.light_at(f.at[0], f.at[1]);
            let c = std::array::from_fn(|k| light.c[k] * (1.0 - light.gold) + GOLD[k] * light.gold);
            if close {
                let r = (1.8 + 3.4 * (f.near - CLOSE) / (1.0 - CLOSE)) * u;
                let c = plus(
                    scaled(c, 0.055 * light.own * gold),
                    scaled(near, 0.45 * light.own),
                );
                on.each(f.at, r * 1.4, r * 1.4, |on, dx, dy, i| {
                    let d = dx.hypot(dy);
                    let v = ((r - d) / (1.4 * u) + 0.5).clamp(0.0, 1.0);
                    if v > 0.0 {
                        on.add(i, scaled(c, v * (0.7 + 0.3 * (d / r).powi(2))));
                    }
                });
            } else {
                let much = (0.15 + 0.40 * f.near) * light.own * gold;
                let c = plus(scaled(c, much), scaled(near, 1.8 * light.own));
                speck(on, f.at, (0.55 + 0.72 * f.near) * u, c);
            }
        }
        if close {
            return;
        }
        for p in self.powder.iter().filter(|p| p.left > 0.0) {
            let near = on.light_at(p.at[0], p.at[1]);
            let much = p.left.min(1.0);
            let c = plus(scaled(light.c, 0.42 * light.own), scaled(near, 1.4));
            speck(on, p.at, 0.95 * u, scaled(c, much));
        }
    }

    /// Draws what lies on the ledges, soft and lit by the lights beside it.
    pub(super) fn drifts(&self, on: &mut Canvas, light: &Snowlight, t: f64) {
        let u = on.u;
        let lying = if self.much > 0.0 {
            0.35 + 0.75 * self.much
        } else {
            0.0
        };
        for d in &self.drifts {
            let n = d.full.len();
            let high = |k: usize| d.full[k] * d.lies[k] * lying;
            for k in 0..n {
                let h = high(k);
                let x = d.from[0] as i32 + k as i32;
                if h < 0.35 || x < 0 || x >= on.w {
                    continue;
                }
                let low = d.from[1] + (d.to[1] - d.from[1]) * k as f32 / n as f32;
                let lean = (high((k + 2).min(n - 1)) - high(k.saturating_sub(2))) / u;
                let near = on.light_at(x as f32, low - 6.0 * u);
                let c = plus(
                    scaled(light.c, 0.46 * light.own),
                    times(near, [0.66, 0.70, 0.78]),
                );
                let own = hash(x as u32, low.max(0.0) as u32);
                let glitter = if own < 0.06 {
                    ((t * 1.1 + f64::from(own) * 900.0).sin() as f32)
                        .max(0.0)
                        .powi(12)
                        * light.own
                } else {
                    0.0
                };
                let (top, end) = ((low - h).floor().max(0.0) as i32, (low + u).ceil() as i32);
                for y in top..=end.min(on.h - 1) {
                    let y0 = y as f32;
                    let cover =
                        (y0 + 1.0 - (low - h)).clamp(0.0, 1.0) * (low + u - y0).clamp(0.0, 1.0);
                    if cover <= 0.0 {
                        continue;
                    }
                    let v = ((y0 + 0.5 - (low - h)) / h).clamp(0.0, 1.0);
                    let grain = 0.93 + 0.14 * hash(x as u32, y as u32);
                    let shade = (1.12 - 0.86 * v.sqrt()) * (1.0 - 0.12 * lean) * grain;
                    let spark = if v < 0.4 { glitter * 0.8 } else { 0.0 };
                    let c = c.map(|c| (c * shade).max(0.0) + spark);
                    on.over((y * on.w + x) as usize, cover, c);
                }
            }
        }
    }

    /// How high the snow lies at most, in pixels, and how much powder is in the air.
    #[cfg(test)]
    pub(super) fn most(&self) -> (f32, usize) {
        let high = |d: &Drift| {
            let lies = d.full.iter().zip(&d.lies).map(|(f, l)| f * l);
            lies.fold(0.0, f32::max)
        };
        (
            self.drifts.iter().map(high).fold(0.0, f32::max),
            self.powder.iter().filter(|p| p.left > 0.0).count(),
        )
    }

    /// How many ledges it lies on.
    #[cfg(test)]
    pub(super) fn ledges(&self) -> usize {
        self.drifts.len()
    }

    /// What it holds: the same however long it runs.
    pub(super) fn capacity(&self) -> usize {
        let lying: usize = self.drifts.iter().map(|d| d.lies.capacity()).sum();
        self.flakes.capacity() + self.powder.capacity() + lying
    }
}
