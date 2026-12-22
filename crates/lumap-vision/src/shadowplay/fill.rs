//! Shadow fill: every shadow is a window onto a sky of its own, two colours of the tint's
//! family flowing through each other round bright threads, with stars at three depths and a
//! hot rim. Rings of light run off it over the wall, on the beat with music.
//!
//! Every twelve to twenty seconds a light goes up through everybody and a great ring runs out
//! across the wall. With nobody there two dancers of light have the wall, and each lamp has a
//! dancer of its own that leaps at a pull of the trigger.

use super::dancer::Dancer;
use super::{Now, ShadowPlay, EDGE};
use crate::paint::light;
use crate::physics::rng::hash01;
use crate::room_fx::fx_kit::swell;
use crate::room_fx::play_kit::{family, flow, hump};
use crate::room_fx::LightDrive as Drive;
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;

/// The most rings running out at once.
const MOST_PULSES: usize = 14;
/// Seconds between two rings while nothing plays.
const BREATH: f32 = 1.7;
/// How tall a dancer is, as a share of the frame height: one in an empty room, and a lamp's.
const TALL: f32 = 0.6;
const LAMP_TALL: f32 = 0.42;

/// A ring running out from every silhouette.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pulse {
    age: f32,
    /// How bright it is, how fast it runs in pixels a second, and how far.
    power: f32,
    speed: f32,
    reach: f32,
    /// Where in the family of colours it is.
    tone: f32,
}

impl ShadowPlay {
    /// Shadow fill: `out` (resized to the frame) gets every shadow of `mask` (255 = shadow,
    /// the size of the frame) filled with a moving sky, as opaque as the tint, over the
    /// backlight that lights `backdrop` (the luma of what the projector shows behind the
    /// effect, at any size, while a camera watches; without it there is no backlight).
    pub fn fill(
        &mut self,
        out: &mut Rgba,
        mask: &Gray,
        backdrop: Option<&Gray>,
        drive: &Drive<'_>,
    ) {
        let now = self.clocks(drive);
        self.sense(mask, now.dt);
        self.notice(now.dt);
        self.own_people(drive);
        let t = drive.clock() as f32;
        self.dancers(drive);
        self.settle(now.dt);
        self.pulse(now, true, drive);
        self.backlight(backdrop, t);
        self.aura(backdrop, drive);
        self.sky(backdrop, drive, t);
        self.lay(out);
        self.stars(out, drive, t);
        light::finish(out);
    }

    /// People near a lamp are filled with its colour.
    pub(super) fn own_people(&mut self, drive: &Drive<'_>) {
        let near = 0.55 * self.h as f32;
        let whose = |at: [f32; 2]| {
            let far = |p: [f32; 2]| (p[0] - at[0]).hypot(p[1] - at[1]);
            let lamps = drive.lamps.iter().enumerate();
            let nearest = lamps.min_by(|a, b| far(a.1.pos).total_cmp(&far(b.1.pos)));
            nearest
                .filter(|(_, l)| far(l.pos) < near)
                .map_or(0, |(i, _)| i as u8 + 1)
        };
        // By patch, so that a head has the colour of its shoulders.
        for (i, l) in self.label.iter().enumerate() {
            if *l > 0 && self.target[i] > 0.0 {
                let of = self.patches.get(self.patches[usize::from(*l) - 1].of);
                let at = of.map_or([0.0; 2], |p| p.sum.map(|s| s / p.area.max(1.0)));
                self.owner[i] = whose(at);
            } else if self.target[i] > 0.0 {
                self.owner[i] = 0;
            }
        }
    }

