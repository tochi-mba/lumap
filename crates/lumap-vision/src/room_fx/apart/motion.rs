//! How the points of The room comes apart move: slow curls of flow in two depths, the push of
//! a beat, a wind, a doorway that swallows, sand that slides along the shelves and heaps up on
//! the floor, a controller's pull, the shapes they are gathered into, and the way home, which
//! ends on the very place each came from.

#![allow(clippy::unused_self)]
use super::points::{cloud, Point, State};
use super::story::{Act, Shape, Story, Way};
use crate::image::Gray;
use crate::room_fields::Rail;
use crate::room_fx::nature::{away, share};
use crate::room_fx::MAX_LAMPS;
use std::f32::consts::{PI, TAU};

/// The heaps of sand along the floor, and the most shelves sand slides on.
const HEAPS: usize = 96;
const SHELVES: usize = 12;

/// The flow of the air: a coarse grid of speeds, near the wall and out in front of it.
#[derive(Debug, Clone, Default)]
pub(super) struct Flow {
    cols: usize,
    rows: usize,
    cell: f32,
    back: Vec<[f32; 2]>,
    front: Vec<[f32; 2]>,
    /// The push of people's shadows.
    people: Vec<[f32; 2]>,
    crowded: bool,
    lift: Vec<f32>,
    /// How far each place is from the nearest strand, as a push toward it.
    strand: Vec<[f32; 2]>,
    /// The colour that lies there, 0 to 1.
    hue: Vec<[f32; 2]>,
}

impl Flow {
    pub(super) fn new(w: f32, h: f32) -> Self {
        let cell = (h / 18.0).max(1.0);
        let (cols, rows) = ((w / cell) as usize + 2, (h / cell) as usize + 2);
        let n = cols * rows;
        Self {
            cols,
            rows,
            cell,
            back: vec![[0.0; 2]; n],
            front: vec![[0.0; 2]; n],
            people: vec![[0.0; 2]; n],
            crowded: false,
            lift: vec![0.0; (cols + 2) * (rows + 2)],
            strand: vec![[0.0; 2]; n],
            hue: vec![[0.0; 2]; n],
        }
    }

    /// The flow at `t` seconds of the round `seed` makes: speeds of about 1.
    fn stir(&mut self, t: f32, seed: u64) {
        for (front, scale, pace) in [(false, 0.17, 0.10), (true, 0.115, 0.16)] {
            let seed = seed ^ u64::from(front);
            let (wide, across) = (self.cols + 2, self.cols);
            for (i, v) in self.lift.iter_mut().enumerate() {
                let (x, y) = ((i % wide) as f32 * scale, (i / wide) as f32 * scale);
                // Two sheets of noise slide past each other, so the curls form and dissolve.
                let a = cloud(x + t * pace, y - t * pace * 0.6, seed);
                let b = cloud(x - t * pace * 0.7, y + t * pace, seed ^ 0xB0);
                let c = cloud(x * 2.3 - t * pace, y * 2.3 + t * pace * 1.3, seed ^ 0xC0);
                *v = a + b + c * 0.28;
            }
            let k = 1.0 / (2.0 * scale);
            let lift = &self.lift;
            let into = if front {
                &mut self.front
            } else {
                &mut self.back
            };
            for (i, v) in into.iter_mut().enumerate() {
                let at = (i / across + 1) * wide + i % across + 1;
                *v = [
                    (lift[at + wide] - lift[at - wide]) * k,
                    (lift[at - 1] - lift[at + 1]) * k,
                ];
            }
            if !front {
                // Along lines of even height the flow runs beside itself: drawn onto a few of
                // them, the points are strands of silk and not a fog.
                for (i, v) in self.strand.iter_mut().enumerate() {
                    let at = (i / across + 1) * wide + i % across + 1;
                    let up = lift[at] * 4.5;
                    let off = up.round() - up;
                    let (gx, gy) = (
                        lift[at + 1] - lift[at - 1],
                        lift[at + wide] - lift[at - wide],
                    );
                    let steep = gx.hypot(gy).max(0.02);
                    *v = [gx / steep * off * 2.0, gy / steep * off * 2.0];
                    let (x, y) = ((i % across) as f32 * 0.13, (i / across) as f32 * 0.13);
                    let hue = cloud(x + t * 0.06, y - t * 0.05, seed ^ 0xE0);
                    self.hue[i] = [share((hue - 0.2) / 0.6), 0.0];
                }
            }
        }
    }

