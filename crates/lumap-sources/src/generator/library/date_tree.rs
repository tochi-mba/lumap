//! *The tree that knows the date*: a tree grows up from the bottom edge of the surface, runs
//! through a whole year in under a minute, and slows to a stop at today. Blossom, green,
//! orange, bare twigs with snow on them: every leaf has its own days for opening and falling,
//! so the year is one smooth function of the day and its last night meets its first morning.
//! Then it stays on today and lives there: leaves stir, now and then one lets go, and in
//! winter frost glints on the twigs and a robin sits in them.
//!
//! The skeleton is one tree, stretched to the picture: tall and narrow on a door, wide and low
//! on a shelf back. A branch thinner than two pixels is left out, not drawn faint.
//!
//! Safe for a room with people in it by how it is drawn. Every colour is laid over what is
//! under it, never added, so nothing is brighter than the brightest colour below. Nothing in
//! it answers a single beat: the music's slow swell alone moves it. Every sway is slow enough
//! that at ten times the speed no place lights up three times a second.
//!
//! What it costs: the branches are worked out once a size; a frame is one comparison a pixel
//! and a few hundred small ovals.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::{hash, scratch, value_noise};
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::GeneratorKind;
use lumap_core::sun::day_of_year;
use std::f64::consts::TAU;
use std::sync::{Arc, Mutex, PoisonError};

/// How long the tree takes to grow, and then to run through its year, in seconds at speed 1.
const GROWS: f64 = 8.0;
const RUNS: f64 = 52.0;
/// The days in the drawn year; a leap year is squeezed into the same length.
const DAYS: f64 = 365.0;

/// How much of its growing the trunk takes.
const TRUNK_SHARE: f64 = 0.35;

/// How many times the tree forks, and how many leaves it has.
const LEVELS: usize = 7;
const LEAVES: usize = 400;
/// How many places on it glint with frost, and how many leaves may be in the air at once.
const GLINTS: usize = 60;
const FALLING: usize = 24;
/// How wide the trunk is at its foot, in the square measure, and how much thinner each fork is.
const TRUNK: f64 = 0.075;
const THINNER: f64 = 0.7;
/// How far from the sides and the top of the picture the tree stops.
const EDGE: f64 = 0.07;
/// How many sizes of the tree are kept, about a megabyte each: one for every shape of surface
/// it is on in a full room, and a tile's in the Library. More at once than this and each would
/// be worked out again every frame.
const KEPT_SIZES: usize = 16;

const BARK: [f64; 3] = [0.52, 0.36, 0.24];
const SNOW: [f64; 3] = [0.76, 0.83, 0.9];
const GLINT: [f64; 3] = [0.86, 0.9, 0.92];
const PETAL: [f64; 3] = [0.88, 0.64, 0.73];
const PETAL_HEART: [f64; 3] = [0.8, 0.34, 0.45];
const NEW_LEAF: [f64; 3] = [0.5, 0.72, 0.24];
const SUMMER_LEAF: [f64; 3] = [0.2, 0.5, 0.17];
const GOLD_LEAF: [f64; 3] = [0.88, 0.55, 0.12];
const RED_LEAF: [f64; 3] = [0.78, 0.24, 0.07];
const FEATHER: [f64; 3] = [0.42, 0.3, 0.2];
const BREAST: [f64; 3] = [0.85, 0.32, 0.1];
const EYE: [f64; 3] = [0.04, 0.03, 0.03];

/// A straight piece of a branch.
#[derive(Clone, Copy)]
struct Limb {
    a: (f64, f64),
    b: (f64, f64),
    /// How wide it is at `a` and at `b`.
    wide: (f64, f64),
    /// When growth reaches `a` and `b`: 0 at the foot of the trunk, 1 at the last twig.
    grows: (f64, f64),
    /// How many forks it is from the trunk.
    level: usize,
}

/// A branch still to be drawn by [`skeleton`].
struct Shoot {
    at: (f64, f64),
    /// Which way it points, in radians from straight up.
    lean: f64,
    level: usize,
    id: i64,
}

