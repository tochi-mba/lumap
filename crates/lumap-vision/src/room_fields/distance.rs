//! How far every pixel is from the nearest marked one, and which way that is.
//!
//! The distance is the true straight-line one, not a chamfer's approximation: columns first
//! (the nearest mark above or below), then each row as the lower envelope of the parabolas
//! its columns give (Felzenszwalb and Huttenlocher's transform). Both passes visit every pixel
//! a fixed number of times, and both keep which mark won, so the direction away from it comes
//! out exact as well, where a difference of neighbouring distances would be ragged.

use super::{Field, VecField};
use crate::image::Gray;
use std::collections::VecDeque;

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

const ANGLE_BINS: usize = 32;

fn point_in_polygon(px: f32, py: f32, poly: &[[f32; 2]]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let [xi, yi] = poly[i];
        let [xj, yj] = poly[j];
        let crosses = (yi > py) != (yj > py);
        if crosses && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn angle_bin_index(gx: f32, gy: f32) -> usize {
    let angle = gy.atan2(gx);
    let norm = (angle + std::f32::consts::PI) / std::f32::consts::TAU;
    ((norm * ANGLE_BINS as f32).round() as usize) % ANGLE_BINS
}

fn lookup_angle_bin(bins: &[f32; ANGLE_BINS], gx: f32, gy: f32) -> f32 {
    if gx == 0.0 && gy == 0.0 {
        return 0.0;
    }
    let angle = gy.atan2(gx);
    let norm = ((angle + std::f32::consts::PI) / std::f32::consts::TAU).rem_euclid(1.0);
    let pos = norm * ANGLE_BINS as f32;
    let i0 = (pos.floor() as usize) % ANGLE_BINS;
    let i1 = (i0 + 1) % ANGLE_BINS;
    let t = pos - pos.floor();
    bins[i0] * (1.0 - t) + bins[i1] * t
}

impl Distance {
    /// Rasterizes a closed polygon in normalized `[0, 1]^2` coordinates into a `Gray` mask
    /// (`255` inside, `0` outside).
    #[must_use]
    pub fn polygon_mask(width: u32, height: u32, polygon: &[[f32; 2]]) -> Gray {
        if width == 0 || height == 0 || polygon.len() < 3 {
            return Gray::new(width, height);
        }
        let wf = width as f32;
        let hf = height as f32;
        Gray::from_fn(width, height, |x, y| {
            let px = (x as f32 + 0.5) / wf;
            let py = (y as f32 + 0.5) / hf;
            if point_in_polygon(px, py, polygon) {
                255
            } else {
                0
            }
        })
    }

    /// Combines `surface_mask` with any connected component of `unreached` (`>= 0.5`) that
    /// touches `surface_mask` within `max_dist_px`, so glow can start at the far edge of the
    /// object's own projector shadow.
    #[must_use]
    pub fn attach_shadow(
        surface_mask: &Gray,
        surface_dt: &Self,
        unreached: &Field,
        max_dist_px: f32,
    ) -> Gray {
        let (w, h) = (surface_mask.width as usize, surface_mask.height as usize);
        let mut out = surface_mask.clone();
        if w == 0
            || h == 0
            || !surface_mask.is_consistent()
            || unreached.width != surface_mask.width
            || unreached.height != surface_mask.height
            || unreached.data.len() != w * h
            || max_dist_px <= 0.0
        {
            return out;
        }
        let mut queue = VecDeque::new();
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if surface_mask.data[idx] > 0 || unreached.data[idx] < 0.5 {
                    continue;
                }
                let mut touches = false;
                for dy in -1_isize..=1 {
                    for dx in -1_isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x as isize + dx, y as isize + dy);
                        if nx >= 0
                            && ny >= 0
                            && (nx as usize) < w
                            && (ny as usize) < h
                            && surface_mask.data[ny as usize * w + nx as usize] > 0
                        {
                            touches = true;
                        }
                    }
                }
                if touches && surface_dt.dt.data[idx] <= max_dist_px {
                    out.data[idx] = 255;
                    queue.push_back((x, y));
                }
            }
        }
        while let Some((x, y)) = queue.pop_front() {
            for (dx, dy) in [(-1_isize, 0), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                if nx < 0 || ny < 0 || (nx as usize) >= w || (ny as usize) >= h {
                    continue;
                }
                let idx = ny as usize * w + nx as usize;
                if out.data[idx] == 0
                    && unreached.data[idx] >= 0.5
                    && surface_dt.dt.data[idx] <= max_dist_px
                {
                    out.data[idx] = 255;
                    queue.push_back((nx as u32 as usize, ny as u32 as usize));
                }
            }
        }
        out
    }

    /// Computes per-pixel balancing margin outside `combined_mask` so the unshadowed opposite
    /// side starts at the same distance from `surface_mask` as the far edge of the projector
    /// shadow.
    #[must_use]
    pub fn opposite_shadow_margin(
        surface_dt: &Self,
        combined_dt: &Self,
        surface_mask: &Gray,
        combined_mask: &Gray,
    ) -> Vec<f32> {
        let (w, h) = (combined_mask.width as usize, combined_mask.height as usize);
        let n = w * h;
        let mut extra = vec![0.0f32; n];
        if w == 0 || h == 0 || surface_dt.dt.data.len() != n || combined_dt.dt.data.len() != n {
            return extra;
        }
        let mut rim_depth = [0.0f32; ANGLE_BINS];
        let mut any_shadow = false;
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if combined_mask.data[idx] == 0 || surface_mask.data[idx] > 0 {
                    continue;
                }
                let has_out =
                    [(-1_isize, 0), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .any(|(dx, dy)| {
                            let (nx, ny) = (x as isize + dx, y as isize + dy);
                            nx >= 0
                                && ny >= 0
                                && (nx as usize) < w
                                && (ny as usize) < h
                                && combined_mask.data[ny as usize * w + nx as usize] == 0
                        });
                if !has_out {
                    continue;
                }
                let [gx, gy] = surface_dt.grad.data[idx];
                if gx == 0.0 && gy == 0.0 {
                    continue;
                }
                let bin = angle_bin_index(gx, gy);
                let d = surface_dt.dt.data[idx];
                if d > rim_depth[bin] {
                    rim_depth[bin] = d;
                    any_shadow = true;
                }
            }
        }
        if !any_shadow {
            return extra;
        }
        for (idx, e) in extra.iter_mut().enumerate() {
            if combined_mask.data[idx] > 0 {
                continue;
            }
            let [gx, gy] = combined_dt.grad.data[idx];
            let opp = lookup_angle_bin(&rim_depth, -gx, -gy);
            let own = lookup_angle_bin(&rim_depth, gx, gy);
            *e = (opp - own).max(0.0);
        }
        extra
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn polygon_mask_and_attached_shadow_balance_opposite_side() {
        let poly = [[0.25, 0.25], [0.50, 0.25], [0.50, 0.75], [0.25, 0.75]];
        let surf = Distance::polygon_mask(80, 40, &poly);
        assert!(surf.get(30, 20) > 0);
        assert_eq!(surf.get(10, 20), 0);
        let surf_dt = distance(&surf);
        // Right-side shadow of 8 px attached to box, plus an unrelated distant patch.
        let unreached = Field::from_fn(80, 40, |x, y| {
            if ((40..48).contains(&x) && (10..30).contains(&y))
                || ((72..78).contains(&x) && (5..15).contains(&y))
            {
                1.0
            } else {
                0.0
            }
        });
        let combined = Distance::attach_shadow(&surf, &surf_dt, &unreached, 30.0);
        assert!(combined.get(44, 20) > 0, "attached shadow included");
        assert_eq!(combined.get(74, 10), 0, "distant unrelated patch ignored");
        let combined_dt = distance(&combined);
        let extra = Distance::opposite_shadow_margin(&surf_dt, &combined_dt, &surf, &combined);
        // Opposite left side gets ~8 px balancing margin; right side gets 0.
        let left_margin = extra[20 * 80 + 18];
        let right_margin = extra[20 * 80 + 50];
        assert!(
            left_margin >= 6.5,
            "left opposite side should balance shadow: {left_margin}"
        );
        assert!(
            right_margin <= 0.5,
            "right shadowed side has no extra margin: {right_margin}"
        );
    }
}
