//! Hanging lanterns: glowing paper lanterns hang on strings from the undersides of the room's
//! real shelves and sway, each a colour near the others'. Each throws a warm pool of light on
//! the wall round it that falls off with distance, lights up the edges near it, and is cut
//! off by what stands in its way: the shelf it hangs from keeps its light off the wall above,
//! and anything standing off the wall throws a shadow that swings as the lantern swings.
//!
//! They sway gently on their own, and now and then a gust comes through the room from one
//! side and sets one after another swinging, their flames flaring. A trigger brings a gust at
//! once, a beat pushes them a little, and a push dies away over a few seconds. With no shelf
//! to hang from they hang from the first edge down from the top of the picture.
//!
//! Located controllers draw the lanterns: each leans toward every one of them, the harder the
//! nearer it is, and one whose trigger is pulled pushes the lanterns near it the hardest.

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{
    finish, finish_glowing_faded, hash01, lit_map, mix, noise, occluders, soften, v2, Due, Moments,
    Pulls, Sun, Wonder,
};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Field, RoomFields};
use std::f32::consts::TAU;

/// The most lanterns hung.
pub const MOST: usize = 6;
/// The shadow grid's cells, in pixels.
const CELL: u32 = 6;
/// How far a lantern hangs off the wall, in relief.
const OFF_WALL: f32 = 0.25;
/// How far a lantern's light reaches, as a share of the frame's shorter side.
const GLOW_REACH: f32 = 0.27;
/// How far a swing dies away in a second.
const DAMP: f32 = 0.12;
/// How far a lantern sways on its own, in radians.
const SWAY: f32 = 0.09;
/// How far a controller can make a lantern lean, in radians.
const LEAN: f32 = 0.5;
/// How fast a gust crosses the picture: its width in this many seconds.
const GUST: f32 = 1.6;
/// The colours of the lanterns' paper, one after another: amber, vermilion, gold and rose.
const PAPER: [[f32; 3]; 4] = [
    [1.0, 0.55, 0.14],
    [1.0, 0.3, 0.12],
    [1.0, 0.74, 0.22],
    [1.0, 0.36, 0.34],
];

/// One lantern on its string.
#[derive(Debug, Clone)]
struct Lantern {
    /// Where its string is tied, in pixels.
    hook: [f32; 2],
    /// How long its string is, in pixels.
    string: f32,
    /// How fast it swings, in radians a second.
    rate: f32,
    /// Where it is in its swing, in radians.
    phase: f32,
    /// How far it swings beyond its own sway, in radians.
    push: f32,
    /// How far the controllers have it leaning, in radians, to the right.
    lean: f32,
    /// How large it is, about 1.
    size: f32,
    /// Its paper's colour.
    paper: [f32; 3],
    /// How its flame flares in a gust, dying away.
    flare: f32,
    /// How much of its light reaches each cell of the shadow grid.
    lit: Field,
}

impl Lantern {
    /// Where it hangs now.
    fn at(&self) -> [f32; 2] {
        let angle = self.lean + (SWAY + self.push) * self.phase.sin();
        [
            self.hook[0] + self.string * angle.sin(),
            self.hook[1] + self.string * angle.cos(),
        ]
    }
}

/// How hard `lamps` draw a lantern hanging straight down at `rest` to the right, -1 to 1:
/// every one of them, each by how near it is.
fn drawn(lamps: &Lamps, rest: [f32; 2], short: f32) -> f32 {
    let sum: f32 = lamps
        .iter()
        .map(|l| {
            let (dx, dy) = (l.pos[0] - rest[0], l.pos[1] - rest[1]);
            let near = (-dx.hypot(dy) / (short * 0.4)).exp();
            near * (dx / (short * 0.1)).clamp(-1.0, 1.0)
        })
        .sum();
    sum.clamp(-1.0, 1.0)
}