/// How far growth has come, 0 to 1, when the forks of `level` begin: the trunk takes its time.
fn reached(level: usize) -> f64 {
    if level == 0 {
        0.0
    } else {
        TRUNK_SHARE + (1.0 - TRUNK_SHARE) * (level - 1) as f64 / (LEVELS - 1) as f64
    }
}

/// The one tree every picture stretches: its foot at `(0, 0)`, up being up. A branch always
/// comes before the ones that fork from it.
fn skeleton() -> Vec<Limb> {
    let mut limbs = Vec::new();
    let mut shoots = vec![Shoot {
        at: (0.0, 0.0),
        lean: 0.0,
        level: 0,
        id: 1,
    }];
    let mut next = 0;
    while next < shoots.len() {
        let Shoot {
            at,
            lean,
            level,
            id,
        } = shoots[next];
        next += 1;
        let long = 0.32 * 0.8_f64.powi(level as i32) * (0.8 + 0.4 * hash(id, 11, 1));
        let bend = 0.45 * (hash(id, 13, 2) - 0.5);
        let step = |from: (f64, f64), lean: f64| {
            (
                from.0 + 0.5 * long * lean.sin(),
                from.1 + 0.5 * long * lean.cos(),
            )
        };
        let middle = step(at, lean - bend);
        let end = step(middle, lean + bend);
        let foot = TRUNK * THINNER.powi(level as i32);
        let tip = foot * THINNER;
        // The trunk spreads a little where it meets the ground.
        let root = if level == 0 { 1.3 * foot } else { foot };
        let waist = 0.5 * (foot + tip);
        let (begins, ends) = (reached(level), reached(level + 1));
        let half = 0.5 * (begins + ends);
        limbs.push(Limb {
            a: at,
            b: middle,
            wide: (root, waist),
            grows: (begins, half),
            level,
        });
        limbs.push(Limb {
            a: middle,
            b: end,
            wide: (waist, tip),
            grows: (half, ends),
            level,
        });
        if level + 1 < LEVELS {
            let forks: &[f64] = if level == 0 {
                &[-1.0, 0.1, 1.0]
            } else {
                &[-1.0, 1.0]
            };
            for (k, side) in forks.iter().enumerate() {
                let id = id * 3 + k as i64;
                let turn = side * (0.42 + 0.32 * hash(id, 17, 3));
                shoots.push(Shoot {
                    at: end,
                    lean: (0.8 * (lean + bend) + turn).clamp(-1.5, 1.5),
                    level: level + 1,
                    id,
                });
            }
        }
    }
    limbs
}

/// [`skeleton`] stretched to fill canvas `c`, in its square measure: the foot in the middle of
/// the bottom edge, the furthest twigs [`EDGE`] from the top and the sides.
fn fitted(c: &Canvas, big: f64) -> Vec<Limb> {
    let mut limbs = skeleton();
    let (mut side, mut top) = (0.1_f64, 0.1_f64);
    for l in &limbs {
        side = side.max(l.b.0.abs());
        top = top.max(l.b.1);
    }
    let across = (0.5 * c.ax - EDGE) / side;
    let up = (c.ay - EDGE) / top;
    let place = |p: (f64, f64)| (p.0 * across, 0.5 * c.ay - p.1 * up);
    for l in &mut limbs {
        (l.a, l.b) = (place(l.a), place(l.b));
        l.wide = (l.wide.0 * big, l.wide.1 * big);
    }
    limbs
}

/// What the branches are at one pixel.
#[derive(Clone, Copy, Default)]
struct Wood {
    /// How much of the pixel is branch.
    cover: f32,
    /// When growth reaches it, 0 to 1.
    grows: f32,
    /// How lit its bark is.
    shade: f32,
    /// How much of it faces up, where snow lies.
    snow: f32,
}

/// Where a leaf (and in spring a blossom) is, and what is its own about it.
#[derive(Clone, Copy)]
struct Leaf {
    /// `0..1` across and down the picture.
    at: (f64, f64),
    /// When the twig under it has grown, 0 to 1.
    grows: f64,
    /// How long it is, in the square measure.
    size: f64,
    /// Which way it hangs, in radians.
    turn: f64,
    /// How early or late it opens, turns and falls, and how red it goes: each 0 to 1.
    opens: f64,
    falls: f64,
    red: f64,
}

