//! Black hole: a small black hole opens in the emptiest stretch of the wall, ringed by a
//! glowing disc, and bends the room round it. A ghost of every real edge near it (the shelf,
//! the frame, the side of the cupboard) peels away from the real one and is drawn in toward
//! it, twisting as it goes, hotter the closer it is. Most of the time it only tugs at the
//! room; every couple of minutes, on a loud beat or a trigger, it swells until the room's
//! outlines spiral into it, then collapses in a flash and everything springs back.
//!
//! Every located controller has a hole of its own, up to [`MOST_HOLES`]: the first takes the
//! hole in the wall with it, each further one opens another, its disc in the colour of the
//! controller's light bar, and a trigger swells the hole of the controller it is on. An edge
//! between two holes is pulled both ways and stretches into a bridge. Two holes brought close
//! circle each other faster and faster and merge into a bigger one with a great flash; they
//! part again when their controllers move well away. A controller that leaves takes its hole
//! with it, and the last one's drifts home.
//!
//! Each frame adds up how far the holes together have moved the room on a grid of four pixels
//! (from a table a hole, worked out once a frame), and looks the room's edges up at the place
//! each pixel came from, only in the cells an edge has been moved into. So more holes cost
//! little more than one.

use super::light_kit::{blackbody, fits, tinted, unit, Drive};
use super::wonder_kit::{bar_colour, ease, finish, Moments, Pulls, Wonder};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;

/// The most holes open at once.
pub const MOST_HOLES: usize = 4;
/// How hard one pulls while it only tugs.
const RESTING: f32 = 0.12;
/// Seconds between swells with nothing to start one sooner.
const SWELL_EVERY: f32 = 120.0;
/// The first swell comes this long after the effect starts.
const FIRST_SWELL: f32 = 10.0;
/// Seconds a swell takes to grow, holds, and collapses.
const GROW: f32 = 8.0;
const HOLD: f32 = 4.0;
const COLLAPSE: f32 = 1.2;
/// Seconds the room takes to spring back after a collapse.
const SPRING: f32 = 3.0;
/// How far the pull reaches, as a share of the frame's shorter side.
const REACH: f32 = 0.35;
/// Seconds a new hole takes to open, and one whose controller left to close.
const OPEN: f32 = 1.5;
const CLOSE: f32 = 1.0;
/// Two holes nearer than this share of the shorter side circle each other, and part again
/// only when they are further apart than the second.
const NEAR: f32 = 0.25;
const APART: f32 = 0.4;
/// Seconds two holes circle each other before they merge.
const DANCE: f32 = 4.0;
/// A pixel moved less than this by one hole is out of its reach.
const TINY: f32 = 0.25;
/// The cells of the grid the holes' pull is added up on, in pixels.
const CELL: u32 = 4;

/// One hole.
#[derive(Debug, Clone, Copy)]
struct Hole {
    /// The controller it follows; `None` for the one at home in the wall.
    number: Option<u8>,
    /// Whether it is wanted: false while it closes.
    here: bool,
    /// How far open it is, 0 to 1.
    open: f32,
    /// Where its controller has dragged it.
    at: [f32; 2],
    /// How far from there it is drawn, circling or merged with another.
    off: [f32; 2],
    /// Its controller's light bar, and how far its disc leans to it.
    bar: [f32; 3],
    lean: f32,
    /// How long its swell has run, in seconds.
    swell: Option<f32>,
    /// How hard it pulls now.
    pull: f32,
    /// The hole it has merged into, by its place in the list.
    host: Option<usize>,
    /// How many holes it is, moving there smoothly as one merges with it.
    bulk: f32,
    /// Seconds since one merged with it.
    burst: Option<f32>,
}

impl Hole {
    /// A hole at `at` for the controller `number`, as far open as `open`.
    fn new(number: Option<u8>, at: [f32; 2], open: f32) -> Self {
        Self {
            number,
            here: true,
            open,
            at,
            off: [0.0; 2],
            bar: [1.0; 3],
            lean: 0.0,
            swell: None,
            pull: RESTING,
            host: None,
            bulk: 1.0,
            burst: None,
        }
    }