    /// Feels where people's shadows are.
    fn feel(&mut self, people: Option<&Gray>) {
        self.crowded = people.is_some();
        let Some(mask) = people else {
            return;
        };
        for (i, v) in self.people.iter_mut().enumerate() {
            let at = [
                (i % self.cols) as f32 * self.cell,
                (i / self.cols) as f32 * self.cell,
            ];
            *v = away(mask, at, self.cell * 1.5).unwrap_or([0.0; 2]);
        }
    }

    fn at(&self, grid: &[[f32; 2]], x: f32, y: f32) -> [f32; 2] {
        let gx = (x / self.cell).clamp(0.0, self.cols as f32 - 1.001);
        let gy = (y / self.cell).clamp(0.0, self.rows as f32 - 1.001);
        let (i, j) = (gx as usize, gy as usize);
        let (u, v) = (gx - i as f32, gy - j as f32);
        let k = j * self.cols + i;
        let (a, b, c, d) = (
            grid[k],
            grid[k + 1],
            grid[k + self.cols],
            grid[k + self.cols + 1],
        );
        std::array::from_fn(|n| {
            let top = a[n] + (b[n] - a[n]) * u;
            top + (c[n] + (d[n] - c[n]) * u - top) * v
        })
    }
}

/// One controller as the points feel it.
#[derive(Debug, Clone, Copy, Default)]
struct Hold {
    at: [f32; 2],
    rgb: [f32; 3],
    /// How hard its trigger pulls, 0 to 1.
    pull: f32,
    /// It throws everything off this tick, this hard.
    blast: f32,
}

/// What is outside the points: the frame, the room's things and who is in it.
#[derive(Debug, Clone)]
pub(super) struct World {
    pub w: f32,
    pub h: f32,
    pub flow: Flow,
    shelves: Vec<Rail>,
    /// Where the points are swallowed, and how wide it is, when the room has such a place.
    pub door: Option<([f32; 2], f32)>,
    heaps: [f32; HEAPS],
    holds: [Hold; MAX_LAMPS],
    held: usize,
    /// How hard each controller pulled a tick ago, by its number.
    pulled: [f32; MAX_LAMPS],
    shook: [f32; MAX_LAMPS],
    /// The points that landed near each this tick.
    pub landed: [u32; MAX_LAMPS],
}

/// One tick's worth of what drives the points.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tick<'a> {
    /// Seconds into the round, and seconds this tick takes.
    pub now: f32,
    pub dt: f32,
    /// How wild, 0 to 1.
    pub wild: f32,
    /// How loud, and the push of a beat that lands on this tick (0 when none does).
    pub loud: f32,
    pub kick: f32,
    pub people: Option<&'a Gray>,
    /// How long the shape is held before it falls in on itself.
    pub hold: f32,
}

impl World {
    pub(super) fn new(size: (u32, u32), shelves: &[Rail], door: Option<([f32; 2], f32)>) -> Self {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let long = |r: &&Rail| r.is_level() && r.length() > w * 0.04;
        Self {
            w,
            h,
            flow: Flow::new(w, h),
            shelves: shelves
                .iter()
                .filter(long)
                .take(SHELVES)
                .map(|r| {
                    if r.a[0] <= r.b[0] {
                        *r
                    } else {
                        Rail {
                            a: r.b,
                            b: r.a,
                            ..*r
                        }
                    }
                })
                .collect(),
            door,
            heaps: [0.0; HEAPS],
            holds: [Hold::default(); MAX_LAMPS],
            held: 0,
            pulled: [0.0; MAX_LAMPS],
            shook: [0.0; MAX_LAMPS],
            landed: [0; MAX_LAMPS],
        }
    }

    pub(super) fn has_shelves(&self) -> bool {
        !self.shelves.is_empty()
    }

    /// Takes in where the controllers are and what they do.
    pub(super) fn hear(&mut self, lamps: &crate::room_fx::Lamps) {
        self.held = 0;
        for lamp in lamps.iter() {
            let pull = share(lamp.held).max(share(lamp.trigger));
            let slot = usize::from(lamp.number) % MAX_LAMPS;
            let was = self.pulled[slot];
            // Let go of after a pull, or shaken: it throws, once.
            let let_go = was > 0.55 && pull <= 0.55;
            let shake = share(lamp.shake);
            let shaken = shake > 0.5 && self.shook[slot] <= 0.5;
            (self.pulled[slot], self.shook[slot]) = (pull, shake);
            self.holds[self.held] = Hold {
                at: lamp.pos,
                rgb: lamp.rgb.map(share),
                pull,
                blast: match (shaken, let_go) {
                    (true, _) => 1.0,
                    (_, true) => 0.75,
                    _ => 0.0,
                },
            };
            self.held += 1;
        }
    }

