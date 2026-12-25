//! Light the room effects draw: premultiplied colour accumulated with a per-channel maximum, so
//! the overlapping pieces of one stroke join without seams or beads and glows never blow out,
//! then turned into the straight-alpha [`Rgba`] frames lumap composites.
//!
//! An effect draws a frame in three steps: `begin`, then any of `blend`, `radial`, `segment`
//! (the brighter wins) and `add`, `radial_add` (light on light adds up, white-hot where it
//! crosses), then `finish`, or [`Bloom::finish`] for the same frame with a soft glow round it.
//! Until that last step the frame is premultiplied: no channel is ever over the alpha. After it
//! the frame is straight, which is what the renderer (`surface.wgsl` and its oracle) expects.

#![allow(
    clippy::bind_instead_of_map,
    clippy::unnecessary_lazy_evaluations,
    clippy::option_filter_map,
    clippy::manual_is_variant_and,
    clippy::bool_to_int_with_if,
    clippy::unnecessary_map_or,
    clippy::filter_next,
    clippy::redundant_closure,
    clippy::map_identity,
    clippy::if_then_some_else_none
)]
#[path = "light_buf.rs"]
mod buf;

use crate::image::Rgba;
use lumap_core::geom::Vec2;

/// A premultiplied colour, each channel in `0..=1`.
pub(crate) type Light = [f32; 4];

/// Sizes `out` to `width` x `height`, reusing its buffer, and clears it to transparent black.
/// Also prepares the matching 16-bit premultiplied working buffer so faint glows keep smooth
/// colour levels until [`finish`] or [`Bloom::finish`] dithers them once into 8 bits.
pub(crate) fn begin(out: &mut Rgba, width: u32, height: u32) {
    out.width = width;
    out.height = height;
    out.data.clear();
    out.data.resize(width as usize * height as usize * 4, 0);
    buf::begin(out);
}

/// Turns the premultiplied accumulation in `out` (and its 16-bit working buffer when active)
/// into dithered straight alpha.
pub(crate) fn finish(out: &mut Rgba) {
    let w = out.width;
    buf::with_active_mut(out, |data, hi| {
        if let Some(hi) = hi {
            straighten_hi(data, hi, w);
        } else {
            straighten(data, w);
        }
    });
    buf::end(out);
}

/// Turns a run of premultiplied pixels into dithered straight ones, dark stretches at a glance.
#[inline]
fn straighten(pixels: &mut [u8], width: u32) {
    let w = width as usize;
    if w == 0 {
        return;
    }
    for (y, line) in pixels.chunks_exact_mut(w * 4).enumerate() {
        for (c, four) in line.chunks_mut(CELL * 4).enumerate() {
            if !dark(four) {
                let x0 = c * CELL;
                for (dx, px) in four.chunks_exact_mut(4).enumerate() {
                    straight_at(px, (x0 + dx) as u32, y as u32);
                }
            }
        }
    }
}

/// Turns the 16-bit working buffer (merged with any direct writes to `pixels`) into straight
/// 8-bit pixels with deterministic screen-space dithering.
#[inline]
fn straighten_hi(pixels: &mut [u8], hi: &[[u16; 4]], width: u32) {
    let w = width as usize;
    if w == 0 {
        return;
    }
    for (y, (line, hi_row)) in pixels
        .chunks_exact_mut(w * 4)
        .zip(hi.chunks_exact(w))
        .enumerate()
    {
        for (c, (four, hi_four)) in line
            .chunks_mut(CELL * 4)
            .zip(hi_row.chunks(CELL))
            .enumerate()
        {
            if dark(four) && hi_four.iter().all(|p| *p == [0; 4]) {
                continue;
            }
            let x0 = c * CELL;
            for (dx, (px, &p16)) in four.chunks_exact_mut(4).zip(hi_four).enumerate() {
                let pm = buf::merge_pixel(px, p16);
                buf::write_straight_dithered(px, pm, (x0 + dx) as u32, y as u32);
            }
        }
    }
}

/// Turns one premultiplied pixel into a straight one with ordered dithering.
#[inline]
fn straight_at(px: &mut [u8], x: u32, y: u32) {
    let a = px[3];
    if a == 0 {
        px[..3].fill(0);
    } else if a < 255 {
        let pm: Light = [
            f32::from(px[0]) / 255.0,
            f32::from(px[1]) / 255.0,
            f32::from(px[2]) / 255.0,
            f32::from(a) / 255.0,
        ];
        buf::write_straight_dithered(px, pm, x, y);
    }
}

/// Whether nothing at all is in these bytes: four pixels are looked at as one number.
#[inline]
fn dark(bytes: &[u8]) -> bool {
    <[u8; CELL * 4]>::try_from(bytes).map_or_else(
        |_| bytes.iter().all(|v| *v == 0),
        |four| u128::from_ne_bytes(four) == 0,
    )
}

