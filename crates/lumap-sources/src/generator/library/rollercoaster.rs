//! Rollercoaster: a little train rides a track of warm bulbs round the edge of the surface. A
//! chain pulls it up the left side, it creeps along the top, hangs at the corner, falls down the
//! right and races along the bottom until it brakes. Arms go up at the top, and every third lap
//! the hat of the one in front comes off, floats down through the picture and is caught on the
//! way up. A pure function of the time and the music's [`AudioPulse`]; all else is true black.
//!
//! The cars ride outside the track, so they stand upright along the top. Where the train is at
//! each moment is worked out once for a shape ([`timetable`]). It is drawn in the track's own
//! measure (how far along, how far out), so it bends round the corners by itself.
//!
//! Many cars pass one place in a moment, and a rise of a tenth of full light counts towards a
//! flash. So every car is under a tenth of full light, for any tint, and so are the riders, their
//! arms and the hat altogether: neither the train going by at any speed, nor a car coupled on or
//! off by the dial, nor Start again lights a place up by that much. Only where the hat floats
//! across a car do two add up to more, once a fall. The gaps between the cars are lit too, by
//! [`GAP`], so that the train is one light going by and not a flicker.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::scratch;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::{Arc, Mutex, PoisonError};

/// How long a lap takes, in seconds at speed 1. [`GeneratorKind::cycle`] says the same.
const LAP: f64 = 12.0;
/// When in the lap the front goes over the corner, for every shape: two thirds through, so that
/// with a lap of 24 beats it falls on the first beat of a bar.
const DROP: f64 = 8.0;
/// How many cars there are unless the dial says otherwise, and the most there can be.
const USUAL: usize = 5;
const MOST: usize = 8;

/// The track is this far in from the picture's edge, and its corners are this round. Every
/// length here is in the square measure: the picture's short side is 1.
const INSET: f64 = 0.14;
const ROUND: f64 = 0.14;
/// A car's length, and how far apart the fronts of two cars are.
const CAR: f64 = 0.085;
const PITCH: f64 = 0.105;
/// How far out from the track a car begins and ends.
const FLOOR: f64 = 0.012;
const ROOF: f64 = 0.067;
/// How far out a rider's head is, and how big.
const HEAD_AT: f64 = ROOF + 0.012;
const HEAD: f64 = 0.018;
/// How far out raised arms reach.
const ARMS: f64 = ROOF + 0.052;
/// How far out a hat sits on a head.
const HAT_AT: f64 = ROOF + 0.033;
/// How big a bulb is, and about how far apart they are.
const BULB: f64 = 0.012;
const BULBS_APART: f64 = 0.075;
/// Past the train's ends by this much nothing of it is lit.
const NOSE: f64 = 0.05;
/// How many pieces of track the timetable is worked out for.
const PIECES: usize = 512;
/// Every this many laps the hat comes off once.
const HAT_LAPS: f64 = 3.0;

/// The bulbs, and how much brighter loud music makes them: by itself too little to be a flash.
const WARM: [f64; 3] = [0.7, 0.45, 0.2];
const SWELL: f64 = 0.12;
/// The gaps between the cars: no car is darker than this in any part.
const GAP: [f64; 3] = [0.35, 0.1, 0.15];
/// The cars, over and over from the front. Each is under a tenth of full light: see the top of
/// this file before changing a colour.
const CARS: [[f64; 3]; 4] = [
    [0.6, 0.2, 0.3],
    [0.35, 0.3, 0.6],
    [0.53, 0.15, 0.68],
    [0.35, 0.2, 0.85],
];
/// The riders and the hat: the brightest of both together is under a tenth of full light.
const RIDER: [f64; 3] = [0.46, 0.24, 0.2];
const HAT: [f64; 3] = [0.2, 0.24, 0.62];

