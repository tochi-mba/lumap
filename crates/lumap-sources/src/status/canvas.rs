//! A small light canvas for the device status panel: shapes given by their signed distance,
//! anti-aliased over one pixel, with a soft glow that fades to black. Light adds, as it does on
//! a wall, and the finished picture is squeezed under a brightness cap.

use crate::Frame;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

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

/// The distance from `(x, y)` to a circle's edge (negative inside).
#[must_use]
pub fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    (x - cx).hypot(y - cy) - r
}

/// The distance from `(x, y)` to a rounded box centred on `(cx, cy)`, `hw` by `hh` from its
/// centre to its sides, its corners rounded by `r` (negative inside).
#[must_use]
pub fn rounded_box(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let r = r.min(hw).min(hh).max(0.0);
    let qx = (x - cx).abs() - hw + r;
    let qy = (y - cy).abs() - hh + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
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
    (x - a.0 - dx * h).hypot(y - a.1 - dy * h)
}

/// The distance from `(x, y)` to an arc of radius `r` round `(cx, cy)` from angle `from`
/// (radians, clockwise from the right on screen) through `sweep`, with round ends.
#[must_use]
pub fn arc(x: f32, y: f32, cx: f32, cy: f32, r: f32, from: f32, sweep: f32) -> f32 {
    if sweep >= std::f32::consts::TAU {
        return (x - cx).hypot(y - cy).sub_abs(r);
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
        return (dx.hypot(dy) - r).abs();
    }
    let rel = (dy.atan2(dx) - from).rem_euclid(std::f32::consts::TAU);
    if rel <= sweep {
        return (dx.hypot(dy) - r).abs();
    }
    let (a, b) = (ends[0], ends[1]);
    (x - a.0).hypot(y - a.1).min((x - b.0).hypot(y - b.1))
}

trait SubAbs {
    fn sub_abs(self, r: f32) -> f32;
}

