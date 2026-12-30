//! *The tree that knows the date*: a tree grows up from the bottom edge, forked to fit the
//! surface (tall and slender on a door, wide and low on a shelf back), runs through a whole year
//! in one minute, and settles at today.
//!
//! Blossom in spring, green canopy in summer, orange and gold leaves drifting down in autumn,
//! bare frosted twigs with soft snow and one robin in winter. Every seasonal curve wraps
//! continuously around 365 days so 31 December meets 1 January with no jump. Branches thinner
//! than two pixels of the drawing are left out rather than drawn faint.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::hash;
use super::super::helpers::Tuning;
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::GeneratorKind;
use lumap_core::sun::day_of_year;
use std::f64::consts::TAU;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Length of the opening run through a whole year, in seconds at speed 1.
const YEAR_RUN_SECS: f64 = 60.0;
/// Days in one wrapped seasonal cycle.
const YEAR_DAYS: f64 = 365.0;
/// Maximum leaves baked onto the crown.
const MAX_LEAVES: usize = 360;
/// Minimum branch thickness allowed, in square measure pixels (`2 * px`).
const MIN_BRANCH_WIDTH_PX: f64 = 2.0;
/// Maximum cached baked trees across aspect ratios.
const MAX_CACHED_TREES: usize = 6;
/// Peak channel brightness kept safely under full white.
const MAX_BRIGHT: f64 = 0.86;
/// Bark colour (warm dark brown lit subtly so branches read clearly on black).
const BARK_DARK: [f64; 3] = [0.24, 0.16, 0.10];
const BARK_RIM: [f64; 3] = [0.46, 0.34, 0.22];
/// Seasonal palettes.
const BLOSSOM_PINK: [f64; 3] = [0.86, 0.56, 0.66];
const BLOSSOM_CREAM: [f64; 3] = [0.86, 0.78, 0.76];
const LEAF_DEEP_GREEN: [f64; 3] = [0.18, 0.44, 0.16];
const LEAF_SUN_GREEN: [f64; 3] = [0.38, 0.68, 0.24];
const AUTUMN_ORANGE: [f64; 3] = [0.84, 0.36, 0.10];
const AUTUMN_GOLD: [f64; 3] = [0.86, 0.62, 0.14];
const AUTUMN_RUSSET: [f64; 3] = [0.64, 0.20, 0.08];
const SNOW_TINT: [f64; 3] = [0.70, 0.76, 0.84];
const FROST_GLINT: [f64; 3] = [0.82, 0.88, 0.94];
const ROBIN_BREAST: [f64; 3] = [0.84, 0.28, 0.12];
const ROBIN_BACK: [f64; 3] = [0.30, 0.24, 0.20];

#[derive(Debug, Clone, Copy)]
struct Branch {
    a: (f64, f64),
    b: (f64, f64),
    r0: f64,
    r1: f64,
    level: u8,
    seed: u32,
}

#[derive(Debug, Clone, Copy)]
struct LeafSlot {
    at: (f64, f64),
    radius: f64,
    angle: f64,
    /// Offset in days applied to bud/autumn/fall transitions.
    day_shift: f64,
    tone: f64,
    phase: f64,
    /// Horizontal resting position along the bottom edge when fallen (`0..1`).
    rest_u: f64,
    fall_speed: f64,
}

#[derive(Debug, Clone)]
struct Tree {
    branches: Vec<Branch>,
    leaves: Vec<LeafSlot>,
    robin_at: (f64, f64),
    robin_size: f64,
}

/// Returns the cached tree baked for `(w, h)`, building it on first use.
fn baked_tree(c: &Canvas) -> Arc<Tree> {
    type Cache = Vec<(u32, u32, Arc<Tree>)>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let lock = CACHE.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, _, tree)) = guard.iter().find(|(w, h, _)| *w == c.w && *h == c.h) {
        return Arc::clone(tree);
    }
    let tree = Arc::new(bake_tree(c));
    if guard.len() >= MAX_CACHED_TREES {
        guard.remove(0);
    }
    guard.push((c.w, c.h, Arc::clone(&tree)));
    tree
}

