//! How a pet holds itself at one moment: where it looks, how it breathes and blinks, and how
//! much of each pose it is in while it eases from one to the next.

use super::shapes::{mix, step};
use lumap_core::pet::{PetAct, PetKind, PetMoment, PetMood};
use std::f32::consts::TAU;

/// How far a pet turns out of the wall towards whoever looks while it goes along, in radians
/// from facing them.
const SIDE: f32 = 1.08;
/// The same while it stands.
const EASY: f32 = 0.78;

/// How a pet holds itself.
#[derive(Debug, Clone, Copy)]
pub struct Bearing {
    /// The clock, kept small enough that a day later it still moves smoothly.
    pub t: f32,
    /// `-1.0..=1.0`: which way along the path.
    pub facing: f32,
    /// The body's turn from facing whoever looks.
    pub yaw: f32,
    /// The head's turn, in the world.
    pub head: f32,
    /// The head's nod, up positive, and its tilt.
    pub nod: f32,
    pub tilt: f32,
    /// Where the eyes look, each way `-1.0..=1.0`.
    pub gaze: [f32; 2],
    /// How open the eyes are.
    pub open: f32,
    /// How glad it looks: shut eyes curve up.
    pub glad: f32,
    /// A slow breath, `-1.0..=1.0`.
    pub breath: f32,
    /// How much of each pose it is in, `0.0..=1.0`.
    pub walk: f32,
    pub sit: f32,
    pub nap: f32,
    pub greet: f32,
    pub trick: f32,
    pub crouch: f32,
    pub air: f32,
    /// How far through its trick it is.
    pub trick_at: f32,
    /// How far through the air, and how it rises (`1.0`) or falls (`-1.0`).
    pub rising: f32,
    /// How far into this walk it is and how long the walk is, in body units.
    pub walked: f32,
    pub stretch: f32,
    /// How fast its mood moves.
    pub beat: f32,
}

/// A number in `0.0..1.0` that belongs to `n` and `salt`.
fn lot(n: i64, salt: u64) -> f32 {
    let mut z = (n as u64)
        .wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0x1234_5678_9ABC_DEF1);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1_u64 << 24) as f32
}

/// How open the eyes are: shut for a moment at gaps of about two to seven seconds, now and
/// then twice in a row.
fn blink(t: f64, mood: PetMood) -> f32 {
    let (every, lasts, widest) = match mood {
        PetMood::Calm => (4.5, 0.2, 1.0),
        PetMood::Playful => (3.6, 0.16, 1.0),
        PetMood::Curious => (3.8, 0.18, 1.0),
        PetMood::Sleepy => (4.8, 0.6, 0.55),
    };
    let n = (t / every).floor();
    let into = (t - n * every) as f32;
    let starts = lot(n as i64, 1) * (every as f32 - 2.0) * 0.75;
    let shut = |from: f32| {
        let u = (into - from) / lasts;
        if (0.0..1.0).contains(&u) {
            (2.0 * u - 1.0).abs()
        } else {
            1.0
        }
    };
    let twice = if lot(n as i64, 2) < 0.2 {
        shut(starts + lasts * 1.5)
    } else {
        1.0
    };
    shut(starts).min(twice) * widest
}

/// A look that rests on one thing, then moves to the next: `-1.0..=1.0`.
fn wander(t: f64, every: f64, salt: u64) -> f32 {
    let n = (t / every).floor();
    let into = ((t - n * every) / every) as f32;
    let at = |k: i64| lot(k, salt) * 2.0 - 1.0;
    let n = n as i64;
    mix(at(n - 1), at(n), step(0.0, 0.16, into))
}

