//! *Midnight over the shelf*: rockets go up from the bottom of the surface and burst on the
//! wall, and each one lights the wall round it. One comes every few seconds (the dial). On the
//! hour as many go up as the clock strikes, from eleven they come faster every ten minutes, and
//! at midnight there are two minutes of them.
//!
//! Everything is worked out from the look's clock and the hour of the show, nothing is kept
//! between frames. The rockets of the strike and of the finale go by the hour's own seconds, so
//! there are always exactly as many as the clock strikes, and no speed brings the finale's
//! closer. All others go by the look's clock; the hour only says how far apart they are. That
//! distance changes while no rocket of theirs is lit, so no rocket ever jumps. Told no hour,
//! they come steadily.
//!
//! Safe to be in a room with, by how it is drawn: a wash of light rises over [`WASH_RISE`],
//! never gives more than a quarter of full light however many overlap, and no two bursts start
//! within a second of each other. Those of the hour are a second or more apart by the clock,
//! the others two seconds of the look's clock, which is held to one and a half times its usual
//! speed (`flashing.rs` in `lumap-core`), and where the pace changes they are dark for a second
//! ([`DARK`]). That is for a clock that runs: an hour held by hand cuts to another moment each
//! time it is changed, and changing it many times a second would flash.
//!
//! No song moves the look's clock: it has no [`GeneratorKind::cycle`], because a look held on a
//! beat is cut to another moment when a song starts or jumps, and each cut would be one more
//! burst. When the dial moves it starts again ([`GeneratorKind::dial_sets_its_length`]), and it
//! starts dim ([`FIRST_LIGHT`]).

use super::super::canvas::{smoothstep, Canvas};
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

/// How long a rocket climbs before it bursts, and how long its burst is lit, in seconds.
const CLIMB: f64 = 1.6;
const LIFE: f64 = 3.2;
/// How old the first burst is when the look's clock is at nought, so that it does not open on
/// an empty wall.
const HEAD_START: f64 = 0.5;
/// How much of its light the look has when its clock is at nought, and how long it takes to
/// have all of it: started again many times a second, as while its dial is dragged, it stays
/// dim and still.
const FIRST_LIGHT: f64 = 0.1;
const WARM_UP: f64 = 2.0;

/// How many sparks a burst has.
const SPARKS: i64 = 80;
/// How far a wash and a burst stay from the edges of the picture, in the square measure.
const ROOM: f64 = 0.34;
/// The most light a wash gives, how long it takes to come up, and when it goes down again.
const WASH: f64 = 0.25;
const WASH_RISE: f64 = 0.5;
const WASH_FADES: (f64, f64) = (0.6, 2.6);
/// The most light any pixel gives: a spark is never pure white.
const BRIGHTEST: f64 = 0.9;

const DAY: f64 = 86_400.0;
const HOUR: f64 = 3600.0;
/// Seconds after the hour that the first rocket of the strike goes up. The rockets before it
/// fade away meanwhile, so a clock held still exactly on the hour still has those.
const LEAD: f64 = 3.0;
/// How long the steady rockets take to fade out before their pace changes, and in after.
const EASE: f64 = 3.0;
/// How long they are all dark on either side of a change of pace: two bursts of different
/// paces, however faint, start a second or more apart too.
const DARK: f64 = 0.5;
/// Seconds between the rockets of the strike.
const STRIKE_EVERY: f64 = 1.5;
/// From eleven: how far apart the rockets are in each ten minutes, as a share of the dial's
/// seconds, and the closest that brings them.
const HURRY: [f64; 6] = [0.8, 0.65, 0.5, 0.4, 0.3, 0.2];
const HURRY_CLOSEST: f64 = 2.0;
/// How long the finale lasts from the first stroke of midnight, and how far apart its rockets
/// are, in seconds of the clock.
const FINALE: f64 = 120.0;
const FINALE_EVERY: f64 = 1.0;

/// The colours of the bursts.
const COLOURS: [[f64; 3]; 6] = [
    [1.0, 0.7, 0.26],
    [1.0, 0.26, 0.22],
    [0.32, 1.0, 0.42],
    [0.34, 0.56, 1.0],
    [0.8, 0.4, 1.0],
    [1.0, 0.45, 0.7],
];
/// The colour of a rocket as it climbs.
const TAIL: [f64; 3] = [1.0, 0.78, 0.46];