fn bake_tree(c: &Canvas) -> Tree {
    let tall = c.ay / c.ax.max(1e-6);
    let wide = c.ax / c.ay.max(1e-6);
    // Tall door: narrow upright crown. Wide shelf back: lower broad spreading crown.
    let spread = (0.38 + 0.24 * wide.min(2.2) - 0.14 * (tall - 1.0).max(0.0)).clamp(0.28, 0.78);
    let trunk_h = (0.28 * c.ay * (0.85 + 0.20 * tall.min(1.8))).clamp(0.18 * c.ay, 0.42 * c.ay);
    let min_r = 0.5 * MIN_BRANCH_WIDTH_PX * c.px;
    let base_r = (0.044 * c.ax.min(c.ay)).max(min_r * 2.2);

    let mut branches = Vec::with_capacity(96);
    let root = (0.5 * c.ax, c.ay);
    let fork = (0.5 * c.ax + 0.01 * c.ax, c.ay - trunk_h);
    branches.push(Branch {
        a: root,
        b: fork,
        r0: base_r,
        r1: base_r * 0.68,
        level: 0,
        seed: 1,
    });

    grow_branch(
        &mut branches,
        fork,
        -std::f64::consts::FRAC_PI_2,
        trunk_h * 0.72,
        base_r * 0.66,
        spread,
        min_r,
        1,
        11,
        c,
    );

    let leaves = bake_leaves(&branches, c);
    let robin_branch = branches
        .iter()
        .find(|b| b.level == 1)
        .or_else(|| branches.first())
        .copied();
    let robin_at = robin_branch.map_or((0.5 * c.ax, 0.62 * c.ay), |b| {
        (
            b.a.0 + (b.b.0 - b.a.0) * 0.55,
            b.a.1 + (b.b.1 - b.a.1) * 0.55 - (b.r0 + b.r1) * 0.55,
        )
    });
    let robin_size = (0.042 * c.ax.min(c.ay)).max(4.5 * c.px);
    Tree {
        branches,
        leaves,
        robin_at,
        robin_size,
    }
}

#[allow(clippy::too_many_arguments)]
fn grow_branch(
    out: &mut Vec<Branch>,
    start: (f64, f64),
    angle: f64,
    len: f64,
    radius: f64,
    spread: f64,
    min_r: f64,
    level: u8,
    seed: u32,
    c: &Canvas,
) {
    if level > 4 || out.len() >= 96 || radius < min_r {
        return;
    }
    let bend = (hash1(seed) - 0.5) * 0.22;
    let dir = angle + bend;
    let margin = 0.08 * c.ax.min(c.ay);
    let end = (
        (start.0 + dir.cos() * len).clamp(margin, c.ax - margin),
        (start.1 + dir.sin() * len).clamp(margin, c.ay - 0.04 * c.ay),
    );
    let next_r = (radius * 0.68).max(min_r * 0.92);
    // Branches thinner than two pixels of the drawing are left out, not drawn faint.
    if next_r < min_r && level >= 3 {
        return;
    }
    out.push(Branch {
        a: start,
        b: end,
        r0: radius,
        r1: next_r.max(min_r),
        level,
        seed,
    });
    let forks = if level == 1 { 3 } else { 2 };
    for k in 0..forks {
        let s = seed.wrapping_mul(37).wrapping_add(k * 13 + 7);
        let fan = match forks {
            3 => (f64::from(k) - 1.0) * spread,
            _ => (f64::from(k) * 2.0 - 1.0) * spread * 0.82,
        };
        let child_len = len * (0.68 + 0.16 * hash1(s + 3));
        let child_r = radius * (0.64 + 0.08 * hash1(s + 5));
        grow_branch(
            out,
            end,
            dir + fan + (hash1(s + 9) - 0.5) * 0.18,
            child_len,
            child_r,
            spread * 0.94,
            min_r,
            level + 1,
            s,
            c,
        );
    }
}