    /// Empties the floor and works out the air for this tick.
    pub(super) fn turn(&mut self, story: &Story, tick: &Tick<'_>) {
        self.landed = [0; MAX_LAMPS];
        self.flow.stir(tick.now, story.flow_seed);
        self.flow.feel(tick.people);
        if story.act == Act::Trace || story.act == Act::Gather {
            self.heaps = [0.0; HEAPS];
        }
        // A heap too steep runs down both its sides.
        for i in 1..HEAPS {
            let lean = self.heaps[i] - self.heaps[i - 1];
            let run = (lean.abs() - self.h * 0.006).max(0.0) * lean.signum() * 0.25;
            self.heaps[i] -= run;
            self.heaps[i - 1] += run;
        }
    }

    /// The pull and the push of the controllers on something at `p`: the force, the colour it
    /// is lent and how strongly it is held (0 to 1). Between two, each has its share.
    fn hold(&self, point: &Point, turn: f32) -> ([f32; 3], [f32; 3], f32) {
        let (p, v) = (point.p, point.v);
        let mut shares = [0.0f32; MAX_LAMPS];
        let mut sum = 0.0;
        for (s, hold) in shares.iter_mut().zip(&self.holds[..self.held]) {
            // Some of the room always stays behind, so a hole is never a black one.
            if point.dice[2] > 0.5 + 0.32 * hold.pull.max(hold.blast) {
                continue;
            }
            let far = self.h * (0.24 + 0.24 * hold.pull + 0.1 * hold.blast);
            let d = (p[0] - hold.at[0]).hypot(p[1] - hold.at[1]) / far;
            // The nearer one has far the most of it, or the strongest would take them all.
            *s = (1.0 - d * d).max(0.0).powi(2);
            sum += *s;
        }
        let (mut force, mut rgb, mut most) = ([0.0f32; 3], [0.0f32; 3], 0.0f32);
        if sum <= 0.0 {
            return (force, rgb, most);
        }
        let split = 1.0 / sum.max(1.0);
        for (s, hold) in shares.iter().zip(&self.holds[..self.held]) {
            if *s <= 0.0 {
                continue;
            }
            let k = s * split;
            let (dx, dy) = (p[0] - hold.at[0], p[1] - hold.at[1]);
            let d = dx.hypot(dy).max(1.0);
            let (ox, oy) = (dx / d, dy / d);
            // They ring it, wide when it is only there and tight when its trigger is held.
            // Not one ring but a disc of many, the inner ones quicker.
            let own = 0.45 + 1.1 * point.dice[1];
            let ring = self.h * (0.13 - 0.085 * hold.pull) * own;
            let spin = self.h * (0.42 + 0.6 * hold.pull) * (1.35 - 0.45 * own) * turn;
            let inward = (ring - d) * (9.0 + 26.0 * hold.pull);
            let grip = 3.0 + 5.0 * hold.pull;
            force[0] += k * (ox * inward + (-oy * spin - v[0]) * grip);
            force[1] += k * (oy * inward + (ox * spin - v[1]) * grip);
            force[2] += k * ((oy * 0.5 * turn - p[2]) * 6.0 - v[2] * 2.0);
            if hold.blast > 0.0 {
                let throw = self.h * 60.0 * hold.blast;
                force[0] += k * ox * throw;
                force[1] += k * oy * throw;
                force[2] += k * 45.0 * hold.blast;
            }
            for (c, own) in rgb.iter_mut().zip(hold.rgb) {
                *c += own * k;
            }
            most = most.max(*s);
        }
        let all = (sum * split).max(1e-3);
        (force, rgb.map(|c| c / all), most)
    }

