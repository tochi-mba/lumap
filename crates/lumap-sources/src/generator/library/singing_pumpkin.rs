//! The singing pumpkin: a carved pumpkin with a candle in it that sings along with the music.
//! One fills a lamp, three stand along a wide shelf and take turns, three are stacked on a tall
//! door. Everything round them is true black.
//!
//! The mouth follows the slow body of the sound and opens on its beats. It does not follow the
//! level of the moment ([`AudioPulse::env`]), which is not smoothed: a mouth tied to it would
//! flap on every drum and its light would flicker.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use std::f64::consts::{PI, TAU};

/// How spooky the pumpkins are cut, 0 friendly to 1 spooky.
const SPOOKY: f64 = 0.3;
/// How long one pumpkin of three sings before the next, in seconds at speed 1: the cycle in
/// `GeneratorKind::cycle`, which lasts four beats of a song the look keeps the beat of.
const TURN: f64 = 2.0;
/// How often it pulls a face (or, with music, forgets the words), in seconds, and when in that
/// time it starts and ends.
const EVERY: f64 = 30.0;
const FACE_FROM: f64 = 14.0;
const FACE_TO: f64 = 18.0;
/// How tall a pumpkin is for its width.
const SQUASH: f64 = 0.84;
/// How many ribs of it are seen.
const RIBS: f64 = 7.0;
/// How far a pumpkin reaches from its middle, stalk and all, as a share of its half width.
const REACH: f64 = 1.1;
/// The colours of the skin, the cut edge of its flesh, the candle light in the holes and the
/// stalk. None is white, whatever the tint.
const SKIN: [f64; 3] = [1.0, 0.38, 0.05];
const FLESH: [f64; 3] = [0.8, 0.38, 0.09];
const CANDLE: [f64; 3] = [1.0, 0.76, 0.32];
const STALK: [f64; 3] = [0.3, 0.3, 0.07];

/// One pumpkin: its middle and its half width in the square measure, and whether its stalk
/// shows (not under another one).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pumpkin {
    x: f64,
    y: f64,
    r: f64,
    stalk: bool,
}

/// The pumpkins on canvas `c`, one that is in front of another after it.
fn patch(c: &Canvas) -> Vec<Pumpkin> {
    if c.ax >= 2.4 {
        // A shelf: the big one in the middle, all standing on one line, the space shared out.
        let sizes = [0.8, 1.0, 0.64];
        let wide = 2.0 * sizes.iter().sum::<f64>();
        let r = ((c.ax - 0.1) / (wide + 0.12)).min(0.43);
        let gap = (c.ax - 0.1 - wide * r) / 4.0;
        let mut x = 0.05 - 0.5 * c.ax;
        return sizes
            .into_iter()
            .map(|size| {
                let r = size * r;
                x += gap + r;
                let one = Pumpkin {
                    x,
                    y: 0.42 - SQUASH * r,
                    r,
                    stalk: true,
                };
                x += r;
                one
            })
            .collect();
    }
    if c.ay >= 1.7 {
        // A door: stacked from its foot, each sitting a little into the one below.
        let sizes = [1.0, 0.78, 0.58];
        let r = ((c.ay - 0.1) / 3.9).min(0.43);
        let mut y = 0.5 * c.ay - 0.05;
        return sizes
            .into_iter()
            .enumerate()
            .map(|(i, size)| {
                let r = size * r;
                y -= SQUASH * r;
                let one = Pumpkin {
                    x: 0.0,
                    y,
                    r,
                    stalk: i + 1 == sizes.len(),
                };
                y -= (SQUASH - 0.1) * r;
                one
            })
            .collect();
    }
    vec![Pumpkin {
        x: 0.0,
        y: 0.04,
        r: 0.43,
        stalk: true,
    }]
}

/// What a face is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Face {
    /// How far the mouth is open, 0 a shut grin to 1 wide.
    open: f64,
    /// How far the eyebrows are up, 0 to 1.
    lift: f64,
    /// How open the left and the right eye are, 0 to 1.
    lids: [f64; 2],
    /// Which way it looks, -1 left to 1 right.
    look: f64,
    /// How much of an "oh" the mouth is, 0 to 1.
    round: f64,
    /// How far the grin is pulled up on the right, 0 to 1.
    skew: f64,
}

