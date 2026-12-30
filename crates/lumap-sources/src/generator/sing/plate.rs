//! The plate that sings: how a surface of a given shape shakes for a note, and where a grain
//! on it comes to rest.
//!
//! A thin plate driven at one pitch shakes in several of its own ways at once, the nearer to
//! the pitch the more. Sand is thrown off the parts that move and lies along the lines that do
//! not (Chladni's figures); powder fine enough to ride the air gathers where it moves most.
//! Both are worked out here for a rectangle, driven from its middle, edges and corners, and for
//! a round table, which shakes in petals. The shape of the plate is all that decides a figure,
//! besides the note, so a door has its own and a poster another, and a note always gives the
//! same one.

use std::f32::consts::{PI, TAU};

/// Points of the field along the plate's long side.
const FIELD: usize = 128;
/// The lowest and highest step a figure is drawn for: the low E of a bass voice and the top of
/// a soprano. A note past either end is folded in by octaves.
pub(super) const STEPS: std::ops::RangeInclusive<i32> = 0..=52;
/// The key (as a keyboard numbers it) of step 0.
pub(super) const FIRST_KEY: i32 = 39;
/// How many still lines cross the plate, about, at step 0, and how fast they grow by the
/// octave: slower than on real brass, so the top notes are lace and never a grey mesh.
const LINES: f32 = 5.4;
const LINES_AN_OCTAVE: f32 = 0.27;
/// How many petals a round plate opens, by the step in its octave.
const PETALS: [usize; 12] = [6, 5, 8, 6, 7, 4, 8, 5, 6, 10, 8, 12];
/// Where a plate is driven, by step: how much from its middle, the middles of its long and its
/// short edges, and its corners. Neighbours differ, so a semitone is a new figure.
const DRIVES: [[f32; 4]; 6] = [
    [1.0, 0.0, 0.0, 0.5],
    [1.0, 0.6, 0.0, 0.0],
    [1.0, 0.0, 0.6, 0.0],
    [0.4, 0.0, 0.0, -1.0],
    [1.0, -0.6, -0.6, 0.0],
    [1.0, 0.5, 0.5, 0.5],
];

/// The step a key is drawn as.
pub(super) fn step_of(key: i32) -> i32 {
    let mut step = key - FIRST_KEY;
    while step < *STEPS.start() {
        step += 12;
    }
    while step > *STEPS.end() {
        step -= 12;
    }
    step
}

/// A plate and how it shakes now. Lengths are in the canvas's square measure: the short side is
/// 1 long and the middle is `(0, 0)`.
#[derive(Debug, Clone)]
pub(super) struct Plate {
    pub(super) ax: f32,
    pub(super) ay: f32,
    pub(super) round: bool,
    /// How far apart its still lines lie, about.
    pub(super) gap: f32,
    gx: usize,
    gy: usize,
    /// How far each point moves, and its slope across and down.
    field: Vec<[f32; 3]>,
    /// Room to work a figure out in.
    ways: Vec<f32>,
    rows: Vec<f32>,
}

