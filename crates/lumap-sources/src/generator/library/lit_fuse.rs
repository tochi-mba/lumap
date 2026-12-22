//! The lit fuse: a cord round the picture's frame with a spark eating along it, spitting embers
//! and leaving a red glow that cools. It slows down on the last side, stops, seems to go out,
//! and then one of three endings: a burst of sparks, a flag that says BANG, or a candle lit in
//! the middle. A pure function of the time and the music's [`AudioPulse`] on a canvas of any
//! shape; everything it does not light is true black.
//!
//! It is safe for the people in the room by how it is drawn, not by a limiter. The spark burns
//! steadily: what fizzes is its embers, small points that move. Lights laid over one another
//! take the brighter of the two and are never added up. Every light swells once a lap and fades
//! once, and the shortest lap is over twenty seconds long. The music throws the embers further
//! and makes nothing brighter. And at no moment is a quarter of the picture lit by a tenth of
//! full light, so not even a dial swept to and fro through the endings makes a flash of it.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::nature::blackbody;
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// How long the fuse burns at speed 1 with its dial where it comes, in seconds.
const SECONDS: f64 = 45.0;
/// How long an ending lasts, from the spark's arrival to the next fuse being lit.
const ENDING: f64 = 14.0;
/// How long after the spark arrives the ending goes off: it seems to have gone out.
const GOES: f64 = 1.8;
/// How long the burst takes to swell: a third of a second of real time at four times the speed,
/// the most the speed slider gives. An address may give ten times: the burst is then quicker,
/// and dim enough ([`GLOW`]) that at the size a show draws it no 64th of the picture reaches a
/// tenth of full light.
const SWELL: f64 = 1.2;
/// The most the burst's soft light on the wall gives, in its middle. With [`HOT`], which holds
/// its sparks, and [`light`], which never adds two up, it is what keeps the burst from being a
/// flash: a test holds the sum of it, so raise neither without that.
const GLOW: f64 = 0.34;

/// How far in from the picture's edge the cord runs, in the square measure.
const INSET: f64 = 0.05;
/// Half the cord's thickness.
const CORD: f64 = 0.014;
/// The colour of cord that has not burnt yet: dim, only enough to see where the spark will go.
const HEMP: [f64; 3] = [0.17, 0.12, 0.08];
/// How many seconds the burnt cord takes to cool to about a third of its heat.
const COOLS: f64 = 3.0;

/// How many embers are in the air round the spark.
const EMBERS: usize = 24;
/// How many sparks the burst throws.
const BURST: usize = 56;
/// The hottest anything here is: yellow-white, never pure white.
const HOT: f64 = 0.85;

/// Half the flag's width, its top edge and its height.
const FLAG: (f64, f64, f64) = (0.31, -0.13, 0.26);
/// How long the flag's cloth takes to drop, the largest light here: a third of a second of real
/// time even at ten times the speed, the most any address gives.
const DROP: f64 = 3.0;
/// How wide and high one square of the flag's letters is.
const SQUARE: f64 = 0.024;
/// BANG, each letter five squares wide and seven high, a row's leftmost square its highest bit.
const BANG: [[u8; 7]; 4] = [
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
    ],
    [
        0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
    ],
    [
        0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
    ],
];

/// How far under the picture's middle the candle's wick is.
const WICK: f64 = 0.04;
/// How long the spark takes to run in from the end of the cord to the candle.
const RUN: f64 = 1.8;
/// How long the candle's flame takes to grow.
const GROWS: f64 = 2.0;

/// Draws the look at `t` seconds on its own clock, a new fuse lit at 0, with its dial (how many
/// seconds it burns) at `dial`, `None` for its default.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let burn = GeneratorKind::LitFuse
        .dial()
        .map_or(SECONDS, |d| d.value(dial));
    burning(t, burn, c, color, pulse)
}

/// What happens when the spark gets to the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// Sparks thrown out from the middle to the whole picture.
    Burst,
    /// A small puff, and a flag that says BANG.
    Flag,
    /// The spark runs in and lights a candle.
    Candle,
}

/// Where the look is in its round of burning and ending.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    /// Which fuse it is, counted from the one lit at 0.
    lap: i64,
    /// How many seconds ago this fuse was lit.
    since: f64,
    /// How many seconds it burns.
    burn: f64,
}

