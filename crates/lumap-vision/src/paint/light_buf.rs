//! 16-bit premultiplied working buffer and deterministic spatial dithering for [`super::light`].
//!
//! At `640 x 360`, the `[u16; 4]` working buffer holds `1,843,200` bytes (~1.76 MiB) per
//! thread and is reused across frames of the same size with zero per-frame allocations.
//! On conversion to straight 8-bit RGBA, an Interleaved Gradient Noise (IGN) threshold dithers once in
//! screen space:
//!
//! - Deterministic across runs (no RNG state drift, reproducible goldens and films).
//! - Static in `(x, y)` (zero shimmer between two frames of a still picture).
//! - Never lifts true black or any zero channel (`0` stays strictly `0`).

use super::Light;
use crate::image::Rgba;
use std::cell::RefCell;

/// Scale converting `u16` (`0..=65535`) to unit float (`0..=1`).
pub(super) const INV_U16: f32 = 1.0 / 65535.0;
/// Scale converting `u16` (`0..=65535`) to `u8` (`0..=255`).
const U16_TO_U8: f32 = 255.0 / 65535.0;
/// Scale converting `u8` (`0..=255`) to unit float (`0..=1`).
const INV_U8: f32 = 1.0 / 255.0;

/// Static screen-space dither threshold strictly in `(0.0, 1.0)` using Interleaved
/// Gradient Noise: full `(0, 1)` range on every row, blue-noise-like spacing on a wall,
/// deterministic across runs, and static in `(x, y)` (zero temporal shimmer).
#[inline]
pub(super) fn dither_threshold(x: u32, y: u32) -> f32 {
    let t = (0.067_110_56_f64 * f64::from(x) + 0.005_837_15_f64 * f64::from(y)).fract();
    let ign = (52.982_918_9_f64 * t).fract() as f32;
    ign.clamp(1.0 / 65536.0, 1.0 - 1.0 / 65536.0)
}

/// Converts a floating-point `0..=255` value to `u8` with ordered dithering.
/// Strictly preserves zero so black pixels are never lifted.
#[inline]
pub(super) fn quantize_u8(val: f32, x: u32, y: u32) -> u8 {
    if !val.is_finite() || val <= 0.0 {
        return 0;
    }
    (val + dither_threshold(x, y)).clamp(0.0, 255.0) as u8
}

/// Converts a unit float `0..=1` to `u16` (`0..=65535`), mapping NaN/negative to 0.
#[inline]
pub(super) fn to_u16(v: f32) -> u16 {
    if !v.is_finite() || v <= 0.0 {
        0
    } else {
        (v.min(1.0) * 65535.0 + 0.5) as u16
    }
}

/// Rounds a `u16` channel to the matching `u8` value used when syncing `Rgba`.
#[inline]
pub(super) fn u16_to_u8(v: u16) -> u8 {
    (f32::from(v) * U16_TO_U8 + 0.5) as u8
}

/// Merges a `u16` working pixel with the corresponding `u8` pixel in `Rgba`: keeps the
/// full 16-bit value for every channel whose rounded byte still matches `Rgba`, and falls
/// back to the `Rgba` byte where an external writer (such as `Afterglow::draw` or a mask)
/// modified the frame directly.
#[inline]
pub(super) fn merge_pixel(u8_px: &[u8], u16_px: [u16; 4]) -> Light {
    std::array::from_fn(|c| {
        let hi = u16_px[c];
        if u8_px[c] == u16_to_u8(hi) {
            f32::from(hi) * INV_U16
        } else {
            f32::from(u8_px[c]) * INV_U8
        }
    })
}

/// Converts a premultiplied float pixel `pm` to straight-alpha 8-bit `dst`, dithering once.
/// True black (`alpha == 0` or quantized alpha `0`) stays strictly `[0, 0, 0, 0]`, and any
/// zero colour channel stays `0`.
#[inline]
pub(super) fn write_straight_dithered(dst: &mut [u8], pm: Light, x: u32, y: u32) {
    let a = pm[3];
    if !a.is_finite() || a <= 0.0 {
        dst.fill(0);
        return;
    }
    let a = a.min(1.0);
    let a_u8 = quantize_u8(a * 255.0, x, y);
    if a_u8 == 0 {
        dst.fill(0);
        return;
    }
    let inv_a = 255.0 / a;
    for (c, out) in dst[..3].iter_mut().enumerate() {
        let v = pm[c];
        *out = if !v.is_finite() || v <= 0.0 {
            0
        } else {
            quantize_u8((v * inv_a).clamp(0.0, 255.0), x, y)
        };
    }
    dst[3] = a_u8;
}

/// Per-thread 16-bit premultiplied accumulation buffer matching the active `Rgba` frame.
#[derive(Default)]
struct WorkBuffer {
    owner: usize,
    width: u32,
    height: u32,
    active: bool,
    pixels: Vec<[u16; 4]>,
}