/// `a` to `b` as `k` goes from 0 to 1.
#[inline]
fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// What pumpkin `i` of `patch` does at time `t` with the music as `pulse` says.
fn face(t: f64, i: usize, patch: &[Pumpkin], pulse: AudioPulse) -> Face {
    let (bass, hit) = (f64::from(pulse.bass), f64::from(pulse.beat_hit));
    // How much it sings at all: nothing in silence.
    let sing = smoothstep(0.02, 0.4, bass);

    // Whose turn it is. A turn begins and ends at nothing, so no mouth is cut off.
    let turn = (t / TURN).floor();
    let into = t / TURN - turn;
    let singer = (turn as i64).rem_euclid(patch.len().max(1) as i64) as usize;
    let ramp = if patch.len() > 1 {
        smoothstep(0.0, 0.15, into) * smoothstep(1.0, 0.85, into)
    } else {
        1.0
    };
    let mine = if singer == i { ramp } else { 0.0 };

    // Every half minute: with music it forgets the words, looks left and right, and hums. In
    // silence it winks, or the next time says "oh".
    let within = t.rem_euclid(EVERY);
    let act =
        smoothstep(FACE_FROM, FACE_FROM + 0.6, within) * smoothstep(FACE_TO, FACE_TO - 0.6, within);
    let side = -(TAU * (within - FACE_FROM) / (FACE_TO - FACE_FROM)).sin();
    let (forgot, pulled) = (act * sing, act * (1.0 - sing));
    let winks = ((t / EVERY).floor() as i64).rem_euclid(2) == 0;
    let (wink, oh) = if winks { (pulled, 0.0) } else { (0.0, pulled) };

    // The others hum with their mouths nearly shut and watch the singer.
    let sung = sing * (0.12 + mine * (0.33 + 0.55 * hit));
    let across = patch[singer].x - patch[i].x;
    let watch = if across.abs() > 0.1 {
        sing * ramp * across.signum()
    } else {
        0.0
    };
    // It shuts its eyes when the last bar or so was as loud as the music has been.
    let lost = smoothstep(0.85, 0.97, bass) * (1.0 - act);
    Face {
        open: mix(sung, 0.12 * sing, forgot) + 0.5 * oh,
        lift: (sing * hit + 0.8 * oh).min(1.0),
        lids: [1.0 - lost, (1.0 - lost) * (1.0 - wink)],
        look: mix(watch, side, forgot),
        round: oh,
        skew: wink,
    }
}

/// How far inside an eye the point is: `out` is how far it is from the eye's middle away from
/// the nose, `down` how far below it, `open` how open the eye is and `look` how far (the same
/// way as `out`) the pupil has moved.
fn eye(out: f64, down: f64, open: f64, look: f64, spooky: f64) -> f64 {
    let mut inside = f64::NEG_INFINITY;
    if open > 0.02 {
        // Round when friendly, a slanted triangle when spooky, squeezed flat as it shuts.
        let y = down / open;
        let ball = 0.15 - out.hypot(y);
        let slant = y + 0.45 * spooky * out;
        let wedge = (0.12 - slant).min((slant + 0.2 - 1.35 * out.abs()) / 1.68);
        let pupil = ((out - 0.065 * look) / (1.0 - 0.4 * spooky)).hypot(y - 0.01) - 0.06;
        inside = mix(ball, wedge, spooky).min(pupil) * open;
    }
    if open < 1.0 {
        // Shut, it is a happy arc, as thick as the eye is shut.
        let bow = down - 0.05 + 0.07 * (1.0 - (out / 0.15).powi(2));
        let arc = 0.026 * (1.0 - open) - 0.008 - bow.abs();
        inside = inside.max(arc.min(0.15 - out.abs()));
    }
    inside
}

/// How far inside the mouth the point `(x, y)` is.
fn mouth(x: f64, y: f64, f: &Face, spooky: f64) -> f64 {
    let wide = mix(mix(0.48, 0.36, f.open), 0.17, f.round);
    // It hangs in a grin, less of one the wider it is open.
    let hang = mix(0.2, 0.12, f.open) * (1.0 - f.round) * (x / 0.48).powi(2);
    let middle = 0.4 + 0.05 * f.open - hang - 0.22 * f.skew * x;
    let jagged = 0.5 * smoothstep(0.3, 1.0, spooky);
    let zigzag = 2.0 * ((7.0 * x).rem_euclid(1.0) - 0.5).abs();
    let half = (0.034 + 0.15 * f.open) * (1.0 - (x / wide).powi(2)) * (1.0 - jagged * zigzag);
    let gap = half - (y - middle).abs();
    // Two teeth left standing, once it is open far enough to have room for them.
    let shown = smoothstep(0.1, 0.3, f.open) * (1.0 - f.round);
    if shown <= 0.0 {
        return gap;
    }
    let upper = (0.055 - (x + 0.12).abs()).min(middle - 0.25 * half - y);
    let lower = (0.055 - (x - 0.13).abs()).min(y - middle - 0.25 * half);
    gap.min(0.2 * (1.0 - shown) - upper.max(lower))
}

