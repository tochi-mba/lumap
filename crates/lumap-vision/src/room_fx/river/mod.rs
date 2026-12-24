//! Steer the river: one thin stream of light finds its way down the wall round the room's real
//! things, and people turn it with banks of light they draw in its way.
//!
//! The water is real: [`DROPS`] drops that push each other apart and hold together, so it runs
//! along a shelf and falls off its end, fills a hollow and spills over at its lowest point,
//! parts and joins. Dry seeds lie where it does not come by itself; led to one, it opens a flower
//! of light. With nobody there the spring wanders now and then and the river finds another way.
//!
//! Everything is reckoned in units of a 360th of the picture's height, so a bigger picture has
//! the same water and costs only its pixels. Every buffer is made once.

mod banks;
mod bed;
mod flowers;
mod garden;
mod paint;
mod water;

pub use water::DROPS;

use super::fx_kit::{Afterglow, BigMoments};
use super::nature::{share, Drive};
use super::MAX_LAMPS;
use crate::image::Rgba;
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use banks::Banks;
use bed::Bed;
use garden::Garden;
use paint::Film;
use water::{Drop, Water};

/// How high the wall is, in units.
const HIGH: f32 = 360.0;
/// How wide it can be at most.
const WIDEST: f32 = 1300.0;
/// The side of a cell of the bed, and of the map of where it is wet, in units.
const CELL: f32 = 2.0;
const WET: f32 = 4.0;
/// How near a drop's middle comes to a thing, in units.
const SKIN: f32 = 2.2;
/// Gravity, in units a second squared, how fast the wall slows the water, and the fastest it
/// ever goes: under half a bank's thickness a step, so nothing is ever jumped.
const GRAVITY: f32 = 330.0;
const DRAG: f32 = 1.25;
const FASTEST: f32 = 300.0;
/// How far the wall's lean turns the water aside, and how it is drawn to where it is wet.
const LEANS: f32 = 0.62;
const DRAWN: f32 = 420.0;
/// Drops a second out of the spring, and what a full beat and the big moment add.
const SPRING: f32 = 120.0;
const SURGE: f32 = 1.2;
const FLOOD: f32 = 0.5;
/// How long the spring runs gold, in seconds.
const GOLD: f32 = 5.0;
/// Seconds of the longest step the water takes at once.
const STEP: f32 = 1.0 / 60.0;
/// The seconds between two wanders of the spring.
const WANDERS: [f64; 2] = [38.0, 70.0];
/// The most motes in the air: spray, and petals of the big moment.
const MOTES: usize = 220;
/// How often the water's push is told to a hand, in seconds, and how many units of it a second
/// are the hardest push.
const PUSHES: f32 = 0.12;
const HARD: f32 = 900.0;

/// A speck of light that is no water: spray where it knocks, a petal that rises.
#[derive(Debug, Clone, Copy)]
struct Mote {
    p: [f32; 2],
    v: [f32; 2],
    age: f32,
    life: f32,
    /// The flower's tone it is a petal of; `None` for spray.
    petal: Option<usize>,
}

/// The Steer the river simulation.
#[derive(Debug, Clone)]
pub struct River {
    width: u32,
    height: u32,
    /// How many pixels a unit is, and how wide the wall is in units.
    unit: f32,
    wide: f32,
    bed: Bed,
    clutter: bool,
    water: Water,
    banks: Banks,
    garden: Garden,
    motes: Vec<Mote>,
    /// Where water has been lately, 0 to 1, on cells [`WET`] units wide.
    wet: Vec<f32>,
    damp: (usize, usize),
    /// Where the spring is, where it is going, and how long until it wanders again.
    spring: f32,
    spring_to: f32,
    stays: f32,
    owed: f32,
    surge: f32,
    hit_was: f32,
    gold: f32,
    moments: BigMoments,
    moment: f32,
    since_push: f32,
    push: (u32, f32),
    clock: f64,
    rng: Rng,
    film: Film,
    glow: Afterglow,
}

/// How far the wall leans at `p` (units) at `t` seconds, from -1 to 1: a slow landscape nobody
/// sees, which the river finds its way through on a bare wall. It drifts, so the way changes.
fn lean(p: [f32; 2], t: f32) -> f32 {
    let [x, y] = p;
    0.50 * (y / 41.0 + 1.5 * (x / 113.0 + t / 47.0).sin() + 0.6).sin()
        + 0.32 * (x / 61.0 - y / 83.0 + t / 31.0).sin()
        + 0.18 * (y / 19.0 + x / 37.0 - t / 23.0).sin()
}

