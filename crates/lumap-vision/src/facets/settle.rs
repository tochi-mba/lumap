//! After growing: every cell goes to the plane that suits it and its neighbours best, planes
//! that say the same thing become one, and pieces of one bent sheet are told from flat faces.
use super::cells::Cells;
use super::grow::{total, Pieces, LEAST_CELLS};
use super::moments::Moments;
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
    fn refit(&mut self, cells: &Cells) {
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
        // How far the shared plane moves the light on each cell, in projector pixels.
        let stays = |within: f64| {
            [p, q].iter().all(|piece| {
                let moved = piece.cells.iter().filter(|&&c| {
                    cells.all[c].as_ref().is_some_and(|m| {
                        let spot = m.middle();
                        let was = relief(piece.plane, spot);
                        let is = relief(plane, spot);
                        (is - was).abs() > within * m.spread() / readings.slack
                    })
                });
                moved.count() as f64 <= (1.0 - MOST) * piece.cells.len() as f64
            })
        };
        let near = readings.same * if apart { 0.5 } else { 1.0 };
        if stays(near) {
            return true;
        }
        // One wall can come out a little bent by what the lens fit leaves over.
        !apart
            && stays(3.0 * readings.same)
            && is_sheet(cells, readings, plane, &[&p.cells, &q.cells])
    }

    /// Which pieces are parts of something bent: touching ones that one bent sheet explains and
    /// one plane does not. Every piece gets the number of the first of its group, `None` for a
    /// flat one.
    pub fn bent(&self, cells: &Cells, readings: &Readings) -> Vec<Option<usize>> {
        let n = self.all.len();
        let mut touching = Vec::new();
        for (c, &l) in self.of.iter().enumerate().filter(|(_, l)| **l != NONE) {
            for v in cells.beside(c).map(|v| self.of[v]) {
                if v != NONE && v > l {
                    touching.push((l as usize, v as usize));
                }
            }
        }
        touching.sort_unstable();
        touching.dedup();
        let mut group: Vec<usize> = (0..n).collect();
        for (a, b) in touching {
            let (p, q) = (&self.all[a], &self.all[b]);
            let sheet = p
                .sum
                .joined(&q.sum)
                .plane()
                .is_some_and(|plane| is_sheet(cells, readings, plane, &[&p.cells, &q.cells]));
            if sheet {
                let (from, to) = (group[a].max(group[b]), group[a].min(group[b]));
                for g in group.iter_mut().filter(|g| **g == from) {
                    *g = to;
                }
            }
        }
        (0..n)
            .map(|i| {
                let many = group.iter().filter(|g| **g == group[i]).count() > 1;
                many.then_some(group[i])
            })
            .collect()
    }
}

/// Whether the cells lie on one gently bent sheet that explains what `plane`, the best through
/// them, leaves over. Two flat faces that meet do not: no smooth sheet follows a crease.
fn is_sheet(cells: &Cells, readings: &Readings, plane: [f64; 3], parts: &[&Vec<usize>]) -> bool {
    let points: Vec<[f64; 3]> = parts
        .iter()
        .flat_map(|p| p.iter())
        .filter_map(|&c| cells.all[c].as_ref())
        .map(|m: &Moments| {
            let spot = m.middle();
            let px = m.off(plane) * readings.slack / m.spread().max(1e-300);
            [spot.x, spot.y, px]
        })
        .collect();
    let n = points.len() as f64;
    let Some(sheet) = Sheet::through(&points) else {
        return false;
    };
    let flat = points.iter().map(|p| p[2] * p[2]).sum::<f64>() / n;
    let bent = points.iter().map(|p| sheet.off(*p).powi(2)).sum::<f64>() / n;
    bent.sqrt() <= 0.12 * flat.sqrt() + 0.15 * readings.slack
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