/// The tree worked out for one size of picture.
struct Tree {
    size: (u32, u32),
    wood: Vec<Wood>,
    leaves: Vec<Leaf>,
    /// Where frost glints, and when growth has reached it.
    glints: Vec<((f64, f64), f64)>,
    /// Where the robin's feet are, `0..1` across and down.
    perch: (f64, f64),
    /// How much larger everything is drawn on a picture longer than its short side.
    big: f64,
}

/// The trees worked out so far, the newest last.
static KEPT: Mutex<Vec<Arc<Tree>>> = Mutex::new(Vec::new());

impl Tree {
    /// The tree for canvas `c`: the one kept, or worked out now.
    fn of(c: &Canvas) -> Arc<Self> {
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tree) = kept.iter().find(|t| t.size == (c.w, c.h)) {
            return Arc::clone(tree);
        }
        let tree = Arc::new(Self::grown_for(c));
        if kept.len() >= KEPT_SIZES {
            kept.remove(0);
        }
        kept.push(Arc::clone(&tree));
        tree
    }

    /// Works the tree out for canvas `c`.
    fn grown_for(c: &Canvas) -> Self {
        let big = (c.ax * c.ay).powf(0.25).min(1.6);
        let limbs = fitted(c, big);
        let uv = |p: (f64, f64)| (p.0 / c.ax + 0.5, p.1 / c.ay + 0.5);
        let along = |l: &Limb, f: f64| {
            (
                l.a.0 + (l.b.0 - l.a.0) * f,
                l.a.1 + (l.b.1 - l.a.1) * f,
                l.grows.0 + (l.grows.1 - l.grows.0) * f,
            )
        };
        let twigs: Vec<&Limb> = limbs.iter().filter(|l| l.level >= 4).collect();
        let leaves = (0..LEAVES)
            .map(|n| {
                let k = n as i64;
                let (x, y, grows) = along(twigs[n * twigs.len() / LEAVES], hash(k, 19, 4));
                let off = |z| 0.05 * big * (hash(k, 23, z) - 0.5);
                Leaf {
                    at: uv((x + off(5), y + off(6))),
                    grows,
                    size: big * (0.018 + 0.009 * hash(k, 29, 7)),
                    turn: TAU * hash(k, 31, 8),
                    opens: hash(k, 37, 9),
                    falls: hash(k, 41, 10),
                    red: hash(k, 43, 11),
                }
            })
            .collect();
        let drawn: Vec<&Limb> = limbs.iter().filter(|l| shows(l, c)).collect();
        let glints = (0..GLINTS)
            .filter(|_| !drawn.is_empty())
            .map(|n| {
                let k = n as i64;
                let limb = drawn[(hash(k, 47, 12) * drawn.len() as f64) as usize % drawn.len()];
                let (x, y, grows) = along(limb, hash(k, 53, 13));
                (uv((x, y)), grows)
            })
            .collect();
        // The robin takes the flattest bough that is not a twig.
        let flat = |l: &Limb| (l.b.1 - l.a.1).abs() / ((l.b.0 - l.a.0).abs() + 1e-6);
        let perch = limbs
            .iter()
            .filter(|l| (2..4).contains(&l.level))
            .min_by(|a, b| flat(a).total_cmp(&flat(b)))
            .map_or((0.5, 0.5), |l| {
                let (x, y, _) = along(l, 0.5);
                uv((x, y - 0.25 * (l.wide.0 + l.wide.1)))
            });
        Self {
            size: (c.w, c.h),
            wood: wood(c, &limbs),
            leaves,
            glints,
            perch,
            big,
        }
    }
}

/// Whether a piece of branch is drawn at all: the trunk is, and a branch at least two pixels
/// wide.
fn shows(l: &Limb, c: &Canvas) -> bool {
    l.level == 0 || 0.5 * (l.wide.0 + l.wide.1) >= 2.0 * c.px
}