    /// Where it is drawn.
    fn shown(&self) -> [f32; 2] {
        [self.at[0] + self.off[0], self.at[1] + self.off[1]]
    }
}

/// Two holes circling each other, by their places in the list (`a` before `b`).
#[derive(Debug, Clone, Copy)]
struct Dance {
    a: usize,
    b: usize,
    age: f32,
    /// The way from `b` to `a` when it began, in radians.
    from: f32,
}

/// What a frame needs of one hole to draw it.
#[derive(Debug, Clone, Copy, Default)]
struct Drawn {
    at: [f32; 2],
    /// The square of how far off it still moves a pixel.
    far: f32,
    disc: f32,
    /// The rings of its flashes: how bright, and how far out.
    flashes: [(f32, f32); 2],
    bar: [f32; 3],
    lean: f32,
}

/// Black holes bending a room's edges. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct BlackHole {
    width: u32,
    height: u32,
    /// Where it opens: the emptiest stretch of the wall, away from the picture's sides.
    home: [f32; 2],
    /// The holes; at least one is always wanted.
    holes: [Option<Hole>; MOST_HOLES],
    dances: [Option<Dance>; MOST_HOLES / 2],
    /// For each hole and each whole distance from it: the pull there, and the turn and growth
    /// (as a cosine and a sine) that say where a pixel came from.
    bends: [Vec<[f32; 3]>; MOST_HOLES],
    /// How far the holes have moved each corner of the grid's cells, and how near the nearest
    /// is (reused each frame).
    moved: Vec<[f32; 3]>,
    /// Seconds since the last swell ended.
    since: f32,
    /// How many swells have begun by themselves: whose turn it is.
    turn: usize,
    clock: f32,
    moments: Moments,
    pulls: Pulls,
}

/// The emptiest place on the wall: the farthest from any edge on a coarse grid, kept off the
/// picture's sides; the middle when there are no edges.
fn emptiest(fields: &RoomFields) -> [f32; 2] {
    let (w, h) = (fields.width, fields.height);
    let middle = [w as f32 * 0.5, h as f32 * 0.5];
    if !fits(fields, w, h) || w < 4 || h < 4 {
        return middle;
    }
    let far = (w + h) as f32;
    let step = (w.min(h) / 24).max(1);
    let mut best = (f32::MIN, middle);
    for y in (h / 5..h - h / 5).step_by(step as usize) {
        for x in (w / 6..w - w / 6).step_by(step as usize) {
            let d = fields.edge_dt.get(x, y);
            if d >= far {
                return middle;
            }
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            // A little toward the middle when two places are as empty.
            let centred = d - 0.05 * (p[0] - middle[0]).hypot(p[1] - middle[1]);
            if centred > best.0 {
                best = (centred, p);
            }
        }
    }
    best.1
}

/// How hard a hole pulls `a` seconds into a swell to `most` from its resting `breathe`; `None`
/// once the swell is over.
fn swelling(a: f32, breathe: f32, most: f32) -> Option<f32> {
    if a < GROW {
        Some(breathe + (most - breathe) * ease(0.0, GROW, a))
    } else if a < GROW + HOLD {
        Some(most)
    } else if a < GROW + HOLD + COLLAPSE {
        Some(most * (1.0 - ease(GROW + HOLD, GROW + HOLD + COLLAPSE, a)))
    } else if a < GROW + HOLD + COLLAPSE + SPRING {
        let s = a - GROW - HOLD - COLLAPSE;
        Some(breathe * ease(0.0, SPRING, s) - 0.2 * (-s * 1.5).exp() * (s * 7.0).cos())
    } else {
        None
    }
}

