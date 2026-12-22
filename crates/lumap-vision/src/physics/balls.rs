//! Balls of light and marbles: gravity, restitution and friction against solid cells (the
//! contact normal is the local gradient of the solid field), against each other through a
//! bucket grid, and, for balls, against the frame.
//!
//! Balls launch once the room is set, into cells it leaves open. A marble reads the slope under
//! it over a few cells, so a staircase of edge pixels is a ramp, and it is kept rolling: down a
//! slope, or along a level ledge the way it was heading until it falls off the end.
//!
//! What the show does to them ([`Play`]: lamps that are bumpers, a beat that kicks them, a
//! burst, marbles poured in) comes from `room_fx::Bounce` and `room_fx::MarbleRun`, which also
//! draw them; what they struck is left in `Play::hits` for those to light up.

use super::rng::hash01;
use super::{Grid, Kind, World, DYNAMIC, MAX_BALLS, MAX_MARBLES, STEP};
use crate::room_fx::play_kit::lamp_light;
use crate::room_fx::Lamps;
use lumap_core::geom::Vec2;
use std::f64::consts::{PI, TAU};

/// Gravity as a fraction of the frame height per second squared.
const GRAVITY: f64 = 0.9;
/// Below this speed (fraction of the height per second) a touching ball counts as still.
const STILL_SPEED: f64 = 0.04;
/// How hard a moving shadow shoves what it overlaps, per pixel of overlap per sub-step.
const SHOVE: f64 = 0.5;
/// Rings of cells searched for room when a shadow swallows a ball.
const ESCAPE_RINGS: i64 = 24;
/// Restitution between two balls.
const PAIR_RESTITUTION: f64 = 0.9;
/// Spots tried for a ball's launch before the nearest open cell is taken.
const LAUNCH_TRIES: usize = 24;
/// How far round a marble the slope is read, in radii.
const SLOPE_REACH: f64 = 2.5;
/// A surface leaning less than this (the sine of its angle) counts as level.
const LEVEL: f64 = 0.05;
/// The pace a marble is kept rolling at, as a fraction of the frame height per second.
const ROLL: f64 = 0.10;
/// How hard a slow marble is pushed along, as a fraction of the frame height per second squared.
const ROLL_PUSH: f64 = 0.6;
/// How far inside the frame a ball's walls and floor are, as a share of its shorter side: a
/// room effect fades out before the very border, and a bounce should be seen.
const INSET: f64 = 0.05;
/// A ball that leaves a floor slower than this (fraction of the height per second) is thrown up
/// again at [`THROW`], so none ever lies in a heap.
const WEAK: f64 = 0.62;
const THROW: (f64, f64) = (0.8, 1.15);
/// The slowest strike that counts as one, as a fraction of the frame height per second.
const STRIKE: f64 = 0.16;
/// The least time between two strikes of one ball, in seconds.
const STRIKE_GAP: f64 = 0.12;
/// The most strikes kept for one frame.
const MOST_HITS: usize = 48;
/// How big a lamp's bumper is, as a fraction of the frame height, how far it draws balls in,
/// how hard, and the slowest it throws one off.
pub(crate) const BUMPER: f64 = 0.055;
const DRAW_IN: f64 = 0.45;
const DRAW_PULL: f64 = 0.7;
const BUMP: f64 = 0.95;
/// How long a ball keeps a lamp's colour, in seconds.
const LENT: f64 = 9.0;
/// Seconds between two marbles of a pour.
const POUR_GAP: f64 = 0.11;

/// How one kind of ball behaves.
#[derive(Debug, Clone, Copy)]
pub(super) struct Feel {
    restitution: f64,
    /// Share of the sliding speed kept per contact sub-step.
    grip: f64,
    /// Air drag per second.
    drag: f64,
    count: usize,
    /// Radius as a fraction of the frame height.
    radius: f64,
    /// Whether the frame's sides are walls.
    walls: bool,
    /// Seconds still before a ball is kicked or a marble starts again.
    patience: f64,
    /// Whether it rolls: reads smoothed slopes and is nudged along what holds it up.
    rolls: bool,
}