/// The track: a rectangle with round corners. A place on it is how far along it is, from the
/// bottom of the left side up, over the top, down the right and back along the bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rail {
    /// Half the straight part of the top and of a side.
    a: f64,
    b: f64,
}

/// How long the track is round one corner.
const TURN: f64 = ROUND * FRAC_PI_2;

impl Rail {
    fn on(c: &Canvas) -> Self {
        Self {
            a: 0.5 * c.ax - INSET - ROUND,
            b: 0.5 * c.ay - INSET - ROUND,
        }
    }

    /// Where the straight part of the top, the right side and the bottom begin, and how long
    /// the whole track is. The left side begins at 0.
    fn top(self) -> f64 {
        2.0 * self.b + TURN
    }
    fn right(self) -> f64 {
        self.top() + 2.0 * self.a + TURN
    }
    fn bottom(self) -> f64 {
        self.right() + 2.0 * self.b + TURN
    }
    fn lap(self) -> f64 {
        self.bottom() + 2.0 * self.a + TURN
    }

    /// Where the front is as it goes over: half way round the top right corner.
    fn drop(self) -> f64 {
        self.right() - 0.5 * TURN
    }

    /// The point `out` from the track at `along`, from the picture's middle, and which way out
    /// is there.
    fn at(self, along: f64, out: f64) -> ((f64, f64), (f64, f64)) {
        let along = along.rem_euclid(self.lap());
        let (a, b, r) = (self.a, self.b, ROUND + out);
        let turned = |from: f64| ((along - from + TURN) / ROUND).sin_cos();
        let round = |x: f64, y: f64, way: (f64, f64)| ((x + r * way.0, y + r * way.1), way);
        if along < 2.0 * b {
            round(-a, b - along, (-1.0, 0.0))
        } else if along < self.top() {
            let (sin, cos) = turned(self.top());
            round(-a, -b, (-cos, -sin))
        } else if along < self.right() - TURN {
            round(along - self.top() - a, -b, (0.0, -1.0))
        } else if along < self.right() {
            let (sin, cos) = turned(self.right());
            round(a, -b, (sin, -cos))
        } else if along < self.bottom() - TURN {
            round(a, along - self.right() - b, (1.0, 0.0))
        } else if along < self.bottom() {
            let (sin, cos) = turned(self.bottom());
            round(a, b, (cos, sin))
        } else if along < self.lap() - TURN {
            round(a - (along - self.bottom()), b, (0.0, 1.0))
        } else {
            let (sin, cos) = turned(self.lap());
            round(-a, b, (-sin, cos))
        }
    }

    /// How far along the track the point is, and how far out from it; `None` for a point well
    /// inside, which is near no part of it.
    fn near(self, x: f64, y: f64) -> Option<(f64, f64)> {
        let (a, b) = (self.a, self.b);
        let (dx, dy) = (x - x.clamp(-a, a), y - y.clamp(-b, b));
        let along = if dx < 0.0 && dy < 0.0 {
            self.top() - TURN + ROUND * (-dy).atan2(-dx)
        } else if dx > 0.0 && dy < 0.0 {
            self.right() - TURN + ROUND * dx.atan2(-dy)
        } else if dx > 0.0 && dy > 0.0 {
            self.bottom() - TURN + ROUND * dy.atan2(dx)
        } else if dx < 0.0 && dy > 0.0 {
            self.lap() - TURN + ROUND * (-dx).atan2(dy)
        } else if dx < 0.0 {
            b - y
        } else if dy < 0.0 {
            self.top() + x + a
        } else if dx > 0.0 {
            self.right() + y + b
        } else if dy > 0.0 {
            self.bottom() + a - x
        } else {
            return None;
        };
        Some((along, dx.hypot(dy) - ROUND))
    }

