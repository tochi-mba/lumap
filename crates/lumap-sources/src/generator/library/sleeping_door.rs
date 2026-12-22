//! The sleeping door: a warm wooden door with a face asleep on it, breathing slowly. Music
//! opens one eye, then the other, and lets them sag shut again; in silence it half opens one
//! eye every few minutes. A tall surface gets two eyes at head height, a wide one eyes far
//! apart and a snoring mouth, one nearly square a single big eye. The eyes look straight out,
//! so they seem to look at everybody in the room at once.
//!
//! Light and people: every colour here lies between [`DARK`] and full [`WOOD`], which are less
//! than a tenth of full light apart, and what counts as a flash starts at a tenth. So no pixel
//! can flash, whatever the music, the dial, the speed or a jump of the clock does to the lids,
//! and nothing here has to remember the frame before. It keeps the door dim on purpose.
//! A tint only narrows that; an output turned up past neutral widens it, as it does for every
//! look.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::hash;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

/// The brightest wood: 0.133 of full light, as the white of the eye is.
const WOOD: [f64; 3] = [0.57, 0.345, 0.21];
/// The white of the eye, which is cream.
const CREAM: [f64; 3] = [0.455, 0.388, 0.31];
const IRIS: [f64; 3] = [0.29, 0.315, 0.215];
const BROW: [f64; 3] = [0.35, 0.24, 0.165];
/// Pupils, lashes and the mouth: 0.044 of full light. No part of any other colour is under the
/// same part of this one, so nothing mixed from them is darker.
const DARK: [f64; 3] = [0.27, 0.225, 0.16];
/// The most the relief's shading takes off the wood: any more and it would pass [`DARK`].
const DEEPEST: f64 = 0.23;

/// How long a breath lasts, in seconds at speed 1.
const BREATH: f64 = 5.0;
/// How often it half opens an eye in its sleep, how long that takes, and the earliest and the
/// latest it comes in that time, in seconds at speed 1.
const PEEK_EVERY: f64 = 180.0;
const PEEK_TAKES: f64 = 8.0;
const PEEK_FROM: f64 = 60.0;
const PEEK_TO: f64 = 150.0;
/// How often open eyes blink, in seconds at speed 1.
const BLINK_EVERY: f64 = 11.0;
/// How tall an eyeball is for its width.
const SQUASH: f64 = 0.86;
/// Where the lids meet when shut and where the upper one stops when wide open, as a share of
/// the way from the middle of the eye to its foot. It stays over the top of the iris, so an
/// open eye is a sleepy one and never a stare.
const SHUT: f64 = 0.62;
const OPEN: f64 = -0.5;
/// Where the lashes grow along the lid.
const LASHES: [f64; 5] = [-0.78, -0.42, 0.0, 0.42, 0.78];

/// Where the face is on a surface, in the square measure.
#[derive(Debug, Clone, PartialEq)]
struct Face {
    /// Where each eye is across.
    eyes: Vec<f64>,
    eye_y: f64,
    /// Half an eye's width.
    r: f64,
    mouth_y: f64,
    /// Half the mouth's width.
    mouth: f64,
    snores: bool,
}

impl Face {
    /// The face that suits canvas `c`.
    fn on(c: &Canvas) -> Self {
        if c.ay >= 1.3 {
            // A door: two eyes at head height.
            let eye_y = -0.26 * c.ay;
            return Self {
                eyes: vec![-0.215, 0.215],
                eye_y,
                r: 0.15,
                mouth_y: eye_y + 0.4,
                mouth: 0.13,
                snores: false,
            };
        }
        if c.ax >= 1.5 {
            // A shelf: eyes far apart and a wide mouth that snores.
            let x = (0.28 * c.ax).min(1.1);
            return Self {
                eyes: vec![-x, x],
                eye_y: -0.1,
                r: 0.2,
                mouth_y: 0.25,
                mouth: (0.16 * c.ax).min(0.6),
                snores: true,
            };
        }
        Self {
            eyes: vec![0.0],
            eye_y: -0.03,
            r: 0.3,
            mouth_y: 0.37,
            mouth: 0.12,
            snores: false,
        }
    }
}

/// What the door is doing, every part 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mood {
    /// How far its first and its second eye are open.
    open: [f64; 2],
    /// How awake the music has it.
    wake: f64,
    /// How far its brows are nodded down.
    nod: f64,
    /// How full its breath is.
    breath: f64,
}