    /// Where point `n` belongs in the shape at `at` seconds into the gathering.
    fn shaped(&self, point: &Point, story: &Story, tick: &Tick<'_>) -> [f32; 3] {
        let at = story.at;
        let [a, b, c] = point.dice;
        // At the end it falls in on itself, and trembles there until the beat.
        let fall = share((at - tick.hold + 0.55) / 0.5);
        let size = 1.0 - 0.9 * fall * fall;
        let (cx, cy) = (self.w * 0.5, self.h * 0.48);
        let spin = story.turn * at * (1.1 + 2.4 * fall);
        let (x, y, z) = match story.shape {
            Shape::Galaxy => {
                let r = 0.03 + 0.97 * a.powf(0.7);
                let arm = (b * 3.0).floor() * TAU / 3.0;
                let loose = (c - 0.5) * (1.5 - r);
                let turn = arm + 2.6 * r.ln() * story.turn + loose + spin * (1.3 - 0.6 * r);
                let thick = (b * 3.0).fract() - 0.5;
                let (s, co) = turn.sin_cos();
                (
                    co * r * 0.62,
                    s * r * 0.24 + co * r * 0.1 + thick * 0.05 * (1.2 - r),
                    s * r,
                )
            }
            Shape::Ball => {
                let up = 1.0 - 2.0 * a;
                let round = (1.0 - up * up).max(0.0).sqrt();
                let turn = b * TAU + spin;
                let deep = if c < 0.8 { 1.0 } else { c };
                let (s, co) = turn.sin_cos();
                (
                    co * round * 0.36 * deep,
                    up * 0.36 * deep + s * round * 0.09,
                    s * round * deep,
                )
            }
            Shape::Knot => {
                let q = a * TAU;
                let ring = 0.27 + 0.11 * (3.0 * q).cos();
                let tube = 0.035 * c.sqrt();
                let (ts, tc) = (b * TAU).sin_cos();
                let (s, co) = (2.0 * q).sin_cos();
                let (x, y) = (co * (ring + tube * tc), s * (ring + tube * tc));
                let z = 0.13 * (3.0 * q).sin() + tube * ts;
                // It turns about its own tilted axis and rocks, never quite edge on.
                let (rs, rc) = (spin * 0.35).sin_cos();
                let (x, y) = (x * rc - y * rs, x * rs + y * rc);
                let (ts, tc) = ((spin * 0.7).sin() * 0.85).sin_cos();
                (x * tc + z * ts, y, (z * tc - x * ts) * 2.6)
            }
            Shape::Door => {
                let (at, wide) = self.door.unwrap_or(([cx, cy], self.h * 0.15));
                let r = wide * (0.1 + 0.8 * a) * size;
                let turn = b * TAU + spin * (2.6 - a);
                let (s, co) = turn.sin_cos();
                return [at[0] + co * r, at[1] + s * r * 1.35, -1.6 - 1.2 * c];
            }
        };
        let scale = self.h * size;
        [cx + x * scale, cy + y * scale, z * 0.9 * size]
    }