const BOUNCE: Feel = Feel {
    restitution: 0.9,
    grip: 0.998,
    drag: 0.03,
    count: 14,
    radius: 0.03,
    walls: true,
    patience: 1.2,
    rolls: false,
};

const MARBLE: Feel = Feel {
    restitution: 0.2,
    grip: 0.9995,
    drag: 0.02,
    count: 14,
    radius: 0.021,
    walls: false,
    patience: 3.0,
    rolls: true,
};

pub(super) fn feel(kind: Kind) -> Feel {
    match kind {
        Kind::Marble => MARBLE,
        Kind::Snow | Kind::Bounce => BOUNCE,
    }
}

/// A ball's radius in pixels for a frame `height` pixels tall.
pub(super) fn radius(feel: Feel, height: u32) -> f64 {
    (feel.radius * f64::from(height)).max(2.5)
}

/// Something a ball or marble struck.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hit {
    /// Where it touched, and which way out is.
    pub(crate) at: Vec2,
    pub(crate) out: Vec2,
    /// How hard, as a fraction of the frame height per second.
    pub(crate) speed: f64,
    /// Which of the family of colours the ball is, or the lamp's it carries.
    pub(crate) tone: f32,
    pub(crate) lent: Option<[f32; 3]>,
    /// The number of the lamp it struck.
    pub(crate) lamp: Option<u8>,
}

/// Marbles on their way in, one after another from the same place.
#[derive(Debug, Clone, Copy)]
struct Pour {
    left: usize,
    wait: f64,
    at: Vec2,
    v: Vec2,
    lent: Option<[f32; 3]>,
}

/// What the show does to the balls, and what they did.
#[derive(Debug, Clone, Default)]
pub(crate) struct Play {
    /// The lamps: bumpers for the balls of light.
    pub(crate) lamps: Lamps,
    /// Where the balls of light are being drawn together, through everything.
    pub(crate) gather: Option<Vec2>,
    /// Music plays: a slow ball waits for the beat to throw it up.
    pub(crate) dancing: bool,
    /// Columns with something under them to land on, in pixels, for the marbles.
    pub(crate) drops: Vec<f64>,
    /// What was struck since the drawer last cleared it.
    pub(crate) hits: Vec<Hit>,
    pours: Vec<Pour>,
    born: u32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ball {
    pub(crate) p: Vec2,
    pub(crate) v: Vec2,
    pub(crate) r: f64,
    /// Which it is, counted from the first: what its size and colour come from.
    pub(crate) id: u32,
    /// Where in the family of colours it is, -1 to 1.
    pub(crate) tone: f32,
    /// The lamp's colour it carries, and for how many seconds more.
    pub(crate) lent: Option<[f32; 3]>,
    pub(crate) lent_for: f64,
    /// How flat its last strike has pressed it, 1 dying away, and against what.
    pub(crate) squash: f64,
    pub(crate) flat: Vec2,
    /// How far it has rolled, in radians.
    pub(crate) turn: f64,
    /// Seconds since it touched anything.
    pub(crate) since: f64,
    /// Where it was when last drawn.
    pub(crate) drawn: Vec2,
    /// How hard and against what it struck this sub-step.
    struck: f64,
    way: Vec2,
    cool: f64,
    /// Poured in: it leaves for good instead of starting again.
    guest: bool,
    gone: bool,
    /// Seconds spent still and touching something (a marble: without getting anywhere).
    pub(super) still: f64,
    pub(super) phase: f64,
    /// Where a marble last got somewhere: it starts again when it stays near it too long.
    anchor: Vec2,
}

impl Ball {
    /// Notes that it ran into something facing `out` at `speed` pixels a second.
    fn strike(&mut self, out: Vec2, speed: f64) {
        if speed > self.struck {
            self.struck = speed;
            self.way = out;
        }
    }
}

/// A uniform grid of linked lists over the balls, rebuilt every sub-step without allocating.
#[derive(Debug, Clone)]
pub(super) struct Buckets {
    size: f64,
    w: usize,
    h: usize,
    heads: Vec<i32>,
    next: Vec<i32>,
}

impl Buckets {
    pub(super) fn new(width: u32, height: u32, size: f64, cap: usize) -> Self {
        let size = size.max(1.0);
        let w = (f64::from(width) / size).ceil().max(1.0) as usize;
        let h = (f64::from(height) / size).ceil().max(1.0) as usize;
        Self {
            size,
            w,
            h,
            heads: vec![-1; w * h],
            next: vec![-1; cap],
        }
    }

