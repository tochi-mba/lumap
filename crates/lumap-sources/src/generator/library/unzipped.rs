//! *Unzipped*: the surface is denim with a zip down the middle (along the long side, so
//! sideways on a wide one). The pull runs down, the two sides peel back behind it and one flat
//! field of daylight shows. Half way it sticks: it wags, backs up a little, tries again and
//! goes. Then it stands open, and zips itself shut. The dial changes what is inside, from sky
//! through gold to clear (alpha 0), where whatever lies beneath the surface shows.
//!
//! What keeps it safe to look at, at any speed, is the way it is drawn. A place's light goes one
//! way as the zip opens past it: bright teeth, teeth in the shade of the pull, dark metal, then
//! daylight that comes up slowly behind the pull ([`REACH_IN`]). Shutting is the same the other
//! way, so a place brightens once as the zip opens and once as it shuts. While it is stuck only
//! the pull moves, over what is dark already: the sides stay as far apart as they were. A beat
//! lifts the light by [`SWELL`], under the tenth that counts as a flash. `lumap-core`'s
//! `flashing.rs` says how few beats of a song a round may last.
//!
//! The pull always moves a notch at a time, a notch every [`BEAT`] seconds and [`BEATS`] to a
//! round, so held on a song (*Keep the song's beat*) each beat pulls it one notch. It takes its
//! place from the time alone: the music's level comes and goes in one frame, and a pull that
//! followed it would jump.
//!
//! What it costs: how far the sides stand apart is worked out once a row, and only the pixels
//! near the zip draw teeth or the pull.

use super::super::canvas::{cover, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

/// How long the pull takes over one notch, in seconds at speed 1, and how many of those make a
/// round.
const BEAT: f64 = 2.0 / 3.0;
const BEATS: f64 = 32.0;
/// One round, in seconds at speed 1: what `GeneratorKind::cycle` says.
const ROUND: f64 = BEATS * BEAT;
/// When in a round the zip starts to open, stands open, starts to close and is shut, in notches.
const OPENS: f64 = 2.0;
const OPEN: f64 = 14.0;
const CLOSES: f64 = 18.0;
const SHUT: f64 = 30.0;
/// Where the pull is after each notch down, as a share of its way. It sticks at a half and backs
/// up at notch [`SLIPS`].
const NOTCHES: [f64; 13] = [
    0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.5, 0.5, 0.5, 0.6, 0.75, 0.9, 1.0,
];
const SLIPS: usize = 8;
/// How far it backs up: this share of its way, and never further than this length. The sides stay
/// where they are, so this must be less than what the pull and its shade cover.
const SLIP: f64 = 0.06;
const SLIP_MOST: f64 = 0.05;
/// How many notches after it starts to open it begins to wag, for how many, and how far each
/// way, in radians.
const WAGS: f64 = 5.0;
const WAG_LASTS: f64 = 3.0;
const WAG: f64 = 0.16;

/// How far from either end of the zip the pull stops, in the square measure (the surface's
/// short side is 1), as every length here.
const STOP: f64 = 0.1;
/// How far each side draws back at most, and how far behind the pull it is most of the way.
const GAP: f64 = 0.33;
const REACH: f64 = 0.6;
/// How far under the pull the two sides already part.
const LIP: f64 = 0.045;
/// How far behind the pull the daylight is all there, and at most this share of the pull's way;
/// and how bright it is right behind the pull, as a share of that.
const REACH_IN: f64 = 0.55;
const REACH_SHARE: f64 = 0.6;
const DUSK: f64 = 0.2;
/// How far under the pull its shade on the joined teeth starts to end, and where it has ended:
/// past the tab, so a tab that swings uncovers no bright tooth.
const SHADE: (f64, f64) = (0.23, 0.33);
/// How wide the dark tape beside the teeth is (wider than the tab swings), and the roll of an
/// open side.
const TAPE: f64 = 0.065;
const ROLL: f64 = 0.12;
/// A tooth, along the zip: 4 % of the short side, and never under four pixels. How far it
/// reaches past the edge of its side, and back onto it.
const TOOTH: f64 = 0.04;
const OVER: f64 = 0.02;
const ROOT: f64 = 0.036;
/// The pull's body: how far it reaches either way along the zip, and half its width at the top
/// and at the bottom.
const BODY: f64 = 0.045;
const SHOULDER: f64 = 0.07;
const WAIST: f64 = 0.053;
/// The tab that hangs from it: where it hangs from, its middle from there, half its length and
/// half its width, and how round its corners are.
const TAB_FROM: f64 = 0.03;
const TAB_MIDDLE: f64 = 0.075;
const TAB_HALF: (f64, f64) = (0.085, 0.036);
const TAB_ROUND: f64 = 0.02;

/// How bright the cloth is, the roll before it turns away (no brighter, or it would be one more
/// brightening), and where it has turned away.
const CLOTH: f64 = 0.5;
const CREST: f64 = 0.5;
const DARK: f64 = 0.15;
const TAPE_LIGHT: f64 = 0.2;
/// Teeth joined, and in the shade of the pull or parted.
const TOOTH_LIGHT: f64 = 0.86;
const TOOTH_SHADE: f64 = 0.34;
/// What is inside: a light blue sky and gold, both well short of white.
const SKY: [f64; 3] = [0.42, 0.66, 0.86];
const GOLD: [f64; 3] = [0.86, 0.64, 0.26];
const BRASS: [f64; 3] = [0.86, 0.68, 0.32];
const STEEL: [f64; 3] = [0.28, 0.29, 0.31];
/// How much brighter all of it is on a beat.
const SWELL: f64 = 0.04;

/// Draws the zip at time `t`, with its dial at `dial` (`None`: sky inside).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let inside = GeneratorKind::Unzipped
        .dial()
        .map_or(0.0, |d| d.value(dial));
    let gold = inside.clamp(0.0, 1.0);
    let clear = (inside - 1.0).clamp(0.0, 1.0);
    let zip = Arc::new(Zip::at(t, &c, color));
    let light: [f64; 3] =
        std::array::from_fn(|i| (SKY[i] + (GOLD[i] - SKY[i]) * gold) * zip.through[i]);
    let gain = 1.0 + SWELL * f64::from(pulse.beat_hit);

    let drawn = Arc::clone(&zip);
    let mut frame = c.paint([1.0, 1.0, 1.0, color[3]], move |x, y| {
        let (cloth, open) = drawn.pixel(x, y);
        let day = drawn.day(x, y);
        let shown = open * (1.0 - clear) * (DUSK + (1.0 - DUSK) * day);
        // How much of the pixel there is at all: the colour is what that much is painted.
        let there = 1.0 - open * clear * day;
        if there <= 0.0 {
            return [0.0; 3];
        }
        std::array::from_fn(|i| (cloth[i] + light[i] * shown) * gain / there)
    });
    if clear > 0.0 {
        // Inside there is nothing, not black: what is beneath shows.
        let wide = c.w as usize * 4;
        for (y, row) in (0..c.h).zip(frame.rgba.chunks_exact_mut(wide)) {
            for (x, pixel) in (0..c.w).zip(row.chunks_exact_mut(4)) {
                let (_, b, gap) = zip.place(x, y);
                if b.abs() > gap + zip.px {
                    continue;
                }
                let gone = zip.pixel(x, y).1 * clear * zip.day(x, y);
                pixel[3] = (f64::from(pixel[3]) * (1.0 - gone)).round() as u8;
            }
        }
    }
    frame
}

