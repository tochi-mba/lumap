//! Bioluminescent overgrowth: a glowing plant takes over the room. Stems sprout from the rims
//! of the patches the projector's light never reached (the shadows the room's objects cast),
//! from its corners and its ledges, and creep along its real edges; shoots leave them and curl
//! into scrolls over the wall, with leaves along them and a flower at the end of each. Light
//! runs up the stems like sap.
//!
//! Every twenty seconds or so (on the bar, with music) a wave of bloom goes out from one place:
//! every flower it passes bursts open white-hot and sheds pollen. On a beat light shoots up
//! every stem, the flowers open wider and new ones bud. The stems lean toward the nearest
//! located lamp, wind round it into a wreath, and flower there in its colour with as many petals
//! as is its own; its trigger bursts all its flowers. A hand or a shadow over the plant shuts
//! its flowers and shakes pollen from them. It keeps off the clutter the show keeps dark.
//!
//! The plant is a bounded graph: at most [`TIPS`] growing tips, [`SEGMENTS`] segments and
//! [`FLOWERS`] flowers, the oldest withering away as new ones grow (a ring), and at most
//! [`SPORES`] spores of pollen. A stem does not cross another, so it never becomes a scribble.

use super::fx_kit::{light_edges_near, overshoot, swell, Afterglow, BigMoments, FadeEnvelope};
use super::nature::{share, Drive};
use super::nature_kit::{bit, dot, lamp_tone, mix, shade, turned, vec, Grain, Pulls};
use super::wonder_kit::cap_out_rgb;
use super::{Lamp, MAX_LAMPS};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;

/// The most growing tips.
pub const TIPS: usize = 160;
/// The most segments the plant keeps; past that the oldest wither as new ones grow.
pub const SEGMENTS: usize = 2600;
/// The most flowers.
pub const FLOWERS: usize = 170;
/// The most pollen spores in the air.
pub const SPORES: usize = 700;
/// The most places it sprouts from.
const SEEDS: usize = 64;
/// How long a segment is, in 360ths of the frame's height.
const SEG_LEN: f32 = 4.0;
/// How many segments a stem has in it.
const STEM: u16 = 46;
/// How near an edge, in pixels, a stem starts to creep along it.
const EDGE_NEAR: f32 = 7.0;
/// How far ahead a tip looks for clutter, in pixels.
const LOOK_AHEAD: f32 = 6.0;
/// The least and most seconds a plant glows before it withers: each has its own, so there is
/// always one dying back and another growing where it was.
const LIFE: (f32, f32) = (13.0, 34.0);
/// How many of the oldest segments are fading at any time once the plant is full.
const FADING: usize = 220;
/// The plant's first rush, in seconds, and how much faster it grows then.
const RUSH: f32 = 5.0;
const RUSHES: f32 = 3.6;
/// The side of a cell of ground a stem takes, in 360ths of the height.
const GROUND: f32 = 5.0;
/// The least and most seconds between two waves of bloom, and how fast one runs, in frame
/// heights a second.
const WAVE_EVERY: (f32, f32) = (15.0, 22.0);
const WAVE_SPEED: f32 = 0.95;
/// How far a lamp's flowers and light reach, in 360ths of the height.
const SUN: f32 = 120.0;
/// How long a spore drifts, in seconds.
const SPORE_LIFE: f32 = 4.0;
/// Belongs to no lamp.
const WILD: u8 = u8::MAX;

#[derive(Debug, Clone, Copy)]
struct Tip {
    p: [f32; 2],
    /// Where its current segment started.
    node: [f32; 2],
    dir: [f32; 2],
    travelled: f32,
    budget: u16,
    /// 0 for a stem, 1 for a shoot, 2 for a tendril.
    gen: u16,
    /// Which plant it is part of.
    plant: u16,
    /// How sharply a shoot turns, and how much sharper it gets, in radians a pixel.
    curl: f32,
    tighter: f32,
    /// How far along its plant it is, in pixels.
    along: f32,
    /// Segments until its next shoot, and the side it goes.
    shoot_in: u16,
    side: f32,
}

#[derive(Debug, Clone, Copy)]
struct Seg {
    a: [f32; 2],
    b: [f32; 2],
    gen: u16,
    plant: u16,
    born: f32,
    along: f32,
    /// A leaf at its end: how long, to the left or (under 0) to the right; 0 for none.
    leaf: f32,
}

#[derive(Debug, Clone, Copy)]
struct Flower {
    p: [f32; 2],
    born: f32,
    size: f32,
    petals: u8,
    angle: f32,
    /// The lamp it opened for, or [`WILD`], and its colour then.
    lamp: u8,
    tone: Option<[f32; 3]>,
    /// How far its hue is from the plant's other flowers, in turns.
    turn: f32,
    /// How shut it is, 0 to 1: someone is over it.
    shut: f32,
    /// When it last burst.
    burst: f32,
    /// How long it lasts, in seconds.
    life: f32,
}