/// The train of the finale's rockets.
const FINALE_TRAIN: i64 = -1;

/// What a burst opens into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Sparks every way at once.
    Ball,
    /// Long trails that droop.
    Willow,
    /// One hoop, tilted.
    Ring,
    /// A ball whose sparks twinkle as they die.
    Crackle,
    /// The outline of a heart.
    Heart,
}

const SHAPES: [Shape; 5] = [
    Shape::Ball,
    Shape::Willow,
    Shape::Ring,
    Shape::Crackle,
    Shape::Heart,
];

/// One rocket that is in the air or burst.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rocket {
    /// Seconds since it burst: under nought while it climbs.
    age: f64,
    /// How much of its light it has, 0 to 1.
    light: f64,
    /// Which rockets it is one of (0 the steady ones, [`FINALE_TRAIN`], else the strike of an
    /// hour) and which of them it is: its place, shape and colour come from these.
    train: i64,
    nth: i64,
}

impl Rocket {
    /// A number of this rocket's own from 0 to 1, another for each `salt`.
    fn roll(&self, salt: i64) -> f64 {
        hash(self.nth, salt, self.train)
    }

    /// Where it bursts, `0..1` across and down: in the upper half, far enough in that its wash
    /// is out before the edge.
    fn burst_at(&self, c: &Canvas) -> (f64, f64) {
        let (side, top) = ((ROOM / c.ax).min(0.5), (ROOM / c.ay).min(0.5));
        (
            side + (1.0 - 2.0 * side) * self.roll(11),
            top + 0.8 * (0.5 - top) * self.roll(13),
        )
    }

    fn shape(&self) -> Shape {
        SHAPES[((self.roll(17) * 5.0) as usize).min(4)]
    }

    fn colour(&self) -> [f64; 3] {
        COLOURS[((self.roll(19) * 6.0) as usize).min(5)]
    }

    /// Where it is on its way up `age` seconds before (under nought) its burst at `to`: from
    /// the bottom edge, slowing, on a wobble that is gone when it gets there.
    fn climbing(&self, age: f64, to: (f64, f64), c: &Canvas) -> (f64, f64) {
        let q = (1.0 + age / CLIMB).clamp(0.0, 1.0);
        let left = 1.0 - q;
        let lean = 0.12 * (self.roll(23) - 0.5) + 0.012 * (q * 15.0).sin();
        (
            to.0 + lean * left / c.ax,
            1.0 - (1.0 - to.1) * (1.0 - left * left),
        )
    }

    /// Which way spark `i` of its burst goes, and how far as a share of the burst's size.
    fn aim(&self, shape: Shape, i: i64) -> (f64, f64) {
        let own = |salt: i64| hash(i, salt, self.nth * 31 + self.train);
        let round = TAU * i as f64 / SPARKS as f64;
        match shape {
            Shape::Ball | Shape::Willow | Shape::Crackle => {
                // Even over a ball seen from the front.
                let z = 2.0 * own(29) - 1.0;
                let flat = (1.0 - z * z).sqrt();
                let (s, co) = (TAU * own(31)).sin_cos();
                (flat * co, flat * s)
            }
            Shape::Ring => {
                let tilt = TAU * self.roll(37);
                let (s, co) = round.sin_cos();
                let (ts, tc) = tilt.sin_cos();
                let narrow = 0.45 * s;
                (co * tc - narrow * ts, co * ts + narrow * tc)
            }
            Shape::Heart => {
                let y = 13.0 * round.cos()
                    - 5.0 * (2.0 * round).cos()
                    - 2.0 * (3.0 * round).cos()
                    - (4.0 * round).cos();
                (16.0 * round.sin().powi(3) / 17.0, -y / 17.0)
            }
        }
    }
}

/// How the steady rockets come at an hour: how far apart, and how much of their light they
/// have.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pace {
    every: f64,
    light: f64,
    /// In the finale, the seconds since midnight struck: what its rockets go by instead of the
    /// look's clock.
    finale: Option<f64>,
}

/// The hour that has struck and the seconds since, [`LEAD`] late.
fn since_the_hour(seconds: f64) -> (i64, f64) {
    let s = (seconds - LEAD).rem_euclid(DAY);
    let hour = (s / HOUR).floor();
    (hour as i64, s - hour * HOUR)
}