impl Plate {
    /// A plate `ax` by `ay`, at rest.
    pub(super) fn new(ax: f32, ay: f32, round: bool) -> Self {
        let long = ax.max(ay);
        let points = |side: f32| ((FIELD as f32 * side / long).round() as usize).max(8);
        let (gx, gy) = (points(ax), points(ay));
        Self {
            ax,
            ay,
            round,
            gap: 0.2,
            gx,
            gy,
            field: vec![[0.0; 3]; gx * gy],
            ways: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// Shakes it at `step`.
    pub(super) fn sing(&mut self, step: i32) {
        let lines =
            LINES * (step as f32 / 12.0 * LINES_AN_OCTAVE).exp2() / (self.ax * self.ay).sqrt();
        self.gap = 1.0 / lines;
        if self.round {
            self.petals(step, lines);
        } else {
            self.bars(step, lines);
        }
        self.even_out();
    }

    /// A rectangle: every even way it can shake, weighed by how near the note it is.
    fn bars(&mut self, step: i32, lines: f32) {
        let ways = |side: f32| (lines * side * 1.5 + 4.0) as usize / 2 + 1;
        let (across, down) = (ways(self.ax), ways(self.ay));
        let drive = DRIVES[step.rem_euclid(6) as usize];
        // The cosines of every way across, then of every way down.
        self.ways.clear();
        for (count, points) in [(across, self.gx), (down, self.gy)] {
            for m in 0..count {
                let turn = PI * (2 * m) as f32 / points as f32;
                self.ways
                    .extend((0..points).map(|i| (turn * (i as f32 + 0.5)).cos()));
            }
        }
        let (wide, tall) = self.ways.split_at(across * self.gx);
        let sign = |m: usize| if m.is_multiple_of(2) { 1.0 } else { -1.0 };
        let doubled = |m: usize| if m > 0 { 2.0 } else { 1.0_f32 };
        let blur = 0.62 * lines;
        self.rows.clear();
        self.rows.resize(down * self.gx, 0.0);
        for n in 0..down {
            let row = &mut self.rows[n * self.gx..(n + 1) * self.gx];
            for m in 0..across {
                let (kx, ky) = ((2 * m) as f32 / self.ax, (2 * n) as f32 / self.ay);
                let off = kx * kx + ky * ky - lines * lines;
                let push =
                    drive[0] * sign(m + n) + drive[1] * sign(m) + drive[2] * sign(n) + drive[3];
                let weight = push * doubled(m) * doubled(n) * off / (off * off + blur * blur);
                for (v, c) in row.iter_mut().zip(&wide[m * self.gx..]) {
                    *v += weight * c;
                }
            }
        }
        for (y, line) in self.field.chunks_exact_mut(self.gx).enumerate() {
            for (x, point) in line.iter_mut().enumerate() {
                point[0] = (0..down)
                    .map(|n| self.rows[n * self.gx + x] * tall[n * self.gy + y])
                    .sum();
            }
        }
    }

    /// A round plate: rings, petals, and petals between those.
    fn petals(&mut self, step: i32, lines: f32) {
        const TABLE: usize = 240;
        /// The table runs a little past the corner of the square round the plate.
        const REACH: f32 = 0.75;
        let petals = PETALS[step.rem_euclid(12) as usize]
            .min((lines * 1.5) as usize)
            .max(3);
        let sign = if step.rem_euclid(2) == 1 { 1.0 } else { -1.0 };
        self.ways.clear();
        for order in [0, petals, 2 * petals] {
            self.ways.extend(
                (0..=TABLE)
                    .map(|i| bessel(order as f32, i as f32 / TABLE as f32 * REACH * PI * lines)),
            );
        }
        let table = |which: usize, r: f32| {
            let at = (r / REACH).min(0.999) * TABLE as f32;
            let i = at as usize;
            let from = which * (TABLE + 1) + i;
            self.ways[from] + (self.ways[from + 1] - self.ways[from]) * (at - i as f32)
        };
        for (i, point) in self.field.iter_mut().enumerate() {
            let x = ((i % self.gx) as f32 + 0.5) / self.gx as f32 - 0.5;
            let y = ((i / self.gx) as f32 + 0.5) / self.gy as f32 - 0.5;
            let (r, turn) = (x.hypot(y), y.atan2(x) + 0.5 * PI);
            let fold = petals as f32 * turn;
            point[0] = table(0, r)
                + sign * 1.7 * table(1, r) * fold.cos()
                + 1.1 * table(2, r) * (2.0 * fold).cos();
        }
    }

    /// Scales the field so its movement is 1 on the whole, and works out its slopes.
    fn even_out(&mut self) {
        let sum: f32 = self.field.iter().map(|p| p[0] * p[0]).sum();
        let scale = (sum / self.field.len() as f32).sqrt().max(1e-9).recip();
        for p in &mut self.field {
            p[0] *= scale;
        }
        let (gx, gy) = (self.gx, self.gy);
        let (hx, hy) = (self.ax / gx as f32, self.ay / gy as f32);
        for y in 0..gy {
            for x in 0..gx {
                let (l, r) = (x.saturating_sub(1), (x + 1).min(gx - 1));
                let (u, d) = (y.saturating_sub(1), (y + 1).min(gy - 1));
                let across = self.field[y * gx + r][0] - self.field[y * gx + l][0];
                let down = self.field[d * gx + x][0] - self.field[u * gx + x][0];
                self.field[y * gx + x][1] = across / ((r - l) as f32 * hx);
                self.field[y * gx + x][2] = down / ((d - u) as f32 * hy);
            }
        }
    }

    /// How far the plate moves at `p`, and its slope there.
    fn at(&self, p: [f32; 2]) -> [f32; 3] {
        let along = |v: f32, side: f32, points: usize| {
            let at = ((v / side + 0.5) * points as f32 - 0.5).clamp(0.0, points as f32 - 1.001);
            (at as usize, at.fract())
        };
        let (x, fx) = along(p[0], self.ax, self.gx);
        let (y, fy) = along(p[1], self.ay, self.gy);
        let i = y * self.gx + x;
        let (a, b) = (&self.field[i], &self.field[i + 1]);
        let (c, d) = (&self.field[i + self.gx], &self.field[i + self.gx + 1]);
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            let low = c[k] + (d[k] - c[k]) * fx;
            top + (low - top) * fy
        })
    }