    fn cell(&self, p: Vec2) -> (usize, usize) {
        let c = |v: f64, n: usize| ((v / self.size).floor().max(0.0) as usize).min(n - 1);
        (c(p.x, self.w), c(p.y, self.h))
    }

    fn rebuild(&mut self, balls: &[Ball]) {
        self.heads.fill(-1);
        for (i, b) in balls.iter().enumerate().take(self.next.len()) {
            let (x, y) = self.cell(b.p);
            let head = &mut self.heads[y * self.w + x];
            self.next[i] = *head;
            *head = i as i32;
        }
    }
}

/// Overlap of a disc with solid cells.
struct Contact {
    /// Sum of the push directions weighted by penetration: the solid field's local gradient.
    push: Vec2,
    depth: f64,
    dynamic: bool,
}

fn contact(grid: &Grid, p: Vec2, r: f64) -> Option<Contact> {
    let c = grid.cell;
    let (cx0, cx1) = (
        ((p.x - r) / c).floor() as i64,
        ((p.x + r) / c).floor() as i64,
    );
    let (cy0, cy1) = (
        ((p.y - r) / c).floor() as i64,
        ((p.y + r) / c).floor() as i64,
    );
    let mut found: Option<Contact> = None;
    for cy in cy0..=cy1 {
        for cx in cx0..=cx1 {
            let s = grid.solid_at(cx, cy);
            if s == 0 {
                continue;
            }
            let (lx, ly) = (cx as f64 * c, cy as f64 * c);
            let q = Vec2::new(p.x.clamp(lx, lx + c), p.y.clamp(ly, ly + c));
            let d = p - q;
            let dist = d.length();
            if dist >= r {
                continue;
            }
            let dir = if dist > 1e-9 {
                d * (1.0 / dist)
            } else {
                let e = p - Vec2::new(lx + c * 0.5, ly + c * 0.5);
                let len = e.length();
                if len > 1e-9 {
                    e * (1.0 / len)
                } else {
                    Vec2::new(0.0, -1.0)
                }
            };
            let k = found.get_or_insert(Contact {
                push: Vec2::ZERO,
                depth: 0.0,
                dynamic: false,
            });
            k.push = k.push + dir * (r - dist);
            k.depth = k.depth.max(r - dist);
            k.dynamic |= s & DYNAMIC != 0;
        }
    }
    found
}

/// Which way the solid cells within `reach` of `p` face, as a unit vector pointing away from
/// them: the solid field's gradient over a neighbourhood, so one stair of pixels does not turn it.
pub(super) fn slope(grid: &Grid, p: Vec2, reach: f64) -> Option<Vec2> {
    let c = grid.cell;
    let (cx0, cx1) = (
        ((p.x - reach) / c).floor() as i64,
        ((p.x + reach) / c).floor() as i64,
    );
    let (cy0, cy1) = (
        ((p.y - reach) / c).floor() as i64,
        ((p.y + reach) / c).floor() as i64,
    );
    let mut away = Vec2::ZERO;
    for cy in cy0..=cy1 {
        for cx in cx0..=cx1 {
            if grid.solid_at(cx, cy) == 0 {
                continue;
            }
            let d = p - Vec2::new(grid.centre(cx), grid.centre(cy));
            let dist = d.length();
            if dist >= reach || dist < 1e-9 {
                continue;
            }
            away = away + d * ((1.0 - dist / reach) / dist);
        }
    }
    let len = away.length();
    (len > 1e-9).then(|| away * (1.0 / len))
}

/// Keeps a marble that something holds up rolling: down a slope, or along a level ledge the way
/// it was heading (its phase picks a side when it has none), up to a walking pace. `n` is the
/// unit normal of what it rests on and `h` the frame height.
pub(super) fn roll(b: &mut Ball, n: Vec2, h: f64) {
    if n.y > -0.3 {
        // A wall or a ceiling: nothing to roll along.
        return;
    }
    // Along the surface, pointing right; its `y` is the sine of the lean (positive: downhill).
    let along = Vec2::new(-n.y, n.x);
    let heading = b.v.dot(along);
    let dir = if along.y.abs() > LEVEL {
        along.y.signum()
    } else if heading.abs() > 1e-6 {
        heading.signum()
    } else if b.phase < PI {
        -1.0
    } else {
        1.0
    };
    if heading * dir < ROLL * h {
        b.v = b.v + along * (dir * ROLL_PUSH * h * STEP);
    }
}

/// The centre of the nearest open cell to `p`, searching outward ring by ring.
fn escape(grid: &Grid, p: Vec2) -> Option<Vec2> {
    let (cx, cy) = ((p.x / grid.cell).floor() as i64, grid.row(p.y));
    for ring in 1..=ESCAPE_RINGS {
        let mut best: Option<(f64, Vec2)> = None;
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dy.abs()) != ring {
                    continue;
                }
                let (x, y) = (cx + dx, cy + dy);
                if grid.index(x, y).is_none() || grid.solid_at(x, y) != 0 {
                    continue;
                }
                let c = Vec2::new(grid.centre(x), grid.centre(y));
                let d = c.distance(p);
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, c));
                }
            }
        }
        if let Some((_, c)) = best {
            return Some(c);
        }
    }
    None
}

