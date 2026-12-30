//! Clutter: where the photo is full of short edges every way. Light on it looks messy.

use super::segments::Segment;
use crate::correspondence::Correspondence;
use crate::lens::LensDistortion;
use crate::Gray;
use lumap_core::geom::Vec2;

/// Cells across what the projector lights.
const CELLS: f64 = 36.0;
/// The least share of a cell's pixels that lie on short edges.
const DENSE: f64 = 0.10;
/// The fewest cells together that make clutter, and the most of the picture it may be: more
/// than that is a pattern on the wall.
const FEWEST: usize = 6;
const MOST: f64 = 0.3;
/// The most places told.
const PLACES: usize = 3;

/// The cluttered places of a photo.
pub(super) struct Messy {
    cell: f64,
    size: (usize, usize),
    dense: Vec<bool>,
    /// Their boxes in camera pixels (left, top, right, bottom), the busiest first.
    pub areas: Vec<[f64; 4]>,
}

impl Messy {
    /// Whether most of `s` (distorted back to raw camera coordinates when `lens` is given)
    /// lies in clutter.
    pub fn holds_with_lens(&self, s: &Segment, lens: Option<&LensDistortion>) -> bool {
        let inside = (0..=20)
            .filter(|k| {
                let p = s.a.lerp(s.b, f64::from(*k) / 20.0);
                let raw = lens.map_or(p, |l| l.distort(p));
                let (x, y) = ((raw.x / self.cell) as usize, (raw.y / self.cell) as usize);
                raw.x >= 0.0
                    && raw.y >= 0.0
                    && x < self.size.0
                    && y < self.size.1
                    && self.dense[y * self.size.0 + x]
            })
            .count();
        inside >= 12
    }
}

/// Finds clutter from the `loose` edge pixels (those on no long straight edge) inside `lit`.
pub(super) fn find(loose: &Gray, lit: [f64; 4]) -> Messy {
    let cell = ((lit[2] - lit[0]) / CELLS).max(6.0);
    let size = (
        (f64::from(loose.width) / cell).ceil().max(1.0) as usize,
        (f64::from(loose.height) / cell).ceil().max(1.0) as usize,
    );
    let mut count = vec![0u32; size.0 * size.1];
    for (i, v) in loose.data.iter().enumerate() {
        if *v > 0 {
            let (x, y) = (i % loose.width as usize, i / loose.width as usize);
            let (cx, cy) = ((x as f64 / cell) as usize, (y as f64 / cell) as usize);
            count[cy.min(size.1 - 1) * size.0 + cx.min(size.0 - 1)] += 1;
        }
    }
    let inside = |x: usize, y: usize| {
        let (px, py) = ((x as f64 + 0.5) * cell, (y as f64 + 0.5) * cell);
        (lit[0]..lit[2]).contains(&px) && (lit[1]..lit[3]).contains(&py)
    };
    // The mean of a cell and those round it, so one busy cell is not clutter by itself.
    let dense: Vec<bool> = (0..count.len())
        .map(|i| {
            let (x, y) = (i % size.0, i / size.0);
            let (mut sum, mut n) = (0u32, 0u32);
            for yy in y.saturating_sub(1)..=(y + 1).min(size.1 - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(size.0 - 1) {
                    sum += count[yy * size.0 + xx];
                    n += 1;
                }
            }
            let share = |c: u32, n: u32| f64::from(c) / (f64::from(n) * cell * cell);
            inside(x, y) && share(sum, n) >= DENSE && share(count[i], 1) >= 0.5 * DENSE
        })
        .collect();
    let mut seen = vec![false; dense.len()];
    let mut found: Vec<(u32, [f64; 4])> = Vec::new();
    for start in 0..dense.len() {
        if !dense[start] || seen[start] {
            continue;
        }
        let cells = together(&dense, &mut seen, size, start);
        let all = ((lit[2] - lit[0]) * (lit[3] - lit[1]) / (cell * cell)).max(1.0);
        if cells.len() < FEWEST || cells.len() as f64 > MOST * all {
            continue;
        }
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for i in &cells {
            let (x, y) = ((i % size.0) as f64 * cell, (i / size.0) as f64 * cell);
            b = [
                b[0].min(x),
                b[1].min(y),
                b[2].max(x + cell),
                b[3].max(y + cell),
            ];
        }
        found.push((cells.iter().map(|i| count[*i]).sum(), b));
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    Messy {
        cell,
        size,
        dense,
        areas: found.into_iter().take(PLACES).map(|f| f.1).collect(),
    }
}

/// The dense cells that touch each other, from `start` on.
fn together(dense: &[bool], seen: &mut [bool], size: (usize, usize), start: usize) -> Vec<usize> {
    let mut stack = vec![start];
    let mut cells = Vec::new();
    seen[start] = true;
    while let Some(i) = stack.pop() {
        cells.push(i);
        let (x, y) = (i % size.0, i / size.0);
        let beside = [
            (x > 0).then(|| i - 1),
            (x + 1 < size.0).then(|| i + 1),
            (y > 0).then(|| i - size.0),
            (y + 1 < size.1).then(|| i + size.0),
        ];
        for j in beside.into_iter().flatten() {
            if dense[j] && !seen[j] {
                seen[j] = true;
                stack.push(j);
            }
        }
    }
    cells
}

/// The box round the projector pixels seen in the camera's box `area`, leaving out strays.
pub(super) fn in_projector(corr: &Correspondence, area: &[f64; 4]) -> Option<[Vec2; 4]> {
    let [l, t, r, b] = area.map(|v| v.max(0.0) as u32);
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for y in (t..b.min(corr.cam_h)).step_by(2) {
        for x in (l..r.min(corr.cam_w)).step_by(2) {
            if let Some(p) = corr.get(x, y) {
                xs.push(p.x);
                ys.push(p.y);
            }
        }
    }
    if xs.len() < 12 {
        return None;
    }
    let span = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 33], v[v.len() - 1 - v.len() / 33])
    };
    let ((l, r), (t, b)) = (span(&mut xs), span(&mut ys));
    Some([
        Vec2::new(l, t),
        Vec2::new(r, t),
        Vec2::new(r, b),
        Vec2::new(l, b),
    ])
}
