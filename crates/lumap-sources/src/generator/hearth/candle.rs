//! Candlelight: one wax candle. A tapered flame stands on a dark wick, and its light shows
//! through the wax below it and falls softly on the dark around it. The candle keeps its shape
//! and size on a surface of any shape; on a tall one the wax is longer.
//!
//! It is slow on purpose. Everything that moves the flame's outline does so well under a third
//! of a time a second, so at speed 10, forwards or backwards, no place of the picture rises by
//! a tenth of full light more than twice in a second, and no single point more than three
//! times. The quick shimmer and what the music does are both far under that tenth.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::nature::blackbody;
use crate::{AudioPulse, Frame};

/// Where the top of the wax is, below the middle of the picture (square measure).
const BRIM: f64 = 0.25;
/// Half the width of the wax.
const WAX: f64 = 0.085;
/// How far the round mouth of the wax bows down in front and up behind, seen a little from above.
const BOW: f64 = 0.016;
/// How high the wick stands out of the wax, how far its tip bends, and half its thickness.
const WICK: f64 = 0.085;
const WICK_BEND: f64 = 0.010;
const WICK_HALF: f64 = 0.006;
/// Where the root of the flame is: a little way up the wick.
const ROOT: f64 = BRIM - 0.02;
/// How far the light on the dark around the flame reaches from the flame's heart.
const HALO: f64 = 0.36;
/// Wax that has run down the front: how far from the middle, and how far down.
const RUNS: [(f64, f64); 2] = [(-0.052, 0.075), (0.063, 0.12)];
/// The hottest the flame gets: pale yellow. White hot would throw pure white.
const HOTTEST: f64 = 0.93;

/// The flame at time `t`: how tall it stands, how far its tip leans, and how bright it burns.
/// Only the shimmer in its brightness, too small to see as a flash, is quick. The lean is the
/// slowest: a point in the middle of its swing is lit twice each time it goes there and back.
fn flicker(t: f64) -> (f64, f64, f64) {
    let tall = 0.45 * (1.0 + 0.05 * (t * 0.9).sin() + 0.015 * (t * 1.5 + 1.3).sin());
    let lean = 0.018 * (t * 0.45).sin() + 0.003 * (t * 0.8 + 0.7).sin();
    let burn = 0.94 + 0.03 * (t + 0.4).sin() + 0.006 * (t * 7.7 + 2.0).sin();
    (tall, lean, burn)
}

/// The candle at one moment, drawn on one canvas.
#[derive(Clone, Copy)]
struct Candle {
    /// One pixel, in the square measure.
    px: f64,
    /// Where the bottom of the wax is.
    foot: f64,
    tall: f64,
    lean: f64,
    burn: f64,
    /// How bright the middle of the halo is.
    halo: f64,
}

impl Candle {
    /// The candle at time `t`. The music breathes in the halo: between beats it draws in, and a
    /// beat brings it back to what it is with no music. The halo is dim, so even all of that is
    /// a small change of light; the flame and the wax hardly dip at all.
    fn at(t: f64, c: &Canvas, pulse: AudioPulse) -> Self {
        let dip = 1.0 - f64::from(pulse.pump());
        let (tall, lean, burn) = flicker(t);
        let burn = burn * (1.0 - 0.07 * dip);
        Self {
            px: c.px,
            foot: 0.5 * c.ay - 0.05,
            tall,
            lean,
            burn,
            halo: 0.22 * burn * (1.0 - 1.5 * dip),
        }
    }

