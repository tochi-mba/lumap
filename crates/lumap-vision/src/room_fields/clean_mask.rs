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

/// One-pass smoothing that drops isolated 1-px spikes/whiskers and fills 1-px indents while
/// leaving frame-border pixels and clean axis-aligned rectangle corners untouched.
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
    out
}

/// Cleans a raw scan `unreached` mask into a binary (`0` / `255`) mask free of tiny isolated
/// decode specks, small enclosed reflection holes, and 1-pixel edge jaggies.
pub(crate) fn clean_unreached_mask(raw: &Gray) -> Gray {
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
    let smoothed = smooth_jaggies(&data, w, h);
    Gray {
        width: raw.width,
        height: raw.height,
        data: smoothed,
    }
}
