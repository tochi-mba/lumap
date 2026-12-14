//! How far every pixel is from the nearest marked one, and which way that is.
//!
//! The distance is the true straight-line one, not a chamfer's approximation: columns first
//! (the nearest mark above or below), then each row as the lower envelope of the parabolas
//! its columns give (Felzenszwalb and Huttenlocher's transform). Both passes visit every pixel
//! a fixed number of times, and both keep which mark won, so the direction away from it comes
//! out exact as well, where a difference of neighbouring distances would be ragged.

use super::{Field, VecField};
use crate::image::Gray;

/// No mark in this column.
const NONE: u32 = u32::MAX;

/// The distance to the nearest mark and the way that leads away from it, for every pixel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Distance {
    /// Pixels to the nearest mark: 0 on a mark. With nothing marked at all, every pixel reads
    /// the frame's width plus its height, further than anything in it can be.
    pub dt: Field,
    /// The unit vector from the nearest mark to the pixel: the way out, across a line and
    /// away from it. Zero on a mark, and everywhere when nothing is marked.
    pub grad: VecField,
}

/// The nearest marked row in each column, for every pixel ([`NONE`] in a column without one).
fn nearest_in_column(mask: &Gray) -> Vec<u32> {
    let (w, h) = (mask.width as usize, mask.height as usize);
    let mut near = vec![NONE; w * h];
    for x in 0..w {
        let mut last = NONE;
        for y in 0..h {
            if mask.data[y * w + x] > 0 {
                last = y as u32;
            }
            near[y * w + x] = last;
        }
        let mut last = NONE;
        for y in (0..h).rev() {
            let i = y * w + x;
            if mask.data[i] > 0 {
                last = y as u32;
            }
            let above = near[i];
            if last != NONE && (above == NONE || last as usize - y < y - above as usize) {
                near[i] = last;
            }
        }
    }
    near
}

/// The square of the distance between two rows or columns.
fn squared(a: usize, b: usize) -> i64 {
    let d = a as i64 - b as i64;
    d * d
}

/// The distance transform of `mask` (anything above 0 is a mark).
#[must_use]
pub fn distance(mask: &Gray) -> Distance {
    let (w, h) = (mask.width as usize, mask.height as usize);
    let far = (mask.width + mask.height) as f32;
    let mut out = Distance {
        dt: Field::filled(mask.width, mask.height, far),
        grad: VecField::new(mask.width, mask.height),
    };
    if w == 0 || h == 0 || !mask.is_consistent() {
        return out;
    }
    let near_y = nearest_in_column(mask);
    // The columns whose parabolas make up the row's lower envelope, and where each takes over.
    let mut hull = vec![0usize; w];
    let mut from = vec![f64::NEG_INFINITY; w + 1];
    for y in 0..h {
        let row = y * w;
        // A column's parabola at its own place: its mark's distance in rows, squared.
        let height = |x: usize| squared(y, near_y[row + x] as usize);
        let mut top: Option<usize> = None;
        for q in 0..w {
            if near_y[row + q] == NONE {
                continue;
            }
            let fq = height(q) + (q * q) as i64;
            let mut start = f64::NEG_INFINITY;
            while let Some(k) = top {
                let p = hull[k];
                let fp = height(p) + (p * p) as i64;
                let meet = (fq - fp) as f64 / (2 * (q - p)) as f64;
                if meet <= from[k] {
                    top = k.checked_sub(1);
                } else {
                    start = meet;
                    break;
                }
            }
            let k = top.map_or(0, |k| k + 1);
            hull[k] = q;
            from[k] = start;
            top = Some(k);
        }
        let Some(last) = top else {
            continue;
        };
        let mut j = 0;
        for x in 0..w {
            while j < last && from[j + 1] < x as f64 {
                j += 1;
            }
            let p = hull[j];
            let mark_y = near_y[row + p] as usize;
            let d2 = squared(x, p) + squared(y, mark_y);
            let d = (d2 as f64).sqrt();
            out.dt.data[row + x] = d as f32;
            if d2 > 0 {
                out.grad.data[row + x] = [
                    ((x as f64 - p as f64) / d) as f32,
                    ((y as f64 - mark_y as f64) / d) as f32,
                ];
            }
        }
    }
    out
}
