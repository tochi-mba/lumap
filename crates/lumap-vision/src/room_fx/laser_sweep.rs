//! Laser sweep: a thick, hot sheet of laser light sweeps across the room, one way and then
//! another, like the scanner that measured it, with the haze behind it lit. Where the sheet
//! meets something that stands off the wall it hits it sooner, so its line jogs sharply over
//! every real object and shelf exactly as a real laser line would; behind it the room's
//! outline burns white, cools through the laser's colour and goes out, and what stands off
//! the wall keeps a faint glow.
//!
//! A pass takes seven seconds at speed 1 with a short rest between. Now and then, on a
//! trigger too, a second sheet comes in across the first, and where the two cross they
//! flare white. A beat makes them all flare. Every located controller holds a laser of its
//! own: an upright line through it in its light bar's colour, bent by all it crosses.

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{
    bar_colour, finish, finish_glowing_faded, hot_line, noise, occluders, v2, Due, Hot, Moments,
    Wonder,
};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Field, RoomFields};

/// Seconds a pass takes to cross the frame.
const PASS: f32 = 7.0;
/// Seconds between passes.
const REST: f32 = 1.5;
/// How far something standing fully off the wall moves the line, as a share of the frame's
/// shorter side.
const BEND: f32 = 0.2;
/// Seconds the outline takes to cool to a third.
const COOL: f32 = 1.6;
/// The laser's colour.
const LASER: [f32; 3] = [0.2, 1.0, 0.35];
/// The ways a pass runs, in turn: right, down, left, up.
const WAYS: [[f32; 2]; 4] = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
/// Where a row has no line on it.
const NOWHERE: f32 = f32::MIN;

/// One sheet of light on its way across the room.
#[derive(Debug, Clone, Copy)]
struct Sheet {
    /// Which of [`WAYS`] it runs.
    way: usize,
    /// Seconds since it set off.
    age: f32,
}

/// Laser sheets sweeping the room. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct LaserSweep {
    width: u32,
    height: u32,
    /// How far each pixel stands off the wall, for the sheet: 0 the wall, 1 what stands out,
    /// with little between, so a line jogs and does not droop.
    out_by: Field,
    /// The pixels on an edge or a depth step, and how hot each still is.
    lines: Vec<(u32, f32)>,
    /// The pixels that stand off the wall, how far, and how much each still glows.
    raised: Vec<(u32, f32, f32)>,
    main: Sheet,
    /// The second sheet, while one crosses the first.
    cross: Option<Sheet>,
    /// How many passes have begun.
    pass: u32,
    /// A beat's flare, dying away.
    flare: f32,
    /// Where each of the two sheets meets the wall on every row or column, in pixels (reused
    /// each frame).
    hits: [Vec<f32>; 2],
    due: Due,
    moments: Moments,
    bloom: Bloom,
    fade: FadeEnvelope,
    seed: u32,
}

/// Where the sheet running `sign` along rows (`across`) or columns, `at` far, first meets what
/// is there on each of them, into `hits`.
fn meet(out_by: &Field, across: bool, sign: f32, at: f32, bend: f32, hits: &mut Vec<f32>) {
    let (w, h) = (out_by.width, out_by.height);
    let (rows, len) = if across { (h, w) } else { (w, h) };
    hits.clear();
    for r in 0..rows {
        let mut hit = NOWHERE;
        // From as far back as the most raised thing can bring the line to where a flat wall
        // has it.
        let mut c = at - bend - 1.0;
        while c <= at + 1.0 {
            let k = c * sign;
            if k >= 0.0 && k < len as f32 {
                let i = k as u32;
                let (x, y) = if across { (i, r) } else { (r, i) };
                let past = c + bend * out_by.get(x, y) - at;
                if past >= 0.0 {
                    // Between two pixels on an even stretch, on the pixel at a jog.
                    hit = (c - past.min(1.0)) * sign;
                    break;
                }
            }
            c += 1.0;
        }
        hits.push(hit);
    }
}

/// How a sheet is drawn: its colour, how bright, and how much haze it lights behind it.
#[derive(Clone, Copy)]
struct Ink {
    rgb: [f32; 3],
    light: f32,
    haze: f32,
}

