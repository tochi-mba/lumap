//! The flowers of Hold still: four kinds, from bud to wide open and leaning three
//! ways, their leaves and their loose petals, each modelled once as thin curved petals in
//! three dimensions and kept as a small picture of light.
//!
//! A picture holds no colour. Each point says how much light is on the petal, how pale the
//! petal is there, how much of the golden heart shows and how much is covered, so one set of
//! pictures serves every colour. Each is worked out the first time it is wanted, in a few
//! thousandths of a second, kept for the whole app, and the same every time.

use crate::physics::rng::Rng;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// The side of a picture, in pixels.
const SIDE: usize = 80;
/// The side it is worked out at, before it is made half as big and smooth.
const FINE: usize = SIDE * 2;
/// Where each smaller copy of a picture starts, and its side.
const LEVELS: [(usize, usize); 4] = [(0, 80), (6400, 40), (8000, 20), (8400, 10)];
/// The points of one picture with its smaller copies.
const STRIDE: usize = 8500;
/// How many kinds of flower there are.
pub(super) const KINDS: usize = 4;
/// How many steps lie between a bud and an open flower.
const STAGES: usize = 7;
/// How far a flower leans away from the room, in radians.
const LEANS: [f32; 3] = [0.0, 0.5, 0.95];
/// How many ways a loose petal is turned.
const TURNS: usize = 8;
/// Where the leaves and the loose petals start among the pictures.
const LEAVES: usize = KINDS * STAGES * LEANS.len();
const LOOSE: usize = LEAVES + 2;
/// An open flower's radius as a share of half its picture.
pub(super) const FILLS: f32 = 0.93;
/// The most light and the most heart a point holds: what 255 stands for.
pub(super) const MOST_LIGHT: f32 = 1.6;
/// The rows and columns of points a petal is laid out in.
const ACROSS: usize = 46;
const ALONG: usize = 46;
/// How finely what runs along a petal is worked out.
const STEPS: usize = 65;
/// Where the light comes from: over the left shoulder.
const SUN: [f32; 3] = [-0.42, -0.52, 0.74];

/// Smooth step from 0 at `from` to 1 at `to`.
pub(super) fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// One picture at the size it is drawn at: its points (light, pale, heart, cover, each
/// multiplied by the cover) and its side.
#[derive(Clone, Copy)]
pub(super) struct Picture<'a> {
    pub points: &'a [[u8; 4]],
    pub side: usize,
}

/// A flower on its way open: a step of it, and the next with how far it has come in.
pub(super) type Opening<'a> = (Picture<'a>, Option<(Picture<'a>, f32)>);

/// How many pictures there are.
const COUNT: usize = LOOSE + TURNS;

/// Every picture, each empty until it is first wanted.
pub(super) struct Blossoms {
    pictures: [OnceLock<Vec<[u8; 4]>>; COUNT],
}

impl Blossoms {
    const fn new() -> Self {
        Self {
            pictures: [const { OnceLock::new() }; COUNT],
        }
    }

    /// The pictures, shared by the whole app.
    pub(super) fn get() -> &'static Self {
        static ALL: Blossoms = Blossoms::new();
        &ALL
    }

    /// The points of picture `which`, with its smaller copies.
    fn draw(which: usize) -> Vec<[u8; 4]> {
        let mut model = Model::new();
        if which < LEAVES {
            let (flower, lean) = (which / LEANS.len(), LEANS[which % LEANS.len()]);
            let open = (flower % STAGES) as f32 / (STAGES - 1) as f32;
            model.flower(flower / STAGES, open, lean);
        } else if which < LOOSE {
            model.leaf(if which == LEAVES { 10.0 } else { 45.0 });
        } else {
            model.loose(-1.05 + 2.1 * (which - LOOSE) as f32 / (TURNS - 1) as f32);
        }
        model.picture()
    }

    /// Picture `which`, the copy of it that suits a drawing `size` pixels across.
    fn picture(&self, which: usize, size: f32) -> Picture<'_> {
        let fits = |l: &&(usize, usize)| l.1 as f32 >= size * 0.95;
        let (from, side) = LEVELS.iter().rev().find(fits).copied().unwrap_or(LEVELS[0]);
        let which = which.min(COUNT - 1);
        let points = self.pictures[which].get_or_init(|| Self::draw(which));
        Picture {
            points: &points[from..from + side * side],
            side,
        }
    }

    /// A flower of `kind`, `open` from 0 (a bud) to 1, leaning the `lean`th way: the step it
    /// has reached, and how far it is into the next.
    pub(super) fn flower(&self, kind: usize, open: f32, lean: usize, size: f32) -> Opening<'_> {
        let at = open.clamp(0.0, 1.0) * (STAGES - 1) as f32;
        let (stage, into) = (at as usize, at.fract());
        let lean = lean.min(LEANS.len() - 1);
        let which = |stage: usize| (kind.min(KINDS - 1) * STAGES + stage) * LEANS.len() + lean;
        // So near a step that nobody can tell is that step.
        if into > 0.97 {
            return (self.picture(which(stage + 1), size), None);
        }
        let next = (into > 0.03).then(|| (self.picture(which(stage + 1), size), into));
        (self.picture(which(stage), size), next)
    }

    /// One of the two leaves.
    pub(super) fn leaf(&self, which: usize, size: f32) -> Picture<'_> {
        self.picture(LEAVES + which % 2, size)
    }

    /// A loose petal turned `turn` of the way over, 0 to 1.
    pub(super) fn loose(&self, turn: f32, size: f32) -> Picture<'_> {
        let turn = (turn.clamp(0.0, 1.0) * TURNS as f32) as usize;
        self.picture(LOOSE + turn.min(TURNS - 1), size)
    }
}