/// How many times the clock strikes at an hour of the day.
fn strokes(hour: i64) -> i64 {
    (hour + 11).rem_euclid(12) + 1
}

/// How the steady rockets come at `seconds` since midnight, `every` seconds apart by the dial.
/// Their light is out during the strike and wherever the distance between them changes.
fn pace(seconds: f64, every: f64) -> Pace {
    let (hour, since) = since_the_hour(seconds);
    // The last rocket of the strike has burst.
    let struck = strokes(hour) as f64 * STRIKE_EVERY + 1.5;
    if since < struck {
        return Pace {
            every,
            light: 0.0,
            finale: None,
        };
    }
    let finale = (hour == 0 && since < FINALE).then_some(since);
    let (from, to, every) = if hour == 23 {
        let tenth = ((since / 600.0) as usize).min(HURRY.len() - 1);
        let from = tenth as f64 * 600.0;
        let hurried = (every * HURRY[tenth] * 2.0).round() / 2.0;
        (from.max(struck), from + 600.0, hurried.max(HURRY_CLOSEST))
    } else if finale.is_some() {
        (struck, FINALE, FINALE_EVERY)
    } else {
        (if hour == 0 { FINALE } else { struck }, HOUR, every)
    };
    Pace {
        every,
        light: smoothstep(from + DARK, from + EASE, since)
            * (1.0 - smoothstep(to - EASE, to - DARK, since)),
        finale,
    }
}

/// Every rocket in the air or burst at `t` on the look's clock, with the steady ones `every`
/// seconds apart, at `seconds` since midnight (`None`: nothing has said).
fn in_the_air(t: f64, every: f64, seconds: Option<f64>) -> Vec<Rocket> {
    let mut up = Vec::new();
    let steady = seconds.map_or(
        Pace {
            every,
            light: 1.0,
            finale: None,
        },
        |s| pace(s, every),
    );
    if steady.light > 0.0 {
        let warm = FIRST_LIGHT + (1.0 - FIRST_LIGHT) * smoothstep(0.0, WARM_UP, t.abs());
        let (now, train, light) = match steady.finale {
            Some(since) => (since, FINALE_TRAIN, steady.light),
            None => (t + HEAD_START, 0, steady.light * warm),
        };
        let first = ((now - LIFE) / steady.every).ceil() as i64;
        let last = ((now + CLIMB) / steady.every).floor() as i64;
        up.extend((first..=last).map(|nth| Rocket {
            age: now - nth as f64 * steady.every,
            light,
            train,
            nth,
        }));
    }
    if let Some((hour, since)) = seconds.map(since_the_hour) {
        up.extend(
            (0..strokes(hour))
                .map(|nth| Rocket {
                    age: since - CLIMB - nth as f64 * STRIKE_EVERY,
                    light: 1.0,
                    train: hour + 1,
                    nth,
                })
                .filter(|r| (-CLIMB..LIFE).contains(&r.age)),
        );
    }
    up
}

/// How much light a burst throws on the wall `age` seconds after it: up softly, then away.
fn wash(age: f64) -> f64 {
    WASH * smoothstep(0.0, WASH_RISE, age) * (1.0 - smoothstep(WASH_FADES.0, WASH_FADES.1, age))
}

/// The light one burst throws on the wall round it.
struct Wash {
    /// The middle of the burst and how far its light goes, in the square measure.
    at: (f64, f64),
    reach: f64,
    rgb: [f64; 3],
}

/// Adds a small round light of colour `rgb` to `dots`, `gain` bright in its middle.
fn dot(c: &Canvas, dots: &mut [[f64; 3]], at: (f64, f64), r: f64, rgb: [f64; 3], gain: f64) {
    if gain <= 0.0 {
        return;
    }
    c.around(at, (3.0 * r, 3.0 * r), |i, dx, dy| {
        let d2 = (dx * dx + dy * dy) / (r * r);
        if d2 < 9.0 {
            let lit = gain * (-d2).exp();
            for (d, part) in dots[i].iter_mut().zip(rgb) {
                *d += lit * part;
            }
        }
    });
}

