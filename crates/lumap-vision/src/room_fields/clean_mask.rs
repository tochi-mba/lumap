//! Cleanup pass for raw scan `unreached` masks before rim extraction and distance fields.
//! Removes isolated decode specks, fills small enclosed reflection holes inside occluders,
//! and removes 1-pixel stair-step spikes/indents while preserving axis-aligned rectangles.

use crate::image::Gray;

/// Fraction of frame pixels below which an isolated unreached component is treated as a speck.
const SPECK_FRACTION: f32 = 0.002;
/// Minimum speck pixel threshold on standard-sized frames.
const MIN_SPECK_PX: f32 = 16.0;
/// Frame pixel count at or below which a smaller floor preserves tiny synthetic test occluders.
const TINY_FRAME_PX: usize = 1600;
/// Minimum speck pixel threshold on tiny synthetic frames.
const TINY_MIN_SPECK_PX: usize = 4;
/// Fraction of frame pixels below which an enclosed reached hole inside an occluder is filled.
const HOLE_FRACTION: f32 = 0.015;

/// Reusable BFS buffers for 4-connected component traversal.
struct FloodScratch {
    visited: Vec<bool>,
    queue: Vec<usize>,
    comp: Vec<usize>,
}

impl FloodScratch {
    fn new(len: usize) -> Self {
        Self {
            visited: vec![false; len],
            queue: Vec::new(),
            comp: Vec::new(),
        }
    }

    fn reset_visited(&mut self) {
        self.visited.fill(false);
    }

    /// Collects the 4-connected component matching `target` starting at `start`.
    /// Returns `true` when any pixel in the component touches the frame border.
    fn collect_4(&mut self, data: &[u8], w: usize, h: usize, start: usize, target: u8) -> bool {
        self.queue.clear();
        self.comp.clear();
        self.visited[start] = true;
        self.queue.push(start);
        let mut touches_border = false;
        let mut head = 0;
        while head < self.queue.len() {
            let idx = self.queue[head];
            head += 1;
            self.comp.push(idx);
            let x = idx % w;
            let y = idx / w;
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                touches_border = true;
            }
            if x > 0 {
                self.try_push(data, idx - 1, target);
            }
            if x + 1 < w {
                self.try_push(data, idx + 1, target);
            }
            if y > 0 {
                self.try_push(data, idx - w, target);
            }
            if y + 1 < h {
                self.try_push(data, idx + w, target);
            }
        }
        touches_border
    }

    fn try_push(&mut self, data: &[u8], next: usize, target: u8) {
        if !self.visited[next] && data[next] == target {
            self.visited[next] = true;
            self.queue.push(next);
        }
    }
}

/// Drops 4-connected unreached components smaller than `min_px`.
fn drop_small_specks(
    data: &mut [u8],
    w: usize,
    h: usize,
    min_px: usize,
    scratch: &mut FloodScratch,
) {
    scratch.reset_visited();
    for idx in 0..data.len() {
        if data[idx] == 0 || scratch.visited[idx] {
            continue;
        }
        scratch.collect_4(data, w, h, idx, 255);
        if scratch.comp.len() < min_px {
            for &px in &scratch.comp {
                data[px] = 0;
            }
        }
    }
}

/// Fills 4-connected reached holes that do not touch the frame border and have fewer than
/// `max_hole_px` pixels.
fn fill_internal_holes(
    data: &mut [u8],
    w: usize,
    h: usize,
    max_hole_px: usize,
    scratch: &mut FloodScratch,
) {
    if max_hole_px == 0 {
        return;
    }
    scratch.reset_visited();
    for idx in 0..data.len() {
        if data[idx] != 0 || scratch.visited[idx] {
            continue;
        }
        let touches_border = scratch.collect_4(data, w, h, idx, 0);
        if !touches_border && scratch.comp.len() < max_hole_px {
            for &px in &scratch.comp {
                data[px] = 255;
            }
        }
    }
}