/// One petal: where it starts, how it bends and how it is cut. Angles are radians from the
/// flower's own axis; lengths are shares of an open flower's radius.
#[derive(Clone, Copy)]
struct Petal {
    round: f32,
    out: f32,
    up: f32,
    long: f32,
    wide: f32,
    bend: [f32; 2],
    cup: f32,
    ruffle: f32,
    notch: f32,
    point: f32,
    phase: f32,
    lean: f32,
    pale: f32,
    light: f32,
}

/// A ring of petals that open together.
struct Ring {
    petals: usize,
    out: f32,
    up: f32,
    long: f32,
    wide: f32,
    /// How the petals bend as a bud and wide open, in degrees, at their foot and tip.
    closed: [f32; 2],
    opened: [f32; 2],
    cup: f32,
    ruffle: f32,
    notch: f32,
    point: f32,
    pale: f32,
    turned: f32,
    light: f32,
}

/// One row of a flower's table of rings.
const fn ring(
    petals: usize,
    [out, up, long, wide]: [f32; 4],
    closed: [f32; 2],
    opened: [f32; 2],
    [cup, ruffle, notch, point]: [f32; 4],
    [pale, turned, light]: [f32; 3],
) -> Ring {
    Ring {
        petals,
        out,
        up,
        long,
        wide,
        closed,
        opened,
        cup,
        ruffle,
        notch,
        point,
        pale,
        turned,
        light,
    }
}