/// How far apart `a` and `b` are.
fn gap(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl BlackHole {
    /// The black hole of `fields`. It opens in the same place every time, whatever the seed.
    #[must_use]
    pub fn new(fields: &RoomFields, _seed: u32) -> Self {
        let home = emptiest(fields);
        let diagonal = fields.width as usize + fields.height as usize + 2;
        let mut holes = [None; MOST_HOLES];
        holes[0] = Some(Hole::new(None, home, 1.0));
        Self {
            width: fields.width,
            height: fields.height,
            home,
            holes,
            dances: [None; MOST_HOLES / 2],
            bends: std::array::from_fn(|_| Vec::with_capacity(diagonal)),
            moved: Vec::new(),
            since: SWELL_EVERY - FIRST_SWELL,
            turn: 0,
            clock: 0.0,
            moments: Moments::default(),
            pulls: Pulls::default(),
        }
    }

    /// The holes to be seen (one that has merged into another is part of it): the controller
    /// each follows, where it is in pixels, and how hard it pulls.
    pub fn holes(&self) -> impl Iterator<Item = (Option<u8>, [f32; 2], f32)> + '_ {
        let alone = self.holes.iter().flatten().filter(|h| h.host.is_none());
        alone.map(|h| (h.number, h.shown(), h.pull))
    }

    /// Where the first hole is, in pixels.
    #[must_use]
    pub fn at(&self) -> [f32; 2] {
        self.holes().next().map_or(self.home, |(_, at, _)| at)
    }

    /// How hard the first hole pulls now.
    #[must_use]
    pub fn pull(&self) -> f32 {
        self.holes().next().map_or(0.0, |(_, _, pull)| pull)
    }

    /// Whether the hole at `i` can be seen and is staying.
    fn alone(&self, i: usize) -> bool {
        self.holes[i].is_some_and(|h| h.here && h.host.is_none())
    }

    /// Matches the holes to the controllers in the picture: each keeps the hole it has, one
    /// new to the picture takes the hole at home or opens its own, and one that left lets its
    /// hole close, the last one's going home.
    fn match_holes(&mut self, lamps: &Lamps) {
        let lamp_of = |h: &Hole| lamps.iter().find(|l| Some(l.number) == h.number);
        let held = self.holes.iter().flatten().any(|h| lamp_of(h).is_some());
        // With no controller left, one hole stays: the one at home, else the first to be seen.
        let stays = if held {
            None
        } else {
            let find = |f: fn(&Hole) -> bool| {
                self.holes
                    .iter()
                    .position(|h| h.is_some_and(|h| h.here && f(&h)))
            };
            find(|h| h.number.is_none())
                .or_else(|| find(|h| h.host.is_none()))
                .or_else(|| find(|_| true))
        };
        for (i, slot) in self.holes.iter_mut().enumerate() {
            let Some(h) = slot else { continue };
            h.here = lamp_of(h).is_some() || stays == Some(i);
            if stays == Some(i) {
                h.number = None;
            }
        }
        // The controllers with no hole yet, in order of their numbers.
        let mut last: Option<u8> = None;
        for _ in 0..lamps.len() {
            let next = lamps
                .iter()
                .filter(|l| last.is_none_or(|n| l.number > n))
                .min_by_key(|l| l.number);
            let Some(lamp) = next else { break };
            last = Some(lamp.number);
            let has = |h: &Hole| h.number == Some(lamp.number);
            if self.holes.iter().flatten().any(has) {
                continue;
            }
            if let Some(h) = self.holes.iter_mut().flatten().find(|h| h.number.is_none()) {
                h.number = Some(lamp.number);
                h.here = true;
            } else if let Some(free) = self.holes.iter_mut().find(|h| h.is_none()) {
                *free = Some(Hole::new(Some(lamp.number), lamp.pos, 0.0));
            }
        }
    }

    /// Opens, closes and drags every hole, `dt` seconds on.
    fn drag(&mut self, lamps: &Lamps, dt: f32) {
        let k = unit(dt * 2.0);
        for slot in &mut self.holes {
            let Some(h) = slot else { continue };
            h.open = if h.here {
                (h.open + dt / OPEN).min(1.0)
            } else {
                h.open - dt / CLOSE
            };
            // One that left while merged is gone with no more to see.
            if !h.here && (h.open <= 0.0 || h.host.is_some()) {
                *slot = None;
                continue;
            }
            let lamp = lamps.iter().find(|l| Some(l.number) == h.number);
            let bar = lamp.and_then(bar_colour);
            if let Some(bar) = bar {
                h.bar = bar;
            }
            let lean = if bar.is_some() { 1.0 } else { 0.0 };
            h.lean += (lean - h.lean) * k;
            if h.here {
                let target = lamp.map_or(self.home, |l| l.pos);
                h.at[0] += (target[0] - h.at[0]) * k;
                h.at[1] += (target[1] - h.at[1]) * k;
            }
        }
    }

    /// Parts the merged holes that are far apart again (or whose host is gone), and starts two
    /// that have come close circling each other.
    fn pair_up(&mut self, short: f32) {
        for i in 0..MOST_HOLES {
            let Some(h) = self.holes[i] else { continue };
            let Some(host) = h.host else { continue };
            let still = self.holes[host].filter(|o| o.here && o.host.is_none());
            if still.is_none_or(|o| gap(h.at, o.at) > short * APART) {
                if let Some(h) = &mut self.holes[i] {
                    h.host = None;
                }
            }
        }
        for d in 0..self.dances.len() {
            let Some(Dance { a, b, .. }) = self.dances[d] else {
                continue;
            };
            let (alone, pair) = (
                self.alone(a) && self.alone(b),
                self.holes[a].zip(self.holes[b]),
            );
            if !alone || pair.is_none_or(|(p, q)| gap(p.at, q.at) > short * APART) {
                self.dances[d] = None;
            }
        }
        for a in 0..MOST_HOLES {
            for b in a + 1..MOST_HOLES {
                let taken = |d: &Dance| [d.a, d.b].contains(&a) || [d.a, d.b].contains(&b);
                if !self.alone(a) || !self.alone(b) || self.dances.iter().flatten().any(taken) {
                    continue;
                }
                let Some((p, q)) = self.holes[a].zip(self.holes[b]) else {
                    continue;
                };
                // Both all the way open first, so one is seen to open before it is swallowed.
                if gap(p.at, q.at) >= short * NEAR || p.open < 1.0 || q.open < 1.0 {
                    continue;
                }
                if let Some(free) = self.dances.iter_mut().find(|d| d.is_none()) {
                    let (p, q) = (p.shown(), q.shown());
                    let from = (p[1] - q[1]).atan2(p[0] - q[0]);
                    *free = Some(Dance {
                        a,
                        b,
                        age: 0.0,
                        from,
                    });
                }
            }
        }
    }

    /// Circles the pairs, merges those that have circled long enough, and draws every hole
    /// back to its own place that is in neither.
    fn circle(&mut self, dt: f32) {
        let k = unit(dt * 3.0);
        for i in 0..MOST_HOLES {
            let dancing = self.dances.iter().flatten().any(|d| d.a == i || d.b == i);
            let host = self.holes[i].and_then(|h| h.host);
            let hosted = self.holes.iter().flatten().any(|h| h.host == Some(i));
            let guests = self.holes.iter().flatten().filter(|h| h.host == Some(i));
            let bulk = 1.0 + guests.count() as f32;
            // A merged hole sits in the middle of the controllers it follows.
            let (mut sum, mut n) = ([0.0; 2], 0.0);
            for (j, h) in self.holes.iter().enumerate() {
                if let Some(h) = h.filter(|h| j == i || h.host == Some(i)) {
                    sum = [sum[0] + h.at[0], sum[1] + h.at[1]];
                    n += 1.0;
                }
            }
            let Some(h) = &mut self.holes[i] else {
                continue;
            };
            h.bulk += (bulk - h.bulk) * unit(dt * 2.0);
            h.burst = h.burst.map(|age| age + dt).filter(|age| *age < 3.0);
            if host.is_some() || dancing {
                continue;
            }
            let aim = if hosted {
                [sum[0] / n - h.at[0], sum[1] / n - h.at[1]]
            } else {
                [0.0; 2]
            };
            h.off[0] += (aim[0] - h.off[0]) * k;
            h.off[1] += (aim[1] - h.off[1]) * k;
        }
        for d in 0..self.dances.len() {
            let Some(mut dance) = self.dances[d] else {
                continue;
            };
            let (a, b) = (dance.a, dance.b);
            let Some((p, q)) = self.holes[a].zip(self.holes[b]) else {
                self.dances[d] = None;
                continue;
            };
            dance.age += dt;
            let age = dance.age.min(DANCE);
            let middle = [(p.at[0] + q.at[0]) * 0.5, (p.at[1] + q.at[1]) * 0.5];
            let radius = gap(p.at, q.at) * 0.5 * (1.0 - ease(0.0, DANCE, age));
            // From a third of a turn a second to nearly two.
            let angle = dance.from + 2.0 * age + 10.0 / (3.0 * DANCE * DANCE) * age.powi(3);
            let arm = [angle.cos() * radius, angle.sin() * radius];
            // Eased into, so neither hole jumps when the dance begins.
            let grip = unit(age * 2.0);
            for (i, side) in [(a, 1.0), (b, -1.0)] {
                if let Some(h) = &mut self.holes[i] {
                    let aim = [
                        middle[0] + side * arm[0] - h.at[0],
                        middle[1] + side * arm[1] - h.at[1],
                    ];
                    h.off[0] += (aim[0] - h.off[0]) * grip;
                    h.off[1] += (aim[1] - h.off[1]) * grip;
                }
            }
            self.dances[d] = Some(dance);
            if dance.age >= DANCE {
                self.dances[d] = None;
                self.merge(a, b);
            }
        }
        // One that has merged goes where its host goes, so it parts from there.
        for i in 0..MOST_HOLES {
            let host = self.holes[i].and_then(|h| h.host);
            let shown = host.and_then(|o| self.holes[o]).map(|o| o.shown());
            if let (Some(h), Some(at)) = (&mut self.holes[i], shown) {
                h.off = [at[0] - h.at[0], at[1] - h.at[1]];
            }
        }
    }

    /// Hole `b`, and any that had merged into it, becomes part of hole `a`, with a flash.
    fn merge(&mut self, a: usize, b: usize) {
        let running = self.holes[b].and_then(|h| h.swell);
        for (i, h) in self.holes.iter_mut().enumerate() {
            let Some(h) = h else { continue };
            if i == b || h.host == Some(b) {
                h.host = Some(a);
                h.swell = None;
            } else if i == a {
                h.burst = Some(0.0);
                h.swell = h.swell.or(running);
            }
        }
    }

    /// Starts the swells that are due: a controller's trigger swells its own hole, a loud beat,
    /// the timer or a trigger of a controller nobody has located swells one in turn.
    fn start_swells(&mut self, drive: &Drive<'_>, lamps: &Lamps) {
        let now = self.moments.read(drive);
        let fresh = self.pulls.fresh(lamps);
        for l in fresh.iter() {
            let whose = |h: &Option<Hole>| h.is_some_and(|h| h.number == Some(l.number));
            let Some(i) = self.holes.iter().position(whose) else {
                continue;
            };
            // One that has merged swells what it is part of.
            let i = self.holes[i].and_then(|h| h.host).unwrap_or(i);
            if let Some(h) = &mut self.holes[i] {
                h.swell = h.swell.or(Some(0.0));
            }
        }
        let quiet = self.holes.iter().flatten().all(|h| h.swell.is_none());
        let elsewhere = now.pulled && fresh.is_empty();
        let due = self.since >= SWELL_EVERY || (now.loud && self.since > 30.0);
        if quiet && (due || elsewhere) {
            let n = (0..MOST_HOLES).filter(|i| self.alone(*i)).count();
            let next = (0..MOST_HOLES)
                .filter(|i| self.alone(*i))
                .nth(self.turn % n.max(1));
            if let Some(h) = next.and_then(|i| self.holes[i].as_mut()) {
                h.swell = Some(0.0);
                self.turn = self.turn.wrapping_add(1);
            }
        }
    }

    /// Moves every hole on by `dt` seconds.
    fn advance(&mut self, drive: &Drive<'_>, dt: f32) {
        self.since += dt;
        self.clock += dt;
        let lamps = drive.lamps.within(self.width, self.height);
        self.match_holes(&lamps);
        self.drag(&lamps, dt);
        self.pair_up(self.width.min(self.height) as f32);
        self.circle(dt);
        self.start_swells(drive, &lamps);
        let most = 0.4 + 0.5 * unit(drive.intensity);
        let breathe = RESTING + 0.03 * (self.clock * 0.4).sin();
        for h in self.holes.iter_mut().flatten() {
            h.swell = h.swell.map(|age| age + dt);
            let swollen = h.swell.and_then(|a| swelling(a, breathe, most));
            if h.swell.is_some() && swollen.is_none() {
                h.swell = None;
                self.since = 0.0;
            }
            h.pull = swollen.unwrap_or(breathe) * h.open;
        }
    }

    /// Works out what the frame needs of each hole to be seen, and its table of bends; how
    /// many there are.
    fn prepare(&mut self, drawn: &mut [Drawn; MOST_HOLES]) -> usize {
        let short = self.width.min(self.height) as f32;
        let across = self.width as usize + self.height as usize + 1;
        let mut n = 0;
        for h in self.holes.iter().flatten().filter(|h| h.host.is_none()) {
            let more = h.bulk - 1.0;
            let pull = (h.pull * (1.0 + 0.35 * more)).min(0.92);
            let reach = short * REACH * (1.0 + 0.2 * more);
            let disc = short * (0.035 + 0.08 * pull.max(0.0)) * h.open * (1.0 + 0.35 * more);
            let table = &mut self.bends[n];
            table.clear();
            let mut far = 0.0f32;
            for r in 0..=across {
                let r = r as f32;
                let near = (-r / reach).exp();
                let k = pull * near;
                // Where the room's edge drawn here really is: out from the hole and turned
                // back against the twist.
                let grow = 1.0 / (1.0 - k).max(0.2);
                let (s, c) = (-k * 2.2).sin_cos();
                table.push([near, c * grow - 1.0, s * grow]);
                if r * (c * grow - 1.0).hypot(s * grow) > TINY {
                    far = far.max(r + 1.0);
                }
            }
            let ring = |bright: f32, wide: f32| (bright, (1.0 - bright) * short * wide);
            let collapse = h.swell.map_or(0.0, |a| {
                let s = a - GROW - HOLD - COLLAPSE;
                if s >= 0.0 {
                    (-s * 3.0).exp()
                } else {
                    0.0
                }
            });
            let burst = h.burst.map_or(0.0, |s| (-s * 1.8).exp());
            let flashes = [ring(collapse, 0.6), ring(burst, 1.1)];
            drawn[n] = Drawn {
                at: h.shown(),
                far: far * far,
                disc: disc.max(0.1),
                flashes,
                bar: h.bar,
                lean: h.lean,
            };
            n += 1;
        }
        n
    }
}

