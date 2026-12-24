//! What *Christmas room* draws on: the frame's light as plain numbers, so that a wide glow has
//! no steps in it and one thing can stand in front of another, and a coarse grid of the light
//! that falls on the wall, which everything standing in it is lit by.

use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Red, green and blue light, 1 as bright as the projector goes.
pub(super) type Rgb = [f32; 3];

/// Steps of the table of `e` to the minus `v`, and the `v` it ends at.
const STEPS: usize = 1024;
const END: f32 = 12.0;
/// Light under this many steps of 255 is no light: the wall stays truly black.
const LEAST: f32 = 2.0;
/// How much of the light on the wall is drawn, and how much more a real edge catches of it.
const ON_WALL: f32 = 0.34;
const ON_EDGE: f32 = 0.7;

/// `v` from 0 to 1, smoothly, as `x` goes from `a` to `b`.
pub(super) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 to 1 that belongs to `(a, b)`: the same every time, with nothing kept.
pub(super) fn hash(a: u32, b: u32) -> f32 {
    let mut x = a
        .wrapping_mul(374_761_393)
        .wrapping_add(b.wrapping_mul(668_265_263));
    x = (x ^ (x >> 13)).wrapping_mul(1_274_126_177);
    ((x ^ (x >> 16)) & 0x00ff_ffff) as f32 / 16_777_216.0
}

/// `c` times `k`.
pub(super) fn scaled(c: Rgb, k: f32) -> Rgb {
    c.map(|v| v * k)
}

/// `a` times `b`, channel by channel.
pub(super) fn times(a: Rgb, b: Rgb) -> Rgb {
    std::array::from_fn(|i| a[i] * b[i])
}

/// `a` plus `b`.
pub(super) fn plus(a: Rgb, b: Rgb) -> Rgb {
    std::array::from_fn(|i| a[i] + b[i])
}

/// The frame's light and the light on the wall.
#[derive(Debug, Clone)]
pub(super) struct Canvas {
    pub(super) w: i32,
    pub(super) h: i32,
    /// The size everything is drawn at: 1 in a frame 360 pixels high.
    pub(super) u: f32,
    px: Vec<Rgb>,
    cell: f32,
    cols: usize,
    rows: usize,
    grid: Vec<Rgb>,
    /// How much of the light on the wall is drawn at each pixel.
    takes: Vec<f32>,
    fall: Vec<f32>,
    /// The fine grain of each pixel, in steps of 255.
    grain: Vec<f32>,
    /// One line of the grid at the height being drawn, and between which of its cells each
    /// pixel across lies.
    row: Vec<Rgb>,
    between: Vec<(usize, f32)>,
}

impl Canvas {
    /// A dark one for the room in `fields`.
    pub(super) fn new(fields: &RoomFields) -> Self {
        let (w, h) = (fields.width as i32, fields.height as i32);
        let n = fields.width as usize * fields.height as usize;
        let u = (fields.height as f32 / 360.0).max(0.1);
        let cell = 8.0 * u;
        let cols = (w as f32 / cell).ceil() as usize + 2;
        let rows = (h as f32 / cell).ceil() as usize + 2;
        let known = fields.edge_dt.data.len() == n;
        let takes = (0..n)
            .map(|i| {
                let near = if known {
                    (1.6 - fields.edge_dt.data[i]).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                ON_WALL + ON_EDGE * near
            })
            .collect();
        Self {
            w,
            h,
            u,
            px: vec![[0.0; 3]; n],
            cell,
            cols,
            rows,
            grid: vec![[0.0; 3]; cols * rows],
            takes,
            grain: (0..n as u32)
                .map(|i| (hash(i, 77) - 0.5) * 0.9 + 0.5)
                .collect(),
            row: vec![[0.0; 3]; cols],
            between: (0..w)
                .map(|x| {
                    let g = ((x as f32 + 0.5) / cell - 0.5).max(0.0);
                    let i = (g as usize).min(cols - 2);
                    (i, (g - i as f32).min(1.0))
                })
                .collect(),
            fall: (0..=STEPS)
                .map(|i| (-(i as f32) / STEPS as f32 * END).exp())
                .collect(),
        }
    }

    /// Clears it for the next frame.
    pub(super) fn clear(&mut self) {
        self.px.fill([0.0; 3]);
        self.grid.fill([0.0; 3]);
    }

    /// `e` to the minus `v`, from a table; 0 past its end.
    #[inline]
    pub(super) fn fade(&self, v: f32) -> f32 {
        // Not-a-number casts to 0 and is the brightest: never asked for one.
        if v >= END {
            0.0
        } else {
            self.fall[(v / END * STEPS as f32) as usize]
        }
    }

    /// Adds light at pixel `i`.
    #[inline]
    pub(super) fn add(&mut self, i: usize, c: Rgb) {
        for (p, v) in self.px[i].iter_mut().zip(c) {
            *p += v;
        }
    }

    /// Puts `c` in front of what is at pixel `i`, covering `cover` of it.
    #[inline]
    pub(super) fn over(&mut self, i: usize, cover: f32, c: Rgb) {
        let keep = 1.0 - cover;
        for (p, v) in self.px[i].iter_mut().zip(c) {
            *p = *p * keep + v.min(1.2) * cover;
        }
    }

    /// Puts light `c` in front of what is at pixel `i`: `c` is all of it, whatever `cover` is.
    #[inline]
    pub(super) fn in_front(&mut self, i: usize, cover: f32, c: Rgb) {
        let keep = 1.0 - cover;
        for (p, v) in self.px[i].iter_mut().zip(c) {
            *p = *p * keep + v.min(1.2);
        }
    }

    /// Makes the pixel at `(x, y)` at least as bright as `c`.
    pub(super) fn at_least(&mut self, x: i32, y: i32, c: Rgb) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        for (p, v) in self.px[(y * self.w + x) as usize].iter_mut().zip(c) {
            *p = p.max(v);
        }
    }

