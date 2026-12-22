//! Rising tide: the room fills with water from the floor up. Its surface climbs every real
//! edge it meets (a meniscus that hugs the outline of each thing it reaches), the room's
//! lines under it waver as if seen through water, bubbles rise off the submerged ledges, and
//! when the tide goes out each shelf it covered keeps a puddle that drips off its ends until
//! it drains.
//!
//! Low tide laps at the bottom of the picture for as long as the show runs; every couple of
//! minutes, on a loud beat or when a trigger is pulled, it floods up the wall (as high as
//! the intensity says), holds, and goes out again. Every located controller is a moon: the
//! water heaps up under it, and follows it along the wall.

use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{ease, finish, hash01, Moments, Wonder};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::{Rail, RoomFields};
use lumap_core::geom::Vec2;

/// How much of the picture's height low tide covers.
pub const LOW: f32 = 0.07;
/// Seconds between floods with nothing to start one sooner.
const FLOOD_EVERY: f32 = 150.0;
/// The first flood comes this long after the effect starts.
const FIRST_FLOOD: f32 = 8.0;
/// How long a flood takes to come in, stays, and goes out, in seconds.
const RISE: f32 = 14.0;
const HOLD: f32 = 18.0;
const FALL: f32 = 26.0;
/// How long a puddle on a shelf takes to drain, in seconds.
const DRAIN: f32 = 20.0;
/// How high the water heaps up under a controller, and how wide, as shares of the frame's
/// shorter side.
const HEAP: f32 = 0.14;
const HEAP_WIDE: f32 = 0.16;
/// The colour of the water.
const WATER: [f32; 3] = [0.1, 0.55, 0.9];
/// The colour of foam.
const FOAM: [f32; 3] = [0.8, 0.95, 1.0];

/// The tide and the puddles it leaves. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Tide {
    width: u32,
    height: u32,
    /// The level ledges and lips, where puddles stand.
    rails: Vec<Rail>,
    /// How much water stands on each rail, 0 to 1.
    wet: Vec<f32>,
    /// How long the current flood has run, in seconds.
    flood: Option<f32>,
    /// Seconds since the last flood ended (or the effect started).
    since: f32,
    /// How high the water stands, as a share of the picture's height.
    level: f32,
    /// The water's surface in every column, in pixels from the top (reused each frame).
    surface: Vec<f32>,
    /// How far the controllers have heaped the water up in every column, in pixels.
    heaped: Vec<f32>,
    /// In every column, the caustics' bend and how far the water shifts the room's lines
    /// down (reused each frame).
    columns: Vec<[f32; 2]>,
    moments: Moments,
    seed: u32,
}