/// The branches at every pixel of canvas `c`, row by row.
fn wood(c: &Canvas, limbs: &[Limb]) -> Vec<Wood> {
    let mut wood = vec![Wood::default(); c.w as usize * c.h as usize];
    for l in limbs.iter().filter(|l| shows(l, c)) {
        let (dx, dy) = (l.b.0 - l.a.0, l.b.1 - l.a.1);
        let len2 = (dx * dx + dy * dy).max(1e-12);
        let middle = (0.5 * (l.a.0 + l.b.0), 0.5 * (l.a.1 + l.b.1));
        let round = 0.5 * l.wide.0.max(l.wide.1) + c.px;
        c.around(
            (middle.0 / c.ax + 0.5, middle.1 / c.ay + 0.5),
            (0.5 * dx.abs() + round, 0.5 * dy.abs() + round),
            |i, ox, oy| {
                let (x, y) = (middle.0 + ox, middle.1 + oy);
                let f = (((x - l.a.0) * dx + (y - l.a.1) * dy) / len2).clamp(0.0, 1.0);
                let (nx, ny) = (x - l.a.0 - dx * f, y - l.a.1 - dy * f);
                let half = 0.5 * (l.wide.0 + (l.wide.1 - l.wide.0) * f);
                let here = cover(half - nx.hypot(ny), c.px) as f32;
                let w = &mut wood[i];
                // The branch it forks from was drawn first and keeps the joint.
                if here <= w.cover {
                    return;
                }
                // Lit and snowed on by how it leans, never by its round ends: those are inside
                // the next piece, and would show as a band across every joint.
                let len = len2.sqrt();
                let across = (ny * dx - nx * dy) / (len * half);
                let (nx, ny) = (-across * dy / len, across * dx / len);
                let grain = value_noise(x * 60.0, y * 14.0, 0.0) - 0.5;
                *w = Wood {
                    cover: here,
                    grows: (l.grows.0 + (l.grows.1 - l.grows.0) * f) as f32,
                    shade: (0.65 - 0.2 * nx - 0.2 * ny + 0.25 * grain).clamp(0.2, 1.0) as f32,
                    snow: smoothstep(0.05, 0.55, -ny) as f32,
                };
            },
        );
    }
    wood
}

/// The day the tree stops at, `0..365`: the day of the year its dial holds, or while the dial
/// is at nought the day (and the hour of it) the show is on.
fn stops_at(dial: Option<f32>, told: Option<ShowHour>) -> f64 {
    let held = GeneratorKind::DateTree
        .dial()
        .map_or(0.0, |d| d.value(dial));
    if held >= 0.5 {
        return held - 0.5;
    }
    let hour = told.unwrap_or(ShowHour::UNTOLD);
    let (year, month, day) = hour.date;
    let gone = f64::from(day_of_year(year, month, day)) - 1.0 + hour.seconds / 86_400.0;
    gone * (DAYS / f64::from(day_of_year(year, 12, 31)))
}

/// The day of the year `t` seconds in, `0..365`: the day it stops at, a year before, while the
/// tree grows; then the whole year, slowly, faster, slowly; then that day for good.
fn day_at(t: f64, stop: f64) -> f64 {
    let run = smoothstep(0.0, 1.0, (t - GROWS) / RUNS);
    (stop - DAYS * (1.0 - run)).rem_euclid(DAYS)
}

/// How much it is winter on `day`, 0 to 1: snow from early December until early March.
fn cold(day: f64) -> f64 {
    smoothstep(338.0, 354.0, day).max(smoothstep(66.0, 46.0, day))
}

/// How much of its blossom a twig shows on `day`, 0 to 1.
fn blossom(leaf: &Leaf, day: f64) -> f64 {
    let (from, to) = (74.0 + 20.0 * leaf.opens, 113.0 + 16.0 * leaf.falls);
    smoothstep(from, from + 7.0, day) * smoothstep(to + 4.0, to, day)
}

/// How far open a leaf is on `day`, 0 to 1, and how much of it still hangs there.
fn hangs(leaf: &Leaf, day: f64) -> (f64, f64) {
    let from = 100.0 + 24.0 * leaf.opens;
    let to = falls_on(leaf);
    (
        smoothstep(from, from + 16.0, day),
        smoothstep(to + 3.0, to, day),
    )
}

