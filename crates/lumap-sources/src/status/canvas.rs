//! A small light canvas for the device status panel: shapes given by their signed distance,
//! anti-aliased over one pixel, with a soft glow that fades to black. Light adds, as it does on
//! a wall, and the finished picture is squeezed under a brightness cap.

mod text;
mod tiles;

use crate::Frame;
pub use text::{missing_letters, TextMask, Writing};
pub use tiles::{Tiles, TILE};

/// An RGB colour of light, each channel 0 to 1 (more adds up).
pub type Rgb = [f32; 3];

/// How a shape is lit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    /// Its colour.
    pub color: Rgb,
    /// How strongly, 0 to 1.
    pub alpha: f32,
    /// A halo outside the shape, as a share of `alpha` at the edge.
    pub glow: f32,
    /// How far the halo reaches, in pixels: gone there.
    pub reach: f32,
}

impl Ink {
    /// Plain light, no halo.
    #[must_use]
    pub fn new(color: Rgb, alpha: f32) -> Self {
        Self {
            color,
            alpha: alpha.max(0.0),
            glow: 0.0,
            reach: 0.0,
        }
    }

    /// The same light with a halo of `strength` reaching `reach` pixels.
    #[must_use]
    pub fn glow(self, strength: f32, reach: f32) -> Self {
        Self {
            glow: strength.max(0.0),
            reach: reach.max(0.0),
            ..self
        }
    }

    /// The same light, `k` times as strong.
    #[must_use]
    pub fn times(self, k: f32) -> Self {
        Self {
            alpha: (self.alpha * k).max(0.0),
            ..self
        }
    }
}

/// Mixes `a` towards `b` by `t`.
#[must_use]
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The length of `(x, y)`: as `hypot`, without its care for numbers no picture has, which
/// costs more than the rest of a distance put together.
#[inline]
fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// The distance from `(x, y)` to a circle's edge (negative inside).
#[must_use]
pub fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    length(x - cx, y - cy) - r
}