/// Lanterns hanging from a room's shelves. Made once per scan.
#[derive(Debug, Clone)]
pub struct Lanterns {
    width: u32,
    height: u32,
    occ: Field,
    hung: Vec<Lantern>,
    /// The light of them all on the shadow grid (reused each frame).
    pool: Vec<[f32; 3]>,
    /// Scratch for softening the shadows (reused each frame).
    spare: Vec<f32>,
    /// How long the gust in the room has run, in seconds.
    gust: Option<f32>,
    due: Due,
    bloom: Bloom,
    fade: FadeEnvelope,
    moments: Moments,
    pulls: Pulls,
    seed: u32,
}

/// Where lanterns hang in `fields`: under the shelves the scan named, the surest and longest
/// first (two under a long one), else under the first edge down from the top.
fn hooks(fields: &RoomFields) -> Vec<[f32; 2]> {
    let (w, h) = (fields.width, fields.height);
    let mut rails: Vec<_> = fields.anchors.rails().filter(|r| r.is_level()).collect();
    rails.sort_by(|a, b| (b.score * b.length()).total_cmp(&(a.score * a.length())));
    let mut out = Vec::new();
    for r in rails {
        let ts: &[f32] = if r.length() > w as f32 * 0.5 {
            &[0.18, 0.5, 0.82]
        } else if r.length() > w as f32 * 0.25 {
            &[0.25, 0.75]
        } else {
            &[0.5]
        };
        out.extend(ts.iter().map(|t| {
            let p = r.at(*t);
            [p[0], p[1] + 2.0]
        }));
    }
    if out.is_empty() && fits(fields, w, h) {
        for share in [0.3, 0.5, 0.7] {
            let x = (w as f32 * share) as u32;
            let top = (0..h * 6 / 10).find(|y| fields.edge_dt.get(x, *y) < 0.75);
            if let Some(y) = top {
                out.push([x as f32 + 0.5, y as f32 + 2.0]);
            }
        }
    }
    out.truncate(MOST);
    out
}