/// The day a leaf lets go.
fn falls_on(leaf: &Leaf) -> f64 {
    286.0 + 48.0 * leaf.falls
}

/// A leaf's colour on `day`: fresh, then deep green, then gold or red.
fn leaf_ink(leaf: &Leaf, day: f64) -> [f64; 3] {
    let green = mix(NEW_LEAF, SUMMER_LEAF, smoothstep(125.0, 165.0, day));
    let gold = mix(GOLD_LEAF, RED_LEAF, leaf.red);
    let turns = 256.0 + 26.0 * leaf.opens;
    mix(green, gold, smoothstep(turns, turns + 14.0, day))
}

/// The share of the leaves that may be in the air that are, on `day`: many as the petals drop
/// and in autumn, one or so all summer, none off a bare tree. `swell` is the music's slow body.
fn in_the_air(day: f64, swell: f64) -> f64 {
    let petals = smoothstep(108.0, 116.0, day) * smoothstep(138.0, 126.0, day);
    let autumn = smoothstep(276.0, 296.0, day) * smoothstep(342.0, 328.0, day);
    let leafy = smoothstep(112.0, 130.0, day) * smoothstep(342.0, 328.0, day);
    0.07 * leafy + 0.8 * petals.max(autumn) + 0.3 * swell * leafy
}

/// `a` turned into `b` by `k`, 0 to 1.
fn mix(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// Lays `ink` over what a pixel shows, `k` (0 to 1) of it: never brighter than the brighter
/// of the two.
#[inline]
fn lay(dot: &mut [f64; 3], ink: [f64; 3], k: f64) {
    *dot = mix(*dot, ink, k);
}

/// The picture being drawn: its canvas and one colour a pixel.
struct Sheet<'a> {
    c: &'a Canvas,
    dots: &'a mut [[f64; 3]],
}

impl Sheet<'_> {
    /// Lays an oval at `at` (`0..1` across and down): half as long and half as wide as `half`
    /// says in the square measure, turned by `turn`, `k` of it there.
    fn oval(&mut self, at: (f64, f64), half: (f64, f64), turn: f64, ink: [f64; 3], k: f64) {
        let (long, short) = half;
        if k <= 0.0 || short < 0.1 * self.c.px {
            return;
        }
        let (s, co) = turn.sin_cos();
        let (px, reach) = (self.c.px, long.max(short) + self.c.px);
        // One thinner than a pixel lights its share of it, so it grows out of nothing.
        let k = k * (short / px).min(1.0);
        let dots = &mut *self.dots;
        self.c.around(at, (reach, reach), |i, dx, dy| {
            let (lx, ly) = (dx * co + dy * s, dy * co - dx * s);
            let e = (lx / long).hypot(ly / short);
            let here = k * cover((1.0 - e) * short, px);
            if here > 0.0 {
                // One side of it catches more light than the other.
                let lit = 0.85 - 0.15 * (ly / short).clamp(-1.0, 1.0);
                lay(&mut dots[i], ink.map(|v| v * lit), here);
            }
        });
    }

    /// Lays a blossom of five petals, `r` from its heart to a petal's tip.
    fn flower(&mut self, at: (f64, f64), r: f64, turn: f64, k: f64) {
        if k <= 0.0 || r < 0.1 * self.c.px {
            return;
        }
        let (px, reach) = (self.c.px, r + self.c.px);
        let k = k * (r / px).min(1.0);
        let dots = &mut *self.dots;
        self.c.around(at, (reach, reach), |i, dx, dy| {
            let off = dx.hypot(dy);
            if off > reach {
                return;
            }
            let petal = r * (0.8 + 0.2 * (5.0 * dy.atan2(dx) + turn).cos());
            let here = k * cover(petal - off, px);
            if here > 0.0 {
                let ink = mix(PETAL_HEART, PETAL, smoothstep(0.1 * r, 0.5 * r, off));
                lay(&mut dots[i], ink, here);
            }
        });
    }
}

/// What a frame is drawn for: the look's clock, the day, how far it has grown and the music.
struct Moment {
    t: f64,
    day: f64,
    /// Past 1 when it is grown, so the last twig is quite there.
    grown: f64,
    /// The slow body of the music, 0 to 1.
    swell: f64,
}

