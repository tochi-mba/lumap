//! *Web in the corner*: a spider spins a web across one corner of the surface, a thread at a
//! time, over two minutes. Two anchor threads go from edge to edge, then five spokes out of the
//! corner, then nine turns that hang between them. Finished, it sways in a breeze and the spider
//! waits in the corner, coming out to the middle now and then to see what it caught. After ten
//! minutes it fades and the next corner gets one.
//!
//! Nothing is kept between frames: [`web_at`] walks the spider along its [`steps`] to the time
//! asked for, and a thread is the piece of a step it has walked, so no thread is ever ahead of
//! it. Only the pixels round a thread are touched.
//!
//! How it stays safe to look at, at the fastest speed a look runs (ten times):
//! - every bright thing moves by the clock alone, slowly: the web sways once in fourteen
//!   seconds, and only when nothing is being spun, and no place is passed by the spider more than
//!   twice in ten;
//! - the spider's quick legs, and the glow the music puts round the threads, are too dim
//!   ([`FAINT`]) for their coming and going to count as a flash, however fast they are;
//! - nothing is brighter than [`BRIGHTEST`], and most of the surface is black.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame, ShowHour};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// A point of the web, in its own measure: the corner is `(0, 0)`, the first edge runs along x
/// and the second along y, and the outer anchor thread meets each of them at 1.
type Point = (f64, f64);

/// How far along each edge the web reaches, as a share of the picture's short side.
const SIZE: f64 = 0.5;
/// How many spokes and how many turns it has.
const SPOKES: usize = 5;
const TURNS: usize = 9;
/// Where the first turn is, and how far apart the turns are.
const FIRST_TURN: f64 = 0.1;
const TURN_APART: f64 = 0.09;
/// Where the two anchor threads are, in the order they are spun.
const ANCHORS: [f64; 2] = [1.0, 0.91];
/// How far a thread sags towards the corner between two spokes, as a share of its distance.
const SAG: f64 = 0.06;

/// The brightest anything here gets, `0..1`: well under white.
const BRIGHTEST: f64 = 0.8;
/// How bright a thread and the spider's body are.
const THREAD: f64 = 0.6;
const BODY: f64 = 0.75;
/// How bright a thing may be that comes and goes quickly. A pixel this bright gives under a
/// tenth of full light, so going from black to it and back is not a flash (see `flash_tests`).
const FAINT: f64 = 0.33;

/// Half the width of a thread, in the square measure; never under a pixel, so that a thread is
/// at least two wide.
const HALF_THREAD: f64 = 0.004;
/// How far the glow round a humming thread reaches, in the square measure.
const HALO: f64 = 0.008;
/// How long the spider's legs are, in the square measure.
const LEG: f64 = 0.042;
/// How far the spider goes while a leg swings there and back, in the web's measure.
const STRIDE: f64 = 0.08;

/// When the web begins to fade, when it is gone, and when the next corner's begins, in seconds.
const TAKEN_DOWN: f64 = 600.0;
const GONE: f64 = 606.0;
const CYCLE: f64 = 610.0;
/// How often the breeze sways the web and the dew glints, in times a second. A place between a
/// spoke and a turn can be lit four times in one sway: under three a second at speed 10.
const SWAYS: f64 = 0.07;
/// How far the breeze moves the middle of the web, in its own measure: less than half way to
/// the next thread.
const BREEZE: f64 = 0.016;
/// Where the spider waits, and the middle of the web where it goes to look.
const REST: Point = (0.06, 0.06);
const MIDDLE: Point = (0.27, 0.27);
/// How often it goes to look, in seconds.
const LOOKS_EVERY: f64 = 40.0;

/// One thing the spider does: walk along `path` in `takes` seconds, spinning a thread or not.
struct Step {
    path: Vec<Point>,
    takes: f64,
    spins: bool,
}

