//! *Under the wallpaper*: the surface is papered in sage and cream stripes, and something the
//! size of a mouse is running about beneath them. A round lump pushes the stripes apart as it
//! goes, bright on the side towards the lamp (the upper left) and dark on the other. It makes
//! five dashes from one hiding place to the next, naps, and goes again, never twice the same
//! way. Its dashes leave creases that smooth out behind it, a beat gives it a hiccup, and late at
//! night there is a second one that runs while the first naps.
//!
//! Why it cannot flash, whatever it does. The paper, its creases and the lump's dark side all lie
//! within a tenth of full light of each other, which the rule for flashes does not count
//! (`generator/flash_tests.rs`). Only the lump's lit side is brighter. A dash is a straight line,
//! and along any straight line across the lump that light comes up once and goes down once. One
//! lump at most dashes in a [`SLOT`], for [`MOVING`] of it, so a place brightens at most once a
//! slot; and `flashing.rs` in `lumap-core` holds the look to speed 3, where the first and the last
//! of any four dashes are a second apart.
//!
//! What it costs: the paper is worked out once for a size and read back. Each frame draws again
//! only the disc round the lump and the creases, and asks every pixel how far it is from those.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::{hash, value_noise};
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::sync::{Arc, Mutex, PoisonError};

/// How wide the door is that the dial's centimetres are measured on: the picture's short side.
const DOOR_CM: f64 = 80.0;

/// The width of a stripe, and how far apart the sprigs on a cream one are, in the square measure:
/// 4 and 8 cm on a door.
const STRIPE: f64 = 0.05;
const SPRIG: f64 = 0.1;

/// The paper's two colours, dim enough for the lump to show, and the colour the lit side of the
/// lump goes towards: never white.
const CREAM: [f64; 3] = [0.39, 0.365, 0.29];
const SAGE: [f64; 3] = [0.24, 0.30, 0.23];
const CREST: [f64; 3] = [0.86, 0.82, 0.70];

/// How far the lit side goes towards [`CREST`], and how much light the dark side and a crease lose.
const LIT: f64 = 0.85;
const DARK: f64 = 0.5;
const CREASE: f64 = 0.25;

/// How far the paper is lifted round the lump, as a share of the lump's own half width.
const FOOT: f64 = 1.3;
/// How far the lump pushes the pattern aside, as a share of the lifted disc's radius, and the most
/// it does: under half a stripe, so one edge at most passes a place.
const PUSH: f64 = 0.25;
const PUSH_MOST: f64 = 0.02;
/// The steepest slope of the lump's shape, `q (1 - q^2)` over `q` from 0 to 1.
const STEEPEST: f64 = 0.384_9;

/// The paper's torn edge: where it starts at least, how far in the tears go beyond that, and how
/// soft it is. The lumps keep inside all three ([`TORN`]).
const RIM: f64 = 0.012;
const TEARS: f64 = 0.02;
const SOFT: f64 = 0.02;
const TORN: f64 = RIM + TEARS + SOFT;

/// One dash and the stop after it, in seconds at speed 1, and the share of it spent moving.
const SLOT: f64 = 1.25;
const MOVING: f64 = 0.6;
/// How many slots a round has: a run and a nap.
const ROUND: i64 = 8;
/// The slots of a round in which each lump dashes: the first of them, and how many. No slot is in
/// both, so only one lump is ever moving.
const DARTS: [(i64, i64); 2] = [(1, 5), (6, 2)];

/// How many sizes of the paper are kept: a wall or two, and the Library's small picture.
const SIZES: usize = 4;

/// The paper, worked out for one size of picture.
struct Paper {
    w: u32,
    h: u32,
    ink: Vec<[f32; 3]>,
}

static PAPERS: Mutex<Vec<Arc<Paper>>> = Mutex::new(Vec::new());

impl Paper {
    fn new(c: &Canvas) -> Self {
        let mut ink = Vec::with_capacity(c.w as usize * c.h as usize);
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let (px, py) = c.sq(u, v);
                let rim = 0.5 * c.px + RIM + TEARS * value_noise(18.0 * px, 18.0 * py, 5.0);
                let there = smoothstep(rim, rim + SOFT, c.border(u, v));
                ink.push(pattern(px, py, c.px).map(|p| (p * there) as f32));
            }
        }
        Self {
            w: c.w,
            h: c.h,
            ink,
        }
    }

    /// The paper for canvas `c`: one kept from an earlier frame, or a new one.
    fn of(c: &Canvas) -> Arc<Self> {
        let mut kept = PAPERS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(paper) = kept.iter().find(|p| (p.w, p.h) == (c.w, c.h)) {
            return Arc::clone(paper);
        }
        let paper = Arc::new(Self::new(c));
        if kept.len() >= SIZES {
            kept.remove(0);
        }
        kept.push(Arc::clone(&paper));
        paper
    }
}