impl World {
    pub(super) fn new_ball(&mut self, p: Vec2, v: Vec2) -> Ball {
        let id = self.play.born;
        self.play.born = id.wrapping_add(1);
        let of = |salt: u64| hash01(u64::from(id), salt);
        // Balls of light come in sizes; marbles nearly match.
        let size = match self.kind {
            Kind::Marble => 0.88 + 0.24 * of(1),
            Kind::Bounce | Kind::Snow => 0.68 + 0.62 * of(1),
        };
        Ball {
            p,
            v,
            r: radius(feel(self.kind), self.height) * size,
            id,
            tone: (2.0 * (f64::from(id) * 0.618_034 + 0.1).fract() - 1.0) as f32,
            lent: None,
            lent_for: 0.0,
            squash: 0.0,
            flat: Vec2::new(0.0, -1.0),
            turn: TAU * of(2),
            since: f64::INFINITY,
            drawn: p,
            struck: 0.0,
            way: Vec2::new(0.0, -1.0),
            cool: 0.0,
            guest: false,
            gone: false,
            still: 0.0,
            phase: self.rng.range(0.0, TAU),
            anchor: p,
        }
    }

    /// The balls and marbles there are.
    pub(crate) fn balls(&self) -> &[Ball] {
        &self.balls
    }

    /// The same, to note where each was drawn.
    pub(crate) fn balls_mut(&mut self) -> &mut [Ball] {
        &mut self.balls
    }

    /// What the show does to them.
    pub(crate) fn play_mut(&mut self) -> &mut Play {
        &mut self.play
    }

    /// What they struck since the last [`Self::forget_hits`].
    pub(crate) fn hits(&self) -> &[Hit] {
        &self.play.hits
    }

    pub(crate) fn forget_hits(&mut self) {
        self.play.hits.clear();
    }

