//! Dome over Your Mug: a glass snow globe drawn round a real object.
//!
//! `glass` works out where the glass stands, the simulation here moves the flakes, and `draw`
//! turns both into light. A flake has a place in the round of the dome (`u` across, `z` toward
//! you, `v` up), so near ones are larger, softer and faster, far ones pass behind the object,
//! and a stir turns them all round the middle. A flake that comes down rests, and what rests
//! is drawn as a soft drift on the object's own top edge and on the floor. After a hard stir
//! most of it is down again in about 20 seconds.
//!
//! Everything follows from the seed and the inputs: the same ones give the same pictures.

mod draw;
mod glass;

use super::rng::Rng;
use super::STEP;
pub use glass::{Bounds, DomeGeometry};
use lumap_core::snow_dome::DomeParticleKind;
use std::f64::consts::TAU;

/// The fewest and the most flakes in a dome; how many follows from its size.
const FLAKES: (usize, usize) = (110, 340);
/// The most sub-steps one call to [`SnowDomeSim::step`] runs; a longer gap is dropped.
const MAX_STEPS: u32 = 60;
/// How long a stir takes to die down by two thirds, in seconds.
const STIR_FADES: f64 = 4.2;
/// Flakes only come to rest once the stir is under this.
const STILL: f64 = 0.35;
/// The least time between two stirs that lift the snow, in seconds. With the drift's own slow
/// rise this keeps a dome shaken without pause far under three flashes a second.
const STIR_REST: f64 = 0.6;
/// How long a flake rests before it melts and falls again from the top, in seconds.
const RESTS: (f64, f64) = (25.0, 85.0);
/// How long the dome stands still before it stirs by itself, in seconds.
const ALONE: (f64, f64) = (70.0, 130.0);
/// How strongly it stirs by itself.
const ALONE_STIR: f64 = 0.5;
/// How much of a stir is left when the room is to be calm.
const CALM: f64 = 0.35;
/// How long a new flake takes to show, and one that turns into another kind to go and come.
const SHOWS: f64 = 1.2;
const TURNS: f64 = 0.5;
/// Columns the drifts are kept in, across the dome.
const COLUMNS: usize = 72;
/// How long a drift takes to rise and to go, in seconds.
const DRIFT_RISES: f64 = 2.5;
const DRIFT_GOES: f64 = 0.4;
/// How near the middle (by `z`) a flake has to be to land on the object.
const ON_OBJECT: f64 = 0.45;

/// Where a flake is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In the air.
    Air,
    /// At rest on the floor of the dome.
    Floor,
    /// At rest on the object's top edge.
    Object,
}

/// One flake of snow, gold, petals or ash.
#[derive(Debug, Clone, Copy)]
pub struct Flake {
    /// Across the dome, -1 to 1.
    pub u: f64,
    /// Toward you, -1 (behind the object) to 1 (in front of it).
    pub z: f64,
    /// Up the dome, 0 the floor to 1 the top.
    pub v: f64,
    /// How fast it moves along `u`, `z` and `v`, a second.
    speed: [f64; 3],
    /// Its size among its fellows, 0.7 to 1.4.
    size: f64,
    /// Its own place in every wave, so no two flakes sway or glint together.
    phase: f64,
    /// How fast it tumbles, in radians a second.
    spin: f64,
    /// What it is.
    pub kind: DomeParticleKind,
    /// When it turns into what the dome holds now, if it is still something else.
    turns_at: Option<f64>,
    /// When it last appeared, or turned.
    shown_at: f64,
    /// Where it is.
    pub place: Place,
    /// Seconds of rest left.
    rest: f64,
}

/// How deep the snow lies in each column, 0 to 1, and what colour it is.
#[derive(Debug, Clone)]
struct Drift {
    deep: [f64; COLUMNS],
    /// How much of it is each kind, in the order of [`kind_index`].
    mix: [f64; 4],
}

/// A dome and everything that moves in it.
#[derive(Debug, Clone)]
pub struct SnowDomeSim {
    geom: DomeGeometry,
    glass: draw::Glass,
    flakes: Vec<Flake>,
    floor: Drift,
    object: Drift,
    rng: Rng,
    time: f64,
    pending: f64,
    /// How stirred it is, 0 to 1.
    stirred: f64,
    lifted_at: f64,
    alone_at: f64,
    kind: DomeParticleKind,
    calm: bool,
    canvas: Vec<[f32; 3]>,
}

fn kind_index(kind: DomeParticleKind) -> usize {
    match kind {
        DomeParticleKind::Snow => 0,
        DomeParticleKind::Gold => 1,
        DomeParticleKind::Petals => 2,
        DomeParticleKind::Ash => 3,
    }
}

