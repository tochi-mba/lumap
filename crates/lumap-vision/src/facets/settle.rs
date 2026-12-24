//! After growing: every cell goes to the plane that suits it and its neighbours best, planes
//! that say the same thing become one.
use super::cells::Cells;
use super::grow::{total, Piece, Pieces, LEAST_CELLS};
use super::readings::{relief, Readings, NONE};

/// What a cell on no plane costs, in the squares of its misses.
const ALONE: f64 = 6.0;
/// What each border between two cells costs.
const BORDER: f64 = 0.4;
/// Two planes cost nothing to join when their misses grow by less than this.
const NOTHING: f64 = 12.0;
/// The share of the cells the light must stay put on for two planes to be one.
const MOST: f64 = 0.95;
impl Pieces {
    /// Fits every piece to its cells again, and drops and renumbers those with none left.
    pub fn refit(&mut self, cells: &Cells) {
        for p in &mut self.all {
            p.cells.clear();
        }
        for (c, &l) in self.of.iter().enumerate() {
            if l != NONE {
                self.all[l as usize].cells.push(c);
            }
        }
        let mut number = vec![NONE; self.all.len()];
        let mut kept = 0;
        for (i, p) in self.all.iter_mut().enumerate() {
            if p.cells.is_empty() {
                continue;
            }
            number[i] = kept;
            kept += 1;
            p.sum = total(cells, &p.cells);
            if let Some(plane) = p.sum.plane() {
                p.plane = plane;
            }
        }
        self.all.retain(|p| !p.cells.is_empty());
        for l in self.of.iter_mut().filter(|l| **l != NONE) {
            *l = number[*l as usize];
        }
    }

    /// Gives every cell the plane that costs least there, `rounds` times or until nothing moves.
    pub fn settle(&mut self, cells: &Cells, readings: &Readings, rounds: usize) {
        let full = (readings.cell * readings.cell) as f64;
        let mut near: Vec<u32> = Vec::new();
        for _ in 0..rounds {
            let mut moved = false;
            for c in 0..self.of.len() {
                let Some(m) = &cells.all[c] else { continue };
                near.clear();
                near.extend(
                    cells
                        .around(c, 2)
                        .map(|v| self.of[v])
                        .filter(|l| *l != NONE),
                );
                near.sort_unstable();
                near.dedup();
                // A cell that says little leans on its neighbours.
                let heavy = (4.0 * m.worth / full).min(1.0);
                let borders = |l: u32| {
                    let others = cells
                        .beside(c)
                        .filter(|&v| cells.all[v].is_some() && self.of[v] != l);
                    BORDER * others.count() as f64
                };
                let mut best = (ALONE * heavy + borders(NONE), NONE);
                for &l in &near {
                    let off = m.typical(self.all[l as usize].plane).min(1.5 * ALONE);
                    let cost = off * heavy + borders(l);
                    if cost < best.0 - 1e-12 {
                        best = (cost, l);
                    }
                }
                moved |= self.of[c] != best.1;
                self.of[c] = best.1;
            }
            self.refit(cells);
            if !moved {
                break;
            }
        }
    }

    /// Takes away the parts of pieces that are too small to be a face.
    pub fn drop_small(&mut self, cells: &Cells) {
        let mut seen = vec![false; self.of.len()];
        for start in 0..self.of.len() {
            let l = self.of[start];
            if seen[start] || l == NONE {
                continue;
            }
            seen[start] = true;
            let mut part = vec![start];
            let mut next = 0;
            while let Some(&c) = part.get(next) {
                next += 1;
                for v in cells.beside(c) {
                    if !seen[v] && self.of[v] == l {
                        seen[v] = true;
                        part.push(v);
                    }
                }
            }
            if part.len() < LEAST_CELLS {
                for c in part {
                    self.of[c] = NONE;
                }
            }
        }
        self.refit(cells);
    }

    /// Joins planes that are one as far as the light can show. Pieces that touch are joined
    /// first, the smallest to the one it has most border with; then pieces that lie apart, such
    /// as the two doors of one wall, by a stricter measure.
    pub fn join_same(&mut self, cells: &Cells, readings: &Readings) {
        for apart in [false, true] {
            while let Some((a, b)) = self.next_pair(cells, readings, apart) {
                for l in self.of.iter_mut().filter(|l| **l == a as u32) {
                    *l = b as u32;
                }
                self.refit(cells);
            }
        }
    }

    fn next_pair(&self, cells: &Cells, readings: &Readings, apart: bool) -> Option<(usize, usize)> {
        let n = self.all.len();
        let mut touch = vec![0_u32; n * n];
        for (c, &l) in self.of.iter().enumerate().filter(|(_, l)| **l != NONE) {
            for v in cells.around(c, 2).map(|v| self.of[v]) {
                if v != NONE && v != l {
                    touch[l as usize * n + v as usize] += 1;
                }
            }
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| (self.all[i].cells.len(), i));
        for a in order {
            let mut others: Vec<usize> = (0..n)
                .filter(|&b| b != a && (touch[a * n + b] == 0) == apart)
                .collect();
            others.sort_by_key(|&b| {
                let size = self.all[b].cells.len();
                (std::cmp::Reverse((touch[a * n + b], size)), b)
            });
            if let Some(b) = others
                .into_iter()
                .find(|&b| self.is_one(cells, readings, (a, b), apart))
            {
                return Some((a, b));
            }
        }
        None
    }

    /// Whether one plane does for both of a pair.
    fn is_one(
        &self,
        cells: &Cells,
        readings: &Readings,
        (a, b): (usize, usize),
        apart: bool,
    ) -> bool {
        let (p, q) = (&self.all[a], &self.all[b]);
        let sum = p.sum.joined(&q.sum);
        let Some(plane) = sum.plane() else {
            return false;
        };
        let more = sum.miss(plane) - p.sum.miss(p.plane) - q.sum.miss(q.plane);
        if !apart && more < NOTHING {
            return true;
        }
        let near = readings.same * if apart { 0.5 } else { 1.0 };
        stays(cells, readings, p, plane, near) && stays(cells, readings, q, plane, near)
    }
}

/// Whether `plane` moves the light on nearly all cells of `piece` by at most `within` projector
/// pixels.
pub(super) fn stays(
    cells: &Cells,
    readings: &Readings,
    piece: &Piece,
    plane: [f64; 3],
    within: f64,
) -> bool {
    let moved = piece.cells.iter().filter(|&&c| {
        cells.all[c].as_ref().is_some_and(|m| {
            let spot = m.middle();
            let by = relief(plane, spot) - relief(piece.plane, spot);
            by.abs() > within * m.spread() / readings.slack
        })
    });
    moved.count() as f64 <= (1.0 - MOST) * piece.cells.len() as f64
}