/// The web as far as it has been spun.
struct Web {
    /// Every thread there is; the one being spun ends where the spider is.
    threads: Vec<Vec<Point>>,
    spider: Point,
    /// Which way the spider faces (of any length).
    facing: Point,
    /// How far it has walked.
    walked: f64,
    /// How long the web has been finished, in seconds (0: it is not).
    finished: f64,
}

/// The point part of the way from `a` to `b`.
fn between(a: Point, b: Point, part: f64) -> Point {
    (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part)
}

/// How far it is from `a` to `b`.
fn apart(a: Point, b: Point) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// How long a path is.
fn length(path: &[Point]) -> f64 {
    path.windows(2).map(|p| apart(p[0], p[1])).sum()
}

/// The first `part` (0 to 1) of a path, by length: it ends exactly that far along.
fn along(path: &[Point], part: f64) -> Vec<Point> {
    let mut left = length(path) * part;
    let mut gone: Vec<Point> = path.first().copied().into_iter().collect();
    for p in path.windows(2) {
        let long = apart(p[0], p[1]);
        if left < long {
            gone.push(between(p[0], p[1], left / long));
            break;
        }
        gone.push(p[1]);
        left -= long;
    }
    gone
}

/// Where spoke `k` crosses the straight line from `r` on one edge to `r` on the other.
fn rung(k: usize, r: f64) -> Point {
    let (s, c) = ((k as f64 + 0.5) / SPOKES as f64 * FRAC_PI_2).sin_cos();
    (r * c / (s + c), r * s / (s + c))
}

/// A thread from `r` on the first edge across every spoke to `r` on the second, sagging between
/// them; the other way round when `back`.
fn across(r: f64, back: bool) -> Vec<Point> {
    let mut held = vec![(r, 0.0)];
    held.extend((0..SPOKES).map(|k| rung(k, r)));
    held.push((0.0, r));
    if back {
        held.reverse();
    }
    let mut path = vec![held[0]];
    for p in held.windows(2) {
        let (x, y) = between(p[0], p[1], 0.5);
        path.push((x * (1.0 - SAG), y * (1.0 - SAG)));
        path.push(p[1]);
    }
    path
}

/// Spoke `k` from the corner out to the anchor thread, or `inward`.
fn spoke(k: usize, inward: bool) -> Vec<Point> {
    const PIECES: usize = 6;
    let mut path: Vec<Point> = (0..=PIECES)
        .map(|i| rung(k, i as f64 / PIECES as f64))
        .collect();
    if inward {
        path.reverse();
    }
    path
}

/// Everything the spider does, in order, from outside the picture to its resting place.
fn steps() -> Vec<Step> {
    let walk = |path: Vec<Point>, takes: f64| Step {
        path,
        takes,
        spins: false,
    };
    let spin = |path: Vec<Point>, takes: f64| Step {
        path,
        takes,
        spins: true,
    };
    let [outer, inner] = ANCHORS;
    let mut all = vec![
        walk(vec![(outer, -0.12), (outer, 0.0)], 1.0),
        spin(across(outer, false), 6.0),
        walk(vec![(0.0, outer), (0.0, inner)], 0.5),
        spin(across(inner, true), 6.0),
        walk(vec![(inner, 0.0), (0.0, 0.0)], 4.0),
    ];
    // Out along one spoke, over the anchor thread and in along the next.
    for k in 0..SPOKES {
        let inward = k % 2 == 1;
        if inward {
            all.push(walk(vec![rung(k - 1, outer), rung(k, outer)], 2.0));
        }
        all.push(spin(spoke(k, inward), 6.0));
    }
    all.push(walk(spoke(SPOKES - 1, true), 4.0));
    all.push(walk(vec![(0.0, 0.0), (FIRST_TURN, 0.0)], 1.0));
    // The turns, each as long in the making as the next: the spider hurries as they grow.
    let mut edge = FIRST_TURN;
    for n in 0..TURNS {
        let back = n % 2 == 1;
        let on = |r: f64| if back { (0.0, r) } else { (r, 0.0) };
        let r = FIRST_TURN + n as f64 * TURN_APART;
        if n > 0 {
            all.push(walk(vec![on(edge), on(r)], 0.6));
        }
        all.push(spin(across(r, back), 6.5));
        edge = r;
    }
    // Nine turns, the first from the first edge: the last ends on the second.
    all.push(walk(vec![(0.0, edge), (0.0, 0.2), REST], 4.0));
    all
}

