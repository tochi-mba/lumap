//! What the looks for the big days draw on: a sheet of light with a value for every pixel, the
//! few shapes they are made of, and the noise that makes wood, stone, snow and flame.
//!
//! Places are measured in short sides of the picture from its top left corner, so a round
//! thing is round on a tall door, a wide shelf and a square mug, and nothing here asks how
//! many pixels there are.

use super::super::canvas::Canvas;
use super::super::{hash, value_noise};
use std::cell::RefCell;
use std::sync::Arc;

/// A colour of light, each part 0 (none) to 1 (all of it), and past 1 where lights meet.
pub(super) type Rgb = [f32; 3];
/// A place on a sheet, across and down, in short sides of the picture.
pub(super) type At = (f32, f32);

/// How many pixels of the picture one of a small sheet covers each way, and one of a half sheet.
const SMALL: f32 = 4.0;
const HALF: f32 = 2.0;

/// A picture with a value `T` at every pixel.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sheet<T> {
    /// Pixels across.
    pub wide: usize,
    /// Pixels down.
    pub tall: usize,
    /// Pixels to a short side.
    pub short: f32,
    /// How many pixels of the picture one of its own covers each way.
    part: f32,
    /// The values, row by row.
    pub at: Vec<T>,
}

impl<T: Copy + Send + Sync> Sheet<T> {
    /// A sheet of the canvas's size with `value` all over.
    pub(super) fn filled(c: &Canvas, value: T) -> Self {
        Self {
            wide: c.w as usize,
            tall: c.h as usize,
            short: c.w.min(c.h) as f32,
            part: 1.0,
            at: vec![value; c.w as usize * c.h as usize],
        }
    }

    /// A sheet of the canvas's size, every pixel worked out by `f` from its place. Shared among
    /// the processor's cores: this is the slow part of a look and is done once for a size.
    pub(super) fn made(c: &Canvas, blank: T, f: impl Fn(At) -> T + Sync) -> Self {
        let mut sheet = Self::filled(c, blank);
        sheet.redo(|at, _| f(at));
        sheet
    }

    /// Works every pixel out again from its place and what it was, on all cores.
    pub(super) fn redo(&mut self, f: impl Fn(At, T) -> T + Sync) {
        let (wide, short) = (self.wide, self.short);
        let cores = if self.at.len() < 20_000 {
            1
        } else {
            std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
        };
        let rows = self.tall.div_ceil(cores);
        let band = |first: usize, part: &mut [T]| {
            for (i, v) in part.iter_mut().enumerate() {
                let (x, y) = (i % wide, first + i / wide);
                *v = f(((x as f32 + 0.5) / short, (y as f32 + 0.5) / short), *v);
            }
        };
        if cores == 1 {
            band(0, &mut self.at);
            return;
        }
        std::thread::scope(|scope| {
            for (i, part) in self.at.chunks_mut(rows * wide).enumerate() {
                let band = &band;
                scope.spawn(move || band(i * rows, part));
            }
        });
    }

    /// One pixel, in short sides.
    pub(super) fn px(&self) -> f32 {
        1.0 / self.short
    }

    /// Calls `f` for every pixel of the box from `from` to `to` that is on the sheet, with
    /// where its middle is.
    pub(super) fn each(&mut self, from: At, to: At, mut f: impl FnMut(&mut T, f32, f32)) {
        self.each_of(from, to, |p, _, x, y| f(p, x, y));
    }

    /// [`Self::each`], told which pixel it is as well (row by row).
    pub(super) fn each_of(&mut self, from: At, to: At, mut f: impl FnMut(&mut T, usize, f32, f32)) {
        let span = |a: f32, b: f32, size: usize| {
            let end = size as f32;
            let low = (a * self.short).floor().clamp(0.0, end) as usize;
            let high = (b * self.short).ceil().clamp(0.0, end) as usize;
            low..high.max(low)
        };
        let (across, down) = (span(from.0, to.0, self.wide), span(from.1, to.1, self.tall));
        for y in down {
            let py = (y as f32 + 0.5) / self.short;
            let row = y * self.wide;
            for x in across.clone() {
                f(
                    &mut self.at[row + x],
                    row + x,
                    (x as f32 + 0.5) / self.short,
                    py,
                );
            }
        }
    }

    /// [`Self::each`] for the box that reaches `r` from `at` each way.
    pub(super) fn near(&mut self, at: At, r: f32, f: impl FnMut(&mut T, f32, f32)) {
        self.each((at.0 - r, at.1 - r), (at.0 + r, at.1 + r), f);
    }
}

thread_local! {
    /// Sheets of light a frame has done with, for the next one drawn on this thread.
    static SPARE: RefCell<Vec<Vec<Rgb>>> = const { RefCell::new(Vec::new()) };
}

