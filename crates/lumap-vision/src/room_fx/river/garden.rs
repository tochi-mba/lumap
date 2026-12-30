//! The dry places the river can be led to: a seed lies in each, breathing so that it is found,
//! and grows into a flower of light once water comes to it.
//!
//! Nothing is scored and nothing is lost: a flower that gets no more water stands for a good
//! while and then folds back into its seed. When every one stands open the river has its big
//! moment, and a little later they let go and new seeds lie somewhere else.

use super::bed::Bed;
use super::water::Water;
use super::{CELL, HIGH};
use crate::physics::rng::Rng;

/// How many seeds lie on the wall at once.
pub(super) const SEEDS: usize = 5;
/// The most places a seed can lie that are kept.
const PLACES: usize = 240;
/// How much room a flower needs over its seed, in units, and how far apart two are.
const HEADROOM: f32 = 52.0;
const APART: f32 = 74.0;
/// How near a drop has to come for a seed to drink it, in units.
const DRINKS: f32 = 17.0;
/// How long a flower takes to grow while it drinks, how long it stands without water, and how
/// long it then takes to fold, in seconds.
const GROWS: f32 = 4.5;
const LASTS: f32 = 50.0;
const FOLDS: f32 = 60.0;
/// How long after they all stood open they let go, and how long that takes, in seconds.
const ENJOYED: f32 = 18.0;
const LETS_GO: f32 = 3.0;

/// One seed, or the flower it became.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seed {
    /// The ground it stands on, in units.
    pub(super) at: [f32; 2],
    /// How far it has grown, 0 a seed to 1 a flower wide open.
    pub(super) grown: f32,
    /// Which flower and which colour it is.
    pub(super) kind: usize,
    pub(super) tone: usize,
    /// How much of it is there: 1, and less while it comes or lets go.
    pub(super) there: f32,
    /// How well it is watered, and how long it has gone without.
    drink: f32,
    dry: f32,
}

/// Every seed, and every place one can lie.
#[derive(Debug, Clone)]
pub(super) struct Garden {
    pub(super) seeds: Vec<Seed>,
    places: Vec<[f32; 2]>,
    /// How long every flower has stood open, in seconds.
    all: f32,
    /// How many times they have let go.
    round: usize,
}

/// The cells water can come to from the top of the wall: free, and joined to it.
fn reached(bed: &Bed) -> Vec<bool> {
    let (cols, rows) = (bed.cols, bed.rows);
    let centre = |i: usize| {
        [
            ((i % cols) as f32 + 0.5) * CELL,
            ((i / cols) as f32 + 0.5) * CELL,
        ]
    };
    let mut seen = vec![false; cols * rows];
    let mut next = Vec::new();
    for c in 0..cols {
        let top = bed.top[c];
        if top.is_finite() {
            let i = (top / CELL) as usize * cols + c;
            if !seen[i] {
                seen[i] = true;
                next.push(i);
            }
        }
    }
    while let Some(i) = next.pop() {
        let (x, y) = (i % cols, i / cols);
        let around = [
            (x > 0).then(|| i - 1),
            (x + 1 < cols).then(|| i + 1),
            (y > 0).then(|| i - cols),
            (y + 1 < rows).then(|| i + cols),
        ];
        for j in around.into_iter().flatten() {
            if !seen[j] && bed.at(centre(j)).0 > 4.0 {
                seen[j] = true;
                next.push(j);
            }
        }
    }
    seen
}

/// Everywhere a seed can lie: on top of the room's things and along the foot of the wall, and,
/// when the room has few of those, on the bare wall.
fn places(bed: &Bed) -> Vec<[f32; 2]> {
    let wide = bed.cols as f32 * CELL;
    let seen = reached(bed);
    let wet = |p: [f32; 2]| {
        let (x, y) = ((p[0] / CELL) as usize, (p[1] / CELL) as usize);
        y < bed.rows && x < bed.cols && seen[y * bed.cols + x]
    };
    let room = |p: [f32; 2]| (1..=4).all(|k| wet([p[0], p[1] - HEADROOM * k as f32 / 4.0]));
    let mut out: Vec<[f32; 2]> = Vec::with_capacity(PLACES);
    let columns = || (0..40).map(move |k| wide * (0.09 + 0.82 * (k as f32 + 0.5) / 40.0));
    for x in columns() {
        let mut free = false;
        for r in (HIGH * 0.2 / CELL) as usize..(HIGH * 0.9 / CELL) as usize {
            let y = (r as f32 + 0.5) * CELL;
            let clear = bed.at([x, y]).0 > 0.0;
            let sides = [-7.0, 7.0].iter().all(|dx| bed.at([x + dx, y]).0 <= 0.5);
            if free && !clear && sides && room([x, y - 6.0]) && out.len() < PLACES {
                out.push([x, y - CELL * 0.5]);
            }
            free = clear;
        }
    }
    for x in columns() {
        let p = [x, HIGH * 0.92];
        if bed.clear(p, 9.0) && room(p) && out.len() < PLACES {
            out.push(p);
        }
    }
    if out.len() < 45 {
        for x in columns().step_by(3) {
            for y in [0.46, 0.7] {
                let p = [x, HIGH * y];
                if bed.clear(p, 16.0) && room(p) && out.len() < PLACES {
                    out.push(p);
                }
            }
        }
    }
    out
}