/// The web and its spider `clock` seconds after it began.
fn web_at(clock: f64) -> Web {
    let mut web = Web {
        threads: Vec::new(),
        spider: (ANCHORS[0], -0.12),
        facing: (0.0, 1.0),
        walked: 0.0,
        finished: 0.0,
    };
    let mut left = clock;
    for step in steps() {
        if left <= 0.0 {
            return web;
        }
        let gone = along(&step.path, (left / step.takes).min(1.0));
        web.walked += length(&gone);
        if let [.., from, to] = gone.as_slice() {
            if apart(*from, *to) > 1e-9 {
                web.facing = (to.0 - from.0, to.1 - from.1);
            }
            web.spider = *to;
        }
        if step.spins {
            web.threads.push(gone);
        }
        left -= step.takes;
    }
    web.finished = left.max(0.0);
    if web.finished > 0.0 {
        // Out to the middle, a look round, and back.
        let since = web.finished.rem_euclid(LOOKS_EVERY);
        let out = smoothstep(20.0, 24.0, since) * (1.0 - smoothstep(32.0, 36.0, since));
        web.spider = between(REST, MIDDLE, out);
        web.walked += out * apart(REST, MIDDLE);
        web.facing = (1.0, 1.0);
    }
    web
}

/// How much dew hangs on the web, 0 to 1: it gathers over the two hours before sunrise and
/// dries in the morning. None when nothing says what time it is.
fn dew_at(hour: Option<ShowHour>) -> f64 {
    hour.map_or(0.0, |h| {
        let after = (h.hour() - h.sun.sunrise + 12.0).rem_euclid(24.0) - 12.0;
        smoothstep(-2.5, -0.5, after) * (1.0 - smoothstep(1.0, 2.5, after))
    })
}

/// Draws the web's points on a picture, in the corner it hangs in.
struct Pen {
    c: Canvas,
    /// Clockwise from the top left, 0 to 3.
    corner: u32,
    /// How bright each pixel is, row by row. Things that overlap do not add up.
    layer: Vec<f64>,
}

impl Pen {
    /// Where a point of the web is in the picture, `0..1` across and down.
    fn place(&self, p: Point) -> Point {
        let (u, v) = (p.0 * SIZE / self.c.ax, p.1 * SIZE / self.c.ay);
        (
            if matches!(self.corner, 1 | 2) {
                1.0 - u
            } else {
                u
            },
            if self.corner >= 2 { 1.0 - v } else { v },
        )
    }

    /// A line from `a` to `b` with a round end, `half` its width to each side in the square
    /// measure, in a soft glow `glow` bright (0: none).
    fn line(&mut self, a: Point, b: Point, half: f64, bright: f64, glow: f64) {
        let (a, b) = (self.place(a), self.place(b));
        let c = self.c;
        let way = (0.5 * (b.0 - a.0) * c.ax, 0.5 * (b.1 - a.1) * c.ay);
        let round = half + c.px + if glow > 0.0 { 2.5 * HALO } else { 0.0 };
        let reach = (way.0.abs() + round, way.1.abs() + round);
        let layer = &mut self.layer;
        c.around(between(a, b, 0.5), reach, |i, dx, dy| {
            let off = off_line(dx, dy, (-way.0, -way.1), way);
            let lit = bright * cover(half - off, c.px);
            let hum = glow * (-(off / HALO).powi(2)).exp();
            layer[i] = layer[i].max(lit).max(hum);
        });
    }

    /// A round spot at `at`, `r` in the square measure.
    fn spot(&mut self, at: Point, r: f64, bright: f64) {
        self.line(at, at, r, bright, 0.0);
    }

