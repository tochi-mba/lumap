//! The split-flap face: the hours and the minutes (and the seconds, if shown) on big dim tiles
//! on black, a hinge cut across each, the figures bright. When a tile's number changes its top
//! flap falls over the hinge in [`FLIP`] seconds, showing the new number's top behind it, and
//! the new bottom comes down over the old one.
//!
//! The flip happens in the last [`FLIP`] seconds before the change, so at the turn of the
//! second (and in any picture drawn at a whole second) the tiles show the time exactly.

use super::art::{hms, hour_text, Paint};
use super::{Look, DAY};
use crate::status::canvas::Canvas;
use std::f32::consts::PI;

/// How long a flap takes to fall, in seconds.
pub(super) const FLIP: f64 = 0.18;
/// How many pictures a fall is drawn in.
const STEPS: u64 = 10;
/// How bright a tile's plate is: a dark grey card under bright figures.
pub(super) const PLATE: f32 = 0.16;

/// One tile: its middle and how far it reaches from it each way, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tile {
    pub cx: f32,
    pub cy: f32,
    pub hw: f32,
    pub hh: f32,
}

impl Tile {
    /// The hinge's thickness.
    pub fn slit(self) -> f32 {
        (self.hh * 0.05).max(2.0)
    }
}

/// Where the tiles go in a picture `w` by `h`: hours and minutes side by side, the seconds on a
/// smaller tile under them in a square picture or a third tile in line in a wide one, all one
/// above another in a tall one.
pub(super) fn layout(w: f32, h: f32, seconds: bool) -> Vec<Tile> {
    if w > h * 1.5 {
        let n = if seconds { 3.0 } else { 2.0 };
        let th = h * 0.8;
        let gap = h * if seconds { 0.16 } else { 0.22 };
        let tw = ((w * 0.94 - gap * (n - 1.0)) / n).min(th * 1.25);
        let x0 = (w - (tw * n + gap * (n - 1.0))) / 2.0;
        (0..n as usize)
            .map(|i| Tile {
                cx: x0 + tw / 2.0 + i as f32 * (tw + gap),
                cy: h / 2.0,
                hw: tw / 2.0,
                hh: th / 2.0,
            })
            .collect()
    } else if h > w * 1.3 {
        // A door: one above another, the seconds small at the foot.
        let foot = if seconds { 0.5 } else { 0.0 };
        let gap = w * 0.06;
        let tw = (w * 0.86).min((h * 0.92 - gap * 2.0) / (2.0 + foot) * 1.15);
        let th = tw / 1.15;
        let all = th * (2.0 + foot) + gap * if seconds { 2.0 } else { 1.0 };
        let top = (h - all) / 2.0;
        let mut out: Vec<Tile> = (0..2)
            .map(|i| Tile {
                cx: w / 2.0,
                cy: top + th / 2.0 + i as f32 * (th + gap),
                hw: tw / 2.0,
                hh: th / 2.0,
            })
            .collect();
        if seconds {
            out.push(Tile {
                cx: w / 2.0,
                cy: top + 2.0 * (th + gap) + th * foot / 2.0,
                hw: tw * foot / 2.0,
                hh: th * foot / 2.0,
            });
        }
        out
    } else {
        let u = w.min(h);
        let (tw, th, gap) = (u * 0.4, u * 0.44, u * 0.08);
        let cy = if seconds { h / 2.0 - u * 0.1 } else { h / 2.0 };
        let mut out = vec![
            Tile {
                cx: w / 2.0 - gap / 2.0 - tw / 2.0,
                cy,
                hw: tw / 2.0,
                hh: th / 2.0,
            },
            Tile {
                cx: w / 2.0 + gap / 2.0 + tw / 2.0,
                cy,
                hw: tw / 2.0,
                hh: th / 2.0,
            },
        ];
        if seconds {
            out.push(Tile {
                cx: w / 2.0,
                cy: cy + th / 2.0 + u * 0.15,
                hw: u * 0.13,
                hh: u * 0.09,
            });
        }
        out
    }
}

/// What the tiles say at `s` seconds since midnight.
pub(super) fn texts(s: f64, seconds: bool, hours24: bool) -> Vec<String> {
    let t = hms(s);
    let mut out = vec![hour_text(t.h, hours24), format!("{:02}", t.m)];
    if seconds {
        out.push(format!("{:02}", t.s));
    }
    out
}

/// How far through its fall a flap is at `s`, eased (0 to 1), while one falls: in the last
/// [`FLIP`] seconds of a second.
pub(super) fn flip_progress(s: f64) -> Option<f32> {
    let frac = s.rem_euclid(DAY).fract();
    (frac >= 1.0 - FLIP).then(|| {
        let p = (((frac - (1.0 - FLIP)) / FLIP) as f32).clamp(0.0, 1.0);
        p * p * (3.0 - 2.0 * p)
    })
}

/// Which of the fall's pictures shows at `s` (1 to [`STEPS`]), while a tile is falling: every
/// second with seconds shown, in the last second of a minute without.
pub(super) fn flip_step(seconds: bool, s: f64) -> Option<u64> {
    let s = s.rem_euclid(DAY);
    let frac = s.fract();
    if frac < 1.0 - FLIP || (!seconds && s.floor() as u64 % 60 != 59) {
        return None;
    }
    let into = ((frac - (1.0 - FLIP)) / FLIP * STEPS as f64).floor() as u64;
    Some(1 + into.min(STEPS - 1))
}