impl LaserSweep {
    /// The sweep over `fields`, its haze seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut out = Self {
            width: w,
            height: h,
            out_by: Field::new(w, h),
            lines: Vec::new(),
            raised: Vec::new(),
            main: Sheet { way: 0, age: 0.0 },
            cross: None,
            pass: 0,
            flare: 0.0,
            hits: [Vec::new(), Vec::new()],
            due: Due::new(seed, 9.0, 14.0, 26.0),
            moments: Moments::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            seed,
        };
        if !fits(fields, w, h) {
            return out;
        }
        out.out_by = occluders(fields);
        let top = out.out_by.max().max(0.2);
        for v in &mut out.out_by.data {
            let k = unit((*v / top - 0.2) / 0.3);
            *v = k * k * (3.0 - 2.0 * k) * (0.45 + 0.55 * unit(*v / top));
        }
        for i in 0..w as usize * h as usize {
            if fields.edge_dt.data[i] < 0.75 || fields.steps_proj.data[i] > 0.5 {
                out.lines.push((i as u32, 0.0));
            }
            if out.out_by.data[i] > 0.1 {
                out.raised.push((i as u32, out.out_by.data[i], 0.0));
            }
        }
        out
    }

    /// How far something standing fully off the wall moves the line, in pixels.
    fn bend(&self) -> f32 {
        self.width.min(self.height) as f32 * BEND
    }

    /// How far `sheet` has come along its way, in pixels, and how fast it goes. Along a pass
    /// to the left or up the frame's own coordinates are negative.
    fn reached(&self, sheet: Sheet) -> (f32, f32) {
        let way = WAYS[sheet.way % WAYS.len()];
        let (w, h) = (self.width as f32, self.height as f32);
        let bend = self.bend();
        let long = if way[0] == 0.0 { h } else { w };
        let speed = (long + 2.0 * bend) / PASS;
        let start = if way[0] + way[1] < 0.0 { -long } else { 0.0 } - bend;
        (start + sheet.age * speed, speed)
    }

    /// How many passes have begun.
    #[must_use]
    pub fn passes(&self) -> u32 {
        self.pass
    }

    /// Whether two sheets are crossing the room.
    #[must_use]
    pub fn crossing(&self) -> bool {
        self.cross.is_some()
    }

    /// Moves the sheets on, and sets alight the outline each has just passed.
    fn advance(&mut self, drive: &Drive<'_>, dt: f32) {
        let now = self.moments.read(drive);
        if now.beat {
            self.flare = 1.0;
        }
        self.flare = (self.flare - dt * 2.0).max(0.0);
        let due = self.due.step(dt, drive);
        if now.pulled || self.main.age > PASS + REST {
            self.pass = self.pass.wrapping_add(1);
            self.main = Sheet {
                way: self.pass as usize % WAYS.len(),
                age: 0.0,
            };
        }
        if (now.pulled || due) && self.cross.is_none() {
            self.cross = Some(Sheet {
                way: (self.main.way + 1) % WAYS.len(),
                age: 0.0,
            });
        }
        let keep = (-dt / COOL).exp();
        for (_, heat) in &mut self.lines {
            *heat *= keep;
        }
        for (_, _, glow) in &mut self.raised {
            *glow *= keep;
        }
        let before = [Some(self.main), self.cross];
        self.main.age += dt;
        self.cross = self.cross.and_then(|c| {
            let age = c.age + dt;
            (age <= PASS).then_some(Sheet { age, ..c })
        });
        let after = [Some(self.main), self.cross];
        for (was, is) in before.into_iter().zip(after) {
            let (Some(was), Some(is)) = (was, is) else {
                continue;
            };
            self.set_alight(was, is);
        }
    }

    /// Heats what lies between where a sheet `was` and where it `is`.
    fn set_alight(&mut self, was: Sheet, is: Sheet) {
        let way = WAYS[is.way % WAYS.len()];
        let (from, to) = (self.reached(was).0, self.reached(is).0);
        let (w, bend) = (self.width, self.bend());
        let along = |i: u32, out_by: f32| {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            x * way[0] + y * way[1] + bend * out_by
        };
        let passed = |c: f32| c >= from && c < to;
        for (i, heat) in &mut self.lines {
            if passed(along(*i, self.out_by.data[*i as usize])) {
                *heat = 1.0;
            }
        }
        for (i, out_by, glow) in &mut self.raised {
            if passed(along(*i, *out_by)) {
                *glow = 1.0;
            }
        }
    }

    /// The outline cooling behind the sheets, and the faint glow on what stands out.
    fn draw_wake(&self, out: &mut Rgba, rgb: [f32; 3], strength: f32) {
        let w = self.width;
        for &(i, out_by, glow) in &self.raised {
            let a = strength * 0.3 * glow * (0.4 + 0.6 * out_by);
            if a > 0.008 {
                let at = (i64::from(i % w), i64::from(i / w));
                light::blend(out, at.0, at.1, light::tint(rgb, a, 0.0));
            }
        }
        for &(i, heat) in &self.lines {
            if heat > 0.01 {
                let at = (i64::from(i % w), i64::from(i / w));
                // White at first, then the laser's colour, then an ember of it.
                let white = unit((heat - 0.55) * 2.2);
                let a = unit(strength * 1.3 * heat.sqrt());
                light::blend(out, at.0, at.1, light::tint(rgb, a, white));
            }
        }
    }

    /// Draws a sheet where it meets the wall, `hits` on every row (`across`) or column: its
    /// hot line, the jogs between rows, and the haze lit behind it.
    fn draw_sheet(&self, out: &mut Rgba, across: bool, sign: f32, hits: &[f32], ink: Ink) {
        let (w, h) = (self.width, self.height);
        let unit_px = (w.min(h) as f32 / 360.0).max(0.4);
        let core = (1.5 + 1.0 * self.flare) * unit_px;
        let halo = (7.0 + 5.0 * self.flare) * unit_px;
        let deep = 60.0 * unit_px * ink.haze.max(0.01);
        let len = if across { w } else { h } as f32;
        let hot = Hot {
            core,
            halo,
            light: ink.light,
        };
        for (r, &hit) in hits.iter().enumerate() {
            if hit == NOWHERE {
                continue;
            }
            let next = hits.get(r + 1).copied().unwrap_or(NOWHERE);
            if next != NOWHERE && (next - hit).abs() > 2.0 {
                // Down the side of what the sheet meets sooner.
                let (a, b) = (r as f32 + 0.5, r as f32 + 1.0);
                if across {
                    hot_line(out, [hit, a], [next, b], ink.rgb, hot);
                } else {
                    hot_line(out, [a, hit], [b, next], ink.rgb, hot);
                }
            }
            let (ahead, behind) = (halo * 2.2, (deep * 2.5).max(halo * 2.2));
            let (lo, hi) = if sign > 0.0 {
                (hit - behind, hit + ahead)
            } else {
                (hit - ahead, hit + behind)
            };
            for k in lo.max(0.0) as u32..hi.clamp(0.0, len) as u32 {
                let off = k as f32 + 0.5 - hit;
                let d = off.abs();
                let middle = unit(core - d + 0.5);
                let round = if d < halo * 2.2 {
                    0.5 * (-(d / halo) * (d / halo)).exp()
                } else {
                    0.0
                };
                let mut a = middle.max(round);
                if ink.haze > 0.0 && off * sign < 0.0 {
                    let (sx, sy) = (k as f32 / (34.0 * unit_px), r as f32 / (34.0 * unit_px));
                    let smoke = noise(sx + self.main.age * 0.5, sy, self.seed);
                    a = a.max(ink.haze * 0.5 * (-d / deep).exp() * smoke);
                }
                let a = unit(a * ink.light);
                if a > 0.008 {
                    let (x, y) = if across { (k, r as u32) } else { (r as u32, k) };
                    let lit = light::tint(ink.rgb, a, 0.8 * middle);
                    light::add(out, i64::from(x), i64::from(y), lit);
                }
            }
        }
    }

    /// The white flare where two lines cross at `at`.
    fn draw_flare(&self, out: &mut Rgba, at: [f32; 2], rgb: [f32; 3], strength: f32) {
        let short = self.width.min(self.height) as f32;
        let size = short * (0.05 + 0.02 * self.flare);
        light::radial_add(out, v2(at), f64::from(size * 2.6), |d, o| {
            let d = d as f32 / size;
            // A round glow and a four-pointed star.
            let ray = |a: f64, b: f64| {
                let (a, b) = (a.abs() as f32 / size, b.abs() as f32 / size);
                (-a * 14.0).exp() * unit(1.0 - b / 2.6)
            };
            let star = ray(o.x, o.y).max(ray(o.y, o.x));
            let a = unit(strength * ((-d * d * 3.0).exp()).max(star));
            light::tint(rgb, a, 0.85)
        });
    }
}

