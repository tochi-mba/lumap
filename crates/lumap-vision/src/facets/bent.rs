//! Something bent, such as a round column, is grown as a row of narrow planes. They are told from
//! flat faces by the seams between them: two faces that meet have a crease there, two parts of a
//! column do not.
use super::cells::Cells;
use super::grow::{total, Piece, Pieces, LEAST_CELLS};
use super::readings::{Readings, NONE};
use super::settle::stays;

/// A sheet is still one flat wall when one plane is off it by at most this many times what two
/// planes may differ: what the fit of the lens leaves over bends a wall a little.
const NEARLY: f64 = 3.0;
/// A piece of a bent sheet that is this straight, in slacks, and holds a good part of the
/// sheet is a flat face that the bend runs into.
const STRAIGHT: f64 = 0.2;
/// How many cells each side of a seam are looked at to see whether it is a crease: the nearest
/// that show any bend at all, for near enough every smooth sheet is flat.
const SEAM: [u8; 4] = [3, 6, 12, 24];

/// How far the cells beside a seam are off what is drawn through them, in projector pixels
/// (root of the mean square).
struct Bend {
    /// Off one plane.
    flat: f64,
    /// Off one gently bent sheet.
    sheet: f64,
    /// Off two planes, one each side.
    two: f64,
    /// What their readings alone would come to.
    noise: f64,
}

impl Pieces {
    /// Finds the pieces that are parts of one smooth sheet. Where one plane very nearly does for
    /// all of them they become that plane. Else the sheet is bent, and each of its pieces gets the
    /// number of its first; `None` is a flat piece.
    pub fn sheets(&mut self, cells: &Cells, readings: &Readings) -> Vec<Option<usize>> {
        let n = self.all.len();
        let mut touching = Vec::new();
        for (c, &l) in self.of.iter().enumerate().filter(|(_, l)| **l != NONE) {
            for v in cells.around(c, 2).map(|v| self.of[v]) {
                if v != NONE && v > l {
                    touching.push((l as usize, v as usize));
                }
            }
        }
        touching.sort_unstable();
        touching.dedup();
        let mut group: Vec<usize> = (0..n).collect();
        for (a, b) in touching {
            let (from, to) = (group[a].max(group[b]), group[a].min(group[b]));
            if from != to && self.is_sheet(cells, readings, [a, b]) {
                for g in group.iter_mut().filter(|g| **g == from) {
                    *g = to;
                }
            }
        }
        let mut bent = vec![None; n];
        let mut gone = vec![false; n];
        for first in 0..n {
            let parts: Vec<usize> = (first..n).filter(|&i| group[i] == first).collect();
            if parts.len() < 2 {
                continue;
            }
            let all: Vec<usize> = parts
                .iter()
                .flat_map(|&i| self.all[i].cells.clone())
                .collect();
            let within = NEARLY * readings.same;
            let one = total(cells, &all).plane().is_some_and(|plane| {
                let does = |&i: &usize| stays(cells, readings, &self.all[i], plane, within);
                parts.iter().all(does)
            });
            for &i in &parts {
                let p = &self.all[i];
                if one {
                    gone[i] = i != first;
                    for &c in &p.cells {
                        self.of[c] = first as u32;
                    }
                } else if p.cells.len() * 4 < all.len()
                    || rough(cells, readings, p) >= STRAIGHT * readings.slack
                {
                    bent[i] = Some(first);
                }
            }
        }
        if gone.contains(&true) {
            self.refit(cells);
        }
        // The numbers of the pieces that are left, in the order they had.
        bent.into_iter()
            .zip(gone)
            .filter_map(|(b, gone)| (!gone).then_some(b))
            .collect()
    }

    /// Whether two pieces are parts of one smoothly bent sheet and do not meet in a crease.
    /// Beside a crease two planes follow the cells and no smooth sheet does; on a column that
    /// was cut in two it is the other way round.
    fn is_sheet(&self, cells: &Cells, readings: &Readings, pair: [usize; 2]) -> bool {
        let [a, b] = pair.map(|l| l as u32);
        let on = |c: usize| self.of[c] == a || self.of[c] == b;
        // How many cells each cell is from the seam.
        let mut far = vec![u8::MAX; self.of.len()];
        let mut order: Vec<usize> = Vec::new();
        for c in (0..self.of.len()).filter(|&c| on(c)) {
            let other = if self.of[c] == a { b } else { a };
            if cells.around(c, 2).any(|v| self.of[v] == other) {
                far[c] = 0;
                order.push(c);
            }
        }
        if order.is_empty() {
            return false;
        }
        let mut next = 0;
        while let Some(&c) = order.get(next).filter(|&&c| far[c] < SEAM[3]) {
            next += 1;
            for v in cells.around(c, 1) {
                if far[v] == u8::MAX {
                    far[v] = far[c] + 1;
                    order.push(v);
                }
            }
        }
        for within in SEAM.into_iter().chain([u8::MAX]) {
            let ids: Vec<usize> = (0..far.len())
                .filter(|&c| on(c) && far[c] <= within)
                .collect();
            if ids.len() < 4 * LEAST_CELLS {
                continue;
            }
            let Some(bend) = self.bend(cells, readings, &ids, [a, b]) else {
                continue;
            };
            let clear = bend.flat >= 1.5 * readings.slack || bend.flat >= 8.0 * bend.noise;
            if within == u8::MAX || (clear && bend.flat >= readings.slack) {
                return bend.sheet <= bend.two;
            }
        }
        false
    }