    /// How brightly the wax shines at a point: by the flame's light coming through it, so
    /// brightest at the top and fading down.
    fn wax(&self, x: f64, y: f64) -> f64 {
        let down = y - BRIM;
        let across = x / WAX;
        if across.abs() > 1.1 || down < -2.0 * BOW || y > self.foot + BOW {
            return 0.0;
        }
        let bow = BOW * (1.0 - across * across).max(0.0).sqrt();
        let body = cover(
            (WAX - x.abs()).min(down + bow).min(self.foot + bow - y),
            self.px,
        );
        let glow = 0.10 + 0.60 * (-down.max(0.0) / 0.085).exp();
        // Darker towards its sides, because it is round.
        let mut lit = body * glow * (1.0 - 0.45 * across * across);
        for (from, long) in RUNS {
            let off = (x - from).hypot((down - long).max(0.0));
            let half = 0.011 + 0.004 * (down / long).clamp(0.0, 1.0);
            let run = cover((half - off).min(down + 0.004), self.px);
            lit = lit.max(run * glow * 1.12);
        }
        // The melted pool in its mouth, lit from right above.
        let mouth = cover(1.0 - across.hypot(down / BOW), self.px / BOW);
        let pool = 0.72 * (1.0 - 0.35 * across * across);
        let lit = lit * (1.0 - mouth) + pool * mouth;
        // It goes into the dark before its foot, so it never ends in a cut.
        lit * smoothstep(self.foot + BOW, self.foot - 0.10, y) * self.burn
    }

    /// The colour of the flame at a point, black outside it.
    fn flame(&self, x: f64, y: f64) -> [f64; 3] {
        // `up` runs from 0 at the root to 1 at the tip.
        let up = (ROOT - y) / self.tall;
        if !(0.0..1.0).contains(&up) {
            return [0.0; 3];
        }
        // Widest a third of the way up and drawn to a point at the tip, which leans.
        let half = 0.195 * up.powf(0.45) * (1.0 - up).powf(0.9);
        let off = (x - self.lean * up * up) / half.max(1e-6);
        let body = 1.0 - off * off;
        if body <= 0.0 {
            return [0.0; 3];
        }
        // Cooler close round the wick, where the wax has not caught yet.
        let cool = 0.5 * (-(x / 0.022).powi(2) - ((y - BRIM + 0.06) / 0.05).powi(2)).exp();
        let heat = (self.burn * body.sqrt() * (1.0 - 0.45 * up)).min(HOTTEST) * (1.0 - cool);
        let edge = body.powf(0.35);
        blackbody(heat).map(|part| part * edge)
    }

    /// How much of a point the wick covers, and how far up the wick the point is (0 to 1).
    fn wick(&self, x: f64, y: f64) -> (f64, f64) {
        let up = ((BRIM - y) / WICK).clamp(0.0, 1.0);
        let past = (BRIM - WICK - y).max(0.0) + (y - BRIM - 0.003).max(0.0);
        let off = (x - WICK_BEND * up * up).hypot(past);
        // Never thinner than the pixels can show.
        (cover(WICK_HALF.max(0.75 * self.px) - off, self.px), up)
    }

    /// The colour of a point of the picture, in the square measure.
    fn colour(&self, x: f64, y: f64) -> [f64; 3] {
        let from_heart = x.hypot(y - ROOT + 0.4 * self.tall) / HALO;
        let halo = self.halo * (1.0 - from_heart * from_heart).max(0.0).powi(3);
        let wax = self.wax(x, y);
        let flame = self.flame(x, y);
        let lit = [
            halo.max(wax).max(flame[0]),
            (0.82 * halo).max(0.80 * wax).max(flame[1]),
            (0.55 * halo).max(0.56 * wax).max(flame[2]),
        ];
        // The wick is dark in front of all of it, and only its tip smoulders.
        let (wick, up) = self.wick(x, y);
        let ember = smoothstep(0.6, 1.0, up) * wick;
        let bare = 1.0 - wick;
        [
            lit[0] * bare + 0.45 * ember,
            lit[1] * bare + 0.12 * ember,
            lit[2] * bare + 0.02 * ember,
        ]
    }
}

/// The candle at time `t`, tinted with `color`.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let candle = Candle::at(t, &c, pulse);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        candle.colour(px, py)
    })
}

#[cfg(test)]
#[path = "candle_tests.rs"]
mod tests;
