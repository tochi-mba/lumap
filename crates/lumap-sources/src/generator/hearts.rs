//! The Anniversary look: hearts rising in lanes up a dark wall, beating together.
//!
//! What keeps it calm for the people in its light, at any speed and with any music:
//!
//! - Every lane has its own hearts and never lets one into the next, and the hearts in a lane
//!   are so far apart that a third cannot reach a point within a second of the first, even at
//!   ten times the speed. That holds for one lane only: an eighth of a 4:1 picture's width takes
//!   in two or three lanes, and has been counted brightening four times in a second.
//! - A place a heart passes over lights once and goes dark once. The beat only stretches the
//!   heart upwards, slower than the heart rises, so its edge never goes back on itself.
//! - The music can take three tenths of the tint away on any frame. The hearts and
//!   their glints are drawn on a curve ([`eased`]) that turns that into less than a tenth of
//!   full light by itself. With an edge or a glint arriving in the same moment it can be more.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::hash;
use crate::Frame;
use std::f64::consts::TAU;

/// A heart in its own measure, about its two lobes: half circles of radius `LOBE`, their middles
/// `APART` either side of the axis, and a point `POINT` below them.
const APART: f64 = 0.5;
const LOBE: f64 = 0.55;
const POINT: f64 = 1.35;
/// Half the width of a heart in that measure.
const HALF_WIDTH: f64 = APART + LOBE;
/// How far above its lobes' middles a heart's own middle is (it is below them).
const MIDDLE: f64 = (LOBE - POINT) / 2.0;

/// Half the width of the smallest heart on the wall, and how much wider the largest is. Like
/// every length below, a share of the picture's short side: a quarter of a door's width is a
/// heart that reads from across a room.
const SMALLEST: f64 = 0.105;
const SIZES: f64 = 0.02;
/// The dark kept beside the outermost lanes.
const MARGIN: f64 = 0.04;
/// The least a lane is wide: the widest heart, swaying, stays inside it.
const LANE: f64 = 0.3;
/// How far a heart sways to each side.
const SWAY: f64 = 0.02;
/// How far apart the hearts in a lane are.
const SPACING: f64 = 0.54;
/// How far the slowest lane rises in a second, and how much further the fastest does.
const SLOWEST: f64 = 0.073;
const SPEEDS: f64 = 0.009;
/// Beats a second, and how much taller a heart is on one.
const BEATS: f64 = 1.1;
const SWELL: f64 = 0.12;

/// Up to this much of full light a tint is drawn as it is.
const KNEE: f64 = 0.11;
/// How many times a tint's own light its glint is drawn from, and how much of its green and
/// blue light a glint keeps: a warm spark, never white.
const GLINT: f64 = 3.5;
const WARM: f64 = 0.35;

/// How much light a colour's part gives, and the part that gives that much light.
fn light(part: f64) -> f64 {
    if part <= 0.040_45 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}
fn part(light: f64) -> f64 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// How much light a colour gives, from the light of its parts.
fn whole(lit: [f64; 3]) -> f64 {
    0.2126 * lit[0] + 0.7152 * lit[1] + 0.0722 * lit[2]
}

/// How much light is drawn for a tint that gives `all`: its own up to [`KNEE`], and above that
/// the same step more each time it doubles. The music dims a tint to no less than 0.448 of its
/// light, and that is a step of at most 0.089 of full light: no flash, whatever the tint and
/// however often.
fn eased(all: f64) -> f64 {
    if all <= KNEE {
        all
    } else {
        KNEE * (1.0 + (all / KNEE).ln())
    }
}

/// The colour the hearts are filled with: the tint, its hue kept, its light [`eased`]. Full
/// white comes out at 0.35 of full light.
fn ink(tint: [f64; 3]) -> [f64; 3] {
    let lit = tint.map(light);
    let all = whole(lit);
    if all <= KNEE {
        return tint;
    }
    let keep = eased(all) / all;
    lit.map(|l| part(l * keep))
}

/// The colour of the glint on a heart: the tint again, warmer and brighter, no part of it under
/// the fill's. It is [`eased`] as the fill is, so the music does not make it flicker either.
fn glint(tint: [f64; 3], fill: [f64; 3]) -> [f64; 3] {
    let lit = tint.map(light);
    let warm = [lit[0], lit[1] * WARM, lit[2] * WARM];
    let own = whole(warm);
    let strong = if own > 0.0 {
        eased(GLINT * whole(lit)) / own
    } else {
        0.0
    };
    std::array::from_fn(|i| part((warm[i] * strong).min(1.0)).max(fill[i]))
}

/// The straight side of a heart, from its point to where it meets the right lobe.
#[derive(Clone, Copy)]
struct Side {
    sin: f64,
    cos: f64,
}

impl Side {
    fn new() -> Self {
        // The way out of the side, (cos, -sin), is where the lobe's middle is LOBE inside it.
        let turn = (-LOBE / APART.hypot(POINT)).acos() - POINT.atan2(APART);
        Self {
            sin: turn.sin(),
            cos: turn.cos(),
        }
    }

