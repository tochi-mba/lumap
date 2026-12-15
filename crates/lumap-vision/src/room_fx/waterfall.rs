//! Cascade and pool: water rains down the wall, pools on every level ledge and lip the scan
//! found, runs along it and spills off its ends, and over its front when it is full.
//!
//! Each level rail holds a row of cells, a one-dimensional shallow pool whose depth evens out
//! by diffusion (explicit, below its stability limit). Water leaves a pool's ends the way it
//! leaves a tank through a hole, at Torricelli's speed `sqrt(2 g h)`, and a pool deeper than it
//! can hold pours the excess over its front. What leaves becomes droplets in a fixed pool of
//! [`DROPS`]: they fall under gravity, bounce off people's shoulders and hands, land in the
//! pools below, and every located lamp is a fountain whose trigger throws it higher.
//! A beat sends a surge of foam through every pool.

use super::nature::{share, Drive};
use super::MAX_LAMPS;
use crate::image::Rgba;
use crate::paint::light;
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;

/// The most droplets alive at once.
pub const DROPS: usize = 2200;
/// The most pools (level rails) simulated.
const MAX_POOLS: usize = 16;
/// The most cells over every pool together.
const MAX_CELLS: usize = 2048;
/// How wide a pool's cell is, in pixels.
const CELL_PX: f32 = 3.0;
/// Gravity, in pixels a second squared.
const GRAVITY: f32 = 260.0;
/// How deep a pool can get, in pixels, before it pours over its front.
const CAPACITY: f32 = 6.0;
/// How far a cell's depth evens out with its neighbour's each substep: under one half, the
/// limit past which explicit diffusion rings.
const DIFFUSE: f32 = 0.24;
/// How much of Torricelli's flow leaves through a pool's open end (its discharge share).
const SPILL_K: f32 = 0.5;
/// How much water one droplet carries, in square pixels (a cell holds `CELL_PX` a pixel of
/// depth).
const DROP_MASS: f32 = 2.0;
/// How fast a pool dries, a share a second, so one nothing feeds empties in the end.
const EVAPORATE: f32 = 0.02;
/// How long a droplet lives at most, in seconds.
const DROP_LIFE: f32 = 8.0;
/// A droplet bounces back off a person with this share of its speed.
const BOUNCE: f32 = 0.6;
/// Raindrops a second at full intensity, with no sound.
const RAIN: f32 = 200.0;
/// How much depth a full beat adds to every pool, in pixels a second.
const SURGE: f32 = 6.0;

/// Where a droplet came from: how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropKind {
    /// Rain from the top of the wall.
    Rain,
    /// Poured off a pool's end or over its front.
    Spill,
    /// Thrown up by a lamp's fountain.
    Fountain,
}

#[derive(Debug, Clone, Copy)]
struct Drop {
    p: [f32; 2],
    v: [f32; 2],
    age: f32,
    kind: DropKind,
    /// Which lamp in the picture threw it up (a fountain's).
    from: usize,
}

/// One level rail's pool.
#[derive(Debug, Clone, Copy)]
struct Pool {
    /// The left end, on the rail, in pixels.
    x0: f32,
    /// The rail's height.
    y: f32,
    /// Its first cell in the shared depths.
    start: usize,
    /// How many cells it has.
    len: usize,
    /// Water owed to droplets off its left end, its right end and its front.
    owed: [f32; 3],
    /// The foam on it, 0 to 1.
    foam: f32,
}

/// The Cascade and pool simulation.
#[derive(Debug, Clone)]
pub struct Waterfall {
    width: u32,
    height: u32,
    pools: Vec<Pool>,
    depth: Vec<f32>,
    drops: Vec<Drop>,
    rng: Rng,
    rain_owed: f32,
    fountain_owed: [f32; MAX_LAMPS],
    /// Droplets poured off pools so far.
    spilled: u64,
}