/// What the door does at time `t` with the music as `pulse` says, sleeping as lightly as
/// `light` (0 to 1). It wakes by the slow body of the sound ([`AudioPulse::bass`]), never by
/// the level of the moment or the beat's hit, which jump.
fn mood(t: f64, pulse: AudioPulse, light: f64) -> Mood {
    let wakes_at = 0.35 - 0.3 * light;
    let heard = (f64::from(pulse.bass) - wakes_at) / 0.5;
    let wake = smoothstep(0.0, 1.0, heard);
    let mut open = [smoothstep(0.0, 0.7, heard), smoothstep(0.3, 1.0, heard)];

    // In its sleep one eye opens a little, now and then: half way as it comes, never at the
    // deep end of the dial.
    let turn = (t / PEEK_EVERY).floor();
    let into = t - turn * PEEK_EVERY;
    let slot = turn as i64;
    let start = PEEK_FROM + hash(slot, 31, 7) * (PEEK_TO - PEEK_FROM);
    let end = start + PEEK_TAKES;
    let peek = light * smoothstep(start, start + 2.5, into) * smoothstep(end, end - 2.5, into);
    let which = usize::from(hash(slot, 37, 11) < 0.5);
    open[which] = open[which].max(peek);

    let since = t.rem_euclid(BLINK_EVERY);
    let blink = smoothstep(10.0, 10.35, since) * smoothstep(10.8, 10.45, since);
    let breath = 0.5 - 0.5 * (TAU * t / BREATH).cos();
    Mood {
        open: open.map(|o| o * (1.0 - blink)),
        wake,
        // With the breath, not the beat: a fast song would twitch a face at eye height more
        // than three times a second.
        nod: wake * breath,
        breath,
    }
}

/// `under` with `over` laid on it, `k` of it.
#[inline]
fn lay(under: [f64; 3], over: [f64; 3], k: f64) -> [f64; 3] {
    std::array::from_fn(|i| under[i] + (over[i] - under[i]) * k)
}

/// One eye as it is this frame. What is drawn of it is measured from its middle, in halves of
/// its width.
struct Eye {
    x: f64,
    y: f64,
    r: f64,
    /// One pixel.
    px: f64,
    /// Where the edge of the upper lid is, from [`SHUT`] to [`OPEN`].
    lid: f64,
    /// Each lash, from the lid to its tip.
    lashes: [((f64, f64), (f64, f64)); 5],
    brow_y: f64,
}

impl Eye {
    fn new(x: f64, y: f64, r: f64, px: f64, open: f64, mood: Mood) -> Self {
        let lid = SHUT + (OPEN - SHUT) * open;
        Self {
            x,
            y,
            r,
            px: px / r,
            lid,
            lashes: LASHES.map(|at| {
                let root = half_height(at) * lid;
                // They hang from a shut lid and stand on an open one.
                ((at, root), (1.22 * at, root + 0.2 - 0.4 * open))
            }),
            brow_y: -1.24 - 0.12 * mood.wake + 0.09 * mood.nod,
        }
    }

    /// The point in this eye's own measure, when the eye, its lashes or its brow may be there.
    #[inline]
    fn near(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let (p, q) = ((x - self.x) / self.r, (y - self.y) / self.r);
        (p.abs() < 1.35 && (-1.6..1.3).contains(&q)).then_some((p, q))
    }

    /// How much darker the wood is here: the round lid lit from the upper left, and the
    /// hollow round it.
    fn shadow(&self, p: f64, q: f64) -> f64 {
        let down = q / SQUASH;
        let d = p.hypot(down);
        let ball = cover((1.0 - d) * SQUASH, self.px);
        let away = (0.35 + 0.75 * FRAC_1_SQRT_2 * (p + down)).clamp(0.0, 1.0);
        let hollow = 1.0 - smoothstep(1.0, 1.28, d);
        0.09 * (ball * away + (1.0 - ball) * hollow)
    }

    /// The eye, its lashes and its brow laid on `wood`.
    fn over(&self, wood: [f64; 3], p: f64, q: f64) -> [f64; 3] {
        let mut out = wood;
        let mut lash = 0.0_f64;
        if p.abs() < 1.0 {
            let half = half_height(p);
            let above = q - half * self.lid;
            let seen = cover(above.min(half * SHUT - q), self.px);
            if seen > 0.0 {
                out = lay(out, self.ball(p, q), seen);
            }
            lash = cover(0.045_f64.max(0.6 * self.px) - above.abs(), self.px);
        }
        let hair = 0.028_f64.max(0.5 * self.px);
        for (root, tip) in self.lashes {
            lash = lash.max(cover(hair - off_line(p, q, root, tip), self.px));
        }
        out = lay(out, DARK, lash);
        let thick = 0.095 * (1.0 - (p / 0.82).powi(2));
        let brow = thick - (q - self.brow_y - 0.24 * p * p).abs();
        lay(out, BROW, cover(brow, self.px))
    }

