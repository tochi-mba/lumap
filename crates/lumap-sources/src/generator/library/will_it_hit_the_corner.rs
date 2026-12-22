//! Will it hit the corner?: a smiling badge drifting in straight lines inside the surface's
//! edges, changing colour at each bounce. Its path is laid with whole numbers, so once every few
//! minutes it goes exactly into a corner: light runs out along both edges from there and
//! confetti falls. In between it only just misses, and winces.
//!
//! It is a pure function of the time and the music's [`AudioPulse`] on a canvas of any shape,
//! and lights only what it draws. It stays gentle by how it is laid out: the badge's colours all
//! give the same light, and so do its eyes and mouth, whatever the tint ([`even`]), so neither a
//! bounce nor its face going by nor a beat changes the brightness; its rim is soft, so a place
//! it only just touches barely lights; and the path is slow enough ([`BOUNCES`]) that at the
//! fastest speed there is (10) it still bounces no more than twice a second.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

/// Minutes from one corner to the next at speed 1, until the look's dial says otherwise. It
/// starts half way between two.
const MINUTES: f64 = 4.0;
/// Half the badge's side, in the square measure (the picture's short side is 1): about a hand
/// wide on a door.
const HALF: f64 = 0.11;
/// How round the badge's own corners are.
const ROUND: f64 = 0.4 * HALF;
/// How far in from its edge the badge comes up to its full light.
const RIM: f64 = 0.06;
/// The fastest the badge drifts across, short sides a second at speed 1.
const DRIFT: f64 = 0.15;
/// How fast it drifts down for each unit across. Not 1, or on a square its path would keep to
/// the two diagonals and every bounce would be nearly a corner.
const SLOPE: f64 = 0.8;
/// The most bounces a second at speed 1: ten times this is two.
const BOUNCES: f64 = 0.2;
/// How long a bounce takes to change the colour and turn the face, in seconds.
const TURN: f64 = 0.35;
/// How long it takes to come up to its full light when it sets out, in seconds.
const WAKE: f64 = 2.0;
/// How long the light and the confetti of a corner last, in seconds.
const PARTY: f64 = 6.0;
/// How many pieces of confetti a corner throws.
const PIECES: i64 = 36;
/// How wide the light along the edges is, in the square measure.
const LINE: f64 = 0.01;
/// The badge's colours, the signal green first. Each gives the same light, half of full.
const COLOURS: [[f64; 3]; 5] = [
    [0.67, 0.80, 0.20],
    [0.30, 0.79, 0.92],
    [1.0, 0.62, 0.80],
    [1.0, 0.64, 0.25],
    [0.80, 0.68, 1.0],
];
/// The colour of its eyes and mouth on each of those: another hue that gives nearly the same
/// light. Dark ones would make every place they cross blink.
const FACES: [[f64; 3]; 5] = [
    [1.0, 0.56, 0.98],
    [1.0, 0.64, 0.15],
    [0.35, 0.82, 0.15],
    [0.15, 0.77, 1.0],
    [0.50, 0.80, 0.15],
];

/// The grey that gives the light all of those give, half of full.
const GREY: f64 = 0.735;
/// The most any of them may differ from that grey in light, as a share of full light, once
/// tinted. Two of them are then under a tenth apart, which is what counts as a flash.
const APART: f64 = 0.03;

/// The look at `t` seconds, its dial ([`GeneratorKind::dial`]) at `dial`. With music the badge
/// blinks on the beat; nothing else moves with it.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let minutes = GeneratorKind::WillItHitTheCorner
        .dial()
        .map_or(MINUTES, |d| d.value(dial));
    bounce(t, c, color, pulse, minutes)
}

/// The look with `minutes` from one corner to the next.
fn bounce(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse, minutes: f64) -> Frame {
    let mut m = Moment::at(t, &c, minutes);
    m.colour = even(m.colour, color);
    m.face = even(m.face, color);
    let mut dots = c.dots();
    if m.since < PARTY {
        celebrate(&mut dots, &c, m.corner, m.since);
    }
    badge(&mut dots, &c, &m, f64::from(pulse.beat_hit));
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| dots[y as usize * wide + x as usize])
    };
    scratch::give_dots(dots);
    drawn
}

/// How much light a colour gives, 0 to 1 (WCAG's relative luminance).
fn light(rgb: [f64; 3]) -> f64 {
    let part = |c: f64| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(rgb[0]) + 0.7152 * part(rgb[1]) + 0.0722 * part(rgb[2])
}

/// `colour` with as much of its hue as `tint` lets it keep: a strong tint takes far more light
/// from one hue than from another, so it is drawn towards [`GREY`] until the two, tinted, are
/// no more than [`APART`]. A white tint leaves the badge's colours as they are.
fn even(colour: [f64; 3], tint: [f32; 4]) -> [f64; 3] {
    let tinted =
        |rgb: [f64; 3]| light([0, 1, 2].map(|i| rgb[i] * f64::from(tint[i].clamp(0.0, 1.0))));
    let apart = (tinted(colour) - tinted([GREY; 3])).abs();
    let kept = if apart > APART { APART / apart } else { 1.0 };
    colour.map(|part| GREY + (part - GREY) * kept)
}