/// The paper's pattern at `(x, y)` in the square measure, `pixel` the size of one pixel there:
/// upright stripes, a sprig of two leaves up each cream one and a fine line down each sage one.
fn pattern(x: f64, y: f64, pixel: f64) -> [f64; 3] {
    let pair = x / (2.0 * STRIPE);
    let nearest = pair.round();
    // How far across from the middle of the nearest cream stripe.
    let dx = (pair - nearest) * 2.0 * STRIPE;
    let cream = cover(0.5 * STRIPE - dx.abs(), pixel);
    let row = y / SPRIG + 0.5 * nearest.rem_euclid(2.0);
    let dy = (row - row.round()) * SPRIG;
    let leaf = |side: f64| {
        const LONG: f64 = 0.013;
        const SHORT: f64 = 0.006;
        let lx = side * dx - 0.01;
        let along = (lx - dy) * FRAC_1_SQRT_2;
        let wide = (lx + dy) * FRAC_1_SQRT_2;
        cover((1.0 - (along / LONG).hypot(wide / SHORT)) * SHORT, pixel)
    };
    let stalk = cover((0.0018 - dx.abs()).min(0.025 - dy.abs()), pixel);
    let sprig = stalk.max(leaf(-1.0)).max(leaf(1.0));
    let line = 0.5 * cover(0.002 - (STRIPE - dx.abs()), pixel);
    let share = (cream * (1.0 - sprig) + line).min(1.0);
    std::array::from_fn(|k| SAGE[k] + (CREAM[k] - SAGE[k]) * share)
}

/// How many dashes lump `which` has made before slot `slot` of the look's clock.
fn darts_before(which: usize, slot: i64) -> i64 {
    let (first, count) = DARTS[which];
    slot.div_euclid(ROUND) * count + (slot.rem_euclid(ROUND) - first).clamp(0, count)
}

/// Whether lump `which` dashes in slot `slot`.
fn darts_in(which: usize, slot: i64) -> bool {
    darts_before(which, slot + 1) > darts_before(which, slot)
}

/// The `n`th hiding place of lump `which`, -1 to 1 across and down the part of the paper it may
/// use. Each is well over a quarter turn round the middle from the last, so every dash goes
/// somewhere; the first is near a bottom corner (the second lump's, the corner across from it).
fn hideout(which: usize, n: i64) -> (f64, f64) {
    let who = which as i64;
    let turn = 0.75 * PI + PI * who as f64 + 2.4 * n as f64 + 0.5 * (hash(n, 41 + who, 3) - 0.5);
    let out = if n == 0 {
        1.0
    } else {
        0.55 + 0.45 * hash(n, 43 + who, 5)
    };
    let (s, co) = turn.sin_cos();
    (
        (1.2 * out * co).clamp(-1.0, 1.0),
        (1.2 * out * s).clamp(-1.0, 1.0),
    )
}

/// A crease in the paper along the way a lump went.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Crease {
    from: (f64, f64),
    to: (f64, f64),
    /// How much of it is left, 0 to 1.
    left: f64,
}

/// One lump under the paper, in the square measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lump {
    x: f64,
    y: f64,
    /// How far from its middle the paper is lifted.
    r: f64,
    /// How far it is up, 0 (flat) to 1.
    up: f64,
    creases: [Option<Crease>; 3],
}

impl Lump {
    /// Lump `which` at `t` on canvas `c`, lifting the paper `r` round it and standing `up` high.
    fn at(which: usize, t: f64, c: &Canvas, r: f64, up: f64) -> Self {
        // As far as it may go from the middle: all of it stays on the whole of the paper.
        let far = |side: f64| (0.5 * side - 0.5 * c.px - TORN - r).max(0.0);
        let (hx, hy) = (far(c.ax), far(c.ay));
        let hide = |n: i64| {
            let (x, y) = hideout(which, n);
            (x * hx, y * hy)
        };
        let clock = t / SLOT;
        let slot = clock.floor() as i64;
        let from = hide(darts_before(which, slot));
        let to = hide(darts_before(which, slot + 1));
        let gone = smoothstep(0.0, MOVING, clock - slot as f64);
        let (x, y) = (
            from.0 + (to.0 - from.0) * gone,
            from.1 + (to.1 - from.1) * gone,
        );
        // This slot's dash as far as it has got, and the two before it, smoothing out.
        let creases = std::array::from_fn(|back| {
            let dash = slot - back as i64;
            let left = up * smoothstep(3.0, 1.0, clock - dash as f64);
            (darts_in(which, dash) && left > 0.0).then(|| Crease {
                from: hide(darts_before(which, dash)),
                to: if back == 0 {
                    (x, y)
                } else {
                    hide(darts_before(which, dash + 1))
                },
                left,
            })
        });
        Self {
            x,
            y,
            r,
            up,
            creases,
        }
    }

