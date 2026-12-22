//! Room wave tank: the wall becomes the surface of a tank of water. Waves spread from drops,
//! from the beat (at the room's corners, rail ends and peaks), from every lamp located
//! humming like a subwoofer and from people moving through the light; they bounce off the
//! room's real edges and ledges, slow down over what stands proud of the wall (and so bend
//! round it), and die away in the patches the projector's light never reached. Only the crests
//! are drawn: still water is true black.
//!
//! The wave equation is solved on a grid at most [`GRID_W`] cells across, with the explicit
//! leapfrog finite-difference scheme at a Courant number of at most one half (so its square
//! stays under the two-dimensional limit of one half, and the scheme is stable). Edges and
//! ledges are walls (the water is held still there: a hard reflection); the unreached patches
//! and the frame's rim are a sponge.

use super::fx_kit::SteadyMask;
use super::nature::{person_at, share, Drive};
use crate::image::Rgba;
use crate::paint::light;
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;

/// The most cells across the grid.
pub const GRID_W: u32 = 240;
/// The Courant number on open, flat wall: half a cell a step.
const COURANT: f32 = 0.5;
/// How much slower waves run over the highest relief, as a share.
const RELIEF_SLOW: f32 = 0.5;
/// Simulation steps a second.
const STEPS_PER_SECOND: f32 = 90.0;
/// The most steps one frame takes, so a slow frame never takes long.
const MAX_STEPS: usize = 6;
/// What a step keeps of the water's height on open wall...
const DAMP_OPEN: f32 = 0.003;
/// ...in an unreached patch...
const DAMP_SHADOW: f32 = 0.08;
/// ...and at most in the sponge round the frame's rim.
const DAMP_RIM: f32 = 0.12;
/// How many cells deep the rim's sponge is.
const RIM: usize = 6;
/// The water never stands higher or lower than this.
const CLAMP: f32 = 3.0;
/// How many times a second a lamp hums.
const HUM: f32 = 2.0;
/// The most places the beat drops water.
const BEAT_SPOTS: usize = 32;

/// The Room wave tank simulation.
#[derive(Debug, Clone)]
pub struct AcousticRipples {
    width: u32,
    height: u32,
    gw: usize,
    gh: usize,
    /// Source pixels to a cell.
    scale: f32,
    u: Vec<f32>,
    prev: Vec<f32>,
    /// The squared Courant number of every cell.
    c2: Vec<f32>,
    /// What a step keeps of every cell's height.
    keep: Vec<f32>,
    /// The walls.
    solid: Vec<bool>,
    /// Who stands over each cell, steadied over time: a still person in a noisy camera
    /// would otherwise push the water along their outline in every frame.
    people: SteadyMask,
    /// Who stood over each cell last frame.
    people_was: Vec<bool>,
    /// Each column of the frame: its cell to the left and how far past it, for drawing.
    cols: Vec<(usize, f32)>,
    /// Each row of the frame: its cell above and how far past it.
    rows: Vec<(usize, f32)>,
    spots: Vec<[f32; 2]>,
    rng: Rng,
    /// How long the water has run, in seconds: an f64, which still counts single steps after
    /// centuries (an f32 stops counting them on the third day).
    time: f64,
    drop_owed: f32,
    beat_was: f32,
    cursor: usize,
    steps_taken: usize,
}

/// Where a pixel centre falls between the cell centres of a grid of `n` cells, `scale`
/// pixels each: the cell before it and how far past that cell's centre.
fn between(pixel: u32, scale: f32, n: usize) -> (usize, f32) {
    let g = ((pixel as f32 + 0.5) / scale - 0.5).max(0.0);
    let i = (g.floor() as usize).min(n.saturating_sub(1));
    (i, (g - i as f32).clamp(0.0, 1.0))
}