    /// A beat, `size` 0 to 1 big: throws up the balls that are down, and hops the marbles that
    /// are rolling.
    pub(crate) fn kick(&mut self, size: f64) {
        let h = f64::from(self.height);
        let size = size.clamp(0.0, 1.0);
        for i in 0..self.balls.len() {
            let (up, aside) = (self.rng.unit(), self.rng.range(-0.3, 0.3));
            let b = &mut self.balls[i];
            if self.kind == Kind::Marble {
                if b.since < 0.1 {
                    b.v.y -= (0.12 + 0.2 * size) * (0.6 + 0.4 * up) * h;
                    b.squash = 0.6;
                }
            } else if b.since < 0.3 || b.v.length() < 0.35 * h {
                b.v = Vec2::new(
                    b.v.x * 0.6 + aside * h,
                    -(0.62 + 0.3 * size + 0.3 * up) * h,
                );
                b.still = 0.0;
                b.squash = 1.0;
                b.flat = Vec2::new(0.0, -1.0);
            }
        }
    }

    /// Pushes everything within `reach` pixels of `at` away from it, `speed` at its middle.
    pub(crate) fn shove(&mut self, at: Vec2, speed: f64, reach: f64) {
        for b in &mut self.balls {
            let d = b.p - at;
            let far = d.length();
            if far < reach && far > 1e-6 {
                b.v = b.v + d * (speed * (1.0 - far / reach) / far);
            }
        }
    }

    /// Throws every ball out from `at`, each its own way.
    pub(crate) fn burst(&mut self, at: Vec2) {
        let h = f64::from(self.height);
        let n = self.balls.len().max(1) as f64;
        let turn = self.rng.range(0.0, TAU);
        for i in 0..self.balls.len() {
            let speed = self.rng.range(0.95, 1.5) * h;
            let a = turn + TAU * i as f64 / n;
            let way = Vec2::new(a.cos(), a.sin() * 0.9 - 0.25);
            let b = &mut self.balls[i];
            b.p = at + way * b.r;
            b.v = way * speed;
            b.still = 0.0;
        }
    }

    /// Pours `n` marbles in at `at`, one after another, heading `v`; in a lamp's colour, or
    /// the family's.
    pub(crate) fn pour(&mut self, n: usize, at: Vec2, v: Vec2, lent: Option<[f32; 3]>) {
        if self.play.pours.len() < 24 {
            self.play.pours.push(Pour {
                left: n,
                wait: 0.0,
                at,
                v,
                lent,
            });
        }
    }

    fn step_pours(&mut self) {
        let h = f64::from(self.height);
        for i in 0..self.play.pours.len() {
            let pour = &mut self.play.pours[i];
            pour.wait -= STEP;
            if pour.wait > 0.0 || pour.left == 0 {
                continue;
            }
            pour.left -= 1;
            pour.wait = POUR_GAP;
            let pour = *pour;
            if self.balls.len() >= MAX_MARBLES {
                continue;
            }
            let v = pour.v + Vec2::new(self.rng.range(-0.07, 0.07), self.rng.range(-0.05, 0.05)) * h;
            let mut b = self.new_ball(pour.at, v);
            b.guest = true;
            b.lent = pour.lent;
            b.lent_for = f64::INFINITY;
            self.balls.push(b);
        }
        self.play.pours.retain(|p| p.left > 0);
    }

    /// Puts the balls of light in the air, each where the room and the shadows leave it room:
    /// a ball that started inside an edge would be thrown out of it at full speed.
    pub(super) fn launch_balls(&mut self) {
        self.launched = true;
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        let r = radius(BOUNCE, self.height);
        for _ in 0..BOUNCE.count.min(MAX_BALLS) {
            let mut p = Vec2::new(w * 0.5, h * 0.3);
            for _ in 0..LAUNCH_TRIES {
                p = Vec2::new(
                    self.rng.range(r, (w - r).max(r)),
                    self.rng.range(r, (h * 0.6).max(r)),
                );
                if contact(&self.grid, p, r * 1.5).is_none() {
                    break;
                }
            }
            if contact(&self.grid, p, r).is_some() {
                p = escape(&self.grid, p).unwrap_or(p);
            }
            let v = Vec2::new(self.rng.range(-0.4, 0.4) * h, self.rng.range(-0.3, 0.1) * h);
            let ball = self.new_ball(p, v);
            self.balls.push(ball);
        }
    }

