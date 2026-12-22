//! Laser sweep: a sheet of laser light sweeps slowly across the room, one way and then
//! another, like the scanner that measured it. Where the sheet meets something that stands
//! off the wall it hits it sooner, so its line jogs and bends over every real object and
//! shelf exactly as a real laser line would; behind it the room's edges stay outlined for a
//! moment, and what stands off the wall is left as a cloud of points coloured by how far out
//! it stands, fading until the next pass.
//!
//! A pass takes twelve seconds at speed 1 with a rest between; a beat makes the line
//! flare, and a trigger sends a new pass at once. Every located controller holds a laser of
//! its own: an upright line through it in its light bar's colour, bent by all it crosses.

use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{bar_colour, finish, hash01, occluders, Moments, Wonder};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::{Field, RoomFields};

/// Seconds a pass takes to cross the frame.
const PASS: f32 = 12.0;
/// Seconds between passes.
const REST: f32 = 6.0;
/// How far something standing fully off the wall (relief 1) moves the line, as a share of
/// the frame's shorter side.
const BEND: f32 = 0.18;
/// The share of the raised pixels that are points of the cloud.
const CLOUD: f32 = 0.18;
/// The laser's colour.
const LASER: [f32; 3] = [0.25, 1.0, 0.4];
/// The ways a pass runs, in turn: right, down, left, up.
const WAYS: [[f32; 2]; 4] = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];

/// A laser sheet sweeping the room. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct LaserSweep {
    width: u32,
    height: u32,
    /// How far each pixel stands off the wall, for the sheet (the relief and the ledges).
    occ: Field,
    /// The pixels on an edge or a depth step.
    lines: Vec<u32>,
    /// The points of the cloud, and how far each stands off the wall.
    cloud: Vec<(u32, f32)>,
    /// Which pass this is.
    pass: u32,
    /// Seconds since this pass began.
    age: f32,
    /// A beat's flare, dying away.
    flare: f32,
    moments: Moments,
}