/// What one glowing pixel is made of: how bright, how hot, and the light bar it leans to and
/// how far.
struct Glow {
    a: f32,
    heat: f32,
    bar: [f32; 3],
    lean: f32,
}

/// Lights pixel `(x, y)` with `glow`, tinted by the show's `rgb`.
fn light_up(out: &mut Rgba, (x, y): (u32, u32), glow: &Glow, (rgb, strength): ([f32; 3], f32)) {
    if glow.a <= 0.004 {
        return;
    }
    let hot = tinted(blackbody(glow.heat), rgb, 0.35);
    let colour = std::array::from_fn(|i| hot[i] + (glow.bar[i] - hot[i]) * 0.8 * glow.lean);
    let a = unit(glow.a * strength);
    light::blend(out, i64::from(x), i64::from(y), light::tint(colour, a, 0.0));
}

impl Drawn {
    /// Calls `f` with each pixel of `out` whose distance from the hole is in `from..to`, the
    /// way to it and that distance.
    fn around(
        &self,
        out: &mut Rgba,
        (from, to): (f32, f32),
        mut f: impl FnMut(&mut Rgba, (u32, u32), [f32; 2], f32),
    ) {
        let low = |c: f32| (c - to).max(0.0) as u32;
        let high = |c: f32, most: u32| ((c + to).max(0.0) as u32).saturating_add(1).min(most);
        let (near, far) = (from.max(0.0).powi(2), to.max(0.0).powi(2));
        for y in low(self.at[1])..high(self.at[1], out.height) {
            for x in low(self.at[0])..high(self.at[0], out.width) {
                let v = [x as f32 + 0.5 - self.at[0], y as f32 + 0.5 - self.at[1]];
                let r2 = v[0] * v[0] + v[1] * v[1];
                if r2 >= near && r2 < far {
                    f(out, (x, y), v, r2.sqrt());
                }
            }
        }
    }