/// How far down its way the pull is at time `t`, 0 to 1, when it backs up by `slip` of its way.
/// With no slip, how far down the sides have parted.
fn way(t: f64, slip: f64) -> f64 {
    let beat = t.rem_euclid(ROUND) / BEAT;
    // Which notch it is on, and how much of it is done: it moves, then rests a moment.
    let notch = |since: f64| (since.floor(), smoothstep(0.0, 0.8, since.fract()));
    if (OPENS..OPEN).contains(&beat) {
        let (k, done) = notch(beat - OPENS);
        let at = |k: usize| {
            if k == SLIPS {
                NOTCHES[k] - slip
            } else {
                NOTCHES[k]
            }
        };
        let k = (k as usize).min(NOTCHES.len() - 2);
        at(k) + (at(k + 1) - at(k)) * done
    } else if (OPEN..CLOSES).contains(&beat) {
        1.0
    } else if (CLOSES..SHUT).contains(&beat) {
        let (k, done) = notch(beat - CLOSES);
        1.0 - (k + done) / (SHUT - CLOSES)
    } else {
        0.0
    }
}

/// How much of the daylight has come in where the pull has not left room for it, at time `t`: none
/// but while the zip stands open.
fn flood(t: f64) -> f64 {
    let beat = t.rem_euclid(ROUND) / BEAT;
    smoothstep(OPEN - 1.0, OPEN + 1.0, beat) * smoothstep(CLOSES + 1.0, CLOSES - 1.0, beat)
}

