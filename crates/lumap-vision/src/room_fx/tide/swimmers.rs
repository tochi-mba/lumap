//! What swims past at high tide: a school of small fish or one great whale, made of light.

use crate::image::Rgba;
use crate::paint::light;
use crate::room_fx::light_kit::unit;
use crate::room_fx::wonder_kit::{hash01, mix};
use std::f32::consts::PI;

/// One fish as it is drawn: where its nose is, which way it swims (1 right, -1 left), how long
/// it is, how fat, and where its tail is in its beat.
#[derive(Debug, Clone, Copy)]
struct Fish {
    nose: [f32; 2],
    way: f32,
    long: f32,
    fat: f32,
    beat: f32,
    whale: bool,
}

/// How far across the picture the swimmers have come, `k` from 0 to 1, in a frame `w` wide
/// with the longest of them `long`: where the first one's nose is.
fn along(k: f32, way: f32, w: f32, long: f32) -> f32 {
    let x = -long + k * (w + 2.0 * long + w * 0.25);
    if way > 0.0 {
        x
    } else {
        w - x
    }
}

/// Draws what swims past in flood number `pass`, `k` (0 to 1) of the way across, in the water
/// under `surface`.
pub(super) fn draw(
    out: &mut Rgba,
    surface: &[f32],
    (pass, k, t, seed): (u32, f32, f32, u32),
    (rgb, a): ([f32; 3], f32),
) {
    let (w, h) = (out.width as f32, out.height as f32);
    let short = w.min(h);
    let own = |n: u32| hash01(pass, n, seed);
    let way = if own(1) < 0.5 { 1.0 } else { -1.0 };
    let top = surface.iter().copied().fold(0.0, f32::max);
    let deep = |share: f32| top + (h - top) * share;
    if pass % 2 == 1 {
        let long = short * 0.62;
        let y = deep(0.42) + short * 0.03 * (k * 9.0).sin();
        let whale = Fish {
            nose: [along(k, way, w, long), y],
            way,
            long,
            fat: 0.15,
            beat: t * 1.9,
            whale: true,
        };
        whale.draw(out, surface, rgb, a);
        return;
    }
    for n in 0..11u32 {
        let own = |m: u32| hash01(n, m + 50 * pass, seed);
        let long = short * (0.075 + 0.05 * own(2));
        let lag = 0.3 * own(3);
        let y = deep(0.18 + 0.62 * own(4)) + short * 0.03 * (t * 1.1 + own(5) * 6.0).sin();
        let fish = Fish {
            nose: [along(unit(k * 1.3 - lag), way, w, long * 2.0), y],
            way,
            long,
            fat: 0.19,
            beat: t * (8.0 + 3.0 * own(6)) + own(7) * 6.0,
            whale: false,
        };
        let gold = mix(rgb, [1.0, 0.75, 0.25], 0.75 * own(8));
        fish.draw(out, surface, gold, a);
    }
}

impl Fish {
    /// How bright it is `s` of the way back from its nose (0 to 1 at its tail) and `v` of its
    /// length off its spine.
    fn shade(&self, s: f32, v: f32) -> f32 {
        if !(0.0..=1.12).contains(&s) {
            return 0.0;
        }
        let pixel = 1.0 / self.long;
        // Fat in front, thin before the tail, then the two flukes.
        let body = self.fat * (PI * s.min(1.0).powf(0.62)).sin().max(0.0) + 0.012;
        let fluke = if s > 0.84 {
            let k = (s - 0.84) / 0.28;
            let (inner, outer) = (0.17 * k * k * 0.6, 0.03 + 0.17 * k);
            if v.abs() > inner && v.abs() < outer {
                1.0
            } else {
                0.0
            }
        } else {
            0.0
        };
        // A fin, swept back.
        let fin = {
            let k = (s - 0.34) / 0.2;
            let from = if self.whale { v } else { -v };
            let long = if self.whale { 0.17 } else { 0.1 };
            if (0.0..1.0).contains(&k) && from > 0.0 && from < body + long * k * (1.2 - k) {
                0.75
            } else {
                0.0
            }
        };
        let inside = unit((body - v.abs()) / pixel + 0.5);
        if inside <= 0.0 {
            return f32::max(fluke, fin);
        }
        let eye = (s - 0.12).hypot((v + body * 0.25) * 1.0);
        let eye_size = if self.whale { 0.011 } else { 0.035 };
        if eye < eye_size {
            return 1.0;
        }
        if eye < eye_size * 2.0 {
            return 0.05;
        }
        let rim = (-((body - v.abs()) / 0.018).powi(2)).exp();
        let mut a = 0.38 + 0.55 * rim;
        if self.whale {
            // Its pleated throat, and barnacles of light along its back.
            if v > body * 0.25 && s < 0.5 {
                a = a.max(0.8 * unit((v * 150.0).sin() - 0.3));
            }
            let spot = ((s * 38.0).sin() * (v * 90.0 + s * 20.0).sin()).max(0.0);
            a = a.max(0.7 * spot.powi(8));
        }
        (a * inside).max(fluke).max(fin * 0.6)
    }

    fn draw(&self, out: &mut Rgba, surface: &[f32], rgb: [f32; 3], a: f32) {
        let (w, h) = (out.width as f32, out.height as f32);
        let high = self.long * 0.34;
        let (x0, x1) = if self.way > 0.0 {
            (self.nose[0] - self.long * 1.15, self.nose[0] + 1.0)
        } else {
            (self.nose[0] - 1.0, self.nose[0] + self.long * 1.15)
        };
        for y in (self.nose[1] - high).max(0.0) as u32..(self.nose[1] + high).clamp(0.0, h) as u32 {
            for x in x0.max(0.0) as u32..x1.clamp(0.0, w) as u32 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                if fy < surface.get(x as usize).copied().unwrap_or(h) + 3.0 {
                    continue;
                }
                let s = (self.nose[0] - fx) * self.way / self.long;
                // Its spine bends, more toward the tail; a whale's gently.
                let bend = if self.whale { 0.05 } else { 0.07 };
                let spine = bend * s * s * (self.beat - s * 4.0).sin();
                let shade = self.shade(s, (fy - self.nose[1]) / self.long - spine);
                if shade > 0.01 {
                    let lit = light::tint(rgb, unit(a * shade), 0.55 * unit(shade - 0.4));
                    light::blend(out, i64::from(x), i64::from(y), lit);
                }
            }
        }
    }
}
