//! *Christmas tree*: a dressed fir on a tall surface, three on a wide one and a row of them
//! along a shelf, with a star, baubles and gifts. Its lights light the needles round them, and
//! chase each other in four patterns that melt into one another; with music they answer the
//! beat. At the big moment the lights run up from the floor and the star bursts.

use super::sheet::{chance, edge, lay, mix, shown, step, swing, times, At, Rgb, Sheet};
use super::{kept, Canvas, Scene};
use crate::Frame;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// The colours of the lights, in the order they hang, and what they all are when warm.
const COLOURS: [Rgb; 5] = [
    [1.0, 0.10, 0.06],
    [1.0, 0.62, 0.10],
    [0.10, 0.95, 0.22],
    [0.12, 0.38, 1.0],
    [1.0, 0.16, 0.62],
];
const WARM: Rgb = [1.0, 0.66, 0.26];
/// The light of the star.
const GOLD: Rgb = [1.0, 0.76, 0.34];
/// How many seconds one pattern of the lights is on before it melts into the next.
const PATTERN: f64 = 16.0;
/// How often the lights run up by themselves, and how long that takes, in seconds.
const RUN_UP: (f64, f64) = (150.0, 7.0);

/// One tree: its middle, its top, how tall and wide it is, and how big beside the others.
#[derive(Debug, Clone, Copy)]
struct Fir {
    middle: f32,
    top: f32,
    tall: f32,
    wide: f32,
    size: f32,
}

impl Fir {
    /// How far out the boughs reach `v` of the way down (0 the top, 1 the lowest).
    fn reach(&self, v: f32) -> f32 {
        self.wide * 0.5 * (0.05 + 0.95 * v)
    }

    /// How far down the picture that is.
    fn level(&self, v: f32) -> f32 {
        self.top + self.tall * (0.04 + 0.86 * v.powf(0.95))
    }

    /// The middle of its star and how far the points reach, on a picture `ay` tall: it stands
    /// on the topmost boughs.
    fn star(&self, ay: f32) -> (At, f32) {
        let r = 0.050 * (0.55 + 0.45 * self.size) * if ay < 1.7 { 1.0 } else { 1.25 };
        ((self.middle, self.level(0.0) - r * 0.60), r)
    }
}

/// One light on a tree.
#[derive(Debug, Clone, Copy)]
struct Bulb {
    at: At,
    /// How far up its tree it is, 0 to 1.
    up: f32,
    tree: i64,
    nth: usize,
    /// How much of it is seen: less where it hangs at the side.
    faces: f32,
    size: f32,
}

/// Everything about the trees that stands still: what they reflect, the stars (the rays of each
/// and its body), and where the lights hang.
struct Stand {
    fir: Sheet<Rgb>,
    stars: Sheet<[f32; 2]>,
    trees: Vec<Fir>,
    bulbs: Vec<Bulb>,
}

/// The trees of a surface this shape, those at the back first.
fn trees(ax: f32, ay: f32) -> Vec<Fir> {
    let mut places: Vec<(f32, f32)> = if ax < 1.3 {
        vec![(ax * 0.5, 1.0)]
    } else if ax < 2.6 {
        vec![(ax * 0.155, 0.60), (ax * 0.845, 0.66), (ax * 0.5, 1.0)]
    } else {
        let count = ((ax / 0.62) as usize) | 1;
        (0..count)
            .map(|i| {
                let size = if i % 2 == 1 { 1.0 } else { 0.70 };
                (ax * (i as f32 + 0.5) / count as f32, size)
            })
            .collect()
    };
    places.sort_by(|a, b| a.1.total_cmp(&b.1));
    places
        .into_iter()
        .map(|(middle, size)| {
            let tall = (ay - 0.19) * size * if ay < 1.7 { 1.0 } else { 0.94 };
            Fir {
                middle,
                top: ay - 0.035 - 0.075 * size - tall,
                tall,
                wide: (ax * 0.92).min(tall * 0.70),
                size,
            }
        })
        .collect()
}

