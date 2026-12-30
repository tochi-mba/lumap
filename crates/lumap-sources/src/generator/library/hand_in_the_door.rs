//! *Hand in the door*: the door looks like evenly lit stretched cloth, and every half minute
//! a hand (or two hands, or cat's paws) presses softly out from the other side. Five small
//! fingertip dents break through first, then the whole palm follows, then it draws back and
//! the door is perfectly even again.
//!
//! Height maps are baked once per pose at 160x160 using smooth-max capsule unions so the joins
//! read like stretched cloth rather than a rigid glove. Shading is clamped well below full white
//! so a door at eye height stays comfortable and photosafe.

use super::super::canvas::{smoothstep, Canvas};
use super::super::hash;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// Resolution of each baked pose height map.
const MAP_SIZE: usize = 160;
/// Seconds between consecutive presses at speed 1.
pub(super) const CYCLE_SECS: f64 = 30.0;
/// Seconds a single press lasts inside a cycle (smooth rise, brief hold, smooth retreat).
pub(super) const PRESS_SECS: f64 = 6.0;
/// Resting door brightness (warm neutral well below full white).
pub(super) const BASE_LEVEL: f64 = 0.62;
/// Maximum shaded brightness allowed on steep upper-left slopes.
const MAX_SHADE: f64 = 0.85;
/// Minimum shaded brightness allowed on recessed lower-right slopes.
const MIN_SHADE: f64 = 0.08;
/// Share of surface height spanned by the baked hand map.
const STAMP_SPAN: f64 = 0.56;

/// Who presses out from behind the door, picked by the look's dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Visitor {
    /// One hand pressing out (fingertips first, then palm).
    Hand,
    /// Two hands side by side, slightly staggered.
    TwoHands,
    /// Two soft cat paws gently kneading in turn.
    CatPaws,
}

impl Visitor {
    fn from_dial(dial: Option<f32>) -> Self {
        let v = GeneratorKind::HandInTheDoor
            .dial()
            .map_or(0.0, |d| d.value(dial));
        if v >= 1.5 {
            Self::CatPaws
        } else if v >= 0.5 {
            Self::TwoHands
        } else {
            Self::Hand
        }
    }
}

/// Smooth-max union (polynomial, `k > 0`) for soft cloth joins between capsules.
#[inline]
fn smax(a: f64, b: f64, k: f64) -> f64 {
    let h = (0.5 + 0.5 * (a - b) / k).clamp(0.0, 1.0);
    b + (a - b) * h + k * h * (1.0 - h)
}

