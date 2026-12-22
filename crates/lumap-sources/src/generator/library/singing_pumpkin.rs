//! The singing pumpkin: a carved pumpkin with a candle in it that sings along with the music.
//! One fills a lamp, three stand along a wide shelf and take turns, three are stacked on a tall
//! door. Everything round them is true black.
//!
//! Light and people: what is cut right through (eyes, nose, grin, eyebrows) is bright, and moves
//! with the time alone. The music only lights the skin under the grin, softly, like a throat
//! with a candle far behind it, and by less than a tenth of full light ([`ROOM`]): what counts
//! as a flash starts at a tenth. So nothing the music does can flash, however it stutters, and
//! nothing here has to remember the frame before.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};

/// How spooky the pumpkins are cut, 0 friendly to 1 spooky, until the dial says otherwise.
const SPOOKY: f64 = 0.3;
/// How long one pumpkin of three sings before the next, in seconds at speed 1: the cycle in
/// `GeneratorKind::cycle`, which lasts four beats of a song the look keeps the beat of.
const TURN: f64 = 2.0;
/// How open the mouth of a pumpkin that only hums is, 0 to 1.
const HUM: f64 = 0.3;
/// How often it pulls a face, in seconds, and when in that time it starts and ends.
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
/// The colour the skin turns towards where the mouth is open.
const THROAT: [f64; 3] = [1.0, 0.66, 0.2];
/// The most light the music adds anywhere, as a share of full light. A flash is a tenth or
/// more, so this has to stay under it with room for the rounding to bytes.
const ROOM: f64 = 0.08;
/// How much of full light full red, green and blue give (WCAG's relative luminance).
const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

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

/// What a face is doing, every part but `look` 0 to 1. Only `note` answers the music.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Face {
    /// How far the mouth is open in song: 0 is the shut grin.
    note: f64,
    /// How far it winks, its grin pulled up on that side.
    wink: f64,
    /// How much of an "oh" the mouth is, the eyebrows up with it.
    oh: f64,
    /// Which way it looks, -1 left to 1 right.
    look: f64,
}