impl AcousticRipples {
    /// Still water over `fields`, with its walls, its depths and its sponge worked out.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let gw = w.min(GRID_W) as usize;
        let scale = w as f32 / gw as f32;
        let gh = ((h as f32 / scale).round() as usize).max(1);
        let n = gw * gh;
        let centre = |i: usize| {
            [
                ((i % gw) as f32 + 0.5) * scale,
                ((i / gw) as f32 + 0.5) * scale,
            ]
        };
        let wall = scale * 0.5 + 0.5;
        let mut solid: Vec<bool> = (0..n)
            .map(|i| {
                let p = centre(i);
                !fields.edge_dt.data.is_empty() && fields.edge_dt.sample(p[0], p[1]) < wall
            })
            .collect();
        for rail in fields.anchors.rails().filter(|r| r.is_level()) {
            let cells = (rail.length() / scale * 2.0).ceil().max(1.0) as usize;
            for k in 0..=cells {
                let p = rail.at(k as f32 / cells as f32);
                let (x, y) = ((p[0] / scale) as usize, (p[1] / scale) as usize);
                if x < gw && y < gh {
                    solid[y * gw + x] = true;
                }
            }
        }
        let c2 = (0..n)
            .map(|i| {
                let p = centre(i);
                let c = COURANT * (1.0 - RELIEF_SLOW * share(fields.relief.sample(p[0], p[1])));
                c * c
            })
            .collect();
        let keep = (0..n)
            .map(|i| {
                let (x, y) = (i % gw, i / gw);
                let rim = x.min(y).min(gw - 1 - x).min(gh - 1 - y);
                let p = centre(i);
                let mut sigma = DAMP_OPEN;
                if fields.unreached_mask.sample(p[0], p[1]) >= 0.5 {
                    sigma = sigma.max(DAMP_SHADOW);
                }
                if rim < RIM {
                    sigma = sigma.max(DAMP_RIM * (RIM - rim) as f32 / RIM as f32);
                }
                1.0 - sigma
            })
            .collect();
        let spots = fields.anchors.points().take(BEAT_SPOTS).collect();
        Self {
            width: w,
            height: h,
            gw,
            gh,
            scale,
            u: vec![0.0; n],
            prev: vec![0.0; n],
            c2,
            keep,
            solid,
            people: SteadyMask::new(gw as u32, gh as u32),
            people_was: vec![false; n],
            cols: (0..w).map(|x| between(x, scale, gw)).collect(),
            rows: (0..h).map(|y| between(y, scale, gh)).collect(),
            spots,
            rng: Rng::new(seed),
            time: 0.0,
            drop_owed: 0.0,
            beat_was: 0.0,
            cursor: 0,
            steps_taken: 0,
        }
    }

    /// Drops water at `p` (source pixels): a round bump `amp` high, still at first.
    pub fn drop_at(&mut self, p: [f32; 2], amp: f32) {
        if !p[0].is_finite() || !p[1].is_finite() || !amp.is_finite() {
            return;
        }
        let (cx, cy) = (p[0] / self.scale - 0.5, p[1] / self.scale - 0.5);
        let (x0, y0) = (cx.round() as i64, cy.round() as i64);
        for y in y0 - 4..=y0 + 4 {
            for x in x0 - 4..=x0 + 4 {
                if x < 0 || y < 0 || x >= self.gw as i64 || y >= self.gh as i64 {
                    continue;
                }
                let i = y as usize * self.gw + x as usize;
                if self.solid[i] {
                    continue;
                }
                let d2 = (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2);
                let bump = amp * (-d2 / 4.0).exp();
                self.u[i] = (self.u[i] + bump).clamp(-CLAMP, CLAMP);
                self.prev[i] = (self.prev[i] + bump).clamp(-CLAMP, CLAMP);
            }
        }
    }

    /// Moves the water on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        self.steps_taken = 0;
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.sources(drive, dt);
        self.people(drive, drive.real_dt.unwrap_or(dt));
        let steps = ((dt * STEPS_PER_SECOND).round() as usize).clamp(1, MAX_STEPS);
        let loud = 0.3 * share(drive.audio);
        for _ in 0..steps {
            self.time += 1.0 / f64::from(STEPS_PER_SECOND);
            for lamp in drive.lamps.iter() {
                self.hum(lamp.pos, 0.75 * (0.15 + 0.6 * share(lamp.trigger) + loud));
            }
            self.leapfrog();
        }
        self.steps_taken = steps;
    }

    /// Raindrops now and then, and a drop on the beat at the next of the room's places.
    fn sources(&mut self, drive: &Drive<'_>, dt: f32) {
        let s = drive.strength();
        self.drop_owed = (self.drop_owed + 1.6 * s * (1.0 + share(drive.audio)) * dt).min(4.0);
        while self.drop_owed >= 1.0 {
            self.drop_owed -= 1.0;
            let p = [
                self.rng.unit() as f32 * self.width as f32,
                self.rng.unit() as f32 * self.height as f32,
            ];
            self.drop_at(p, 0.5 + 0.5 * s);
        }
        let beat = share(drive.beat);
        if drive.hit() > 0.6 && self.beat_was <= 0.6 {
            let p = if self.spots.is_empty() {
                [
                    self.rng.unit() as f32 * self.width as f32,
                    self.rng.unit() as f32 * self.height as f32,
                ]
            } else {
                self.cursor = (self.cursor + 1) % self.spots.len();
                self.spots[self.cursor]
            };
            self.drop_at(p, 1.5 * beat);
        }
        self.beat_was = drive.hit();
    }

    /// People stepping into or out of the light over a cell push its water up or down; `dt`
    /// is in real seconds.
    fn people(&mut self, drive: &Drive<'_>, dt: f32) {
        let (gw, scale) = (self.gw, self.scale);
        self.people.settle_with(dt, |i| {
            let p = [
                ((i % gw) as f32 + 0.5) * scale,
                ((i / gw) as f32 + 0.5) * scale,
            ];
            person_at(drive.people, p)
        });
        for i in 0..self.u.len() {
            let here = self.people.on(i);
            if here != self.people_was[i] && !self.solid[i] {
                // A push of the water's height, not its speed: a speed given to a whole
                // shadow's worth of cells would carry on rising.
                let push = if here { 0.3 } else { -0.18 };
                self.u[i] = (self.u[i] + push).clamp(-CLAMP, CLAMP);
                self.prev[i] = (self.prev[i] + push).clamp(-CLAMP, CLAMP);
            }
            self.people_was[i] = here;
        }
    }

    /// A lamp hums [`HUM`] times a second: the cells round it are held to a swell
    /// `amp` high (a driven source, so it never builds up past that).
    fn hum(&mut self, c: [f32; 2], amp: f32) {
        let (x0, y0) = ((c[0] / self.scale) as i64, (c[1] / self.scale) as i64);
        // Where the hum is in its swell, in turns: wrapped before it is cut to an f32.
        let turn = (self.time * f64::from(HUM)).fract() as f32;
        let wave = amp * (std::f32::consts::TAU * turn).sin();
        for y in y0 - 1..=y0 + 1 {
            for x in x0 - 1..=x0 + 1 {
                if x >= 0 && y >= 0 && x < self.gw as i64 && y < self.gh as i64 {
                    let i = y as usize * self.gw + x as usize;
                    if !self.solid[i] {
                        self.u[i] = wave;
                    }
                }
            }
        }
    }

    /// One leapfrog step of the wave equation; the frame's rim reflects (its sponge takes
    /// the wave first), walls hold still.
    fn leapfrog(&mut self) {
        let (gw, gh) = (self.gw, self.gh);
        for y in 0..gh {
            for x in 0..gw {
                let i = y * gw + x;
                if self.solid[i] {
                    self.prev[i] = 0.0;
                    continue;
                }
                let here = self.u[i];
                let l = if x > 0 { self.u[i - 1] } else { here };
                let r = if x + 1 < gw { self.u[i + 1] } else { here };
                let t = if y > 0 { self.u[i - gw] } else { here };
                let b = if y + 1 < gh { self.u[i + gw] } else { here };
                let lap = l + r + t + b - 4.0 * here;
                let next = (2.0 * here - self.prev[i] + self.c2[i] * lap) * self.keep[i];
                self.prev[i] = if next.is_finite() {
                    next.clamp(-CLAMP, CLAMP)
                } else {
                    0.0
                };
            }
        }
        std::mem::swap(&mut self.u, &mut self.prev);
    }

    /// Draws the crests in `color` (the troughs faintly) onto true black: still water is clear.
    pub fn render(&self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        let alpha = alpha * (0.4 + 0.6 * drive.strength());
        let gw = self.gw;
        let last_x = gw - 1;
        let last_y = self.gh - 1;
        for (y, &(gy, ty)) in self.rows.iter().enumerate() {
            let (r0, r1) = (gy * gw, (gy + 1).min(last_y) * gw);
            for (x, &(gx, tx)) in self.cols.iter().enumerate() {
                let gx1 = (gx + 1).min(last_x);
                let top = self.u[r0 + gx] * (1.0 - tx) + self.u[r0 + gx1] * tx;
                let bottom = self.u[r1 + gx] * (1.0 - tx) + self.u[r1 + gx1] * tx;
                let v = top * (1.0 - ty) + bottom * ty;
                let lift = light::smoothstep(0.08, 0.6, f64::from(v.abs())) as f32;
                if lift <= 0.0 {
                    continue;
                }
                let (shade, white) = if v > 0.0 {
                    (lift, 0.5 * (lift - 0.6).max(0.0))
                } else {
                    (lift * 0.35, 0.0)
                };
                light::blend(
                    out,
                    x as i64,
                    y as i64,
                    light::tint(rgb, alpha * shade, white),
                );
            }
        }
        light::finish(out);
    }

    /// The grid's size in cells.
    #[must_use]
    pub fn grid(&self) -> (usize, usize) {
        (self.gw, self.gh)
    }

    /// The sum of the squared heights of the cells whose centres lie in `[x0, x1) x [y0, y1)`
    /// (source pixels).
    #[must_use]
    pub fn energy_in(&self, area: [f32; 4]) -> f32 {
        let [x0, y0, x1, y1] = area;
        self.u
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let px = ((i % self.gw) as f32 + 0.5) * self.scale;
                let py = ((i / self.gw) as f32 + 0.5) * self.scale;
                px >= x0 && px < x1 && py >= y0 && py < y1
            })
            .map(|(_, v)| v * v)
            .sum()
    }

    /// The highest crest or deepest trough.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.u.iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    /// Whether every height is a number within the clamp.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.u
            .iter()
            .chain(&self.prev)
            .all(|v| v.is_finite() && v.abs() <= CLAMP)
    }

    /// How many steps the last frame took.
    #[must_use]
    pub fn steps_taken(&self) -> usize {
        self.steps_taken
    }

    /// Sets how long the water has run, for a test of a room left running for weeks.
    #[cfg(test)]
    pub(crate) fn set_clock(&mut self, seconds: f64) {
        self.time = seconds;
    }

    /// The water's height in the cell over `p` (source pixels).
    #[cfg(test)]
    pub(crate) fn height_at(&self, p: [f32; 2]) -> f32 {
        let (x, y) = ((p[0] / self.scale) as usize, (p[1] / self.scale) as usize);
        self.u[y.min(self.gh - 1) * self.gw + x.min(self.gw - 1)]
    }

    /// The capacities of every buffer: unchanged from one frame to the next once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 7] {
        [
            self.u.capacity(),
            self.prev.capacity(),
            self.people_was.capacity(),
            self.people.capacity(),
            self.cols.capacity(),
            self.rows.capacity(),
            self.spots.capacity(),
        ]
    }
}

#[cfg(test)]
#[path = "ripples_tests.rs"]
mod tests;