    /// How far the point is inside the heart's outline, in the heart's measure with `y` up:
    /// negative outside.
    fn inside(self, x: f64, y: f64) -> f64 {
        let x = x.abs();
        let below_the_lobe = self.sin * (x - APART) + self.cos * y < 0.0;
        if y <= 0.0 && below_the_lobe {
            self.sin * (y + POINT) - self.cos * x
        } else {
            LOBE - (x - APART).hypot(y)
        }
    }
}

/// One heart: its middle in the square measure (`y` down), and the size of its own measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Heart {
    x: f64,
    y: f64,
    scale: f64,
}

/// Every heart that can be seen at one moment.
struct Field {
    lanes: usize,
    pitch: f64,
    /// The left side of the first lane.
    left: f64,
    /// Where each lane's hearts are counted from, down the wall, and the number of the first
    /// one kept.
    from: Vec<(f64, i64)>,
    /// The hearts, lane by lane, `each` to a lane.
    hearts: Vec<Heart>,
    each: usize,
    /// How much taller than wide the beat makes them.
    tall: f64,
}

impl Field {
    fn new(t: f64, c: &Canvas) -> Self {
        let wide = c.ax - 2.0 * MARGIN;
        let lanes = ((wide / LANE) as usize).max(1);
        let pitch = wide / lanes as f64;
        let left = MARGIN - c.ax / 2.0;
        let each = (c.ay / SPACING) as usize + 2;
        let mut from = Vec::with_capacity(lanes);
        let mut hearts = Vec::with_capacity(lanes * each);
        for lane in 0..lanes {
            let k = lane as i64;
            let speed = SLOWEST + SPEEDS * hash(k, 41, 1);
            // Neighbouring lanes are half a space apart, give or take.
            let ahead = (0.5 * lane as f64 + 0.3 * hash(k, 43, 2)) * SPACING;
            let origin = c.ay / 2.0 - (t * speed + ahead);
            let first = ((-c.ay / 2.0 - origin) / SPACING).round() as i64;
            from.push((origin, first));
            for nth in (first..).take(each) {
                let size = SMALLEST + SIZES * hash(nth, k, 3);
                let room = (pitch / 2.0 - size - SWAY).max(0.0);
                let sway = SWAY * (t * 0.7 + TAU * hash(nth, k, 5)).sin();
                hearts.push(Heart {
                    x: left
                        + (lane as f64 + 0.5) * pitch
                        + room * (2.0 * hash(nth, k, 4) - 1.0)
                        + sway,
                    y: origin + nth as f64 * SPACING,
                    scale: size / HALF_WIDTH,
                });
            }
        }
        let beat = (TAU * BEATS * t).cos().mul_add(0.5, 0.5).powi(2);
        Self {
            lanes,
            pitch,
            left,
            from,
            hearts,
            each,
            tall: 1.0 + SWELL * beat,
        }
    }

    /// The only heart that can reach the point: the nearest one in its lane.
    fn near(&self, x: f64, y: f64) -> Option<Heart> {
        let across = (x - self.left) / self.pitch;
        if across < 0.0 {
            return None;
        }
        let lane = across as usize;
        if lane >= self.lanes {
            return None;
        }
        let (origin, first) = self.from[lane];
        let nth = ((y - origin) / SPACING).round() as i64 - first;
        let nth = usize::try_from(nth).ok().filter(|n| *n < self.each)?;
        Some(self.hearts[lane * self.each + nth])
    }
}

/// Draws the hearts at time `t`, tinted with `color`. Between them the wall is black.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let tint = [color[0], color[1], color[2]].map(|p| f64::from(p.clamp(0.0, 1.0)));
    let fill = ink(tint);
    let spark = glint(tint, fill);
    let field = Field::new(t, &c);
    let side = Side::new();
    let soft = c.px.max(0.008);
    c.paint([1.0, 1.0, 1.0, color[3]], move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let Some(heart) = field.near(px, py) else {
            return [0.0; 3];
        };
        let hx = (px - heart.x) / heart.scale;
        let hy = MIDDLE - (py - heart.y) / (heart.scale * field.tall);
        // It comes in under the wall and leaves above it out of a soft dark edge.
        let shown = cover(side.inside(hx, hy) * heart.scale, soft) * c.vignette(u, v);
        if shown <= 0.0 {
            return [0.0; 3];
        }
        // Fullest in the lobes and a little deeper towards the point, never the other way: a
        // place it passes brightens once.
        let body = shown * (1.0 - 0.15 * smoothstep(-0.2, -POINT, hy));
        let shine = smoothstep(0.13, 0.05, (hx + 0.62).hypot(hy - 0.2));
        std::array::from_fn(|i| body * fill[i] + shine * (shown * spark[i] - body * fill[i]))
    })
}

#[cfg(test)]
#[path = "hearts_tests.rs"]
mod tests;