/// How many times the badge crosses the picture from side to side, and from top to bottom,
/// between one corner and the next. It sets out from the middle of the picture, so it goes
/// exactly into a corner half way through (and once every time round after that) when both are
/// odd, and into no other corner before then when they share no factor. Rounded down, so the
/// path is never quicker than [`BOUNCES`].
fn crossings(c: &Canvas, seconds: f64) -> (f64, f64) {
    let (wide, tall) = (c.ax - 2.0 * HALF, c.ay - 2.0 * HALF);
    let drift = DRIFT.min(BOUNCES / (1.0 / wide + SLOPE / tall));
    let odd = |n: f64| 2 * (((n - 1.0) / 2.0).floor().max(0.0) as i64) + 1;
    let across = odd(drift * seconds / wide);
    let mut down = odd(SLOPE * drift * seconds / tall);
    while shared(across, down) > 1 {
        down -= 2;
    }
    (across as f64, down as f64)
}

/// The largest whole number that divides both.
fn shared(a: i64, b: i64) -> i64 {
    if b == 0 {
        a
    } else {
        shared(b, a % b)
    }
}

/// The badge along one way of the picture.
struct Along {
    /// Where it is between the two edges, 0 to 1.
    at: f64,
    /// Which way it looks, -1 to 1: where it is going, turned round through the bounce.
    look: f64,
    /// How many bounces it has made, a new one counting up over [`TURN`].
    bounces: f64,
}

impl Along {
    /// The badge `crossed` crossings on, one crossing lasting `seconds`.
    fn new(crossed: f64, seconds: f64) -> Self {
        let whole = crossed.floor();
        let part = crossed - whole;
        let turn = TURN / seconds;
        let look = smoothstep(0.0, turn, part.min(1.0 - part));
        let (at, look) = if far_side(whole) {
            (1.0 - part, -look)
        } else {
            (part, look)
        };
        Self {
            at,
            look,
            bounces: whole - 1.0 + smoothstep(0.0, turn, part),
        }
    }
}

/// Whether the badge is at the right or the bottom after a whole number of crossings.
fn far_side(crossings: f64) -> bool {
    crossings.rem_euclid(2.0) > 0.5
}

/// Everything about the badge at one time.
struct Moment {
    /// The badge's middle, from the picture's top left, in the square measure.
    at: (f64, f64),
    /// Which way it looks across and down, -1 to 1.
    look: (f64, f64),
    /// Its colour.
    colour: [f64; 3],
    /// The colour of its eyes and mouth.
    face: [f64; 3],
    /// How much of its light it has, up to 1: dim as it sets out.
    wake: f64,
    /// How far it is from touching the nearest corner: 0 only when it is exactly in one.
    miss: f64,
    /// How much it winces, 0 to 1: it is about to miss a corner, or just did.
    wince: f64,
    /// How much it cheers, 0 to 1: this time it goes in.
    cheer: f64,
    /// The last corner it went into: 0 or 1 across and down.
    corner: (f64, f64),
    /// Seconds since then.
    since: f64,
}

impl Moment {
    fn at(t: f64, c: &Canvas, minutes: f64) -> Self {
        let seconds = minutes * 60.0;
        let (across, down) = crossings(c, seconds);
        let round = t / seconds;
        let x = Along::new(0.5 + across * round, seconds / across);
        let y = Along::new(0.5 + down * round, seconds / down);
        // Half a pixel inside the edges, so that a fit a hair out loses none of it.
        let inset = HALF + 0.5 * c.px;
        let (wide, tall) = (c.ax - 2.0 * inset, c.ay - 2.0 * inset);

        let hit = (round - 0.5).floor() + 0.5;
        let since = (round - hit) * seconds;
        let until = seconds - since;
        let side = |n: f64| f64::from(u8::from(far_side((0.5 + n * hit).round())));
        let cheer = smoothstep(2.5, 1.5, until).max(smoothstep(PARTY, 4.5, since));
        let miss = (x.at.min(1.0 - x.at) * wide).max(y.at.min(1.0 - y.at) * tall);

        let bounces = x.bounces + y.bounces;
        let from = bounces.floor();
        let turned = bounces - from;
        let turning = |of: [[f64; 3]; 5]| {
            let colour = |n: f64| of[n.rem_euclid(5.0) as usize];
            let (old, new) = (colour(from), colour(from + 1.0));
            [0, 1, 2].map(|i| old[i] + (new[i] - old[i]) * turned)
        };
        Self {
            at: (inset + x.at * wide, inset + y.at * tall),
            look: (x.look, y.look),
            colour: turning(COLOURS),
            face: turning(FACES),
            wake: 0.35 + 0.65 * smoothstep(0.0, WAKE, t.abs()),
            miss,
            wince: smoothstep(0.2, 0.06, miss) * (1.0 - cheer),
            cheer,
            corner: (side(across), side(down)),
            since,
        }
    }
}