/// One bough from the trunk at `from`, `long` and seen `round` radians from the front, with its
/// needles.
fn bough(fir: &mut Sheet<Rgb>, from: At, long: f32, round: f32, seed: usize, wide: f32) {
    let front = round.cos();
    let tip = (
        from.0 + long * round.sin(),
        from.1 + 0.30 * long * front + 0.10 * long,
    );
    let joints = ((10.0 + long / wide * 22.0) as i64).max(5);
    let base = 0.30 + 0.55 * front.max(0.0);
    let mut at = from;
    for i in 1..=joints {
        let f = i as f32 / joints as f32;
        // It hangs in the middle and lifts at its tip.
        let droop = 0.16 * (f - f * f) + 0.05 * f * f - 0.20 * (f - 0.85).max(0.0);
        let next = (
            from.0 + (tip.0 - from.0) * f,
            from.1 + (tip.1 - from.1) * f + droop * long,
        );
        let needle = wide * 0.050 * (1.0 - 0.55 * f) * (0.8 + 0.5 * chance(seed, i, 1));
        let lean = (next.1 - at.1).atan2(next.0 - at.0);
        for side in [-1_i8, 1] {
            for q in 0..3_u8 {
                let salt = i64::from(side);
                let turn = 0.65
                    + 0.25 * f32::from(q)
                    + 0.3 * chance(seed * 7 + usize::from(q), i, salt + 2);
                let way = lean + f32::from(side) * turn;
                let light = base
                    * (0.35 + 0.65 * f)
                    * (0.65 + 0.7 * chance(seed + usize::from(q) * 31, i, salt + 5));
                let end = (at.0 + way.cos() * needle, at.1 + way.sin() * needle * 0.9);
                let green = times([0.30, 0.62, 0.34], light);
                fir.stroke(at, end, (0.0026, 0.0007), green, 0.95);
            }
        }
        fir.stroke(
            at,
            next,
            (0.0030, 0.0022),
            times([0.30, 0.42, 0.22], base),
            0.8,
        );
        at = next;
    }
}

/// The dark inside of a tree, and all its boughs from the lowest up.
fn boughs(fir: &mut Sheet<Rgb>, tree: &Fir, seed: usize) {
    let (left, right) = (tree.middle - tree.wide * 0.5, tree.middle + tree.wide * 0.5);
    fir.each(
        (left, tree.top),
        (right, tree.top + tree.tall),
        |p, x, y| {
            let v = (y - tree.top) / tree.tall;
            let inside = tree.wide * 0.42 * v - (x - tree.middle).abs();
            lay(p, [0.035, 0.085, 0.05], edge(inside, 0.02));
        },
    );
    let tiers = ((8.0 + tree.tall * 14.0) as usize).max(9);
    for j in (1..=tiers).rev() {
        let v = j as f32 / tiers as f32;
        let y = tree.top + tree.tall * (0.03 + 0.86 * v.powf(0.95));
        let long = tree.reach(v) * (0.93 + 0.14 * chance(j, seed as i64, 2));
        let count = 5 + (12.0 * v) as usize;
        for side in 0..2 {
            for k in 0..count {
                let p = (k as f32 + 0.5 * chance(j, k as i64, seed as i64)) / count as f32;
                let way = if (k + side) % 2 == 1 { 1.0 } else { -1.0 };
                let salt = seed * 1000 + j * 40 + k + side * 17;
                bough(
                    fir,
                    (tree.middle, y),
                    long,
                    1.45 * (1.0 - p) * way,
                    salt,
                    tree.wide,
                );
            }
        }
    }
}

/// A gift that stands on `foot`, `size` across and up, in `paper` with a `ribbon`.
fn gift(fir: &mut Sheet<Rgb>, foot: At, size: At, paper: Rgb, ribbon: Rgb) {
    let px = fir.px();
    let (wide, tall) = size;
    fir.each(
        (foot.0 - wide * 0.55, foot.1 - tall * 1.05),
        (foot.0 + wide * 0.55, foot.1 + px),
        |p, x, y| {
            let (u, v) = ((x - foot.0) / wide, (foot.1 - y) / tall);
            let share =
                edge((0.5 - u.abs()) * wide, px) * edge(v * tall, px) * edge((1.0 - v) * tall, px);
            if share <= 0.0 {
                return;
            }
            let lid = if v > 0.78 { 1.18 } else { 1.0 };
            let crease = if (v - 0.78).abs() < 0.012 { 0.6 } else { 1.0 };
            let light = (0.55 + 0.45 * v) * (0.80 + 0.35 * (u + 0.5)) * lid * crease;
            let band = edge((0.075 - u.abs()) * wide, px);
            lay(p, times(mix(paper, ribbon, band), light), share);
        },
    );
    // The bow: two loops.
    let bow = |a: f32, side: f32| {
        (
            foot.0 + side * wide * 0.24 * a.sin(),
            foot.1 - tall - tall * 0.36 * a.sin() * (a * 0.5).cos().abs(),
        )
    };
    for side in [-1.0, 1.0] {
        for i in 0..10_u8 {
            let a = f32::from(i) / 10.0 * PI;
            let ends = (wide * 0.05, wide * 0.05);
            let (from, to) = (bow(a, side), bow(a + PI / 10.0, side));
            fir.stroke(from, to, ends, times(ribbon, 0.9), 1.0);
        }
    }
}