/// Max-blends premultiplied `light` into the pixel at `(x, y)`; outside the frame is ignored.
#[inline]
pub(crate) fn blend(out: &mut Rgba, x: i64, y: i64, light: Light) {
    if !(0..i64::from(out.width)).contains(&x) || !(0..i64::from(out.height)).contains(&y) {
        return;
    }
    let idx = y as usize * out.width as usize + x as usize;
    if buf::blend_at(out, idx, light) {
        return;
    }
    let i = idx * 4;
    if let Some(px) = out.data.get_mut(i..i + 4) {
        brighter(px, light);
    }
}

/// Keeps the brighter of the pixel `px` and premultiplied `light`, channel by channel.
#[inline]
pub(crate) fn brighter(px: &mut [u8], light: Light) {
    for (dst, src) in px.iter_mut().zip(light) {
        let v = (src.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        if v > *dst {
            *dst = v;
        }
    }
}

/// How much of the light that would go over full brightness spills into the other channels.
const SPILL: f32 = 0.6;

/// Adds premultiplied `light` to the pixel at `(x, y)`; outside the frame is ignored. Use it in
/// place of [`blend`] where lights cross: what goes over full brightness spills into the other
/// channels, so a crossing burns toward white and never out of range.
#[inline]
pub(crate) fn add(out: &mut Rgba, x: i64, y: i64, light: Light) {
    if !(0..i64::from(out.width)).contains(&x) || !(0..i64::from(out.height)).contains(&y) {
        return;
    }
    let idx = y as usize * out.width as usize + x as usize;
    if buf::add_at(out, idx, light, SPILL) {
        return;
    }
    let i = idx * 4;
    let Some(px) = out.data.get_mut(i..i + 4) else {
        return;
    };
    // Not-a-number is no light.
    let kept = |v: f32| if v > 0.0 { v.min(1.0) } else { 0.0 };
    let sum: Light = std::array::from_fn(|c| f32::from(px[c]) / 255.0 + kept(light[c]));
    let over = (sum[0].max(sum[1]).max(sum[2]) - 1.0).max(0.0) * SPILL;
    let spill = [over, over, over, 0.0];
    for ((dst, v), s) in px.iter_mut().zip(sum).zip(spill) {
        *dst = ((v + s).min(1.0) * 255.0 + 0.5) as u8;
    }
}

/// Premultiplied light of colour `rgb` at opacity `alpha`, pushed toward white by `white`.
#[inline]
pub(crate) fn tint(rgb: [f32; 3], alpha: f32, white: f32) -> Light {
    let a = alpha.clamp(0.0, 1.0);
    let w = white.clamp(0.0, 1.0);
    [
        (rgb[0] + (1.0 - rgb[0]) * w) * a,
        (rgb[1] + (1.0 - rgb[1]) * w) * a,
        (rgb[2] + (1.0 - rgb[2]) * w) * a,
        a,
    ]
}

/// Splits a straight RGBA tint (`0..=1`) into its colour and opacity, clamped; NaN reads as 0.
pub(crate) fn split(color: [f32; 4]) -> ([f32; 3], f32) {
    let c = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
    ([c(color[0]), c(color[1]), c(color[2])], c(color[3]))
}

/// RGB (`0..=1`) of a hue in turns (wrapped), a saturation and a value.
pub(crate) fn hsv(h: f64, s: f32, v: f32) -> [f32; 3] {
    let h6 = if h.is_finite() {
        h.rem_euclid(1.0) * 6.0
    } else {
        0.0
    };
    let i = h6.floor();
    let f = (h6 - i) as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as u8 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// Anti-aliased coverage of a pixel whose centre is `d` from the centre of a disc of radius `r`.
#[inline]
pub(crate) fn disc(d: f64, r: f64) -> f32 {
    ((r - d + 0.5).clamp(0.0, 1.0) * (2.0 * r).min(1.0)) as f32
}

/// A soft Gaussian falloff: 1 at the centre, about 0.37 at `sigma`.
#[inline]
pub(crate) fn glow(d: f64, sigma: f64) -> f32 {
    let k = d / sigma.max(1e-6);
    (-k * k).exp() as f32
}

/// Smooth step from 0 at `e0` to 1 at `e1` (either order).
#[inline]
pub(crate) fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let span = e1 - e0;
    if span.abs() < 1e-12 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The pixels whose centres lie in `[min_x, max_x] x [min_y, max_y]`, clipped to the frame.
fn clip(out: &Rgba, min: Vec2, max: Vec2) -> Option<(i64, i64, i64, i64)> {
    let x0 = ((min.x - 0.5).ceil() as i64).max(0);
    let x1 = ((max.x - 0.5).floor() as i64).min(i64::from(out.width) - 1);
    let y0 = ((min.y - 0.5).ceil() as i64).max(0);
    let y1 = ((max.y - 0.5).floor() as i64).min(i64::from(out.height) - 1);
    (x0 <= x1 && y0 <= y1).then_some((x0, x1, y0, y1))
}

/// Max-blends `shade(distance, offset)` into every pixel whose centre lies within `reach` of
/// `centre`, where `offset` is the pixel centre minus `centre`.
pub(crate) fn radial(
    out: &mut Rgba,
    centre: Vec2,
    reach: f64,
    shade: impl FnMut(f64, Vec2) -> Light,
) {
    radial_with(out, centre, reach, shade, blend);
}

/// [`radial`], adding its light to what is there (see [`add`]): for lights that overlap and
/// should burn brighter where they do.
pub(crate) fn radial_add(
    out: &mut Rgba,
    centre: Vec2,
    reach: f64,
    shade: impl FnMut(f64, Vec2) -> Light,
) {
    radial_with(out, centre, reach, shade, add);
}

/// Puts `shade(distance, offset)` into every pixel whose centre lies within `reach` of
/// `centre` with `put`.
#[inline]
fn radial_with(
    out: &mut Rgba,
    centre: Vec2,
    reach: f64,
    mut shade: impl FnMut(f64, Vec2) -> Light,
    put: impl Fn(&mut Rgba, i64, i64, Light),
) {
    if !centre.is_finite() || reach.is_nan() || reach <= 0.0 {
        return;
    }
    let span = Vec2::new(reach, reach);
    let Some((x0, x1, y0, y1)) = clip(out, centre - span, centre + span) else {
        return;
    };
    let r2 = reach * reach;
    for y in y0..=y1 {
        let dy = y as f64 + 0.5 - centre.y;
        for x in x0..=x1 {
            let dx = x as f64 + 0.5 - centre.x;
            let d2 = dx * dx + dy * dy;
            if d2 <= r2 {
                let light = shade(d2.sqrt(), Vec2::new(dx, dy));
                put(out, x, y, light);
            }
        }
    }
}

/// Max-blends `shade(distance, u)` into every pixel within `reach` of the segment `a`-`b`, where
/// `u` in `0..=1` is how far along the segment the nearest point lies. Pixels beyond `b` are left
/// to the next segment unless `end` is set, so a polyline drawn segment by segment shades each
/// pixel about once and its joins and caps come out round.
pub(crate) fn segment(
    out: &mut Rgba,
    a: Vec2,
    b: Vec2,
    reach: f64,
    end: bool,
    mut shade: impl FnMut(f64, f64) -> Light,
) {
    if !a.is_finite() || !b.is_finite() || reach.is_nan() || reach <= 0.0 {
        return;
    }
    let lo = Vec2::new(a.x.min(b.x) - reach, a.y.min(b.y) - reach);
    let hi = Vec2::new(a.x.max(b.x) + reach, a.y.max(b.y) + reach);
    let Some((x0, x1, y0, y1)) = clip(out, lo, hi) else {
        return;
    };
    let ab = b - a;
    let len2 = ab.dot(ab);
    let inv = if len2 > 1e-12 { 1.0 / len2 } else { 0.0 };
    let r2 = reach * reach;
    for y in y0..=y1 {
        let py = y as f64 + 0.5;
        for x in x0..=x1 {
            let p = Vec2::new(x as f64 + 0.5, py);
            let raw = (p - a).dot(ab) * inv;
            if raw >= 1.0 && !end {
                continue;
            }
            let u = raw.clamp(0.0, 1.0);
            let q = p - (a + ab * u);
            let d2 = q.dot(q);
            if d2 <= r2 {
                let light = shade(d2.sqrt(), u);
                blend(out, x, y, light);
            }
        }
    }
}

/// The side of a bloom cell, in pixels.
const CELL: usize = 4;
/// The weights of the near glow (about 3 px wide) and the far one (about 10 px) at amount 1.
const NEAR: f32 = 0.6;
const FAR: f32 = 0.25;
/// How much a faint cell is lifted before it is blurred: a line a pixel wide fills a quarter of
/// its cells, and would hardly glow at all without. A full cell is not lifted.
const LIFT: f32 = 5.0;
/// One side of each blur's kernel, in cells, from its middle out; each adds up to 1.
const NEAR_KERNEL: [f32; 2] = [0.5, 0.25];
const FAR_KERNEL: [f32; 7] = [0.1674, 0.1534, 0.1182, 0.0766, 0.0417, 0.0191, 0.0073];

/// The glow round an effect's light: a scratch an effect keeps from one frame to the next, so
/// a frame of the same size allocates nothing.
///
/// The frame is shrunk to a quarter, blurred twice (about 3 and 10 px wide) and laid *under*
/// the light, so what is lit keeps its colour, nothing goes out of range, and a pixel the glow
/// does not reach stays transparent black.
#[derive(Debug, Clone, Default)]
pub struct Bloom {
    cols: usize,
    rows: usize,
    near: Vec<Light>,
    far: Vec<Light>,
    spare: Vec<Light>,
    row: Vec<Light>,
    /// Which rows of cells have light in them.
    lit: Vec<bool>,
}

impl Bloom {
    /// Lays the glow of the light in `out` round it and turns the frame into straight alpha:
    /// call it in place of `light::finish`. `amount` 1 is a clear glow, 0 none, 2 the most. A glow
    /// spreads up to about 30 px, so what must stay dark (`apply_clutter_mask`) is masked after.
    pub fn finish(&mut self, out: &mut Rgba, amount: f32) {
        if self.spread(out, amount) {
            self.lay_under(out);
            buf::end(out);
        } else {
            finish(out);
        }
    }

    /// The bytes its buffers hold: unchanged from one frame to the next of the same size.
    #[must_use]
    pub fn capacity(&self) -> usize {
        let cells = self.near.capacity() + self.far.capacity() + self.spare.capacity();
        (cells + self.row.capacity()) * size_of::<Light>() + self.lit.capacity()
    }

    /// Works out the glow of the premultiplied frame `out` into `near`. False when there is
    /// none to lay.
    fn spread(&mut self, out: &Rgba, amount: f32) -> bool {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let n = out.width as usize * out.height as usize * 4;
        if amount <= 0.0 || n == 0 || out.data.len() != n || !self.shrink(out) {
            return false;
        }
        let (cols, lit) = (self.cols, &self.lit);
        across(&self.near, &mut self.spare, cols, lit, &FAR_KERNEL);
        down(&self.spare, &mut self.far, cols, lit, &FAR_KERNEL);
        across(&self.near, &mut self.spare, cols, lit, &NEAR_KERNEL);
        down(&self.spare, &mut self.near, cols, lit, &NEAR_KERNEL);
        let far = self.far.as_flattened();
        for (n, f) in self.near.as_flattened_mut().iter_mut().zip(far) {
            *n = (*n * NEAR + *f * FAR) * amount;
        }
        true
    }

    /// Fills `near` with the mean light of each cell of `out`, the faint ones lifted. False
    /// when nothing is lit.
    fn shrink(&mut self, out: &Rgba) -> bool {
        let w = out.width as usize;
        let stride = w * 4;
        self.cols = w.div_ceil(CELL);
        self.rows = (out.height as usize).div_ceil(CELL);
        let cells = self.cols * self.rows;
        for buffer in [&mut self.near, &mut self.far, &mut self.spare] {
            buffer.clear();
            buffer.resize(cells, [0.0; 4]);
        }
        self.row.clear();
        self.row.resize(self.cols, [0.0; 4]);
        self.lit.clear();
        self.lit.resize(self.rows, false);
        buf::with_active(out, |data, hi| {
            for (y, line) in data.chunks_exact(stride).enumerate() {
                let from = y / CELL * self.cols;
                let cells = &mut self.near[from..from + self.cols];
                let hi_row = hi.map(|h| &h[y * w..(y + 1) * w]);
                for (cx, (cell, pixels)) in cells.iter_mut().zip(line.chunks(CELL * 4)).enumerate()
                {
                    let hi_cell = hi_row.map(|r| &r[cx * CELL..(cx * CELL + CELL).min(w)]);
                    if dark(pixels) && hi_cell.is_none_or(|hc| hc.iter().all(|p| *p == [0; 4])) {
                        continue;
                    }
                    if let Some(hc) = hi_cell {
                        for (px, &p16) in pixels.chunks_exact(4).zip(hc) {
                            let pm = buf::merge_pixel(px, p16);
                            for (c, v) in cell.iter_mut().zip(pm) {
                                *c += v;
                            }
                        }
                    } else {
                        for px in pixels.chunks_exact(4) {
                            for (c, &v) in cell.iter_mut().zip(px) {
                                *c += f32::from(v) / 255.0;
                            }
                        }
                    }
                    self.lit[y / CELL] = true;
                }
            }
        });
        let full = (CELL * CELL) as f32;
        for cell in &mut self.near {
            let a = cell[3] / full;
            if a > 0.0 {
                let lift = LIFT / (1.0 + (LIFT - 1.0) * a) / full;
                for c in cell {
                    *c *= lift;
                }
            }
        }
        self.lit.contains(&true)
    }

    /// Lays the glow in `near`, blended between cells, under the light in `out` in floating
    /// point, and dithers once into straight 8-bit alpha.
    fn lay_under(&mut self, out: &mut Rgba) {
        /// The least glow that can contribute to a dithered 8-bit pixel.
        const SEEN: f32 = 1e-4;
        // How far each pixel of a cell is from one cell's middle to the next one's.
        const BEFORE: [f32; 2] = [0.625, 0.875];
        const AFTER: [f32; 2] = [0.125, 0.375];
        let last = self.cols - 1;
        let w = out.width as usize;
        let stride = w * 4;
        let near = &self.near;
        let cols = self.cols;
        let rows = self.rows;
        let row = &mut self.row;
        buf::with_active_mut(out, |data, hi| {
            for (y, line) in data.chunks_exact_mut(stride).enumerate() {
                let (y0, y1, ky) = between(y, rows);
                let (top, bottom) = (&near[y0 * cols..], &near[y1 * cols..]);
                let mut most = 0.0f32;
                for ((mixed, a), b) in row.iter_mut().zip(top).zip(bottom) {
                    *mixed = mix(a, b, ky);
                    most = most.max(mixed[3]);
                }
                let hi_row = hi.map(|h| &h[y * w..(y + 1) * w]);
                if most < SEEN {
                    if let Some(hr) = hi_row {
                        for (c, (four, hi_four)) in
                            line.chunks_mut(CELL * 4).zip(hr.chunks(CELL)).enumerate()
                        {
                            if dark(four) && hi_four.iter().all(|p| *p == [0; 4]) {
                                continue;
                            }
                            let x0 = c * CELL;
                            for (dx, (px, &p16)) in
                                four.chunks_exact_mut(4).zip(hi_four).enumerate()
                            {
                                let pm = buf::merge_pixel(px, p16);
                                buf::write_straight_dithered(px, pm, (x0 + dx) as u32, y as u32);
                            }
                        }
                    } else {
                        for (c, four) in line.chunks_mut(CELL * 4).enumerate() {
                            if !dark(four) {
                                let x0 = c * CELL;
                                for (dx, px) in four.chunks_exact_mut(4).enumerate() {
                                    straight_at(px, (x0 + dx) as u32, y as u32);
                                }
                            }
                        }
                    }
                    continue;
                }
                for (c, four) in line.chunks_mut(CELL * 4).enumerate() {
                    let here = &row[c];
                    let (left, right) = (&row[c.saturating_sub(1)], &row[last.min(c + 1)]);
                    let x0 = c * CELL;
                    let hi_cell = hi_row.map(|r| &r[x0..(x0 + CELL).min(w)]);
                    if left[3].max(here[3]).max(right[3]) < SEEN {
                        if let Some(hc) = hi_cell {
                            if dark(four) && hc.iter().all(|p| *p == [0; 4]) {
                                continue;
                            }
                            for (dx, (px, &p16)) in four.chunks_exact_mut(4).zip(hc).enumerate() {
                                let pm = buf::merge_pixel(px, p16);
                                buf::write_straight_dithered(px, pm, (x0 + dx) as u32, y as u32);
                            }
                        } else if !dark(four) {
                            for (dx, px) in four.chunks_exact_mut(4).enumerate() {
                                straight_at(px, (x0 + dx) as u32, y as u32);
                            }
                        }
                        continue;
                    }
                    let glows = [
                        mix(left, here, BEFORE[0]),
                        mix(left, here, BEFORE[1]),
                        mix(here, right, AFTER[0]),
                        mix(here, right, AFTER[1]),
                    ];
                    for (dx, (px, glow)) in four.chunks_exact_mut(4).zip(glows).enumerate() {
                        let mut pm = if let Some(hc) = hi_cell {
                            buf::merge_pixel(px, hc[dx])
                        } else {
                            [
                                f32::from(px[0]) / 255.0,
                                f32::from(px[1]) / 255.0,
                                f32::from(px[2]) / 255.0,
                                f32::from(px[3]) / 255.0,
                            ]
                        };
                        if glow[3] >= SEEN && pm[3] < 1.0 {
                            let room = 1.0 - pm[3];
                            for (dst, g) in pm.iter_mut().zip(glow) {
                                *dst = (*dst + g.min(1.0) * room).min(1.0);
                            }
                        }
                        buf::write_straight_dithered(px, pm, (x0 + dx) as u32, y as u32);
                    }
                }
            }
        });
    }
}

/// `a` to `b` by `k`, each channel.
#[inline]
fn mix(a: &Light, b: &Light, k: f32) -> Light {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * k)
}

/// The two of `n` cells pixel `i`'s centre lies between, and how far it is toward the second.
#[inline]
fn between(i: usize, n: usize) -> (usize, usize, f32) {
    let along = (2 * i + 1) as f32 / (2 * CELL) as f32 - 0.5;
    let first = along.max(0.0) as usize;
    let k = (along - first as f32).max(0.0);
    (first.min(n - 1), (first + 1).min(n - 1), k)
}

/// Adds `weight` of each of `from` to `to`, one for one as far as both go.
#[inline]
fn add_scaled(to: &mut [Light], from: &[Light], weight: f32) {
    let (to, from) = (to.as_flattened_mut(), from.as_flattened());
    for (t, f) in to.iter_mut().zip(from) {
        *t += f * weight;
    }
}

/// Blurs `from` along its rows of `cols` cells into `to`, dark beyond the ends. Only the rows
/// that are `lit` are read.
fn across(from: &[Light], to: &mut [Light], cols: usize, lit: &[bool], kernel: &[f32]) {
    let rows = from.chunks_exact(cols).zip(to.chunks_exact_mut(cols));
    for ((source, dest), _) in rows.zip(lit).filter(|(_, lit)| **lit) {
        dest.fill([0.0; 4]);
        add_scaled(dest, source, kernel[0]);
        for (k, weight) in kernel.iter().enumerate().take(cols).skip(1) {
            add_scaled(dest, &source[k..], *weight);
            add_scaled(&mut dest[k..], source, *weight);
        }
    }
}

/// Blurs the `lit` rows of `from` down its columns into `to`, dark beyond the ends.
fn down(from: &[Light], to: &mut [Light], cols: usize, lit: &[bool], kernel: &[f32]) {
    for (y, dest) in to.chunks_exact_mut(cols).enumerate() {
        dest.fill([0.0; 4]);
        for (k, weight) in kernel.iter().enumerate() {
            let above = y.checked_sub(k);
            let below = (k > 0).then_some(y + k);
            for i in above.into_iter().chain(below) {
                if lit.get(i) == Some(&true) {
                    add_scaled(dest, &from[i * cols..(i + 1) * cols], *weight);
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    /// Whether every pixel of a premultiplied frame has no channel over its alpha.
    fn premultiplied(out: &Rgba) -> bool {
        out.data
            .chunks_exact(4)
            .all(|p| p[..3].iter().all(|c| *c <= p[3]))
    }

    #[test]
    fn crossing_lights_add_up_toward_white_and_stay_in_range() {
        let mut out = Rgba::default();
        begin(&mut out, 2, 1);
        let red = tint([1.0, 0.0, 0.0], 0.4, 0.0);
        add(&mut out, 0, 0, red);
        assert_eq!(out.get(0, 0), [102, 0, 0, 102]);
        add(&mut out, 0, 0, red);
        assert_eq!(out.get(0, 0), [204, 0, 0, 204], "still red under full");
        let mut last = 0;
        for _ in 0..6 {
            add(&mut out, 0, 0, red);
            let px = out.get(0, 0);
            assert!(px[1] > last || px[1] == 255, "hotter: {px:?}");
            assert_eq!((px[0], px[3], px[1]), (255, 255, px[2]));
            last = px[1];
        }
        assert_eq!(out.get(0, 0), [255; 4], "white-hot");
        add(&mut out, 1, 0, [f32::INFINITY, -3.0, 0.2, 1.0]);
        assert!(premultiplied(&out));
        add(&mut out, 5, -1, [1.0; 4]);
        // Two discs that overlap are brighter where they do.
        begin(&mut out, 20, 10);
        for x in [7.0, 13.0] {
            radial_add(&mut out, Vec2::new(x, 5.0), 5.0, |_, _| {
                tint([0.0, 1.0, 0.0], 0.3, 0.0)
            });
        }
        assert!(out.get(10, 5)[1] > out.get(4, 5)[1] + 60);
    }

    #[test]
    fn bloom_leaves_black_black_and_reaches_only_so_far() {
        let mut bloom = Bloom::default();
        let mut out = Rgba::default();
        begin(&mut out, 160, 96);
        bloom.finish(&mut out, 1.0);
        assert!(out.data.iter().all(|v| *v == 0), "nothing lit, no glow");
        begin(&mut out, 160, 96);
        radial(&mut out, Vec2::new(20.0, 20.0), 3.0, |d, _| {
            tint([1.0, 0.5, 0.0], disc(d, 2.0), 0.0)
        });
        bloom.finish(&mut out, 2.0);
        assert!(out.get(26, 20)[3] > 0, "it glows");
        for y in 0..96 {
            for x in 0..160 {
                let px = out.get(x, y);
                assert!(px[3] > 0 || px == [0; 4], "clear is true black at {x}, {y}");
                if x > 60 || y > 60 {
                    assert_eq!(px, [0; 4], "out of the glow's reach at {x}, {y}");
                }
            }
        }
        // Asked for none, or for nonsense, it is `finish` alone.
        for amount in [0.0, f32::NAN, -1.0] {
            begin(&mut out, 16, 16);
            blend(&mut out, 8, 8, tint([1.0, 0.0, 0.0], 0.5, 0.0));
            bloom.finish(&mut out, amount);
            let px = out.get(8, 8);
            assert_eq!(&px[..3], &[255, 0, 0]);
            assert!((127..=128).contains(&px[3]), "{px:?}");
            assert_eq!(out.get(9, 8), [0; 4]);
        }
        bloom.finish(&mut Rgba::default(), 1.0);
    }

    #[test]
    fn bloom_spreads_evenly_fades_with_distance_and_keeps_the_colour() {
        let mut bloom = Bloom::default();
        let mut out = Rgba::default();
        begin(&mut out, 96, 96);
        radial(&mut out, Vec2::new(48.0, 48.0), 5.0, |d, _| {
            tint([1.0, 0.5, 0.0], disc(d, 4.0), 0.0)
        });
        let core = out.get(48, 48);
        bloom.finish(&mut out, 1.0);
        let after = out.get(48, 48);
        // Dithering may shift a half-step (127.5) by at most 1 LSB.
        for c in 0..4 {
            assert!(
                after[c].abs_diff(core[c]) <= 1,
                "a full light is left as it was: {after:?} vs {core:?}"
            );
        }
        for y in 0..96 {
            for x in 0..96 {
                let a = out.get(x, y)[3];
                for other in [out.get(95 - x, y), out.get(x, 95 - y), out.get(y, x)] {
                    assert!(a.abs_diff(other[3]) <= 1, "{a} and {other:?} at {x}, {y}");
                }
            }
        }
        let across: Vec<u8> = (54..80).map(|x| out.get(x, 48)[3]).collect();
        // Dithering can shift an adjacent pair by 1 LSB; the overall falloff stays monotonic.
        assert!(across.windows(2).all(|p| p[1] <= p[0] + 1), "{across:?}");
        assert!(across[0] > 20 && across[10] > 0, "{across:?}");
        let glow = out.get(56, 48);
        assert_eq!((glow[0], glow[2]), (255, 0), "{glow:?}");
        // One step of the premultiplied frame is more of a colour the fainter the pixel is.
        let off = u32::from(glow[1].abs_diff(128)) * u32::from(glow[3]);
        assert!(off <= 2 * 255, "orange still: {glow:?}");
    }

    #[test]
    fn bloom_allocates_once_for_a_size_and_takes_odd_sizes() {
        let mut bloom = Bloom::default();
        let mut out = Rgba::default();
        let mut frame = |w: u32, h: u32| {
            begin(&mut out, w, h);
            blend(&mut out, i64::from(w) - 1, i64::from(h) - 1, [1.0; 4]);
            bloom.finish(&mut out, 1.0);
            assert_eq!(out.get(w - 1, h - 1)[3], 255);
            bloom.capacity()
        };
        let first = frame(161, 91);
        assert!(first > 0);
        for _ in 0..5 {
            assert_eq!(frame(161, 91), first);
        }
        frame(1, 1);
        frame(3, 2);
    }

    #[test]
    fn light_max_blends_and_unpremultiplies() {
        let mut out = Rgba::new(1, 1);
        begin(&mut out, 4, 2);
        assert_eq!(out.data.len(), 32);
        blend(&mut out, 1, 1, tint([1.0, 0.0, 0.0], 0.5, 0.0));
        blend(&mut out, 1, 1, tint([1.0, 0.0, 0.0], 0.25, 0.0));
        blend(&mut out, -1, 9, [1.0; 4]);
        finish(&mut out);
        let px = out.get(1, 1);
        assert_eq!(&px[..3], &[255, 0, 0]);
        assert!((127..=128).contains(&px[3]), "{px:?}");
        assert_eq!(out.get(0, 0), [0, 0, 0, 0]);
        assert_eq!(split([2.0, f32::NAN, -1.0, 0.5]), ([1.0, 0.0, 0.0], 0.5));
        assert_eq!(hsv(0.0, 1.0, 1.0), [1.0, 0.0, 0.0]);
        assert_eq!(hsv(1.0 / 3.0, 1.0, 1.0)[1], 1.0);
        assert_eq!(smoothstep(1.0, 0.0, 0.0), 1.0);
        assert_eq!(smoothstep(0.0, 0.0, 1.0), 1.0);
        assert!(glow(0.0, 1.0) > glow(1.0, 1.0));
    }

    #[test]
    fn segments_cover_their_reach_and_leave_the_far_end_to_the_next() {
        let mut out = Rgba::new(20, 10);
        begin(&mut out, 20, 10);
        segment(
            &mut out,
            Vec2::new(2.0, 5.0),
            Vec2::new(10.0, 5.0),
            2.0,
            false,
            |_, _| [1.0; 4],
        );
        assert_eq!(out.get(5, 4)[3], 255);
        assert_eq!(out.get(5, 8)[3], 0);
        assert_eq!(out.get(11, 4)[3], 0);
        segment(
            &mut out,
            Vec2::new(2.0, 5.0),
            Vec2::new(10.0, 5.0),
            2.0,
            true,
            |_, _| [1.0; 4],
        );
        assert_eq!(out.get(11, 4)[3], 255);
        radial(&mut out, Vec2::new(17.0, 5.0), 1.0, |d, _| {
            [0.0, 0.0, 0.0, disc(d, 1.0)]
        });
        assert!(out.get(16, 4)[3] > 0);
        radial(&mut out, Vec2::new(f64::NAN, 0.0), 1.0, |_, _| [1.0; 4]);
    }

    #[test]
    fn faint_ramp_under_five_percent_dithers_smoothly_without_banding() {
        let (w, h) = (256u32, 8u32);
        let mut out = Rgba::default();
        begin(&mut out, w, h);
        for y in 0..h {
            for x in 0..w {
                let a = (x as f32 / (w - 1) as f32) * 0.05;
                blend(
                    &mut out,
                    i64::from(x),
                    i64::from(y),
                    tint([1.0, 0.6, 0.2], a, 0.0),
                );
            }
        }
        finish(&mut out);
        // True black pixel at x=0 is never lifted by dither.
        for y in 0..h {
            assert_eq!(out.get(0, y), [0, 0, 0, 0]);
        }
        // Distinct alpha levels across 0..5% >= undithered 8-bit count (13 levels: 0..=12).
        let mut levels: Vec<u8> = (0..w).map(|x| out.get(x, 0)[3]).collect();
        levels.sort_unstable();
        levels.dedup();
        assert!(levels.len() >= 13, "distinct levels: {levels:?}");
        // Shorter equal-pixel runs than an undithered 8-bit ramp (~20 px over 256 px for 0..5%).
        let mut max_run = 1usize;
        for y in 0..h {
            let mut run = 1usize;
            for x in 1..w {
                if out.get(x, y)[3] == out.get(x - 1, y)[3] {
                    run += 1;
                    max_run = max_run.max(run);
                } else {
                    run = 1;
                }
            }
        }
        assert!(max_run <= 14, "max equal-pixel run was {max_run}");
    }

    #[test]
    fn faint_glow_keeps_full_rgb_colour_levels_via_16bit_buffer() {
        let (w, h) = (256u32, 1u32);
        let mut out = Rgba::default();
        begin(&mut out, w, h);
        // At 4% alpha, 8-bit premultiplied red has only ~11 distinct levels after divide-out.
        for x in 0..w {
            let r = x as f32 / (w - 1) as f32;
            blend(&mut out, i64::from(x), 0, tint([r, 0.0, 0.0], 0.04, 0.0));
        }
        finish(&mut out);
        let mut reds: Vec<u8> = (0..w).map(|x| out.get(x, 0)[0]).collect();
        reds.sort_unstable();
        reds.dedup();
        assert!(reds.len() >= 200, "only {} distinct red levels", reds.len());
        // Zero green and blue channels stay strictly 0 (never lifted).
        for x in 0..w {
            let px = out.get(x, 0);
            assert_eq!(
                (px[1], px[2]),
                (0, 0),
                "zero channel lifted at x={x}: {px:?}"
            );
        }
    }

    #[test]
    fn static_dither_is_deterministic_and_does_not_shimmer() {
        let draw = || {
            let mut out = Rgba::default();
            let mut bloom = Bloom::default();
            begin(&mut out, 96, 64);
            radial(&mut out, Vec2::new(48.0, 32.0), 28.0, |d, _| {
                tint([0.9, 0.55, 0.2], 0.05 * glow(d, 10.0), 0.0)
            });
            bloom.finish(&mut out, 1.0);
            out
        };
        let frame_a = draw();
        let frame_b = draw();
        assert_eq!(frame_a, frame_b, "identical frames must not shimmer");
        // Corners outside the faint glow stay exact true black.
        assert_eq!(frame_a.get(0, 0), [0, 0, 0, 0]);
        assert_eq!(frame_a.get(95, 63), [0, 0, 0, 0]);
        // 640x360 16-bit buffer memory footprint is 1,843,200 bytes (~1.76 MiB).
        assert_eq!(640usize * 360 * size_of::<[u16; 4]>(), 1_843_200);
    }
}