/// Draws the badge over whatever is there: a soft rounded square with two eyes and a mouth. The
/// eyes half close on a beat (`hit`), and nearly shut when it winces.
fn badge(dots: &mut [[f64; 3]], c: &Canvas, m: &Moment, hit: f64) {
    let px = c.px;
    let eye_wide = 0.13 * HALF;
    let eye_tall =
        0.24 * HALF * (1.0 - 0.6 * hit) * (1.0 - 0.75 * m.wince) * (1.0 + 0.25 * m.cheer);
    let (mouth_wide, mouth_top) = (0.44 * HALF, 0.26 * HALF);
    // How far the middle of the mouth hangs under its ends: a smile, or a frown under nought.
    let bend = HALF * (0.26 * (1.0 - 1.7 * m.wince) + 0.12 * m.cheer);
    let reach = HALF + px;
    c.around(
        (m.at.0 / c.ax, m.at.1 / c.ay),
        (reach, reach),
        |i, dx, dy| {
            let (qx, qy) = (dx.abs() - (HALF - ROUND), dy.abs() - (HALF - ROUND));
            let inside = ROUND - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
            let body = smoothstep(-0.5 * px, RIM, inside);
            if body <= 0.0 {
                return;
            }
            let (fx, fy) = (dx - m.look.0 * 0.2 * HALF, dy - m.look.1 * 0.2 * HALF);
            let from_eye =
                ((fx.abs() - 0.36 * HALF) / eye_wide).hypot((fy + 0.2 * HALF) / eye_tall);
            let eye = cover((1.0 - from_eye) * eye_wide.min(eye_tall), px);
            let sag = bend * (1.0 - (fx / mouth_wide).powi(2));
            let ends = mouth_wide - fx.abs();
            let lips = cover((0.06 * HALF - (fy - mouth_top - sag).abs()).min(ends), px);
            let open = cover((fy - mouth_top).min(mouth_top + sag - fy).min(ends), px) * m.cheer;
            let face = eye.max(lips).max(open);
            for (n, part) in dots[i].iter_mut().enumerate() {
                let colour = m.colour[n] + (m.face[n] - m.colour[n]) * face;
                *part = *part * (1.0 - body) + body * m.wake * colour;
            }
        },
    );
}

/// Draws what a hit sets off, `since` seconds after it: a thin light running out along both
/// edges from `corner`, and confetti thrown out of it that falls. Both grow out of nothing and
/// fade away.
fn celebrate(dots: &mut [[f64; 3]], c: &Canvas, corner: (f64, f64), since: f64) {
    let px = c.px;
    let mut lay = |i: usize, light: f64, colour: [f64; 3]| {
        for (part, colour) in dots[i].iter_mut().zip(colour) {
            *part = part.max(light * colour);
        }
    };
    let front = 0.6 * since;
    let glow = 0.75 * smoothstep(PARTY, 2.0, since);
    // How lit the light along an edge is, `off` from the edge and `along` it from the corner.
    let edge = |off: f64, along: f64| {
        cover(LINE - off, px) * smoothstep(front, front - 0.12, along) * glow
    };
    let (left, top) = ((corner.0 - 0.5) * c.ax, (corner.1 - 0.5) * c.ay);
    c.around((corner.0, 0.5), (LINE + px, 0.5 * c.ay), |i, dx, dy| {
        lay(i, edge(dx.abs(), (dy - top).abs()), COLOURS[0]);
    });
    c.around((0.5, corner.1), (0.5 * c.ax, LINE + px), |i, dx, dy| {
        lay(i, edge(dy.abs(), (dx - left).abs()), COLOURS[0]);
    });

    let bright = 0.9 * smoothstep(0.0, 1.0, since) * smoothstep(PARTY, 3.5, since);
    // Into the picture; and up first, from a corner at the bottom.
    let inward = 1.0 - 2.0 * corner.0;
    for k in 0..PIECES {
        let across = inward * (0.06 + 0.42 * hash(k, 61, 1));
        let throw = hash(k, 73, 4);
        let down = if corner.1 > 0.5 {
            -0.35 - 0.6 * throw
        } else {
            0.3 * throw - 0.05
        };
        let at = (
            corner.0 + across * since / c.ax,
            corner.1 + (down * since + 0.175 * since * since) / c.ay,
        );
        let spin = since * (1.0 + 1.5 * hash(k, 89, 7)) + hash(k, 97, 8) * TAU;
        let (s, co) = spin.sin_cos();
        let size = 0.008 + 0.006 * hash(k, 79, 5);
        let colour = COLOURS[k as usize % COLOURS.len()];
        let reach = 1.2 * size + px;
        c.around(at, (reach, reach), |i, dx, dy| {
            let (long, short) = (dx * co + dy * s, dy * co - dx * s);
            let inside = (size - long.abs()).min(0.55 * size - short.abs());
            lay(i, cover(inside, px) * bright, colour);
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "will_it_hit_the_corner_tests.rs"]
mod tests;