/// Cherry blossom: two rings of notched petals.
const CHERRY: [Ring; 2] = [
    ring(
        5,
        [0.05, 0.0, 0.94, 0.52],
        [12.0, -28.0],
        [66.0, 92.0],
        [0.55, 0.05, 0.13, 0.16],
        [0.75, 0.0, 1.0],
    ),
    ring(
        5,
        [0.04, 0.05, 0.62, 0.42],
        [8.0, -30.0],
        [52.0, 84.0],
        [0.7, 0.05, 0.10, 0.16],
        [0.8, 0.5, 0.96],
    ),
];
/// Peony: ring in ring, closing toward the middle.
const PEONY: [Ring; 6] = [
    ring(
        7,
        [0.10, -0.05, 0.98, 0.52],
        [16.0, -25.0],
        [74.0, 98.0],
        [0.75, 0.09, 0.05, 0.22],
        [0.25, 0.0, 0.92],
    ),
    ring(
        7,
        [0.09, 0.02, 0.86, 0.47],
        [14.0, -26.0],
        [58.0, 82.0],
        [1.0, 0.09, 0.05, 0.22],
        [0.3, 0.5, 0.96],
    ),
    ring(
        6,
        [0.07, 0.07, 0.70, 0.42],
        [10.0, -28.0],
        [42.0, 62.0],
        [1.25, 0.08, 0.05, 0.22],
        [0.35, 0.2, 1.0],
    ),
    ring(
        6,
        [0.05, 0.11, 0.54, 0.36],
        [8.0, -30.0],
        [26.0, 40.0],
        [1.5, 0.07, 0.05, 0.2],
        [0.4, 0.7, 1.04],
    ),
    ring(
        5,
        [0.03, 0.14, 0.40, 0.29],
        [6.0, -34.0],
        [12.0, 14.0],
        [1.7, 0.05, 0.03, 0.2],
        [0.55, 0.1, 1.1],
    ),
    ring(
        4,
        [0.01, 0.15, 0.30, 0.2],
        [4.0, -40.0],
        [4.0, -14.0],
        [1.8, 0.03, 0.0, 0.2],
        [0.7, 0.6, 1.15],
    ),
];
/// Lotus: three rings of pointed petals.
const LOTUS: [Ring; 3] = [
    ring(
        9,
        [0.10, -0.04, 1.0, 0.27],
        [14.0, -16.0],
        [72.0, 80.0],
        [1.0, 0.0, 0.0, 0.62],
        [-0.1, 0.0, 0.93],
    ),
    ring(
        8,
        [0.09, 0.03, 0.86, 0.26],
        [12.0, -17.0],
        [52.0, 56.0],
        [1.15, 0.0, 0.0, 0.62],
        [-0.05, 0.5, 0.98],
    ),
    ring(
        7,
        [0.07, 0.09, 0.68, 0.23],
        [9.0, -18.0],
        [33.0, 30.0],
        [1.3, 0.0, 0.0, 0.6],
        [0.0, 0.2, 1.04],
    ),
];
/// Cosmos: eight broad petals round a dotted middle.
const COSMOS: [Ring; 1] = [ring(
    8,
    [0.10, 0.0, 0.93, 0.36],
    [10.0, -22.0],
    [76.0, 94.0],
    [0.45, 0.035, 0.05, 0.12],
    [-0.15, 0.0, 1.0],
)];

/// What a point of the model shows.
#[derive(Clone, Copy, Default)]
struct Shown {
    light: f32,
    pale: f32,
    heart: f32,
    glow: f32,
}

/// The height of a point nothing covers.
const NOTHING: f32 = -9.0;

/// The model a picture is taken of: the highest thing at each point, and how many petals lie
/// over each other there.
struct Model {
    high: Vec<f32>,
    shown: Vec<Shown>,
    layers: Vec<u8>,
    mark: Vec<u32>,
    petal: u32,
    /// How many pixels each way a petal's point covers, so none between two is missed.
    broad: usize,
    laid: Vec<[f32; 3]>,
    soft: Vec<f32>,
    spare: Vec<f32>,
    level: Vec<f32>,
    shade: Vec<f32>,
}

/// What runs along a petal of any kind: how wide it is, how much of the light in the flower's
/// heart reaches it and how deep its veins are.
fn along(v: f32) -> [f32; 3] {
    let wide = (std::f32::consts::PI * 0.62 * v.max(0.0).powf(0.8)).sin();
    let vein = 0.06 * smooth(0.1, 0.5, v) * (1.0 - 0.4 * v);
    [0.1 + 0.9 * wide.max(0.0).powf(0.9), (-3.2 * v).exp(), vein]
}

impl Model {
    fn new() -> Self {
        let n = FINE * FINE;
        Self {
            high: vec![NOTHING; n],
            shown: vec![Shown::default(); n],
            layers: vec![0; n],
            mark: vec![0; n],
            petal: 0,
            broad: 2,
            laid: vec![[0.0; 3]; (ACROSS + 1) * (ALONG + 1)],
            soft: vec![0.0; n],
            spare: vec![0.0; n],
            level: vec![0.0; n],
            shade: vec![0.0; n],
        }
    }