impl WorkBuffer {
    fn matches(&self, out: &Rgba) -> bool {
        self.active
            && self.width == out.width
            && self.height == out.height
            && self.owner == out.data.as_ptr() as usize
            && self.pixels.len() * 4 == out.data.len()
    }
}

thread_local! {
    static WORK: RefCell<WorkBuffer> = RefCell::new(WorkBuffer::default());
}

/// Prepares the thread-local 16-bit working buffer for `out` (after `out.data` is resized).
pub(super) fn begin(out: &Rgba) {
    let n = out.width as usize * out.height as usize;
    WORK.with(|cell| {
        let mut buf = cell.borrow_mut();
        buf.width = out.width;
        buf.height = out.height;
        buf.owner = out.data.as_ptr() as usize;
        buf.pixels.clear();
        buf.pixels.resize(n, [0; 4]);
        buf.active = n > 0;
    });
}

/// Max-blends `light` into the 16-bit buffer pixel `index` when `out` is the active frame,
/// keeping `out.data` synced. Returns `true` when handled through the 16-bit buffer.
#[inline]
pub(super) fn blend_at(out: &mut Rgba, index: usize, light: Light) -> bool {
    WORK.with(|cell| {
        let mut buf = cell.borrow_mut();
        if !buf.matches(out) {
            return false;
        }
        let Some(dst16) = buf.pixels.get_mut(index) else {
            return false;
        };
        let i = index * 4;
        let Some(dst8) = out.data.get_mut(i..i + 4) else {
            return false;
        };
        for ((d16, d8), src) in dst16.iter_mut().zip(dst8.iter_mut()).zip(light) {
            // Pull in any direct write made to `out.data` (e.g. `ShadowPlay::lay` or `Afterglow`).
            if *d8 != u16_to_u8(*d16) {
                *d16 = u16::from(*d8) * 257;
            }
            let v16 = to_u16(src);
            if v16 > *d16 {
                *d16 = v16;
                *d8 = u16_to_u8(v16);
            }
        }
        true
    })
}

/// Accumulates `light` (with channel spill) into the 16-bit buffer pixel `index` when `out`
/// is the active frame, keeping `out.data` synced. Returns `true` when handled at 16-bit.
#[inline]
pub(super) fn add_at(out: &mut Rgba, index: usize, light: Light, spill_factor: f32) -> bool {
    WORK.with(|cell| {
        let mut buf = cell.borrow_mut();
        if !buf.matches(out) {
            return false;
        }
        let Some(dst16) = buf.pixels.get_mut(index) else {
            return false;
        };
        let i = index * 4;
        let Some(dst8) = out.data.get_mut(i..i + 4) else {
            return false;
        };
        // Pull in any direct write made to `out.data` (e.g. `ShadowPlay::lay` or `Afterglow`).
        for (d16, &d8) in dst16.iter_mut().zip(dst8.iter()) {
            if d8 != u16_to_u8(*d16) {
                *d16 = u16::from(d8) * 257;
            }
        }
        let kept = |v: f32| if v > 0.0 { v.min(1.0) } else { 0.0 };
        let sum: Light = std::array::from_fn(|c| f32::from(dst16[c]) * INV_U16 + kept(light[c]));
        let over = (sum[0].max(sum[1]).max(sum[2]) - 1.0).max(0.0) * spill_factor;
        let spill = [over, over, over, 0.0];
        for (((d16, d8), v), s) in dst16.iter_mut().zip(dst8.iter_mut()).zip(sum).zip(spill) {
            let v16 = to_u16(v + s);
            *d16 = v16;
            *d8 = u16_to_u8(v16);
        }
        true
    })
}

/// Reads the active 16-bit buffer alongside `out.data` when `out` matches, else passes `None`.
pub(super) fn with_active<R>(out: &Rgba, f: impl FnOnce(&[u8], Option<&[[u16; 4]]>) -> R) -> R {
    WORK.with(|cell| {
        let buf = cell.borrow();
        if buf.matches(out) {
            f(&out.data, Some(&buf.pixels))
        } else {
            f(&out.data, None)
        }
    })
}

/// Reads the active 16-bit buffer alongside `out.data` mutably when `out` matches, else
/// passes `None` for the 16-bit slice.
pub(super) fn with_active_mut<R>(
    out: &mut Rgba,
    f: impl FnOnce(&mut [u8], Option<&[[u16; 4]]>) -> R,
) -> R {
    WORK.with(|cell| {
        let buf = cell.borrow();
        if buf.matches(out) {
            f(&mut out.data, Some(&buf.pixels))
        } else {
            f(&mut out.data, None)
        }
    })
}

/// Releases the active frame association after `finish` / `Bloom::finish`.
pub(super) fn end(out: &Rgba) {
    WORK.with(|cell| {
        let mut buf = cell.borrow_mut();
        if buf.matches(out) {
            buf.active = false;
        }
    });
}