    /// Puts the dancers on the grid as if they were shadows.
    fn dancers(&mut self, drive: &Drive<'_>) {
        let (w, h) = (self.w as f32, self.h as f32);
        let g = self.groove;
        let lively = if self.music() { 1.0 } else { 0.62 };
        if self.playing > 0.0 && drive.lamps.is_empty() {
            for (k, off) in [(0u8, 0.0f32), (1, 2.6)] {
                // Each wanders its own half and beyond, and they meet now and then.
                let own = f32::from(k) + 0.31;
                let mid = 0.36 + 0.28 * f32::from(k);
                let x = mid + 0.14 * (g * 0.31 + off).sin() + 0.06 * (g * 0.173 + off).sin();
                let since = self.moments.since() - 0.22 * f32::from(k);
                self.dance(
                    Dancer {
                        feet: [x * w, (0.86 + 0.02 * off.sin()) * h],
                        tall: h * TALL * (0.9 + 0.12 * f32::from(k)),
                        t: g + off,
                        own,
                        leap: leap(since),
                        wild: lively,
                    },
                    0,
                    self.playing,
                );
            }
        }
        for (i, lamp) in drive.lamps.iter().enumerate() {
            let since = self.leapt[i].min(self.moments.since() - 0.15 * i as f32);
            let tall = LAMP_TALL * h;
            // Beside the lamp, on whichever side the room is.
            let side = if lamp.pos[0] < 0.5 * w { 1.0 } else { -1.0 };
            let x = lamp.pos[0] + side * tall * (0.42 + 0.1 * (g * 0.4 + i as f32).sin());
            let y = (lamp.pos[1] + 0.6 * tall).clamp(tall * 1.1, 0.9 * h);
            self.dance(
                Dancer {
                    feet: [x, y],
                    tall,
                    t: g + 1.9 * i as f32,
                    own: 0.7 * i as f32 + 0.5,
                    leap: leap(since),
                    wild: lively,
                },
                i as u8 + 1,
                1.0,
            );
        }
    }

    fn dance(&mut self, dancer: Dancer, owner: u8, share: f32) {
        let c = self.cells;
        let (target, owners) = (&mut self.target, &mut self.owner);
        dancer.stamp((c.cols, c.rows, c.side as f32), |i, cover| {
            let cover = cover * share;
            if cover > target[i] {
                target[i] = cover;
                owners[i] = owner;
            }
        });
    }

    /// Lets rings go: three great ones at a big moment, and while it `breathes` one on every
    /// beat, or in silence as slowly as somebody breathes.
    pub(super) fn pulse(&mut self, now: Now, breathes: bool, drive: &Drive<'_>) {
        let Now { dt, beat, big } = now;
        let h = self.h as f32;
        self.pulses.retain_mut(|p| {
            p.age += dt;
            p.age * p.speed < p.reach
        });
        self.next_pulse -= dt;
        let due = if self.music() {
            beat
        } else {
            self.next_pulse <= 0.0
        };
        if self.any && breathes && due && self.pulses.len() < MOST_PULSES {
            self.next_pulse = BREATH;
            let loud = drive.audio;
            self.pulses.push(Pulse {
                age: 0.0,
                power: 0.55 + 0.45 * loud,
                speed: 0.42 * h,
                reach: (0.3 + 0.25 * loud) * h,
                tone: (self.groove * 0.21).sin(),
            });
        }
        if self.any && big {
            for k in 0u8..3 {
                self.pulses.push(Pulse {
                    age: -0.12 * f32::from(k),
                    power: 1.0,
                    speed: 0.95 * h,
                    reach: 1.3 * h,
                    tone: f32::from(k) - 1.0,
                });
            }
        }
        // A ring that reaches a lamp is felt in it.
        for lamp in drive.lamps.iter() {
            let c = self.cells;
            let (x, y) = (
                lamp.pos[0].max(0.0) as usize / c.side,
                lamp.pos[1].max(0.0) as usize / c.side,
            );
            let far = self.outside[y.min(c.rows - 1) * c.cols + x.min(c.cols - 1)];
            let passes = |p: &Pulse| {
                let front = p.age * p.speed;
                p.reach > h && p.age > 0.0 && front >= far && front - dt * p.speed < far
            };
            if self.pulses.iter().any(passes) {
                self.strikes |= 1u32.checked_shl(u32::from(lamp.number)).unwrap_or(0);
            }
        }
    }

