//! The lava lamp: soft blobs of wax that warm at the bottom, stretch, rise, cool and sink,
//! joining and parting on the way, between a pool below and a cap above. The water between them
//! is true black; each blob has only a soft halo that dies near it.
//!
//! The wax is a field of soft hills added up, lit where the field is over a level, so two blobs
//! that come close reach for each other and become one. The level is chosen every frame so that
//! the wax always covers the same area: wax does not grow or shrink when it joins.
//!
//! What keeps it gentle on people is the way it is drawn. A place brightens only when wax moves
//! over it, and the periods below are so long that this is under three times a second even at
//! speed 10. The wax swells with [`AudioPulse::bass`], the slow body of the sound. A beat, of
//! which a look is told three a second at most, is answered by a glow that grows and dies away,
//! a few hundredths of the light and never a jump. And no wax is brighter than orange, whatever
//! the tint.

use super::super::canvas::{cover, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use std::f64::consts::{PI, TAU};

/// How much wax there is, 0 to 1, until its dial says otherwise: the dial's own default.
const WAX: f64 = 0.5;
/// A picture this many times as long as it is wide is a tall or a wide lamp with every blob in
/// it; anything rounder gets two large lazy ones.
const LONG: f64 = 1.35;
/// How much more wax there seems to be, and how much brighter it is, when the bass is loudest.
const SWELL: f64 = 0.12;
const GLOW: f64 = 0.08;
/// How much brighter it is at the height of a beat's glow.
const BEAT: f64 = 0.06;
/// The brightest the wax is without music.
const BRIGHT: f64 = 0.82;
/// The colour of the wax at the bottom, hot, and at the top, cool.
const HOT: [f64; 3] = [1.0, 0.46, 0.06];
const COOL: [f64; 3] = [0.74, 0.10, 0.36];
/// Where the glass is, in from the edge of the picture: no light at all from the first to the
/// edge, and the wax is whole from the second in.
const GLASS: (f64, f64) = (0.02, 0.14);
/// How many places the wax is measured at to find the level it is lit from.
const PLACES: f64 = 1600.0;
/// The lowest that level goes, so black water is never taken for wax.
const LOWEST: f64 = 0.2;
/// How wide the wax's edge is at least, however fine the picture. Liquid has no hard edge, and
/// a soft one is what keeps wax that passes quickly, at speed 10, a slow rise of light: at 0.012
/// some places of a tall lamp had half a flash six times a second, and at this three at most.
const SOFT: f64 = 0.04;

/// How one blob goes about, for ever: nothing here ever starts again somewhere else.
struct Path {
    /// Where across the lamp it rises, -1 to 1.
    lane: f64,
    /// Its size, in the square measure.
    r: f64,
    /// How long it takes up and down again, at speed 1, and where in that it starts, 0 to 1.
    period: f64,
    start: f64,
    /// How long it takes to sway to the side and back.
    sway: f64,
}

/// A [`Path`], written short.
const fn path(lane: f64, r: f64, period: f64, start: f64, sway: f64) -> Path {
    Path {
        lane,
        r,
        period,
        start,
        sway,
    }
}

/// The blobs of a tall or a wide lamp. At speed 0.6 one takes a little over a minute to rise. The
/// periods share no beat, so the lamp is never seen to repeat.
const SEVEN: [Path; 7] = [
    path(-0.62, 0.125, 101.0, 0.06, 163.0),
    path(0.55, 0.105, 86.0, 0.38, 181.0),
    path(-0.05, 0.14, 117.0, 0.71, 211.0),
    path(-0.4, 0.09, 83.0, 0.55, 139.0),
    path(0.8, 0.095, 107.0, 0.87, 191.0),
    path(0.22, 0.115, 94.0, 0.18, 173.0),
    path(-0.85, 0.085, 89.0, 0.30, 151.0),
];

/// The blobs of a round or a square lamp.
const TWO: [Path; 2] = [
    path(-0.55, 0.15, 101.0, 0.05, 163.0),
    path(0.55, 0.13, 86.0, 0.40, 181.0),
];

/// A blob where it is now: its middle and how far it goes across and down, in the square
/// measure.
#[derive(Clone, Copy)]
struct Blob {
    x: f64,
    y: f64,
    a: f64,
    b: f64,
}

/// All the wax of one frame.
struct Lamp {
    blobs: Vec<Blob>,
    /// Half the picture across and down, in the square measure.
    half: (f64, f64),
    /// How strong the field is at the edge of the wax.
    level: f64,
}

impl Lamp {
    /// The lamp at time `t` in a picture `ax` by `ay` (the square measure), with `amount` of
    /// wax (0 to 1) and `bass` in the music (0 to 1).
    fn at(t: f64, (ax, ay): (f64, f64), amount: f64, bass: f64) -> Self {
        let paths: &[Path] = if ax.max(ay) < LONG { &TWO } else { &SEVEN };
        let grown = ((0.5 + amount) * (1.0 + SWELL * bass)).sqrt();
        let pull = if ay > LONG { 0.3 } else { 0.15 };
        let mut blobs: Vec<Blob> = paths
            .iter()
            .map(|p| {
                let (s, c) = (TAU * (t / p.period + p.start)).sin_cos();
                // Longest where it moves fastest, with the same area throughout.
                let stretch = 1.0 + pull * s * s;
                Blob {
                    x: p.lane * (0.5 * ax - 0.27) + 0.03 * (TAU * (t / p.sway + p.start)).sin(),
                    y: (0.5 * ay - 0.2) * c,
                    a: p.r * grown / stretch,
                    b: p.r * grown * stretch,
                }
            })
            .collect();
        // The pool the wax rises from and the cap it gathers under.
        let pool = (0.5 * ax - 0.28).max(0.22) * grown;
        blobs.push(Blob {
            x: 0.0,
            y: 0.5 * ay - 0.12,
            a: pool,
            b: 0.055 * grown,
        });
        blobs.push(Blob {
            x: 0.0,
            y: 0.1 - 0.5 * ay,
            a: 0.7 * pool,
            b: 0.035 * grown,
        });
        let mut lamp = Self {
            blobs,
            half: (0.5 * ax, 0.5 * ay),
            level: LOWEST,
        };
        lamp.level = lamp.edge();
        lamp
    }

    /// How far inside the glass a point is, negative outside: the largest shape with round ends
    /// that fits the picture, which is a circle in a square one.
    fn inside(&self, x: f64, y: f64) -> f64 {
        let past = |v: f64, half: f64| (v.abs() - (half - 0.5)).max(0.0);
        0.5 - past(x, self.half.0).hypot(past(y, self.half.1))
    }

    /// How strong the wax's field is at a point, and how steeply it falls there. A blob alone
    /// is 0.5625 strong at its edge and gone at twice its size.
    fn field(&self, x: f64, y: f64) -> (f64, f64) {
        let glass = smoothstep(GLASS.0, GLASS.1, self.inside(x, y));
        if glass <= 0.0 {
            return (0.0, 0.0);
        }
        let (mut sum, mut gx, mut gy) = (0.0, 0.0, 0.0);
        for blob in &self.blobs {
            let (dx, dy) = (0.5 * (x - blob.x) / blob.a, 0.5 * (y - blob.y) / blob.b);
            let k = 1.0 - dx * dx - dy * dy;
            if k > 0.0 {
                sum += k * k;
                gx += 2.0 * k * dx / blob.a;
                gy += 2.0 * k * dy / blob.b;
            }
        }
        (sum * glass, gx.hypot(gy))
    }

    /// The level that leaves as much of the picture under wax as the blobs have between them:
    /// the field is measured at places spread evenly over it, and the strongest of them, as
    /// many as that area holds, are wax.
    fn edge(&self) -> f64 {
        let (ax, ay) = (2.0 * self.half.0, 2.0 * self.half.1);
        let cell = (ax * ay / PLACES).sqrt();
        let (across, down) = ((ax / cell).ceil() as u32, (ay / cell).ceil() as u32);
        let mut found = Vec::with_capacity(across as usize * down as usize);
        for j in 0..down {
            let y = ((f64::from(j) + 0.5) / f64::from(down) - 0.5) * ay;
            for i in 0..across {
                let x = ((f64::from(i) + 0.5) / f64::from(across) - 0.5) * ax;
                found.push(self.field(x, y).0);
            }
        }
        found.sort_unstable_by(|a, b| b.total_cmp(a));
        // A little under the sum of them: some of the pool and the cap is behind the glass.
        let area = 0.92 * PI * self.blobs.iter().map(|b| b.a * b.b).sum::<f64>();
        let held = area / (ax * ay) * found.len() as f64;
        // Between two places, so the level moves as smoothly as the wax does.
        let nth = held as usize;
        let at = |i: usize| found.get(i).copied().unwrap_or(0.0);
        let level = at(nth) + (at(nth + 1) - at(nth)) * held.fract();
        level.max(LOWEST)
    }
}

/// Draws the lamp with its dial at `dial` (0 to 1; `None` is as much wax as it comes with).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    wax(t, c, color, pulse, dial.map_or(WAX, f64::from))
}