impl Sheet<Rgb> {
    /// A dark sheet for the canvas, each of whose pixels covers `part` of its own each way.
    fn dark_of(c: &Canvas, part: f32) -> Self {
        let size = |n: u32| {
            if part > 1.0 {
                n as usize / part as usize + 2
            } else {
                n as usize
            }
        };
        let (wide, tall) = (size(c.w), size(c.h));
        let mut at = SPARE.with(|s| s.borrow_mut().pop()).unwrap_or_default();
        at.clear();
        at.resize(wide * tall, [0.0; 3]);
        Self {
            wide,
            tall,
            short: c.w.min(c.h) as f32 / part,
            part,
            at,
        }
    }

    /// A dark sheet of the canvas's size, in spare bytes when there are some.
    pub(super) fn dark(c: &Canvas) -> Self {
        Self::dark_of(c, 1.0)
    }

    /// A dark sheet a quarter of the size each way, for wide soft glows: a sixteenth of the
    /// work, and the same places. Read back with [`Self::soft`].
    pub(super) fn small(c: &Canvas) -> Self {
        Self::dark_of(c, SMALL)
    }

    /// A dark sheet half the size each way, for flames: they have no hard edge to lose, and it
    /// is a quarter of the work. Read back with [`Self::soft`].
    pub(super) fn half(c: &Canvas) -> Self {
        Self::dark_of(c, HALF)
    }

    /// Gives a sheet's bytes back once its frame is drawn, if nothing else holds it.
    pub(super) fn done(sheet: Arc<Self>) {
        if let Ok(sheet) = Arc::try_unwrap(sheet) {
            SPARE.with(|s| {
                let mut s = s.borrow_mut();
                if s.len() < 4 {
                    s.push(sheet.at);
                }
            });
        }
    }

    /// What a small or a half sheet has at pixel `(x, y)` of the full picture, smoothly between its own.
    #[inline]
    pub(super) fn soft(&self, x: u32, y: u32) -> Rgb {
        let place = |v: u32, size: usize| {
            let p = ((v as f32 + 0.5) / self.part - 0.5).max(0.0);
            let i = (p as usize).min(size - 2);
            (i, (p - i as f32).min(1.0))
        };
        let ((xi, fx), (yi, fy)) = (place(x, self.wide), place(y, self.tall));
        let row = yi * self.wide + xi;
        let (a, b) = (self.at[row], self.at[row + 1]);
        let (c, d) = (self.at[row + self.wide], self.at[row + self.wide + 1]);
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let under = c[i] + (d[i] - c[i]) * fx;
            top + (under - top) * fy
        })
    }

    /// Adds a soft round light that is gone at `r`.
    pub(super) fn light(&mut self, at: At, r: f32, colour: Rgb) {
        if colour.iter().all(|c| *c <= 0.0) {
            return;
        }
        self.near(at, r, |p, x, y| {
            let (dx, dy) = ((x - at.0) / r, (y - at.1) / r);
            let d = 1.0 - dx * dx - dy * dy;
            if d > 0.0 {
                add(p, colour, d * d);
            }
        });
    }

    /// Lays a disc over what is there, its edge `soft` wide.
    pub(super) fn disc(&mut self, at: At, r: f32, soft: f32, colour: Rgb, share: f32) {
        self.near(at, r + soft, |p, x, y| {
            let d = (x - at.0).hypot(y - at.1);
            lay(p, colour, share * step(r + soft, r - soft, d));
        });
    }

    /// Lays a line over what is there, `ends.0` thick where it starts and `ends.1` where it
    /// ends (half its width).
    pub(super) fn stroke(&mut self, a: At, b: At, ends: (f32, f32), colour: Rgb, share: f32) {
        let px = self.px();
        self.along(a, b, ends, |p, inside| {
            lay(p, colour, share * edge(inside, px));
        });
    }

    /// Calls `f` for every pixel near the line from `a` to `b` with how far inside it is.
    pub(super) fn along(
        &mut self,
        a: At,
        b: At,
        ends: (f32, f32),
        mut f: impl FnMut(&mut Rgb, f32),
    ) {
        let r = ends.0.max(ends.1) + self.px();
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx * dx + dy * dy + 1e-12;
        self.each(
            (a.0.min(b.0) - r, a.1.min(b.1) - r),
            (a.0.max(b.0) + r, a.1.max(b.1) + r),
            |p, x, y| {
                let t = (((x - a.0) * dx + (y - a.1) * dy) / long).clamp(0.0, 1.0);
                let d = (x - a.0 - dx * t).hypot(y - a.1 - dy * t);
                f(p, ends.0 + (ends.1 - ends.0) * t - d);
            },
        );
    }
}

/// Adds `share` of `colour` to `p`.
#[inline]
pub(super) fn add(p: &mut Rgb, colour: Rgb, share: f32) {
    for (v, c) in p.iter_mut().zip(colour) {
        *v += c * share;
    }
}

/// Lays `colour` over `p`, covering `share` of it.
#[inline]
pub(super) fn lay(p: &mut Rgb, colour: Rgb, share: f32) {
    if share > 0.0 {
        for (v, c) in p.iter_mut().zip(colour) {
            *v += (c - *v) * share;
        }
    }
}

/// `colour` made `k` times as bright.
#[inline]
pub(super) fn times(colour: Rgb, k: f32) -> Rgb {
    colour.map(|c| c * k)
}

