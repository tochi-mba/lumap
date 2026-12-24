//! The water itself: a fixed number of drops that push each other apart when they crowd and
//! hold together when they thin out (double density relaxation, Clavet and others 2005), so
//! they run as one body, fill a hollow, spill at its lowest point, part round a thing and join
//! again below it.
//!
//! No drop is ever made or lost: each is either on the wall or waiting at the spring, and one
//! that runs off the wall, or has stood still so long that it seeped away, waits there again.

use super::HIGH;

/// How many drops there are, on the wall and waiting.
pub const DROPS: usize = 1500;
/// How far a drop feels another, in units.
pub(super) const FEEL: f32 = 8.0;
/// The most pairs of drops that feel each other in one step; past it the farthest apart in the
/// list are left out, and the water is a little softer for that step.
const PAIRS: usize = DROPS * 24;
/// How far off the wall's edges drops are still followed, in units.
const MARGIN: f32 = 40.0;
/// The crowd a drop is content with, and how hard it is pushed for being off it.
const CONTENT: f32 = 2.1;
const FIRM: f32 = 900.0;
const FIRM_NEAR: f32 = 2600.0;
/// How much two drops side by side take of each other's speed in a step.
const SMOOTH: f32 = 0.1;
/// How long a drop that stands still stays before it seeps into the wall, in seconds, and how
/// long it takes to.
const STANDS: f32 = 16.0;
const SEEPS: f32 = 2.0;
/// A drop slower than this, in units a second, stands still.
const STILL: f32 = 16.0;

/// One drop on the wall.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Drop {
    /// Where it is and how fast it goes, in units (and units a second).
    pub(super) p: [f32; 2],
    pub(super) v: [f32; 2],
    /// The beat's light it carries down the wall, the gold of the big moment and the foam of
    /// its last knock, each 0 to 1.
    pub(super) glow: f32,
    pub(super) gold: f32,
    pub(super) foam: f32,
    /// How long it has stood still, in seconds, and how much of it is still on the wall.
    pub(super) still: f32,
    pub(super) there: f32,
    /// A number of its own, 0 to 1: what makes one drop a bright thread and the next none.
    pub(super) own: f32,
    /// Where it has just been, the latest first, a thirtieth of a second apart.
    pub(super) trail: [[f32; 2]; 3],
}

/// Two drops that feel each other: which, the way from the first to the second, and how near
/// they are, 0 to 1.
#[derive(Debug, Clone, Copy)]
struct Pair {
    a: u16,
    b: u16,
    way: [f32; 2],
    near: f32,
}

/// Every drop.
#[derive(Debug, Clone)]
pub(super) struct Water {
    pub(super) drops: Vec<Drop>,
    /// How wide the wall is, in units.
    wide: f32,
    /// The cells drops are sorted into to find who is near: columns and rows.
    grid: (usize, usize),
    /// Where each cell's drops begin in `order`, and one past the last.
    begins: Vec<u32>,
    order: Vec<u16>,
    pairs: Vec<Pair>,
    /// Where each drop was before the step, its crowd and its near crowd, and what moves it.
    was: Vec<[f32; 2]>,
    crowd: Vec<[f32; 2]>,
    moves: Vec<[f32; 2]>,
    /// The seconds since every drop's trail was last carried on.
    trailed: f32,
}

impl Water {
    /// A dry wall `wide` units across, every drop waiting.
    pub(super) fn new(wide: f32) -> Self {
        let cells = |long: f32| ((long + 2.0 * MARGIN) / FEEL).ceil() as usize + 1;
        let grid = (cells(wide), cells(HIGH));
        Self {
            drops: Vec::with_capacity(DROPS),
            wide,
            grid,
            begins: vec![0; grid.0 * grid.1 + 1],
            order: vec![0; DROPS],
            pairs: Vec::with_capacity(PAIRS),
            was: Vec::with_capacity(DROPS),
            crowd: Vec::with_capacity(DROPS),
            moves: Vec::with_capacity(DROPS),
            trailed: 0.0,
        }
    }