    fn flower(&mut self, kind: usize, open: f32, lean: f32) {
        // The same flower at every stage and lean.
        let mut rng = Rng::new(977 + 131 * kind as u64);
        let rings: &[Ring] = match kind {
            0 => &CHERRY,
            1 => &PEONY,
            2 => &LOTUS,
            _ => &COSMOS,
        };
        for r in rings {
            for i in 0..r.petals {
                let mut odd = |size: f32| (rng.unit() as f32 * 2.0 - 1.0) * size;
                let round = TAU * (i as f32 + r.turned) / r.petals as f32 + odd(0.08);
                let (long, up, tip) = (1.0 + odd(0.08), odd(0.015), odd(0.12));
                let grown = mix(0.62, 1.0, open);
                let bend = |k: usize| mix(r.closed[k], r.opened[k], open).to_radians();
                self.petal(&Petal {
                    round,
                    out: r.out,
                    up: r.up + up,
                    long: r.long * long * grown,
                    wide: r.wide * grown,
                    bend: [bend(0), bend(1) + tip * open],
                    cup: mix(2.1, r.cup, open),
                    ruffle: r.ruffle * open,
                    notch: r.notch,
                    point: r.point,
                    phase: odd(3.0) + 3.0,
                    lean,
                    pale: r.pale,
                    light: r.light,
                });
            }
        }
        self.heart(kind, open, lean, &mut rng);
    }

    /// The stamens and the seeds in the middle of an opening flower.
    fn heart(&mut self, kind: usize, open: f32, lean: f32, rng: &mut Rng) {
        // Seeds sit on a spiral, each a golden angle on from the last.
        let spiral = |i: usize, n: usize, r: f32| {
            let (s, c) = (2.399_96 * i as f32).sin_cos();
            let far = r * ((i as f32 + 0.5) / n as f32).sqrt();
            (far * c, far * s, far / r)
        };
        match kind {
            0 if open > 0.35 => {
                self.dot([0.0, 0.0, 0.12], 0.07, 0.8, lean);
                for i in 0..16 {
                    let mut odd = |size: f32| (rng.unit() as f32 * 2.0 - 1.0) * size;
                    let (s, c) = (TAU * i as f32 / 16.0 + odd(0.2)).sin_cos();
                    let far = mix(0.05, 0.28 + odd(0.08), open);
                    let up = mix(0.3, 0.34, open) + odd(0.04);
                    self.dot([far * c, far * s, up], 0.034, 1.15, lean);
                    self.dot([far * 0.6 * c, far * 0.6 * s, up * 0.75], 0.013, 0.6, lean);
                }
            }
            2 if open > 0.45 => {
                self.dot([0.0, 0.0, 0.16], 0.11, 0.75, lean);
                for i in 0..22 {
                    let (x, y, _) = spiral(i, 22, 0.21);
                    self.dot([x, y, 0.24 + 0.02 * (i % 3) as f32], 0.026, 1.15, lean);
                }
            }
            3 if open > 0.3 => {
                for i in 0..44 {
                    let (x, y, far) = spiral(i, 44, 0.185);
                    let up = 0.12 + 0.07 * (1.0 - far);
                    self.dot([x, y, up], 0.03, 0.7 + 0.45 * far, lean);
                }
            }
            _ => {}
        }
    }

    fn leaf(&mut self, bend: f32) {
        self.broad = 4;
        self.petal(&Petal {
            round: 0.0,
            out: -0.95,
            up: 0.0,
            long: 1.9,
            wide: 0.42,
            bend: [80f32.to_radians(), (80.0 + bend).to_radians()],
            cup: 0.7,
            ruffle: 0.03,
            notch: 0.0,
            point: 0.75,
            phase: 1.0,
            lean: 0.0,
            pale: 0.0,
            light: 1.0,
        });
    }

    fn loose(&mut self, turn: f32) {
        self.broad = 3;
        self.petal(&Petal {
            round: 0.0,
            out: -0.85,
            up: 0.0,
            long: 1.7,
            wide: 0.72,
            bend: [65f32.to_radians(), 118f32.to_radians()],
            cup: 0.9,
            ruffle: 0.05,
            notch: 0.1,
            point: 0.18,
            phase: 1.0,
            lean: turn,
            pale: 0.5,
            light: 1.0,
        });
    }