    /// The spider at `at`: two round parts and eight thin legs that swing as it walks.
    fn spider(&mut self, at: Point, web: &Web) {
        let turn = web.facing.1.atan2(web.facing.0);
        let from_it = |angle: f64, far: f64| {
            let (s, c) = (turn + angle).sin_cos();
            (at.0 + far / SIZE * c, at.1 + far / SIZE * s)
        };
        let thin = (0.7 * HALF_THREAD).max(0.6 * self.c.px);
        for leg in 0..8_u32 {
            let side = if leg % 2 == 0 { 1.0 } else { -1.0 };
            let row = f64::from(leg / 2);
            let swing = 0.2 * (TAU * web.walked / STRIDE + PI * f64::from(leg / 2 + leg % 2)).sin();
            let knee = from_it(side * (0.5 + 0.65 * row) + swing, 0.55 * LEG);
            let foot = from_it(side * (0.35 + 0.75 * row) + swing, LEG);
            self.line(at, knee, thin, FAINT, 0.0);
            self.line(knee, foot, thin, FAINT, 0.0);
        }
        let least = 1.2 * self.c.px;
        self.spot(from_it(PI, 0.006), least.max(0.014), BODY);
        self.spot(from_it(0.0, 0.012), least.max(0.009), BODY);
    }
}

/// Draws the look at `t` seconds, moving with the music as `pulse` says, with its dial at
/// `dial`: from a half up a bead of light spins, and no spider is seen (`None`: the spider).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    // A look of this folder is not told the hour yet: no dew.
    web(t, c, color, pulse, dial, None)
}

/// Draws the look as [`draw`] does, with the dew of the `hour` on it.
fn web(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
    hour: Option<ShowHour>,
) -> Frame {
    let clock = t.rem_euclid(CYCLE);
    let mut pen = Pen {
        c,
        corner: (t / CYCLE).floor().rem_euclid(4.0) as u32,
        layer: c.layer(),
    };
    let web = web_at(clock);
    // The breeze: the whole web moves together, held where it is fixed to the edges.
    let sway = BREEZE * smoothstep(0.0, 14.0, web.finished);
    let stirred = |p: Point| {
        let free = (4.0 * p.0 * p.1).clamp(0.0, 1.0);
        let by = sway * free * (TAU * SWAYS * clock + 2.0 * (p.0 + p.1)).sin() * FRAC_1_SQRT_2;
        (p.0 + by, p.1 + by)
    };
    let pulse = pulse.clamped();
    let hum = FAINT * 0.5 * (f64::from(pulse.bass) + f64::from(pulse.beat_hit));
    let half = HALF_THREAD.max(c.px);
    let dew = dew_at(hour);
    for (n, thread) in web.threads.iter().enumerate() {
        for p in thread.windows(2) {
            pen.line(stirred(p[0]), stirred(p[1]), half, THREAD, hum);
        }
        if let ([_, hanging @ .., _], true) = (thread.as_slice(), dew > 0.0) {
            for (i, p) in hanging.iter().enumerate() {
                let own = TAU * hash(n as i64, i as i64, 5);
                let glint = 0.5 + 0.5 * (TAU * SWAYS * clock + own).sin();
                let bright = dew * (0.45 + (BRIGHTEST - 0.45) * glint);
                pen.spot(stirred(*p), (1.3 * c.px).max(0.005), bright);
            }
        }
    }
    let at = stirred(web.spider);
    if dial.unwrap_or(0.0) >= 0.5 {
        pen.line(at, at, (1.2 * c.px).max(0.011), BRIGHTEST, FAINT);
    } else {
        pen.spider(at, &web);
    }
    let left = 1.0 - smoothstep(TAKEN_DOWN, GONE, clock);
    let layer = Arc::new(pen.layer);
    let wide = c.w as usize;
    let drawn = {
        let layer = Arc::clone(&layer);
        c.shade(color, move |x, y| {
            left * layer[y as usize * wide + x as usize]
        })
    };
    scratch::give_layer(layer);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "web_in_the_corner_tests.rs"]
mod tests;