impl LaserSweep {
    /// The sweep over `fields`, its cloud seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut out = Self {
            width: w,
            height: h,
            occ: Field::new(w, h),
            lines: Vec::new(),
            cloud: Vec::new(),
            pass: 0,
            age: 0.0,
            flare: 0.0,
            moments: Moments::default(),
        };
        if !fits(fields, w, h) {
            return out;
        }
        out.occ = occluders(fields);
        for i in 0..w as usize * h as usize {
            if fields.edge_dt.data[i] < 0.75 || fields.steps_proj.data[i] > 0.5 {
                out.lines.push(i as u32);
            }
            let r = out.occ.data[i];
            let (x, y) = ((i % w as usize) as u32, (i / w as usize) as u32);
            if r > 0.05 && hash01(x, y, seed) < CLOUD {
                out.cloud.push((i as u32, r));
            }
        }
        out
    }

    /// The way the current pass runs, and how far the sheet has come along it (in pixels,
    /// from where it enters the frame).
    fn sheet(&self) -> ([f32; 2], f32, f32) {
        let way = WAYS[self.pass as usize % WAYS.len()];
        let (w, h) = (self.width as f32, self.height as f32);
        let bend = w.min(h) * BEND;
        let span = if way[0] == 0.0 { h } else { w } + 2.0 * bend;
        let speed = span / PASS;
        // A pass to the left or up starts at the far side: its coordinate along the way is
        // negative over the frame.
        let start = if way[0] < 0.0 {
            -w - bend
        } else if way[1] < 0.0 {
            -h - bend
        } else {
            -bend
        };
        (way, start + self.age * speed, speed)
    }

    /// How many passes have begun.
    #[must_use]
    pub fn passes(&self) -> u32 {
        self.pass
    }

    /// Draws the line of a sheet running `way` that has come `at` far: on each row (or column) the places where the
    /// sheet, moved on by what stands off the wall there, meets it.
    fn draw_line(&self, out: &mut Rgba, way: [f32; 2], at: f32, (rgb, strength): ([f32; 3], f32)) {
        let (w, h) = (self.width, self.height);
        let bend = w.min(h) as f32 * BEND;
        let a0 = strength * (0.85 + 0.15 * self.flare);
        let width = 0.8 + 1.2 * self.flare;
        let across = way[0] != 0.0;
        let (rows, len) = if across { (h, w) } else { (w, h) };
        let sign = if across { way[0] } else { way[1] };
        for r in 0..rows {
            // The pixels along this row the line can be on: from where a flat wall has it
            // back to as far as the most raised thing can bring it.
            let flat = at * sign;
            let (lo, hi) = if sign > 0.0 {
                (flat - bend - 3.0, flat + 3.0)
            } else {
                (flat - 3.0, flat + bend + 3.0)
            };
            let lo = lo.max(0.0) as u32;
            let hi = (hi.max(0.0) as u32).min(len);
            let mut before = 0.0f32;
            for k in lo..hi {
                let (x, y) = if across { (k, r) } else { (r, k) };
                let c = (k as f32 + 0.5) * sign;
                let f = c + bend * self.occ.get(x, y) - at;
                // Where the wall steps out past the sheet between two pixels, the light runs
                // down the side of the step.
                let step = k > lo && f * before < 0.0 && (f - before).abs() > 2.0;
                before = f;
                let g = if step {
                    0.8
                } else if f.abs() > width * 2.0 {
                    continue;
                } else {
                    (-(f / width) * (f / width)).exp()
                };
                if g < 0.02 {
                    continue;
                }
                let a = a0 * g;
                light::blend(
                    out,
                    i64::from(x),
                    i64::from(y),
                    light::tint(rgb, a, g * 0.6),
                );
            }
        }
    }

    /// The edges and the cloud of points the sheet has passed, fading behind it.
    fn draw_wake(&self, out: &mut Rgba, drive: &Drive<'_>, at: f32, speed: f32) {
        let w = self.width;
        let (way, _, _) = self.sheet();
        let bend = w.min(self.height) as f32 * BEND;
        let rgb = tinted(LASER, drive.rgb(), 0.6);
        let strength = drive.strength();
        let fade = 1.5 + 2.5 * unit(drive.intensity);
        let along = |i: u32| {
            let (x, y) = (i % w, i / w);
            let c = (x as f32 + 0.5) * way[0] + (y as f32 + 0.5) * way[1];
            (x, y, c + bend * self.occ.get(x, y))
        };
        for &i in &self.lines {
            let (x, y, c) = along(i);
            let age = (at - c) / speed;
            if age < 0.0 {
                continue;
            }
            let a = strength * 0.7 * (-age / fade).exp();
            if a > 0.004 {
                light::blend(out, i64::from(x), i64::from(y), light::tint(rgb, a, 0.0));
            }
        }
        for &(i, r) in &self.cloud {
            let (x, y, c) = along(i);
            let age = (at - c) / speed;
            if age < 0.0 {
                continue;
            }
            let a = strength * (-age / (fade * 1.6)).exp();
            if a > 0.004 {
                // Near the wall a deep blue, far off it a hot magenta.
                let k = unit(r);
                let colour = [0.2 + 0.8 * k, 0.35 * (1.0 - k) + 0.2, 1.0 - 0.3 * k];
                light::blend(out, i64::from(x), i64::from(y), light::tint(colour, a, 0.0));
            }
        }
    }
}

impl Wonder for LaserSweep {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        let now = self.moments.read(drive);
        if now.beat {
            self.flare = 1.0;
        }
        self.flare = (self.flare - dt * 1.5).max(0.0);
        self.age += dt;
        if now.pulled || self.age > PASS + REST {
            self.pass = self.pass.wrapping_add(1);
            self.age = 0.0;
        }
        let (way, at, speed) = self.sheet();
        self.draw_wake(out, drive, at, speed);
        if self.age <= PASS {
            let rgb = tinted(LASER, drive.rgb(), 0.6);
            self.draw_line(out, way, at, (rgb, drive.strength()));
        }
        for l in drive.lamps.within(w, h).iter() {
            let rgb = bar_colour(l).unwrap_or(tinted(LASER, drive.rgb(), 0.6));
            // Through the controller itself, however far off the wall the thing under it is.
            let under = self.occ.sample(l.pos[0], l.pos[1]);
            let at = l.pos[0] + w.min(h) as f32 * BEND * under;
            self.draw_line(out, [1.0, 0.0], at, (rgb, 0.8 * drive.strength()));
        }
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "laser_sweep_tests.rs"]
mod tests;