/// One-pass smoothing that drops isolated 1-px spikes/whiskers, clears isolated outer border
/// pixels with zero interior neighbours, and fills 1-px indents while preserving axis-aligned
/// rectangle corners.
fn smooth_jaggies(data: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = data.to_vec();
    if w < 3 || h < 3 {
        return out;
    }
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let idx = y * w + x;
            let n4 = usize::from(data[idx - 1] > 0)
                + usize::from(data[idx + 1] > 0)
                + usize::from(data[idx - w] > 0)
                + usize::from(data[idx + w] > 0);
            let mut n9 = 0_usize;
            for row in [idx - w, idx, idx + w] {
                n9 += usize::from(data[row - 1] > 0)
                    + usize::from(data[row] > 0)
                    + usize::from(data[row + 1] > 0);
            }
            if data[idx] > 0 {
                // Rectangle corners have n4 == 2 and n9 == 4, so they remain intact.
                if n4 <= 1 || n9 <= 3 {
                    out[idx] = 0;
                }
            } else if n4 >= 3 {
                out[idx] = 255;
            }
        }
    }
    clear_isolated_border_pixels(data, &mut out, w, h);
    out
}

/// Clears outer border pixels that have no non-zero strictly interior 8-neighbour.
fn clear_isolated_border_pixels(data: &[u8], out: &mut [u8], w: usize, h: usize) {
    let has_interior_neighbour = |x: usize, y: usize| -> bool {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h - 1);
        let x0 = x.saturating_sub(1);
        let x1 = (x + 1).min(w - 1);
        for ny in y0..=y1 {
            if ny == 0 || ny + 1 == h {
                continue;
            }
            for nx in x0..=x1 {
                if nx == 0 || nx + 1 == w {
                    continue;
                }
                if data[ny * w + nx] > 0 {
                    return true;
                }
            }
        }
        false
    };
    for x in 0..w {
        if out[x] > 0 && !has_interior_neighbour(x, 0) {
            out[x] = 0;
        }
        let bot = (h - 1) * w + x;
        if out[bot] > 0 && !has_interior_neighbour(x, h - 1) {
            out[bot] = 0;
        }
    }
    for y in 1..h - 1 {
        let left = y * w;
        if out[left] > 0 && !has_interior_neighbour(0, y) {
            out[left] = 0;
        }
        let right = y * w + (w - 1);
        if out[right] > 0 && !has_interior_neighbour(w - 1, y) {
            out[right] = 0;
        }
    }
}

/// True when a connected component spans an entire border edge from corner to corner.
fn spans_full_edge(comp: &[usize], w: usize, h: usize) -> bool {
    let (mut top_l, mut top_r) = (false, false);
    let (mut bot_l, mut bot_r) = (false, false);
    let (mut left_t, mut left_b) = (false, false);
    let (mut right_t, mut right_b) = (false, false);
    for &px in comp {
        let x = px % w;
        let y = px / w;
        if y == 0 {
            top_l |= x == 0;
            top_r |= x + 1 == w;
        }
        if y + 1 == h {
            bot_l |= x == 0;
            bot_r |= x + 1 == w;
        }
        if x == 0 {
            left_t |= y == 0;
            left_b |= y + 1 == h;
        }
        if x + 1 == w {
            right_t |= y == 0;
            right_b |= y + 1 == h;
        }
    }
    (top_l && top_r) || (bot_l && bot_r) || (left_t && left_b) || (right_t && right_b)
}

/// Drops 4-connected components touching the frame border whose maximum inward penetration
/// stays at or below `max_depth`, keeping full-edge strips and deep occluders intact.
fn drop_border_fringes(
    data: &mut [u8],
    w: usize,
    h: usize,
    max_depth: usize,
    scratch: &mut FloodScratch,
) {
    scratch.reset_visited();
    for idx in 0..data.len() {
        if data[idx] == 0 || scratch.visited[idx] {
            continue;
        }
        let touches_border = scratch.collect_4(data, w, h, idx, 255);
        if !touches_border || spans_full_edge(&scratch.comp, w, h) {
            continue;
        }
        let max_pen = scratch
            .comp
            .iter()
            .map(|&px| {
                let x = px % w;
                let y = px / w;
                x.min(y).min(w - 1 - x).min(h - 1 - y)
            })
            .max()
            .unwrap_or(0);
        if max_pen <= max_depth {
            for &px in &scratch.comp {
                data[px] = 0;
            }
        }
    }
}