    /// The light the silhouettes throw on the wall round them: a halo, and the rings.
    pub(super) fn aura(&mut self, backdrop: Option<&Gray>, drive: &Drive<'_>) {
        if !self.any {
            return;
        }
        let h = self.h as f32;
        let strength = drive.strength();
        let near = 0.028 * h;
        let thick = 0.02 * h;
        let mut rings: [([f32; 3], f32, f32); MOST_PULSES + 4] = Default::default();
        let mut n = 0;
        for p in self.pulses.iter().filter(|p| p.age > 0.0).take(rings.len()) {
            let front = p.age * p.speed;
            let left = 1.0 - front / p.reach;
            let rgb = family(self.hues[0], p.tone);
            rings[n] = (rgb, front, strength * p.power * left * left);
            n += 1;
        }
        let halos = self.hues;
        for i in 0..self.back.len() {
            let d = self.outside[i];
            if d <= 0.0 || d >= 1e5 {
                continue;
            }
            let mut lit = [0.0f32; 4];
            let glow = 0.5 * strength * (-d / near).exp();
            if glow > 0.004 {
                let rgb = halos[usize::from(self.owner[i]).min(halos.len() - 1)];
                lit = light::tint(rgb, glow, 0.0);
            }
            for (rgb, front, power) in &rings[..n] {
                let on = power * hump((d - front) / thick);
                if on > 0.004 {
                    let add = light::tint(*rgb, on, 0.25 * on);
                    lit = std::array::from_fn(|c| lit[c] + add[c]);
                }
            }
            if lit[3] > 0.0 {
                self.brighten(backdrop, i, lit);
            }
        }
    }

    /// Adds `lit` to the wall at cell `i`: light on light, so it is only ever brighter for it,
    /// over a bright picture too.
    fn brighten(&mut self, backdrop: Option<&Gray>, i: usize, lit: [f32; 4]) {
        let a = lit[3].clamp(1e-3, 1.0);
        let rgb = [lit[0] / a, lit[1] / a, lit[2] / a].map(|v| v.min(1.0));
        let rgb = super::lifted(rgb, self.least(backdrop, i));
        let cell = &mut self.back[i];
        for (c, v) in rgb.into_iter().chain([1.0]).enumerate() {
            cell[c] = (cell[c] + v * a).min(1.0);
        }
    }

    /// The sky inside the silhouettes, into `front`.
    fn sky(&mut self, backdrop: Option<&Gray>, drive: &Drive<'_>, t: f32) {
        self.front.fill([0.0; 4]);
        if !self.any {
            return;
        }
        let alpha = drive.color[3].clamp(0.0, 1.0);
        let gain = 0.55 + 0.6 * drive.intensity.clamp(0.0, 1.0);
        let h = self.h as f32;
        let rim = 0.012 * h;
        let beat = 0.35 * drive.audio;
        // The light that goes up through everybody: from the floor to over the head.
        let rise = 1.15 - 1.5 * self.moments.since();
        let after = swell(self.moments.since(), 0.1, 0.8);
        let pairs = self
            .hues
            .map(|c| [family(c, -0.8), family(c, 0.75), family(c, 0.1)]);
        for i in 0..self.front.len() {
            if self.cover[i] <= 0.0 && !self.beside(i) {
                continue;
            }
            let [x, y] = self.cells.middle(i).map(|v| v / h);
            let [deep, high, thread] = pairs[usize::from(self.owner[i]).min(pairs.len() - 1)];
            let n = flow(x * 1.5, y * 1.5 + t * 0.12, t * 1.5);
            let m = flow(x * 2.7 + 5.0, y * 2.3, -t * 1.1);
            let k = light::smoothstep(0.25, 0.75, f64::from(n)) as f32;
            let bright = gain * (0.34 + 0.5 * m + 0.3 * k + beat + 0.5 * after);
            // Bright threads where the two colours meet.
            let line = hump((n - 0.5) / 0.07) * (0.35 + 0.65 * m);
            let sweep = hump((y - rise) / 0.1);
            let edge = (-self.inside[i] / rim).exp();
            let hot = (0.55 * line + 0.8 * edge + 0.9 * sweep).min(1.0);
            let base: [f32; 3] = std::array::from_fn(|c| {
                let body = (deep[c] + (high[c] - deep[c]) * k) * bright;
                body.min(1.0) + (thread[c] - body.min(1.0)) * hot
            });
            let base = base.map(|c| c + (1.0 - c) * 0.45 * hot * hot);
            let lit = super::lifted(base, self.least(backdrop, i));
            self.front[i] = [lit[0] * alpha, lit[1] * alpha, lit[2] * alpha, alpha];
        }
    }

