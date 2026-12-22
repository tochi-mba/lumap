//! Thunderstorm: a storm outside a room lit only by its lightning. Most of the time the room
//! is dark but for faint moonlight on its edges and, now and then, sheet lightning far off
//! that only the back of the room catches. Then lightning strikes: the flash runs through
//! the room from front to back (what stands furthest off the wall lights first, the wall
//! behind it last), comes a second time fainter, throws every real thing's shadow hard
//! across the wall away from the strike, and leaves the room's edges burnt on the eye in
//! violet, fading.
//!
//! With controllers located, lightning strikes them, one after another, a pulled trigger
//! first: a bolt comes down from the top of the picture onto the controller, and every
//! shadow is thrown away from it.
//!
//! How far forward each pixel is comes from the scan once (its relief, its depth steps, and
//! its edges where it saw no relief); a strike's shadows are worked out once, when it falls.

use super::light_kit::{fits, tinted, unit, Drive, Rng};
use super::wonder_kit::{finish, hash01, lit_at, lit_map, noise, occluders, Moments, Sun, Wonder};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::{Field, RoomFields};
use lumap_core::geom::Vec2;

/// Seconds the flash takes to run from the front of the room to the back.
const SWEEP: f32 = 0.35;
/// Seconds a strike lasts, after-image and all.
const STRIKE: f32 = 4.0;
/// The shadow grid's cells, in pixels.
const CELL: u32 = 3;
/// The colour of lightning.
const BOLT: [f32; 3] = [0.82, 0.9, 1.0];
/// The colour of the after-image.
const AFTER: [f32; 3] = [0.55, 0.3, 1.0];

/// One strike: how long ago it fell, and its two flashes (when after it and how bright).
#[derive(Debug, Clone, Copy)]
struct Strike {
    age: f32,
    flickers: [(f32, f32); 2],
    /// The controller it hit, in pixels.
    hit: Option<[f32; 2]>,
    /// What gives its bolt its shape.
    shape: u32,
}

/// A storm lighting a room. Made once per scan.
#[derive(Debug, Clone)]
pub struct Thunderstorm {
    width: u32,
    height: u32,
    /// How far forward each pixel stands, 0 (the wall) to 1 (the front of the room).
    depth: Vec<f32>,
    /// The pixels on an edge or a depth step.
    lines: Vec<u32>,
    occ: Field,
    /// How much of the current strike's light reaches each cell.
    lit: Field,
    strike: Option<Strike>,
    /// How many have fallen: whose turn it is to be struck.
    strikes: usize,
    /// Seconds since the last strike ended, and how long until the next comes by itself.
    since: f32,
    wait: f32,
    /// Seconds into the current far-off flicker of sheet lightning, if one is showing.
    sheet: Option<f32>,
    clock: f32,
    rng: Rng,
    moments: Moments,
    seed: u32,
}

impl Thunderstorm {
    /// The storm over `fields`, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut out = Self {
            width: w,
            height: h,
            depth: Vec::new(),
            lines: Vec::new(),
            occ: Field::new(w, h),
            lit: Field::default(),
            strike: None,
            strikes: 0,
            since: 0.0,
            wait: 14.0,
            sheet: None,
            clock: 0.0,
            rng: Rng::new(seed),
            moments: Moments::default(),
            seed,
        };
        if !fits(fields, w, h) {
            return out;
        }
        out.occ = occluders(fields);
        let top = out.occ.max().max(0.05);
        let n = w as usize * h as usize;
        out.depth = (0..n)
            .map(|i| {
                let relief = out.occ.data[i] / top;
                let step = fields.steps_proj.data[i] * 0.6;
                let edge = 0.45 * (-fields.edge_dt.data[i] / 2.0).exp();
                unit(relief.max(step).max(edge))
            })
            .collect();
        out.lines = (0..n as u32)
            .filter(|&i| {
                fields.edge_dt.data[i as usize] < 0.75 || fields.steps_proj.data[i as usize] > 0.5
            })
            .collect();
        out
    }

    /// Whether lightning is striking now.
    #[must_use]
    pub fn striking(&self) -> bool {
        self.strike.is_some()
    }

    /// Lets lightning fall: on the controller whose turn it is, else outside, to a side picked
    /// at random; and works out its shadows.
    fn strike_now(&mut self, drive: &Drive<'_>) {
        let side = if self.rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let angle = -std::f32::consts::FRAC_PI_2 + side * (0.4 + 0.6 * self.rng.unit());
        let dir = [angle.cos(), angle.sin()];
        let short = self.width.min(self.height).max(1) as f32;
        let lamps = drive.lamps.within(self.width, self.height);
        let hit = lamps.whose_turn(self.strikes).map(|l| l.pos);
        let sun = match hit {
            Some(at) => Sun::At { at, height: 1.0 },
            None => Sun::Toward {
                dir,
                rise: 0.35f32.tan() / (short * 0.12),
            },
        };
        // A strike in the picture lights all of it.
        let reach = match sun {
            Sun::At { .. } => (self.width + self.height) as f32,
            Sun::Toward { .. } => short * 0.7,
        };
        lit_map(&self.occ, sun, CELL, reach, &mut self.lit);
        // Two flashes and no more, well apart: a whole wall must never flash three times in a
        // second (the photosensitivity limit).
        let flickers = [
            (0.0, 1.0),
            (0.5 + 0.3 * self.rng.unit(), 0.5 + 0.3 * self.rng.unit()),
        ];
        self.strikes = self.strikes.wrapping_add(1);
        self.strike = Some(Strike {
            age: 0.0,
            flickers,
            hit,
            shape: self.rng.bits(),
        });
    }

    /// Moves the storm on by `dt`: strikes, sheet lightning, quiet.
    fn advance(&mut self, drive: &Drive<'_>, dt: f32) {
        let now = self.moments.read(drive);
        self.clock += dt;
        self.since += dt;
        match &mut self.strike {
            Some(s) if s.age + dt > STRIKE => {
                self.strike = None;
                self.since = 0.0;
                self.wait = 40.0 + 70.0 * self.rng.unit();
            }
            Some(s) => s.age += dt,
            None if now.pulled || self.since > self.wait || (now.loud && self.since > 15.0) => {
                self.strike_now(drive);
            }
            None => {}
        }
        self.sheet = match self.sheet {
            Some(a) if a + dt < 0.25 => Some(a + dt),
            Some(_) => None,
            None => {
                // About every ten seconds, on a slot of the clock the seed picks.
                let slot = (self.clock / 2.0) as u32;
                let fresh = (self.clock - dt) / 2.0 < slot as f32;
                (fresh && self.strike.is_none() && hash01(slot, 11, self.seed) < 0.2).then_some(0.0)
            }
        };
    }

    /// How bright the flash is at depth `z`, `age` seconds into the strike.
    fn flash(strike: &Strike, z: f32) -> f32 {
        let mut b = 0.0f32;
        for &(at, power) in &strike.flickers {
            let tau = strike.age - at;
            if !(0.0..0.8).contains(&tau) {
                continue;
            }
            let front = 1.0 - tau / SWEEP;
            let crest = (-((z - front) / 0.15).powi(2)).exp();
            // Once the front has passed, the room stays lit a moment.
            let fill = if z > front {
                0.55 * (-tau * 7.0).exp()
            } else {
                0.0
            };
            b = b.max(power * crest.max(fill));
        }
        b
    }
}