    /// How many drops wait at the spring.
    pub(super) fn waiting(&self) -> usize {
        DROPS - self.drops.len()
    }

    /// Lets one waiting drop out, as `drop`. False when none waits.
    pub(super) fn pour(&mut self, drop: Drop) -> bool {
        let any = self.drops.len() < DROPS;
        if any {
            self.drops.push(Drop {
                there: 1.0,
                trail: [drop.p; 3],
                ..drop
            });
        }
        any
    }

    fn cell(&self, p: [f32; 2]) -> usize {
        let along = |v: f32, n: usize| (((v + MARGIN) / FEEL).max(0.0) as usize).min(n - 1);
        along(p[1], self.grid.1) * self.grid.0 + along(p[0], self.grid.0)
    }

    /// Finds every pair of drops that feel each other.
    fn meet(&mut self) {
        self.begins.fill(0);
        for d in &self.drops {
            let c = self.cell(d.p);
            self.begins[c + 1] += 1;
        }
        for c in 1..self.begins.len() {
            self.begins[c] += self.begins[c - 1];
        }
        // Filled from the back, so `begins` ends as where each cell's drops begin.
        for (i, d) in self.drops.iter().enumerate().rev() {
            let c = self.cell(d.p);
            let end = &mut self.begins[c + 1];
            *end -= 1;
            self.order[*end as usize] = i as u16;
        }
        self.pairs.clear();
        let (cols, rows) = self.grid;
        let run = |c: usize| {
            let from = self.begins[c + 1] as usize;
            let to = self
                .begins
                .get(c + 2)
                .map_or(self.drops.len(), |v| *v as usize);
            from..to.max(from)
        };
        for y in 0..rows {
            for x in 0..cols {
                let here = run(y * cols + x);
                for k in here.clone() {
                    let a = self.order[k];
                    let own = &self.order[k + 1..here.end];
                    let mut felt = |others: &[u16]| {
                        for b in others {
                            if let Some(pair) = feel(&self.drops, a, *b) {
                                if self.pairs.len() < PAIRS {
                                    self.pairs.push(pair);
                                }
                            }
                        }
                    };
                    felt(own);
                    for (dx, dy) in [(1, 0), (-1, 1), (0, 1), (1, 1)] {
                        let (nx, ny) = (x as i64 + dx, y + dy);
                        if nx >= 0 && (nx as usize) < cols && ny < rows {
                            felt(&self.order[run(ny * cols + nx as usize)]);
                        }
                    }
                }
            }
        }
    }

    /// Drops side by side take on each other's speed.
    pub(super) fn smooth(&mut self) {
        self.meet();
        self.moves.clear();
        self.moves.resize(self.drops.len(), [0.0; 2]);
        for p in &self.pairs {
            let (a, b) = (usize::from(p.a), usize::from(p.b));
            for k in 0..2 {
                let dv = SMOOTH * p.near * (self.drops[b].v[k] - self.drops[a].v[k]);
                self.moves[a][k] += dv;
                self.moves[b][k] -= dv;
            }
        }
        for (d, m) in self.drops.iter_mut().zip(&self.moves) {
            d.v = [d.v[0] + m[0], d.v[1] + m[1]];
        }
    }