/// The moment the fall's picture `step` is drawn at, in the second starting at `whole`.
pub(super) fn step_time(whole: u64, step: u64) -> f64 {
    whole as f64 + 1.0 - FLIP + (step as f64 - 0.5) / STEPS as f64 * FLIP
}

/// The figures' size on `tile`: as big as two figures fit, the same for every number.
fn figure_size(p: &Paint, tile: Tile) -> f32 {
    let per_px = p.measure("00", 100.0) / 100.0;
    let by_width = 2.0 * tile.hw * 0.82 / per_px.max(0.1);
    // Inter's figures stand 0.727 of the size; they take 62 % of the tile's height.
    let by_height = 2.0 * tile.hh * 0.62 / 0.727;
    by_width.min(by_height)
}

/// One still tile: the plate in two flaps (an outline in a bright room), the figures, and the
/// hinge cut through both.
fn draw_tile(c: &mut Canvas, p: &Paint, t: Tile, text: &str, size: f32) {
    let slit = t.slit();
    let r = t.hh * 0.12;
    if p.fine {
        let fh = (t.hh - slit / 2.0) / 2.0;
        let plate = p.dim(PLATE);
        c.rounded(t.cx, t.cy - slit / 2.0 - fh, t.hw, fh, r, plate);
        c.rounded(t.cx, t.cy + slit / 2.0 + fh, t.hw, fh, r, plate);
    } else {
        // A dim card washes out on a lit wall; its edge still reads.
        let edge = (1.5 * p.stroke).max(1.0);
        c.rounded_outline(t.cx, t.cy, t.hw, t.hh, r, edge, p.dim(0.6));
    }
    p.text(c, text, (t.cx, t.cy), size, 0.5, p.lit(1.0));
    let pad = p.reach() + 2.0;
    c.clear_rect(
        t.cx - t.hw - pad,
        t.cy - slit / 2.0,
        t.cx + t.hw + pad,
        t.cy + slit / 2.0,
    );
}

/// A tile turning over from `old` to `new`, `e` of the way (eased).
fn flipping_tile(c: &mut Canvas, p: &Paint, t: Tile, (old, new): (&str, &str), size: f32, e: f32) {
    let pad = p.reach() + 2.0;
    let x0 = (t.cx - t.hw - pad).floor().max(0.0) as u32;
    let x1 = ((t.cx + t.hw + pad).ceil().max(0.0) as u32).min(c.width);
    let y0 = (t.cy - t.hh - pad).floor().max(0.0) as u32;
    let y1 = ((t.cy + t.hh + pad).ceil().max(0.0) as u32).min(c.height);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    // Both numbers on a canvas of the tile's own size.
    let own = Tile {
        cx: t.cx - x0 as f32,
        cy: t.cy - y0 as f32,
        ..t
    };
    let mut was = Canvas::new(x1 - x0, y1 - y0);
    draw_tile(&mut was, p, own, old, size);
    let mut will = Canvas::new(x1 - x0, y1 - y0);
    draw_tile(&mut will, p, own, new, size);
    let hinge = t.cy;
    let half = t.hh + pad;
    // The old top folds down to the hinge, then the new bottom unfolds from it.
    let falling = (PI * e).cos().max(0.0);
    let rising = (-(PI * e).cos()).max(0.0);
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let (src, from, gain) = if py < hinge {
            if e < 0.5 && py >= hinge - falling * half {
                (&was, hinge - (hinge - py) / falling, 0.55 + 0.45 * falling)
            } else {
                (&will, py, 1.0)
            }
        } else if e >= 0.5 && py < hinge + rising * half {
            (&will, hinge + (py - hinge) / rising, 0.55 + 0.45 * rising)
        } else {
            (&was, py, 1.0)
        };
        let from = from - y0 as f32;
        if from.is_finite() && from >= 0.0 {
            c.add_row_from(src, x0, y, from as u32, gain);
        }
    }
}

/// The split-flap face at `s` seconds since midnight.
pub(super) fn split_flip(c: &mut Canvas, p: &Paint, look: Look, s: f64) {
    let s = s.rem_euclid(DAY);
    let tiles = layout(p.w, p.h, look.seconds);
    let now = texts(s, look.seconds, look.hours24);
    let next = texts(s.floor() + 1.0, look.seconds, look.hours24);
    let flip = flip_progress(s);
    for (i, &t) in tiles.iter().enumerate() {
        let size = figure_size(p, t);
        match flip {
            Some(e) if now[i] != next[i] => {
                flipping_tile(c, p, t, (&now[i], &next[i]), size, e);
            }
            _ => draw_tile(c, p, t, &now[i], size),
        }
    }
    // A colon between tiles side by side.
    for pair in tiles.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (a.cy - b.cy).abs() > 0.5 {
            continue;
        }
        let gap = (b.cx - b.hw) - (a.cx + a.hw);
        let x = a.cx + a.hw + gap / 2.0;
        let r = (gap * 0.16).min(a.hh * 0.07) * p.stroke.min(1.3);
        for dy in [-0.3, 0.3] {
            c.disc(x, a.cy + dy * a.hh, r, p.lit(0.85));
        }
    }
}