impl River {
    /// A dry wall of `fields`' size, its things worked out and its seeds laid.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let unit = h as f32 / HIGH;
        let wide = (w as f32 / unit).clamp(40.0, WIDEST);
        let mut rng = Rng::new(seed);
        let bed = made_bed(fields, wide, unit, true);
        let garden = Garden::new(&bed, &mut rng);
        let damp = ((wide / WET).ceil() as usize, (HIGH / WET) as usize);
        let mut out = Self {
            width: w,
            height: h,
            unit,
            wide,
            clutter: true,
            water: Water::new(wide),
            banks: Banks::new(bed.cols, bed.rows),
            film: Film::new((w, h), (bed.cols, bed.rows)),
            glow: Afterglow::new(w, h),
            bed,
            garden,
            motes: Vec::with_capacity(MOTES),
            wet: vec![0.0; damp.0 * damp.1],
            damp,
            spring: 0.0,
            spring_to: 0.0,
            stays: WANDERS[0] as f32,
            owed: 0.0,
            surge: 0.0,
            hit_was: 0.0,
            gold: 0.0,
            moments: BigMoments::new(seed ^ 0x90_1d, 70.0, 110.0),
            moment: f32::INFINITY,
            since_push: 0.0,
            push: (0, 0.0),
            clock: 0.0,
            rng,
        };
        out.spring = out.open_place(0.36 * wide);
        out.spring_to = out.spring;
        out
    }

    /// The place nearest `x` a spring can come out.
    fn open_place(&self, x: f32) -> f32 {
        let top = &self.bed.top;
        let inside = |c: &usize| {
            let at = (*c as f32 + 0.5) * CELL / self.wide;
            (0.12..0.88).contains(&at) && top[*c].is_finite()
        };
        let off = |c: &usize| ((*c as f32 + 0.5) * CELL - x).abs();
        (0..top.len())
            .filter(inside)
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .map_or(self.wide * 0.5, |c| (c as f32 + 0.5) * CELL)
    }

    /// Moves the river on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.clock += f64::from(dt);
        if drive.respect_clutter != self.clutter {
            self.clutter = drive.respect_clutter;
            self.bed = made_bed(drive.fields, self.wide, self.unit, self.clutter);
        }
        self.banks.step(&drive.lamps, self.unit, dt);
        self.wander(dt);
        let hit = drive.hit();
        if hit > 0.6 && self.hit_was <= 0.6 {
            self.surge = 1.0;
        }
        self.hit_was = hit;
        self.moment += dt;
        if self.moments.step(dt, hit) {
            self.begin_moment();
        }
        let people = drive.people.data.iter().any(|v| *v > 0);
        let steps = (dt / STEP - 0.01).ceil().clamp(1.0, 6.0);
        for _ in 0..steps as usize {
            self.flow(drive, people, dt / steps);
        }
        self.dampen(dt);
        let (wet, damp) = (&self.wet, self.damp);
        let how_wet = |p: [f32; 2]| wetness(wet, damp, p);
        if self.garden.step(&self.water, &mut self.rng, how_wet, dt) {
            self.begin_moment();
        }
        self.spray(dt);
        self.feel(dt);
    }

    /// The spring wanders now and then, but never while somebody plays.
    fn wander(&mut self, dt: f32) {
        if !self.banks.played() {
            self.stays -= dt;
        }
        if self.stays <= 0.0 {
            self.stays = self.rng.range(WANDERS[0], WANDERS[1]) as f32;
            let to = self.rng.range(0.14, 0.86) as f32 * self.wide;
            self.spring_to = self.open_place(to);
        }
        self.spring += (self.spring_to - self.spring) * (1.0 - (-0.5 * dt).exp());
    }

    /// The river's big moment: it runs gold from the spring down, and petals rise off every
    /// flower that stands.
    fn begin_moment(&mut self) {
        self.gold = GOLD;
        self.moment = 0.0;
        for s in &self.garden.seeds {
            if s.grown < 0.5 {
                continue;
            }
            for _ in 0..16 {
                if self.motes.len() == MOTES {
                    break;
                }
                let turn = self.rng.range(-2.6, -0.5) as f32;
                let fast = self.rng.range(18.0, 60.0) as f32;
                self.motes.push(Mote {
                    p: [s.at[0], s.at[1] - 50.0 * s.grown],
                    v: [fast * turn.cos(), fast * turn.sin()],
                    age: 0.0,
                    life: self.rng.range(2.5, 5.0) as f32,
                    petal: Some(s.tone),
                });
            }
        }
    }

    /// One step of the water, `dt` seconds long.
    fn flow(&mut self, drive: &Drive<'_>, people: bool, dt: f32) {
        self.surge *= (-dt / 0.18).exp();
        self.gold = (self.gold - dt).max(0.0);
        self.pour(drive, dt);
        let t = (self.clock % 1.0e5) as f32;
        let slow = |fast: f32| (-DRAG * (1.0 + fast / 420.0) * dt).exp();
        let (wet, (cols, rows)) = (&self.wet, self.damp);
        for d in &mut self.water.drops {
            let along = |v: f32, n: usize| ((v / WET).max(0.0) as usize).min(n - 1);
            let (x, y) = (along(d.p[0], cols), along(d.p[1], rows));
            let row = &wet[y * cols..(y + 1) * cols];
            let pull = 0.5 * (row[(x + 1).min(cols - 1)] - row[x.saturating_sub(1)]);
            let side = lean(d.p, t) * GRAVITY * LEANS + pull * DRAWN;
            let v = [d.v[0] + side * dt, d.v[1] + GRAVITY * dt];
            let keep = slow(v[0].hypot(v[1]));
            d.v = [v[0] * keep, v[1] * keep];
        }
        self.water.smooth();
        self.water.run(dt);
        self.keep_out();
        self.banks.hold(&mut self.water);
        if people {
            for d in &mut self.water.drops {
                let at = [d.p[0] * self.unit, d.p[1] * self.unit];
                if let Some(way) = drive.away_from_people(at, 3.0 * self.unit.max(0.4)) {
                    d.p = [d.p[0] + way[0] * 2.5, d.p[1] + way[1] * 2.5];
                }
            }
        }
        // The room's things last: whatever pushed, no drop ends a step inside one.
        self.keep_out();
        self.water.settle(dt, FASTEST);
    }

    /// Moves every drop that came too near a thing back out of it.
    fn keep_out(&mut self) {
        for d in &mut self.water.drops {
            for _ in 0..3 {
                let (far, way) = self.bed.at(d.p);
                if far >= SKIN {
                    break;
                }
                let by = SKIN - far + 0.02;
                d.p = [d.p[0] + way[0] * by, d.p[1] + way[1] * by];
            }
        }
    }

    /// Lets the spring's drops out: more on a beat and at the big moment, fewer at a low
    /// intensity.
    fn pour(&mut self, drive: &Drive<'_>, dt: f32) {
        let flood = if self.gold > 0.0 { FLOOD } else { 0.0 };
        let calm = 0.55 + 0.6 * drive.strength();
        let more = 1.0 + SURGE * self.surge * (0.4 + 0.6 * share(drive.beat)) + flood;
        self.owed = (self.owed + SPRING * calm * more * dt).min(8.0);
        let c = ((self.spring / CELL) as usize).min(self.bed.top.len() - 1);
        let top = if self.bed.top[c].is_finite() {
            self.bed.top[c]
        } else {
            0.0
        };
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            let side = (self.rng.unit() as f32 - 0.5) * 11.0;
            let deep = self.rng.unit() as f32 * 4.0;
            // Over the top of the picture, or just under a thing that stands there.
            let y = if top > 0.0 {
                top + 5.0 + deep
            } else {
                -3.0 - deep
            };
            let p = [self.spring + side, y];
            if self.bed.at([p[0], p[1].max(1.0)]).0 < SKIN {
                continue;
            }
            self.water.pour(Drop {
                p,
                v: [0.0, 130.0],
                glow: self.surge * share(0.35 + drive.beat),
                gold: share(self.gold),
                own: self.rng.unit() as f32,
                ..Drop::default()
            });
        }
    }

    /// Where water is gets wet, and dries again.
    fn dampen(&mut self, dt: f32) {
        let dry = (-dt / 3.2).exp();
        for w in &mut self.wet {
            *w = if *w > 0.002 { *w * dry } else { 0.0 };
        }
        for d in &self.water.drops {
            let (x, y) = (d.p[0] / WET, d.p[1] / WET);
            if x >= 0.0 && y >= 0.0 && (x as usize) < self.damp.0 && (y as usize) < self.damp.1 {
                let w = &mut self.wet[y as usize * self.damp.0 + x as usize];
                *w = (*w + 1.6 * dt * d.there).min(1.0);
            }
        }
    }

    /// Throws spray where the water knocks, and moves every mote on.
    fn spray(&mut self, dt: f32) {
        for d in &self.water.drops {
            if d.foam < 0.55 || self.motes.len() == MOTES {
                continue;
            }
            if self.rng.unit() as f32 > 2.2 * dt {
                continue;
            }
            let turn = self.rng.range(-2.7, -0.4) as f32;
            let fast = self.rng.range(30.0, 95.0) as f32 * d.foam;
            self.motes.push(Mote {
                p: d.p,
                v: [fast * turn.cos() + 0.3 * d.v[0], fast * turn.sin()],
                age: 0.0,
                life: self.rng.range(0.3, 0.8) as f32,
                petal: None,
            });
        }
        let t = (self.clock % 1.0e5) as f32;
        for m in &mut self.motes {
            m.age += dt;
            if m.petal.is_some() {
                let sway = 14.0 * (t * 1.7 + m.life * 9.0).sin();
                let ease = 1.0 - (-1.6 * dt).exp();
                m.v[0] += (sway - m.v[0]) * ease;
                m.v[1] += (-17.0 - m.v[1]) * ease;
            } else {
                m.v[1] += 0.8 * GRAVITY * dt;
            }
            m.p = [m.p[0] + m.v[0] * dt, m.p[1] + m.v[1] * dt];
        }
        self.motes.retain(|m| m.age < m.life);
    }

    /// Works out what the hands that hold a bank feel.
    fn feel(&mut self, dt: f32) {
        self.since_push += dt;
        if self.since_push < PUSHES {
            return;
        }
        let pushed = self.banks.take_pushed();
        let (mut who, mut hard) = (0u32, 0.0f32);
        for (i, sum) in pushed.iter().enumerate().take(MAX_LAMPS) {
            let push = sum / self.since_push / HARD;
            if push > 0.08 {
                who |= 1 << i;
                hard = hard.max(push.min(1.0));
            }
        }
        self.since_push = 0.0;
        self.push = (who, hard);
    }

    /// The lamps whose banks the water leaned on since this was last asked, a bit each (bit `n`
    /// is the lamp numbered `n`), and how hard, 0 to 1.
    pub fn take_push(&mut self) -> (u32, f32) {
        std::mem::take(&mut self.push)
    }

    /// Draws the river, its banks and its flowers in `color` onto true black.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        paint::draw(self, out, color, drive);
    }

    /// How many drops are on the wall, and how many wait at the spring: together always
    /// [`DROPS`].
    #[must_use]
    pub fn drops(&self) -> [usize; 2] {
        [self.water.drops.len(), self.water.waiting()]
    }

    /// Where every drop on the wall is, in the frame's pixels.
    pub fn places(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let unit = self.unit;
        self.water
            .drops
            .iter()
            .map(move |d| [d.p[0] * unit, d.p[1] * unit])
    }

    /// Every seed: where it lies, in the frame's pixels, and how far its flower has opened, 0
    /// to 1.
    pub fn seeds(&self) -> impl Iterator<Item = ([f32; 2], f32)> + '_ {
        let unit = self.unit;
        let seeds = self.garden.seeds.iter();
        seeds.map(move |s| ([s.at[0] * unit, s.at[1] * unit], s.grown))
    }

    /// How many pieces of bank stand.
    #[must_use]
    pub fn banks(&self) -> usize {
        self.banks.pieces.len()
    }

    /// The capacities of every buffer together: unchanged from one frame to the next.
    #[must_use]
    pub fn capacity(&self) -> usize {
        let parts = [self.motes.capacity(), self.wet.capacity()];
        parts.iter().sum::<usize>()
            + self.water.capacities().iter().sum::<usize>()
            + self.banks.capacities().iter().sum::<usize>()
            + self.garden.capacities().iter().sum::<usize>()
            + self.film.capacity()
            + self.glow.capacity()
    }
}

/// The bed of `fields` on a wall `wide` units across. A room whose things leave the water no
/// place to begin has none, and the river runs down the bare wall.
fn made_bed(fields: &RoomFields, wide: f32, unit: f32, clutter: bool) -> Bed {
    let size = ((wide / CELL).ceil() as usize, (HIGH / CELL) as usize);
    let bed = Bed::new(fields, size, unit, clutter);
    if bed.top.iter().any(|t| t.is_finite()) {
        bed
    } else {
        Bed::new(&RoomFields::default(), size, unit, false)
    }
}

/// How wet `p` (units) is.
fn wetness(wet: &[f32], (cols, rows): (usize, usize), p: [f32; 2]) -> f32 {
    let along = |v: f32, n: usize| ((v / WET).max(0.0) as usize).min(n - 1);
    wet[along(p[1], rows) * cols + along(p[0], cols)]
}

#[cfg(test)]
mod tests;