    /// How far up the arms of a rider at `along` are, 0 to 1: up along the second half of the
    /// top, all the way down the drop, and down again before the bottom.
    fn arms(self, along: f64) -> f64 {
        let along = along.rem_euclid(self.lap());
        let (top, right, bottom) = (self.top(), self.right(), self.bottom());
        let raised = smoothstep(top + 0.35 * (right - top), right - TURN, along);
        raised * (1.0 - smoothstep(right + 0.7 * (bottom - right), bottom, along))
    }
}

/// When the front of the train is at the end of each of [`PIECES`] equal pieces of the track, in
/// seconds of the lap, 0 first. It never stops, so the times only grow.
///
/// Down the drop its speed is that of a fall from how high the train is: not its front alone but
/// the usual five cars together, so it tips over slowly and then runs. How many cars there really
/// are changes nothing here, so the dial moves no car. Up to the drop the chain pulls it, slower
/// along the top and slowest at the corner. Each part is fitted to its own share of the lap.
fn timetable(rail: Rail) -> Vec<f64> {
    let piece = rail.lap() / PIECES as f64;
    let middles: Vec<f64> = (0..PIECES).map(|i| (i as f64 + 0.5) * piece).collect();
    let over = middles.partition_point(|s| *s < rail.drop());
    let (up, down) = middles.split_at(over);

    let highest = rail.b + ROUND;
    let height = |front: f64| {
        let long = USUAL as f64 * PITCH;
        let sum: f64 = (0..=8)
            .map(|k| -rail.at(front - long * f64::from(k) / 8.0, 0.0).0 .1)
            .sum();
        sum / 9.0
    };
    let falling: Vec<f64> = down
        .iter()
        .map(|&s| {
            let fallen = ((highest - height(s)) / (2.0 * highest)).max(0.0);
            let bottom = rail.lap() - rail.bottom();
            let brake = smoothstep(rail.bottom() + 0.35 * bottom, rail.lap(), s);
            (0.002 + fallen).sqrt() * (1.0 - 0.65 * brake)
        })
        .collect();
    let took: f64 = falling.iter().map(|v| piece / v).sum();
    let fit = took / (LAP - DROP);

    // The chain hands the train to the fall at the speed the fall begins with.
    let slowest = fit * falling.first().copied().unwrap_or(1.0);
    let hang = (0.5 * (rail.drop() - rail.top())).min(0.35);
    let pull: Vec<f64> = up
        .iter()
        .map(|&s| {
            let creep = 1.0 - 0.45 * smoothstep(rail.top() - TURN, rail.top() + 0.1, s);
            creep * (1.0 - smoothstep(rail.drop() - hang, rail.drop(), s))
        })
        .collect();
    let climb = |chain: f64| -> f64 { pull.iter().map(|p| piece / (slowest + chain * p)).sum() };
    let (mut slow, mut fast) = (0.0, 100.0);
    for _ in 0..50 {
        let middle = 0.5 * (slow + fast);
        if climb(middle) > DROP {
            slow = middle;
        } else {
            fast = middle;
        }
    }

    let speeds = pull
        .iter()
        .map(|p| slowest + fast * p)
        .chain(falling.iter().map(|v| fit * v));
    let mut now = 0.0;
    let mut when = Vec::with_capacity(PIECES + 1);
    when.push(now);
    for speed in speeds {
        now += piece / speed;
        when.push(now);
    }
    when
}

/// A pixel near the track: where it is in the picture, how far along the track and how far out
/// from it, and how much of a bulb or of the rail is on it.
struct Spot {
    at: u32,
    along: f32,
    out: f32,
    lamp: f32,
}

/// All that stays the same for a picture of one size.
struct Track {
    size: (u32, u32),
    rail: Rail,
    when: Vec<f64>,
    spots: Vec<Spot>,
}