/// A glass bauble that hangs at `at`.
fn bauble(fir: &mut Sheet<Rgb>, at: At, r: f32, colour: Rgb) {
    let px = fir.px();
    fir.each(
        (at.0 - r * 1.1, at.1 - r * 1.4),
        (at.0 + r * 1.1, at.1 + r * 1.1),
        |p, x, y| {
            let (u, v) = ((x - at.0) / r, (y - at.1) / r);
            let cap = edge((0.22 - u.abs()) * r, px) * edge((0.16 - (v + 1.08).abs()) * r, px);
            lay(p, [0.9, 0.7, 0.3], cap);
            let d2 = u * u + v * v;
            let share = edge((1.0 - d2.sqrt()) * r, px);
            if share > 0.0 {
                let z = (1.0 - d2).max(0.0).sqrt();
                let round = 0.22 + 0.85 * (-u * 0.45 - v * 0.55 + z * 0.70).max(0.0);
                let glint = (u + 0.36).powi(2) + (v + 0.40).powi(2);
                let glint = (1.0 - glint / 0.05).max(0.0).powi(2) * 1.6;
                // The room, mirrored as a band across it.
                let room = 0.35 * (-((v - 0.25 + 0.35 * u * u) / 0.12).powi(2)).exp();
                let lit = colour.map(|c| c * (round + room) + glint);
                lay(p, lit, share);
            }
        },
    );
}

/// Papers and ribbons (index 1 is blue, skipped on warm trees).
const GIFTS: [(Rgb, Rgb); 4] = [
    ([0.75, 0.06, 0.07], [1.0, 0.8, 0.35]),
    ([0.06, 0.36, 0.62], [0.9, 0.9, 0.95]),
    ([0.10, 0.50, 0.20], [0.95, 0.15, 0.12]),
    ([0.90, 0.72, 0.35], [0.75, 0.06, 0.08]),
];
const WARM_GIFTS: [(Rgb, Rgb); 3] = [GIFTS[0], GIFTS[2], GIFTS[3]];
/// Baubles on a coloured tree; a warm one has only the first two.
const BAUBLES: [Rgb; 4] = [
    [0.95, 0.09, 0.07],
    [1.0, 0.66, 0.20],
    [0.80, 0.80, 0.90],
    [0.12, 0.30, 0.95],
];

/// Works out the trees of canvas `c`.
fn stand(c: &Canvas, coloured: bool) -> Stand {
    let (ax, ay) = (c.ax as f32, c.ay as f32);
    let mut fir = Sheet::filled(c, [0.0; 3]);
    let mut stars = Sheet::filled(c, [0.0; 2]);
    let trees = trees(ax, ay);
    let mut bulbs = Vec::new();
    for (k, tree) in trees.iter().enumerate() {
        let Fir {
            middle, wide, size, ..
        } = *tree;
        let foot = ay - 0.035;
        fir.stroke(
            (middle, foot - 0.10 * size - 0.03),
            (middle, foot - 0.01),
            (wide * 0.045, wide * 0.05),
            [0.30, 0.17, 0.09],
            1.0,
        );
        let (at, r) = tree.star(ay);
        star(&mut stars, at, r);
        boughs(&mut fir, tree, k + 3);
        hang(&mut bulbs, tree, k);
        let count = (6.0 + tree.tall * 17.0) as usize;
        for i in 0..count {
            let v = 0.16 + 0.82 * (i as f32 + 0.5) / count as f32;
            let round = i as f32 * 2.399 + k as f32;
            let at = (
                middle + tree.reach(v) * 0.86 * round.sin(),
                tree.level(v) + 0.15 * wide * v * round.cos().abs() + 0.03,
            );
            let r = (0.013 + 0.016 * v) * (0.75 + 0.3 * size);
            let colour = BAUBLES[i % if coloured { 4 } else { 2 }];
            bauble(&mut fir, at, r, colour);
        }
        let gifts = [
            (-0.30, 0.20, 0.15),
            (0.27, 0.24, 0.12),
            (0.02, 0.16, 0.10),
            (-0.10, 0.13, 0.17),
        ];
        let gift_pool: &[(Rgb, Rgb)] = if coloured { &GIFTS } else { &WARM_GIFTS };
        for (i, (u, across, up)) in gifts.into_iter().enumerate() {
            let (paper, ribbon) = gift_pool[(i + k) % gift_pool.len()];
            let foot = (middle + u * wide, ay - 0.030 + 0.004 * i as f32);
            let size = (across * wide * 0.85, up * wide * 0.95);
            gift(&mut fir, foot, size, paper, ribbon);
        }
    }
    Stand {
        fir,
        stars,
        trees,
        bulbs,
    }
}