/// Draws the lamp with `amount` of wax in it, 0 to 1.
fn wax(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse, amount: f64) -> Frame {
    let bass = f64::from(pulse.bass);
    let lamp = Lamp::at(t, (c.ax, c.ay), amount.clamp(0.0, 1.0), bass);
    // The hit is whole on the beat and dies away: this starts from nothing there, is at its
    // height a tenth of a second later and dies away with the hit.
    let hit = f64::from(pulse.beat_hit);
    let beat = 4.0 * hit * (1.0 - hit);
    let gain = BRIGHT * (1.0 + GLOW * bass + BEAT * beat);
    let soft = c.px.max(SOFT);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let (field, slope) = lamp.field(px, py);
        if field <= 0.0 {
            return [0.0; 3];
        }
        let near = field / lamp.level;
        // Where two blobs meet the field is flat for a moment; there the edge is only as wide
        // as this slope makes it.
        let body = cover((field - lamp.level) / slope.max(1.5), soft);
        let halo = 0.22 * near.min(1.0).powi(2);
        let lum = gain * (body * (0.78 + 0.22 * smoothstep(1.0, 2.6, near)) + (1.0 - body) * halo);
        let warm = smoothstep(-0.45 * c.ay, 0.45 * c.ay, py);
        [0, 1, 2].map(|i| lum * (COOL[i] + (HOT[i] - COOL[i]) * warm))
    })
}

#[cfg(test)]
#[path = "lava_lamp_tests.rs"]
mod tests;
