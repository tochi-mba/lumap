//! Creeping frost: frost grows out of the coldest places in the room first, the corners and
//! the ends of the shelves, and the shadows the projector casts behind things; then along
//! every edge, and out over the wall in feathery ferns, each branching off the real line it
//! grew from, the way frost grows on a window. After a
//! while it thaws back to a thin rime along the edges, and grows again.
//!
//! Every so often, and on a trigger, it all freezes at once: with a crack, white light runs
//! out along every fern to its tip. In between, a cold sparkle travels through the frost.
//!
//! The ferns are laid out once per scan, with how soon the frost reaches every pixel of them,
//! so a frame only compares those pixels with how far the frost has grown. A beat is a cold
//! snap that pushes the front on. A located controller is warm: the frost keeps away from it.
//! With the camera's reaction on, a hand or a shadow melts what it covers.

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive, Rng};
use super::wonder_kit::{ease, finish, finish_glowing_faded, hash01, Due, Moments, Wonder};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use std::f32::consts::TAU;

/// The seconds of a frost's life at speed 1: growing, holding, thawing and resting as rime.
const GROW: f32 = 45.0;
const HOLD: f32 = 14.0;
const THAW: f32 = 16.0;
const REST: f32 = 4.0;
/// Seconds a flash-freeze takes to run out to the tips of the ferns.
const CRACK: f32 = 1.1;
/// Where the frost reaches while it rests, as a share of the frame's shorter side.
const RIME: f32 = 0.02;
/// How much later the edges freeze than the corners and shadows, as a share of the frame's
/// shorter side.
const EDGE_LATE: f32 = 0.05;
/// The colour of frost.
const ICE: [f32; 3] = [0.72, 0.88, 1.0];

/// Frost on a room. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Frost {
    width: u32,
    height: u32,
    /// How far the frost has to grow to reach each pixel, in pixels.
    reach: Vec<f32>,
    /// The pixels frost grows on and how bright it gets there, 0 to 1.
    ferns: Vec<(u32, f32)>,
    /// Seconds into the frost's life.
    clock: f32,
    /// How far a cold snap has pushed the front on, in pixels, dying away.
    snap: f32,
    /// How far the frost has grown, in pixels.
    grown: f32,
    /// Seconds since it last froze all at once, while that can still be seen.
    crack: Option<f32>,
    /// How far it had grown when it did.
    before: f32,
    due: Due,
    moments: Moments,
    bloom: Bloom,
    fade: FadeEnvelope,
    seed: u32,
}

/// The most branching a fern does: its stem, its barbs, and theirs.
const DEEPEST: u32 = 2;
/// How many ferns fan out of a corner.
const FAN: usize = 9;
/// The share of the pixels along an edge a fern grows from.
const SEEDS: f32 = 0.14;

/// Masks rendered light out of solid unreached occluder pixels (`1.0 - unreached_mask`).
fn mask_unreached(out: &mut Rgba, fields: &RoomFields) {
    let n = out.width as usize * out.height as usize;
    if n == 0 || (out.width, out.height) != (fields.width, fields.height) {
        return;
    }
    if fields.unreached_mask.data.len() != n || out.data.len() != n * 4 {
        return;
    }
    for (px, &u) in out
        .data
        .chunks_exact_mut(4)
        .zip(&fields.unreached_mask.data)
    {
        if px[3] == 0 || !u.is_finite() || u <= 0.0 {
            continue;
        }
        let a = (f32::from(px[3]) * (1.0 - u).clamp(0.0, 1.0)).round() as u8;
        if a == 0 {
            px.fill(0);
        } else {
            px[3] = a;
        }
    }
}

/// The ferns as they are laid out, once per scan.
struct Garden<'a> {
    fields: &'a RoomFields,
    rng: Rng,
    /// How far the frost has to grow to reach each pixel, and how bright it is there.
    reach: Vec<f32>,
    bright: Vec<f32>,
}