/// Cleans a raw scan `unreached` mask into a binary (`0` / `255`) mask free of tiny isolated
/// decode specks, shallow border-clinging fringes, small enclosed reflection holes, and 1-pixel
/// edge jaggies.
pub fn clean_unreached_mask(raw: &Gray) -> Gray {
    if raw.width == 0 || raw.height == 0 || !raw.is_consistent() {
        return Gray::new(raw.width, raw.height);
    }
    let w = raw.width as usize;
    let h = raw.height as usize;
    let total = w * h;
    let mut data: Vec<u8> = raw
        .data
        .iter()
        .map(|&v| if v > 0 { 255 } else { 0 })
        .collect();
    let min_speck = if total <= TINY_FRAME_PX {
        ((total as f32 * SPECK_FRACTION) as usize).max(TINY_MIN_SPECK_PX)
    } else {
        (total as f32 * SPECK_FRACTION).max(MIN_SPECK_PX) as usize
    };
    let max_hole = (total as f32 * HOLE_FRACTION) as usize;
    let mut scratch = FloodScratch::new(total);
    drop_small_specks(&mut data, w, h, min_speck, &mut scratch);
    fill_internal_holes(&mut data, w, h, max_hole, &mut scratch);
    let mut smoothed = smooth_jaggies(&data, w, h);
    drop_small_specks(&mut smoothed, w, h, min_speck, &mut scratch);
    if total > TINY_FRAME_PX {
        let max_depth = (w.min(h) as f32 * 0.025).clamp(3.0, 10.0) as usize;
        drop_border_fringes(&mut smoothed, w, h, max_depth, &mut scratch);
    }
    Gray {
        width: raw.width,
        height: raw.height,
        data: smoothed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_on(mask: &Gray) -> usize {
        mask.data.iter().filter(|&&v| v > 0).count()
    }

    #[test]
    fn removes_detached_specks_pinched_off_by_smoothing() {
        let (w, h) = (100u32, 100u32);
        let mut raw = Gray::new(w, h);
        // Large interior occluder (30x30 = 900 px) connected by a 1-px bridge to a 3x3 island.
        for y in 30..60 {
            for x in 20..50 {
                raw.set(x, y, 255);
            }
        }
        // 1-px bridge at y=45, x=50..54, then a 3x3 (9 px < min_speck=20) island at x=55..58.
        for x in 50..55 {
            raw.set(x, 45, 255);
        }
        for y in 44..47 {
            for x in 55..58 {
                raw.set(x, y, 255);
            }
        }
        let cleaned = clean_unreached_mask(&raw);
        assert!(cleaned.get(35, 45) == 255, "main occluder stays intact");
        assert_eq!(cleaned.get(56, 45), 0, "detached 9-px island is removed");
        assert_eq!(cleaned.get(52, 45), 0, "1-px bridge is removed");
    }

    #[test]
    fn drops_shallow_border_fringe_and_isolated_border_px_but_keeps_deep_occluders() {
        let (w, h) = (120u32, 120u32);
        let mut raw = Gray::new(w, h);
        // Shallow fringe along top edge: width 60, depth 3 px (<= clamp(3, 10) = 3).
        for y in 0..3 {
            for x in 20..80 {
                raw.set(x, y, 255);
            }
        }
        // Isolated border pixel on right edge.
        raw.set(w - 1, 50, 255);
        // Deep curtain touching left edge: width 24 px, height 80 px.
        for y in 20..100 {
            for x in 0..24 {
                raw.set(x, y, 255);
            }
        }
        let cleaned = clean_unreached_mask(&raw);
        assert_eq!(cleaned.get(50, 0), 0, "shallow top fringe removed");
        assert_eq!(cleaned.get(50, 2), 0, "shallow top fringe depth removed");
        assert_eq!(cleaned.get(w - 1, 50), 0, "isolated border pixel removed");
        assert_eq!(cleaned.get(12, 60), 255, "deep curtain preserved");
        assert!(
            count_on(&cleaned) >= 24 * 78,
            "deep occluder area preserved: {}",
            count_on(&cleaned)
        );
    }
}