/// Winds the lights round a tree, `k`th of them, those on its near side.
fn hang(bulbs: &mut Vec<Bulb>, tree: &Fir, k: usize) {
    let count = (26.0 + tree.tall * 200.0 * tree.wide) as usize;
    // As far from one turn to the next on a tall tree as on a small one.
    let turns = tree.tall / 0.108;
    for i in 0..count {
        let v = ((i as f32 + 0.5) / count as f32).powf(0.62);
        let round = turns * TAU * v + k as f32;
        let out = tree.reach(v) * 0.93;
        if round.cos() > -0.10 {
            bulbs.push(Bulb {
                at: (
                    tree.middle + out * round.sin(),
                    tree.level(v) + 0.015 * tree.tall + out * (0.30 * round.cos() + 0.10),
                ),
                up: 1.0 - v,
                tree: k as i64,
                nth: i,
                faces: 0.75 + 0.25 * round.cos(),
                size: tree.size,
            });
        }
    }
}

/// How bright a light is in each of the four patterns: a wave that climbs, a slow twinkle,
/// every other one in turn, and a long swell.
fn pattern(which: usize, b: &Bulb, t: f64) -> f32 {
    use std::f64::consts::{PI, TAU};
    let half = |v: f32| 0.5 + 0.5 * v;
    match which % 4 {
        0 => half(swing(
            t,
            -TAU / 2.0,
            TAU as f32 * b.up * 3.0 + 0.5 * PI as f32,
        ))
        .powi(3),
        1 => {
            let rate = 1.6 + 1.4 * f64::from(chance(b.nth, 5, b.tree));
            half(swing(t, rate, 40.0 * chance(b.nth, 3, b.tree))).powi(2)
        }
        2 => {
            let turn = if b.nth.is_multiple_of(2) { 0.5 } else { 1.5 };
            step(0.25, 0.75, half(swing(t, PI / 2.0, turn * PI as f32)))
        }
        _ => half(swing(
            t,
            TAU / 4.0,
            TAU as f32 * b.up * 1.5 + 0.5 * PI as f32,
        ))
        .powi(2),
    }
}

/// How bright light `b` is now, before how much of it is seen.
fn level(s: &Scene, b: &Bulb, moment: Option<f32>) -> f32 {
    let through = (s.t / PATTERN).rem_euclid(4.0);
    let now = through as usize;
    let melt = step(0.85, 1.0, (through - through.floor()) as f32);
    let mut chase = pattern(now, b, s.t);
    if melt > 0.0 {
        chase += (pattern(now + 1, b, s.t) - chase) * melt;
    }
    let (env, hit) = (s.pulse.env, s.pulse.beat_hit);
    let mut v = 0.34 + 0.66 * chase + 0.45 * hit * env;
    if let Some(into) = moment {
        // They go dim, then light from the floor up, and stay lit until the chase comes back.
        let front = (into - 0.5) / 2.0;
        let run = if b.up > front {
            0.10
        } else {
            1.0 + 0.9 * (-(front - b.up) * 7.0).exp()
        };
        let share = step(0.0, 0.4, into) * (1.0 - step(5.5, 7.0, into));
        v += (run - v) * share;
    }
    v
}

/// The star on top of a tree: its rays, and five points folded so that it looks solid.
fn star(stars: &mut Sheet<[f32; 2]>, at: At, r: f32) {
    let px = stars.px() * 1.2;
    let reach = r * 5.0;
    stars.near(at, reach, |p, x, y| {
        let (dx, dy) = (x - at.0, y - at.1);
        let d = dx.hypot(dy);
        if d > reach {
            return;
        }
        let a = dx.atan2(-dy);
        let fifth = a / (TAU / 5.0);
        // 0 along a point and 1 in the cleft beside it.
        let k = (fifth - (fifth + 0.5).floor()).abs() * 2.0;
        let (sin, cos) = (k * PI / 5.0).sin_cos();
        let cleft = (0.42 * r * (PI / 5.0).cos(), 0.42 * r * (PI / 5.0).sin());
        let rim = r * cleft.1 / (cos * cleft.1 - sin * (cleft.0 - r));
        let body = edge(rim - d, px);
        let lit = (a / (PI / 5.0)).rem_euclid(2.0) < 1.0;
        let fold = 0.66 + if lit { 0.52 * (1.0 - k) } else { 0.0 };
        let ray = (a * 2.0).cos().max(0.0).powi(24)
            + 0.6 * (-(a * 2.0).cos()).max(0.0).powi(24)
            + 0.5 * (-(a * 4.0).cos()).max(0.0).powi(20);
        let halo = 0.55 * (1.0 - d / (r * 2.6)).max(0.0).powi(2)
            + 0.35 * ray * (1.0 - d / reach).max(0.0).powi(2);
        p[0] += halo;
        p[1] += body * 1.05 * fold;
    });
}