    /// Where the points that are out are drawn to, before anyone touches them: the speed the
    /// air has there, how firmly it holds, and a plain force on top.
    fn air(&self, p: &Point, story: &Story, tick: &Tick<'_>) -> ([f32; 3], f32, [f32; 3]) {
        let h = self.h;
        let front = share(p.p[2] * 0.7 + 0.35);
        let (a, b) = (
            self.flow.at(&self.flow.back, p.p[0], p.p[1]),
            self.flow.at(&self.flow.front, p.p[0], p.p[1]),
        );
        let pace = h * (0.07 + 0.2 * tick.wild) * (1.0 + 1.3 * tick.loud) * (0.7 + 0.7 * front);
        let mut to = [
            (a[0] + (b[0] - a[0]) * front) * pace,
            (a[1] + (b[1] - a[1]) * front) * pace,
            0.0,
        ];
        let strand = self.flow.at(&self.flow.strand, p.p[0], p.p[1]);
        to[0] += strand[0] * h * 0.16;
        to[1] += strand[1] * h * 0.16;
        // Each point drifts separately so the strands stay visible.
        let own = tick.now * 0.9 + p.dice[1] * 50.0;
        to[0] += own.sin() * h * 0.045;
        to[1] += (own * 0.8).cos() * h * 0.045;
        // All of it turns slowly round the middle, the near ones faster.
        let (dx, dy) = (p.p[0] - self.w * 0.5, p.p[1] - self.h * 0.5);
        let wheel = story.turn * (0.05 + 0.13 * tick.wild) * (0.5 + front);
        to[0] -= dy * wheel;
        to[1] += dx * wheel * 0.55;
        let deep = 0.45 + 0.85 * tick.wild;
        let depth = (-0.55 + 1.9 * p.dice[0].powf(1.7) + 0.3 * p.near) * deep;
        to[2] = (depth - p.p[2]) * 1.1;
        let mut push = [0.0f32; 3];
        let mut grip = 1.7;
        let leaving = matches!(story.act, Act::Leave | Act::Drift | Act::Home);
        match story.way {
            Way::Lift if leaving => to[1] -= h * 0.035,
            Way::Blow if leaving => {
                let gust = 0.6 + 0.6 * (tick.now * 0.9 + p.p[1] / h * 2.0).sin().max(-0.4);
                to[0] += story.turn * h * (0.5 + 0.7 * tick.wild) * gust * (0.55 + 0.9 * front);
            }
            Way::Swallow if leaving && story.act != Act::Home => {
                if let Some((door, wide)) = self.door {
                    let (dx, dy) = (door[0] - p.p[0], door[1] - p.p[1]);
                    let d = dx.hypot(dy).max(1.0);
                    let inside = share(1.0 - d / (wide * 1.6));
                    let draw = h * (0.35 + 0.5 * tick.wild) * (0.5 + share(1.0 - d / h) * 1.4);
                    let round = draw * (0.9 - 0.4 * inside) * story.turn;
                    let near = share(d / wide);
                    to[0] = to[0] * 0.4 + dx / d * draw * near - dy / d * round;
                    to[1] = to[1] * 0.4 + dy / d * draw * near + dx / d * round;
                    to[2] = (-2.6 * inside - p.p[2]) * 2.2 + 0.4 * (1.0 - inside);
                    grip = 2.6;
                }
            }
            Way::Pour if leaving && story.act != Act::Home => {
                to = [to[0] * 0.35, 0.0, (0.12 * p.dice[0] - p.p[2]) * 2.0];
                grip = 0.8;
                push[1] = h * 1.5;
            }
            _ => {}
        }
        if self.flow.crowded {
            let out = self.flow.at(&self.flow.people, p.p[0], p.p[1]);
            push[0] += out[0] * h * 2.4;
            push[1] += out[1] * h * 2.4;
        }
        (to, grip, push)
    }

    /// Sand: rests on the floor's heaps, and slides along a shelf to its nearer end.
    fn sand(&mut self, p: &mut Point, before: f32) {
        for shelf in &self.shelves {
            let (a, b) = (shelf.a, shelf.b);
            let along = (p.p[0] - a[0]) / (b[0] - a[0]).max(1.0);
            if !(0.0..=1.0).contains(&along) {
                continue;
            }
            let top = a[1] + (b[1] - a[1]) * along - 1.0;
            if before <= top + 0.5 && p.p[1] >= top {
                p.p[1] = top;
                p.v[1] = 0.0;
                let way = if along + (p.dice[1] - 0.5) * 0.5 < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                p.v[0] += way * self.h * 0.03;
            }
        }
        let column = (p.p[0] / self.w * HEAPS as f32).clamp(0.0, HEAPS as f32 - 1.0) as usize;
        let floor = self.h * 0.955 - self.heaps[column];
        if p.p[1] >= floor {
            if before < floor - 0.5 {
                // One more grain on the heap.
                self.heaps[column] = (self.heaps[column] + self.h * 0.00055).min(self.h * 0.3);
            }
            p.p[1] = floor + p.dice[2] * self.heaps[column];
            p.v = [p.v[0] * 0.4, 0.0, 0.0];
        }
    }