    /// The eyeball, looking straight out: the iris and its rim, the pupil, and a catch of
    /// light no brighter than the cream.
    fn ball(&self, p: f64, q: f64) -> [f64; 3] {
        let d = p.hypot(q);
        let mut out = lay(CREAM, IRIS, cover(0.47 - d, self.px));
        out = lay(out, DARK, 0.6 * cover(0.045 - (d - 0.45).abs(), self.px));
        out = lay(out, DARK, cover(0.24 - d, self.px));
        let spark = 0.1 - (p + 0.15).hypot(q + 0.17);
        lay(out, CREAM, cover(spark, self.px))
    }
}

/// Half an eyeball's height `p` across from its middle.
#[inline]
fn half_height(p: f64) -> f64 {
    SQUASH * (1.0 - p * p).max(0.0).sqrt()
}

/// How far inside the mouth's line the point is, `x` across and `y` down from the middle of
/// it: a small smile, or on a snoring door an opening that fills with the breath. Awake, it
/// only smiles.
fn mouth(x: f64, y: f64, face: &Face, mood: Mood) -> f64 {
    let m = x / face.mouth;
    if m.abs() >= 1.0 {
        return -1.0;
    }
    let round = 1.0 - m * m;
    let snore = if face.snores { 1.0 - mood.wake } else { 0.0 };
    let bow = 0.05 * (1.0 - 0.6 * snore) * (1.0 + 0.5 * mood.wake) * round;
    let half = 0.011 * round + snore * (0.012 + 0.05 * mood.breath) * round.sqrt();
    half - (y - bow).abs()
}

/// How much darker the wood is where the door's chest swells: lit from the upper left, so one
/// side of the swelling's rim is lighter and the other darker, and both move with the breath.
/// `(x, y)` is from the middle of it, in halves of its size.
#[inline]
fn swell(x: f64, y: f64, breath: f64) -> f64 {
    let e = x.hypot(y);
    let off = (e - 0.78 - 0.08 * breath) / 0.34;
    let rim = (1.0 - off * off).max(0.0).powi(2);
    let away = FRAC_1_SQRT_2 * (x + y) / e.max(1e-6);
    0.055 + (0.016 + 0.06 * breath) * rim * away
}

/// The grain of the wood, straight down the door: how much darker each column of pixels is.
fn grain(c: &Canvas) -> Vec<f64> {
    (0..c.w)
        .map(|x| {
            let (u, _) = c.uv(x, 0);
            let (at, _) = c.sq(u, 0.0);
            let broad = (47.0 * at + 2.0 * (13.0 * at).sin()).sin();
            0.02 + 0.012 * broad + 0.008 * (113.0 * at + 1.3).sin()
        })
        .collect()
}

/// The door at time `t`, woken as `pulse` says, sleeping as lightly as `dial` is set (`None`:
/// as it comes).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let light = GeneratorKind::SleepingDoor
        .dial()
        .map_or(0.5, |d| d.value(dial));
    let mood = mood(t, pulse, light);
    let face = Face::on(&c);
    // The face sinks a little as the chest fills.
    let sunk = 0.012 * mood.breath;
    let eyes: Vec<Eye> = face
        .eyes
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let open = if face.eyes.len() == 1 {
                mood.open[0].max(mood.open[1])
            } else {
                mood.open[i % 2]
            };
            Eye::new(x, face.eye_y + sunk, face.r, c.px, open, mood)
        })
        .collect();
    let grain = grain(&c);
    c.paint(color, move |px, py| {
        let (u, v) = c.uv(px, py);
        let (x, y) = c.sq(u, v);
        let chest = (x / (0.42 * c.ax), (y - 0.06 * c.ay) / (0.4 * c.ay));
        let mut dark = grain[px as usize] + swell(chest.0, chest.1, mood.breath);
        let here = eyes
            .iter()
            .find_map(|eye| eye.near(x, y).map(|(p, q)| (eye, p, q)));
        if let Some((eye, p, q)) = here {
            dark += eye.shadow(p, q);
        }
        let shade = 1.0 - dark.clamp(0.0, DEEPEST);
        let mut out = WOOD.map(|part| part * shade);
        if let Some((eye, p, q)) = here {
            out = eye.over(out, p, q);
        }
        let lips = mouth(x, y - face.mouth_y - sunk, &face, mood);
        lay(out, DARK, cover(lips, c.px))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "sleeping_door_tests.rs"]
mod tests;