    /// Calls `f` for every pixel within `rx` and `ry` of `at`, with how far its middle is from
    /// there and its number.
    #[inline]
    pub(super) fn each(
        &mut self,
        at: [f32; 2],
        rx: f32,
        ry: f32,
        mut f: impl FnMut(&mut Self, f32, f32, usize),
    ) {
        if !at[0].is_finite() || !at[1].is_finite() {
            return;
        }
        let x0 = ((at[0] - rx).floor() as i32).max(0);
        let x1 = ((at[0] + rx).ceil() as i32).min(self.w - 1);
        let y0 = ((at[1] - ry).floor() as i32).max(0);
        let y1 = ((at[1] + ry).ceil() as i32).min(self.h - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
                f(self, dx, dy, (y * self.w + x) as usize);
            }
        }
    }

    /// Lights the wall round `at` in colour `c`, `reach` wide.
    pub(super) fn glow(&mut self, at: [f32; 2], c: Rgb, much: f32, reach: f32) {
        if much <= 0.001 || !at[0].is_finite() || !at[1].is_finite() {
            return;
        }
        let (cx, cy) = (at[0] / self.cell - 0.5, at[1] / self.cell - 0.5);
        let g = reach / self.cell;
        let r = (g * 2.0).ceil();
        let span = |c: f32, n: usize| {
            let from = (c.floor() - r).max(0.0) as usize;
            let to = (c.floor() + r + 2.0).clamp(0.0, n as f32) as usize;
            from..to
        };
        for j in span(cy, self.rows) {
            for i in span(cx, self.cols) {
                let d = (i as f32 - cx).powi(2) + (j as f32 - cy).powi(2);
                let v = much * self.fade(d / (g * g));
                let cell = &mut self.grid[j * self.cols + i];
                *cell = plus(*cell, scaled(c, v));
            }
        }
    }

    /// The light that falls on the wall at `(x, y)`.
    pub(super) fn light_at(&self, x: f32, y: f32) -> Rgb {
        let i = ((x / self.cell).max(0.0) as usize).min(self.cols - 1);
        let j = ((y / self.cell).max(0.0) as usize).min(self.rows - 1);
        self.grid[j * self.cols + i]
    }

    /// Draws the light on the wall, a little more of it where a real edge catches it.
    pub(super) fn wall(&mut self) {
        let across = (self.w as usize).max(1);
        for (y, line) in self.px.chunks_exact_mut(across).enumerate() {
            let gy = ((y as f32 + 0.5) / self.cell - 0.5).max(0.0);
            let j = (gy as usize).min(self.rows - 2);
            let fy = (gy - j as f32).min(1.0);
            let top = &self.grid[j * self.cols..(j + 1) * self.cols];
            let low = &self.grid[(j + 1) * self.cols..(j + 2) * self.cols];
            for ((r, a), b) in self.row.iter_mut().zip(top).zip(low) {
                *r = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * fy);
            }
            let takes = &self.takes[y * across..(y + 1) * across];
            for ((p, takes), (i, fx)) in line.iter_mut().zip(takes).zip(&self.between) {
                let (a, b) = (self.row[*i], self.row[*i + 1]);
                if a[0] + a[1] + a[2] + b[0] + b[1] + b[2] < 0.001 {
                    continue;
                }
                for c in 0..3 {
                    p[c] += (a[c] + (b[c] - a[c]) * fx) * takes;
                }
            }
        }
    }

    /// Writes the light into `out` as premultiplied colour, `much` of it. What is brighter than
    /// the projector burns toward white, and a fine grain takes the steps out of wide glows.
    pub(super) fn write(&self, out: &mut Rgba, much: f32) {
        let light = self.px.iter().zip(&self.grain);
        for (dst, (src, grain)) in out.data.chunks_exact_mut(4).zip(light) {
            let most = src[0].max(src[1]).max(src[2]) * much;
            if most.is_nan() || most * 255.0 < LEAST {
                continue;
            }
            let spill = (most - 1.0).max(0.0) * 0.6;
            let mut top = 0;
            for (d, s) in dst.iter_mut().zip(src) {
                // The cast drops what is after the point.
                let v = ((s * much + spill).min(1.0) * 255.0 + grain) as u8;
                *d = if f32::from(v) < LEAST { 0 } else { v };
                top = top.max(*d);
            }
            dst[3] = top;
        }
    }

    /// The bytes it holds: unchanged from one frame to the next.
    pub(super) fn capacity(&self) -> usize {
        (self.px.capacity() + self.grid.capacity() + self.row.capacity()) * size_of::<Rgb>()
    }
}