/// Where an upright line and a level one meet, `upright` by rows and `level` by columns.
fn meeting(upright: &[f32], level: &[f32]) -> Option<[f32; 2]> {
    let on = |(y, x): (usize, &f32)| {
        let there = level.get((*x).max(0.0) as usize).copied()?;
        (*x != NOWHERE && there != NOWHERE).then_some(([*x, there], (there - y as f32).abs()))
    };
    let nearest = upright.iter().enumerate().filter_map(on);
    let (at, off) = nearest.min_by(|a, b| a.1.total_cmp(&b.1))?;
    (off < 2.0).then_some(at)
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
        self.fade.step(dt, true);
        self.advance(drive, dt);
        let rgb = tinted(LASER, drive.rgb(), 0.6);
        let strength = drive.strength();
        let full = unit(strength * 1.25);
        self.draw_wake(out, rgb, strength);
        let bend = self.bend();
        let mut hits = std::mem::take(&mut self.hits);
        // Which of the two run along rows, when they are there.
        let mut upright = [None; 2];
        let sheets = [(self.main.age <= PASS).then_some(self.main), self.cross];
        for ((sheet, hits), upright) in sheets.into_iter().zip(&mut hits).zip(&mut upright) {
            hits.clear();
            let Some(sheet) = sheet else { continue };
            let way = WAYS[sheet.way % WAYS.len()];
            let (across, sign) = (way[0] != 0.0, way[0] + way[1]);
            let at = self.reached(sheet).0;
            meet(&self.out_by, across, sign, at, bend, hits);
            let ink = Ink {
                rgb,
                light: full,
                haze: 1.0,
            };
            self.draw_sheet(out, across, sign, hits, ink);
            *upright = Some(across);
        }
        let crossed = match upright {
            [Some(true), Some(false)] => meeting(&hits[0], &hits[1]),
            [Some(false), Some(true)] => meeting(&hits[1], &hits[0]),
            _ => None,
        };
        if let Some(at) = crossed {
            self.draw_flare(out, at, rgb, full);
        }
        // The controllers' own lines, over the second sheet's scratch once it is drawn.
        let level = match upright {
            [Some(false), _] => Some(0),
            _ => None,
        };
        for l in drive.lamps.within(w, h).iter() {
            let bar = bar_colour(l).unwrap_or(rgb);
            // Through the controller itself, however far off the wall the thing under it is.
            let at = l.pos[0] + bend * self.out_by.sample(l.pos[0], l.pos[1]);
            let [main, own] = &mut hits;
            meet(&self.out_by, true, 1.0, at, bend, own);
            let ink = Ink {
                rgb: bar,
                light: 0.9 * full,
                haze: 0.0,
            };
            self.draw_sheet(out, true, 1.0, own, ink);
            if let Some(at) = level.and_then(|_| meeting(own, main)) {
                self.draw_flare(out, at, bar, 0.8 * full);
            }
        }
        self.hits = hits;
        finish_glowing_faded(out, fields, drive, &mut self.bloom, 0.9, &self.fade);
        super::fx_kit::clip_unreached(out, fields, drive.respect_clutter);
    }
}

#[cfg(test)]
#[path = "laser_sweep_tests.rs"]
mod tests;