/// How far inside something cut through the skin the point `(x, y)` is, in half widths of the
/// pumpkin from its middle; negative on the skin.
fn cut(x: f64, y: f64, f: &Face, spooky: f64) -> f64 {
    let mut inside = mouth(x, y, f, spooky);
    let nose = y - 0.09;
    inside = inside.max((0.05 - nose).min((nose + 0.07 - 1.3 * x.abs()) / 1.64));
    let frown = spooky - SPOOKY;
    let brow = -0.41 - 0.07 * f.lift;
    for (side, open) in [(-1.0, f.lids[0]), (1.0, f.lids[1])] {
        let out = side * x;
        inside = inside.max(eye(out - 0.33, y + 0.17, open, side * f.look, spooky));
        let (from, to) = (
            (0.2, brow + 0.09 * frown),
            (0.45, brow + 0.02 - 0.12 * frown),
        );
        inside = inside.max(0.026 - off_line(out, y, from, to));
    }
    inside
}

/// The candle inside them at time `t`: how bright it burns and how far its flame leans. It
/// wavers by seven parts in a hundred and never faster than 1.6 radians a second, so at the
/// fastest speed (10) it still brightens less than three times a second.
fn candle(t: f64) -> (f64, f64) {
    let burn = 0.965 + 0.02 * (1.1 * t).sin() + 0.015 * (1.6 * t + 1.1).sin();
    (burn, 0.12 * (0.9 * t + 0.4).sin())
}

/// `under` with `over` laid on it, `k` of it.
fn lay(under: [f64; 3], over: [f64; 3], k: f64) -> [f64; 3] {
    [
        mix(under[0], over[0], k),
        mix(under[1], over[1], k),
        mix(under[2], over[2], k),
    ]
}

/// The colour of the pumpkin's skin or of what is cut through it at `(x, y)`, in half widths
/// from its middle. `v` is how far up or down it is and `k` how far out (1 on its outline), and
/// `px` is one pixel.
fn skin(
    (x, y): (f64, f64),
    (v, k): (f64, f64),
    px: f64,
    f: &Face,
    (burn, lean): (f64, f64),
    spooky: f64,
) -> [f64; 3] {
    // Ribs run from pole to pole, so they crowd towards its sides.
    let round = (x / (1.0 - v * v).max(1e-6).sqrt()).clamp(-1.0, 1.0).asin();
    let across = (round * RIBS / PI + 0.5).rem_euclid(1.0);
    let rib = smoothstep(0.0, 0.32, 0.5 - (across - 0.5).abs());
    let facing = (1.0 - k * k).max(0.0).sqrt();
    let glow = burn * (0.16 + 0.52 * (0.38 + 0.62 * rib)) * (0.3 + 0.7 * facing);
    let plain = SKIN.map(|p| p * glow);
    // The face is well inside this; the rest of the skin need not ask.
    if x.abs() > 0.65 || y.abs() > 0.75 {
        return plain;
    }
    let inside = cut(x, y, f, spooky);
    let edge = 0.55 * smoothstep(-0.045, 0.0, inside);
    let skin = lay(plain, FLESH.map(|p| p * burn), edge);
    let hole = cover(inside, px);
    if hole <= 0.0 {
        return skin;
    }
    let near = (-((x - lean).powi(2) + (y - 0.25).powi(2)) / 0.2).exp();
    let light = burn * (0.68 + 0.18 * near);
    lay(skin, CANDLE.map(|p| p * light), hole)
}

/// The pumpkins at time `t`, singing as `pulse` says.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    carved(t, c, color, pulse, SPOOKY)
}

/// [`draw`] with the pumpkins cut `spooky` (0 friendly to 1 spooky).
fn carved(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse, spooky: f64) -> Frame {
    let patch = patch(&c);
    let faces: Vec<(Pumpkin, Face)> = patch
        .iter()
        .enumerate()
        .map(|(i, one)| (*one, face(t, i, &patch, pulse)))
        .collect();
    let lamp = candle(t);
    c.paint(color, move |px, py| {
        let (u, v) = c.uv(px, py);
        let (sx, sy) = c.sq(u, v);
        let mut out = [0.0; 3];
        for (one, f) in &faces {
            let (x, y) = ((sx - one.x) / one.r, (sy - one.y) / one.r);
            if x.abs() > REACH || y.abs() > REACH {
                continue;
            }
            let pixel = c.px / one.r;
            if one.stalk && y < -0.6 {
                let up = ((-0.72 - y) / 0.28).clamp(0.0, 1.0);
                let side = 0.085 - 0.03 * up - (x - 0.13 * up * up).abs();
                let stalk = cover(side.min(y + 1.0).min(-0.72 - y), pixel);
                let shade = lamp.0 * (1.0 - 0.4 * up);
                out = lay(out, STALK.map(|p| p * shade), stalk);
            }
            // It dips where the stalk grows.
            let dip = if y < 0.0 {
                1.0 - 0.09 * (-(x / 0.24).powi(2)).exp()
            } else {
                1.0
            };
            let high = y / (SQUASH * dip);
            let k = x.hypot(high);
            let body = cover((1.0 - k) * SQUASH, pixel);
            if body > 0.0 {
                out = lay(out, skin((x, y), (high, k), pixel, f, lamp, spooky), body);
            }
        }
        out
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "singing_pumpkin_tests.rs"]
mod tests;