    /// A marble dropped in at the top somewhere across the middle of the frame.
    fn drop_marble(&mut self) -> Ball {
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        let r = radius(MARBLE, self.height);
        let any = self.rng.range(0.1, 0.9);
        let x = if self.play.drops.is_empty() {
            any * w
        } else {
            self.play.drops[(any * self.play.drops.len() as f64) as usize]
        };
        let p = Vec2::new(x, -r * 2.0);
        let v = Vec2::new(self.rng.range(-0.05, 0.05) * h, 0.0);
        self.new_ball(p, v)
    }

    pub(super) fn step_balls(&mut self) {
        let feel = feel(self.kind);
        if self.kind == Kind::Marble {
            self.spawn_debt += STEP / 0.6;
            if self.spawn_debt >= 1.0 {
                self.spawn_debt -= 1.0;
                if self.balls.len() < feel.count.min(MAX_MARBLES) {
                    let m = self.drop_marble();
                    self.balls.push(m);
                }
            }
        }
        if self.kind == Kind::Marble {
            self.step_pours();
        }
        for i in 0..self.balls.len() {
            let mut b = self.balls[i];
            if let Some(to) = self.play.gather {
                self.draw_together(&mut b, to);
                self.balls[i] = b;
                continue;
            }
            let touching = self.move_ball(&mut b, feel);
            b.since = if touching { 0.0 } else { b.since + STEP };
            b.turn += b.v.x * STEP / b.r;
            b.squash *= 1.0 - STEP / 0.09;
            b.lent_for -= STEP;
            if b.lent_for <= 0.0 {
                b.lent = None;
            }
            if self.kind == Kind::Bounce {
                self.bumpers(&mut b);
                self.spring(&mut b);
            }
            self.note_strike(&mut b);
            self.balls[i] = self.settle_ball(b, touching, feel);
        }
        self.balls.retain(|b| !b.gone);
        if self.play.gather.is_none() {
            self.collide_balls();
        }
    }

    /// Winds a ball in toward `to`, round and round, faster the nearer.
    fn draw_together(&self, b: &mut Ball, to: Vec2) {
        let h = f64::from(self.height);
        let d = to - b.p;
        let far = d.length();
        let round = Vec2::new(-d.y, d.x);
        let want = d * 4.5 + round * 3.2;
        let k = (STEP * 9.0).min(1.0);
        b.v = b.v + (want - b.v) * k;
        let speed = b.v.length();
        if speed > 3.0 * h {
            b.v = b.v * (3.0 * h / speed);
        }
        b.p = b.p + b.v * STEP;
        b.since = f64::INFINITY;
        if far < b.r {
            b.p = to + (b.p - to) * 0.9;
        }
    }

    /// Lamps draw balls in, throw them off and lend them their colour.
    fn bumpers(&mut self, b: &mut Ball) {
        let h = f64::from(self.height);
        let lamps = self.play.lamps;
        for lamp in lamps.iter() {
            let at = Vec2::new(f64::from(lamp.pos[0]), f64::from(lamp.pos[1]));
            let d = b.p - at;
            let far = d.length().max(1e-6);
            let out = d * (1.0 / far);
            let touch = BUMPER * h + b.r;
            if far >= touch {
                if far < DRAW_IN * h {
                    b.v = b.v - out * (DRAW_PULL * h * STEP);
                }
                continue;
            }
            b.p = at + out * touch;
            let toward = -b.v.dot(out);
            if toward > 0.0 {
                b.v = b.v + out * (toward + (toward * 1.05).max(BUMP * h));
            }
            b.squash = 1.0;
            b.flat = out;
            b.cool = STRIKE_GAP;
            b.lent = Some(lamp_light(lamp.rgb));
            b.lent_for = LENT;
            self.push_hit(Hit {
                at: at + out * (BUMPER * h),
                out,
                speed: (toward / h).max(BUMP),
                tone: b.tone,
                lent: b.lent,
                lamp: Some(lamp.number),
            });
        }
    }