/// Gold dust that bursts from the star at `at` and drifts down, `into` seconds after.
fn dust(air: &mut Sheet<Rgb>, at: At, r: f32, into: f32, t: f64) {
    for i in 0..170 {
        let life = 1.0 - into / (3.2 + 1.4 * chance(i, 4, 4));
        if life <= 0.0 {
            continue;
        }
        let way = chance(i, 1, 4) * TAU;
        let out = (0.25 + 0.75 * chance(i, 2, 4)) * r * 9.0 * (1.0 - (-into * 1.8).exp());
        let fall = 0.055 * into * into * (0.6 + chance(i, 3, 4));
        let place = (at.0 + way.cos() * out, at.1 + way.sin() * out * 0.7 + fall);
        let rate = 7.0 + 6.0 * f64::from(chance(i, 5, 4));
        let glint = life * (0.675 + 0.325 * swing(t, rate, i as f32));
        air.light(place, 0.009, [glint * 1.3, glint * 0.95, glint * 0.45]);
    }
}

/// Draws one frame of the trees.
pub(super) fn draw(s: &Scene) -> Frame {
    let coloured = s.dial > 0.5;
    let name = if coloured {
        "coloured tree"
    } else {
        "warm tree"
    };
    let stand = kept(name, &s.c, || stand(&s.c, coloured));
    let moment = s.moment_or_own(RUN_UP.0, RUN_UP.1);
    let (mut glow, mut air) = (Sheet::small(&s.c), Sheet::dark(&s.c));
    for b in &stand.bulbs {
        let v = level(s, b, moment) * b.faces;
        let colour = mix(WARM, COLOURS[b.nth % COLOURS.len()], s.dial);
        // What it throws on the needles is paler than the light itself, so the fir stays green.
        let thrown = mix([0.95, 0.85, 0.65], colour, 0.62);
        glow.light(b.at, 0.085 * (0.7 + 0.4 * b.size), times(thrown, 0.95 * v));
        let r = 0.0085 * (0.75 + 0.35 * b.size);
        air.light(b.at, r * 2.3, times(colour, 0.55 * v));
        air.light(b.at, r, colour.map(|c| v * (0.45 + 0.8 * c)));
    }
    let burst = moment.map_or(0.0, |m| {
        step(2.4, 2.6, m) * (-(m - 2.6).max(0.0) * 0.7).exp() * (1.0 - step(5.5, 7.0, m))
    });
    let shine = 0.85 + 0.12 * swing(s.t, 1.3, 0.0) + 0.35 * s.pulse.beat_hit * s.pulse.env;
    for tree in &stand.trees {
        // Warm light on the gifts, from the room.
        let foot = (tree.middle, s.c.ay as f32 - 0.10);
        glow.light(foot, tree.wide * 0.60, [0.55, 0.42, 0.28]);
        let (top, _) = tree.star(s.c.ay as f32);
        let light = times([0.80, 0.56, 0.24], shine + 2.2 * burst);
        glow.light(top, 0.26 * tree.size + 0.05, light);
        if let Some(into) = moment.filter(|m| *m > 2.5) {
            dust(&mut air, top, 0.05 * tree.size, into - 2.5, s.t);
        }
    }
    let rays = shine + 1.6 * burst;
    let body = 0.7 + 0.4 * rays;
    let (glow, air) = (Arc::new(glow), Arc::new(air));
    let drawn = {
        let (glow, air, c) = (Arc::clone(&glow), Arc::clone(&air), s.c);
        c.paint(s.color, move |x, y| {
            let i = y as usize * c.w as usize + x as usize;
            let (fir, near, lit) = (stand.fir.at[i], glow.soft(x, y), air.at[i]);
            let [halo, solid] = stand.stars.at[i];
            let star = halo * rays + solid * body;
            let (u, v) = c.uv(x, y);
            let ends = step(c.px as f32 * 0.5, 0.03, c.border(u, v) as f32);
            shown(std::array::from_fn(|j| {
                (fir[j] * (0.30 + 1.20 * near[j]) + 0.05 * near[j] + lit[j] + star * GOLD[j]) * ends
            }))
        })
    };
    Sheet::done(glow);
    Sheet::done(air);
    drawn
}