fn bake_leaves(branches: &[Branch], c: &Canvas) -> Vec<LeafSlot> {
    let mut twigs: Vec<&Branch> = branches.iter().filter(|b| b.level >= 2).collect();
    if twigs.is_empty() {
        twigs = branches.iter().filter(|b| b.level >= 1).collect();
    }
    if twigs.is_empty() {
        twigs = branches.iter().collect();
    }
    if twigs.is_empty() {
        return Vec::new();
    }
    let base_leaf = (0.022 * c.ax.min(c.ay)).max(2.6 * c.px);
    let mut leaves = Vec::with_capacity(MAX_LEAVES);
    for i in 0..MAX_LEAVES {
        let s = (i as u32).wrapping_mul(73).wrapping_add(19);
        let b = twigs[i % twigs.len()];
        let along = 0.25 + 0.75 * hash1(s + 1);
        let jitter = (0.03 + 0.06 * hash1(s + 2)) * c.ax.min(c.ay);
        let theta = hash1(s + 3) * TAU;
        let x = (b.a.0 + (b.b.0 - b.a.0) * along + theta.cos() * jitter)
            .clamp(0.05 * c.ax, 0.95 * c.ax);
        let y = (b.a.1 + (b.b.1 - b.a.1) * along + theta.sin() * jitter)
            .clamp(0.05 * c.ay, 0.90 * c.ay);
        leaves.push(LeafSlot {
            at: (x, y),
            radius: base_leaf * (0.72 + 0.62 * hash1(s + 4)),
            angle: hash1(s + 5) * TAU,
            day_shift: (hash1(s + 6) - 0.5) * 28.0,
            tone: hash1(s + 7),
            phase: hash1(s + 8) * TAU,
            rest_u: (0.12 + 0.76 * hash1(s + 9)).clamp(0.05, 0.95),
            fall_speed: 0.75 + 0.55 * hash1(s + 11),
        });
    }
    leaves
}

/// Wraps a day offset smoothly onto `[-182.5, +182.5]`.
fn wrap_day_dist(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(YEAR_DAYS);
    if d > YEAR_DAYS * 0.5 {
        d - YEAR_DAYS
    } else {
        d
    }
}

/// Turns a northern-hemisphere ordinal day half a year round when `southern` is true.
pub(super) fn season_day(raw_day: f64, southern: bool) -> f64 {
    let wrapped = (raw_day - 1.0).rem_euclid(YEAR_DAYS) + 1.0;
    if southern {
        (wrapped - 1.0 + YEAR_DAYS * 0.5).rem_euclid(YEAR_DAYS) + 1.0
    } else {
        wrapped
    }
}

/// Smooth bump peaking at `centre` day with half-width `half_w` (periodic across Dec 31 / Jan 1).
fn season_bump(day: f64, centre: f64, half_w: f64) -> f64 {
    let d = wrap_day_dist(day, centre).abs();
    1.0 - smoothstep(half_w * 0.35, half_w, d)
}

/// Returns the ordinal day (`1..=365`) drawn at elapsed `t` seconds under `tuning`.
fn active_day(t: f64, tuning: Tuning) -> f64 {
    let hour = tuning.hour.unwrap_or(ShowHour::UNTOLD);
    let (y, m, d) = hour.date;
    let today = f64::from(day_of_year(y, m, d).min(365));
    let held = GeneratorKind::TreeThatKnowsTheDate
        .dial()
        .map_or(0.0, |dial| dial.value(tuning.dial));
    if held >= 0.5 {
        return season_day(held.clamp(1.0, YEAR_DAYS), false);
    }
    if t >= YEAR_RUN_SECS || !t.is_finite() {
        return season_day(today, false);
    }
    let u = (t.max(0.0) / YEAR_RUN_SECS).clamp(0.0, 1.0);
    // Ease out gently so the year sweeps by and slows naturally onto today.
    let eased = 1.0 - (1.0 - u) * (1.0 - u) * (1.0 - u);
    let swept = today - YEAR_DAYS * (1.0 - eased);
    season_day(swept, false)
}