    /// Whether a cell next to `i` is covered: blending between cells reads it too.
    pub(super) fn beside(&self, i: usize) -> bool {
        let c = self.cells;
        let (x, y) = (i % c.cols, i / c.cols);
        (y.saturating_sub(1)..=(y + 1).min(c.rows - 1)).any(|yy| {
            let row = yy * c.cols;
            (x.saturating_sub(1)..=(x + 1).min(c.cols - 1)).any(|xx| self.cover[row + xx] > 0.0)
        })
    }

    /// Stars in the silhouettes, the near ones bigger and faster than the far.
    fn stars(&self, out: &mut Rgba, drive: &Drive<'_>, t: f32) {
        if !self.any {
            return;
        }
        let h = self.h as f32;
        let alpha = drive.color[3].clamp(0.0, 1.0);
        for layer in 0u8..3 {
            let l = f32::from(layer);
            let gap = h * (0.032 + 0.022 * l);
            let (dx, dy) = (t * h * 0.008 * (1.0 + l), -t * h * 0.013 * (1.0 + 1.5 * l));
            let (x0, y0) = ((-dx / gap).floor() as i64, (-dy / gap).floor() as i64);
            let across = (self.w as f32 / gap).ceil() as i64 + 1;
            let down = (h / gap).ceil() as i64 + 1;
            for gy in y0..=y0 + down {
                for gx in x0..=x0 + across {
                    let id = (gx as u64).wrapping_mul(0x9e37_79b9) ^ (gy as u64).rotate_left(32);
                    let of = |salt: u64| hash01(id, salt + 7 * u64::from(layer)) as f32;
                    let p = [
                        (gx as f32 + of(1)) * gap + dx,
                        (gy as f32 + of(2)) * gap + dy,
                    ];
                    if p[0] < 0.0 || p[1] < 0.0 || p[0] >= self.w as f32 || p[1] >= h {
                        continue;
                    }
                    let cover = self.cover_at(p[0] as usize, p[1] as usize);
                    if cover < EDGE.1 {
                        continue;
                    }
                    let twinkle = 0.45 + 0.55 * (t * (1.5 + 3.0 * of(3)) + 6.3 * of(4)).sin();
                    let a = alpha * twinkle.max(0.0) * (0.5 + 0.25 * l);
                    let r = f64::from(h) * 0.0021 * (1.0 + 0.6 * f64::from(layer));
                    let at = Vec2::new(f64::from(p[0]), f64::from(p[1]));
                    light::radial_add(out, at, (r * 2.0).max(1.0), |d, _| {
                        light::tint([1.0; 3], a * light::glow(d, r), 0.0)
                    });
                }
            }
        }
    }
}

/// How high somebody who leapt `since` seconds ago is, as a share of their height.
pub(super) fn leap(since: f32) -> f32 {
    let u = since / 0.75;
    if (0.0..1.0).contains(&u) {
        0.9 * u * (1.0 - u)
    } else {
        0.0
    }
}