/// How fast a kind falls, in dome heights a second, and how far it sways.
fn falls(kind: DomeParticleKind) -> (f64, f64) {
    match kind {
        DomeParticleKind::Snow => (0.115, 0.05),
        DomeParticleKind::Gold => (0.10, 0.035),
        DomeParticleKind::Petals => (0.095, 0.13),
        DomeParticleKind::Ash => (0.085, 0.08),
    }
}

impl SnowDomeSim {
    /// A dome round `geom` with its snow lying still and a few flakes in the air.
    #[must_use]
    pub fn new(geom: DomeGeometry, kind: DomeParticleKind, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let alone_at = rng.range(ALONE.0, ALONE.1);
        let drift = Drift {
            deep: [0.0; COLUMNS],
            mix: [0.0; 4],
        };
        let mut sim = Self {
            glass: draw::Glass::of(&geom),
            geom,
            flakes: Vec::new(),
            floor: drift.clone(),
            object: drift,
            rng,
            time: 0.0,
            pending: 0.0,
            stirred: 0.0,
            lifted_at: -STIR_REST,
            alone_at,
            kind,
            calm: false,
            canvas: Vec::new(),
        };
        sim.fill();
        sim.settle_drifts(f64::INFINITY);
        sim
    }

    /// Brings the number of flakes to what the size of the dome asks for.
    fn fill(&mut self) {
        let g = &self.geom;
        let area = g.rx * g.tall / (g.unit * g.unit);
        let want = ((area / 28.0) as usize).clamp(FLAKES.0, FLAKES.1);
        self.flakes.truncate(want);
        while self.flakes.len() < want {
            let mut f = self.new_flake();
            f.shown_at = self.time - SHOWS;
            f.v *= self.rng.unit().sqrt();
            if self.rng.unit() < 0.86 {
                f.rest = self.rng.range(1.0, RESTS.1);
                (f.v, f.place) = self
                    .top_under(&f)
                    .filter(|_| f.z.abs() < ON_OBJECT)
                    .map_or((0.0, Place::Floor), |top| (top, Place::Object));
            }
            self.flakes.push(f);
        }
    }

    /// A flake at the top of the dome that begins to show now.
    fn new_flake(&mut self) -> Flake {
        // Even over the round of the dome, each just under the glass above it.
        let out = self.rng.unit().sqrt() * 0.92;
        let (sin, cos) = self.rng.range(0.0, TAU).sin_cos();
        let v = self.geom.ceiling(out / 0.95) * self.rng.range(0.82, 0.97);
        let mut f = Flake {
            u: cos * out,
            z: sin * out,
            v,
            speed: [0.0; 3],
            size: 0.7 + 0.7 * self.rng.unit().powi(2),
            phase: self.rng.range(0.0, TAU),
            spin: self.rng.range(-2.4, 2.4),
            kind: self.kind,
            turns_at: None,
            shown_at: self.time,
            place: Place::Air,
            rest: self.rng.range(RESTS.0, RESTS.1),
        };
        self.hold_inside(&mut f);
        f
    }

    /// Moves the dome to `geom` with everything in it: when its object is moved or reshaped.
    pub fn set_geometry(&mut self, geom: DomeGeometry) {
        self.glass = draw::Glass::of(&geom);
        self.geom = geom;
        let mut flakes = std::mem::take(&mut self.flakes);
        for f in &mut flakes {
            if f.place == Place::Object {
                match self.top_under(f) {
                    Some(top) => f.v = top,
                    None => f.place = Place::Air,
                }
            }
            self.hold_inside(f);
        }
        self.flakes = flakes;
        self.fill();
    }

    /// What falls from now on. The flakes there turn into it one by one over `over` seconds.
    pub fn set_kind(&mut self, kind: DomeParticleKind, over: f64) {
        if kind == self.kind {
            return;
        }
        self.kind = kind;
        for f in &mut self.flakes {
            let wait = self.rng.unit() * over.max(0.0);
            f.turns_at = (f.kind != kind).then_some(self.time + TURNS + wait);
        }
    }

    /// Keeps the dome quiet: a shake only lifts the snow a little, nothing glints, and it does
    /// not stir by itself.
    pub fn set_calm(&mut self, calm: bool) {
        self.calm = calm;
    }

    /// Throws all the snow up into a swirl.
    pub fn shake(&mut self) {
        self.stir(1.0);
    }