/// Distance from `(px, py)` to segment `a..b`.
#[inline]
fn seg_dist(px: f64, py: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
    let denom = vx * vx + vy * vy;
    let t = if denom > 1e-12 {
        (((px - a[0]) * vx + (py - a[1]) * vy) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - (a[0] + vx * t)).hypot(py - (a[1] + vy * t))
}

/// Rounded dome height for a tapered capsule with peak `peak`.
fn capsule(px: f64, py: f64, a: [f64; 2], b: [f64; 2], r0: f64, r1: f64, peak: f64) -> f64 {
    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
    let denom = vx * vx + vy * vy;
    let t = if denom > 1e-12 {
        (((px - a[0]) * vx + (py - a[1]) * vy) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let r = r0 + (r1 - r0) * t;
    let d = seg_dist(px, py, a, b) / r.max(1e-4);
    if d >= 1.0 {
        0.0
    } else {
        peak * (1.0 - d * d).sqrt()
    }
}

/// One rounded elliptical dome.
fn dome(px: f64, py: f64, cx: f64, cy: f64, rx: f64, ry: f64, peak: f64) -> f64 {
    let u = (px - cx) / rx.max(1e-4);
    let v = (py - cy) / ry.max(1e-4);
    let d2 = u * u + v * v;
    if d2 >= 1.0 {
        0.0
    } else {
        peak * (1.0 - d2).sqrt()
    }
}

/// Evaluates one right hand centred around `(ox, oy)` in map coords `-1..=1` (y down).
/// Fingertip pads reach `1.0` while the palm sits around `0.78`, so fingertips always emerge
/// through the stretched door cloth first.
fn eval_hand(px: f64, py: f64, ox: f64, oy: f64, mirror: f64, scale: f64) -> f64 {
    let x = ((px - ox) * mirror) / scale;
    let y = (py - oy) / scale;
    // Wrist and broad rounded palm (slightly narrower towards wrist).
    let mut h = capsule(x, y, [-0.02, 0.36], [0.0, 0.62], 0.24, 0.19, 0.56);
    h = smax(h, dome(x, y, 0.0, 0.14, 0.33, 0.30, 0.78), 0.11);
    // Thenar pad beneath thumb.
    h = smax(h, dome(x, y, -0.22, 0.22, 0.16, 0.20, 0.76), 0.10);
    // Thumb angled outward (tip rises slightly higher than palm).
    h = smax(
        h,
        capsule(x, y, [-0.26, 0.18], [-0.52, -0.14], 0.11, 0.095, 0.84),
        0.08,
    );
    h = smax(h, dome(x, y, -0.53, -0.16, 0.10, 0.10, 0.96), 0.05);
    // Four fingers (real relative lengths and subtle splay; fingertips peak at 1.0).
    let fingers = [
        ([-0.22, -0.05], [-0.29, -0.56], 0.088, 0.075, 0.86, 1.00),
        ([-0.06, -0.09], [-0.07, -0.68], 0.092, 0.078, 0.88, 1.00),
        ([0.11, -0.07], [0.14, -0.61], 0.088, 0.074, 0.86, 0.99),
        ([0.26, -0.01], [0.33, -0.45], 0.076, 0.064, 0.83, 0.96),
    ];
    for (a, b, r0, r1, shaft_peak, tip_peak) in fingers {
        h = smax(h, capsule(x, y, a, b, r0, r1, shaft_peak), 0.065);
        h = smax(
            h,
            dome(x, y, b[0], b[1], r1 * 1.05, r1 * 1.12, tip_peak),
            0.045,
        );
    }
    h.clamp(0.0, 1.0)
}

/// Evaluates one soft cat paw centred at `(ox, oy)` in map coords `-1..=1`.
fn eval_paw(px: f64, py: f64, ox: f64, oy: f64, scale: f64) -> f64 {
    let x = (px - ox) / scale;
    let y = (py - oy) / scale;
    let mut h = dome(x, y, 0.0, 0.14, 0.30, 0.24, 0.78);
    // Soft wrist fade behind the main pad.
    h = smax(
        h,
        capsule(x, y, [0.0, 0.20], [0.0, 0.56], 0.22, 0.17, 0.45),
        0.12,
    );
    // Four rounded toe beans rising above the main pad so they show first.
    let toes = [
        (-0.27, -0.14, 0.115, 0.135, 0.96),
        (-0.10, -0.28, 0.120, 0.140, 1.00),
        (0.10, -0.28, 0.120, 0.140, 1.00),
        (0.27, -0.14, 0.115, 0.135, 0.96),
    ];
    for (tx, ty, rx, ry, peak) in toes {
        h = smax(h, dome(x, y, tx, ty, rx, ry, peak), 0.055);
    }
    h.clamp(0.0, 1.0)
}

/// Builds and caches a 160x160 height map for the given visitor.
fn baked_map(visitor: Visitor) -> &'static [f32] {
    static HAND: OnceLock<Vec<f32>> = OnceLock::new();
    static TWO: OnceLock<Vec<f32>> = OnceLock::new();
    static PAWS: OnceLock<Vec<f32>> = OnceLock::new();
    let slot = match visitor {
        Visitor::Hand => &HAND,
        Visitor::TwoHands => &TWO,
        Visitor::CatPaws => &PAWS,
    };
    slot.get_or_init(|| {
        let mut data = vec![0.0_f32; MAP_SIZE * MAP_SIZE];
        let denom = (MAP_SIZE - 1) as f64;
        for gy in 0..MAP_SIZE {
            let py = (gy as f64 / denom) * 2.0 - 1.0;
            for gx in 0..MAP_SIZE {
                let px = (gx as f64 / denom) * 2.0 - 1.0;
                let h = match visitor {
                    Visitor::Hand => eval_hand(px, py, 0.0, 0.06, 1.0, 0.96),
                    Visitor::TwoHands => {
                        let left = eval_hand(px, py, -0.44, 0.10, -1.0, 0.72);
                        let right = eval_hand(px, py, 0.44, 0.04, 1.0, 0.72) * 0.96;
                        smax(left, right, 0.04)
                    }
                    Visitor::CatPaws => {
                        let left = eval_paw(px, py, -0.36, 0.08, 0.62);
                        let right = eval_paw(px, py, 0.36, -0.02, 0.62);
                        smax(left, right, 0.05)
                    }
                };
                data[gy * MAP_SIZE + gx] = h.clamp(0.0, 1.0) as f32;
            }
        }
        data
    })
}

/// Bilinear lookup into a baked `MAP_SIZE x MAP_SIZE` height map in normalized `0..=1` coords.
fn sample_map(map: &[f32], u: f64, v: f64) -> f64 {
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return 0.0;
    }
    let max = (MAP_SIZE - 1) as f64;
    let fx = u * max;
    let fy = v * max;
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(MAP_SIZE - 1);
    let y1 = (y0 + 1).min(MAP_SIZE - 1);
    let tx = fx - x0 as f64;
    let ty = fy - y0 as f64;
    let a = f64::from(map[y0 * MAP_SIZE + x0]);
    let b = f64::from(map[y0 * MAP_SIZE + x1]);
    let c = f64::from(map[y1 * MAP_SIZE + x0]);
    let d = f64::from(map[y1 * MAP_SIZE + x1]);
    let top = a + (b - a) * tx;
    let bot = c + (d - c) * tx;
    top + (bot - top) * ty
}

/// Returns press protrusion (`0.0` = flat door, `1.0` = full palm pressed out) and deterministic
/// cycle anchor `(cx, cy)` for time `t`.
pub(super) fn press_state(t: f64, pulse: AudioPulse) -> (f64, [f64; 2]) {
    let cycle = (t / CYCLE_SECS).floor() as i64;
    let local = t.rem_euclid(CYCLE_SECS);
    // Start 1 s into the cycle so t=0 is a flat door; finish by 7 s so the rest of the cycle
    // rests calm and flat before the next press arrives elsewhere.
    let press_start = 1.0;
    let u = local - press_start;
    let base = if (0.0..PRESS_SECS).contains(&u) {
        if u < 2.2 {
            smoothstep(0.0, 2.2, u)
        } else if u < 3.4 {
            1.0
        } else {
            1.0 - smoothstep(3.4, PRESS_SECS, u)
        }
    } else {
        0.0
    };
    let beat = if pulse.beat_hit.is_finite() {
        f64::from(pulse.beat_hit.clamp(0.0, 1.0)) * 0.08 * base
    } else {
        0.0
    };
    let cx = 0.5 + (hash(cycle, 17, 0) - 0.5) * 0.34;
    let cy = 0.52 + (hash(cycle, 53, 0) - 0.5) * 0.28;
    ((base + beat).clamp(0.0, 1.0), [cx, cy])
}

/// Relief height pushed through the stretched cloth at surface position `(x, y)` (in `0..=1`
/// square canvas coords): `baked - gap`, clamped >= 0, so fingertips appear before the palm.
fn cloth_height(
    map: &[f32],
    x: f64,
    y: f64,
    center: [f64; 2],
    span: f64,
    press: f64,
    knead: f64,
) -> f64 {
    if press <= 0.0001 {
        return 0.0;
    }
    let u = 0.5 + (x - center[0]) / span;
    let v = 0.5 + (y - center[1]) / span;
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return 0.0;
    }
    // Slight alternating left/right depth sway when cat's paws knead.
    let sway = if knead.abs() > 1e-6 {
        knead * (if u < 0.5 { 1.0 } else { -1.0 })
    } else {
        0.0
    };
    let gap = (1.0 - press * 0.94 + sway).clamp(0.06, 1.0);
    let raw = sample_map(map, u, v);
    let out = (raw - gap).max(0.0);
    // Gentle soft cloth skirt so the emerging rim curves smoothly out of the door.
    out * (0.75 + 0.25 * smoothstep(0.0, 0.25, out))
}