/// Draws one frame of *The tree that knows the date*.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse, tuning: Tuning) -> Frame {
    let p = pulse.clamped();
    let day = active_day(t, tuning);
    let tree = baked_tree(&c);
    let mut layer = c.dots();

    let blossom = season_bump(day, 108.0, 42.0);
    let autumn = season_bump(day, 296.0, 46.0);
    let winter = season_bump(day, 15.0, 58.0);

    draw_branches(&c, &mut layer, &tree.branches, winter, t);
    draw_leaves(&c, &mut layer, &tree.leaves, day, t, p);
    if winter > 0.12 {
        draw_robin(&c, &mut layer, tree.robin_at, tree.robin_size, winter, t);
    }
    if blossom > 0.08 || autumn > 0.12 {
        draw_falling(&c, &mut layer, &tree.leaves, blossom, autumn, t, p);
    }
    if autumn > 0.15 {
        draw_settled_leaves(&c, &mut layer, &tree.leaves, autumn);
    }

    let wide = c.w;
    c.paint(color, move |x, y| {
        let i = (y * wide + x) as usize;
        let px = layer[i];
        [
            px[0].clamp(0.0, MAX_BRIGHT),
            px[1].clamp(0.0, MAX_BRIGHT),
            px[2].clamp(0.0, MAX_BRIGHT),
        ]
    })
}

fn draw_branches(c: &Canvas, layer: &mut [[f64; 3]], branches: &[Branch], winter: f64, t: f64) {
    let wide = c.w as usize;
    let tall = c.h as usize;
    let fw = f64::from(c.w);
    let fh = f64::from(c.h);
    for b in branches {
        let pad = b.r0.max(b.r1) + 2.0 * c.px;
        let x0 = ((b.a.0.min(b.b.0) - pad) / c.ax * fw).floor().max(0.0) as usize;
        let x1 = ((b.a.0.max(b.b.0) + pad) / c.ax * fw)
            .ceil()
            .min(wide as f64) as usize;
        let y0 = ((b.a.1.min(b.b.1) - pad) / c.ay * fh).floor().max(0.0) as usize;
        let y1 = ((b.a.1.max(b.b.1) + pad) / c.ay * fh)
            .ceil()
            .min(tall as f64) as usize;
        let (dx, dy) = (b.b.0 - b.a.0, b.b.1 - b.a.1);
        let len2 = (dx * dx + dy * dy).max(1e-9);
        for y in y0..y1 {
            let py = (y as f64 + 0.5) / fh * c.ay;
            for x in x0..x1 {
                let px = (x as f64 + 0.5) / fw * c.ax;
                let s = (((px - b.a.0) * dx + (py - b.a.1) * dy) / len2).clamp(0.0, 1.0);
                let cx = b.a.0 + dx * s;
                let cy = b.a.1 + dy * s;
                let r = b.r0 + (b.r1 - b.r0) * s;
                let dist = off_line(px, py, b.a, b.b);
                let cov = cover(r - dist, c.px);
                if cov <= 0.001 {
                    continue;
                }
                let rim = smoothstep(0.0, r.max(c.px), (px - cx) * -0.5 + (py - cy) * -0.8);
                let mut col = mix3(BARK_DARK, BARK_RIM, rim * 0.65);
                if winter > 0.02 && b.level >= 1 {
                    let top = smoothstep(0.15, 0.75, (cy - py) / r.max(c.px));
                    let snow = top * winter * 0.78;
                    col = mix3(col, SNOW_TINT, snow);
                    let twinkle =
                        (0.5 + 0.5 * (t * 2.1 + f64::from(b.seed) * 1.7 + px * 31.0).sin()).powi(6);
                    let glint = top * winter * twinkle * 0.34;
                    col = [
                        col[0] + FROST_GLINT[0] * glint,
                        col[1] + FROST_GLINT[1] * glint,
                        col[2] + FROST_GLINT[2] * glint,
                    ];
                }
                let dst = &mut layer[y * wide + x];
                *dst = mix3(*dst, col, cov);
            }
        }
    }
}