    /// Throws a ball that has run out of bounce up off its floor again: at once, or on the
    /// beat while there is one.
    fn spring(&mut self, b: &mut Ball) {
        let h = f64::from(self.height);
        if b.struck <= 0.0 || b.way.y > -0.5 || self.play.dancing || -b.v.y >= WEAK * h {
            return;
        }
        b.v.y = -self.rng.range(THROW.0, THROW.1) * h;
        b.v.x += self.rng.range(-0.25, 0.25) * h;
        b.struck = b.struck.max(WEAK * h);
    }

    /// Keeps a strike hard enough to see for the drawer.
    fn note_strike(&mut self, b: &mut Ball) {
        let h = f64::from(self.height);
        b.cool -= STEP;
        let speed = std::mem::take(&mut b.struck) / h;
        if speed < STRIKE || b.cool > 0.0 {
            return;
        }
        b.cool = STRIKE_GAP;
        b.squash = (speed * 1.2).min(1.0);
        b.flat = b.way;
        self.push_hit(Hit {
            at: b.p - b.way * b.r,
            out: b.way,
            speed,
            tone: b.tone,
            lent: b.lent,
            lamp: None,
        });
    }

    fn push_hit(&mut self, hit: Hit) {
        if self.play.hits.len() < MOST_HITS {
            self.play.hits.push(hit);
        }
    }

    /// Integrates one ball and resolves it against the frame and solids; true when it touches.
    pub(super) fn move_ball(&self, b: &mut Ball, feel: Feel) -> bool {
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        b.v.y += GRAVITY * h * STEP;
        b.v = b.v * (1.0 - feel.drag * STEP);
        let top = 0.5 * b.r / STEP;
        let speed = b.v.length();
        if speed > top {
            b.v = b.v * (top / speed);
        }
        b.p = b.p + b.v * STEP;
        let mut touching = false;
        if feel.walls {
            let e = feel.restitution;
            let edge = b.r + INSET * w.min(h);
            if b.p.x < edge {
                b.strike(Vec2::new(1.0, 0.0), -b.v.x);
                b.p.x = edge;
                b.v.x = b.v.x.abs() * e;
            } else if b.p.x > w - edge {
                b.strike(Vec2::new(-1.0, 0.0), b.v.x);
                b.p.x = w - edge;
                b.v.x = -b.v.x.abs() * e;
            }
            if b.p.y < edge {
                b.strike(Vec2::new(0.0, 1.0), -b.v.y);
                b.p.y = edge;
                b.v.y = b.v.y.abs() * e;
            } else if b.p.y > h - edge {
                b.strike(Vec2::new(0.0, -1.0), b.v.y);
                b.p.y = h - edge;
                b.v.y = -b.v.y.abs() * e;
                touching = true;
            }
        }
        let g = &self.grid;
        let inside = g.solid_at((b.p.x / g.cell).floor() as i64, g.row(b.p.y));
        if inside != 0 {
            // Swallowed: pop out to open space. A shadow that moved over it shoves it out; an
            // edge it slipped into only lets it go, without the kick.
            if let Some(to) = escape(g, b.p) {
                if inside & DYNAMIC != 0 {
                    let d = to - b.p;
                    let len = d.length().max(1e-9);
                    b.v = d * ((len / STEP * SHOVE).min(h) / len);
                } else {
                    b.v = b.v * 0.5;
                }
                b.p = to;
            }
            return true;
        }
        let mut held: Option<Vec2> = None;
        for _ in 0..3 {
            let Some(c) = contact(g, b.p, b.r) else {
                break;
            };
            touching = true;
            let len = c.push.length();
            let mut n = if len > 1e-9 {
                c.push * (1.0 / len)
            } else {
                Vec2::new(0.0, -1.0)
            };
            b.p = b.p + n * c.depth;
            if feel.rolls {
                // The slope over a few cells, so a staircase of pixels is a ramp, not steps.
                if let Some(smooth) = slope(g, b.p, b.r * SLOPE_REACH).filter(|s| s.dot(n) > 0.0) {
                    n = smooth;
                }
            }
            let vn = b.v.dot(n);
            if vn < 0.0 {
                b.strike(n, -vn);
                let slide = b.v - n * vn;
                b.v = slide * feel.grip - n * (vn * feel.restitution);
            }
            if c.dynamic {
                b.v = b.v + n * (c.depth / STEP * SHOVE).min(0.8 * h);
            }
            held = Some(n);
        }
        if let (true, Some(n)) = (feel.rolls, held) {
            roll(b, n, h);
        }
        touching
    }

