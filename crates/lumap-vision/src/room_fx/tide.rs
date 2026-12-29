//! Rising tide: the room fills with glowing water from the floor up. Its surface climbs every
//! real edge it meets (a meniscus that hugs the outline of each thing it reaches) under a
//! crest of foam, light falls through it in slanting shafts and plays on the wall in two
//! nets, one near and one deep, the room's lines waver as if seen through water, and bubbles
//! rise off the submerged ledges. When the tide goes out each shelf it covered keeps a puddle
//! that drips off its ends until it drains.
//!
//! Low tide laps at the bottom of the picture for some seconds; then, by itself, on a loud
//! beat or when a trigger is pulled, it floods up the wall (as high as the intensity says),
//! and while it is high something swims past: a school of small fish, or one great whale.
//! Every located controller is a moon: the water heaps up under it, and follows it along the
//! wall.

#![allow(clippy::decimal_bitwise_operands)]
#![allow(clippy::verbose_bit_mask, clippy::decimal_literal_representation)]
mod swimmers;

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{
    ease, finish, finish_glowing_faded, hash01, mix, noise, v2, Moments, Wonder,
};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Rail, RoomFields};

/// How much of the picture's height low tide covers.
pub const LOW: f32 = 0.07;
/// Seconds of low tide between two floods: this, and up to this much more.
const REST: f32 = 6.0;
const REST_MORE: f32 = 6.0;
/// The first flood comes this long after the effect starts.
const FIRST_FLOOD: f32 = 4.0;
/// How long a flood takes to come in, stays, and goes out, in seconds.
const RISE: f32 = 7.0;
const HOLD: f32 = 13.0;
const FALL: f32 = 9.0;
/// How long a puddle on a shelf takes to drain, in seconds.
const DRAIN: f32 = 9.0;
/// How wide the pattern of light on the wall is before it repeats, in its own pixels.
const NET: usize = 256;
/// How high the water heaps up under a controller, and how wide, as shares of the frame's
/// shorter side.
const HEAP: f32 = 0.14;
const HEAP_WIDE: f32 = 0.16;
/// The colour of the water.
const WATER: [f32; 3] = [0.03, 0.42, 0.95];
/// The colour of the light in it, and of foam.
const GLEAM: [f32; 3] = [0.2, 1.0, 0.92];
const FOAM: [f32; 3] = [0.82, 1.0, 1.0];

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
    /// Seconds of low tide left before the next flood.
    rest: f32,
    /// How many floods have begun.
    floods: u32,
    /// How high the water stands, as a share of the picture's height.
    level: f32,
    /// The water's surface in every column, in pixels from the top (reused each frame).
    surface: Vec<f32>,
    /// How far the controllers have heaped the water up in every column, in pixels.
    heaped: Vec<f32>,
    /// How far the water shifts the room's lines down in every column (reused each frame).
    columns: Vec<f32>,
    /// How bright each shaft of light is, by where it comes through the surface (reused).
    shafts: Vec<f32>,
    /// The net of light the surface throws, [`NET`] by [`NET`], meeting itself at its sides.
    net: Vec<f32>,
    moments: Moments,
    bloom: Bloom,
    fade: FadeEnvelope,
    seed: u32,
}

