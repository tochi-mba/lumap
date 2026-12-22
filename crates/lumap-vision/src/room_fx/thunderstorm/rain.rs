//! The storm's rain: it falls in front of the wall, breaks on whatever the scan saw stand out
//! from it, and drips from the undersides of the shelves.

use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::{Field, RoomFields};
use crate::room_fx::light_kit::unit;
use crate::room_fx::wonder_kit::{hash01, v2};

/// How far something must stand off the wall for rain to break on it.
const LANDS: f32 = 0.15;
/// Drops falling at once in a frame twice as wide as it is high.
const DROPS: u32 = 190;
/// How fast rain falls, in heights of the picture a second.
const FALL: f32 = 1.5;
/// The most places that drip.
const DRIPS: usize = 40;

/// A place under a shelf where water gathers and falls: where, and how far down it lands.
#[derive(Debug, Clone, Copy)]
struct Drip {
    at: [f32; 2],
    land: f32,
}

/// Rain over one room. Made once per scan.
#[derive(Debug, Clone, Default)]
pub(super) struct Rain {
    /// For every column, how far down the rain falls before it lands on something.
    roof: Vec<f32>,
    drips: Vec<Drip>,
}

/// How far down column `x` something first stands off the wall below `from`; the bottom of the
/// frame when nothing does.
fn lands(occ: &Field, x: u32, from: u32) -> f32 {
    (from..occ.height)
        .find(|y| occ.get(x, *y) >= LANDS && (*y == 0 || occ.get(x, *y - 1) < LANDS))
        .unwrap_or(occ.height) as f32
}

impl Rain {
    /// The rain over `fields`, whose things stand off the wall by `occ`.
    pub(super) fn new(fields: &RoomFields, occ: &Field) -> Self {
        let (w, h) = (occ.width, occ.height);
        let short = w.min(h) as f32;
        let mut out = Self {
            roof: (0..w).map(|x| lands(occ, x, 0)).collect(),
            drips: Vec::new(),
        };
        let apart = (short * 0.09).max(5.0);
        for rail in fields.anchors.rails().filter(|r| r.is_level()) {
            let n = (rail.length() / apart).ceil().max(1.0) as u32;
            for k in 0..=n {
                let at = rail.at((k as f32 + 0.15) / (n as f32 + 0.3));
                let x = (at[0].max(0.0) as u32).min(w.saturating_sub(1));
                // Out from under the shelf's own thickness.
                let under = (at[1].max(0.0) as u32..h).find(|y| occ.get(x, *y) < LANDS);
                let Some(under) = under else { continue };
                if out.drips.len() < DRIPS {
                    out.drips.push(Drip {
                        at: [at[0], under as f32],
                        land: lands(occ, x, under + 1),
                    });
                }
            }
        }
        out
    }

    /// How many places drip.
    #[cfg(test)]
    pub(super) fn drips(&self) -> usize {
        self.drips.len()
    }

    /// Draws the rain at `t` seconds, `a` of `rgb`.
    pub(super) fn draw(&self, out: &mut Rgba, t: f32, seed: u32, (rgb, a): ([f32; 3], f32)) {
        let (w, h) = (out.width as f32, out.height as f32);
        let px = (w.min(h) / 360.0).max(0.4);
        let drops = (DROPS as f32 * (w / h.max(1.0) / 2.0).clamp(0.5, 2.0)) as u32;
        for i in 0..drops {
            // Nearer drops fall faster, longer and brighter.
            let near = hash01(i, 1, seed);
            let fall = h * FALL * (0.7 + 0.6 * near);
            let period = h * 1.35 / fall;
            let run = t / period + hash01(i, 2, seed);
            let x = hash01(i, 3 + run.floor().max(0.0) as u32, seed) * w;
            let y = run.fract() * h * 1.35;
            let land = self.roof.get(x as usize).copied().unwrap_or(h);
            let long = h * (0.035 + 0.05 * near);
            let bright = a * (0.3 + 0.5 * near);
            if y - long < land {
                let (from, to) = ((y - long).max(0.0), y.min(land));
                light::segment(out, v2([x, from]), v2([x, to]), 1.5, true, |d, u| {
                    light::tint(rgb, bright * u as f32 * light::disc(d, 0.55), 0.25)
                });
            }
            splash(out, [x, land], (y - land) / fall, px, (rgb, bright * 1.6));
        }
        for (k, d) in self.drips.iter().enumerate() {
            let k = k as u32;
            let period = 1.1 + 1.6 * hash01(k, 40, seed);
            let run = (t / period + hash01(k, 41, seed)).fract() * period;
            let gather = period * 0.45;
            let bead = |out: &mut Rgba, at: [f32; 2], r: f32| {
                let r = f64::from(r * px);
                light::radial(out, v2(at), r * 2.6 + 1.0, |d, _| {
                    let middle = light::disc(d, r);
                    let lit = middle.max(0.5 * light::glow(d, r * 1.4));
                    light::tint(rgb, unit(1.5 * a * lit), 0.6 * middle)
                });
            };
            if run < gather {
                bead(out, d.at, 0.8 + 1.5 * run / gather);
                continue;
            }
            let s = run - gather;
            let y = d.at[1] + h * 1.6 * s * s;
            if y < d.land {
                bead(out, [d.at[0], y], 1.9);
            } else {
                let hit = ((d.land - d.at[1]).max(0.0) / (h * 1.6)).sqrt();
                splash(out, [d.at[0], d.land], s - hit, px, (rgb, unit(1.5 * a)));
            }
        }
    }
}

/// A drop breaking at `at`, `age` seconds ago: two droplets thrown up and out.
fn splash(out: &mut Rgba, at: [f32; 2], age: f32, px: f32, (rgb, a): ([f32; 3], f32)) {
    if !(0.0..0.16).contains(&age) || at[1] >= out.height as f32 {
        return;
    }
    let k = age / 0.16;
    let up = 9.0 * px * (k * (1.0 - 0.6 * k)) * 2.0;
    for side in [-1.0, 1.0] {
        let p = [at[0] + side * 8.0 * px * k, at[1] - up];
        light::radial(out, v2(p), 2.5, |d, _| {
            light::tint(rgb, unit(a * (1.0 - k)) * light::disc(d, 0.9), 0.4)
        });
    }
}