    /// Whether `p` lies on the plate, off its very edge.
    pub(super) fn holds(&self, p: [f32; 2]) -> bool {
        if self.round {
            (p[0] / self.ax).hypot(p[1] / self.ay) < 0.48
        } else {
            p[0].abs() < 0.5 * self.ax - 0.014 && p[1].abs() < 0.5 * self.ay - 0.014
        }
    }

    /// Where a grain of sand dropped at `p` comes to lie, the way across the line it lies on,
    /// and how broad that line is there (1 for most): sand lies broad where the plate hardly
    /// moves on either side, as where two lines meet. `None` when it would leave the plate or
    /// find no line.
    pub(super) fn sand(&self, mut p: [f32; 2]) -> Option<([f32; 2], [f32; 2], f32)> {
        let most = 0.2 * self.gap;
        for _ in 0..7 {
            let [u, gx, gy] = self.at(p);
            let pull = u / (gx * gx + gy * gy + 2.0);
            let (sx, sy) = (pull * gx, pull * gy);
            let far = sx.hypot(sy);
            let keep = if far > most { most / far } else { 1.0 };
            p = [p[0] - sx * keep, p[1] - sy * keep];
            if far < 1e-4 {
                break;
            }
        }
        let [u, gx, gy] = self.at(p);
        let slope = gx.hypot(gy).max(1e-6);
        let broad = (3.2 / (self.gap * slope)).clamp(0.7, 2.0);
        (u.abs() < 0.10 && self.holds(p)).then_some((p, [gx / slope, gy / slope], broad))
    }

    /// Where fine powder dropped at `p` gathers: the nearest place that moves the most; `None`
    /// when that is off the plate.
    pub(super) fn powder(&self, mut p: [f32; 2]) -> Option<[f32; 2]> {
        for _ in 0..9 {
            let [u, gx, gy] = self.at(p);
            let slope = gx.hypot(gy).max(1e-6);
            let far =
                (0.13 * self.gap).min(slope * 0.05 * self.gap * self.gap) * u.signum() / slope;
            let next = [p[0] + gx * far, p[1] + gy * far];
            if !self.holds(next) {
                break;
            }
            p = next;
        }
        self.holds(p).then_some(p)
    }

    /// A point of the plate from two shares `0..1`, evenly spread.
    pub(super) fn anywhere(&self, a: f32, b: f32) -> [f32; 2] {
        if self.round {
            let (sin, cos) = (a * TAU).sin_cos();
            let r = 0.475 * b.sqrt();
            [r * cos * self.ax, r * sin * self.ay]
        } else {
            [(a - 0.5) * self.ax * 0.97, (b - 0.5) * self.ay * 0.97]
        }
    }
}

/// The Bessel function of the first kind of a whole `order`, by its integral.
fn bessel(order: f32, x: f32) -> f32 {
    const PARTS: usize = 64;
    let sum: f32 = (0..PARTS)
        .map(|i| {
            let t = (i as f32 + 0.5) * PI / PARTS as f32;
            (order * t - x * t.sin()).cos()
        })
        .sum();
    sum / PARTS as f32
}