    /// Moves point `p` on by a tick. True while it is home.
    pub(super) fn carry(&mut self, p: &mut Point, story: &Story, tick: &Tick<'_>) -> bool {
        p.was = p.p;
        p.spark *= 1.0 - 4.5 * tick.dt;
        p.lent_by *= 1.0 - 0.8 * tick.dt;
        self.dye(p, story, tick);
        match p.state {
            State::Back => {
                self.bring_home(p, story, tick);
                return p.state == State::Home;
            }
            State::Waiting if tick.now >= p.when => {
                p.state = State::Out;
                p.spark = 0.5;
                p.v = [0.0, 0.0, 0.6 * tick.wild];
            }
            _ => {}
        }
        let (force, rgb, held) = if self.held > 0 && !story.settled() {
            self.hold(p, story.turn)
        } else {
            ([0.0; 3], [0.0; 3], 0.0)
        };
        if held > 0.0 {
            let lend = (held * 5.0 * tick.dt).min(1.0);
            let kept = p.lent_by.max(1e-3);
            for (c, own) in p.lent.iter_mut().zip(rgb) {
                *c += (own - *c) * (lend / (kept + lend));
            }
            p.lent_by = (p.lent_by + lend).min(1.0);
        }
        if matches!(p.state, State::Home | State::Waiting) {
            if held < 0.55 {
                return p.state == State::Home;
            }
            (p.state, p.when) = (State::Taken, tick.now);
        }
        let taken = p.state == State::Taken;
        if taken {
            if held > 0.12 {
                p.when = tick.now;
            } else if tick.now - p.when > 0.25 + 0.55 * p.dice[1] {
                p.takes = 0.75 + 0.65 * p.dice[0];
                self.turn_home(p, tick.now);
                return false;
            }
        } else if story.act == Act::Home && tick.now >= p.when {
            self.turn_home(p, tick.now);
            return false;
        }
        let (mut to, mut grip, mut push) = self.air(p, story, tick);
        // A few never join the shape: the dark round it is full of drifting dust.
        let stray = p.dice[2] > 0.86 && story.shape != Shape::Door;
        if story.act == Act::Gather && !taken && !stray {
            let at = self.shaped(p, story, tick);
            let stiff = 16.0 + 30.0 * share(story.at - tick.hold + 0.6);
            for i in 0..3 {
                push[i] = (at[i] - p.p[i]) * stiff;
            }
            (to, grip) = ([to[0] * 0.2, to[1] * 0.2, 0.0], 6.5);
        }
        if held > 0.0 {
            // A held point answers to its controller first.
            grip *= 1.0 - 0.8 * held;
            for (all, own) in push.iter_mut().zip(force) {
                *all = *all * (1.0 - 0.8 * held) + own;
            }
        }
        for i in 0..3 {
            p.v[i] += ((to[i] - p.v[i]) * grip + push[i]) * tick.dt;
        }
        if tick.kick > 0.0 {
            self.kick(p, story, tick);
        }
        let before = p.p[1];
        for i in 0..3 {
            p.p[i] += p.v[i] * tick.dt;
        }
        p.p[2] = p.p[2].clamp(-3.0, 1.7);
        if story.way == Way::Pour && matches!(story.act, Act::Leave | Act::Drift) && !taken {
            self.sand(p, before);
        } else {
            self.keep_near(p, story);
        }
        false
    }

    /// A point in the air takes on the colour that lies there, or its own thread's in a shape.
    fn dye(&self, p: &mut Point, story: &Story, tick: &Tick<'_>) {
        if !matches!(p.state, State::Out | State::Taken) {
            return;
        }
        let hue = if story.act == Act::Gather {
            share(p.dice[0])
        } else {
            self.flow.at(&self.flow.hue, p.p[0], p.p[1])[0]
        };
        p.air += (hue - p.air) * (2.0 * tick.dt);
        p.aired += (1.0 - p.aired) * (0.9 * tick.dt);
    }

    /// A beat throws it out from the heart of the round.
    fn kick(&self, p: &mut Point, story: &Story, tick: &Tick<'_>) {
        let (dx, dy) = (
            p.p[0] - story.heart[0] * self.w,
            p.p[1] - story.heart[1] * self.h,
        );
        let d = dx.hypot(dy).max(1.0);
        let k = tick.kick * self.h * 0.42 * (0.4 + p.dice[1]) * (1.0 - 0.5 * share(d / self.w));
        p.v[0] += dx / d * k;
        p.v[1] += dy / d * k;
        p.v[2] += tick.kick * 0.5 * p.dice[0];
        p.spark = p.spark.max(tick.kick * 0.5);
    }

    /// What is carried off one side of the picture comes in again on the other, well outside
    /// it; above and below it is turned back.
    fn keep_near(&self, p: &mut Point, story: &Story) {
        let out = self.w * 0.22;
        if story.way == Way::Blow && !(-out..=self.w + out).contains(&p.p[0]) {
            p.p[0] += if p.p[0] < 0.0 { 1.0 } else { -1.0 } * (self.w + 2.0 * out);
            p.p[0] = p.p[0].clamp(-out, self.w + out);
            p.was = p.p;
        }
        for (i, size) in [(0, self.w), (1, self.h)] {
            let over = (p.p[i] - size * 0.96).max(0.0) + (p.p[i] - size * 0.04).min(0.0);
            if i == 1 || story.way != Way::Blow {
                p.v[i] -= over * 0.12;
            }
            p.p[i] = p.p[i].clamp(-size, size * 2.0);
        }
    }