impl Moment {
    /// How much is there of what growth reaches at `grows`.
    fn there(&self, grows: f64) -> f64 {
        smoothstep(grows, grows + 0.05, self.grown)
    }

    /// How far across a leaf is moved, as a share of its length: it stirs in the air and
    /// shivers with the music. The two together come round under 0.29 times a second, so
    /// under three times at ten times the speed.
    fn stirs(&self, own: f64) -> f64 {
        0.2 * (0.5 * self.t + TAU * own).sin()
            + 0.3 * self.swell * (1.3 * self.t + 40.0 * own).sin()
    }
}

/// The look as [`super::render`] draws it: told nothing but the time and the music, it stops
/// at the day of [`ShowHour::UNTOLD`].
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    tuned(t, c, color, pulse, None, None)
}

/// Draws the tree at `t` (seconds on the look's own clock) with its dial at `dial` (the day of
/// the year; nought or `None` is today) and the hour of the show, which says what day today is.
pub(super) fn tuned(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
    hour: Option<ShowHour>,
) -> Frame {
    let tree = Tree::of(&c);
    let now = Moment {
        t,
        day: day_at(t, stops_at(dial, hour)),
        grown: 1.06 * (t / GROWS).clamp(0.0, 1.0),
        swell: f64::from(pulse.bass),
    };
    let mut dots = c.dots();
    branches(&mut dots, &tree, &now);
    let mut sheet = Sheet {
        c: &c,
        dots: &mut dots,
    };
    foliage(&mut sheet, &tree, &now);
    falling(&mut sheet, &tree, &now);
    winter(&mut sheet, &tree, &now);
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            // The sides and the top end softly; the trunk stands on the bottom edge itself.
            let border = (u.min(1.0 - u) * c.ax).min(v * c.ay);
            let fade = smoothstep(0.5 * c.px, 0.5 * c.px + 0.03, border);
            dots[y as usize * wide + x as usize].map(|d| d * fade)
        })
    };
    scratch::give_dots(dots);
    drawn
}

/// Lays the branches, as far as they have grown, with snow on them in winter.
fn branches(dots: &mut [[f64; 3]], tree: &Tree, now: &Moment) {
    let cold = cold(now.day);
    for (dot, w) in dots.iter_mut().zip(&tree.wood) {
        if w.cover <= 0.0 {
            continue;
        }
        let bark = BARK.map(|v| v * f64::from(w.shade));
        // Snow on top, and a breath of frost all over.
        let snow = cold * (0.15 + 0.75 * f64::from(w.snow));
        let there = f64::from(w.cover) * now.there(f64::from(w.grows));
        lay(dot, mix(bark, SNOW, snow), there);
    }
}

/// Lays the leaves and the blossom on the twigs, and the fallen leaves along the bottom.
fn foliage(sheet: &mut Sheet<'_>, tree: &Tree, now: &Moment) {
    let c = sheet.c;
    for (n, leaf) in tree.leaves.iter().enumerate() {
        let there = now.there(leaf.grows);
        if there <= 0.0 {
            continue;
        }
        let ink = leaf_ink(leaf, now.day);
        let at = (
            leaf.at.0 + leaf.size * now.stirs(leaf.opens) / c.ax,
            leaf.at.1,
        );
        let (open, hangs) = hangs(leaf, now.day);
        let size = leaf.size * open * there;
        sheet.oval(at, (size, 0.6 * size), leaf.turn, ink, hangs);
        let bloom = blossom(leaf, now.day);
        sheet.flower(at, 0.85 * leaf.size * bloom * there, leaf.turn, bloom);
        // Every third one is still on the ground when the snow comes.
        if n % 3 == 0 {
            let down = falls_on(leaf);
            let lies = smoothstep(down, down + 3.0, now.day) * smoothstep(358.0, 343.0, now.day);
            let size = 0.8 * leaf.size;
            let ground = (
                leaf.at.0 + 0.12 * (leaf.red - 0.5),
                1.0 - (0.2 + 0.7 * leaf.opens) * size / c.ay,
            );
            let flat = 0.3 * (leaf.red - 0.5);
            sheet.oval(
                ground,
                (size, 0.35 * size),
                flat,
                ink.map(|v| 0.7 * v),
                lies,
            );
        }
    }
}