    /// Lays one petal's points out in space, then puts them on the model.
    fn petal(&mut self, p: &Petal) {
        // The line down its middle: how far out, how high, and which way it runs.
        let mut line = [[0.0f32; 4]; STEPS];
        let step = p.long / (STEPS - 1) as f32;
        let (mut out, mut up, mut last) = (0.0, 0.0, (0.0, 0.0));
        for (i, l) in line.iter_mut().enumerate() {
            let k = i as f32 / (STEPS - 1) as f32;
            let way = (p.bend[0] + (p.bend[1] - p.bend[0]) * k * (0.3 + 0.7 * k)).sin_cos();
            if i > 0 {
                out += (way.0 + last.0) * 0.5 * step;
                up += (way.1 + last.1) * 0.5 * step;
            }
            last = way;
            *l = [out, up, way.0, way.1];
        }
        let table: [[f32; 3]; STEPS] =
            std::array::from_fn(|i| along(i as f32 / (STEPS - 1) as f32));
        let (round, lean) = (p.round.sin_cos(), p.lean.sin_cos());
        let curl = p.cup / p.wide;
        for j in 0..=ALONG {
            for i in 0..=ACROSS {
                let u = 2.0 * i as f32 / ACROSS as f32 - 1.0;
                let v = j as f32 / ALONG as f32 * cut(p, u);
                let at = v * (STEPS - 1) as f32;
                let a = (at as usize).min(STEPS - 2);
                let k = at - a as f32;
                let mid: [f32; 4] = std::array::from_fn(|c| mix(line[a][c], line[a + 1][c], k));
                let wide = mix(table[a][0], table[a + 1][0], k);
                let (s, c) = (curl * u * p.wide * wide).sin_cos();
                let wave = (u * 5.0 + p.phase + v * 4.0).sin() * v * v * (0.25 + u * u);
                let (side, inward) = (s / curl, (1.0 - c) / curl + p.ruffle * wave);
                let far = p.out + mid[0] - mid[3] * inward;
                let high = p.up + mid[1] + mid[2] * inward;
                let x = far * round.1 - side * round.0;
                let y = far * round.0 + side * round.1;
                self.laid[j * (ACROSS + 1) + i] =
                    [x, y * lean.1 - high * lean.0, y * lean.0 + high * lean.1];
            }
        }
        self.petal += 1;
        for j in 0..=ALONG {
            for i in 0..=ACROSS {
                self.put(p, &table, i, j);
            }
        }
    }

    /// Puts one laid point of a petal on the model.
    fn put(&mut self, p: &Petal, table: &[[f32; 3]; STEPS], i: usize, j: usize) {
        let at = self.laid[j * (ACROSS + 1) + i];
        let half = FINE as f32 / 2.0;
        let (x, y) = (
            (half + at[0] * half * FILLS - 0.5).floor(),
            (half + at[1] * half * FILLS - 0.5).floor(),
        );
        let broad = self.broad;
        let last = (FINE + 1 - broad) as f32;
        if !(x >= 0.0 && y >= 0.0 && x < last && y < last) {
            return;
        }
        let from = y as usize * FINE + x as usize;
        let mut shown = None;
        for o in (0..broad * broad).map(|k| from + k / broad * FINE + k % broad) {
            if self.mark[o] != self.petal {
                self.mark[o] = self.petal;
                self.layers[o] = self.layers[o].saturating_add(1);
            }
            if at[2] > self.high[o] {
                self.high[o] = at[2];
                self.shown[o] = *shown.get_or_insert_with(|| lit(&self.laid, p, table, i, j));
            }
        }
    }

    /// A round stamen or seed at `at`, `r` across, `light` bright.
    fn dot(&mut self, at: [f32; 3], r: f32, light: f32, lean: f32) {
        let half = FINE as f32 / 2.0;
        let (s, c) = lean.sin_cos();
        let high = at[1] * s + at[2] * c;
        let centre = [
            half + at[0] * half * FILLS,
            half + (at[1] * c - at[2] * s) * half * FILLS,
        ];
        let size = (r * half * FILLS).max(0.9);
        let span = |c: f32| {
            let from = (c - size).floor().max(0.0) as usize;
            from..((c + size).ceil().max(0.0) as usize).min(FINE)
        };
        for y in span(centre[1]) {
            for x in span(centre[0]) {
                let dx = (x as f32 + 0.5 - centre[0]) / size;
                let dy = (y as f32 + 0.5 - centre[1]) / size;
                let d2 = dx * dx + dy * dy;
                if d2 > 1.0 {
                    continue;
                }
                let h = (1.0 - d2).sqrt();
                let o = y * FINE + x;
                if high + h * r > self.high[o] {
                    self.high[o] = high + h * r;
                    let on = (0.4 * h - 0.35 * dx - 0.4 * dy + 0.55).clamp(0.0, 1.2);
                    self.shown[o] = Shown {
                        heart: light * (0.35 + 0.65 * on),
                        ..Shown::default()
                    };
                }
            }
        }
    }