#[derive(Debug, Clone, Copy)]
struct Spore {
    p: [f32; 2],
    v: [f32; 2],
    left: f32,
    tone: Option<[f32; 3]>,
}

/// The Bioluminescent overgrowth simulation.
#[derive(Debug, Clone)]
pub struct ShadowVines {
    width: u32,
    height: u32,
    /// Pixels to a 360th of the frame's height.
    unit: f32,
    seeds: Vec<[f32; 2]>,
    tips: Vec<Tip>,
    segs: Vec<Seg>,
    /// Where the next segment goes once the ring is full.
    next: usize,
    flowers: Vec<Flower>,
    next_flower: usize,
    spores: Vec<Spore>,
    /// Who took each cell of the ground, and when.
    ground: Vec<(u16, f32)>,
    cols: usize,
    rows: usize,
    grain: Grain,
    rng: Rng,
    time: f32,
    sprout_owed: f32,
    cursor: usize,
    plants: u16,
    beat_was: f32,
    /// When the last beat landed and how big it was.
    beat_at: (f32, f32),
    moments: BigMoments,
    /// Where the wave of bloom starts from.
    centre: [f32; 2],
    pulls: Pulls,
    touched: u32,
    /// Spores shed so far.
    shed: u64,
    glow: Afterglow,
    bloom: Bloom,
    fade: FadeEnvelope,
}

/// `v` at unit length, or `fallback` when it has none.
fn unit(v: [f32; 2], fallback: [f32; 2]) -> [f32; 2] {
    let len = v[0].hypot(v[1]);
    if len.is_finite() && len > 1e-6 {
        [v[0] / len, v[1] / len]
    } else {
        fallback
    }
}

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

/// `v` turned by `angle` radians.
fn rotate(v: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// Pixel centres where `marked` holds, at most [`SEEDS`] of them spread evenly through the
/// frame's rows.
fn spread(fields: &RoomFields, marked: impl Fn(u32, u32) -> bool) -> Vec<[f32; 2]> {
    let (w, h) = (fields.width, fields.height);
    let count = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| marked(x, y))
        .count();
    let every = count.div_ceil(SEEDS).max(1);
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| marked(x, y))
        .step_by(every)
        .take(SEEDS)
        .map(|(x, y)| [x as f32 + 0.5, y as f32 + 0.5])
        .collect()
}

/// The places it sprouts from in `fields`: the corners, both ends and the middle of every
/// ledge, and the rims of the unreached patches; failing those the room's edges; failing those
/// the floor.
fn seeds_of(fields: &RoomFields) -> Vec<[f32; 2]> {
    let (w, h) = (fields.width, fields.height);
    let mut seeds = Vec::with_capacity(SEEDS);
    seeds.extend(fields.anchors.corners.iter().map(|c| c.at).take(SEEDS / 4));
    let rails = fields.anchors.rails();
    let on = rails.flat_map(|r| [0.03, 0.5, 0.97].map(|t| r.at(t)));
    seeds.extend(on.take(SEEDS / 2));
    let room = SEEDS - seeds.len();
    let rims = spread(fields, |x, y| fields.unreached_edges.get(x, y) > 0.5);
    seeds.extend(rims.into_iter().take(room));
    if seeds.is_empty() {
        seeds = spread(fields, |x, y| fields.edge_dt.get(x, y) < 0.5);
    }
    if seeds.is_empty() && w > 0 && h > 0 {
        seeds = (0..8)
            .map(|i| [(i as f32 + 0.5) * w as f32 / 8.0, h as f32 - 0.5])
            .collect();
    }
    seeds
}

/// How long `plant` glows, in seconds.
fn life_of(plant: u16) -> f32 {
    let own = (f32::from(plant) * 0.618).fract();
    LIFE.0 + (LIFE.1 - LIFE.0) * own
}

/// How far from `lamp` its wreath is, in 360ths of the height: each has a size of its own.
fn wreath_of(lamp: &Lamp) -> f32 {
    20.0 + 5.0 * f32::from(lamp.number % 3)
}