/// The distance from `(x, y)` to a rounded box centred on `(cx, cy)`, `hw` by `hh` from its
/// centre to its sides, its corners rounded by `r` (negative inside).
#[must_use]
pub fn rounded_box(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let r = r.min(hw).min(hh).max(0.0);
    let qx = (x - cx).abs() - hw + r;
    let qy = (y - cy).abs() - hh + r;
    length(qx.max(0.0), qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// The distance from `(x, y)` to the segment from `a` to `b`.
#[must_use]
pub fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let h = if len > 0.0 {
        (((x - a.0) * dx + (y - a.1) * dy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    length(x - a.0 - dx * h, y - a.1 - dy * h)
}

/// The distance from `(x, y)` to an arc of radius `r` round `(cx, cy)` from angle `from`
/// (radians, clockwise from the right on screen) through `sweep`, with round ends.
#[must_use]
pub fn arc(x: f32, y: f32, cx: f32, cy: f32, r: f32, from: f32, sweep: f32) -> f32 {
    if sweep >= std::f32::consts::TAU {
        return (length(x - cx, y - cy) - r).abs();
    }
    let end = |a: f32| (cx + r * a.cos(), cy + r * a.sin());
    arc_with_ends(x, y, cx, cy, r, from, sweep, [end(from), end(from + sweep)])
}

#[inline]
fn arc_with_ends(
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    r: f32,
    from: f32,
    sweep: f32,
    ends: [(f32, f32); 2],
) -> f32 {
    let (dx, dy) = (x - cx, y - cy);
    if sweep >= std::f32::consts::TAU {
        return (length(dx, dy) - r).abs();
    }
    let rel = (dy.atan2(dx) - from).rem_euclid(std::f32::consts::TAU);
    if rel <= sweep {
        return (length(dx, dy) - r).abs();
    }
    let (a, b) = (ends[0], ends[1]);
    length(x - a.0, y - a.1).min(length(x - b.0, y - b.1))
}

/// The distance from `(x, y)` to a closed polygon's edge (negative inside).
#[must_use]
pub fn polygon(x: f32, y: f32, points: &[(f32, f32)]) -> f32 {
    let Some(&first) = points.first() else {
        return f32::MAX;
    };
    let mut d = (x - first.0).powi(2) + (y - first.1).powi(2);
    let mut sign = 1.0;
    let mut j = points.len() - 1;
    for (i, &vi) in points.iter().enumerate() {
        let vj = points[j];
        let (ex, ey) = (vj.0 - vi.0, vj.1 - vi.1);
        let (wx, wy) = (x - vi.0, y - vi.1);
        let len = ex * ex + ey * ey;
        let h = if len > 0.0 {
            ((wx * ex + wy * ey) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (bx, by) = (wx - ex * h, wy - ey * h);
        d = d.min(bx * bx + by * by);
        let c = [y >= vi.1, y < vj.1, ex * wy > ey * wx];
        if c.iter().all(|&v| v) || c.iter().all(|&v| !v) {
            sign = -sign;
        }
        j = i;
    }
    sign * d.sqrt()
}

/// One side of a polygon.
type Edge = ((f32, f32), (f32, f32));

/// How far from its edge a shape lit with `ink` still lights anything.
fn outer(ink: Ink) -> f32 {
    if ink.glow > 0.0 {
        ink.reach.max(0.5)
    } else {
        0.5
    }
}

/// The middle of the whole block that the pixels `[x0, y0, x1, y1]` are part of.
fn middle([x0, y0, _, _]: [u32; 4]) -> (f32, f32) {
    let at = |v: u32| (v / BLOCK * BLOCK + BLOCK / 2) as f32;
    (at(x0), at(y0))
}

/// Side of the squares a shape is walked in: one a shape's distance says is wholly dark is
/// passed over, one wholly lit is filled.
const BLOCK: u32 = 16;
/// From the middle of a block to its corner, and a little.
const HALF_BLOCK: f32 = 11.4;

/// Where light is gathered before it becomes a frame.
pub struct Canvas {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    light: Vec<Rgb>,
    /// The tiles anything was drawn in: every other one is dark.
    touched: Tiles,
    /// The only tiles that are painted, when just part of the picture is painted again.
    clip: Option<Tiles>,
}

impl Canvas {
    /// A dark canvas.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        Self {
            width: w,
            height: h,
            light: vec![[0.0; 3]; w as usize * h as usize],
            touched: Tiles::new(w, h),
            clip: None,
        }
    }

    /// Clears and (if needed) resizes this canvas for reuse without reallocating `light`.
    pub fn reset(&mut self, width: u32, height: u32) {
        let (w, h) = (width.max(1), height.max(1));
        self.clip = None;
        if (w, h) == (self.width, self.height) {
            let lit = std::mem::take(&mut self.touched);
            self.darken(&lit);
            self.touched = lit;
            self.touched.clear();
            return;
        }
        self.width = w;
        self.height = h;
        self.light.clear();
        self.light.resize(w as usize * h as usize, [0.0; 3]);
        self.touched = Tiles::new(w, h);
    }

    /// The tiles anything was drawn in: every other one is dark.
    #[must_use]
    pub fn touched(&self) -> &Tiles {
        &self.touched
    }

    /// Puts out every light in `tiles`.
    pub fn darken(&mut self, tiles: &Tiles) {
        for (tx, ty) in tiles.marked() {
            let (x0, x1) = (tx * TILE, ((tx + 1) * TILE).min(self.width));
            for y in ty * TILE..((ty + 1) * TILE).min(self.height) {
                let row = (y * self.width) as usize;
                self.light[row + x0 as usize..row + x1 as usize].fill([0.0; 3]);
            }
        }
    }

    /// Paints only in `tiles` from now on; `None` paints everywhere again.
    pub fn keep_to(&mut self, tiles: Option<Tiles>) {
        self.clip = tiles;
    }

    /// Whether the tile in column `tx` of row `ty` is painted.
    #[inline]
    fn open(&self, tx: u32, ty: u32) -> bool {
        self.clip.as_ref().is_none_or(|c| c.get(tx, ty))
    }

    #[inline]
    fn shade_pixel(&mut self, idx: usize, d: f32, ink: Ink) {
        let mut k = (0.5 - d).clamp(0.0, 1.0);
        if ink.glow > 0.0 && d > -0.5 && ink.reach > 0.0 {
            let f = (1.0 - d.max(0.0) / ink.reach).max(0.0);
            k += (1.0 - k) * ink.glow * f * f;
        }
        if k <= 0.0 {
            return;
        }
        let a = k * ink.alpha;
        let p = &mut self.light[idx];
        for (v, c) in p.iter_mut().zip(ink.color) {
            *v += c * a;
        }
    }

    /// The pixels a shape inside `bounds` can light, halo and all: left, top, right, bottom.
    fn pixels(&self, bounds: [f32; 4], ink: Ink) -> [u32; 4] {
        let pad = if ink.glow > 0.0 { ink.reach } else { 0.0 } + 1.5;
        let clip = |v: f32, hi: u32| (v.floor().max(0.0) as u32).min(hi);
        [
            clip(bounds[0] - pad, self.width),
            clip(bounds[1] - pad, self.height),
            clip(bounds[2] + pad + 1.0, self.width),
            clip(bounds[3] + pad + 1.0, self.height),
        ]
    }

    /// Walks the blocks of `bounds` that are painted: `paint` is given each one's pixels and
    /// says whether it lit any.
    fn blocks(
        &mut self,
        bounds: [f32; 4],
        ink: Ink,
        mut paint: impl FnMut(&mut Self, [u32; 4]) -> bool,
    ) {
        let [x0, y0, x1, y1] = self.pixels(bounds, ink);
        if ink.alpha <= 0.0 || x0 >= x1 || y0 >= y1 {
            return;
        }
        for by in y0 / BLOCK..=(y1 - 1) / BLOCK {
            for bx in x0 / BLOCK..=(x1 - 1) / BLOCK {
                let (tx, ty) = (bx * BLOCK / TILE, by * BLOCK / TILE);
                if !self.open(tx, ty) {
                    continue;
                }
                let block = [
                    (bx * BLOCK).max(x0),
                    (by * BLOCK).max(y0),
                    ((bx + 1) * BLOCK).min(x1),
                    ((by + 1) * BLOCK).min(y1),
                ];
                if paint(self, block) {
                    self.touched.set(tx, ty);
                }
            }
        }
    }

    /// Lights every pixel of `block` by its distance.
    #[inline]
    fn shade_block(
        &mut self,
        [x0, y0, x1, y1]: [u32; 4],
        ink: Ink,
        sdf: impl Fn(f32, f32) -> f32,
    ) {
        for y in y0..y1 {
            let row = (y * self.width) as usize;
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                self.shade_pixel(row + x as usize, sdf(x as f32 + 0.5, py), ink);
            }
        }
    }

    /// Lights every pixel of `block` fully.
    fn fill_block(&mut self, [x0, y0, x1, y1]: [u32; 4], ink: Ink) {
        let add = ink.color.map(|c| c * ink.alpha);
        for y in y0..y1 {
            let row = (y * self.width) as usize;
            for p in &mut self.light[row + x0 as usize..row + x1 as usize] {
                for (v, c) in p.iter_mut().zip(add) {
                    *v += c;
                }
            }
        }
    }

    /// Lights the shape whose distance `sdf` gives, inside the box `(x0, y0, x1, y1)` (its
    /// halo is let out past the box by the ink's reach). `sdf` need not be a true distance.
    pub fn shape(&mut self, bounds: [f32; 4], ink: Ink, sdf: impl Fn(f32, f32) -> f32) {
        self.blocks(bounds, ink, |c, block| {
            c.shade_block(block, ink, &sdf);
            true
        });
    }

    /// [`Canvas::shape`] for a true distance (one that never changes faster than the place
    /// does): blocks that are wholly dark or wholly lit are not worked out pixel by pixel.
    fn solid(&mut self, bounds: [f32; 4], ink: Ink, sdf: impl Fn(f32, f32) -> f32) {
        let out = outer(ink);
        self.blocks(bounds, ink, |c, block| {
            let (mx, my) = middle(block);
            let d = sdf(mx, my);
            if d - HALF_BLOCK > out {
                return false;
            }
            if d + HALF_BLOCK < -0.5 {
                c.fill_block(block, ink);
            } else {
                c.shade_block(block, ink, &sdf);
            }
            true
        });
    }

    /// A filled circle.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, ink: Ink) {
        self.solid([cx - r, cy - r, cx + r, cy + r], ink, |x, y| {
            circle(x, y, cx, cy, r)
        });
    }

    /// A circle's outline, `width` thick.
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, ink: Ink) {
        let e = r + width;
        self.solid([cx - e, cy - e, cx + e, cy + e], ink, |x, y| {
            circle(x, y, cx, cy, r).abs() - width / 2.0
        });
    }

    /// An arc `width` thick with round ends (see [`arc`]).
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, width: f32, from: f32, sweep: f32, ink: Ink) {
        if sweep <= 0.0 || ink.alpha <= 0.0 {
            return;
        }
        if sweep >= std::f32::consts::TAU {
            self.ring(cx, cy, r, width, ink);
            return;
        }
        let ends = [
            (cx + r * from.cos(), cy + r * from.sin()),
            (cx + r * (from + sweep).cos(), cy + r * (from + sweep).sin()),
        ];
        let mut bx0 = ends[0].0.min(ends[1].0);
        let mut by0 = ends[0].1.min(ends[1].1);
        let mut bx1 = ends[0].0.max(ends[1].0);
        let mut by1 = ends[0].1.max(ends[1].1);
        let cardinals = [
            (0.0_f32, cx + r, cy),
            (std::f32::consts::FRAC_PI_2, cx, cy + r),
            (std::f32::consts::PI, cx - r, cy),
            (3.0 * std::f32::consts::FRAC_PI_2, cx, cy - r),
        ];
        for (ang, px, py) in cardinals {
            if (ang - from).rem_euclid(std::f32::consts::TAU) <= sweep {
                bx0 = bx0.min(px);
                by0 = by0.min(py);
                bx1 = bx1.max(px);
                by1 = by1.max(py);
            }
        }
        let half = width * 0.5 + 1.0;
        self.solid(
            [bx0 - half, by0 - half, bx1 + half, by1 + half],
            ink,
            |x, y| arc_with_ends(x, y, cx, cy, r, from, sweep, ends) - width / 2.0,
        );
    }

    /// A line `width` thick with round ends.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, ink: Ink) {
        let e = width;
        let bounds = [
            a.0.min(b.0) - e,
            a.1.min(b.1) - e,
            a.0.max(b.0) + e,
            a.1.max(b.1) + e,
        ];
        self.solid(bounds, ink, |x, y| segment(x, y, a, b) - width / 2.0);
    }

    /// A filled rounded box (see [`rounded_box`]).
    pub fn rounded(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, ink: Ink) {
        self.solid([cx - hw, cy - hh, cx + hw, cy + hh], ink, |x, y| {
            rounded_box(x, y, cx, cy, hw, hh, r)
        });
    }

    /// A rounded box's outline, `width` thick, centred on its edge.
    #[allow(clippy::too_many_arguments)]
    pub fn rounded_outline(
        &mut self,
        cx: f32,
        cy: f32,
        hw: f32,
        hh: f32,
        r: f32,
        width: f32,
        ink: Ink,
    ) {
        let bounds = [
            cx - hw - width,
            cy - hh - width,
            cx + hw + width,
            cy + hh + width,
        ];
        self.solid(bounds, ink, |x, y| {
            rounded_box(x, y, cx, cy, hw, hh, r).abs() - width / 2.0
        });
    }

    /// A filled polygon.
    pub fn polygon(&mut self, points: &[(f32, f32)], ink: Ink) {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in points {
            b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
        }
        let edges: Vec<Edge> = (0..points.len())
            .map(|i| {
                let before = if i == 0 { points.len() - 1 } else { i - 1 };
                (points[i], points[before])
            })
            .collect();
        let out = outer(ink);
        let (mut near, mut across) = (Vec::new(), Vec::new());
        self.blocks(b, ink, |c, block| {
            let (mx, my) = middle(block);
            let d = polygon(mx, my, points);
            if d - HALF_BLOCK > out {
                return false;
            }
            if d + HALF_BLOCK < -0.5 {
                c.fill_block(block, ink);
                return true;
            }
            // Only the edges that can be nearest to a pixel of this block, and, when an edge
            // runs through it, those that decide which side of the shape a pixel is on.
            near.clear();
            near.extend(
                edges
                    .iter()
                    .filter(|(a, b)| segment(mx, my, *a, *b) <= d.abs() + 2.0 * HALF_BLOCK),
            );
            across.clear();
            if d.abs() <= HALF_BLOCK {
                let (top, bottom) = (block[1] as f32, block[3] as f32);
                across.extend(
                    edges
                        .iter()
                        .filter(|(a, b)| a.1.min(b.1) <= bottom && a.1.max(b.1) >= top),
                );
            }
            c.shade_block(block, ink, |x, y| {
                let mut sign = if d < 0.0 && across.is_empty() {
                    -1.0
                } else {
                    1.0
                };
                for (vi, vj) in &across {
                    let side = (vj.0 - vi.0) * (y - vi.1) > (vj.1 - vi.1) * (x - vi.0);
                    let c = [y >= vi.1, y < vj.1, side];
                    if c == [true; 3] || c == [false; 3] {
                        sign = -sign;
                    }
                }
                let away = near
                    .iter()
                    .map(|(a, b)| segment(x, y, *a, *b))
                    .fold(f32::MAX, f32::min);
                sign * away
            });
            true
        });
    }

    /// Fills a rounded rectangle with a bilinearly sampled RGB image scaled by `gain` (`0..=1`),
    /// preserving the panel's peak squeeze so bright album art cannot glare on the wall.
    pub fn blit_rounded_rgb(
        &mut self,
        (cx, cy): (f32, f32),
        (hw, hh): (f32, f32),
        r: f32,
        (img_w, img_h): (u32, u32),
        rgba: &[u8],
        gain: f32,
    ) {
        if img_w == 0
            || img_h == 0
            || rgba.len() < (img_w as usize * img_h as usize * 4)
            || gain <= 0.0
        {
            return;
        }
        let clip = |v: f32, hi: u32| (v.floor().max(0.0) as u32).min(hi);
        let (x0, x1) = (
            clip(cx - hw - 1.0, self.width),
            clip(cx + hw + 2.0, self.width),
        );
        let (y0, y1) = (
            clip(cy - hh - 1.0, self.height),
            clip(cy + hh + 2.0, self.height),
        );
        self.touched.mark([x0, y0, x1, y1]);
        let left = cx - hw;
        let top = cy - hh;
        let span_w = (2.0 * hw).max(1.0);
        let span_h = (2.0 * hh).max(1.0);
        let px_at = |ix: u32, iy: u32| -> [f32; 3] {
            let idx = (iy as usize * img_w as usize + ix as usize) * 4;
            [
                f32::from(rgba[idx]) / 255.0,
                f32::from(rgba[idx + 1]) / 255.0,
                f32::from(rgba[idx + 2]) / 255.0,
            ]
        };
        for y in y0..y1 {
            let row = (y * self.width) as usize;
            let py = y as f32 + 0.5;
            let v = ((py - top) / span_h).clamp(0.0, 1.0);
            let fy = v * (img_h - 1) as f32;
            let iy0 = fy.floor() as u32;
            let iy1 = (iy0 + 1).min(img_h - 1);
            let wy = fy - iy0 as f32;
            for x in x0..x1 {
                if !self.open(x / TILE, y / TILE) {
                    continue;
                }
                let px = x as f32 + 0.5;
                let k = (0.5 - rounded_box(px, py, cx, cy, hw, hh, r)).clamp(0.0, 1.0);
                if k <= 0.0 {
                    continue;
                }
                let u = ((px - left) / span_w).clamp(0.0, 1.0);
                let fx = u * (img_w - 1) as f32;
                let ix0 = fx.floor() as u32;
                let ix1 = (ix0 + 1).min(img_w - 1);
                let wx = fx - ix0 as f32;
                let c00 = px_at(ix0, iy0);
                let c10 = px_at(ix1, iy0);
                let c01 = px_at(ix0, iy1);
                let c11 = px_at(ix1, iy1);
                let p = &mut self.light[row + x as usize];
                for c in 0..3 {
                    let top_c = c00[c] * (1.0 - wx) + c10[c] * wx;
                    let bot_c = c01[c] * (1.0 - wx) + c11[c] * wx;
                    p[c] += (top_c * (1.0 - wy) + bot_c * wy) * gain * k;
                }
            }
        }
    }

    /// Puts out every light in the box from `(x0, y0)` to `(x1, y1)`, in pixels (a cut through
    /// what is drawn, such as the hinge of a split-flap tile).
    pub fn clear_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let clip = |v: f32, hi: u32| (v.round().max(0.0) as u32).min(hi);
        let (x0, x1) = (clip(x0, self.width), clip(x1, self.width));
        let (y0, y1) = (clip(y0, self.height), clip(y1, self.height));
        for y in y0..y1 {
            let row = (y * self.width) as usize;
            self.light[row + x0 as usize..row + x1 as usize].fill([0.0; 3]);
        }
    }

    /// Adds `gain` times the light of row `from_y` of `src` into this canvas's row `y`, its
    /// first pixel at column `x`. What falls outside either canvas is skipped.
    pub fn add_row_from(&mut self, src: &Canvas, x: u32, y: u32, from_y: u32, gain: f32) {
        if x >= self.width || y >= self.height || from_y >= src.height {
            return;
        }
        let n = src.width.min(self.width - x);
        let (to, from) = (
            (y * self.width + x) as usize,
            (from_y * src.width) as usize,
        );
        let n_px = n as usize;
        for (p, s) in self.light[to..to + n_px]
            .iter_mut()
            .zip(&src.light[from..from + n_px])
        {
            for (v, c) in p.iter_mut().zip(s) {
                *v += c * gain;
            }
        }
        self.touched.mark([x, y, x + n, y + 1]);
    }

    /// Writes the finished picture into `rgba` (resized/cleared to `width * height * 4`).
    pub fn write_frame_into(&self, peak: f32, rgba: &mut Vec<u8>) {
        let bytes = self.light.len() * 4;
        if rgba.capacity() < bytes {
            *rgba = vec![0; bytes];
        } else {
            rgba.clear();
            rgba.resize(bytes, 0);
        }
        self.write_tiles_into(peak, &self.touched, (0, 0), rgba);
    }

    /// Writes the finished picture of `tiles` alone into `rgba` (`width * height * 4` bytes of
    /// a picture as large as this), moved by `shift` pixels right and down; what is moved off
    /// the picture is left out.
    pub fn write_tiles_into(
        &self,
        peak: f32,
        tiles: &Tiles,
        shift: (i32, i32),
        rgba: &mut [u8],
    ) {
        let peak = peak.clamp(0.0, 1.0);
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let (dx, dy) = (i64::from(shift.0), i64::from(shift.1));
        for (tx, ty) in tiles.marked() {
            let (left, top) = (i64::from(tx * TILE), i64::from(ty * TILE));
            let x0 = left.max(-dx);
            let x1 = (left + i64::from(TILE)).min(w).min(w - dx);
            if x0 >= x1 {
                continue;
            }
            for y in top.max(-dy)..(top + i64::from(TILE)).min(h).min(h - dy) {
                let from = (y * w) as usize;
                let to = ((y + dy) * w + dx) as usize * 4;
                let light = &self.light[from + x0 as usize..from + x1 as usize];
                let out = &mut rgba[to + x0 as usize * 4..to + x1 as usize * 4];
                for (p, out) in light.iter().zip(out.chunks_exact_mut(4)) {
                    out.copy_from_slice(&finished(*p, peak));
                }
            }
        }
    }

    /// The finished picture: the light softly squeezed under `peak` (0 to 1), clear where
    /// there is none. Straight alpha: the colour is the light's hue, the alpha how much there
    /// is, so it adds over whatever is beneath it.
    #[must_use]
    pub fn into_frame(self, peak: f32) -> Frame {
        let mut rgba = Vec::new();
        self.write_frame_into(peak, &mut rgba);
        Frame {
            width: self.width,
            height: self.height,
            rgba,
        }
    }
}