    /// Finds what lies in the shade of something higher close by: what tells one petal from
    /// the next.
    fn find_shade(&mut self) {
        let over = |z: &&f32| **z > NOTHING + 1.0;
        let floor = self.high.iter().filter(over).copied().fold(9.0, f32::min);
        for (l, z) in self.level.iter_mut().zip(&self.high) {
            *l = z.max(floor);
        }
        self.shade.fill(0.0);
        for (radius, hard) in [(3, 3.4), (8, 1.6)] {
            self.soft.copy_from_slice(&self.level);
            for _ in 0..2 {
                average(&self.soft, &mut self.spare, radius, 1, FINE);
                average(&self.spare, &mut self.soft, radius, FINE, 1);
            }
            for ((s, soft), own) in self.shade.iter_mut().zip(&self.soft).zip(&self.level) {
                *s = s.max(((soft - own) * hard).clamp(0.0, 1.0));
            }
        }
    }

    /// Takes the picture, half the size, with its smaller copies.
    fn picture(mut self) -> Vec<[u8; 4]> {
        self.find_shade();
        let mut points = Vec::with_capacity(STRIDE);
        let mut now = vec![[0.0f32; 4]; SIDE * SIDE];
        for (o, (high, shown)) in self.high.iter().zip(&self.shown).enumerate() {
            if *high <= NOTHING + 1.0 {
                continue;
            }
            let lit = 1.0 - 0.74 * self.shade[o];
            // Light comes through one petal, less through two.
            let through = match self.layers[o] {
                0 | 1 => 1.14,
                2 => 1.0,
                _ => 0.92,
            };
            let light = shown.light * lit * through + 0.45 * shown.glow * lit.sqrt();
            let to = &mut now[o / FINE / 2 * SIDE + o % FINE / 2];
            to[0] += (light / MOST_LIGHT).min(1.0) / 4.0;
            to[1] += shown.pale.clamp(0.0, 1.0) / 4.0;
            to[2] += (shown.heart * lit / MOST_LIGHT).min(1.0) / 4.0;
            to[3] += 0.25;
        }
        let byte = |v: f32| (v * 255.0 + 0.5) as u8;
        let mut side = SIDE;
        points.extend(now.iter().map(|p| p.map(byte)));
        for _ in 1..LEVELS.len() {
            let half = side / 2;
            for i in 0..half * half {
                let o = i / half * 2 * side + i % half * 2;
                let four = [now[o], now[o + 1], now[o + side], now[o + side + 1]];
                now[i] = std::array::from_fn(|c| four.iter().map(|p| p[c]).sum::<f32>() / 4.0);
            }
            side = half;
            points.extend(now[..side * side].iter().map(|p| p.map(byte)));
        }
        points
    }
}

/// How far a petal reaches at `u` across it (-1 to 1), as a share of its length.
fn cut(p: &Petal, u: f32) -> f32 {
    let m = u.abs();
    let notch = p.notch * (-(u / 0.16).powi(2)).exp();
    1.0 - p.point * m * m.sqrt() * (0.6 + 0.4 * m) - notch
}