/// Renders *Hand in the door* at time `t` with optional `dial` (`0` hand, `1` two hands,
/// `2` cat's paws).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let visitor = Visitor::from_dial(dial);
    let map = baked_map(visitor);
    let (press, center) = press_state(t, pulse);
    let knead = if visitor == Visitor::CatPaws {
        0.09 * (t * TAU / 2.2).sin() * press
    } else {
        0.0
    };
    let span = STAMP_SPAN;
    let anchor = [(center[0] - 0.5) * c.ax, (center[1] - 0.5) * c.ay];
    let eps = 0.012;
    let light = [-0.45_f64, -0.55_f64, 0.70_f64];
    c.paint(color, move |ix, iy| {
        if press <= 0.0001 {
            return [BASE_LEVEL; 3];
        }
        let (u, v) = c.uv(ix, iy);
        let (x, y) = c.sq(u, v);
        let h = cloth_height(map, x, y, anchor, span, press, knead);
        if h <= 0.0001 {
            return [BASE_LEVEL; 3];
        }
        let hx = cloth_height(map, x + eps, y, anchor, span, press, knead)
            - cloth_height(map, x - eps, y, anchor, span, press, knead);
        let hy = cloth_height(map, x, y + eps, anchor, span, press, knead)
            - cloth_height(map, x, y - eps, anchor, span, press, knead);
        let slope = 4.2;
        let (nx, ny, nz) = (-hx * slope, -hy * slope, 1.0);
        let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
        let ndotl = ((nx * light[0] + ny * light[1] + nz * light[2]) * inv).clamp(-1.0, 1.0);
        let crease = 1.0 - 0.14 * (1.0 - smoothstep(0.0, 0.16, h));
        let shade = (BASE_LEVEL * crease + 0.24 * ndotl + 0.08 * h).clamp(MIN_SHADE, MAX_SHADE);
        [shade; 3]
    })
}

#[cfg(test)]
#[path = "hand_in_the_door_tests.rs"]
mod tests;