impl Waterfall {
    /// A dry wall of `fields`' size, with a pool on every level rail the scan found.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let mut pools = Vec::with_capacity(MAX_POOLS);
        let mut cells = 0;
        for rail in fields.anchors.rails().filter(|r| r.is_level()) {
            let (x0, x1) = (rail.a[0].min(rail.b[0]), rail.a[0].max(rail.b[0]));
            let len = ((x1 - x0) / CELL_PX).floor() as usize;
            if len < 2 || pools.len() == MAX_POOLS || cells + len > MAX_CELLS {
                continue;
            }
            pools.push(Pool {
                x0,
                y: f32::midpoint(rail.a[1], rail.b[1]),
                start: cells,
                len,
                owed: [0.0; 3],
                foam: 0.0,
            });
            cells += len;
        }
        Self {
            width: fields.width,
            height: fields.height,
            pools,
            depth: vec![0.0; cells],
            drops: Vec::with_capacity(DROPS),
            rng: Rng::new(seed),
            rain_owed: 0.0,
            fountain_owed: [0.0; MAX_LAMPS],
            spilled: 0,
        }
    }

    /// Moves the water on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.rain(drive, dt);
        self.fountain(drive, dt);
        self.move_drops(drive, dt);
        let substeps = ((dt * 120.0).round() as usize).clamp(1, 8);
        for _ in 0..substeps {
            self.even_out();
        }
        let surge = share(drive.beat) * SURGE * dt;
        for i in 0..self.pools.len() {
            self.spill(i, surge, dt);
        }
    }

    /// Raindrops from the top, most of them over the pools.
    fn rain(&mut self, drive: &Drive<'_>, dt: f32) {
        let rate = RAIN * (0.2 + 0.8 * drive.strength()) * (1.0 + share(drive.audio));
        self.rain_owed = (self.rain_owed + rate * dt).min(64.0);
        while self.rain_owed >= 1.0 {
            self.rain_owed -= 1.0;
            let x = if !self.pools.is_empty() && self.rng.unit() < 0.75 {
                let pool = self.pools[(self.rng.next_u64() % self.pools.len() as u64) as usize];
                pool.x0 + self.rng.unit() as f32 * pool.len as f32 * CELL_PX
            } else {
                self.rng.unit() as f32 * self.width as f32
            };
            self.push(Drop {
                p: [x, -1.0],
                v: [0.0, 20.0],
                age: 0.0,
                kind: DropKind::Rain,
                from: 0,
            });
        }
    }

    /// Each lamp's fountain: water thrown up from where it stands, higher and faster while its
    /// trigger is pulled. Past two lamps they share the same water.
    fn fountain(&mut self, drive: &Drive<'_>, dt: f32) {
        self.fountain_owed[drive.lamps.len()..].fill(0.0);
        let each = (2.0 / drive.lamps.len().max(1) as f32).min(1.0);
        for (i, lamp) in drive.lamps.iter().enumerate() {
            let push = share(lamp.trigger);
            let more = 120.0 * (0.3 + push) * each * dt;
            self.fountain_owed[i] = (self.fountain_owed[i] + more).min(64.0);
            let rise = self.height as f32 * (0.25 + 0.35 * push);
            let speed = (2.0 * GRAVITY * rise).sqrt();
            while self.fountain_owed[i] >= 1.0 {
                self.fountain_owed[i] -= 1.0;
                let spread = (self.rng.unit() as f32 - 0.5) * 0.5;
                self.push(Drop {
                    p: lamp.pos,
                    v: [speed * spread, -speed * (1.0 - spread.abs())],
                    age: 0.0,
                    kind: DropKind::Fountain,
                    from: i,
                });
            }
        }
    }

    /// Adds a droplet unless the pool of them is full.
    fn push(&mut self, drop: Drop) -> bool {
        if self.drops.len() < DROPS {
            self.drops.push(drop);
            true
        } else {
            false
        }
    }

    /// Falls, bounces off people and lands in the pools.
    fn move_drops(&mut self, drive: &Drive<'_>, dt: f32) {
        let (w, h) = (self.width as f32, self.height as f32);
        let mut i = 0;
        while i < self.drops.len() {
            let mut d = self.drops[i];
            d.age += dt;
            d.v[1] += GRAVITY * dt;
            let drag = 1.0 - 0.3 * dt;
            d.v = [d.v[0] * drag, d.v[1] * drag];
            let before = d.p;
            d.p = [d.p[0] + d.v[0] * dt, d.p[1] + d.v[1] * dt];
            if let Some(n) = drive.away_from_people(d.p, 3.0) {
                let into = d.v[0] * n[0] + d.v[1] * n[1];
                if into < 0.0 {
                    let k = (1.0 + BOUNCE) * into;
                    d.v = [d.v[0] - k * n[0], d.v[1] - k * n[1]];
                }
                if drive.person_at(d.p) {
                    d.p = [d.p[0] + n[0] * 1.5, d.p[1] + n[1] * 1.5];
                }
            }
            let landed = d.v[1] > 0.0 && self.land(before, d.p);
            let gone = landed
                || d.age > DROP_LIFE
                || d.p[1] > h + 2.0
                || d.p[0] < -2.0
                || d.p[0] > w + 2.0
                || !d.p[0].is_finite()
                || !d.p[1].is_finite();
            if gone {
                self.drops.swap_remove(i);
            } else {
                self.drops[i] = d;
                i += 1;
            }
        }
    }

    /// Whether a droplet falling from `a` to `b` crosses a pool's rail; if so its water joins
    /// that pool.
    fn land(&mut self, a: [f32; 2], b: [f32; 2]) -> bool {
        for pool in &self.pools {
            if a[1] <= pool.y && b[1] >= pool.y {
                let t = (pool.y - a[1]) / (b[1] - a[1]).max(1e-6);
                let x = a[0] + (b[0] - a[0]) * t;
                let cell = ((x - pool.x0) / CELL_PX).floor();
                if cell >= 0.0 && (cell as usize) < pool.len {
                    self.depth[pool.start + cell as usize] += DROP_MASS / CELL_PX;
                    return true;
                }
            }
        }
        false
    }

    /// One substep of the pools evening out: water runs from each cell to a shallower
    /// neighbour. Conserves the water exactly.
    fn even_out(&mut self) {
        for pool in &self.pools {
            let cells = &mut self.depth[pool.start..pool.start + pool.len];
            for i in 0..cells.len() - 1 {
                let flow = DIFFUSE * (cells[i] - cells[i + 1]);
                cells[i] -= flow;
                cells[i + 1] += flow;
            }
        }
    }

    /// Pours pool `i`'s water off its ends (Torricelli) and over its front (past capacity),
    /// adds a beat's `surge` and lets it dry a little.
    fn spill(&mut self, i: usize, surge: f32, dt: f32) {
        let mut pool = self.pools[i];
        let dry = 1.0 - EVAPORATE * dt;
        let mut over = 0.0;
        let mut over_at = 0.0;
        for (k, d) in self.depth[pool.start..pool.start + pool.len]
            .iter_mut()
            .enumerate()
        {
            *d = (*d + surge) * dry;
            if *d > CAPACITY {
                over += (*d - CAPACITY) * CELL_PX;
                over_at = pool.x0 + (k as f32 + 0.5) * CELL_PX;
                *d = CAPACITY;
            }
        }
        pool.owed[2] += over;
        let mut speed = 0.0f32;
        for (end, cell) in [(0usize, pool.start), (1, pool.start + pool.len - 1)] {
            let d = self.depth[cell].max(0.0);
            let v = (2.0 * GRAVITY * d).sqrt();
            let out = (SPILL_K * d * v * dt).min(d * CELL_PX * 0.9);
            self.depth[cell] -= out / CELL_PX;
            pool.owed[end] += out;
            speed = speed.max(v);
        }
        pool.foam = (pool.foam * (1.0 - 3.0 * dt)).max(surge / (SURGE * dt).max(1e-6));
        let right = pool.x0 + pool.len as f32 * CELL_PX;
        let lip = pool.y - 1.0;
        let pours = [
            ([pool.x0 - 0.5, lip], [-0.6 * speed, -4.0]),
            ([right + 0.5, lip], [0.6 * speed, -4.0]),
            ([over_at, pool.y + 0.5], [0.0, 10.0]),
        ];
        for (k, (p, v)) in pours.into_iter().enumerate() {
            while pool.owed[k] >= DROP_MASS {
                pool.owed[k] -= DROP_MASS;
                let jitter = (self.rng.unit() as f32 - 0.5) * 6.0;
                let poured = self.push(Drop {
                    p,
                    v: [v[0] + jitter, v[1]],
                    age: 0.0,
                    kind: DropKind::Spill,
                    from: 0,
                });
                if poured {
                    self.spilled += 1;
                } else {
                    // No droplet free: the water runs off unseen.
                    pool.owed[k] = pool.owed[k].min(DROP_MASS);
                    break;
                }
            }
        }
        self.pools[i] = pool;
    }

    /// Draws the pools and the droplets in `color` onto true black.
    pub fn render(&self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        let alpha = alpha * (0.45 + 0.55 * drive.strength());
        for pool in &self.pools {
            for (k, d) in self.depth[pool.start..pool.start + pool.len]
                .iter()
                .enumerate()
            {
                if *d < 0.05 {
                    continue;
                }
                let x0 = (pool.x0 + k as f32 * CELL_PX).floor() as i64;
                let top = pool.y - d.min(CAPACITY);
                let fill = 0.45 + 0.55 * (d / CAPACITY).min(1.0);
                for x in x0..x0 + CELL_PX as i64 {
                    let mut y = top.floor() as i64;
                    while (y as f32) < pool.y {
                        let crest = if (y as f32) < top + 1.0 {
                            0.4 + 0.6 * pool.foam
                        } else {
                            0.0
                        };
                        light::blend(out, x, y, light::tint(rgb, alpha * fill, crest));
                        y += 1;
                    }
                }
            }
        }
        for d in &self.drops {
            let (white, tone) = match d.kind {
                DropKind::Rain => (0.15, rgb),
                DropKind::Spill => (0.45, rgb),
                DropKind::Fountain => {
                    let lamp = drive.lamps.get(d.from).map_or(rgb, |l| l.rgb);
                    (0.3, mix(rgb, lamp, 0.5))
                }
            };
            let a = Vec2::new(f64::from(d.p[0]), f64::from(d.p[1]));
            let tail = Vec2::new(f64::from(d.v[0]), f64::from(d.v[1])) * 0.025;
            light::segment(out, a - tail, a, 1.0, true, |dist, u| {
                light::tint(
                    tone,
                    alpha * light::disc(dist, 0.9) * (0.35 + 0.65 * u as f32),
                    white,
                )
            });
        }
        light::finish(out);
    }

    /// How much water the pools hold, in square pixels.
    #[must_use]
    pub fn pooled(&self) -> f32 {
        self.depth.iter().sum::<f32>() * CELL_PX
    }

    /// How many pools there are.
    #[must_use]
    pub fn pools(&self) -> usize {
        self.pools.len()
    }

    /// Every droplet's position and where it came from.
    pub fn drops(&self) -> impl Iterator<Item = ([f32; 2], DropKind)> + '_ {
        self.drops.iter().map(|d| (d.p, d.kind))
    }

    /// How many droplets have poured off the pools.
    #[must_use]
    pub fn spilled(&self) -> u64 {
        self.spilled
    }

    /// The capacities of every buffer: unchanged from one frame to the next once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 3] {
        [
            self.pools.capacity(),
            self.depth.capacity(),
            self.drops.capacity(),
        ]
    }
}

/// `a` toward `b` by `t`.
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

#[cfg(test)]
#[path = "waterfall_tests.rs"]
mod tests;