/// Draws a rocket on its way up: its head and a short tail under it.
fn draw_climb(r: &Rocket, c: &Canvas, dots: &mut [[f64; 3]], size: f64) {
    let to = r.burst_at(c);
    let q = 1.0 + r.age / CLIMB;
    let lit = r.light * smoothstep(0.0, 0.12, q) * (1.0 - smoothstep(0.85, 1.0, q));
    for back in 0..6 {
        let behind = f64::from(back);
        let at = r.climbing(r.age - 0.035 * behind, to, c);
        dot(c, dots, at, size, TAIL, 0.9 * lit * 0.6_f64.powf(behind));
    }
}

/// Draws the sparks of a burst, `gain` bright.
fn draw_burst(r: &Rocket, c: &Canvas, dots: &mut [[f64; 3]], size: f64, gain: f64) {
    let (mid, shape, colour) = (r.burst_at(c), r.shape(), r.colour());
    let big = 0.15 + 0.05 * r.roll(41);
    // How far the shape opens, how fast its sparks fall, and how many marks a trail has.
    let (big, fall, trail) = match shape {
        Shape::Willow => (0.8 * big, 0.016, 5),
        Shape::Ball => (big, 0.01, 2),
        Shape::Ring | Shape::Crackle => (big, 0.008, 1),
        Shape::Heart => (big, 0.004, 1),
    };
    let lit = gain
        * r.light
        * smoothstep(0.0, 0.25, r.age)
        * (1.0 - smoothstep(0.45 * LIFE, LIFE, r.age));
    let dying = smoothstep(0.6, 1.2, r.age);
    for i in 0..SPARKS {
        let (ax, ay) = r.aim(shape, i);
        let twinkle = if shape == Shape::Crackle {
            // A little over once a second, each spark in its own time.
            let own = 0.5 + 0.5 * (TAU * (1.2 * r.age + hash(i, 43, r.nth))).sin();
            1.0 - 0.9 * dying * own
        } else {
            1.0
        };
        for mark in 0..trail {
            let back = f64::from(mark);
            let then = (r.age - 0.11 * back).max(0.0);
            let open = big * (1.0 - (-2.4 * then).exp());
            let at = (
                mid.0 + ax * open / c.ax,
                mid.1 + (ay * open + fall * then * then) / c.ay,
            );
            dot(
                c,
                dots,
                at,
                size,
                colour,
                lit * twinkle * 0.62_f64.powf(back),
            );
        }
    }
}

/// Draws the rockets with no dial set and no hour told: one every eight seconds.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    light(t, c, color, pulse, None, None)
}

/// Draws the rockets at `t` seconds on the look's own clock, with its dial at `dial` (0 to 1,
/// `None` its default) and the `hour` of the show. The bar's swell brightens the sparks a
/// little; when they burst has nothing to do with the music.
pub(super) fn light(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
    hour: Option<ShowHour>,
) -> Frame {
    let every = GeneratorKind::MidnightOverTheShelf
        .dial()
        .map_or(8.0, |d| d.value(dial));
    let mut dots = c.dots();
    let mut washes = Vec::new();
    let size = 0.0055_f64.max(0.8 * c.px);
    let gain = 0.8 + 0.12 * f64::from(pulse.bass);
    for r in in_the_air(t, every, hour.map(|h| h.seconds)) {
        if r.age < 0.0 {
            draw_climb(&r, &c, &mut dots, size);
            continue;
        }
        draw_burst(&r, &c, &mut dots, size, gain);
        let (u, v) = r.burst_at(&c);
        let lit = r.light * wash(r.age);
        washes.push(Wash {
            at: c.sq(u, v),
            reach: c.border(u, v),
            rgb: r.colour().map(|part| part * lit),
        });
    }
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            // The brightest wash here, not the sum of them: together they are no brighter.
            let mut wall = [0.0_f64; 3];
            for w in &washes {
                let d2 = (px - w.at.0).powi(2) + (py - w.at.1).powi(2);
                let near = 1.0 - d2 / (w.reach * w.reach);
                if near > 0.0 {
                    for (lit, part) in wall.iter_mut().zip(w.rgb) {
                        *lit = lit.max(part * near * near);
                    }
                }
            }
            let vig = c.vignette(u, v);
            let spark = dots[y as usize * wide + x as usize];
            std::array::from_fn(|i| (wall[i] + spark[i]).min(BRIGHTEST) * vig)
        })
    };
    scratch::give_dots(dots);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "midnight_over_the_shelf_tests.rs"]
mod tests;