/// The pixel light `p` ends up as under `peak`. The brightest channel says how much light there
/// is and only that is squeezed: the colour keeps its proportions however bright it gets, so
/// amber stays amber and does not turn to lemon.
#[inline]
fn finished(p: Rgb, peak: f32) -> [u8; 4] {
    let most = p[0].max(p[1]).max(p[2]);
    let a = squeeze(most) * peak;
    if a < 0.5 / 255.0 {
        return [0; 4];
    }
    let k = 255.0 / most;
    let byte = |v: f32| (v + 0.5) as u8;
    [
        byte(p[0] * k),
        byte(p[1] * k),
        byte(p[2] * k),
        byte(a * 255.0),
    ]
}

/// Light above three quarters is rolled off towards 1 rather than clipped, so overlapping
/// light stays smooth and nothing ever passes 1.
fn squeeze(v: f32) -> f32 {
    const KNEE: f32 = 0.75;
    let v = v.max(0.0);
    if v <= KNEE {
        v
    } else {
        KNEE + (1.0 - KNEE) * (1.0 - (-(v - KNEE) / (1.0 - KNEE)).exp())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn distances_are_signed_and_arcs_end_round() {
        assert!(circle(0.0, 0.0, 0.0, 0.0, 2.0) < 0.0);
        assert!((rounded_box(3.0, 0.0, 0.0, 0.0, 2.0, 1.0, 0.5) - 1.0).abs() < 1e-5);
        assert!((segment(1.0, 1.0, (0.0, 0.0), (2.0, 0.0)) - 1.0).abs() < 1e-5);
        let up = -std::f32::consts::FRAC_PI_2;
        // A quarter arc from the top clockwise: on it at the top, off it at the left.
        assert!(arc(0.0, -5.0, 0.0, 0.0, 5.0, up, 1.57) < 1e-4);
        assert!(arc(-5.0, 0.0, 0.0, 0.0, 5.0, up, 1.57) > 4.0);
        let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        assert!((polygon(2.0, 2.0, &square) + 2.0).abs() < 1e-5);
        assert!((polygon(6.0, 2.0, &square) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn light_is_capped_and_the_dark_is_clear() {
        let mut c = Canvas::new(32, 32);
        for _ in 0..5 {
            c.disc(
                16.0,
                16.0,
                6.0,
                Ink::new([1.0, 0.5, 0.2], 1.0).glow(0.6, 6.0),
            );
        }
        let f = c.into_frame(0.6);
        let lit = |x: u32, y: u32| f.rgba[((y * 32 + x) * 4 + 3) as usize];
        assert!(lit(16, 16) <= (0.6_f32 * 255.0).ceil() as u8);
        assert!(lit(16, 16) > 140);
        assert!(lit(24, 16) > 0, "the halo");
        assert_eq!(lit(0, 0), 0, "gone past the halo");
    }

    #[test]
    fn a_bright_colour_keeps_its_hue() {
        let mut c = Canvas::new(16, 16);
        for _ in 0..4 {
            c.disc(8.0, 8.0, 6.0, Ink::new([1.0, 0.5, 0.1], 1.0));
        }
        let f = c.into_frame(1.0);
        let p = &f.rgba[(8 * 16 + 8) * 4..][..4];
        assert_eq!(&p[..3], &[255, 128, 26], "four times over is still that amber");
        assert!(p[3] > 250);
    }

    /// Lights every pixel by `sdf`, the slow way.
    fn slowly(ink: Ink, sdf: impl Fn(f32, f32) -> f32) -> Frame {
        let mut c = Canvas::new(150, 130);
        c.shape([-9.0, -9.0, 160.0, 140.0], ink, sdf);
        c.into_frame(1.0)
    }

    #[test]
    fn passing_over_dark_and_lit_blocks_changes_no_pixel() {
        let star: Vec<(f32, f32)> = (0..10)
            .map(|i| {
                let a = i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 58.0 } else { 24.0 };
                (75.0 + r * a.sin(), 65.0 - r * a.cos())
            })
            .collect();
        for ink in [
            Ink::new([1.0, 0.5, 0.2], 0.6),
            Ink::new([0.3, 0.5, 1.0], 0.6).glow(0.5, 14.0),
        ] {
            let quick = |draw: &dyn Fn(&mut Canvas)| {
                let mut c = Canvas::new(150, 130);
                draw(&mut c);
                c.into_frame(1.0)
            };
            assert_eq!(
                quick(&|c| c.disc(75.0, 65.0, 50.0, ink)),
                slowly(ink, |x, y| circle(x, y, 75.0, 65.0, 50.0))
            );
            assert_eq!(
                quick(&|c| c.rounded_outline(75.0, 65.0, 60.0, 40.0, 12.0, 3.0, ink)),
                slowly(ink, |x, y| {
                    rounded_box(x, y, 75.0, 65.0, 60.0, 40.0, 12.0).abs() - 1.5
                })
            );
            assert_eq!(
                quick(&|c| c.arc(75.0, 65.0, 45.0, 6.0, 0.4, 4.5, ink)),
                slowly(ink, |x, y| arc(x, y, 75.0, 65.0, 45.0, 0.4, 4.5) - 3.0)
            );
            // The two ways round a polygon may round the last bit of a distance apart.
            let (a, b) = (
                quick(&|c| c.polygon(&star, ink)),
                slowly(ink, |x, y| polygon(x, y, &star)),
            );
            assert!(a.rgba.iter().zip(&b.rgba).all(|(a, b)| a.abs_diff(*b) <= 1));
        }
    }

    #[test]
    fn a_canvas_kept_to_some_tiles_paints_only_there_and_can_be_moved() {
        let mut c = Canvas::new(96, 64);
        let mut only = Tiles::new(96, 64);
        only.set(1, 0);
        c.keep_to(Some(only.clone()));
        c.disc(48.0, 32.0, 30.0, Ink::new([1.0; 3], 1.0));
        c.keep_to(None);
        let mut rgba = vec![0; 96 * 64 * 4];
        c.write_tiles_into(1.0, &only, (5, -3), &mut rgba);
        let lit = |x: usize, y: usize| rgba[(y * 96 + x) * 4 + 3] > 0;
        assert!(lit(48 + 5, 20 - 3));
        assert!(!lit(48, 45) && !lit(30, 20), "outside the tile");
        assert!(lit(63 + 5, 25) && !lit(64 + 5, 25), "moved with its edge");
        c.reset(96, 64);
        assert!(c.into_frame(1.0).rgba.iter().all(|v| *v == 0));
    }
}