/// `a` to `b` as `k` goes from 0 to 1.
#[inline]
fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// What pumpkin `i` of `count` does at time `t` with the music as `pulse` says. It sings with
/// the slow body of the sound ([`AudioPulse::bass`]), not with the level of the moment or the
/// beat's hit, which jump.
fn face(t: f64, i: usize, count: usize, pulse: AudioPulse) -> Face {
    // How much it sings at all: nothing in silence.
    let sing = smoothstep(0.02, 0.4, f64::from(pulse.bass));

    // One long note a turn, swelling and dying away; whoever's turn it is not hums.
    let turn = (t / TURN).floor();
    let into = t / TURN - turn;
    let singer = (turn as i64).rem_euclid(count.max(1) as i64) as usize;
    let mine = if singer == i {
        smoothstep(0.0, 0.35, into) * smoothstep(1.0, 0.65, into)
    } else {
        0.0
    };

    // Every half minute it pulls a face, with music or without: it winks, the next time it
    // looks left and right (it has forgotten the words), and the time after it says "oh".
    let within = t.rem_euclid(EVERY);
    let act =
        smoothstep(FACE_FROM, FACE_FROM + 0.6, within) * smoothstep(FACE_TO, FACE_TO - 0.6, within);
    let which = ((t / EVERY).floor() as i64).rem_euclid(3);
    let pulled = |n: i64| if which == n { act } else { 0.0 };
    let side = -(TAU * (within - FACE_FROM) / (FACE_TO - FACE_FROM)).sin();
    Face {
        note: sing * mix(mix(HUM, 1.0, mine), HUM, act),
        wink: pulled(0),
        oh: pulled(2),
        look: side * pulled(1),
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

/// How far down the middle of the grin is at `x`.
fn lip(x: f64, f: &Face) -> f64 {
    0.4 + 0.025 * f.oh - 0.2 * (1.0 - f.oh) * (x / 0.48).powi(2) - 0.22 * f.wink * x
}

/// How far inside the mouth cut through the skin, a grin or an "oh", the point `(x, y)` is.
fn mouth(x: f64, y: f64, f: &Face, spooky: f64) -> f64 {
    let wide = mix(0.48, 0.17, f.oh);
    let jagged = 0.5 * smoothstep(0.3, 1.0, spooky);
    let zigzag = 2.0 * ((7.0 * x).rem_euclid(1.0) - 0.5).abs();
    let half = (0.034 + 0.075 * f.oh) * (1.0 - (x / wide).powi(2)) * (1.0 - jagged * zigzag);
    half - (y - lip(x, f)).abs()
}

/// How far inside the open mouth of a song the point `(x, y)` is: from the grin down, as far
/// as the jaw has dropped.
fn throat(x: f64, y: f64, f: &Face) -> f64 {
    let down = y - lip(x, f);
    let deep = 0.3 * f.note * (1.0 - (x / 0.4).powi(4));
    down.min(deep - down)
}

/// How far inside something cut through the skin the point `(x, y)` is, in half widths of the
/// pumpkin from its middle; negative on the skin.
fn cut(x: f64, y: f64, f: &Face, spooky: f64) -> f64 {
    let mut inside = mouth(x, y, f, spooky);
    let nose = y - 0.09;
    inside = inside.max((0.05 - nose).min((nose + 0.07 - 1.3 * x.abs()) / 1.64));
    let frown = spooky - SPOOKY;
    let brow = -0.41 - 0.056 * f.oh;
    for (side, open) in [(-1.0, 1.0), (1.0, 1.0 - f.wink)] {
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
/// wavers by six parts in a hundred and never faster than 0.8 radians a second, so at the
/// fastest speed (10) it brightens no more than twice in any second.
fn candle(t: f64) -> (f64, f64) {
    let burn = 0.97 + 0.018 * (0.5 * t).sin() + 0.012 * (0.8 * t + 1.1).sin();
    (burn, 0.12 * (0.6 * t + 0.4).sin())
}

/// `under` with `over` laid on it, `k` of it.
fn lay(under: [f64; 3], over: [f64; 3], k: f64) -> [f64; 3] {
    [
        mix(under[0], over[0], k),
        mix(under[1], over[1], k),
        mix(under[2], over[2], k),
    ]
}

/// How much light a part of a colour (0 to 1, as it is sent to the projector) gives.
fn to_light(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The part of a colour that gives this much light: [`to_light`] the other way.
fn from_light(l: f64) -> f64 {
    if l <= 0.003_130_8 {
        12.92 * l
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// The skin with the song's light behind it, `k` of it (0 to 1). It is mixed as light, so what
/// it adds is `k` of [`ROOM`] and never more, whatever the skin's colour.
fn lit_by_song(skin: [f64; 3], k: f64) -> [f64; 3] {
    let (from, to) = (skin.map(to_light), THROAT.map(to_light));
    let gap: f64 = (0..3).map(|i| LUMA[i] * (to[i] - from[i])).sum();
    lay(from, to, k * ROOM / gap.max(ROOM)).map(from_light)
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
    let mut skin = lay(plain, FLESH.map(|p| p * burn), edge);
    let song = smoothstep(0.0, 0.05, throat(x, y, f));
    if song > 0.0 {
        skin = lit_by_song(skin, song);
    }
    let hole = cover(inside, px);
    if hole <= 0.0 {
        return skin;
    }
    let near = (-((x - lean).powi(2) + (y - 0.25).powi(2)) / 0.2).exp();
    let light = burn * (0.68 + 0.18 * near);
    lay(skin, CANDLE.map(|p| p * light), hole)
}

/// The pumpkins at time `t`, singing as `pulse` says, cut as spooky as `dial` is set (`None`:
/// as friendly as they come).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let spooky = GeneratorKind::SingingPumpkin
        .dial()
        .map_or(SPOOKY, |d| d.value(dial));
    carved(t, c, color, pulse, spooky)
}

/// [`draw`] with the pumpkins cut `spooky` (0 friendly to 1 spooky).
fn carved(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse, spooky: f64) -> Frame {
    let patch = patch(&c);
    let faces: Vec<(Pumpkin, Face)> = patch
        .iter()
        .enumerate()
        .map(|(i, one)| (*one, face(t, i, patch.len(), pulse)))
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