impl Bearing {
    /// How `kind` holds itself at `m`, `unit` being one body unit in shorter sides.
    pub fn of(kind: PetKind, m: &PetMoment, mood: PetMood, t: f64, unit: f32) -> Self {
        let into = step(0.0, m.act.ease() as f32, m.since as f32);
        let much = |act: PetAct| {
            let now = if m.act == act { into } else { 0.0 };
            let was = if m.before == act { 1.0 - into } else { 0.0 };
            now + was
        };
        let walk = much(PetAct::Walk);
        let nap = much(PetAct::Nap);
        let greet = much(PetAct::Greet);
        let trick = much(PetAct::Trick);
        let look = much(PetAct::Look);
        let beat = match mood {
            PetMood::Calm => 1.0,
            PetMood::Playful => 1.7,
            PetMood::Curious => 1.25,
            PetMood::Sleepy => 0.6,
        };
        // The clock wraps where every slow movement here has come round.
        let clock = t.rem_euclid(3600.0) as f32;
        let facing = m.facing as f32;
        let side = mix(EASY, SIDE, walk.max(much(PetAct::Air)));
        let yaw = facing * mix(side, 0.42, greet);
        let wide = mix(0.12, 0.62, look) * (1.0 - nap) * (1.0 - greet);
        let turned = wander(t, 2.6, 3) * wide;
        let up = wander(t, 3.1, 4) * wide;
        let tilt = if mood == PetMood::Curious { 0.2 } else { 0.05 };
        let u = if m.act == PetAct::Air {
            (m.since / (m.since + m.left).max(1e-6)) as f32
        } else {
            0.5
        };
        Self {
            t: clock,
            facing,
            yaw,
            head: mix(yaw * 0.5, 0.0, greet) + turned,
            nod: up * 0.35 + 0.02 * (clock * 1.7 * beat).sin(),
            tilt: (wander(t, 4.7, 5) * tilt + 0.16 * greet * (clock * 3.0).sin()) * (1.0 - nap),
            gaze: [
                (wander(t, 1.7, 6) * 0.45 + turned * 0.7) * (1.0 - greet),
                (wander(t, 2.3, 7) * 0.3 + up * 0.5) * (1.0 - greet),
            ],
            open: mix(blink(t, mood), 0.0, nap),
            glad: greet
                * step(0.4, 0.6, (clock * 0.35).fract())
                * step(1.0, 0.9, (clock * 0.35).fract()),
            breath: (clock * mix(1.9 * beat, 1.2, nap)).sin(),
            walk,
            sit: much(PetAct::Sit),
            nap,
            greet,
            trick,
            crouch: much(PetAct::Crouch).max(much(PetAct::Land)),
            air: much(PetAct::Air),
            trick_at: if m.act == PetAct::Trick {
                (m.since / (m.since + m.left).max(1e-6)) as f32
            } else {
                1.0
            },
            rising: 1.0 - 2.0 * u,
            walked: m.walked as f32 / unit,
            stretch: m.stretch as f32 / unit,
            beat: beat * if kind == PetKind::Axolotl { 0.8 } else { 1.0 },
        }
    }

    /// `long` changed a little so that a whole number of steps fits this walk, and how many
    /// steps in it is.
    pub fn steps(&self, long: f32) -> (f32, f32) {
        let long = if self.stretch.is_finite() && self.stretch > 0.05 {
            self.stretch / (self.stretch / long).round().max(1.0)
        } else {
            long
        };
        (long, self.walked / long)
    }

    /// Going along in hops `long` each: how far the drawing is ahead of the even walk, how high
    /// it is (`0.0..=1.0`) and how squashed (`1.0` flat, `-1.0` stretched). On the ground it
    /// stays exactly where it landed.
    pub fn hop(&self, long: f32) -> (f32, f32, f32) {
        /// The share of a hop spent on the ground.
        const DOWN: f32 = 0.36;
        let (long, n) = self.steps(long);
        let p = n.fract();
        // It gathers itself first and lands last.
        let (go, down) = (DOWN * 0.6, 1.0 - DOWN * 0.4);
        let u = ((p - go) / (down - go)).clamp(0.0, 1.0);
        let ahead = (u - p) * long;
        let up = 4.0 * u * (1.0 - u);
        let flat = if p < go {
            (p / go * TAU * 0.5).sin()
        } else if p > down {
            ((p - down) / (1.0 - down) * TAU * 0.5).sin()
        } else {
            -0.6 * (u * TAU * 0.5).sin()
        };
        (ahead * self.walk, up * self.walk, flat * self.walk)
    }

    /// A foot that starts its round at `offset`: how far ahead of its place it is and how high
    /// off the ground. `long` is one round of all the feet, in ground covered; `down` the share
    /// of it a foot is planted. A planted foot goes back exactly as fast as the body goes on.
    pub fn foot(&self, long: f32, offset: f32, down: f32, high: f32) -> (f32, f32) {
        let (long, n) = self.steps(long);
        let p = (n + offset).rem_euclid(1.0);
        let reach = 0.5 * down * long;
        let (ahead, up) = if p < down {
            (mix(reach, -reach, p / down), 0.0)
        } else {
            let u = (p - down) / (1.0 - down);
            (
                mix(-reach, reach, step(0.0, 1.0, u)),
                (u * TAU * 0.5).sin() * high,
            )
        };
        // The first and last half step grow out of standing still, with the feet lifted a
        // little so that none of them drags.
        let begun = self.begun(long);
        let lift = 4.0 * begun * (1.0 - begun) * 0.25 * high;
        (ahead * begun, up * begun + lift)
    }

    /// How much of a full stride it is in: none at the very start and end of a walk.
    pub fn begun(&self, long: f32) -> f32 {
        if self.walk <= 0.0 {
            return 0.0;
        }
        let half = (0.5 * long).min(self.stretch * 0.5).max(1e-3);
        let start = step(0.0, half, self.walked);
        let end = step(0.0, half, self.stretch - self.walked);
        start.min(end) * step(0.0, 0.3, self.walk)
    }
}