/// Which way round `lamp` its wreath winds: every second one the other way.
fn spin_of(lamp: &Lamp) -> f32 {
    if lamp.number.is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

/// Which way a plant that leaves the edges grows, up (-1) or down (1); `None` for one that
/// creeps along them.
fn climbs(plant: u16) -> Option<f32> {
    let up = if plant.is_multiple_of(2) { -1.0 } else { 1.0 };
    plant.is_multiple_of(3).then_some(up)
}

impl ShadowVines {
    /// Bare ground over `fields`, and the places the plant will sprout from.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width, fields.height);
        let unit = (h as f32 / 360.0).max(0.2);
        let cell = GROUND * unit;
        let cols = (w as f32 / cell).ceil().max(1.0) as usize;
        let rows = (h as f32 / cell).ceil().max(1.0) as usize;
        Self {
            width: w,
            height: h,
            unit,
            seeds: seeds_of(fields),
            tips: Vec::with_capacity(TIPS),
            segs: Vec::with_capacity(SEGMENTS),
            next: 0,
            flowers: Vec::with_capacity(FLOWERS),
            next_flower: 0,
            spores: Vec::with_capacity(SPORES),
            ground: vec![(0, f32::NEG_INFINITY); cols * rows],
            cols,
            rows,
            grain: Grain::new(seed ^ 0x71e5),
            rng: Rng::new(seed),
            time: 0.0,
            sprout_owed: 6.0,
            cursor: 0,
            plants: 0,
            beat_was: 0.0,
            beat_at: (f32::NEG_INFINITY, 0.0),
            moments: BigMoments::new(seed, WAVE_EVERY.0, WAVE_EVERY.1),
            centre: [w as f32 * 0.5, h as f32 * 0.5],
            pulls: Pulls::default(),
            touched: 0,
            shed: 0,
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
        }
    }

    /// Grows the plant on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.time += dt;
        self.fade.step(dt, true);
        self.glow.fade(dt, 0.8);
        let beat = share(drive.beat);
        if drive.hit() > 0.6 && self.beat_was <= 0.6 {
            self.beat_at = (self.time, 0.35 + 0.65 * beat);
            self.bud();
        }
        self.beat_was = drive.hit();
        if self.moments.step(dt, drive.hit()) {
            self.start_wave(drive);
        }
        self.burst_lamps(drive);
        self.sprout(drive, dt);
        let rush = 1.0 + (RUSHES - 1.0) * share(1.0 - self.time / RUSH);
        let speed = (9.0 + 12.0 * drive.strength()) * (1.0 + 1.5 * beat) * rush * self.unit;
        // Never past a segment's half in one go, so a curl stays round.
        let hops = (speed * dt / (0.5 * SEG_LEN * self.unit)).ceil().max(1.0);
        for _ in 0..hops as usize {
            let mut i = 0;
            while i < self.tips.len() {
                if self.grow(i, drive, speed * dt / hops) {
                    i += 1;
                } else {
                    let tip = self.tips.swap_remove(i);
                    self.end(&tip, drive);
                }
            }
        }
        self.tend(drive, dt);
        self.drift(drive, dt);
    }

    /// Whether `p` is in the frame.
    fn inside(&self, p: [f32; 2]) -> bool {
        p[0] >= 0.0 && p[1] >= 0.0 && p[0] < self.width as f32 && p[1] < self.height as f32
    }

    /// The cell of ground `p` is on.
    fn cell(&self, p: [f32; 2]) -> usize {
        let side = GROUND * self.unit;
        let x = ((p[0] / side).max(0.0) as usize).min(self.cols - 1);
        let y = ((p[1] / side).max(0.0) as usize).min(self.rows - 1);
        y * self.cols + x
    }

    /// Whether another plant than `plant` holds the ground at `p`.
    fn taken(&self, p: [f32; 2], plant: u16) -> bool {
        let (who, when) = self.ground[self.cell(p)];
        who != plant && self.time - when < 0.85 * life_of(who)
    }

    /// New stems from the seeds while there are fewer than the intensity asks for.
    fn sprout(&mut self, drive: &Drive<'_>, dt: f32) {
        let rushing = self.time < RUSH;
        let wanted = 4.0 + drive.strength() * if rushing { 40.0 } else { 16.0 };
        let rate = if rushing { 9.0 } else { 1.6 };
        self.sprout_owed = (self.sprout_owed + rate * dt).min(8.0);
        let mut tries = 0;
        while self.sprout_owed >= 1.0
            && self.tips.len() < (wanted as usize).min(TIPS)
            && !self.seeds.is_empty()
            && tries < 12
        {
            tries += 1;
            let (at, dir) = self.seat(drive);
            self.plants = self.plants.wrapping_add(1).max(1);
            if !self.inside(at) || !drive.open(at) || self.taken(at, self.plants) {
                continue;
            }
            self.sprout_owed -= 1.0;
            let side = if self.rng.unit() < 0.5 { 1.0 } else { -1.0 };
            self.tips.push(Tip {
                p: at,
                node: at,
                dir,
                travelled: 0.0,
                budget: STEM,
                gen: 0,
                plant: self.plants,
                curl: 0.0,
                tighter: 0.0,
                along: 0.0,
                shoot_in: 3,
                side,
            });
        }
    }

    /// Where the next plant starts, and which way: by turns one of the room's seeds, and on the
    /// wreath of the next lamp, so a lamp far from every edge gets its flowers too.
    fn seat(&mut self, drive: &Drive<'_>) -> ([f32; 2], [f32; 2]) {
        let turn = self.cursor;
        self.cursor = self.cursor.wrapping_add(1);
        let lamps = drive.lamps.len();
        if lamps > 0 && turn.is_multiple_of(2) {
            let lamp = &drive.lamps[(turn / 2) % lamps];
            let (s, c) = (self.rng.unit() as f32 * std::f32::consts::TAU).sin_cos();
            let far = wreath_of(lamp) * self.unit;
            let at = [lamp.pos[0] + c * far, lamp.pos[1] + s * far];
            let spin = spin_of(lamp);
            // `steer` goes round in this same way.
            return (at, [s * spin, -c * spin]);
        }
        let at = self.seeds[turn.wrapping_mul(7) % self.seeds.len()];
        let tilt = (self.rng.unit() as f32 - 0.5) * 1.6;
        let up = climbs(self.plants.wrapping_add(1)).unwrap_or(-1.0);
        (at, unit([tilt, up], [0.0, -1.0]))
    }

    /// Which way tip `t` turns: a stem along a nearby edge, a shoot into its curl, and both
    /// toward the nearest lamp, round it when they are there, and away from clutter ahead.
    fn steer(&self, t: &Tip, dist: f32, drive: &Drive<'_>) -> [f32; 2] {
        let f = drive.fields;
        let mut d = rotate(t.dir, t.curl * dist);
        if t.gen == 0 {
            // A stem wanders in long bends. Every third one leaves the edges to the others and
            // climbs the open wall, or hangs down over it.
            let free = climbs(t.plant);
            let bend = self
                .grain
                .at(f32::from(t.plant) * 3.7, t.along / (26.0 * self.unit));
            let much = if free.is_some() { 0.17 } else { 0.11 };
            d = rotate(d, (bend - 0.5) * much * dist / self.unit);
            d[1] += free.unwrap_or(-1.0) * 0.012 * dist / self.unit;
            let near = f.edge_dt.sample(t.p[0], t.p[1]);
            if near < EDGE_NEAR && free.is_none() {
                let g = f.edge_grad.sample(t.p[0], t.p[1]);
                let mut along = [-g[1], g[0]];
                if along[0] * d[0] + along[1] * d[1] < 0.0 {
                    along = [-along[0], -along[1]];
                }
                // It twines to and fro over the edge, no two alike, so none is a ruled line.
                let twine = (t.along / (13.0 * self.unit) + f32::from(t.plant) * 1.9).sin();
                let pull = 0.45 * near / EDGE_NEAR;
                d = [
                    d[0] + along[0] * 0.6 - g[0] * pull - along[1] * 0.3 * twine,
                    d[1] + along[1] * 0.6 - g[1] * pull + along[0] * 0.3 * twine,
                ];
            }
        }
        if let Some(lamp) = drive.lamps.nearest(t.p) {
            d = self.toward(t, d, lamp, dist);
        }
        d = unit(d, t.dir);
        let ahead = [t.p[0] + d[0] * LOOK_AHEAD, t.p[1] + d[1] * LOOK_AHEAD];
        if !drive.open(ahead) {
            // Turn up the slope of what may be lit: away from the clutter.
            let k = &f.clutter_keep;
            let g = [
                k.sample(ahead[0] + 2.0, ahead[1]) - k.sample(ahead[0] - 2.0, ahead[1]),
                k.sample(ahead[0], ahead[1] + 2.0) - k.sample(ahead[0], ahead[1] - 2.0),
            ];
            let away = unit(g, [-d[1], d[0]]);
            d = unit([away[0] + d[0] * 0.2, away[1] + d[1] * 0.2], away);
        } else if !f.unreached_mask.data.is_empty()
            && f.unreached_mask.sample(ahead[0], ahead[1]) > 0.5
        {
            if let Some(away) = f.unreached_outward(t.p[0], t.p[1]) {
                d = unit([away[0] + d[0] * 0.25, away[1] + d[1] * 0.25], away);
            }
        }
        d
    }

    /// `d` bent toward `lamp`, or round it on its wreath: each lamp's is its own size, and
    /// every second one winds the other way.
    fn toward(&self, t: &Tip, d: [f32; 2], lamp: &Lamp, dist: f32) -> [f32; 2] {
        let to = [lamp.pos[0] - t.p[0], lamp.pos[1] - t.p[1]];
        let far = to[0].hypot(to[1]).max(1.0);
        let to = [to[0] / far, to[1] / far];
        let wreath = wreath_of(lamp) * self.unit;
        let step = dist / self.unit;
        if far > 2.0 * wreath {
            // Stronger the nearer it is; a shoot only just feels it.
            let near = share(1.0 - far / (330.0 * self.unit));
            let pull = near * if t.gen == 0 { 0.16 } else { 0.03 } * step;
            return [d[0] + to[0] * pull, d[1] + to[1] * pull];
        }
        if t.gen > 0 && t.along > 0.0 && far > wreath * 1.3 {
            return d;
        }
        let spin = spin_of(lamp);
        let round = [-to[1] * spin, to[0] * spin];
        let off = ((far - wreath) / wreath).clamp(-1.0, 1.0);
        let want = unit(
            [round[0] + to[0] * off * 1.6, round[1] + to[1] * off * 1.6],
            d,
        );
        let k = (0.35 * step).min(1.0);
        [d[0] + (want[0] - d[0]) * k, d[1] + (want[1] - d[1]) * k]
    }

    /// Grows tip `i` by `dist` pixels; false when it is done (spent, out of the frame, about
    /// to grow into clutter or into another plant).
    fn grow(&mut self, i: usize, drive: &Drive<'_>, dist: f32) -> bool {
        let mut t = self.tips[i];
        t.dir = self.steer(&t, dist, drive);
        t.curl += t.tighter * dist;
        let p = [t.p[0] + t.dir[0] * dist, t.p[1] + t.dir[1] * dist];
        if !self.inside(p) || !drive.open(p) || self.taken(p, t.plant) {
            return false;
        }
        t.p = p;
        t.travelled += dist;
        t.along += dist;
        let cell = self.cell(p);
        self.ground[cell] = (t.plant, self.time);
        if t.travelled >= SEG_LEN * self.unit {
            let leafy = t.gen < 2 && t.budget.is_multiple_of(if t.gen == 0 { 2 } else { 3 });
            t.side = if leafy { -t.side } else { t.side };
            let long = (4.5 + 3.0 * self.rng.unit() as f32) * self.unit;
            self.add(Seg {
                a: t.node,
                b: p,
                gen: t.gen,
                plant: t.plant,
                born: self.time,
                along: t.along,
                leaf: if leafy { t.side * long } else { 0.0 },
            });
            t.node = p;
            t.travelled = 0.0;
            t.budget = t.budget.saturating_sub(1);
            t.shoot_in = t.shoot_in.saturating_sub(1);
            if t.shoot_in == 0 && t.gen < 2 && t.budget > 3 {
                self.shoot(&mut t);
            }
        }
        self.tips[i] = t;
        t.budget > 0
    }

    /// Tip `t` puts out a shoot that curls up.
    fn shoot(&mut self, t: &mut Tip) {
        let r = [(); 3].map(|()| self.rng.unit() as f32);
        t.shoot_in = if t.gen == 0 {
            5 + (r[0] * 4.0) as u16
        } else {
            6
        };
        if self.tips.len() >= TIPS {
            return;
        }
        let side = -t.side.signum();
        let budget = if t.gen == 0 {
            11 + (r[1] * 10.0) as u16
        } else {
            7
        };
        let long = f32::from(budget) * SEG_LEN * self.unit;
        // It turns about once and a third in all, slowly at first.
        let slow = 0.25 * r[2] / long;
        let turns = std::f32::consts::TAU * (0.8 + 0.6 * r[2]);
        self.tips.push(Tip {
            dir: rotate(t.dir, side * (0.75 + 0.4 * r[1])),
            node: t.p,
            travelled: 0.0,
            budget,
            gen: t.gen + 1,
            curl: -side * slow,
            tighter: -side * (turns - slow * long) * 2.0 / (long * long),
            shoot_in: if t.gen == 0 { 5 } else { u16::MAX },
            side: -side,
            ..*t
        });
    }

    /// What a tip leaves when it is done: a flower.
    fn end(&mut self, t: &Tip, drive: &Drive<'_>) {
        if t.along > 5.0 * self.unit {
            self.flower(t.p, if t.gen == 2 { 0.62 } else { 1.0 }, drive);
        }
    }

    /// A flower at `p`, unless one is close already.
    fn flower(&mut self, p: [f32; 2], size: f32, drive: &Drive<'_>) {
        let apart = 11.0 * self.unit;
        let now = self.time;
        let close = |f: &Flower| (f.p[0] - p[0]).hypot(f.p[1] - p[1]) < apart;
        let old = |f: &Flower| now - f.born > f.life;
        if !drive.open(p) || self.flowers.iter().any(|f| close(f) && !old(f)) {
            return;
        }
        let r = [(); 3].map(|()| self.rng.unit() as f32);
        let mut flower = Flower {
            p,
            born: now,
            size: size * (6.5 + 3.5 * r[0]) * self.unit,
            petals: 5 + u8::from(r[1] > 0.6),
            angle: r[2] * std::f32::consts::TAU,
            lamp: WILD,
            tone: None,
            turn: (r[1] - 0.5) * 0.16,
            shut: 0.0,
            burst: f32::NEG_INFINITY,
            life: LIFE.0 + (LIFE.1 - LIFE.0) * r[2],
        };
        let near = drive.lamps.nearest(p).filter(|l| {
            let far = (l.pos[0] - p[0]).hypot(l.pos[1] - p[1]);
            far < SUN * self.unit
        });
        if let Some(lamp) = near {
            flower.lamp = lamp.number;
            flower.tone = Some(lamp_tone(lamp));
            flower.petals = 3 + lamp.number % 6;
        }
        if self.flowers.len() < FLOWERS {
            self.flowers.push(flower);
        } else {
            self.flowers[self.next_flower] = flower;
            self.next_flower = (self.next_flower + 1) % FLOWERS;
        }
    }

    /// Keeps a segment, over the oldest once the ring is full.
    fn add(&mut self, seg: Seg) {
        if self.segs.len() < SEGMENTS {
            self.segs.push(seg);
        } else {
            self.segs[self.next] = seg;
            self.next = (self.next + 1) % SEGMENTS;
        }
    }

    /// A beat: a few small flowers open along the stems.
    fn bud(&mut self) {
        for _ in 0..3 {
            if self.segs.is_empty() || self.flowers.is_empty() {
                return;
            }
            // One that is there bursts a little; the rest only swell with the beat.
            let k = (self.rng.next_u64() % self.flowers.len() as u64) as usize;
            let f = self.flowers[k];
            self.pollen(f.p, f.tone, 2, 26.0);
        }
    }

    /// A wave of bloom is due: from the next lamp, or one of the flowers.
    fn start_wave(&mut self, drive: &Drive<'_>) {
        let k = self.rng.next_u64() as usize;
        let lamp = drive.lamps.whose_turn(k % drive.lamps.len().max(1));
        let flower = self.flowers.get(k % self.flowers.len().max(1)).map(|f| f.p);
        if let Some(lamp) = lamp {
            self.touched |= bit(lamp);
        }
        if let Some(at) = lamp.map(|l| l.pos).or(flower) {
            self.centre = at;
        }
    }

    /// How far the wave of bloom is past `p`, in seconds: under 0 before it gets there.
    fn wave_past(&self, p: [f32; 2]) -> f32 {
        let far = (p[0] - self.centre[0]).hypot(p[1] - self.centre[1]);
        self.moments.since() - far / (WAVE_SPEED * self.height.max(1) as f32)
    }

    /// A pulled trigger bursts every flower that opened for that lamp.
    fn burst_lamps(&mut self, drive: &Drive<'_>) {
        let pulled = self.pulls.step(&drive.lamps);
        for (lamp, _) in drive.lamps.iter().zip(pulled).filter(|(_, p)| *p) {
            self.touched |= bit(lamp);
            self.pollen(lamp.pos, Some(lamp_tone(lamp)), 40, 95.0);
            for k in 0..self.flowers.len() {
                if self.flowers[k].lamp == lamp.number {
                    self.flowers[k].burst = self.time;
                    let f = self.flowers[k];
                    self.pollen(f.p, f.tone, 5, 60.0);
                }
            }
        }
    }

    /// Throws `many` spores from `p`, up to `hard` units a second.
    fn pollen(&mut self, p: [f32; 2], tone: Option<[f32; 3]>, many: usize, hard: f32) {
        for _ in 0..many {
            if self.spores.len() >= SPORES {
                return;
            }
            let (a, b) = (self.rng.unit() as f32, self.rng.unit() as f32);
            let speed = hard * (0.25 + 0.75 * b) * self.unit;
            let (s, c) = (a * std::f32::consts::TAU).sin_cos();
            self.spores.push(Spore {
                p,
                v: [c * speed, s * speed - 6.0 * self.unit],
                left: SPORE_LIFE * (0.5 + 0.5 * b),
                tone,
            });
            self.shed += 1;
        }
    }

    /// Flowers shut under people and are shaken by them, and burst as the wave passes.
    fn tend(&mut self, drive: &Drive<'_>, dt: f32) {
        for k in 0..self.flowers.len() {
            let mut f = self.flowers[k];
            let brushed = drive.person_at(f.p);
            let shut = if brushed { 1.0 } else { 0.0 };
            if brushed && f.shut < 0.1 {
                self.pollen(f.p, f.tone, 6, 46.0);
            }
            f.shut += (shut - f.shut) * (dt * if brushed { 9.0 } else { 1.3 }).min(1.0);
            let past = self.wave_past(f.p);
            if (0.0..dt).contains(&past) {
                f.burst = self.time;
                self.pollen(f.p, f.tone, 5, 50.0);
                let [r, g, b] = f.tone.unwrap_or([1.0, 0.75, 0.95]);
                let (far, fall) = (34.0 * self.unit, 14.0 * self.unit);
                light_edges_near(
                    &mut self.glow,
                    drive.fields,
                    f.p,
                    [r, g, b, 0.25],
                    far,
                    fall,
                );
            } else if (self.rng.unit() as f32) < 0.05 * dt {
                self.pollen(f.p, f.tone, 1, 10.0);
            }
            self.flowers[k] = f;
        }
    }

    /// Pollen drifts up on the air.
    fn drift(&mut self, drive: &Drive<'_>, dt: f32) {
        let (u, t) = (self.unit, self.time);
        let mut i = 0;
        while i < self.spores.len() {
            let mut s = self.spores[i];
            s.left -= dt;
            let air = [
                12.0 * u * (s.p[1] / (37.0 * u) + t * 0.7).sin(),
                -9.0 * u + 7.0 * u * (s.p[0] / (29.0 * u) - t * 0.9).cos(),
            ];
            let ease = (1.7 * dt).min(1.0);
            s.v[0] += (air[0] - s.v[0]) * ease;
            s.v[1] += (air[1] - s.v[1]) * ease;
            if let Some(out) = drive.away_from_people(s.p, 4.0) {
                s.v = [out[0] * 40.0 * u, out[1] * 40.0 * u];
            }
            s.p = [s.p[0] + s.v[0] * dt, s.p[1] + s.v[1] * dt];
            if s.left <= 0.0 || !s.p[0].is_finite() || !s.p[1].is_finite() {
                self.spores.swap_remove(i);
            } else {
                self.spores[i] = s;
                i += 1;
            }
        }
    }

    /// Draws the plant in `color` onto true black.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        let alpha = alpha * (0.45 + 0.55 * drive.strength());
        self.glow.draw(out);
        for lamp in drive.lamps.iter().take(MAX_LAMPS) {
            let [r, g, b] = lamp_tone(lamp);
            let lit = [r, g, b, alpha * (0.22 + 0.3 * share(lamp.trigger))];
            light_edges_near(
                out,
                drive.fields,
                lamp.pos,
                lit,
                70.0 * self.unit,
                28.0 * self.unit,
            );
        }
        self.draw_stems(out, rgb, alpha, drive);
        for t in &self.tips {
            let r = f64::from(self.unit * if t.gen == 0 { 2.2 } else { 1.5 });
            light::radial_add(out, vec(t.p), r * 2.0, |d, _| {
                light::tint(rgb, alpha * 0.9 * light::glow(d, r), 0.6)
            });
        }
        self.draw_flowers(out, rgb, alpha, drive);
        for s in &self.spores {
            let fade = share(s.left / SPORE_LIFE * 2.5);
            let blink = 0.65 + 0.35 * (self.time * 5.0 + s.p[0]).sin();
            let tone = s.tone.unwrap_or_else(|| bloom_tone(rgb, 0.07));
            dot(out, s.p, light::tint(tone, alpha * fade * blink, 0.35));
        }
        self.bloom.finish(out, 1.0);
        mask_unreached(out, drive.fields);
        cap_out_rgb(out);
        self.fade.apply(out);
    }

    /// How much of segment `k` is left before it withers or is grown over, 0 to 1.
    fn left_of(&self, k: usize, s: &Seg) -> f32 {
        let age = self.time - s.born;
        let old = share((life_of(s.plant) - age) / 4.0);
        if self.segs.len() < SEGMENTS {
            return old;
        }
        let turns = (k + SEGMENTS - self.next) % SEGMENTS;
        old.min(share(turns as f32 / FADING as f32))
    }

    fn draw_stems(&self, out: &mut Rgba, rgb: [f32; 3], alpha: f32, drive: &Drive<'_>) {
        let (now, u) = (self.time, self.unit);
        // Deep and a little bluer at the root, the tint itself in the tendrils.
        let deep = mix(turned(rgb, 0.07), shade(turned(rgb, 0.07)), 0.45);
        let tones = [deep, mix(deep, rgb, 0.6), rgb];
        let (beat_at, beat) = self.beat_at;
        let shot = (now - beat_at) * 230.0 * u;
        for (k, s) in self.segs.iter().enumerate() {
            let left = self.left_of(k, s);
            if left <= 0.01 {
                continue;
            }
            let gen = usize::from(s.gen).min(2);
            // Sap: a packet of light every so often up each plant, and one with each beat.
            let sap =
                (s.along / (75.0 * u) - now * 0.55 + f32::from(s.plant) * 0.37).rem_euclid(1.0);
            let sap = (-((sap - 0.5) * 7.0).powi(2)).exp();
            let off = (s.along - shot) / (16.0 * u);
            let beat = beat * (-off * off).exp();
            let wave = swell(self.wave_past(s.b), 0.08, 0.55);
            let mut tone = tones[gen];
            if let Some(lamp) = drive.lamps.nearest(s.b) {
                let far = (s.b[0] - lamp.pos[0]).hypot(s.b[1] - lamp.pos[1]);
                let near = share(1.0 - far / (SUN * 0.8 * u));
                tone = mix(tone, lamp_tone(lamp), 0.65 * near);
            }
            let hush = if drive.person_at(s.b) { 0.4 } else { 1.0 };
            let bright = alpha * left * hush;
            let lit = bright * (0.42 + 0.3 * sap + 0.6 * beat + 0.45 * wave).min(1.0);
            let hot = 0.3 * sap + 0.65 * beat + 0.55 * wave;
            // Thick at the root, thin at the tip.
            let tip = share(s.along / (f32::from(STEM) * SEG_LEN * u));
            let half = f64::from([1.75 - 0.95 * tip, 0.9, 0.6][gen] * u.max(0.7));
            light::segment(out, vec(s.a), vec(s.b), half + 2.2, false, |d, _| {
                let core = light::disc(d, half);
                let halo = 0.3 * light::glow(d, half * 1.6);
                light::tint(tone, lit * core.max(halo), hot * core)
            });
            if s.leaf != 0.0 {
                let open = overshoot((now - s.born) / 0.9) * left;
                leaf(out, s, open, tone, bright * (0.5 + 0.4 * beat + 0.4 * wave));
            }
        }
    }

    fn draw_flowers(&self, out: &mut Rgba, rgb: [f32; 3], alpha: f32, drive: &Drive<'_>) {
        let now = self.time;
        let pulse = share(drive.beat);
        for f in &self.flowers {
            let age = now - f.born;
            let left = share((f.life - age) / 3.0);
            if left <= 0.01 {
                continue;
            }
            let burst = swell(now - f.burst, 0.07, 0.6);
            let breath = 0.94 + 0.06 * (now * 1.1 + f.angle).sin();
            let open = overshoot(age / 0.7) * breath * (1.0 - 0.75 * f.shut);
            let r = f.size * open * left * (1.0 + 0.3 * pulse + 0.65 * burst);
            if r < 0.4 {
                continue;
            }
            let tone = f.tone.unwrap_or_else(|| bloom_tone(rgb, f.turn));
            let inner = shade(turned(tone, 0.05));
            let (half, turn) = (f32::from(f.petals) * 0.5, f.angle + now * 0.05);
            let heart = turned(tone, 0.2);
            let bright = alpha * left * (0.72 + 0.28 * pulse.max(burst));
            light::radial(out, vec(f.p), f64::from(r) + 1.0, |d, at| {
                let d = d as f32;
                let lobe = (half * ((at.y as f32).atan2(at.x as f32) + turn))
                    .cos()
                    .abs();
                let edge = r * (0.42 + 0.58 * lobe.sqrt());
                let cover = share(edge - d + 0.5);
                let out_there = share(d / r);
                // Dark toward the heart, light at the rim, a vein down each petal.
                let vein = 0.25 * lobe.powi(12) * out_there;
                let petal = mix(inner, tone, share(0.25 + 1.1 * out_there));
                let core = (-(d / (0.24 * r)).powi(2)).exp();
                let hot = share(0.75 * core + vein + 0.7 * burst * (1.0 - 0.5 * out_there));
                let k = cover * (0.5 + 0.5 * out_there).max(core);
                light::tint(mix(petal, heart, core), bright * k, hot)
            });
        }
    }

    /// The lamps something happened to since this was last asked, a bit each by their number:
    /// what a rumble answers to. Here, its flowers bursting.
    pub fn take_touches(&mut self) -> u32 {
        std::mem::take(&mut self.touched)
    }

    /// The places it sprouts from.
    #[must_use]
    pub fn seeds(&self) -> &[[f32; 2]] {
        &self.seeds
    }

    /// Every segment's two ends.
    pub fn segments(&self) -> impl Iterator<Item = ([f32; 2], [f32; 2])> + '_ {
        self.segs.iter().map(|s| (s.a, s.b))
    }

    /// Where every flower is, and the lamp it opened for.
    pub fn flowers(&self) -> impl Iterator<Item = ([f32; 2], Option<u8>)> + '_ {
        let of = |f: &Flower| (f.p, (f.lamp != WILD).then_some(f.lamp));
        self.flowers.iter().map(of)
    }

    /// How many tips are growing.
    #[must_use]
    pub fn tip_count(&self) -> usize {
        self.tips.len()
    }

    /// How many spores are in the air, and how many have been shed in all.
    #[must_use]
    pub fn spores(&self) -> (usize, u64) {
        (self.spores.len(), self.shed)
    }

    /// The capacities of every buffer: unchanged from one frame to the next once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 7] {
        [
            self.seeds.capacity(),
            self.tips.capacity(),
            self.segs.capacity(),
            self.flowers.capacity(),
            self.spores.capacity(),
            self.glow.capacity(),
            self.bloom.capacity(),
        ]
    }
}