    fn bend(
        &self,
        cells: &Cells,
        readings: &Readings,
        ids: &[usize],
        pair: [u32; 2],
    ) -> Option<Bend> {
        let plane = total(cells, ids).plane()?;
        let n = ids.len() as f64;
        let mut points: Vec<[f64; 3]> = Vec::with_capacity(ids.len());
        let mut noise = 0.0;
        for m in ids.iter().filter_map(|&c| cells.all[c].as_ref()) {
            let spot = m.middle();
            let px = readings.slack / m.spread().max(1e-300);
            points.push([spot.x, spot.y, m.off(plane) * px]);
            if let Some(own) = m.plane() {
                noise += m.typical(own) / m.worth.max(1e-9) * readings.slack.powi(2);
            }
        }
        let sheet = Sheet::through(&points)?;
        let mut two = 0.0;
        for l in pair {
            let own: Vec<usize> = ids.iter().copied().filter(|&c| self.of[c] == l).collect();
            if own.len() < LEAST_CELLS {
                return None;
            }
            let plane = total(cells, &own).plane()?;
            for m in own.iter().filter_map(|&c| cells.all[c].as_ref()) {
                two += (m.off(plane) * readings.slack / m.spread().max(1e-300)).powi(2);
            }
        }
        let flat: f64 = points.iter().map(|p| p[2] * p[2]).sum();
        let bent: f64 = points.iter().map(|p| sheet.off(*p).powi(2)).sum();
        let [flat, sheet, two, noise] = [flat, bent, two, noise].map(|v| (v / n).sqrt());
        Some(Bend {
            flat,
            sheet,
            two,
            noise,
        })
    }
}

/// How far the cells of `piece` are off its plane, in projector pixels (root of the mean square).
fn rough(cells: &Cells, readings: &Readings, piece: &Piece) -> f64 {
    let sum: f64 = piece
        .cells
        .iter()
        .filter_map(|&c| cells.all[c].as_ref())
        .map(|m| (m.off(piece.plane) * readings.slack / m.spread().max(1e-300)).powi(2))
        .sum();
    (sum / piece.cells.len().max(1) as f64).sqrt()
}

/// `z = c0 + c1 x + c2 y + c3 x^2 + c4 x y + c5 y^2`, about a middle and in units of a size.
struct Sheet {
    middle: [f64; 2],
    size: f64,
    c: [f64; 6],
}

impl Sheet {
    fn terms(&self, p: [f64; 3]) -> [f64; 6] {
        let (x, y) = (
            (p[0] - self.middle[0]) / self.size,
            (p[1] - self.middle[1]) / self.size,
        );
        [1.0, x, y, x * x, x * y, y * y]
    }

    fn off(&self, p: [f64; 3]) -> f64 {
        let at: f64 = self.terms(p).iter().zip(self.c).map(|(t, c)| t * c).sum();
        p[2] - at
    }

    fn through(points: &[[f64; 3]]) -> Option<Self> {
        if points.len() < 2 * LEAST_CELLS {
            return None;
        }
        let n = points.len() as f64;
        let middle = [0, 1].map(|i| points.iter().map(|p| p[i]).sum::<f64>() / n);
        let size = points
            .iter()
            .map(|p| (p[0] - middle[0]).abs().max((p[1] - middle[1]).abs()))
            .fold(1e-12, f64::max);
        let mut out = Self {
            middle,
            size,
            c: [0.0; 6],
        };
        let mut rows = [[0.0_f64; 7]; 6];
        for p in points {
            let t = out.terms(*p);
            for (row, a) in rows.iter_mut().zip(t) {
                for (v, b) in row.iter_mut().zip(t.into_iter().chain([p[2]])) {
                    *v += a * b;
                }
            }
        }
        for (i, row) in rows.iter_mut().enumerate() {
            row[i] += 1e-9 * n;
        }
        out.c = solve(rows)?;
        Some(out)
    }
}

/// Six equations in six unknowns, the last column what they come to. Their table is the same
/// across and down with a positive middle, so no rows need changing places.
fn solve(mut rows: [[f64; 7]; 6]) -> Option<[f64; 6]> {
    for i in 0..6 {
        let from = rows[i];
        if from[i].abs() < 1e-300 {
            return None;
        }
        for row in rows.iter_mut().skip(i + 1) {
            let f = row[i] / from[i];
            for (v, a) in row.iter_mut().zip(from).skip(i) {
                *v -= f * a;
            }
        }
    }
    let mut out = [0.0; 6];
    for i in (0..6).rev() {
        let known: f64 = (i + 1..6).map(|c| rows[i][c] * out[c]).sum();
        out[i] = (rows[i][6] - known) / rows[i][i];
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}