impl Moment {
    fn at(t: f64, burn: f64) -> Self {
        let round = burn + ENDING;
        let lap = (t / round).floor();
        Self {
            lap: lap as i64,
            since: (t - lap * round).max(0.0),
            burn,
        }
    }

    /// How many seconds ago the spark reached the end; negative while it burns.
    fn after(self) -> f64 {
        self.since - self.burn
    }

    /// The three endings take turns, the burst first.
    fn ending(self) -> Ending {
        match self.lap.rem_euclid(3) {
            0 => Ending::Burst,
            1 => Ending::Flag,
            _ => Ending::Candle,
        }
    }

    /// How bright the spark burns: it swells as it is lit, burns steadily, and dies at the end.
    fn spark(self) -> f64 {
        if self.after() < 0.0 {
            smoothstep(0.0, 0.6, self.since)
        } else {
            1.0 - smoothstep(0.0, 0.9, self.after())
        }
    }

    /// How much of the next fuse's cord is laid, as the ending rests.
    fn laid(self) -> f64 {
        smoothstep(ENDING - 2.5, ENDING - 0.5, self.after())
    }
}

/// The cord's way round the picture: clockwise from the top left corner and back to it, in the
/// square measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Track {
    /// Half its width and half its height.
    half: (f64, f64),
    /// How long it is.
    len: f64,
    /// The share of its length, and of the burning, that comes before the last side.
    last: (f64, f64),
}

impl Track {
    fn on(c: &Canvas) -> Self {
        let (hx, hy) = (0.5 * c.ax - INSET, 0.5 * c.ay - INSET);
        let len = 4.0 * (hx + hy);
        let way = 1.0 - 2.0 * hy / len;
        Self {
            half: (hx, hy),
            len,
            // A steady run, then one that slows to a stop, joined without a change of speed.
            last: (way, way / (2.0 - way)),
        }
    }

    /// How far round the spark is when `share` (0 to 1) of the burning is done: a steady run
    /// over three sides, slowing to a stop along the last.
    fn reached(&self, share: f64) -> f64 {
        let (way, when) = self.last;
        let share = share.clamp(0.0, 1.0);
        let gone = if share <= when {
            way * share / when
        } else {
            let left = (1.0 - share) / (1.0 - when);
            1.0 - (1.0 - way) * left * left
        };
        self.len * gone
    }

    /// What share of the burning is done as the spark passes `along`: [`Self::reached`] turned
    /// round.
    fn burnt_at(&self, along: f64) -> f64 {
        let (way, when) = self.last;
        let gone = (along / self.len).clamp(0.0, 1.0);
        if gone <= way {
            gone * when / way
        } else {
            1.0 - (1.0 - when) * ((1.0 - gone) / (1.0 - way)).sqrt()
        }
    }

    /// The point `along` the track, and which way is into the picture there.
    fn place(&self, along: f64) -> ((f64, f64), (f64, f64)) {
        let (hx, hy) = self.half;
        let s = along.clamp(0.0, self.len);
        if s < 2.0 * hx {
            ((s - hx, -hy), (0.0, 1.0))
        } else if s < 2.0 * (hx + hy) {
            ((hx, s - 2.0 * hx - hy), (-1.0, 0.0))
        } else if s < 4.0 * hx + 2.0 * hy {
            ((3.0 * hx + 2.0 * hy - s, hy), (0.0, -1.0))
        } else {
            ((-hx, 4.0 * hx + 3.0 * hy - s), (1.0, 0.0))
        }
    }

    /// How far the point is from the track, and how far along the track the nearest part is.
    #[inline]
    fn nearest(&self, px: f64, py: f64) -> (f64, f64) {
        let (hx, hy) = self.half;
        let (qx, qy) = (px.abs() - hx, py.abs() - hy);
        let off = if qx <= 0.0 && qy <= 0.0 {
            -qx.max(qy)
        } else {
            qx.max(0.0).hypot(qy.max(0.0))
        };
        let (x, y) = (px.clamp(-hx, hx), py.clamp(-hy, hy));
        let along = match (qy > qx, px < 0.0, py < 0.0) {
            (true, _, true) => x + hx,
            (false, false, _) => 2.0 * hx + y + hy,
            (true, _, false) => 3.0 * hx + 2.0 * hy - x,
            (false, true, _) => 4.0 * hx + 3.0 * hy - y,
        };
        (off, along)
    }
}