    /// Draws the hole itself: black within, its disc round it, and the rings of its flashes.
    fn draw(&self, out: &mut Rgba, spin: f32, short: f32, ink: ([f32; 3], f32)) {
        let horizon = self.disc * 0.6;
        self.around(out, (0.0, horizon), |out, (x, y), _, _| {
            out.set(x, y, [0; 4]);
        });
        self.around(out, (horizon, self.disc * 1.9), |out, at, v, r| {
            let ring = (r - self.disc) / (self.disc * 0.3);
            // Brighter on the side turning toward us.
            let angle = v[1].atan2(v[0]);
            let light = (-ring * ring).exp() * (0.6 + 0.4 * (angle * 3.0 - spin).sin());
            let glow = Glow {
                a: light * (0.75 + 0.25 * (angle - spin * 0.3).cos()),
                heat: 0.75 + 0.25 * light,
                bar: self.bar,
                // White hot at its inner rim, the controller's colour further out.
                lean: self.lean * unit(0.55 + 0.45 * ring),
            };
            light_up(out, at, &glow, ink);
        });
        for (bright, wide) in self.flashes {
            if bright <= 0.01 {
                continue;
            }
            let thick = short * 0.03;
            let band = ((wide - thick * 3.0).max(horizon), wide + thick * 3.0);
            self.around(out, band, |out, at, _, r| {
                let shell = (r - wide) / thick;
                let glow = Glow {
                    a: bright * (-shell * shell).exp(),
                    heat: 1.0,
                    bar: self.bar,
                    lean: 0.0,
                };
                light_up(out, at, &glow, ink);
            });
        }
    }
}