/// The bolt of `strike` down onto the controller it hit, from the top of the picture, crooked
/// and lit with each of its flashes.
fn draw_bolt(out: &mut Rgba, strike: &Strike, short: f32, (rgb, strength): ([f32; 3], f32)) {
    const JOINTS: u32 = 28;
    let Some(hit) = strike.hit else { return };
    let light = strike
        .flickers
        .iter()
        .map(|(at, power)| (strike.age - at, power))
        .filter(|(tau, _)| (0.0..0.4).contains(tau))
        .map(|(tau, power)| power * (-tau * 9.0).exp())
        .fold(0.0, f32::max);
    if light < 0.02 {
        return;
    }
    let a = unit(light * strength);
    let joint = |k: u32| {
        let down = k as f32 / JOINTS as f32;
        // Crooked at the top, straight onto the controller at the end.
        let bends = noise(down * 6.0, 0.5, strike.shape) - 0.5;
        let kinks = hash01(k, 5, strike.shape) - 0.5;
        let off = short * (1.0 - down) * (0.5 * bends + 0.07 * kinks);
        [hit[0] + off, hit[1] * down]
    };
    for k in 0..JOINTS {
        let (p, q) = (joint(k), joint(k + 1));
        light::segment(
            out,
            Vec2::new(f64::from(p[0]), f64::from(p[1])),
            Vec2::new(f64::from(q[0]), f64::from(q[1])),
            9.0,
            true,
            |d, _| {
                let core = light::disc(d, 1.6);
                let halo = 0.45 * light::glow(d, 3.5);
                light::tint(rgb, a * core.max(halo), 0.8 * core)
            },
        );
    }
}

impl Wonder for Thunderstorm {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.depth.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        self.advance(drive, dt);
        let strength = drive.strength();
        let bolt = tinted(BOLT, drive.rgb(), 0.5);
        let after = tinted(AFTER, drive.rgb(), 0.3);
        if let Some(strike) = self.strike {
            if strike.age < 1.6 {
                for y in 0..h {
                    for x in 0..w {
                        let i = (y * w + x) as usize;
                        let b = Self::flash(&strike, self.depth[i]);
                        if b < 0.01 {
                            continue;
                        }
                        let shade = 0.2 + 0.8 * lit_at(&self.lit, CELL, x, y);
                        let a = unit(b * shade * strength);
                        light::blend(
                            out,
                            i64::from(x),
                            i64::from(y),
                            light::tint(bolt, a, b * 0.5),
                        );
                    }
                }
            }
        }
        if let Some(strike) = &self.strike {
            draw_bolt(out, strike, w.min(h) as f32, (bolt, strength));
        }
        if let Some(a) = self.sheet {
            // Far off: only the back of the room catches it.
            let b = 0.1 * (1.0 - a / 0.25);
            for (i, z) in self.depth.iter().enumerate() {
                if *z < 0.3 {
                    let (x, y) = (i as u32 % w, i as u32 / w);
                    let a = unit(b * (1.0 - z / 0.3) * strength);
                    light::blend(out, i64::from(x), i64::from(y), light::tint(bolt, a, 0.0));
                }
            }
        }
        // Moonlight on the edges, and the after-image a strike burns on them.
        let burn = self.strike.map_or(0.0, |s| {
            if s.age > 0.3 {
                (-(s.age - 0.3) / 1.2).exp()
            } else {
                0.0
            }
        });
        for &i in &self.lines {
            let (x, y) = (i % w, i / w);
            let (colour, a) = if burn > 0.04 {
                (after, 0.5 * burn)
            } else {
                (bolt, 0.05)
            };
            light::blend(
                out,
                i64::from(x),
                i64::from(y),
                light::tint(colour, unit(a * strength), 0.0),
            );
        }
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "thunderstorm_tests.rs"]
mod tests;