/// The brighter of two colours, part by part.
#[inline]
fn brighter(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i].max(b[i]))
}

/// Lays a small round light of size `r` over `dots`, its middle at `at` in the square measure.
/// It never adds to what is there: where lights cross, the brighter one shows.
fn light(c: &Canvas, dots: &mut [[f64; 3]], at: (f64, f64), r: f64, glow: [f64; 3]) {
    let at = (at.0 / c.ax + 0.5, at.1 / c.ay + 0.5);
    c.around(at, (3.0 * r, 3.0 * r), |i, dx, dy| {
        let d2 = (dx * dx + dy * dy) / (r * r);
        if d2 < 9.0 {
            let w = (-d2).exp();
            dots[i] = brighter(dots[i], glow.map(|v| v * w));
        }
    });
}

/// Where ember `k` is and how bright and hot it is, or `None` while it is not in the air. It
/// leaves the spark where the spark was then, flies into the picture and falls, and is dark at
/// both ends of its life. The music throws it: `reach` times as far, and `hop` up on a beat.
fn ember(
    k: usize,
    m: Moment,
    track: &Track,
    reach: f64,
    hop: f64,
) -> Option<((f64, f64), f64, f64)> {
    let k = k as i64;
    let span = 1.1 + 0.9 * hash(k, 41, 1);
    let turn = m.since / span + hash(k, 43, 2);
    let life = turn - turn.floor();
    let nth = (turn.floor() as i64).wrapping_add(m.lap.wrapping_mul(977));
    let born = m.since - life * span;
    if !(0.0..m.burn).contains(&born) {
        return None;
    }
    let (from, into) = track.place(track.reached(born / m.burn));
    let lean = 2.6 * (hash(k, 47, nth) - 0.5);
    let (sin, cos) = lean.sin_cos();
    let far = reach * (0.05 + 0.11 * hash(k, 53, nth)) * life * (1.6 - 0.6 * life);
    let at = (
        from.0 + far * (into.0 * cos - into.1 * sin),
        from.1 + far * (into.0 * sin + into.1 * cos) + 0.05 * life * life - hop * life,
    );
    let bright = smoothstep(0.0, 0.1, life) * (1.0 - life).powf(1.5);
    Some((at, bright, 0.4 + 0.4 * (1.0 - life)))
}

/// Where spark `k` of the burst is `x` seconds into it, and how bright and hot it is: thrown
/// from the middle, slowing down and falling a little, and gone on its own time.
fn thrown(k: usize, x: f64, lap: i64, c: &Canvas) -> ((f64, f64), f64, f64) {
    let k = k as i64;
    let way = TAU * (k as f64 + hash(k, 61, lap)) / BURST as f64;
    let far = (0.3 + 0.7 * hash(k, 67, lap)) * (1.0 - (-2.2 * x).exp());
    let span = 2.4 + 1.8 * hash(k, 71, lap);
    let at = (
        0.46 * c.ax * far * way.cos(),
        0.46 * c.ay * far * way.sin() + 0.02 * x * x,
    );
    let bright = smoothstep(0.0, SWELL, x) * (1.0 - smoothstep(0.35 * span, span, x));
    (at, bright, HOT - 0.35 * (x / span).min(1.0))
}

/// The burst's soft light on the wall at a distance `r` from the middle, `x` seconds into it.
#[inline]
fn burst_glow(r: f64, x: f64) -> [f64; 3] {
    let near = (1.0 - (r / 0.45).powi(2)).max(0.0);
    let v =
        GLOW * smoothstep(0.0, SWELL, x) * (1.0 - smoothstep(SWELL, SWELL + 2.0, x)) * near.powi(3);
    [v, 0.72 * v, 0.4 * v]
}

/// Whether the flag has a letter at this point of its lettering, both in squares from the top
/// left of the first letter.
fn lettered(across: f64, down: f64) -> bool {
    if !(0.0..23.0).contains(&across) || !(0.0..7.0).contains(&down) {
        return false;
    }
    let (col, row) = (across as usize, down as usize);
    let (letter, square) = (col / 6, col % 6);
    square < 5 && (BANG[letter][row] >> (4 - square)) & 1 == 1
}