/// What point `(i, j)` of the petal laid out in `laid` shows.
fn lit(laid: &[[f32; 3]], p: &Petal, table: &[[f32; 3]; STEPS], i: usize, j: usize) -> Shown {
    let at = |i: usize, j: usize| laid[j * (ACROSS + 1) + i];
    let span = |a: [f32; 3], b: [f32; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let a = span(at(i.saturating_sub(1), j), at((i + 1).min(ACROSS), j));
    let b = span(at(i, j.saturating_sub(1)), at(i, (j + 1).min(ALONG)));
    let n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() + 1e-9;
    // The side that is seen, whichever that is.
    let side = if n[2] < 0.0 { -1.0 } else { 1.0 };
    let facing = (n[0] * SUN[0] + n[1] * SUN[1] + n[2] * SUN[2]) * side / long;
    let facing = facing.clamp(0.0, 1.0);
    let u = 2.0 * i as f32 / ACROSS as f32 - 1.0;
    let v = j as f32 / ALONG as f32 * cut(p, u);
    let [_, glow, vein] = table[((v * (STEPS - 1) as f32).round() as usize).min(STEPS - 1)];
    let rim = smooth(0.82, 1.0, u.abs()).max(smooth(0.88, 1.0, j as f32 / ALONG as f32));
    let light = 0.24
        + 0.8 * facing * (0.72 + 0.28 * facing)
        + vein * (u * 24.0 + v * 2.0).sin()
        + 0.15 * rim;
    Shown {
        light: light * p.light,
        pale: p.pale * (1.0 - smooth(0.0, 0.6, v)) + 0.38 * rim,
        heart: 0.0,
        glow,
    }
}

/// The running average of `from`, `radius` points each way, along lines whose points are
/// `step` apart and which start `line` apart.
fn average(from: &[f32], to: &mut [f32], radius: usize, step: usize, line: usize) {
    let share = 1.0 / (2 * radius + 1) as f32;
    for l in 0..FINE {
        let at = |i: usize| l * line + i.min(FINE - 1) * step;
        let mut sum = from[at(0)] * (radius + 1) as f32;
        sum += (1..=radius).map(|i| from[at(i)]).sum::<f32>();
        for i in 0..FINE {
            to[at(i)] = sum * share;
            sum += from[at(i + radius + 1)] - from[at(i.saturating_sub(radius))];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flower_opens_and_every_picture_is_solid_and_the_same_twice() {
        let all = Blossoms::get();
        assert_eq!(Blossoms::draw(3).len(), STRIDE);
        assert_eq!(Blossoms::draw(3), Blossoms::draw(3));
        let covered = |p: Picture<'_>| p.points.iter().filter(|q| q[3] > 127).count();
        for kind in 0..KINDS {
            let mut last = 0;
            for stage in 0..STAGES {
                let open = stage as f32 / (STAGES - 1) as f32;
                let now = covered(all.flower(kind, open, 0, 80.0).0);
                assert!(now > last, "kind {kind} at {open}: {now} after {last}");
                last = now;
            }
            assert!(last > SIDE * SIDE / 4, "kind {kind} is open: {last}");
            // Petals are told apart: there is deep shade and bright light on an open one.
            let (open, next) = all.flower(kind, 1.0, 0, 80.0);
            assert!(next.is_none());
            let light = |want: fn(u8) -> bool| {
                let solid = open.points.iter().filter(|q| q[3] == 255);
                solid.filter(|q| want(q[0])).count()
            };
            assert!(light(|l| l < 80) > 20 && light(|l| l > 140) > 100, "{kind}");
        }
        for p in [all.leaf(0, 80.0), all.leaf(1, 80.0), all.loose(0.4, 80.0)] {
            // Whole: no hole between two solid points of a row.
            for row in p.points.chunks(p.side) {
                let solid = |q: &[u8; 4]| q[3] > 0;
                let from = row.iter().position(solid).unwrap_or(0);
                let to = row.iter().rposition(solid).unwrap_or(0);
                assert!(row[from..to].iter().all(solid) || to == 0);
            }
            assert!(p.points.iter().all(|q| q[3] > 0 || *q == [0; 4]));
        }
        // Between two steps the next one comes in bit by bit.
        let half = all.flower(0, 0.75, 0, 80.0).1;
        assert!(half.is_some_and(|(_, into)| (into - 0.5).abs() < 1e-3));
        // The copy that suits the size, and never past the ends.
        assert_eq!(all.loose(0.5, 12.0).side, 20);
        assert_eq!(all.leaf(5, 500.0).side, SIDE);
        assert_eq!(all.flower(99, f32::NAN, 9, 1.0).0.side, 10);
    }
}
