//! *Window light*: light from a window that is not there. A soft, slanted patch of four panes
//! lies on the wall as the sun would throw it through glass at the hour of the show, with leaf
//! shadows stirring in it: low, pink and stretched at dawn, short and white at noon, long and
//! orange before sunset. After dark it is faint street light through branches, and now and
//! then a car passes outside and two bright patches sweep across and are gone.
//!
//! Light on a matte wall is the same from every seat, so nothing gives it away, as long as it
//! has no hard edge: every edge is soft (softer the further it is from the sill end), the bars
//! between the panes and the leaf shadows keep a little light in them, and the patch never
//! comes near the frame of the picture.
//!
//! It lights a room with people in it, so at any one hour what stirs is slow enough, and what
//! jumps small enough, that no place on the wall brightens by a tenth of full light more than
//! three times in a second, at speed 10 or -10, whatever the music does. A look cannot ease the
//! music, so the bass never moves the leaf shadows: it only thins them, by less than a tenth.
//! Nor can it ease the hour: one that is changed many times a second still can pass that
//! (`todo/window-light-hour-eased.md`).
//!
//! What it costs: one inverse slant (a handful of multiplications) and a test for every pixel;
//! inside the patch, a few smooth steps and one lookup in a [`Lattice`] hashed once a frame.
//! The patch lights about two fifths of the picture at most and the rest is black and skipped.

use super::canvas::{smoothstep, Canvas};
use super::{hash, Lattice};
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::Dial;

/// How far in from every edge of the picture the light always stops, in the square measure:
/// nothing at all is lit nearer the frame than half of this, and the patch itself (with its
/// soft edges) stays a whole margin in.
pub(super) const MARGIN: f64 = 0.07;

/// The hour drawn when nothing says what time it is: [`ShowHour::UNTOLD`].
pub(super) const UNTOLD: ShowHour = ShowHour::UNTOLD;

/// A held time of day under this many hours is the dial at its start: follow the clock.
const FOLLOW: f64 = 0.05;

/// How many hours after sunset (or before sunrise) the sun's own light is quite gone.
const TWILIGHT: f64 = 1.5;

/// The light of the sun high in the sky, of a low sun in the morning and in the evening, and
/// of the street lamp at night.
const NOON: [f64; 3] = [1.0, 0.95, 0.86];
const DAWN: [f64; 3] = [1.0, 0.58, 0.56];
const DUSK: [f64; 3] = [1.0, 0.5, 0.18];
const LAMP: [f64; 3] = [1.0, 0.66, 0.34];
/// How bright the street light is beside the sun's.
const LAMP_GAIN: f64 = 0.3;
/// The light of a passing car.
const HEADLAMP: [f64; 3] = [0.9, 0.95, 1.0];
/// How bright a passing car is at most.
///
/// It crosses in 2.8 s, a quarter of a second at speed 10, so on the street light it stays under
/// a tenth of full light: a rise that small is not a flash, whatever else moves in that second.
const CAR_GAIN: f64 = 0.17;

/// How many times larger the window is than the sizes written below ([`sun_patch`],
/// [`lamp_patch`], [`car_patches`]), bars and all, wherever the surface has the room.
const LARGER: f64 = 1.8;
/// How far from the middle a patch may lie on a surface with little room for it.
const ASIDE: f64 = 0.08;
/// The least of its slant a patch keeps on a surface too narrow for all of it.
const LEAST_LEAN: f64 = 0.5;

/// Half the width of a bar between the panes, in the square measure, before [`LARGER`].
const BAR: f64 = 0.014;
/// How much of the light still reaches the wall in a bar's shadow.
const BAR_LIGHT: f64 = 0.22;
/// How many leaves' worth of noise fit across the picture's short side.
const LEAF: f64 = 3.5;
/// How deep a leaf's shadow is in the sun and in the street light, and how much thinner the
/// bass makes it at most: too little for any place to change by a tenth of full light, since
/// the music can jump from one frame to the next.
const LEAF_DARK: f64 = 0.72;
const LEAF_DARK_NIGHT: f64 = 0.8;
const BASS_THINS: f64 = 0.06;