impl Garden<'_> {
    /// Pixel `i` freezes once the frost has grown `reach`, to `bright`.
    fn freeze(&mut self, i: usize, reach: f32, bright: f32) {
        self.reach[i] = self.reach[i].min(reach);
        self.bright[i] = self.bright[i].max(bright);
    }

    /// Lays a fern `length` pixels long from `at` toward `angle`: a stem that curls a little,
    /// with barbs both sides that shorten toward its tip and carry barbs of their own. The
    /// frost gets to it when it has grown `from` pixels. It stops at the next real edge.
    fn fern(&mut self, at: [f32; 2], angle: f32, length: f32, from: f32, depth: u32) {
        let (w, h) = (self.fields.width, self.fields.height);
        let (mut p, mut angle) = (at, angle);
        let curl = 0.012 * self.rng.signed();
        let every = [5.0, 3.0, 3.0][depth.min(2) as usize];
        let mut next = every;
        let mut gone = 0.0;
        while gone < length {
            if p[0] < 0.0 || p[1] < 0.0 || p[0] >= w as f32 || p[1] >= h as f32 {
                return;
            }
            let i = (p[1] as u32 * w + p[0] as u32) as usize;
            if depth == 0 && gone > 5.0 && self.fields.edge_dt.data[i] < 0.75 {
                return;
            }
            if gone > 2.0
                && (self
                    .fields
                    .unreached_mask
                    .data
                    .get(i)
                    .is_some_and(|&v| v > 0.5)
                    || self
                        .fields
                        .clutter_keep
                        .data
                        .get(i)
                        .is_some_and(|&v| v < 0.3)
                    || self.fields.reach.fade.data.get(i).is_some_and(|&v| v < 0.2))
            {
                return;
            }
            let bright = [1.0, 0.62, 0.42][depth.min(2) as usize] * (1.0 - 0.45 * gone / length);
            self.freeze(i, from + gone, bright);
            // A main stem is thick where it starts.
            let short = w.min(h) as f32;
            if depth == 0 && gone < length * 0.7 && short >= 240.0 {
                for side in [-1.0, 1.0] {
                    let (x, y) = (p[0] - angle.sin() * side, p[1] + angle.cos() * side);
                    if x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32 {
                        let i = (y as u32 * w + x as u32) as usize;
                        self.freeze(i, from + gone, bright * (1.0 - gone / length));
                    }
                }
            }
            if depth < DEEPEST && gone >= next {
                next += every;
                let barb = (length - gone) * 0.45;
                if barb > 1.5 {
                    for side in [-1.0, 1.0] {
                        let way = angle + side * (1.0 + 0.1 * self.rng.signed());
                        self.fern(p, way, barb, from + gone, depth + 1);
                    }
                }
            }
            angle += curl;
            p = [p[0] + angle.cos(), p[1] + angle.sin()];
            gone += 1.0;
        }
    }
}

impl Frost {
    /// The frost of `fields`, its ferns seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut out = Self {
            width: w,
            height: h,
            reach: Vec::new(),
            ferns: Vec::new(),
            clock: 0.0,
            snap: 0.0,
            grown: 0.0,
            crack: None,
            before: 0.0,
            due: Due::new(seed, 14.0, 20.0, 40.0),
            moments: Moments::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            seed,
        };
        if !fits(fields, w, h) || w == 0 || h == 0 {
            return out;
        }
        let short = w.min(h) as f32;
        let far = (w + h) as f32;
        let late = short * EDGE_LATE;
        let n = w as usize * h as usize;
        let mut garden = Garden {
            fields,
            rng: Rng::new(seed),
            reach: vec![far; n],
            bright: vec![0.0; n],
        };
        garden.populate(late);
        let ferns = garden.bright.iter().enumerate();
        out.ferns = ferns
            .filter(|(_, bright)| **bright > 0.0)
            .map(|(i, bright)| (i as u32, *bright))
            .collect();
        out.reach = garden.reach;
        out
    }

    /// How far the frost has grown, in pixels.
    #[must_use]
    pub fn grown(&self) -> f32 {
        self.grown
    }

    /// How far frost reaches on its schedule at `clock`, out of `most` pixels.
    fn scheduled(clock: f32, rime: f32, most: f32) -> f32 {
        let most = most.max(rime);
        if clock < GROW {
            rime + (most - rime) * ease(0.0, GROW, clock)
        } else if clock < GROW + HOLD {
            most
        } else if clock < GROW + HOLD + THAW {
            most - (most - rime) * ease(GROW + HOLD, GROW + HOLD + THAW, clock)
        } else {
            rime
        }
    }

    /// How much warmer `p` is for the located controllers: pixels the frost must grow
    /// further to reach it.
    fn warmth(drive: &Drive<'_>, p: [f32; 2], short: f32) -> f32 {
        drive
            .lamps
            .iter()
            .map(|l| {
                let d = (l.pos[0] - p[0]).hypot(l.pos[1] - p[1]);
                short * 0.85 * (-d / (short * 0.18)).exp()
            })
            .fold(0.0, f32::max)
    }
}