/// The colour `k` (0 to 1) of the way from `a` to `b`.
#[inline]
pub(super) fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// A smooth step from 0 at `e0` to 1 at `e1` (which may be the smaller of the two).
#[inline]
pub(super) fn step(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a pixel a shape covers whose edge the pixel's middle is `inside` of.
#[inline]
pub(super) fn edge(inside: f32, px: f32) -> f32 {
    let t = (inside / px + 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number from 0 to 1 that is always the same for the same three.
#[inline]
pub(super) fn chance(a: usize, b: i64, c: i64) -> f32 {
    hash(a as i64, b, c) as f32
}

/// Smooth noise, 0 to 1.
#[inline]
pub(super) fn noise(x: f32, y: f32, z: f32) -> f32 {
    value_noise(f64::from(x), f64::from(y), f64::from(z)) as f32
}

/// Noise with `n` finer layers of itself on it, 0 to 1 and mostly about a half.
pub(super) fn cloud(x: f32, y: f32, z: f32, n: u8) -> f32 {
    let (mut sum, mut share, mut scale) = (0.0, 0.5, 1.0);
    for i in 0..n {
        sum += share * noise(x * scale, y * scale, z + f32::from(i) * 7.0);
        scale *= 2.03;
        share *= 0.5;
    }
    sum
}

/// A slow swing between -1 and 1: `rate` radians a second, `from` radians in. Worked out in
/// long numbers, so that it is as smooth after a whole evening as in the first minute.
#[inline]
pub(super) fn swing(t: f64, rate: f64, from: f32) -> f32 {
    (t * rate + f64::from(from)).sin() as f32
}

/// How far `t` is through a turn of `length` seconds (0 to 1) and how many went before.
#[inline]
pub(super) fn turn(t: f64, length: f64, from: f32) -> (f32, i64) {
    let v = t / length + f64::from(from);
    ((v - v.floor()) as f32, v.floor() as i64)
}

/// Light as the projector is given it: as it is up to six tenths, and past that ever closer to
/// all of it, so that a bright place keeps its shape and never turns into a flat white one.
#[inline]
pub(super) fn shown(p: Rgb) -> [f64; 3] {
    p.map(|v| {
        f64::from(if v < 0.6 {
            v.max(0.0)
        } else {
            1.0 - 0.4 * (-(v - 0.6) / 0.4).exp()
        })
    })
}

/// A square of cloud that comes round on itself both ways, for flames and stone: looking one up
/// costs a tenth of working it out.
#[derive(Debug)]
pub(super) struct Cloth(Vec<f32>);

impl Cloth {
    /// Its side in points; a power of two.
    const SIDE: usize = 256;
    /// How many of its coarsest cells there are to a side.
    const CELLS: f32 = 8.0;

    /// Weaves it: four layers of noise, 0 to 1.
    pub(super) fn woven() -> Self {
        let n = Self::SIDE;
        let mut at = vec![0.0; n * n];
        for (i, v) in at.iter_mut().enumerate() {
            let (x, y) = (i % n, i / n);
            let (mut share, mut cells) = (0.533, 8_usize);
            for layer in 50..54 {
                let part = |p: usize| {
                    let q = (p * cells) as f32 / n as f32;
                    let cell = q as usize;
                    let f = q - cell as f32;
                    (cell, f * f * (3.0 - 2.0 * f))
                };
                let ((xi, fx), (yi, fy)) = (part(x), part(y));
                let corner = |dx: usize, dy: usize| {
                    chance((xi + dx) % cells, ((yi + dy) % cells) as i64, layer)
                };
                let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * fx;
                let under = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * fx;
                *v += share * (top + (under - top) * fy);
                share *= 0.5;
                cells *= 2;
            }
        }
        Self(at)
    }

    /// The cloth at a place, one apart for each of its coarsest cells.
    #[inline]
    pub(super) fn at(&self, x: f32, y: f32) -> f32 {
        let scale = Self::SIDE as f32 / Self::CELLS;
        let (x, y) = (x * scale, y * scale);
        let (xf, yf) = (x.floor(), y.floor());
        let (u, v) = (x - xf, y - yf);
        let round = |p: f32| (p as i32 as usize) & (Self::SIDE - 1);
        let (xi, yi) = (round(xf), round(yf));
        let (xj, yj) = ((xi + 1) & (Self::SIDE - 1), (yi + 1) & (Self::SIDE - 1));
        let get = |x: usize, y: usize| self.0[y * Self::SIDE + x];
        let top = get(xi, yi) + (get(xj, yi) - get(xi, yi)) * u;
        let under = get(xi, yj) + (get(xj, yj) - get(xi, yj)) * u;
        top + (under - top) * v
    }

    /// How far a cloth moving at `speed` cells a second has come after `t` seconds, brought
    /// back to its first turn so that it is as smooth after a whole evening.
    pub(super) fn moved(t: f64, speed: f64) -> f32 {
        (t * speed).rem_euclid(f64::from(Self::CELLS)) as f32
    }
}