/// On average how often a car passes at night, in seconds at speed 1, and how long it takes.
pub(super) const CAR_EVERY: f64 = 50.0;
pub(super) const CAR_TAKES: f64 = 2.8;

/// The hour the window draws for: the time of day its dial holds (`dial` set at `set`), or the
/// hour of the show while the dial is at its start, which follows the clock. A held hour keeps
/// the day and the sunrise and sunset of the hour it is told, or of [`UNTOLD`].
pub(super) fn hour_for(
    dial: Option<Dial>,
    set: Option<f32>,
    told: Option<ShowHour>,
) -> Option<ShowHour> {
    let held = dial.map_or(0.0, |d| d.value(set));
    if held >= FOLLOW {
        Some(told.unwrap_or(UNTOLD).with_seconds(held * 3600.0))
    } else {
        told
    }
}

/// Where the light comes from at an hour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sky {
    /// Where the sun is across the sky: -1 rising on the left, 0 at its highest, 1 setting on
    /// the right.
    pub(super) across: f64,
    /// How high it is: 0 on the horizon, 1 at its highest.
    pub(super) high: f64,
    /// How much of the light on the wall is the sun's, 0 to 1; the rest is the street lamp's.
    pub(super) day: f64,
}

/// The sky at `hour`. The sun's light fades out over the half hour after sunset and comes
/// back over the half hour before sunrise, so the patch never jumps.
pub(super) fn sky(hour: ShowHour) -> Sky {
    let (across, high) = super::architectural::sun_across(hour);
    let height = if hour.daylight().is_some() {
        high
    } else {
        let h = hour.hour();
        let after = (h - hour.sun.sunset).rem_euclid(24.0);
        let before = (hour.sun.sunrise - h).rem_euclid(24.0);
        -after.min(before) / TWILIGHT
    };
    Sky {
        across,
        high,
        day: smoothstep(-0.25, 0.08, height),
    }
}

/// The colour of the sun's light in this sky: pink when it is low in the morning, orange when
/// it is low in the evening, white when it is high.
pub(super) fn sun_colour(s: Sky) -> [f64; 3] {
    let white = smoothstep(0.05, 0.7, s.high);
    let evening = smoothstep(-0.2, 0.2, s.across);
    std::array::from_fn(|i| {
        let low = DAWN[i] + (DUSK[i] - DAWN[i]) * evening;
        low + (NOON[i] - low) * white
    })
}

/// A patch of window light on the wall, in the square measure: four panes, slanted.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Patch {
    /// Its middle.
    cx: f64,
    cy: f64,
    /// How wide it is across and how long down.
    w: f64,
    l: f64,
    /// How far across its sides move for each unit down: its slant.
    shear: f64,
    /// How soft its edges are at the sill end (the top) and at the far end.
    blur0: f64,
    blur1: f64,
    /// Half the width of the bars between its panes.
    bar: f64,
}

impl Patch {
    /// The same patch [`LARGER`] times as large about its middle. Its slant is an angle and its
    /// softness comes from how far the light has travelled, so both stay as they are.
    fn larger(self) -> Self {
        Self {
            w: self.w * LARGER,
            l: self.l * LARGER,
            bar: self.bar * LARGER,
            ..self
        }
    }

    /// How much light the window lets through at `(px, py)`; `None` well outside it.
    #[inline]
    fn lit(&self, px: f64, py: f64) -> Option<f64> {
        let dy = py - self.cy;
        let r = dy / self.l + 0.5;
        let s = (px - self.cx - self.shear * dy) / self.w + 0.5;
        let down = r.clamp(0.0, 1.0);
        let b = self.blur0 + (self.blur1 - self.blur0) * down;
        let slant = self.shear.hypot(1.0);
        // How far inside its sides and its ends, square to them.
        let across = s.min(1.0 - s) * self.w / slant;
        let along = r.min(1.0 - r) * self.l;
        if across <= -b || along <= -b {
            return None;
        }
        let edge = smoothstep(-b, b, across) * smoothstep(-b, b, along);
        let bar = |d: f64| 1.0 - smoothstep(self.bar - b, self.bar + b, d);
        let bars = bar((s - 0.5).abs() * self.w / slant).max(bar((r - 0.5).abs() * self.l));
        Some(edge * (1.0 - (1.0 - BAR_LIGHT) * bars))
    }