/// The colour of a flower on a plant tinted `rgb`: across the wheel from it, `turn` off that.
fn bloom_tone(rgb: [f32; 3], turn: f32) -> [f32; 3] {
    turned(rgb, 0.46 + f64::from(turn))
}

/// Draws the leaf at the end of `s`, `open` of the way out.
fn leaf(out: &mut Rgba, s: &Seg, open: f32, tone: [f32; 3], bright: f32) {
    let along = unit([s.b[0] - s.a[0], s.b[1] - s.a[1]], [0.0, -1.0]);
    let way = rotate(along, 0.85 * s.leaf.signum());
    let long = s.leaf.abs() * open;
    let end = [s.b[0] + way[0] * long, s.b[1] + way[1] * long];
    let wide = f64::from(long * 0.3);
    light::segment(out, vec(s.b), vec(end), wide + 1.0, true, |d, k| {
        let half = wide * (std::f64::consts::PI * k.powf(0.75)).sin();
        let vein = 0.35 * light::glow(d, 0.7);
        let lit = light::disc(d, half.max(0.3)) * (0.7 + 0.3 * k as f32 + vein);
        light::tint(tone, bright * lit, vein * 0.6)
    });
}

#[cfg(test)]
#[path = "vines_tests.rs"]
mod tests;