impl Garden<'_> {
    /// Seeds shadows, creases, edges, corners, rail ends, and occluders with feathery ferns.
    fn populate(&mut self, late: f32) {
        let fields = self.fields;
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let short = w.min(h) as f32;
        let has_creases = fields.crease_dt.data.len() == n;
        for i in 0..n {
            if fields.unreached_mask.data[i] > 0.5 {
                self.reach[i] = 0.0;
                self.bright[i] = 0.12 + 0.3 * self.rng.unit().powi(3);
            } else if has_creases && fields.crease_dt.data[i] < 0.75 {
                self.reach[i] = late * 0.5;
                self.bright[i] = 0.85;
            } else if fields.edge_dt.data[i] < 0.75 || fields.steps_proj.data[i] > 0.5 {
                self.reach[i] = late;
                self.bright[i] = 0.75;
            }
        }
        let ends = fields.anchors.rails().flat_map(|r| [r.a, r.b]);
        let crease_ends = fields.anchors.creases.iter().flat_map(|c| [c.a, c.b]);
        let occ_pts = fields
            .occluder_anchors(short * 0.05, 16)
            .into_iter()
            .map(|a| a.at);
        for at in fields
            .anchors
            .corners
            .iter()
            .map(|c| c.at)
            .chain(crease_ends)
            .chain(ends)
            .chain(occ_pts)
        {
            let turn = self.rng.unit() * TAU;
            for k in 0..FAN {
                let angle = turn + TAU * k as f32 / FAN as f32 + 0.3 * self.rng.signed();
                let length = short * (0.12 + 0.18 * self.rng.unit());
                self.fern(at, angle, length, 0.0, 0);
            }
        }
        for i in 0..n {
            let shadow = fields.unreached_edges.data[i] > 0.5;
            let crease = has_creases && fields.crease_dt.data[i] < 0.75;
            let edge = fields.edge_dt.data[i] < 0.75;
            if !(shadow || crease || edge) || self.rng.unit() > SEEDS {
                continue;
            }
            let at = [(i % w as usize) as f32 + 0.5, (i / w as usize) as f32 + 0.5];
            let way = if shadow {
                fields.unreached_outward(at[0], at[1])
            } else if crease {
                let g = fields.crease_grad.sample(at[0], at[1]);
                (g[0].hypot(g[1]) > 0.5).then_some(g)
            } else {
                let side = self.rng.below(4);
                (0..4).find_map(|k| {
                    let (dx, dy) =
                        [(0.0, -2.0), (2.0, 0.0), (0.0, 2.0), (-2.0, 0.0)][(side + k) % 4];
                    let g = fields.edge_grad.sample(at[0] + dx, at[1] + dy);
                    (g[0].hypot(g[1]) > 0.5).then_some(g)
                })
            };
            let Some(way) = way else { continue };
            let angle = way[1].atan2(way[0]) + 0.5 * self.rng.signed();
            let length = short * (0.03 + 0.2 * self.rng.unit().powi(3));
            let from = if shadow {
                late * 0.4
            } else if crease {
                late * 0.5
            } else {
                late
            };
            self.fern(at, angle, length, from, 0);
        }
    }
}