    /// The same patch, made to lie with its soft edges at least [`MARGIN`] inside every edge
    /// of canvas `c`. Where it is too wide for that it first stands up straighter, keeping at
    /// least [`LEAST_LEAN`] of its slant, and only then is made smaller, as much across as
    /// down, so its panes keep their shape. It keeps its side of the middle, up to [`ASIDE`]
    /// from it, or a low sun's light would lie in the middle as noon's does.
    fn fitted(self, c: &Canvas) -> Self {
        let slant = self.shear.hypot(1.0);
        let room_x = (0.5 * c.ax - MARGIN - self.blur1 * slant).max(0.0);
        let room_y = (0.5 * c.ay - MARGIN - self.blur1).max(0.0);
        let wide = 2.0 * (room_x - self.cx.abs().min(ASIDE)).max(0.0);
        let run = self.shear.abs() * self.l;
        let lean = if run > 0.0 {
            ((wide - self.w) / run).clamp(LEAST_LEAN, 1.0)
        } else {
            1.0
        };
        let half_x = 0.5 * (self.w + run * lean);
        let half_y = 0.5 * self.l;
        let k = (0.5 * wide / half_x).min(room_y / half_y).clamp(0.0, 1.0);
        let (left_x, left_y) = (
            (room_x - half_x * k).max(0.0),
            (room_y - half_y * k).max(0.0),
        );
        Self {
            cx: self.cx.clamp(-left_x, left_x),
            cy: self.cy.clamp(-left_y, left_y),
            shear: self.shear * lean,
            bar: self.bar * k,
            w: self.w * k,
            l: self.l * k,
            ..self
        }
    }
}

/// The sun's patch in this sky: it leans away from the sun and lies on the far side of the
/// middle from it, long when the sun is low and short when it is high.
fn sun_patch(s: Sky, c: &Canvas) -> Patch {
    Patch {
        cx: -0.14 * s.across,
        cy: 0.04,
        w: 0.28,
        l: 0.24 + 0.2 * (1.0 - s.high),
        shear: -0.75 * s.across,
        blur0: 0.018,
        blur1: 0.04,
        bar: BAR,
    }
    .larger()
    .fitted(c)
}

/// The street lamp's patch: higher on the wall, from a lamp below and to the right, softer.
fn lamp_patch(c: &Canvas) -> Patch {
    Patch {
        cx: 0.06,
        cy: -0.06,
        w: 0.26,
        l: 0.3,
        shear: -0.3,
        blur0: 0.03,
        blur1: 0.055,
        bar: BAR,
    }
    .larger()
    .fitted(c)
}

/// When the car of the `slot`th stretch of [`CAR_EVERY`] seconds starts to pass.
pub(super) fn car_start(slot: i64) -> f64 {
    slot as f64 * CAR_EVERY + hash(slot, 41, 5) * (CAR_EVERY - CAR_TAKES)
}

/// A car passing at `t`: how far it has gone (0 to 1) and which way (1 left to right, -1 back).
pub(super) fn car(t: f64) -> Option<(f64, f64)> {
    let slot = (t / CAR_EVERY).floor() as i64;
    let gone = (t - car_start(slot)) / CAR_TAKES;
    (0.0..1.0).contains(&gone).then(|| {
        let way = if hash(slot, 43, 7) < 0.5 { 1.0 } else { -1.0 };
        (gone, way)
    })
}