/// How far the tab swings to one side at time `t`, in radians: once each way while it is stuck.
fn wag(t: f64) -> f64 {
    let since = t.rem_euclid(ROUND) / BEAT - OPENS - WAGS;
    if !(0.0..WAG_LASTS).contains(&since) {
        return 0.0;
    }
    let ends = smoothstep(0.0, 0.5, since) * smoothstep(WAG_LASTS, WAG_LASTS - 0.5, since);
    WAG * (TAU * since / WAG_LASTS).sin() * ends
}

/// How far each side stands back from the middle at `a` along a zip parted down to `parted`.
fn gap(a: f64, parted: f64) -> f64 {
    // Nothing at all while it is parted no further than its top stop: shut is shut.
    let lip = LIP * smoothstep(0.0, 0.06, parted - STOP);
    let behind = (parted + lip - a.max(STOP)).max(0.0);
    GAP * (1.0 - (-behind / REACH).exp())
}

/// Lays `paint` over `under`, covering `share` of it, and takes as much from `open`.
fn lay(under: &mut [f64; 3], open: &mut f64, paint: [f64; 3], share: f64) {
    for (part, p) in under.iter_mut().zip(paint) {
        *part += (p - *part) * share;
    }
    *open *= 1.0 - share;
}

/// The zip at one moment on one canvas.
struct Zip {
    /// Whether the zip runs across the picture, not down it.
    wide: bool,
    /// One pixel, in the square measure.
    px: f64,
    /// Where the pull is along the zip, and how far down the sides have parted: the same but
    /// while the pull backs up.
    pull: f64,
    parted: f64,
    /// The sine and cosine of the tab's swing.
    swing: (f64, f64),
    /// How far each side stands back at each row (each column of a wide picture).
    gaps: Vec<f64>,
    /// How much of the daylight has come up at each row, 0 to 1.
    days: Vec<f64>,
    /// How long one tooth's place is.
    tooth: f64,
    /// The cloth's colour, and how much of each part any other colour keeps: the metal and the
    /// light keep their own under any tint, but have nothing of a part the tint has none of.
    tint: [f64; 3],
    through: [f64; 3],
}

impl Zip {
    fn at(t: f64, c: &Canvas, color: [f32; 4]) -> Self {
        let wide = c.w > c.h;
        let (long, count) = if wide { (c.ax, c.w) } else { (c.ay, c.h) };
        // `long` is at least 1, so there is always some way to go.
        let far = long - 2.0 * STOP;
        let pull = STOP + way(t, SLIP.min(SLIP_MOST / far)) * far;
        let parted = STOP + way(t, 0.0) * far;
        let (reach, flood) = (REACH_IN.min(REACH_SHARE * far), flood(t));
        let along = |i: u32| (f64::from(i) + 0.5) * c.px;
        let tint: [f64; 3] = std::array::from_fn(|i| f64::from(color[i].clamp(0.0, 1.0)));
        Self {
            wide,
            px: c.px,
            pull,
            parted,
            swing: wag(t).sin_cos(),
            gaps: (0..count).map(|i| gap(along(i), parted)).collect(),
            days: (0..count)
                .map(|i| smoothstep(0.0, 1.0, (parted + LIP - along(i)) / reach + flood))
                .collect(),
            tooth: TOOTH.max(4.0 * c.px),
            tint,
            through: tint.map(|part| (6.0 * part).min(1.0)),
        }
    }

    /// Where a pixel is along the zip and across it from its middle, and how far each side stands
    /// back there.
    fn place(&self, x: u32, y: u32) -> (f64, f64, f64) {
        let (row, column) = if self.wide { (x, y) } else { (y, x) };
        let a = (f64::from(row) + 0.5) * self.px;
        let b = (f64::from(column) + 0.5) * self.px - 0.5;
        (a, b, self.gaps[row as usize])
    }

    /// How much of the daylight has come up at a pixel, 0 to 1.
    fn day(&self, x: u32, y: u32) -> f64 {
        let row = if self.wide { x } else { y };
        self.days[row as usize]
    }