impl Wonder for Frost {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.reach.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let short = w.min(h) as f32;
        let dt = drive.step();
        self.fade.step(dt, true);
        let now = self.moments.read(drive);
        if now.beat {
            self.snap = (self.snap + short * 0.012).min(short * 0.1);
        }
        let due = self.due.step(dt, drive);
        if (now.pulled || due) && self.crack.is_none() {
            self.before = self.grown;
            self.clock = GROW;
            self.crack = Some(0.0);
        }
        self.snap = (self.snap - dt * short * 0.015).max(0.0);
        self.clock += dt;
        if self.clock > GROW + HOLD + THAW + REST {
            self.clock = 0.0;
        }
        let most = short * (0.12 + 0.3 * unit(drive.intensity));
        self.grown = Self::scheduled(self.clock, short * RIME, most) + self.snap;
        // The crack runs from the edges out to the tips, freezing as it goes.
        let mut run = None;
        if let Some(age) = self.crack {
            let k = age / CRACK;
            let front = most * 1.25 * k;
            self.grown = self.grown.min(self.before.max(front));
            run = (k < 1.25).then_some(front);
            self.crack = (k < 1.6).then_some(age + dt);
        }
        let grown = self.grown;
        let front = short * 0.04;
        let strength = drive.strength();
        let rgb = tinted(ICE, drive.rgb(), 0.5);
        let people = drive.people_at(w, h);
        let warm = !drive.lamps.within(w, h).is_empty();
        let slot = (drive.clock() * 4.0) as u32;
        let twinkle = ((drive.clock() * 4.0).fract() as f32 * std::f32::consts::PI).sin();
        // Where the sparkle is now: it crosses the picture slantwise, over and over.
        let (span, wide) = ((w + h) as f32 * 1.3, short * 0.22);
        let sweep = (drive.clock() as f32 * short * 0.28).rem_euclid(span) - span * 0.1;
        for &(i, bright) in &self.ferns {
            let (x, y) = (i % w, i / w);
            let mut need = self.reach[i as usize];
            if need >= grown {
                continue;
            }
            if warm {
                need += Self::warmth(drive, [x as f32 + 0.5, y as f32 + 0.5], short);
                if need >= grown {
                    continue;
                }
            }
            if people.is_some_and(|p| p.data[i as usize] > 0) {
                continue;
            }
            // The tips glow where they are growing now.
            let into = (grown - need) / front;
            let tip = (-into * 2.5).exp();
            let mut a = 1.1 * bright * (0.65 + 0.35 * unit(into)) + 0.6 * tip;
            let mut white = 0.4 * bright + tip * 0.7;
            if let Some(front) = run {
                // White-hot at the front of the crack, dying away behind it.
                let behind = (front - self.reach[i as usize]) / (short * 0.07);
                if behind >= 0.0 {
                    let flash = (-behind).exp();
                    a += 1.2 * flash;
                    white += 0.65 * flash;
                }
            }
            // Crystals catch the light smoothly over each quarter-second window, and many
            // more where the sparkle is passing.
            let off = ((x + y) as f32 - sweep) / wide;
            let shine = (-off * off).exp();
            a += 0.3 * shine * bright;
            if hash01(x, y ^ slot.wrapping_mul(7919), self.seed) > 0.994 - 0.035 * shine {
                a += 0.65 * twinkle;
                white += 0.45 * twinkle;
            }
            let a = unit(a * strength);
            let white = white.min(0.85);
            light::blend(out, i64::from(x), i64::from(y), light::tint(rgb, a, white));
        }
        finish_glowing_faded(out, fields, drive, &mut self.bloom, 0.7, &self.fade);
        mask_unreached(out, fields);
    }
}

#[cfg(test)]
#[path = "frost_tests.rs"]
mod tests;