/// The net of light a rippled surface throws on what lies under it: bright where two cells of
/// an uneven honeycomb meet, and it goes on over its own sides.
fn net_of_light(seed: u32) -> Vec<f32> {
    const CELLS: i32 = 6;
    let size = NET as f32 / CELLS as f32;
    let middle = |cx: i32, cy: i32| {
        let (hx, hy) = (cx.rem_euclid(CELLS) as u32, cy.rem_euclid(CELLS) as u32);
        [
            (cx as f32 + 0.1 + 0.8 * hash01(hx, hy, seed ^ 21)) * size,
            (cy as f32 + 0.1 + 0.8 * hash01(hx, hy, seed ^ 22)) * size,
        ]
    };
    (0..NET * NET)
        .map(|i| {
            let (x, y) = ((i % NET) as f32, (i / NET) as f32);
            let (cx, cy) = ((x / size) as i32, (y / size) as i32);
            let (mut first, mut second) = (f32::MAX, f32::MAX);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let m = middle(cx + dx, cy + dy);
                    let d = (m[0] - x).hypot(m[1] - y);
                    if d < first {
                        second = first;
                        first = d;
                    } else {
                        second = second.min(d);
                    }
                }
            }
            (-(second - first) / 6.0).exp()
        })
        .collect()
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
            rest: FIRST_FLOOD,
            floods: 0,
            level: LOW,
            surface: Vec::new(),
            heaped: vec![0.0; fields.width as usize],
            columns: Vec::new(),
            shafts: Vec::new(),
            net: net_of_light(seed),
            moments: Moments::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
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
        if self.flood.is_none() {
            self.rest -= dt;
            if self.rest <= 0.0 || now.pulled || now.loud {
                self.flood = Some(0.0);
                self.floods = self.floods.wrapping_add(1);
            }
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
                    self.rest = REST + REST_MORE * hash01(self.floods, 77, self.seed);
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
        self.columns
            .extend((0..w).map(|x| 1.6 * ((x as f32 + 0.5) * 0.17 + t * 1.7).cos()));
        // The shafts slant: one column of the picture meets them further along as it goes down.
        self.shafts.clear();
        let wide = short * 0.11;
        self.shafts.extend((0..w + w / 2 + self.height).map(|s| {
            let n = noise(s as f32 / wide + t * 0.12, t * 0.35, self.seed ^ 31);
            let fine = noise(s as f32 / wide * 3.1 - t * 0.2, t * 0.5, self.seed ^ 32);
            unit((0.7 * n + 0.3 * fine - 0.42) * 3.2)
        }));
    }

    /// The net of light at `(x, y)`, in its own pixels.
    #[inline]
    fn net_at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x as i32 as usize % NET, y as i32 as usize % NET);
        self.net[y * NET + x]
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

    /// The water body, the light in it, its foam and the room's lines wavering under it.
    fn draw_water(&self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>, t: f32) {
        let (w, h) = (self.width, self.height);
        let short = w.min(h).max(1) as f32;
        let px = short / 360.0;
        let (lift, reach) = (short * 0.04, short * 0.02);
        let foam_w = (2.0 + 2.5 * drive.hit()) * px.max(0.6);
        let strength = drive.strength();
        let water = tinted(WATER, drive.rgb(), 0.5);
        let gleam = tinted(GLEAM, drive.rgb(), 0.5);
        let top = self.surface.iter().copied().fold(f32::MAX, f32::min) - lift - 1.0;
        // The two nets: how large each is drawn, and how two copies of it slide over each
        // other, so the pattern is never the same twice.
        let (near, deep) = (0.95 / px.max(0.2), 1.9 / px.max(0.2));
        let far = 4096.0;
        for y in top.max(0.0) as u32..h {
            let fy = y as f32 + 0.5;
            // What depends on the row alone.
            let sway = 7.0 * (fy * 0.021 / px.max(0.2) + t * 0.6).sin();
            let shift_x = 2.0 * (fy * 0.21 + t * 2.0).sin();
            for x in 0..w {
                let i = (y * w + x) as usize;
                let edge = fields.edge_dt.data[i];
                // The surface climbs every edge it meets.
                let climb = if edge < reach * 6.0 {
                    lift * (-edge / reach).exp()
                } else {
                    0.0
                };
                let d = fy - (self.surface[x as usize] - climb);
                if d < 0.0 {
                    continue;
                }
                let fx = x as f32 + 0.5;
                let down = unit(d / (h as f32 * 0.75));
                let foam = unit(1.4 - d / foam_w) + 0.45 * (-d / (foam_w * 3.0)).exp();
                // Two copies of a net: light where both are bright.
                let (u, v) = (fx * near + sway + far, fy * near * 1.25 + far);
                let a1 = self.net_at(u + t * 13.0, v - t * 7.0);
                let a2 = self.net_at(v * 0.83 - t * 9.0, u * 0.83 + t * 5.0);
                let (u, v) = (fx * deep - sway + far, fy * deep * 1.25 + far);
                let b1 = self.net_at(u - t * 11.0, v + t * 6.0);
                let b2 = self.net_at(v * 0.9 + t * 8.0, u * 0.9 - t * 7.0);
                let net = (a1 * a2).sqrt() * (1.0 - 0.45 * down);
                let net = net + 0.5 * (b1 * b2).sqrt() * down;
                let shaft = self
                    .shafts
                    .get((fx + d * 0.55) as usize)
                    .map_or(0.0, |s| s * (1.0 - down).powi(2));
                // The room's lines, seen through moving water.
                let shift_y = self.columns.get(x as usize).copied().unwrap_or(0.0);
                let e = fields.edge_dt.sample(fx + shift_x, fy + shift_y);
                let line = if e < 5.0 { (-e * e * 0.35).exp() } else { 0.0 };
                let light = unit(1.15 * net + 0.4 * shaft).max(0.85 * line);
                let body = 0.42 - 0.2 * down;
                let a = unit(strength * (body + light + foam));
                let mut rgb = mix(water, gleam, unit(light * 1.3));
                let white = unit(foam + (light - 0.6) * 0.8);
                rgb = mix(rgb, FOAM, white);
                light::blend(out, i64::from(x), i64::from(y), light::tint(rgb, a, 0.0));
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
                for s in 0..7u32 {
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
                    let size = (short * 0.008 * (0.6 + 0.8 * hash01(slot, s, 5))).max(1.4);
                    light::radial(out, v2([x, y]), f64::from(size) + 1.5, |d, o| {
                        let ring = unit(1.4 - (d as f32 - size).abs());
                        let glint = (o.x as f32 + size * 0.4).hypot(o.y as f32 + size * 0.4);
                        let lit = ring.max(unit(size * 0.45 - glint));
                        light::tint(FOAM, lit * a, 0.3)
                    });
                }
                continue;
            }
            let wet = self.wet[k];
            if wet <= 0.02 {
                continue;
            }
            // The puddle: a strip of water standing on the shelf.
            let deep = 1.0 + (short * 0.012).max(2.0) * wet;
            let a = unit(strength * wet * 1.1);
            let (pa, pb) = (rail.a, rail.b);
            light::segment(
                out,
                v2([pa[0], pa[1] - deep * 0.5]),
                v2([pb[0], pb[1] - deep * 0.5]),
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
                let size = f64::from((short * 0.006).max(1.1));
                light::radial(out, v2([end[0], y]), size + 1.0, |d, _| {
                    light::tint(FOAM, light::disc(d, size) * strength * unit(wet * 2.0), 0.0)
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
        self.fade.step(dt, true);
        let t = drive.clock() as f32;
        self.advance(drive, dt);
        self.heap(drive, dt);
        let swell = unit(drive.audio) + if self.flooding() { 0.3 } else { 0.0 };
        self.shape_surface(t, swell);
        self.settle_puddles(dt);
        self.draw_water(out, fields, drive, t);
        if let Some(age) = self.flood {
            // Once the water stands high, across the picture before it goes out again.
            let k = (age - RISE * 0.75) / (HOLD + RISE * 0.25);
            if (0.0..1.0).contains(&k) {
                let ink = (
                    tinted(GLEAM, drive.rgb(), 0.5),
                    unit(1.2 * drive.strength()),
                );
                swimmers::draw(out, &self.surface, (self.floods, k, t, self.seed), ink);
            }
        }
        self.draw_ledges(out, drive, t);
        finish_glowing_faded(out, fields, drive, &mut self.bloom, 0.7, &self.fade);
        super::fx_kit::clip_unreached(out, fields, drive.respect_clutter);
    }
}

#[cfg(test)]
#[path = "tide_tests.rs"]
mod tests;