impl BlackHole {
    /// Adds up, at the corners of every cell of the grid, how far the holes in `drawn`
    /// together have moved what is seen there, and how near the nearest of them is.
    fn bend(&mut self, drawn: &[Drawn]) {
        let (across, down) = (
            self.width.div_ceil(CELL) + 1,
            self.height.div_ceil(CELL) + 1,
        );
        self.moved.clear();
        for y in 0..down {
            for x in 0..across {
                let p = [(x * CELL) as f32, (y * CELL) as f32];
                let mut sum = [0.0f32; 3];
                for (d, bends) in drawn.iter().zip(&self.bends) {
                    let v = [p[0] - d.at[0], p[1] - d.at[1]];
                    let r2 = v[0] * v[0] + v[1] * v[1];
                    if r2 > d.far {
                        continue;
                    }
                    let r = r2.sqrt();
                    let i = r as usize;
                    if let (Some(a), Some(b)) = (bends.get(i), bends.get(i + 1)) {
                        let k = r - i as f32;
                        let [near, c, s]: [f32; 3] =
                            std::array::from_fn(|j| a[j] + (b[j] - a[j]) * k);
                        sum[0] += v[0] * c - v[1] * s;
                        sum[1] += v[0] * s + v[1] * c;
                        sum[2] = sum[2].max(near);
                    }
                }
                self.moved.push(sum);
            }
        }
    }