/// How brightly the flag shows at `(px, py)`, `x` seconds after the puff: a rod, and the cloth
/// dropping from it, its letters left dark. `pixel` is the size of one pixel.
fn flag(px: f64, py: f64, x: f64, pixel: f64) -> f64 {
    let (half, top, high) = FLAG;
    if px.abs() > half + 0.05 || (py - top - 0.5 * high).abs() > 0.5 * high + 0.05 {
        return 0.0;
    }
    let there = 1.0 - smoothstep(7.2, 8.7, x);
    let rod = 0.5
        * smoothstep(0.1, 0.7, x)
        * cover(half + 0.025 - px.abs(), pixel)
        * cover(0.007_f64.max(0.7 * pixel) - (py - top).abs(), pixel);
    let drop = smoothstep(0.6, 0.6 + DROP, x);
    // The cloth stirs slowly, more the further it hangs below the rod.
    let stir = (9.0 * px + 1.5 * x).sin();
    let y = py - 0.03 * stir * (py - top).max(0.0);
    let cloth = smoothstep(0.0, 0.1, drop)
        * cover(half - px.abs(), pixel)
        * cover(y - top, pixel)
        * cover(top + high * drop - y, pixel);
    let ink = lettered(
        px / SQUARE + 11.5,
        (y - top - 0.5 * (high - 7.0 * SQUARE)) / SQUARE,
    );
    let shade = if ink { 0.0 } else { 0.54 + 0.04 * stir };
    there * rod.max(cloth * shade)
}

/// The candle at `(px, py)`, `x` seconds after the spark sets off for it: the wax comes up out
/// of the dark as the spark runs in, and the flame grows on the wick when it gets there.
fn candle(px: f64, py: f64, x: f64, pixel: f64) -> [f64; 3] {
    let there = 1.0 - smoothstep(7.2, 8.7, x);
    let burn = smoothstep(RUN, RUN + GROWS, x) * there;
    let mut rgb = [0.0; 3];
    let wax = cover(0.045 - px.abs(), pixel)
        * cover(py - WICK - 0.012, pixel)
        * cover(0.32 - py, pixel)
        * smoothstep(0.0, 1.2, x)
        * there;
    if wax > 0.0 {
        // The top of the wax glows with the flame above it.
        let v = wax * (0.13 + 0.2 * burn * smoothstep(0.2, WICK, py));
        rgb = [v, 0.85 * v, 0.65 * v];
    }
    if burn <= 0.0 {
        return rgb;
    }
    let near = (1.0 - (px.hypot(py - WICK + 0.08) / 0.34).powi(2)).max(0.0);
    let halo = 0.17 * burn * near.powi(3);
    rgb = brighter(rgb, [halo, 0.8 * halo, 0.5 * halo]);
    let up = (WICK - py) / (0.22 * burn);
    if (0.0..1.0).contains(&up) {
        // Widest a third of the way up and drawn to a point, which leans slowly to and fro.
        let half = 0.1 * burn * up.powf(0.45) * (1.0 - up).powf(0.9);
        let off = (px - 0.015 * (1.3 * x).sin() * up * up) / half.max(1e-6);
        let body = (1.0 - off * off).max(0.0);
        if body > 0.0 {
            let heat = HOT * body.sqrt() * (0.6 + 0.4 * (1.0 - up));
            rgb = brighter(rgb, blackbody(heat).map(|v| v * body.powf(0.35)));
        }
    }
    rgb
}