    /// Stirs the snow by `strength` (0 to 1): how much of it lifts, how high and how fast it
    /// turns. Stirs that come too soon after one another keep it moving but lift no more.
    pub fn stir(&mut self, strength: f64) {
        if !strength.is_finite() || strength <= 0.0 {
            return;
        }
        let share = strength.min(1.0);
        let s = share * if self.calm { CALM } else { 1.0 };
        self.stirred = self.stirred.max(s);
        self.alone_at = self.time + self.rng.range(ALONE.0, ALONE.1);
        if self.time - self.lifted_at < STIR_REST {
            return;
        }
        self.lifted_at = self.time;
        for f in &mut self.flakes {
            if f.place != Place::Air && self.rng.unit() >= share {
                continue;
            }
            f.place = Place::Air;
            f.rest = self.rng.range(RESTS.0, RESTS.1);
            let kick = s * self.rng.range(0.35, 1.5);
            f.speed[0] += s * (self.rng.range(-0.7, 0.7) - 1.6 * f.z);
            f.speed[1] += s * (self.rng.range(-0.7, 0.7) + 1.6 * f.u);
            f.speed[2] = f.speed[2].max(0.0) + kick;
        }
    }

    /// Stirs the snow when a hand or a shadow at pixel (`x`, `y`) is inside the glass. True
    /// when it was.
    pub fn touch(&mut self, x: f64, y: f64, strength: f64) -> bool {
        let inside = self.geom.inside(x, y) >= 0.0;
        if inside {
            self.stir(strength);
        }
        inside
    }

    /// Moves everything on by `dt` seconds, in fixed sub-steps.
    pub fn step(&mut self, dt: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.pending += dt;
        let mut steps = 0;
        while self.pending >= STEP - 1e-9 && steps < MAX_STEPS {
            self.pending -= STEP;
            self.time += STEP;
            self.step_one();
            steps += 1;
        }
        self.pending = self.pending.clamp(0.0, STEP);
        self.settle_drifts(f64::from(steps) * STEP);
    }

    fn step_one(&mut self) {
        self.stirred *= 1.0 - STEP / STIR_FADES;
        if self.time >= self.alone_at {
            self.alone_at = self.time + self.rng.range(ALONE.0, ALONE.1);
            if !self.calm {
                self.stir(ALONE_STIR);
            }
        }
        let mut flakes = std::mem::take(&mut self.flakes);
        for f in &mut flakes {
            if f.turns_at.is_some_and(|at| self.time >= at) {
                (f.kind, f.turns_at, f.shown_at) = (self.kind, None, self.time);
            }
            if f.place == Place::Air {
                self.fly(f);
            } else {
                f.rest -= STEP;
                if f.rest <= 0.0 {
                    *f = self.new_flake();
                }
            }
        }
        self.flakes = flakes;
    }

    /// One sub-step of a flake in the air: it is drawn along by the swirl, up the middle and
    /// down the glass while the dome is stirred, and sinks when it is not.
    fn fly(&self, f: &mut Flake) {
        let (fall, sway) = falls(f.kind);
        let stir = self.stirred;
        let wide = self.geom.half_width(f.v).max(0.05);
        let out = (f.u * f.u + f.z * f.z) / (wide * wide);
        let turn = 0.1 + 2.5 * stir;
        let gust = sway + 0.45 * stir;
        let wave = |k: f64, p: f64| (self.time * k + f.phase * p + f.v * 5.0).sin();
        let near = 0.5 * (f.z + 1.0);
        let wind = [
            gust * wave(1.3, 1.0) - f.z * turn,
            gust * wave(1.1, 2.3) + f.u * turn,
            0.4 * stir * wave(2.1, 3.1) + stir * (0.75 - 1.35 * out)
                - fall * f.size.sqrt() * (0.62 + 0.75 * near),
        ];
        for (speed, wind) in f.speed.iter_mut().zip(wind) {
            *speed += (wind - *speed) * 3.2 * STEP;
        }
        let was = f.v;
        f.u += f.speed[0] * STEP;
        f.z += f.speed[1] * STEP;
        f.v += f.speed[2] * STEP;
        self.hold_inside(f);
        if stir >= STILL || f.speed[2] >= 0.0 {
            return;
        }
        if f.z.abs() < ON_OBJECT {
            if let Some(top) = self.top_under(f).filter(|t| was >= *t && f.v < *t) {
                (f.v, f.place, f.speed) = (top, Place::Object, [0.0; 3]);
                return;
            }
        }
        if f.v <= 0.0 {
            (f.v, f.place, f.speed) = (0.0, Place::Floor, [0.0; 3]);
        }
    }

