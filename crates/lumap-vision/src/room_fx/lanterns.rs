//! Hanging lanterns: paper lanterns hang on strings from the undersides of the room's real
//! shelves and sway. Each throws a warm pool of light on the wall round it that falls off
//! with distance, lights up the edges near it, and is cut off by what stands in its way: the
//! shelf it hangs from keeps its light off the wall above, and anything standing off the wall
//! throws a shadow that swings as the lantern swings.
//!
//! They sway gently on their own. A beat pushes them, a trigger sets them all
//! swinging, and the push dies away over a few seconds. With no shelf to hang from they hang
//! from the first edge down from the top of the picture.
//!
//! Located controllers draw the lanterns: each leans toward every one of them, the harder the
//! nearer it is, and one whose trigger is pulled pushes the lanterns near it the hardest.

use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{finish, hash01, lit_map, noise, occluders, Moments, Pulls, Sun, Wonder};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::{Field, RoomFields};
use lumap_core::geom::Vec2;
use std::f32::consts::TAU;

/// The most lanterns hung.
pub const MOST: usize = 4;
/// The shadow grid's cells, in pixels.
const CELL: u32 = 8;
/// How far a lantern hangs off the wall, in relief.
const OFF_WALL: f32 = 0.25;
/// How far a lantern's light reaches, as a share of the frame's shorter side.
const GLOW_REACH: f32 = 0.3;
/// How far a swing dies away in a second.
const DAMP: f32 = 0.12;
/// How far a lantern sways on its own, in radians.
const SWAY: f32 = 0.06;
/// How far a controller can make a lantern lean, in radians.
const LEAN: f32 = 0.7;
/// The colour of a lantern's light.
const GLOW: [f32; 3] = [1.0, 0.62, 0.28];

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
    pool: Vec<f32>,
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
        let ts: &[f32] = if r.length() > w as f32 * 0.25 {
            &[0.3, 0.7]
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
                    string: short * (0.12 + 0.1 * hash01(i, 1, seed)),
                    rate: TAU / (3.5 + 2.0 * hash01(i, 2, seed)),
                    phase: TAU * hash01(i, 3, seed),
                    push: 0.0,
                    lean: 0.0,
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
        for (i, l) in self.hung.iter_mut().enumerate() {
            if now.beat {
                l.push += 0.02 * (1.0 + i as f32 * 0.2);
            }
            let rest = [l.hook[0], l.hook[1] + l.string];
            if now.pulled || !fresh.is_empty() {
                let near = fresh.nearest(rest).map_or(0.45, |p| {
                    let d = (p.pos[0] - rest[0]).hypot(p.pos[1] - rest[1]);
                    0.2 + 0.4 * (-d / (short * 0.4)).exp()
                });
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
    fn shine(&mut self, flicker: &[f32]) {
        let reach = self.width.min(self.height) as f32 * GLOW_REACH;
        self.pool.clear();
        for (l, flicker) in self.hung.iter_mut().zip(flicker) {
            let at = l.at();
            // It hangs in front of whatever is behind it.
            let height = self.occ.sample(at[0], at[1]) + OFF_WALL;
            lit_map(
                &self.occ,
                Sun::At { at, height },
                CELL,
                reach * 2.0,
                &mut l.lit,
            );
            let across = l.lit.width.max(1) as usize;
            self.pool.resize(l.lit.data.len(), 0.0);
            for (i, (sum, lit)) in self.pool.iter_mut().zip(&l.lit.data).enumerate() {
                if *lit <= 0.0 {
                    continue;
                }
                let x = ((i % across) as f32 + 0.5) * CELL as f32 - at[0];
                let y = ((i / across) as f32 + 0.5) * CELL as f32 - at[1];
                *sum += (-(x * x + y * y) / (reach * reach)).exp() * lit * flicker;
            }
        }
    }

    /// Draws the pools of light.
    fn draw_light(&self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        let rgb = tinted(GLOW, drive.rgb(), 0.6);
        let strength = drive.strength();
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
                let above = self.pool[top + c] * (1.0 - tx) + self.pool[top + next] * tx;
                let below = self.pool[bottom + c] * (1.0 - tx) + self.pool[bottom + next] * tx;
                let sum = above * (1.0 - ty) + below * ty;
                if sum <= 0.004 {
                    continue;
                }
                // The real edges near a lantern catch its light.
                let edge = if fields.edge_dt.data[(y * w + x) as usize] < 1.0 {
                    0.45
                } else {
                    0.0
                };
                // Two pools add up softly, never to a flat patch.
                let a = strength * (sum / (0.6 + sum)) * (0.75 + edge);
                light::blend(
                    out,
                    i64::from(x),
                    i64::from(y),
                    light::tint(rgb, unit(a), 0.0),
                );
            }
        }
    }

    /// Each lantern and its string.
    fn draw_lanterns(&self, out: &mut Rgba, drive: &Drive<'_>, flicker: &[f32]) {
        let short = self.width.min(self.height) as f32;
        let rgb = tinted(GLOW, drive.rgb(), 0.6);
        let strength = drive.strength();
        let (rx, ry) = ((short * 0.025).max(2.0), (short * 0.035).max(2.5));
        for (k, l) in self.hung.iter().enumerate() {
            let bob = l.at();
            let top = [
                bob[0] + (l.hook[0] - bob[0]) * ry / l.string,
                bob[1] + (l.hook[1] - bob[1]) * ry / l.string,
            ];
            light::segment(
                out,
                Vec2::new(f64::from(l.hook[0]), f64::from(l.hook[1])),
                Vec2::new(f64::from(top[0]), f64::from(top[1])),
                1.0,
                true,
                |d, _| light::tint(rgb, 0.9 * strength * light::glow(d, 0.5), 0.0),
            );
            let a = unit(strength * flicker[k]);
            let centre = Vec2::new(f64::from(bob[0]), f64::from(bob[1]));
            light::radial(out, centre, f64::from(ry) + 1.5, |_, o| {
                let e = (o.x as f32 / rx).powi(2) + (o.y as f32 / ry).powi(2);
                if e > 1.0 {
                    return [0.0; 4];
                }
                // Paper between the ribs glows; the ribs are a little darker.
                let rib = 0.75 + 0.25 * (o.y as f32 / ry * 6.0).cos().abs();
                light::tint(rgb, a * rib * (1.0 - e * 0.4), 0.45 * (1.0 - e))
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
        self.swing(drive, dt);
        let t = drive.clock() as f32;
        let mut flicker = [1.0f32; MOST];
        for (k, bright) in flicker.iter_mut().enumerate() {
            *bright = 0.85 + 0.15 * noise(t * 5.0, k as f32 * 3.1, self.seed);
        }
        let flicker = &flicker[..self.hung.len()];
        self.shine(flicker);
        self.draw_light(out, fields, drive);
        self.draw_lanterns(out, drive, flicker);
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "lanterns_tests.rs"]
mod tests;