    /// Draws the ghosts of the room's edges where the holes have moved them to: each cell of
    /// the grid whose light came from anywhere near an edge, pixel by pixel.
    fn draw_ghosts(&self, out: &mut Rgba, fields: &RoomFields, ink: ([f32; 3], f32)) {
        let across = self.width.div_ceil(CELL) + 1;
        let size = CELL as f32;
        for cy in 0..self.height.div_ceil(CELL) {
            for cx in 0..across - 1 {
                let i = (cy * across + cx) as usize;
                let j = i + across as usize;
                let corners = [
                    self.moved[i],
                    self.moved[i + 1],
                    self.moved[j],
                    self.moved[j + 1],
                ];
                let mix = |tx: f32, ty: f32| -> [f32; 3] {
                    std::array::from_fn(|k| {
                        let top = corners[0][k] + (corners[1][k] - corners[0][k]) * tx;
                        let bottom = corners[2][k] + (corners[3][k] - corners[2][k]) * tx;
                        top + (bottom - top) * ty
                    })
                };
                let origin = [(cx * CELL) as f32, (cy * CELL) as f32];
                let from = |m: [f32; 3], tx: f32, ty: f32| {
                    [origin[0] + tx * size + m[0], origin[1] + ty * size + m[1]]
                };
                // The distance to the nearest edge changes by no more than a pixel a pixel: a
                // cell whose middle came from further off than that has no edge in it.
                let middle = from(mix(0.5, 0.5), 0.5, 0.5);
                let ways = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
                let wide = ways
                    .iter()
                    .zip(corners)
                    .map(|((tx, ty), m)| gap(from(m, *tx, *ty), middle))
                    .fold(0.0, f32::max);
                if fields.edge_dt.sample(middle[0], middle[1]) > wide + 2.5 {
                    continue;
                }
                for y in cy * CELL..((cy + 1) * CELL).min(self.height) {
                    for x in cx * CELL..((cx + 1) * CELL).min(self.width) {
                        let tx = (x as f32 + 0.5 - origin[0]) / size;
                        let ty = (y as f32 + 0.5 - origin[1]) / size;
                        let m = mix(tx, ty);
                        let moved = (m[0] * m[0] + m[1] * m[1]).sqrt();
                        if moved <= 1.0 {
                            continue;
                        }
                        let q = from(m, tx, ty);
                        let e = fields.edge_dt.sample(q[0], q[1]);
                        if e >= 2.5 {
                            continue;
                        }
                        let faint = unit((moved - 1.0) / 3.0) * (0.45 + 0.55 * m[2]);
                        let glow = Glow {
                            a: (-e * e / 1.2).exp() * faint,
                            heat: 0.3 + 0.6 * m[2],
                            bar: [1.0; 3],
                            lean: 0.0,
                        };
                        light_up(out, (x, y), &glow, ink);
                    }
                }
            }
        }
    }
}

impl Wonder for BlackHole {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        self.advance(drive, drive.step());
        let mut drawn = [Drawn::default(); MOST_HOLES];
        let n = self.prepare(&mut drawn);
        self.bend(&drawn[..n]);
        let ink = (drive.rgb(), drive.strength());
        self.draw_ghosts(out, fields, ink);
        for d in &drawn[..n] {
            d.draw(out, self.clock * 3.0, w.min(h) as f32, ink);
        }
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "black_hole_tests.rs"]
mod tests;