    /// Everything but the light inside at a pixel: its colour, already scaled by how much of the
    /// pixel it covers, and how much of the pixel is open.
    fn pixel(&self, x: u32, y: u32) -> ([f64; 3], f64) {
        let (a, b, gap) = self.place(x, y);
        // How far onto its side the point is from that side's edge; negative in the gap.
        let on = b.abs() - gap;
        // No line of light down a zip that is shut.
        let mut open = cover(-on, self.px) * (gap / self.px).min(1.0);
        let cloth = self.cloth(a, b, on, gap);
        let mut rgb = self.tint.map(|part| part * cloth);
        let stitch = self.stitch(a, b);
        if stitch > 0.0 {
            lay(&mut rgb, &mut 0.0, self.metal(BRASS, 0.62), stitch);
        }
        rgb = rgb.map(|part| part * (1.0 - open));
        if on.abs() < ROOT + self.px {
            let share = self.teeth(a, b, gap);
            let clear_of = smoothstep(SHADE.0, SHADE.1, a - self.parted);
            let lit = TOOTH_SHADE + (TOOTH_LIGHT - TOOTH_SHADE) * clear_of;
            lay(&mut rgb, &mut open, self.metal(BRASS, lit), share);
        }
        let below = a - self.pull;
        if below > -0.1 && below < 0.25 && b.abs() < 0.12 {
            let (share, lit) = self.slider(below, b);
            lay(&mut rgb, &mut open, self.metal(STEEL, lit), share);
        }
        (rgb, open)
    }

    /// A colour that does not take the cloth's tint, `lit` bright.
    fn metal(&self, paint: [f64; 3], lit: f64) -> [f64; 3] {
        std::array::from_fn(|i| paint[i] * self.through[i] * lit)
    }

    /// How bright the cloth is `on` its side by that much: a twill weave with the dark tape
    /// along the zip, and on a side that is drawn back a roll that turns away into the dark.
    fn cloth(&self, a: f64, b: f64, on: f64, gap: f64) -> f64 {
        let thread = 0.018_f64.max(4.0 * self.px);
        let weave = CLOTH * (1.0 + 0.1 * (TAU * (a + b) / thread).sin());
        let flat = TAPE_LIGHT + (weave - TAPE_LIGHT) * cover(on - TAPE, self.px);
        let drawn = smoothstep(0.0, 0.1, gap);
        if drawn <= 0.0 {
            return flat;
        }
        let k = on / ROLL;
        let rolled = DARK
            + (CREST - DARK) * smoothstep(0.0, 0.8, k)
            + (weave - CREST) * smoothstep(0.8, 1.3, k);
        flat + (rolled - flat) * drawn
    }

    /// How much of the point the dashed stitching down both edges covers: further out than the
    /// roll ever comes, so it never moves.
    fn stitch(&self, a: f64, b: f64) -> f64 {
        const EACH: f64 = 0.055;
        let across = 0.006 - (b.abs() - 0.465).abs();
        if across <= -self.px {
            return 0.0;
        }
        let along = 0.016 - ((a / EACH).fract() - 0.5).abs() * EACH;
        cover(across, self.px) * cover(along, self.px)
    }

    /// How much of the point a tooth covers. The teeth are on the two sides in turn, each
    /// fixed to its own: shut, they reach past the middle between each other; drawn back, they
    /// stand out into the light.
    fn teeth(&self, a: f64, b: f64, gap: f64) -> f64 {
        let place = a / self.tooth;
        let off = (place.fract() - 0.5).abs() * self.tooth;
        let first = place.floor().rem_euclid(2.0) < 1.0;
        let on = if first { -b - gap } else { b - gap };
        cover(0.38 * self.tooth - off, self.px)
            * cover(on + OVER, self.px)
            * cover(ROOT - on, self.px)
    }

    /// How much of the point `below` the pull's middle and `b` to the side the pull covers, and
    /// how bright it is there: dark metal, a shield with a tab hanging from it.
    fn slider(&self, below: f64, b: f64) -> (f64, f64) {
        let half = SHOULDER + (WAIST - SHOULDER) * smoothstep(-BODY, BODY, below);
        let body = cover((half - b.abs()).min(BODY - below.abs()), self.px);
        let (sin, cos) = self.swing;
        let hung = below - TAB_FROM;
        let (along, across) = (hung * cos + b * sin, b * cos - hung * sin);
        let past = (
            (along - TAB_MIDDLE).abs() - (TAB_HALF.0 - TAB_ROUND),
            across.abs() - (TAB_HALF.1 - TAB_ROUND),
        );
        let outside =
            past.0.max(0.0).hypot(past.1.max(0.0)) + past.0.max(past.1).min(0.0) - TAB_ROUND;
        let slot = cover(
            (0.012 - across.abs()).min(0.028 - (along - 0.105).abs()),
            self.px,
        );
        // Round from side to side: brightest down the middle.
        let shield = 1.0 - 0.55 * (b.abs() / half).min(1.0).powi(2);
        let tab = 1.0 - 0.35 * (across / TAB_HALF.1).powi(2) - 0.65 * slot;
        (
            body.max(cover(-outside, self.px)),
            (shield * body + tab * (1.0 - body)).max(0.2),
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "unzipped_tests.rs"]
mod tests;