fn draw_leaves(
    c: &Canvas,
    layer: &mut [[f64; 3]],
    leaves: &[LeafSlot],
    day: f64,
    t: f64,
    pulse: AudioPulse,
) {
    let shiver = f64::from(pulse.bass) * 0.008 * c.ax.min(c.ay);
    for leaf in leaves {
        let local_day = day + leaf.day_shift;
        let bl = season_bump(local_day, 108.0, 38.0);
        let gr = season_bump(local_day, 194.0, 68.0);
        let au = season_bump(local_day, 296.0, 44.0);
        let density = (bl + gr + au).min(1.0);
        if density <= 0.04 {
            continue;
        }
        let col = leaf_color(bl, gr, au, leaf.tone);
        let sway_x = (t * 1.3 + leaf.phase).sin() * (0.004 * c.ax.min(c.ay) + shiver);
        let sway_y = (t * 1.7 + leaf.phase * 1.3).cos() * (0.002 * c.ax.min(c.ay) + shiver * 0.5);
        let r = leaf.radius * (0.55 + 0.55 * density);
        let at_u = ((leaf.at.0 + sway_x) / c.ax).clamp(0.0, 1.0);
        let at_v = ((leaf.at.1 + sway_y) / c.ay).clamp(0.0, 1.0);
        c.around((at_u, at_v), (r * 1.4, r * 1.4), |i, dx, dy| {
            let ca = leaf.angle.cos();
            let sa = leaf.angle.sin();
            let ex = (dx * ca + dy * sa) / (r * 1.15);
            let ey = (-dx * sa + dy * ca) / (r * 0.72);
            let d = (ex * ex + ey * ey).sqrt();
            let cov = cover(1.0 - d, c.px / r.max(c.px)) * density;
            if cov > 0.01 {
                layer[i] = mix3(layer[i], col, cov * 0.90);
            }
        });
    }
}

fn leaf_color(blossom: f64, green: f64, autumn: f64, tone: f64) -> [f64; 3] {
    let bl_col = mix3(BLOSSOM_PINK, BLOSSOM_CREAM, tone);
    let gr_col = mix3(LEAF_DEEP_GREEN, LEAF_SUN_GREEN, tone);
    let au_col = if tone < 0.5 {
        mix3(AUTUMN_RUSSET, AUTUMN_ORANGE, tone * 2.0)
    } else {
        mix3(AUTUMN_ORANGE, AUTUMN_GOLD, (tone - 0.5) * 2.0)
    };
    let w = (blossom + green + autumn).max(1e-6);
    [
        (bl_col[0] * blossom + gr_col[0] * green + au_col[0] * autumn) / w,
        (bl_col[1] * blossom + gr_col[1] * green + au_col[1] * autumn) / w,
        (bl_col[2] * blossom + gr_col[2] * green + au_col[2] * autumn) / w,
    ]
}

