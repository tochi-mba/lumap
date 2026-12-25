//! From cells to camera pixels: which plane each pixel is on, sharp along the borders, and the
//! narrow gaps between and inside faces closed.
use super::cells::Cells;
use super::grow::Pieces;
use super::readings::{Readings, NONE};

/// A reading further off a plane than this many of its own spreads is not on it.
pub(super) const ON: f64 = 3.0;
/// How far a pixel looks round itself, in pixels, to choose between two planes that both
/// suit it.
const LOOK: usize = 2;

/// The plane each camera pixel was read on, or [`NONE`].
pub(super) fn read_on(readings: &Readings, cells: &Cells, pieces: &Pieces) -> Vec<u32> {
    let mut out = vec![NONE; readings.width * readings.height];
    let mut near: Vec<u32> = Vec::new();
    for c in 0..cells.all.len() {
        near.clear();
        let by = if pieces.of[c] == NONE { 2 } else { 1 };
        near.extend(
            cells
                .around(c, by)
                .map(|v| pieces.of[v])
                .filter(|l| *l != NONE),
        );
        near.sort_unstable();
        near.dedup();
        match near[..] {
            [] => {}
            [only] => {
                let plane = pieces.all[only as usize].plane;
                each_pixel(readings, cells, c, |i| {
                    if readings
                        .get(i)
                        .is_some_and(|r| readings.off(r, plane) <= ON)
                    {
                        out[i] = only;
                    }
                });
            }
            _ => between(readings, cells, pieces, c, &near, &mut out),
        }
    }
    out
}

fn each_pixel(readings: &Readings, cells: &Cells, c: usize, mut to: impl FnMut(usize)) {
    let side = readings.cell;
    let (x0, y0) = (c % cells.across * side, c / cells.across * side);
    for y in y0..(y0 + side).min(readings.height) {
        for x in x0..(x0 + side).min(readings.width) {
            to(y * readings.width + x);
        }
    }
}

/// Chooses between the planes `near` for every pixel of cell `c`: the one that suits the
/// readings round the pixel best, among those that suit the pixel.
fn between(
    readings: &Readings,
    cells: &Cells,
    pieces: &Pieces,
    c: usize,
    near: &[u32],
    out: &mut [u32],
) {
    // The misses of the cell's readings, and of those just round it, on each plane.
    let (w, h, side) = (readings.width, readings.height, readings.cell);
    let (x0, y0) = (c % cells.across * side, c / cells.across * side);
    let (left, top) = (x0.saturating_sub(LOOK), y0.saturating_sub(LOOK));
    let right = (x0 + side + LOOK).min(w);
    let bottom = (y0 + side + LOOK).min(h);
    let across = right - left;
    let n = near.len();
    let mut misses = vec![0.0_f32; across * (bottom - top) * n];
    for y in top..bottom {
        for x in left..right {
            let Some(r) = readings.get(y * w + x) else {
                continue;
            };
            let counts = readings.counts(r.band);
            let from = ((y - top) * across + x - left) * n;
            for (v, l) in misses[from..from + n].iter_mut().zip(near) {
                let off = readings.off(r, pieces.all[*l as usize].plane).min(ON);
                *v = (counts * off * off) as f32;
            }
        }
    }
    each_pixel(readings, cells, c, |i| {
        let Some(r) = readings.get(i) else { return };
        let (x, y) = (i % w, i / w);
        let mut best = (f32::INFINITY, NONE);
        for (k, &l) in near.iter().enumerate() {
            if readings.off(r, pieces.all[l as usize].plane) > ON {
                continue;
            }
            let mut sum = 0.0;
            for v in y.saturating_sub(LOOK).max(top)..(y + LOOK + 1).min(bottom) {
                for u in x.saturating_sub(LOOK).max(left)..(x + LOOK + 1).min(right) {
                    sum += misses[((v - top) * across + u - left) * n + k];
                }
            }
            if sum < best.0 {
                best = (sum, l);
            }
        }
        out[i] = best.1;
    });
}

/// The pixels beside `i`, corners too.
fn round(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    let (x0, x1) = (x.saturating_sub(1), (x + 2).min(w));
    let (y0, y1) = (y.saturating_sub(1), (y + 2).min(h));
    (y0..y1)
        .flat_map(move |v| (x0..x1).map(move |u| v * w + u))
        .filter(move |&j| j != i)
}

/// Fills gaps of up to twice `by` pixels between and inside faces, each pixel with the plane
/// nearest to it. The outer border of the light stays where it is.
pub(super) fn close_gaps(read: &[u32], w: usize, h: usize, by: usize) -> Vec<u32> {
    let mut out = read.to_vec();
    let mut edge: Vec<usize> = (0..out.len())
        .filter(|&i| out[i] != NONE && round(i, w, h).any(|j| out[j] == NONE))
        .collect();
    for _ in 0..by {
        let mut next = Vec::new();
        for i in edge {
            for j in round(i, w, h) {
                if out[j] == NONE {
                    out[j] = out[i];
                    next.push(j);
                }
            }
        }
        edge = next;
    }
    // Back from what is still empty by as much, so that only what lies between faces stays.
    let mut open: Vec<bool> = out.iter().map(|l| *l == NONE).collect();
    let mut edge: Vec<usize> = (0..out.len())
        .filter(|&i| open[i] && round(i, w, h).any(|j| !open[j]))
        .collect();
    for _ in 0..by {
        let mut next = Vec::new();
        for i in edge {
            for j in round(i, w, h) {
                if !open[j] {
                    open[j] = true;
                    if read[j] == NONE {
                        out[j] = NONE;
                    }
                    next.push(j);
                }
            }
        }
        edge = next;
    }
    out
}