/// The two patches a passing car's lamps throw through the window, and how bright they are.
fn car_patches(gone: f64, way: f64, c: &Canvas) -> ([Patch; 2], f64) {
    // Where there is room, far enough in that the first patch and its slant stay off the frame;
    // on a narrow surface still a sweep, faded out at the frame as everything is.
    let reach = (0.5 * c.ax - MARGIN - 0.38).max(0.12);
    let cx = way * reach * (2.0 * gone - 1.0);
    let lamp = |cx: f64| {
        Patch {
            cx,
            cy: -0.04,
            w: 0.2,
            l: 0.26,
            shear: -way * 1.2 * (gone - 0.5),
            blur0: 0.03,
            blur1: 0.05,
            bar: BAR,
        }
        .larger()
    };
    let swell = (std::f64::consts::PI * gone).sin();
    (
        [lamp(cx), lamp(cx - way * 0.22 * LARGER)],
        CAR_GAIN * swell * swell,
    )
}

/// Draws the window's light at `t` (seconds on the look's own clock, so its speed is how
/// windy it is) for `hour`, or for [`UNTOLD`] when nothing says. With music the leaves let a
/// little more light through on the bass.
pub(super) fn light(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    hour: Option<ShowHour>,
) -> Frame {
    let s = sky(hour.unwrap_or(UNTOLD));
    let (day, night) = (s.day, 1.0 - s.day);
    let sun = sun_patch(s, &c);
    let lamp = lamp_patch(&c);
    let sun_ink = {
        let gain = (0.7 + 0.3 * smoothstep(0.05, 0.7, s.high)) * day;
        sun_colour(s).map(|v| v * gain)
    };
    let lamp_ink = LAMP.map(|v| v * LAMP_GAIN * night);
    let passing = car(t)
        .filter(|_| night > 0.0)
        .map(|(gone, way)| car_patches(gone, way, &c));
    let bass = f64::from(pulse.bass);
    // The branches sway in the wind, further lower on the wall. Slowly: at speed 10 each place
    // still sees its leaf come and go at most twice in a second.
    let sway = 0.2 * (t * 0.2).sin() + 0.05 * (t * 0.31 + 1.0).sin();
    let lift = 0.2 * (t * 0.15 + 2.0).sin();
    let z = t * 0.02;
    let leaves = Lattice::over(
        (-0.5 * c.ax * LEAF - 2.0, 0.5 * c.ax * LEAF + 2.0),
        (-0.5 * c.ay * LEAF - 1.0, 0.5 * c.ay * LEAF + 1.0),
        z,
    );
    // How much light the leaves let through at a point: their shadows are softer lower on the
    // wall, and never quite dark. Told by the place on the wall and not in the patch, so an
    // hour dragged by hand moves the patch over the shadows and not the shadows too.
    let shade = move |px: f64, py: f64, dark: f64| {
        let down = (0.5 + 1.3 * py).clamp(0.0, 1.0);
        let (x, y) = (px * LEAF + sway * (0.5 + down), py * LEAF + lift);
        let n = leaves.noise(x, y, z) + 0.06 * (x * 2.7 + y * 1.9 + t * 0.17).sin();
        let soft = 0.05 + 0.12 * down;
        1.0 - (dark - BASS_THINS * bass) * smoothstep(0.56 - soft, 0.56 + soft, n)
    };
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let fade = smoothstep(0.5 * MARGIN, MARGIN, c.border(u, v));
        if fade <= 0.0 {
            return [0.0; 3];
        }
        let (px, py) = c.sq(u, v);
        let mut rgb = [0.0; 3];
        let mut add = |ink: [f64; 3], k: f64| {
            for (o, i) in rgb.iter_mut().zip(ink) {
                *o += i * k;
            }
        };
        if day > 0.0 {
            if let Some(lit) = sun.lit(px, py) {
                add(sun_ink, lit * shade(px, py, LEAF_DARK));
            }
        }
        if night > 0.0 {
            if let Some(lit) = lamp.lit(px, py) {
                add(lamp_ink, lit * shade(px, py, LEAF_DARK_NIGHT));
            }
        }
        if let Some((lamps, gain)) = passing {
            for p in lamps {
                if let Some(lit) = p.lit(px, py) {
                    add(HEADLAMP, lit * gain * night);
                }
            }
        }
        rgb.map(|v| v * fade)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "window_tests.rs"]
mod tests;