impl Track {
    fn new(c: &Canvas) -> Self {
        let rail = Rail::on(c);
        // A whole number of bulbs goes round.
        let apart = rail.lap() / (rail.lap() / BULBS_APART).round();
        let mut spots = Vec::new();
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let (sx, sy) = c.sq(u, v);
                let Some((along, out)) = rail.near(sx, sy) else {
                    continue;
                };
                if out < -2.0 * BULB - c.px || out > ARMS + c.px {
                    continue;
                }
                let past = ((along / apart + 0.5).rem_euclid(1.0) - 0.5) * apart;
                let bulb = cover(BULB - past.hypot(out), c.px);
                let line = 0.25 * cover(0.004 - out.abs(), c.px.max(0.004));
                spots.push(Spot {
                    at: y * c.w + x,
                    along: along as f32,
                    out: out as f32,
                    lamp: bulb.max(line) as f32,
                });
            }
        }
        Self {
            size: (c.w, c.h),
            rail,
            when: timetable(rail),
            spots,
        }
    }

    /// How far along the track the front of the train is at time `t`.
    fn front(&self, t: f64) -> f64 {
        let t = t.rem_euclid(LAP);
        let next = self.when.partition_point(|w| *w <= t).clamp(1, PIECES);
        let (from, to) = (self.when[next - 1], self.when[next]);
        let part = ((t - from) / (to - from)).clamp(0.0, 1.0);
        ((next - 1) as f64 + part) / PIECES as f64 * self.rail.lap()
    }

    /// When in the lap the front of the train is at `along`.
    fn time_at(&self, along: f64) -> f64 {
        let pieces = (along / self.rail.lap() * PIECES as f64).clamp(0.0, PIECES as f64);
        let before = (pieces.floor() as usize).min(PIECES - 1);
        let (from, to) = (self.when[before], self.when[before + 1]);
        from + (to - from) * (pieces - before as f64)
    }

    /// When the hat comes off and when it is caught, in seconds of its round of three laps: off
    /// as the front reaches the corner, and caught a quarter of the way up the next climb.
    fn hat_flies(&self) -> (f64, f64) {
        (
            self.time_at(self.rail.right() - TURN - 0.02),
            LAP + self.time_at(0.5 * self.rail.b + 0.5 * CAR),
        )
    }

    /// Where the hat is at time `t`, from the picture's middle, and how far it is turned.
    fn hat(&self, t: f64) -> ((f64, f64), f64) {
        let worn = |t: f64| {
            let (at, way) = self.rail.at(self.front(t) - 0.5 * CAR, HAT_AT);
            (at, way.0.atan2(-way.1))
        };
        let t = t.rem_euclid(HAT_LAPS * LAP);
        let (off, caught) = self.hat_flies();
        if t <= off || t >= caught {
            return worn(t);
        }
        let gone = (t - off) / (caught - off);
        let (((x0, y0), turn0), ((x1, y1), turn1)) = (worn(off), worn(caught));
        let way = smoothstep(0.0, 1.0, gone);
        // It sways as it falls, not at all where it leaves a head and where it lands on it.
        let free = (PI * gone).sin();
        let sway = 5.0 * PI * gone;
        (
            (
                x0 + (x1 - x0) * way + 0.06 * free * sway.sin(),
                y0 + (y1 - y0) * way,
            ),
            turn0 + (turn1 - turn0) * way + 0.5 * free * (sway + 1.0).sin(),
        )
    }
}

/// How many sizes are kept worked out: a look may be on the wall, in a preview and on a tile at
/// the same time.
const KEPT: usize = 4;

/// The track for canvas `c`, worked out only when none of the last few was for its size.
fn track_for(c: &Canvas) -> Arc<Track> {
    static TRACKS: Mutex<Vec<Arc<Track>>> = Mutex::new(Vec::new());
    let mut kept = TRACKS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(track) = kept.iter().find(|k| k.size == (c.w, c.h)) {
        return Arc::clone(track);
    }
    let track = Arc::new(Track::new(c));
    if kept.len() >= KEPT {
        kept.remove(0);
    }
    kept.push(Arc::clone(&track));
    track
}