/// Lays the leaves (petals, in spring) that are on their way down. Each place in the air
/// starts one at a twig, lets it fall in seven seconds or more, and fades it in and out, so
/// none appears or goes at a stroke.
fn falling(sheet: &mut Sheet<'_>, tree: &Tree, now: &Moment) {
    let c = sheet.c;
    let share = in_the_air(now.day, now.swell);
    for k in 0..FALLING as i64 {
        let own = hash(k, 59, 14);
        let there = smoothstep(own, own + 0.06, share);
        if there <= 0.0 {
            continue;
        }
        let turns = now.t / (7.0 + 4.0 * hash(k, 61, 15)) + hash(k, 67, 16);
        let (round, f) = (turns.floor() as i64, turns.rem_euclid(1.0));
        let from = (hash(k, 71, round) * LEAVES as f64) as usize % LEAVES;
        let leaf = &tree.leaves[from];
        let drift = 0.12 * (hash(k, 73, round) - 0.5) * f + 0.03 * (1.5 * TAU * f).sin();
        let ground = 1.0 - 0.5 * leaf.size / c.ay;
        let at = (
            leaf.at.0 + drift / c.ax,
            leaf.at.1 + (ground - leaf.at.1) * f,
        );
        let petal = smoothstep(140.0, 128.0, now.day);
        let ink = mix(leaf_ink(leaf, now.day), PETAL, petal);
        let size = leaf.size * (1.0 - 0.45 * petal);
        let k = there * smoothstep(0.0, 0.12, f) * smoothstep(1.0, 0.9, f) * now.there(leaf.grows);
        let flip = 0.35 + 0.25 * (TAU * f).cos();
        sheet.oval(at, (size, flip * size), leaf.turn + 2.5 * f, ink, k);
    }
}

/// Lays the frost's glints and the robin, in winter.
fn winter(sheet: &mut Sheet<'_>, tree: &Tree, now: &Moment) {
    let cold = cold(now.day);
    if cold <= 0.0 {
        return;
    }
    let r = (0.006 * tree.big).max(0.8 * sheet.c.px);
    for (k, &(at, grows)) in tree.glints.iter().enumerate() {
        let wave = 0.5 + 0.5 * (0.9 * now.t + TAU * hash(k as i64, 79, 17)).sin();
        let k = 0.9 * cold * wave.powi(4) * now.there(grows);
        sheet.oval(at, (r, r), 0.0, GLINT, k);
    }
    robin(sheet, tree, cold * now.there(0.9), now.t);
}

/// Lays the robin on its bough, `k` of it: it looks about, and now and then gives a hop.
fn robin(sheet: &mut Sheet<'_>, tree: &Tree, k: f64, t: f64) {
    let c = sheet.c;
    let s = 0.034 * tree.big;
    let hop = 0.3 * (0.7 * t).sin().max(0.0).powi(8);
    let look = 0.12 * (0.35 * t).sin();
    let at = |x: f64, y: f64| {
        (
            tree.perch.0 + x * s / c.ax,
            tree.perch.1 - (y + hop) * s / c.ay,
        )
    };
    let round = |r: f64| (r * s, r * s);
    sheet.oval(at(-1.15, 0.65), (0.6 * s, 0.16 * s), -0.35, FEATHER, k);
    sheet.oval(at(0.0, 0.8), (0.95 * s, 0.75 * s), -0.4, FEATHER, k);
    sheet.oval(at(0.4, 0.85), round(0.58), 0.0, BREAST, k);
    sheet.oval(at(0.5 + look, 1.6), round(0.48), 0.0, FEATHER, k);
    sheet.oval(at(0.68 + look, 1.45), round(0.33), 0.0, BREAST, k);
    sheet.oval(
        at(1.08 + look, 1.58),
        (0.2 * s, 0.08 * s),
        0.0,
        GOLD_LEAF,
        k,
    );
    sheet.oval(at(0.62 + look, 1.74), round(0.1), 0.0, EYE, k);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "date_tree_tests.rs"]
mod tests;