fn draw_falling(
    c: &Canvas,
    layer: &mut [[f64; 3]],
    leaves: &[LeafSlot],
    blossom: f64,
    autumn: f64,
    t: f64,
    pulse: AudioPulse,
) {
    let is_autumn = autumn >= blossom;
    let strength = autumn.max(blossom);
    let base_count = if is_autumn { 18 } else { 14 };
    let extra = (f64::from(pulse.beat_hit) * 6.0).round() as usize;
    let count = (base_count + extra).min(leaves.len());
    let speed = 0.055;
    for leaf in leaves.iter().take(count) {
        let fall_t = (t * speed * leaf.fall_speed + leaf.phase / TAU).rem_euclid(1.0);
        let u = ((leaf.at.0 / c.ax) + (t * 0.9 + leaf.phase).sin() * 0.04).clamp(0.03, 0.97);
        let v = (0.14 + fall_t * 0.84).clamp(0.03, 0.98);
        let r = leaf.radius * if is_autumn { 0.85 } else { 0.62 };
        let col = if is_autumn {
            mix3(AUTUMN_ORANGE, AUTUMN_GOLD, leaf.tone)
        } else {
            mix3(BLOSSOM_PINK, BLOSSOM_CREAM, leaf.tone)
        };
        let fade = (1.0 - smoothstep(0.86, 1.0, fall_t)) * strength;
        c.around((u, v), (r * 1.2, r * 1.2), |i, dx, dy| {
            let d = dx.hypot(dy);
            let cov = cover(r - d, c.px) * fade;
            if cov > 0.01 {
                layer[i] = mix3(layer[i], col, cov * 0.85);
            }
        });
    }
}

fn draw_settled_leaves(c: &Canvas, layer: &mut [[f64; 3]], leaves: &[LeafSlot], autumn: f64) {
    for (idx, leaf) in leaves.iter().step_by(9).enumerate() {
        let u = leaf.rest_u;
        let v = 0.985 - (idx % 3) as f64 * 0.008;
        let r = leaf.radius * 0.82;
        let col = mix3(AUTUMN_RUSSET, AUTUMN_GOLD, leaf.tone);
        c.around((u, v), (r * 1.3, r * 0.7), |i, dx, dy| {
            let d = (dx / (r * 1.2)).hypot(dy / (r * 0.55));
            let cov = cover(1.0 - d, c.px / r.max(c.px)) * autumn;
            if cov > 0.01 {
                layer[i] = mix3(layer[i], col, cov * 0.82);
            }
        });
    }
}

fn draw_robin(c: &Canvas, layer: &mut [[f64; 3]], at: (f64, f64), size: f64, winter: f64, t: f64) {
    let bob = (t * 2.2).sin() * 0.06 * size;
    let body_u = (at.0 / c.ax).clamp(0.05, 0.95);
    let body_v = ((at.1 + bob) / c.ay).clamp(0.05, 0.95);
    let reach = size * 2.0;
    c.around((body_u, body_v), (reach, reach), |i, dx, dy| {
        let bx = dx / (size * 0.95);
        let by = dy / (size * 0.68);
        let body = cover(1.0 - bx.hypot(by), c.px / size.max(c.px));
        if body > 0.01 {
            let breast = smoothstep(-0.15, 0.45, bx) * smoothstep(-0.25, 0.45, by);
            let col = mix3(ROBIN_BACK, ROBIN_BREAST, breast);
            layer[i] = mix3(layer[i], col, body * winter);
        }
        // Small head just up and right of body.
        let hx = (dx - size * 0.62) / (size * 0.44);
        let hy = (dy + size * 0.42) / (size * 0.44);
        let head = cover(1.0 - hx.hypot(hy), c.px / size.max(c.px));
        if head > 0.01 {
            let face = smoothstep(-0.1, 0.55, hx);
            let col = mix3(ROBIN_BACK, ROBIN_BREAST, face * 0.8);
            layer[i] = mix3(layer[i], col, head * winter);
        }
    });
}

#[inline]
fn hash1(seed: u32) -> f64 {
    hash(i64::from(seed), 0, 0)
}

#[inline]
fn mix3(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    let t = k.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[cfg(test)]
#[path = "tree_that_knows_the_date_tests.rs"]
mod tests;