impl Lanterns {
    /// The lanterns of `fields`, their strings and swings seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let short = w.min(h).max(1) as f32;
        let hung = hooks(fields)
            .into_iter()
            .enumerate()
            .map(|(i, hook)| {
                let i = i as u32;
                Lantern {
                    hook,
                    string: short * (0.10 + 0.09 * hash01(i, 1, seed)),
                    rate: TAU / (3.5 + 2.0 * hash01(i, 2, seed)),
                    phase: TAU * hash01(i, 3, seed),
                    push: 0.0,
                    lean: 0.0,
                    size: 0.85 + 0.4 * hash01(i, 4, seed),
                    paper: PAPER[i as usize % PAPER.len()],
                    flare: 0.0,
                    lit: Field::default(),
                }
            })
            .collect();
        let occ = if fits(fields, w, h) {
            occluders(fields)
        } else {
            Field::new(w, h)
        };
        Self {
            width: w,
            height: h,
            occ,
            hung,
            pool: Vec::new(),
            spare: Vec::new(),
            gust: None,
            due: Due::new(seed, 5.0, 14.0, 26.0),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            moments: Moments::default(),
            pulls: Pulls::default(),
            seed,
        }
    }

    /// Where each lantern hangs now, in pixels.
    pub fn positions(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.hung.iter().map(Lantern::at)
    }

    /// Where each lantern's string is tied, in pixels.
    pub fn hooks(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.hung.iter().map(|l| l.hook)
    }

    /// Swings every lantern on by `dt` seconds.
    fn swing(&mut self, drive: &Drive<'_>, dt: f32) {
        let now = self.moments.read(drive);
        let lamps = drive.lamps.within(self.width, self.height);
        let fresh = self.pulls.fresh(&lamps);
        let short = self.width.min(self.height).max(1) as f32;
        let breeze = noise(drive.clock() as f32 / 40.0, 0.5, self.seed);
        if (self.due.step(dt, drive) || now.pulled) && self.gust.is_none() {
            self.gust = Some(0.0);
        }
        // Where the front of the gust was a frame ago and is now, across the picture.
        let front = self.gust.map(|age| {
            let across = |t: f32| t / GUST * self.width as f32;
            (across(age), across(age + dt.max(1e-3)))
        });
        self.gust = self.gust.map(|a| a + dt).filter(|a| *a <= GUST);
        for (i, l) in self.hung.iter_mut().enumerate() {
            if front.is_some_and(|(from, to)| (from..to).contains(&l.hook[0])) {
                l.push = l.push.max(0.55);
                l.flare = 1.0;
            }
            l.flare = (l.flare - dt * 0.6).max(0.0);
            if now.beat {
                l.push += 0.02 * (1.0 + i as f32 * 0.2);
            }
            let rest = [l.hook[0], l.hook[1] + l.string];
            if let Some(p) = fresh.nearest(rest) {
                let d = (p.pos[0] - rest[0]).hypot(p.pos[1] - rest[1]);
                let near = 0.2 + 0.4 * (-d / (short * 0.4)).exp();
                l.push = l.push.max(near);
            }
            let aim = LEAN * drawn(&lamps, rest, short);
            l.lean += (aim - l.lean) * unit(dt * 1.5);
            l.push = (l.push * (1.0 - DAMP * dt) + 0.02 * breeze * dt).min(0.8);
            l.phase = (l.phase + l.rate * dt).rem_euclid(TAU);
        }
    }

    /// Works out the light every lantern throws, cut off by what stands in its way, on the
    /// grid.
    fn shine(&mut self, flicker: &[f32], tint: [f32; 3]) {
        let reach = self.width.min(self.height) as f32 * GLOW_REACH;
        self.pool.clear();
        for (l, flicker) in self.hung.iter_mut().zip(flicker) {
            let at = l.at();
            // It hangs in front of whatever is behind it.
            let height = self.occ.sample(at[0], at[1]) + OFF_WALL;
            let sun = Sun::At { at, height };
            lit_map(&self.occ, sun, CELL, reach * 2.3, &mut l.lit);
            soften(&mut l.lit, &mut self.spare);
            soften(&mut l.lit, &mut self.spare);
            let across = l.lit.width.max(1) as usize;
            self.pool.resize(l.lit.data.len(), [0.0; 3]);
            let colour = tinted(l.paper, tint, 0.6);
            let bright = flicker * l.size * (1.0 + 0.6 * l.flare);
            for (i, (sum, lit)) in self.pool.iter_mut().zip(&l.lit.data).enumerate() {
                if *lit <= 0.0 {
                    continue;
                }
                let x = ((i % across) as f32 + 0.5) * CELL as f32 - at[0];
                let y = ((i / across) as f32 + 0.5) * CELL as f32 - at[1];
                let far = (x * x + y * y) / (reach * reach);
                // Nothing left of it where its shadows stop being worked out.
                let k = (-far * 1.3).exp() * unit(1.0 - far / 5.0) * lit * bright;
                for (s, c) in sum.iter_mut().zip(colour) {
                    *s += c * k;
                }
            }
        }
    }

    /// Draws the pools of light.
    fn draw_light(&self, out: &mut Rgba, fields: &RoomFields, strength: f32) {
        let (w, h) = (self.width, self.height);
        let (across, down) = (w.div_ceil(CELL) as usize, h.div_ceil(CELL) as usize);
        if self.pool.len() != across * down {
            return;
        }
        let size = CELL as f32;
        for y in 0..h {
            // Between the middles of the cells above and below.
            let v = ((y as f32 + 0.5) / size - 0.5).max(0.0);
            let row = (v as usize).min(down - 1);
            let (top, bottom) = (row * across, (row + 1).min(down - 1) * across);
            let ty = v - row as f32;
            for x in 0..w {
                let u = ((x as f32 + 0.5) / size - 0.5).max(0.0);
                let c = (u as usize).min(across - 1);
                let next = (c + 1).min(across - 1);
                let tx = u - c as f32;
                let above = mix(self.pool[top + c], self.pool[top + next], tx);
                let below = mix(self.pool[bottom + c], self.pool[bottom + next], tx);
                let sum = mix(above, below, ty);
                let most = sum[0].max(sum[1]).max(sum[2]);
                if most <= 0.006 {
                    continue;
                }
                // The real edges near a lantern catch its light.
                let edge = if fields.edge_dt.data[(y * w + x) as usize] < 1.0 {
                    1.6
                } else {
                    1.0
                };
                // Pools add up softly, never to a flat patch.
                let a = unit(strength * edge * most / (0.75 + most));
                let lit = light::tint(sum.map(|c| c / most), a, 0.0);
                light::blend(out, i64::from(x), i64::from(y), lit);
            }
        }
    }

    /// Each lantern on its string: ribbed paper glowing from inside, white-hot at the flame,
    /// a dark cap and foot, and a tassel.
    fn draw_lanterns(&self, out: &mut Rgba, tint: [f32; 3], strength: f32, flicker: &[f32]) {
        let short = self.width.min(self.height) as f32;
        for (l, flicker) in self.hung.iter().zip(flicker) {
            let rgb = tinted(l.paper, tint, 0.6);
            let (rx, ry) = (
                (short * 0.046 * l.size).max(2.5),
                (short * 0.056 * l.size).max(3.0),
            );
            let bob = l.at();
            // It hangs along its string: down, and across.
            let down = [
                (bob[0] - l.hook[0]) / l.string,
                (bob[1] - l.hook[1]) / l.string,
            ];
            let along = |k: f32| [bob[0] + down[0] * k, bob[1] + down[1] * k];
            let line = |out: &mut Rgba, a: [f32; 2], b: [f32; 2], wide: f64, light: f32| {
                light::segment(out, v2(a), v2(b), wide + 1.0, true, |d, _| {
                    light::tint(rgb, light * light::disc(d, wide), 0.2)
                });
            };
            line(out, l.hook, along(-ry), 0.7, 0.8 * strength);
            line(out, along(ry), along(ry * 1.55), 1.0, 0.8 * strength);
            line(out, along(ry * 1.55), along(ry * 1.9), 1.8, 0.9 * strength);
            let a = unit(1.25 * strength * flicker * (1.0 + 0.4 * l.flare));
            light::radial(out, v2(bob), f64::from(rx.max(ry)) + 1.5, |_, o| {
                let (ox, oy) = (o.x as f32, o.y as f32);
                let v = (ox * down[0] + oy * down[1]) / ry;
                let u = (ox * down[1] - oy * down[0]) / rx;
                let e = u * u + v * v;
                let inside = unit((1.0 - e) * rx * 0.5 + 0.5);
                if inside <= 0.0 {
                    return [0.0; 4];
                }
                if v.abs() > 0.88 {
                    // The cap and the foot: wood, hardly lit.
                    return light::tint(rgb, 0.35 * a * inside, 0.0);
                }
                // The flame a little below the middle; the ribs a little darker.
                let flame = (-(u * u * 3.2 + (v - 0.15) * (v - 0.15) * 2.6)).exp();
                let rib = 0.8 + 0.2 * (v * 15.0).cos();
                let paper = (0.62 + 0.5 * flame) * rib;
                light::tint(rgb, a * unit(paper) * inside, 1.1 * flame * flame)
            });
        }
    }
}

impl Wonder for Lanterns {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.hung.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        self.fade.step(dt, true);
        self.swing(drive, dt);
        let t = drive.clock() as f32;
        let mut flicker = [1.0f32; MOST];
        for (k, bright) in flicker.iter_mut().enumerate() {
            *bright = 0.85 + 0.15 * noise(t * 5.0, k as f32 * 3.1, self.seed);
        }
        let flicker = &flicker[..self.hung.len()];
        self.shine(flicker, drive.rgb());
        self.draw_light(out, fields, drive.strength());
        self.draw_lanterns(out, drive.rgb(), drive.strength(), flicker);
        finish_glowing_faded(out, fields, drive, &mut self.bloom, 1.0, &self.fade);
    }
}

#[cfg(test)]
#[path = "lanterns_tests.rs"]
mod tests;