impl Garden {
    /// Seeds in dry places of `bed`.
    pub(super) fn new(bed: &Bed, rng: &mut Rng) -> Self {
        let mut out = Self {
            seeds: Vec::with_capacity(SEEDS),
            places: places(bed),
            all: 0.0,
            round: 0,
        };
        out.sow(rng, |_| 0.0);
        out
    }

    /// Lays new seeds, each as far from the others and as dry as can be. `wet` says how wet a
    /// place is, 0 to 1.
    fn sow(&mut self, rng: &mut Rng, wet: impl Fn([f32; 2]) -> f32) {
        self.seeds.clear();
        while self.seeds.len() < SEEDS {
            let mut best: Option<(f32, [f32; 2])> = None;
            for p in &self.places {
                let near = |s: &Seed| (s.at[0] - p[0]).hypot(s.at[1] - p[1]);
                let far = self.seeds.iter().map(near).fold(260.0, f32::min);
                if far < APART {
                    continue;
                }
                let score = far * (0.55 + 0.45 * rng.unit() as f32) - 200.0 * wet(*p);
                if best.is_none_or(|(b, _)| score > b) {
                    best = Some((score, *p));
                }
            }
            let Some((_, at)) = best else {
                return;
            };
            let k = self.seeds.len() + self.round * 2;
            self.seeds.push(Seed {
                at,
                grown: 0.0,
                kind: k % 3,
                tone: k % 5,
                there: 0.0,
                drink: 0.0,
                dry: LASTS,
            });
        }
    }

    /// Moves every seed on by `dt` seconds. True on the one step all of them stand open for the
    /// first time.
    pub(super) fn step(
        &mut self,
        water: &Water,
        rng: &mut Rng,
        wet: impl Fn([f32; 2]) -> f32,
        dt: f32,
    ) -> bool {
        for s in &mut self.seeds {
            let mut near = 0.0;
            for d in &water.drops {
                let (dx, dy) = (d.p[0] - s.at[0], d.p[1] - s.at[1] + 4.0);
                if dx * dx + dy * dy < DRINKS * DRINKS {
                    // The gold of the big moment opens what it touches at once.
                    near += 1.0 + 5.0 * d.gold;
                }
            }
            s.drink = (s.drink * (-dt).exp() + near * dt).min(12.0);
            if s.drink > 1.0 {
                s.dry = 0.0;
                let gold = if s.drink > 6.0 { 2.0 } else { 1.0 };
                s.grown = (s.grown + gold * dt / GROWS).min(1.0);
            } else {
                s.dry += dt;
                if s.dry > LASTS {
                    s.grown = (s.grown - dt / FOLDS).max(0.0);
                }
            }
        }
        let open = !self.seeds.is_empty() && self.seeds.iter().all(|s| s.grown >= 1.0);
        let was = self.all;
        if open || was > 1.0 {
            self.all += dt;
        } else {
            self.all = 0.0;
        }
        let going = self.all > ENJOYED;
        for s in &mut self.seeds {
            s.there = if going {
                (s.there - dt / LETS_GO).max(0.0)
            } else {
                (s.there + dt / 1.5).min(1.0)
            };
        }
        if self.all > ENJOYED + LETS_GO {
            self.all = 0.0;
            self.round += 1;
            self.sow(rng, wet);
        }
        was <= 1.0 && self.all > 1.0
    }

    /// The capacities of every buffer: unchanged from one frame to the next.
    pub(super) fn capacities(&self) -> [usize; 2] {
        [self.seeds.capacity(), self.places.capacity()]
    }
}