/// Lights `dot` with `ink` as far as it is brighter: nothing drawn here adds up.
#[inline]
fn light(dot: &mut [f64; 3], ink: [f64; 3], by: f64) {
    for (part, ink) in dot.iter_mut().zip(ink) {
        *part = part.max(ink * by);
    }
}

/// Lights `dot` with the part of the train that is `behind` its front and `out` from the track.
/// `long` is how long the train is and `arms` how far up each car's rider holds them.
fn train(dot: &mut [f64; 3], (behind, out): (f64, f64), long: f64, arms: &[f64], px: f64) {
    let body = cover((out - FLOOR).min(ROOF - out), px);
    light(dot, GAP, body * cover(behind.min(long - behind), px));
    let car = ((behind / PITCH).max(0.0) as usize).min(arms.len() - 1);
    let from_front = behind - car as f64 * PITCH;
    let inside = from_front.min(CAR - from_front);
    light(dot, CARS[car % CARS.len()], body * cover(inside, px));
    // The rider sits behind the car's side: nothing of them is lit where the car is.
    let clear = cover(out - ROOF, px);
    if clear <= 0.0 {
        return;
    }
    let across = from_front - 0.5 * CAR;
    let head = cover(HEAD - across.hypot(out - HEAD_AT), px);
    let up = arms[car];
    let hand = ARMS - 0.036 * (1.0 - up);
    let from_arm = off_line(across.abs(), out, (0.02, ROOF), (0.02, hand));
    let arm = cover(0.006 - from_arm, px) * smoothstep(0.0, 0.3, up);
    light(dot, RIDER, head.max(arm) * clear);
}

/// Draws the hat into `dots`: a brim and a crown, `at` from the picture's middle, turned by
/// `turn`.
fn hat(dots: &mut [[f64; 3]], c: &Canvas, at: (f64, f64), turn: f64) {
    let (sin, cos) = turn.sin_cos();
    let middle = (at.0 / c.ax + 0.5, at.1 / c.ay + 0.5);
    let reach = 0.036 + c.px;
    c.around(middle, (reach, reach), |i, dx, dy| {
        let (across, down) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let brim = cover((0.032 - across.abs()).min(0.007 - down.abs()), c.px);
        let crown = cover((0.018 - across.abs()).min((-down).min(down + 0.026)), c.px);
        light(&mut dots[i], HAT, brim.max(crown));
    });
}

/// Draws the look at time `t` with its dial, the number of cars, at `dial`. With music the bulbs
/// glow a little more with the bass; a beat alone changes nothing.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let count = GeneratorKind::Rollercoaster
        .dial()
        .map_or(USUAL, |d| d.value(dial) as usize)
        .clamp(1, MOST);
    let track = track_for(&c);
    let (front, lap) = (track.front(t), track.rail.lap());
    let long = count as f64 * PITCH - (PITCH - CAR);
    let arms: Vec<f64> = (0..count)
        .map(|k| track.rail.arms(front - k as f64 * PITCH - 0.5 * CAR))
        .collect();
    let glow = 1.0 + SWELL * f64::from(pulse.bass);

    let mut dots = c.dots();
    let (at, turn) = track.hat(t);
    hat(&mut dots, &c, at, turn);
    for spot in &track.spots {
        let dot = &mut dots[spot.at as usize];
        let lamp = f64::from(spot.lamp);
        // The hat floats down behind the bulbs: the two together would be nearly white.
        *dot = dot.map(|part| part * (1.0 - lamp));
        light(dot, WARM, glow * lamp);
        let mut behind = (front - f64::from(spot.along)).rem_euclid(lap);
        if behind > lap - NOSE {
            behind -= lap;
        }
        if behind < long + NOSE {
            train(dot, (behind, f64::from(spot.out)), long, &arms, c.px);
        }
    }

    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| dots[y as usize * wide + x as usize])
    };
    scratch::give_dots(dots);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "rollercoaster_tests.rs"]
mod tests;