    /// Moves every drop on by `dt` seconds and lets the crowded ones push each other apart.
    /// What stands in the way comes after ([`Self::settle`] ends the step).
    pub(super) fn run(&mut self, dt: f32) {
        self.was.clear();
        self.was.extend(self.drops.iter().map(|d| d.p));
        for d in &mut self.drops {
            d.p = [d.p[0] + d.v[0] * dt, d.p[1] + d.v[1] * dt];
        }
        self.meet();
        self.crowd.clear();
        self.crowd.resize(self.drops.len(), [0.0; 2]);
        for p in &self.pairs {
            let q = [p.near * p.near, p.near * p.near * p.near];
            for i in [p.a, p.b] {
                let c = &mut self.crowd[usize::from(i)];
                *c = [c[0] + q[0], c[1] + q[1]];
            }
        }
        self.moves.clear();
        self.moves.resize(self.drops.len(), [0.0; 2]);
        for p in &self.pairs {
            let (a, b) = (usize::from(p.a), usize::from(p.b));
            let push = |c: [f32; 2]| FIRM * (c[0] - CONTENT).clamp(-CONTENT * 0.28, 6.0);
            let far = 0.5 * (push(self.crowd[a]) + push(self.crowd[b])) * p.near;
            let close = 0.5 * FIRM_NEAR * (self.crowd[a][1] + self.crowd[b][1]) * p.near * p.near;
            let by = 0.5 * (dt * dt * (far + close)).clamp(-0.5, 1.2);
            for k in 0..2 {
                self.moves[a][k] -= by * p.way[k];
                self.moves[b][k] += by * p.way[k];
            }
        }
        for (d, m) in self.drops.iter_mut().zip(&self.moves) {
            d.p = [d.p[0] + m[0], d.p[1] + m[1]];
        }
    }

    /// Ends a step of `dt` seconds: each drop's speed is what it really moved, at most `most`;
    /// a drop knocked off its way foams, one that stands still long seeps away, and what left
    /// the wall waits at the spring again.
    pub(super) fn settle(&mut self, dt: f32, most: f32) {
        self.trailed += dt;
        let carry = self.trailed >= 0.03;
        if carry {
            self.trailed = 0.0;
        }
        let (foam, glow) = ((-dt / 0.45).exp(), (-dt / 2.6).exp());
        for (d, was) in self.drops.iter_mut().zip(&self.was) {
            let v = [(d.p[0] - was[0]) / dt, (d.p[1] - was[1]) / dt];
            let turned = (v[0] - d.v[0]).hypot(v[1] - d.v[1]);
            let fast = v[0].hypot(v[1]);
            let keep = (most / fast.max(1.0)).min(1.0);
            d.v = [v[0] * keep, v[1] * keep];
            d.foam = (d.foam * foam).max(((turned - 45.0) / 160.0).clamp(0.0, 1.0));
            d.glow *= glow;
            if carry {
                d.trail = [d.p, d.trail[0], d.trail[1]];
            }
            d.still = if fast < STILL {
                d.still + dt
            } else {
                (d.still - 3.0 * dt).max(0.0)
            };
            d.there = if d.still > STANDS {
                d.there - dt / SEEPS
            } else {
                (d.there + dt).min(1.0)
            };
        }
        let wide = self.wide;
        self.drops.retain(|d| {
            d.there > 0.0
                && d.p.iter().all(|v| v.is_finite())
                && d.p[1] < HIGH + 8.0
                && d.p[1] > -MARGIN
                && d.p[0] > -20.0
                && d.p[0] < wide + 20.0
        });
    }

    /// The capacities of every buffer: unchanged from one frame to the next.
    pub(super) fn capacities(&self) -> [usize; 7] {
        [
            self.drops.capacity(),
            self.begins.capacity(),
            self.order.capacity(),
            self.pairs.capacity(),
            self.was.capacity(),
            self.crowd.capacity(),
            self.moves.capacity(),
        ]
    }
}

/// How drops `a` and `b` feel each other, when they do. Two on the very same spot are told
/// apart by their numbers, so they always part.
fn feel(drops: &[Drop], a: u16, b: u16) -> Option<Pair> {
    let (p, q) = (drops[usize::from(a)].p, drops[usize::from(b)].p);
    let d = [q[0] - p[0], q[1] - p[1]];
    let far2 = d[0] * d[0] + d[1] * d[1];
    if far2 >= FEEL * FEEL {
        return None;
    }
    let far = far2.sqrt();
    let way = if far > 1e-3 {
        [d[0] / far, d[1] / far]
    } else {
        let turn = f32::from(a.wrapping_mul(31).wrapping_add(b));
        [turn.cos(), turn.sin()]
    };
    Some(Pair {
        a,
        b,
        way,
        near: 1.0 - far / FEEL,
    })
}