    /// Kicks still balls back into the air and starts lost or still marbles again.
    fn settle_ball(&mut self, mut b: Ball, touching: bool, feel: Feel) -> Ball {
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        match self.kind {
            Kind::Marble => {
                // A marble is kept rolling, so it is stuck when it gets nowhere, not when it
                // is slow: caught in a cup, or between two others.
                if b.p.distance(b.anchor) > b.r * 2.0 {
                    b.anchor = b.p;
                    b.still = 0.0;
                } else {
                    b.still += STEP;
                }
                let gone = b.p.y - b.r > h || b.p.x + b.r < 0.0 || b.p.x - b.r > w;
                let stuck = b.still > feel.patience;
                if stuck && !gone {
                    // It goes with a pop.
                    self.push_hit(Hit {
                        at: b.p,
                        out: Vec2::new(0.0, -1.0),
                        speed: 0.5,
                        tone: b.tone,
                        lent: b.lent,
                        lamp: None,
                    });
                }
                if b.guest && (gone || stuck) {
                    b.gone = true;
                } else if gone || stuck {
                    return self.drop_marble();
                }
            }
            Kind::Bounce | Kind::Snow => {
                let slow = b.v.length() < STILL_SPEED * h;
                b.still = if slow && touching {
                    b.still + STEP
                } else {
                    0.0
                };
                if b.still > feel.patience {
                    b.v = Vec2::new(
                        self.rng.range(-0.35, 0.35) * h,
                        -self.rng.range(0.7, 1.05) * h,
                    );
                    b.still = 0.0;
                }
            }
        }
        b
    }

    fn collide_balls(&mut self) {
        self.buckets.rebuild(&self.balls);
        let (bw, bh) = (self.buckets.w, self.buckets.h);
        for i in 0..self.balls.len().min(self.buckets.next.len()) {
            let (x, y) = self.buckets.cell(self.balls[i].p);
            for ny in y.saturating_sub(1)..=(y + 1).min(bh - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(bw - 1) {
                    let mut j = self.buckets.heads[ny * bw + nx];
                    while j >= 0 {
                        let ju = j as usize;
                        if ju > i {
                            self.resolve_pair(i, ju);
                        }
                        j = self.buckets.next[ju];
                    }
                }
            }
        }
    }

    fn resolve_pair(&mut self, i: usize, j: usize) {
        let (a, b) = (self.balls[i], self.balls[j]);
        let d = b.p - a.p;
        let reach = a.r + b.r;
        let dist2 = d.dot(d);
        if dist2 >= reach * reach {
            return;
        }
        let dist = dist2.sqrt();
        let n = if dist > 1e-9 {
            d * (1.0 / dist)
        } else {
            Vec2::new(1.0, 0.0)
        };
        let half = (reach - dist) * 0.5;
        self.balls[i].p = a.p - n * half;
        self.balls[j].p = b.p + n * half;
        let closing = (b.v - a.v).dot(n);
        if closing < 0.0 {
            let k = -(1.0 + PAIR_RESTITUTION) * closing * 0.5;
            self.balls[i].v = a.v - n * k;
            self.balls[j].v = b.v + n * k;
        }
    }
}