impl Tide {
    /// The tide over `fields`, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let rails: Vec<Rail> = fields
            .anchors
            .rails()
            .filter(|r| r.is_level() && r.length() >= 4.0)
            .copied()
            .collect();
        Self {
            width: fields.width,
            height: fields.height,
            wet: vec![0.0; rails.len()],
            rails,
            flood: None,
            since: FLOOD_EVERY - FIRST_FLOOD,
            level: LOW,
            surface: Vec::new(),
            heaped: vec![0.0; fields.width as usize],
            columns: Vec::new(),
            moments: Moments::default(),
            seed,
        }
    }

    /// How high the water stands now, as a share of the picture's height (0 to 1).
    #[must_use]
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Whether a flood is running.
    #[must_use]
    pub fn flooding(&self) -> bool {
        self.flood.is_some()
    }

    /// How much water stands on each level ledge, 0 to 1.
    #[must_use]
    pub fn puddles(&self) -> &[f32] {
        &self.wet
    }

    /// Moves the tide on by `dt` seconds.
    fn advance(&mut self, drive: &Drive<'_>, dt: f32) {
        let now = self.moments.read(drive);
        self.since += dt;
        if self.flood.is_none()
            && (self.since >= FLOOD_EVERY || now.pulled || (now.loud && self.since > 45.0))
        {
            self.flood = Some(0.0);
        }
        let peak = LOW + 0.25 + 0.45 * unit(drive.intensity);
        self.level = match &mut self.flood {
            Some(age) => {
                *age += dt;
                let a = *age;
                if a < RISE {
                    LOW + (peak - LOW) * ease(0.0, RISE, a)
                } else if a < RISE + HOLD {
                    peak
                } else if a < RISE + HOLD + FALL {
                    peak - (peak - LOW) * ease(RISE + HOLD, RISE + HOLD + FALL, a)
                } else {
                    self.flood = None;
                    self.since = 0.0;
                    LOW
                }
            }
            None => LOW,
        };
    }

    /// Heaps the water up under every controller, a little at a time.
    fn heap(&mut self, drive: &Drive<'_>, dt: f32) {
        let short = self.width.min(self.height).max(1) as f32;
        let lamps = drive.lamps.within(self.width, self.height);
        let k = unit(dt * 1.5);
        for (x, heaped) in self.heaped.iter_mut().enumerate() {
            let pull: f32 = lamps
                .iter()
                .map(|l| {
                    let d = (x as f32 + 0.5 - l.pos[0]) / (short * HEAP_WIDE);
                    (-d * d).exp()
                })
                .sum();
            // Two side by side heap it higher than one, never without end.
            let aim = short * HEAP * pull.min(1.8);
            *heaped += (aim - *heaped) * k;
        }
    }

    /// The surface of the water in every column at time `t`.
    fn shape_surface(&mut self, t: f32, swell: f32) {
        let (w, h) = (self.width, self.height as f32);
        let short = self.width.min(self.height).max(1) as f32;
        let amp = short * (0.006 + 0.02 * swell);
        let base = h * (1.0 - self.level);
        self.surface.clear();
        self.surface
            .extend(self.heaped.iter().enumerate().map(|(x, heaped)| {
                let x = x as f32;
                base - heaped
                    + amp
                        * ((x * 0.07 + t * 1.3).sin()
                            + 0.6 * (x * 0.031 - t * 0.8 + 1.3).sin()
                            + 0.3 * (x * 0.17 + t * 2.1).sin())
            }));
        self.columns.clear();
        self.columns.extend((0..w).map(|x| {
            let fx = x as f32 + 0.5;
            [
                2.0 * (fx * 0.07 + t * 0.5).sin(),
                1.2 * (fx * 0.17 + t * 1.7).cos(),
            ]
        }));
    }

    /// The surface at column `x` (the nearest column's).
    fn surface_at(&self, x: f32) -> f32 {
        let i = (x.max(0.0) as usize).min(self.surface.len().saturating_sub(1));
        self.surface.get(i).copied().unwrap_or(f32::MAX)
    }

    /// Lets the puddles fill under water and drain out of it.
    fn settle_puddles(&mut self, dt: f32) {
        for (k, rail) in self.rails.iter().enumerate() {
            let mid = rail.at(0.5);
            if mid[1] > self.surface_at(mid[0]) + 1.0 {
                self.wet[k] = 1.0;
            } else {
                self.wet[k] = (self.wet[k] - dt / DRAIN).max(0.0);
            }
        }
    }

    /// The water body, its foam and the room's lines wavering under it.
    fn draw_water(&self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>, t: f32) {
        let (w, h) = (self.width, self.height);
        let short = w.min(h).max(1) as f32;
        let (lift, reach) = (short * 0.035, short * 0.02);
        let foam_w = 1.5 + 2.0 * unit(drive.audio);
        let strength = drive.strength();
        let water = tinted(WATER, drive.rgb(), 0.5);
        let top = self.surface.iter().copied().fold(f32::MAX, f32::min) - lift - 1.0;
        let y0 = top.max(0.0) as u32;
        // What depends on the column alone: the caustics' bend and how the water shifts it.
        let columns = self.columns.as_slice();
        for y in y0..h {
            let fy = y as f32 + 0.5;
            // What depends on the row alone.
            let bend = 2.0 * (fy * 0.09 - t * 0.7).sin();
            let shift_x = 1.6 * (fy * 0.21 + t * 2.0).sin();
            for x in 0..w {
                let i = (y * w + x) as usize;
                let near = fields.edge_dt.data[i];
                // The surface climbs every edge it meets.
                let climb = if near < reach * 6.0 {
                    lift * (-near / reach).exp()
                } else {
                    0.0
                };
                let d = fy - (self.surface[x as usize] - climb);
                if d < 0.0 {
                    continue;
                }
                let fx = x as f32 + 0.5;
                let [col_bend, shift_y] = columns.get(x as usize).copied().unwrap_or([0.0; 2]);
                let (colour, a) = if d < foam_w {
                    (FOAM, 0.55 + 0.4 * unit(climb / lift))
                } else {
                    let deep = unit((d - foam_w) / (h as f32 * 0.6));
                    let c1 = (fx * 0.13 + t * 1.1 + bend).sin();
                    let c2 = (fy * 0.11 - t * 0.9 + col_bend).sin();
                    // Bright where the two waves cancel: a net of light, always shifting.
                    let caustic = (1.0 - 0.5 * (c1 + c2).abs()).powi(8);
                    // The room's lines, seen through moving water.
                    let e = fields.edge_dt.sample(fx + shift_x, fy + shift_y);
                    let line = if e < 4.0 { (-e * e * 0.5).exp() } else { 0.0 };
                    let a = 0.16 + 0.22 * deep + 0.3 * caustic + 0.55 * line;
                    (if line > 0.5 { FOAM } else { water }, a)
                };
                let a = unit(a * strength);
                light::blend(out, i64::from(x), i64::from(y), light::tint(colour, a, 0.0));
            }
        }
    }

    /// Bubbles off the submerged ledges, and the puddles and drips the tide leaves behind.
    fn draw_ledges(&self, out: &mut Rgba, drive: &Drive<'_>, t: f32) {
        let short = self.width.min(self.height).max(1) as f32;
        let strength = drive.strength();
        let water = tinted(WATER, drive.rgb(), 0.5);
        for (k, rail) in self.rails.iter().enumerate() {
            let mid = rail.at(0.5);
            let under = mid[1] > self.surface_at(mid[0]) + 1.0;
            if under {
                for s in 0..3u32 {
                    let period = 2.5 + 2.0 * hash01(k as u32, s, self.seed);
                    let clock = t + period * hash01(s, k as u32, self.seed ^ 7);
                    let slot = (clock / period).floor() as u32;
                    let age = clock - slot as f32 * period;
                    let at = rail.at(hash01(slot, s + 16 * k as u32, self.seed));
                    let y = at[1] - 2.0 - age * short * 0.12;
                    let x = at[0] + 1.5 * (age * 6.0 + s as f32).sin();
                    if y < self.surface_at(x) {
                        continue;
                    }
                    let a = strength;
                    light::radial(out, Vec2::new(f64::from(x), f64::from(y)), 2.5, |d, _| {
                        let ring = (1.0 - (d as f32 - 1.4).abs()).max(0.0);
                        light::tint(FOAM, ring * a * 0.8, 0.0)
                    });
                }
                continue;
            }
            let wet = self.wet[k];
            if wet <= 0.02 {
                continue;
            }
            // The puddle: a strip of water standing on the shelf.
            let deep = 1.0 + 2.0 * wet;
            let a = strength * wet * 0.6;
            let (pa, pb) = (rail.a, rail.b);
            light::segment(
                out,
                Vec2::new(f64::from(pa[0]), f64::from(pa[1] - deep * 0.5)),
                Vec2::new(f64::from(pb[0]), f64::from(pb[1] - deep * 0.5)),
                f64::from(deep * 0.5 + 0.5),
                true,
                |_, _| light::tint(water, a, 0.2),
            );
            // Drips off both ends, falling until they meet the water below.
            for (e, end) in [pa, pb].into_iter().enumerate() {
                let period = 0.9 + 0.6 * hash01(k as u32, e as u32, self.seed ^ 3);
                let age = (t + period * e as f32 * 0.5).rem_euclid(period);
                let y = end[1] + 0.5 * short * 1.2 * age * age;
                if y > self.surface_at(end[0]) {
                    continue;
                }
                let c = Vec2::new(f64::from(end[0]), f64::from(y));
                light::radial(out, c, 1.6, |d, _| {
                    light::tint(FOAM, light::disc(d, 1.1) * strength * wet, 0.0)
                });
            }
        }
    }
}

impl Wonder for Tide {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        let t = drive.clock() as f32;
        self.advance(drive, dt);
        self.heap(drive, dt);
        let swell = unit(drive.audio) + if self.flooding() { 0.3 } else { 0.0 };
        self.shape_surface(t, swell);
        self.settle_puddles(dt);
        self.draw_water(out, fields, drive, t);
        self.draw_ledges(out, drive, t);
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "tide_tests.rs"]
mod tests;