    fn turn_home(&self, p: &mut Point, now: f32) {
        (p.state, p.when) = (State::Back, now);
        (p.from, p.from_v) = (p.p, p.v);
    }

    /// The way home: on from where it was going, round in a last turn, and slower and slower
    /// onto its own place. At the end it is on that place exactly.
    fn bring_home(&mut self, p: &mut Point, story: &Story, tick: &Tick<'_>) {
        let u = (tick.now - p.when) / p.takes.max(0.05);
        if u >= 1.0 {
            p.p = [p.home[0], p.home[1], 0.0];
            p.v = [0.0; 3];
            (p.state, p.spark, p.lent_by) = (State::Home, 1.0, 0.0);
            p.aired = 0.0;
            for (n, hold) in self.landed.iter_mut().zip(&self.holds[..self.held]) {
                let d = (p.home[0] - hold.at[0]).hypot(p.home[1] - hold.at[1]);
                *n += u32::from(d < self.h * 0.35);
            }
            return;
        }
        let u = u.max(0.0);
        // Its own colour comes back on the way.
        p.aired = p.aired.min(1.0 - share(u * 1.25 - 0.15));
        let left = 1.0 - u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
        let on = u * (1.0 - u).powi(3) * p.takes;
        let off: [f32; 3] = std::array::from_fn(|i| {
            let home = if i < 2 { p.home[i] } else { 0.0 };
            (p.from[i] - home) * left + p.from_v[i] * on
        });
        let turn = story.turn * PI * 0.55 * (1.0 - left) * (0.4 + p.dice[1]);
        let (s, c) = turn.sin_cos();
        p.p = [
            p.home[0] + off[0] * c - off[1] * s,
            p.home[1] + off[0] * s + off[1] * c,
            off[2],
        ];
    }

    /// Throws every point out of the shape.
    pub(super) fn burst(&self, points: &mut [Point], story: &Story, wild: f32) {
        let middle = match (story.shape, self.door) {
            (Shape::Door, Some((at, _))) => at,
            _ => [self.w * 0.5, self.h * 0.48],
        };
        for p in points.iter_mut().filter(|p| p.state == State::Out) {
            let angle = p.dice[0] * TAU;
            let up = 1.0 - 2.0 * p.dice[1];
            let round = (1.0 - up * up).max(0.0).sqrt();
            let hard = self.h * (0.7 + 1.5 * wild) * (0.35 + 1.1 * p.dice[2].powi(2));
            p.p[0] = middle[0] + (p.p[0] - middle[0]) * 0.6;
            p.p[1] = middle[1] + (p.p[1] - middle[1]) * 0.6;
            p.v = [
                angle.cos() * round * hard * 1.5,
                up * hard,
                angle.sin() * round * (2.0 + 2.5 * wild),
            ];
            p.spark = 1.0;
        }
    }

    /// When, of 0 to 1, point `p` lets go.
    pub(super) fn leaves(&self, p: &Point, story: &Story) -> f32 {
        let order = match story.way {
            Way::Lift => {
                let drift = cloud(
                    p.home[0] / self.h * 3.0,
                    p.home[1] / self.h * 3.0,
                    story.flow_seed,
                );
                (1.0 - p.near) * 0.72 + drift * 0.28
            }
            Way::Blow => {
                let x = p.home[0] / self.w;
                let up = if story.turn > 0.0 { x } else { 1.0 - x };
                up * 0.8 + 0.2 * (1.0 - p.near)
            }
            Way::Swallow => {
                let at = self.door.map_or([self.w * 0.5, self.h * 0.5], |d| d.0);
                (p.home[0] - at[0]).hypot(p.home[1] - at[1]) / self.w
            }
            Way::Pour => {
                let above = |s: &Rail| {
                    let on = (s.a[0]..=s.b[0]).contains(&p.home[0]);
                    let up = s.a[1] - p.home[1];
                    on && (-self.h * 0.02..self.h * 0.16).contains(&up)
                };
                if self.shelves.iter().any(above) {
                    0.18 * p.dice[1]
                } else {
                    0.25 + 0.7 * (1.0 - p.home[1] / self.h)
                }
            }
        };
        share(order * 0.88 + 0.12 * p.dice[0])
    }
}