    /// Where `(px, py)` is from its middle, in radii of the lifted disc, and `1 - q^2` there:
    /// `None` where the paper lies flat.
    #[inline]
    fn under(&self, px: f64, py: f64) -> Option<(f64, f64, f64)> {
        let (qx, qy) = ((px - self.x) / self.r, (py - self.y) / self.r);
        let rest = 1.0 - qx * qx - qy * qy;
        (rest > 0.0).then_some((qx, qy, rest))
    }

    /// How far the pattern at `(px, py)` has been pushed away from its middle.
    #[inline]
    fn push(&self, px: f64, py: f64) -> (f64, f64) {
        let Some((qx, qy, rest)) = self.under(px, py) else {
            return (0.0, 0.0);
        };
        let far = (PUSH * self.r).min(PUSH_MOST) * self.up * rest / STEEPEST;
        (qx * far, qy * far)
    }

    /// How much the slope at `(px, py)` faces the lamp at the upper left: 1 where it faces it
    /// most, 0 where the paper is level, -1 where it is turned away most.
    #[inline]
    fn facing(&self, px: f64, py: f64) -> f64 {
        self.under(px, py).map_or(0.0, |(qx, qy, rest)| {
            (-(qx + qy) * FRAC_1_SQRT_2 * rest / STEEPEST).clamp(-1.0, 1.0)
        })
    }

    /// How much light its creases take at `(px, py)`.
    #[inline]
    fn creased(&self, px: f64, py: f64, pixel: f64) -> f64 {
        self.creases.iter().flatten().fold(0.0, |most: f64, k| {
            let off = off_line(px, py, k.from, k.to);
            most.max(CREASE * k.left * cover(0.0025 - off, pixel))
        })
    }
}

/// How much of the second lump there is at `hour`: all of it from soon after eleven at night to
/// just before five, none by day or when nothing says what time it is.
fn late(hour: Option<ShowHour>) -> f64 {
    hour.map_or(0.0, |h| {
        let since = (h.hour() - 23.0).rem_euclid(24.0);
        smoothstep(0.0, 0.02, since) * smoothstep(6.0, 5.98, since)
    })
}

/// The lumps under the paper at `t`.
fn lumps(
    t: f64,
    c: &Canvas,
    pulse: AudioPulse,
    dial: Option<f32>,
    hour: Option<ShowHour>,
) -> Vec<Lump> {
    let across = GeneratorKind::UnderTheWallpaper
        .dial()
        .map_or(6.0, |d| d.value(dial))
        / DOOR_CM;
    let r = 0.5 * FOOT * across;
    // It breathes, and a beat is a hiccup: together too little for a flash of their own.
    let breath = 0.5 + 0.5 * (0.4 * TAU * t).sin();
    let up = smoothstep(0.2, 1.1, t.abs())
        * (0.89 + 0.03 * breath + 0.08 * f64::from(pulse.beat_hit.clamp(0.0, 1.0)));
    [up, up * late(hour)]
        .into_iter()
        .enumerate()
        .filter(|(_, up)| *up > 0.0)
        .map(|(which, up)| Lump::at(which, t, c, r, up))
        .collect()
}

/// Draws the paper and what runs about under it at `t` (seconds on the look's own clock), with its
/// dial at `dial` (`None`: its default) and for `hour` when the show says what time it is.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
    hour: Option<ShowHour>,
) -> Frame {
    let lumps = lumps(t, &c, pulse, dial, hour);
    let paper = Paper::of(&c);
    let wide = c.w as usize;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let (mut lit, mut dark) = (0.0_f64, 0.0_f64);
        let mut from = None;
        for l in &lumps {
            if l.under(px, py).is_none() {
                continue;
            }
            let facing = l.facing(px, py);
            lit = lit.max(LIT * l.up * smoothstep(0.0, 1.0, facing));
            dark = dark.max(DARK * l.up * -facing);
            let (dx, dy) = l.push(px, py);
            let (fx, fy) = from.unwrap_or((px, py));
            from = Some((fx - dx, fy - dy));
        }
        // The lumps keep to the whole of the paper, so its torn edge is never under one.
        let ink = match from {
            Some((fx, fy)) => pattern(fx, fy, c.px),
            None => {
                // A crease shows where the paper lies flat again.
                for l in &lumps {
                    dark = dark.max(l.creased(px, py, c.px));
                }
                paper.ink[y as usize * wide + x as usize].map(f64::from)
            }
        };
        let kept = 1.0 - dark * (1.0 - lit);
        std::array::from_fn(|k| {
            let p = ink[k] * kept;
            p + (CREST[k] - p) * lit
        })
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "under_the_wallpaper_tests.rs"]
mod tests;