impl SubAbs for f32 {
    #[inline]
    fn sub_abs(self, r: f32) -> f32 {
        (self - r).abs()
    }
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

thread_local! {
    /// The glyph mask and the halo blur's buffers [`Canvas::text`] reuses, so writing a line
    /// does not allocate four buffers every time.
    static TEXT_SCRATCH: std::cell::RefCell<[Vec<f32>; 4]> = std::cell::RefCell::default();
}

/// Where light is gathered before it becomes a frame.
pub struct Canvas {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    light: Vec<Rgb>,
}

impl Canvas {
    /// A dark canvas.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        Self {
            width: w,
            height: h,
            light: vec![[0.0; 3]; (w * h) as usize],
        }
    }

    /// Clears and (if needed) resizes this canvas for reuse without reallocating `light`.
    pub fn reset(&mut self, width: u32, height: u32) {
        let (w, h) = (width.max(1), height.max(1));
        self.width = w;
        self.height = h;
        let needed = (w * h) as usize;
        self.light.fill([0.0; 3]);
        self.light.resize(needed, [0.0; 3]);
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

    /// Lights the shape whose distance `sdf` gives, inside the box `(x0, y0, x1, y1)` (its
    /// halo is let out past the box by the ink's reach).
    pub fn shape(&mut self, bounds: [f32; 4], ink: Ink, sdf: impl Fn(f32, f32) -> f32) {
        if ink.alpha <= 0.0 {
            return;
        }
        let pad = if ink.glow > 0.0 { ink.reach } else { 0.0 } + 1.5;
        let clip = |v: f32, hi: u32| (v.floor().max(0.0) as u32).min(hi);
        let (x0, x1) = (
            clip(bounds[0] - pad, self.width),
            clip(bounds[2] + pad + 1.0, self.width),
        );
        let (y0, y1) = (
            clip(bounds[1] - pad, self.height),
            clip(bounds[3] + pad + 1.0, self.height),
        );
        for y in y0..y1 {
            let row = (y * self.width) as usize;
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                let d = sdf(x as f32 + 0.5, py);
                self.shade_pixel(row + x as usize, d, ink);
            }
        }
    }

    /// A filled circle.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, ink: Ink) {
        self.shape([cx - r, cy - r, cx + r, cy + r], ink, |x, y| {
            circle(x, y, cx, cy, r)
        });
    }

    /// A circle's outline, `width` thick.
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, ink: Ink) {
        let e = r + width;
        self.shape([cx - e, cy - e, cx + e, cy + e], ink, |x, y| {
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
        self.shape(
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
        self.shape(bounds, ink, |x, y| segment(x, y, a, b) - width / 2.0);
    }

    /// A filled rounded box (see [`rounded_box`]).
    pub fn rounded(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, ink: Ink) {
        self.shape([cx - hw, cy - hh, cx + hw, cy + hh], ink, |x, y| {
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
        if ink.alpha <= 0.0 {
            return;
        }
        let rc = r.min(hw).min(hh).max(0.0);
        let pad = if ink.glow > 0.0 { ink.reach } else { 0.0 } + 1.5;
        let e = width;
        let clip = |v: f32, hi: u32| (v.floor().max(0.0) as u32).min(hi);
        let (x0, x1) = (
            clip(cx - hw - e - pad, self.width),
            clip(cx + hw + e + pad + 1.0, self.width),
        );
        let (y0, y1) = (
            clip(cy - hh - e - pad, self.height),
            clip(cy + hh + e + pad + 1.0, self.height),
        );
        let margin = width * 0.5 + pad;
        for y in y0..y1 {
            let row = (y * self.width) as usize;
            let py = y as f32 + 0.5;
            let dy = (py - cy).abs();
            let skip_hx = if dy < hh - margin {
                let qy = dy - (hh - rc);
                if qy <= 0.0 {
                    hw - margin
                } else {
                    let ri = (rc - margin).max(0.0);
                    (hw - rc) + (ri * ri - qy * qy).max(0.0).sqrt()
                }
            } else {
                0.0
            };
            let (s0, s1) = if skip_hx > 1.0 {
                (
                    clip(cx - skip_hx + 1.0, x1).max(x0),
                    clip(cx + skip_hx, x1).max(x0),
                )
            } else {
                (x1, x1)
            };
            if s0 < s1 {
                for x in x0..s0 {
                    let d = rounded_box(x as f32 + 0.5, py, cx, cy, hw, hh, rc).abs() - width / 2.0;
                    self.shade_pixel(row + x as usize, d, ink);
                }
                for x in s1..x1 {
                    let d = rounded_box(x as f32 + 0.5, py, cx, cy, hw, hh, rc).abs() - width / 2.0;
                    self.shade_pixel(row + x as usize, d, ink);
                }
            } else {
                for x in x0..x1 {
                    let d = rounded_box(x as f32 + 0.5, py, cx, cy, hw, hh, rc).abs() - width / 2.0;
                    self.shade_pixel(row + x as usize, d, ink);
                }
            }
        }
    }

    /// A filled polygon.
    pub fn polygon(&mut self, points: &[(f32, f32)], ink: Ink) {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in points {
            b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
        }
        self.shape(b, ink, |x, y| polygon(x, y, points));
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

    /// Writes `text` in `font` at `size` pixels, its capitals' middle at `y`, starting at, centred
    /// on or ending at `x` as `align` is 0, 0.5 or 1, with letters `track` ems further apart
    /// than usual. Returns how wide it was.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        font: &FontRef<'_>,
        text: &str,
        (x, y): (f32, f32),
        size: f32,
        align: f32,
        track: f32,
        ink: Ink,
    ) -> f32 {
        let scale = PxScale::from(size.max(1.0));
        let scaled = font.as_scaled(scale);
        let mut placed = Vec::new();
        let mut pen = 0.0;
        let mut prev = None;
        for c in text.chars() {
            let id = scaled.glyph_id(c);
            if let Some(p) = prev {
                pen += scaled.kern(p, id) + track * size;
            }
            placed.push((id, pen));
            pen += scaled.h_advance(id);
            prev = Some(id);
        }
        let left = x - pen * align;
        // Inter's capitals stand 0.727 of an em tall.
        let baseline = y + 0.727 * size / 2.0;
        let pad = if ink.glow > 0.0 {
            ink.reach.ceil()
        } else {
            0.0
        } + 2.0;
        let (mx, my) = ((left - pad).floor(), (baseline - size - pad).floor());
        let (mw, mh) = (
            (pen + 2.0 * pad).ceil() as usize + 2,
            (size * 1.4 + 2.0 * pad).ceil() as usize,
        );
        TEXT_SCRATCH.with(|cell| {
            let mut bufs = cell.borrow_mut();
            let [mask, scratch, pass1, pass2] = &mut *bufs;
            mask.clear();
            mask.resize(mw * mh, 0.0);
            for (id, at) in placed {
                let glyph = id.with_scale_and_position(scale, ab_glyph::point(left + at, baseline));
                if let Some(outline) = font.outline_glyph(glyph) {
                    let b = outline.px_bounds();
                    outline.draw(|gx, gy, cov| {
                        let px = (b.min.x - mx) as i64 + i64::from(gx);
                        let py = (b.min.y - my) as i64 + i64::from(gy);
                        if px >= 0 && py >= 0 && (px as usize) < mw && (py as usize) < mh {
                            let i = py as usize * mw + px as usize;
                            mask[i] = mask[i].max(cov.clamp(0.0, 1.0));
                        }
                    });
                }
            }
            let halo = if ink.glow > 0.0 && ink.reach >= 1.0 {
                let r = (ink.reach / 2.5).ceil().max(1.0) as usize;
                blur_into(mask, mw, mh, r, scratch, pass1);
                blur_into(pass1, mw, mh, r, scratch, pass2);
                Some(&*pass2)
            } else {
                None
            };
            for my_i in 0..mh {
                let cy = my as i64 + my_i as i64;
                if cy < 0 || cy >= i64::from(self.height) {
                    continue;
                }
                for mx_i in 0..mw {
                    let cx = mx as i64 + mx_i as i64;
                    if cx < 0 || cx >= i64::from(self.width) {
                        continue;
                    }
                    let i = my_i * mw + mx_i;
                    let mut k = mask[i];
                    if let Some(h) = halo {
                        k += (1.0 - k) * (h[i] * ink.glow * 1.6).min(1.0);
                    }
                    if k <= 0.0 {
                        continue;
                    }
                    let p = &mut self.light[(cy as u32 * self.width + cx as u32) as usize];
                    for (v, c) in p.iter_mut().zip(ink.color) {
                        *v += c * ink.alpha * k;
                    }
                }
            }
        });
        pen
    }

    /// How wide `text` would be (see [`Canvas::text`]).
    #[must_use]
    pub fn measure(font: &FontRef<'_>, text: &str, size: f32, track: f32) -> f32 {
        let scaled = font.as_scaled(PxScale::from(size.max(1.0)));
        let mut pen = 0.0;
        let mut prev = None;
        for c in text.chars() {
            let id = scaled.glyph_id(c);
            if let Some(p) = prev {
                pen += scaled.kern(p, id) + track * size;
            }
            pen += scaled.h_advance(id);
            prev = Some(id);
        }
        pen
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

    /// Adds `gain` times the light of row `from_y` of `src` (a canvas of the same size), from
    /// column `x0` up to `x1`, into this canvas's row `y`. Rows or columns outside either canvas
    /// are skipped.
    pub fn add_row_from(
        &mut self,
        src: &Canvas,
        (x0, x1): (u32, u32),
        y: u32,
        from_y: u32,
        gain: f32,
    ) {
        if src.width != self.width || y >= self.height || from_y >= src.height {
            return;
        }
        let (x0, x1) = (x0.min(self.width), x1.min(self.width));
        let (to, from) = ((y * self.width) as usize, (from_y * src.width) as usize);
        for x in x0 as usize..x1 as usize {
            let s = src.light[from + x];
            for (v, c) in self.light[to + x].iter_mut().zip(s) {
                *v += c * gain;
            }
        }
    }

    /// Writes the finished picture into `rgba` (resized/cleared to `width * height * 4`).
    pub fn write_frame_into(&self, peak: f32, rgba: &mut Vec<u8>) {
        let peak = peak.clamp(0.0, 1.0);
        rgba.fill(0);
        rgba.resize(self.light.len() * 4, 0);
        for (p, out) in self.light.iter().zip(rgba.chunks_exact_mut(4)) {
            let v = p.map(|c| squeeze(c) * peak);
            let a = v[0].max(v[1]).max(v[2]);
            if a < 0.5 / 255.0 {
                continue;
            }
            for c in 0..3 {
                out[c] = (v[c] / a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            out[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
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

/// Separable `O(w * h)` box blur of `r` pixels each way with row-major sliding-window passes.
fn blur_into(
    src: &[f32],
    w: usize,
    h: usize,
    r: usize,
    scratch: &mut Vec<f32>,
    out: &mut Vec<f32>,
) {
    let n = (2 * r + 1) as f64;
    let inv_n = 1.0 / n;
    scratch.resize(src.len(), 0.0);
    out.resize(src.len(), 0.0);
    for y in 0..h {
        let base = y * w;
        let row = &src[base..base + w];
        let dst = &mut scratch[base..base + w];
        let mut sum: f64 = row[..w.min(r + 1)].iter().map(|&v| f64::from(v)).sum();
        for x in 0..w {
            dst[x] = (sum * inv_n).max(0.0) as f32;
            if x + r + 1 < w {
                sum += f64::from(row[x + r + 1]);
            }
            if x >= r {
                sum -= f64::from(row[x - r]);
            }
        }
    }
    let mut col_sum = vec![0.0_f64; w];
    for yy in 0..h.min(r + 1) {
        let row = &scratch[yy * w..(yy + 1) * w];
        for x in 0..w {
            col_sum[x] += f64::from(row[x]);
        }
    }
    for y in 0..h {
        let dst = &mut out[y * w..(y + 1) * w];
        for x in 0..w {
            dst[x] = (col_sum[x] * inv_n).max(0.0) as f32;
        }
        if y + r + 1 < h {
            let add_row = &scratch[(y + r + 1) * w..(y + r + 2) * w];
            for x in 0..w {
                col_sum[x] += f64::from(add_row[x]);
            }
        }
        if y >= r {
            let sub_row = &scratch[(y - r) * w..(y - r + 1) * w];
            for x in 0..w {
                col_sum[x] -= f64::from(sub_row[x]);
            }
        }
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
}