    /// How high up the dome the object's top edge is under a flake, where snow would lie on
    /// it: not on a side too steep to hold any.
    fn top_under(&self, f: &Flake) -> Option<f64> {
        let g = &self.geom;
        let x = g.seen_at(f.u, 0.0, 0.0).x;
        let top = g.top_y_at(x)?;
        let v = (g.floor_y - top) / g.tall;
        (v > 0.06 && draw::holds_snow(g, x) > 0.2).then_some(v)
    }

    /// Keeps a flake off the glass: it slides along it.
    fn hold_inside(&self, f: &mut Flake) {
        if f.v < 0.0 {
            f.v = 0.0;
            if self.stirred >= STILL {
                f.speed[2] = f.speed[2].abs() * 0.4;
            }
        }
        if f.v > 0.96 {
            f.v = 0.96;
            f.speed[2] = f.speed[2].min(0.0);
        }
        let wide = self.geom.half_width(f.v) * 0.95;
        let out = f.u.hypot(f.z);
        if out > wide {
            let (nu, nz) = (f.u / out, f.z / out);
            (f.u, f.z) = (nu * wide, nz * wide);
            let into = f.speed[0] * nu + f.speed[1] * nz;
            if into > 0.0 {
                f.speed[0] -= into * nu;
                f.speed[1] -= into * nz;
            }
        }
    }

    /// Lets the drifts follow the flakes at rest: they rise slowly and never jump.
    fn settle_drifts(&mut self, dt: f64) {
        let mut floor = [[0.0f64; COLUMNS]; 4];
        let mut object = [[0.0f64; COLUMNS]; 4];
        for f in &self.flakes {
            let into = match f.place {
                Place::Air => continue,
                Place::Floor => &mut floor,
                Place::Object => &mut object,
            };
            let col = ((f.u + 1.0) * 0.5 * COLUMNS as f64) as usize;
            into[kind_index(f.kind)][col.min(COLUMNS - 1)] += f.size;
        }
        let even = self.flakes.len() as f64 / COLUMNS as f64;
        self.floor.follow(&floor, even * 0.42, dt);
        self.object.follow(&object, even * 0.24, dt);
    }

    /// The flakes, in the air and at rest.
    #[must_use]
    pub fn flakes(&self) -> &[Flake] {
        &self.flakes
    }

    /// Where the dome stands.
    #[must_use]
    pub fn geometry(&self) -> &DomeGeometry {
        &self.geom
    }

    /// How stirred the dome is, 0 (still) to 1 (just shaken).
    #[must_use]
    pub fn stirred(&self) -> f64 {
        self.stirred
    }

    /// The pixels the dome may light; the rest of its picture is black with no light at all.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.geom.bounds
    }
}

impl Drift {
    /// Moves toward the snow in `rests` (by kind and column); `full` in a column is deep.
    fn follow(&mut self, rests: &[[f64; COLUMNS]; 4], full: f64, dt: f64) {
        /// How far to each side a flake's snow spreads, in columns.
        const SPREAD: usize = 8;
        let ease = |over: f64| 1.0 - (-dt / over).exp();
        let kinds: [f64; 4] = std::array::from_fn(|k| rests[k].iter().sum());
        let all: f64 = kinds.iter().sum();
        if all > 0.0 {
            for (mix, kind) in self.mix.iter_mut().zip(kinds) {
                *mix += (kind / all - *mix) * ease(DRIFT_RISES);
            }
        }
        for (i, deep) in self.deep.iter_mut().enumerate() {
            let (mut sum, mut weight) = (0.0, 0.0);
            let span = i.saturating_sub(SPREAD)..(i + SPREAD + 1).min(COLUMNS);
            for j in span {
                let away = (j as f64 - i as f64) / (SPREAD as f64 + 1.0);
                let w = (1.0 - away * away).powi(2);
                sum += w * rests.iter().map(|kind| kind[j]).sum::<f64>();
                weight += w;
            }
            let want = 1.0 - (-1.6 * sum / weight / full.max(1e-6)).exp();
            let over = if want > *deep {
                DRIFT_RISES
            } else {
                DRIFT_GOES
            };
            *deep += (want - *deep) * ease(over);
        }
    }

    /// How deep it is at `u` across the dome (-1 to 1), smoothly between the columns.
    fn at(&self, u: f64) -> f64 {
        let x = ((u + 1.0) * 0.5 * COLUMNS as f64 - 0.5).clamp(0.0, COLUMNS as f64 - 1.0);
        let i = x as usize;
        let k = x - i as f64;
        let k = k * k * (3.0 - 2.0 * k);
        self.deep[i] + (self.deep[(i + 1).min(COLUMNS - 1)] - self.deep[i]) * k
    }
}

#[cfg(test)]
#[path = "snow_dome_tests.rs"]
mod tests;