/// Lays the small lights of an ending over `dots`, `x` seconds after it went off.
fn ending_lights(c: &Canvas, dots: &mut [[f64; 3]], m: Moment, track: &Track, x: f64) {
    match m.ending() {
        Ending::Burst => {
            let r = 0.009_f64.max(0.7 * c.px);
            for k in 0..BURST {
                // Each spark draws a short tail: where it was a moment ago, and before that.
                for ago in 0..3 {
                    let ago = f64::from(ago);
                    let (at, bright, heat) = thrown(k, x - 0.05 * ago, m.lap, c);
                    let gain = bright * (1.0 - 0.3 * ago);
                    if gain > 0.0 {
                        light(c, dots, at, r, blackbody(heat).map(|v| v * gain));
                    }
                }
            }
        }
        Ending::Flag => {
            let v = 0.28 * smoothstep(0.0, 0.5, x) * (1.0 - smoothstep(0.5, 2.2, x));
            if v > 0.0 {
                let r = 0.05 + 0.03 * x;
                light(c, dots, (0.0, FLAG.1), r, [v, 0.85 * v, 0.7 * v]);
            }
        }
        Ending::Candle => {
            let r = 0.009_f64.max(0.7 * c.px);
            let level = smoothstep(0.0, 0.4, x) * (1.0 - smoothstep(RUN, RUN + 0.5, x));
            if level <= 0.0 {
                return;
            }
            let from = track.place(track.len).0;
            for ago in 0..9 {
                let ago = f64::from(ago);
                let k = smoothstep(0.0, RUN, x - 0.05 * ago);
                // It hangs a little, as a cord would.
                let at = (
                    from.0 * (1.0 - k),
                    from.1 + (WICK - from.1) * k + 0.08 * (PI * k).sin(),
                );
                let glow = blackbody(HOT * (1.0 - ago / 10.0));
                light(c, dots, at, r, glow.map(|v| v * level));
            }
        }
    }
}

/// Draws the look `t` seconds on, a fuse that burns for `burn` seconds.
fn burning(t: f64, burn: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let m = Moment::at(t, burn);
    let track = Track::on(&c);
    let mut dots = c.dots();
    let r = 0.007_f64.max(0.7 * c.px);
    let reach = 1.0 + 0.4 * f64::from(pulse.bass);
    let hop = 0.07 * f64::from(pulse.beat_hit);
    for k in 0..EMBERS {
        if let Some((at, bright, heat)) = ember(k, m, &track, reach, hop) {
            light(&c, &mut dots, at, r, blackbody(heat).map(|v| v * bright));
        }
    }
    let spark = m.spark();
    if spark > 0.0 {
        let head = track.place(track.reached(m.since / burn)).0;
        let core = blackbody(HOT).map(|v| v * spark);
        light(&c, &mut dots, head, 0.013_f64.max(0.9 * c.px), core);
        let around = [0.5 * spark, 0.25 * spark, 0.08 * spark];
        light(&c, &mut dots, head, 0.035_f64.max(1.5 * c.px), around);
    }
    let x = m.after() - GOES;
    if x > 0.0 {
        ending_lights(&c, &mut dots, m, &track, x);
    }
    let shows = (x > 0.0).then(|| m.ending());
    let half = CORD.max(0.9 * c.px);
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x_px, y_px| {
            let (u, v) = c.uv(x_px, y_px);
            let (px, py) = c.sq(u, v);
            let mut rgb = dots[y_px as usize * wide + x_px as usize];
            let (off, along) = track.nearest(px, py);
            let cord = cover(half - off, c.px);
            if cord > 0.0 {
                let ago = m.since - burn * track.burnt_at(along);
                let (hemp, heat) = if ago < 0.0 {
                    (1.0, 0.0)
                } else {
                    // It chars and reddens as the spark passes, and cools.
                    let charred = smoothstep(0.0, 0.3, ago);
                    let glow = charred * (-ago / COOLS).exp();
                    (m.laid().max(1.0 - charred), 0.42 * glow)
                };
                let ash = blackbody(heat);
                // Twisted strands, fixed to the cord.
                let twist = 0.8 + 0.2 * (FRAC_PI_2 * along / CORD).sin();
                let hemp = hemp * twist;
                rgb = brighter(
                    rgb,
                    std::array::from_fn(|i| cord * ash[i].max(HEMP[i] * hemp)),
                );
            }
            rgb = match shows {
                Some(Ending::Burst) => brighter(rgb, burst_glow(px.hypot(py), x)),
                Some(Ending::Flag) => {
                    let v = flag(px, py, x, c.px);
                    brighter(rgb, [v, 0.92 * v, 0.84 * v])
                }
                Some(Ending::Candle) => brighter(rgb, candle(px, py, x, c.px)),
                None => rgb,
            };
            let edge = c.vignette(u, v);
            rgb.map(|v| v * edge)
        })
    };
    scratch::give_dots(dots);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "lit_fuse_tests.rs"]
mod tests;
