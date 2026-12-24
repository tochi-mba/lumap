//! Planes grown from the flattest places outward, as CAPE does it (Proença and Gao, "Fast
//! Cylinder and Plane Extraction from Depth Cameras for Visual Odometry", 2018): cells join
//! while one plane fits them within what the readings themselves can tell.
use super::cells::{Cells, FITS};
use super::moments::Moments;
use super::readings::NONE;

/// A region of fewer connected cells than this is no face.
pub(super) const LEAST_CELLS: usize = 3;
/// Rounds of growing and fitting; each goes further than the one before.
const ROUNDS: usize = 60;

/// One plane, and the cells on it.
#[derive(Debug, Clone)]
pub(super) struct Piece {
    pub plane: [f64; 3],
    pub sum: Moments,
    pub cells: Vec<usize>,
}

/// Which plane each cell is on.
#[derive(Debug, Clone)]
pub(super) struct Pieces {
    /// The number of each cell's piece, or [`NONE`].
    pub of: Vec<u32>,
    pub all: Vec<Piece>,
}

/// The sums of `ids` together.
pub(super) fn total(cells: &Cells, ids: &[usize]) -> Moments {
    let mut sum = Moments::default();
    for m in ids.iter().filter_map(|&c| cells.all[c].as_ref()) {
        sum.join(m);
    }
    sum
}

/// Groups of cells to start from, the flattest first: squares of three by three, and then of
/// two by two for faces too narrow for those.
fn seeds(cells: &Cells) -> Vec<Vec<usize>> {
    let usable = |c: &usize| cells.all[*c].is_some();
    let mut out = Vec::new();
    for (round, least) in [(0_u8, 5), (1, 4)] {
        for c in (0..cells.all.len()).filter(usable) {
            let group: Vec<usize> = if round == 0 {
                cells.around(c, 1).filter(usable).collect()
            } else if (c + 1) % cells.across == 0 || c + cells.across >= cells.all.len() {
                continue;
            } else {
                [c, c + 1, c + cells.across, c + cells.across + 1]
                    .into_iter()
                    .filter(usable)
                    .collect()
            };
            if group.len() < least {
                continue;
            }
            let sum = total(cells, &group);
            if let Some(plane) = sum.plane() {
                let typical = sum.typical(plane);
                if typical <= FITS / 2.0 {
                    out.push((round, typical, c, group));
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    // The cell a group is about comes first: a seed is spent once that cell is taken.
    out.into_iter()
        .map(|(_, _, c, mut group)| {
            group.retain(|&q| q != c);
            group.insert(0, c);
            group
        })
        .collect()
}

/// The largest connected part of `group`.
fn largest_part(cells: &Cells, group: &[usize], mark: &mut Marks) -> Vec<usize> {
    let inside = mark.fresh();
    for &c in group {
        mark.of[c] = inside;
    }
    let mut best: Vec<usize> = Vec::new();
    for &start in group {
        if mark.of[start] != inside {
            continue;
        }
        mark.of[start] = 0;
        let mut part = vec![start];
        let mut next = 0;
        while let Some(&c) = part.get(next) {
            next += 1;
            for v in cells.beside(c) {
                if mark.of[v] == inside {
                    mark.of[v] = 0;
                    part.push(v);
                }
            }
        }
        if part.len() > best.len() {
            best = part;
        }
    }
    best
}

/// Marks on cells that are all wiped at once by taking a new number.
struct Marks {
    of: Vec<u32>,
    last: u32,
}

impl Marks {
    fn fresh(&mut self) -> u32 {
        self.last += 1;
        self.last
    }
}

/// Grows `group` over the cells nobody has.
fn grow_one(cells: &Cells, of: &[u32], group: Vec<usize>, mark: &mut Marks) -> Option<Vec<usize>> {
    let mut group = group;
    for round in 0..ROUNDS {
        let plane = total(cells, &group).plane()?;
        let fits = |c: usize| {
            cells.all[c]
                .as_ref()
                .is_some_and(|m| m.typical(plane) <= FITS)
        };
        let before = group.len();
        group.retain(|&c| fits(c));
        let kept = group.len();
        let inside = mark.fresh();
        for &c in &group {
            mark.of[c] = inside;
        }
        // A plane known over a wide place can be trusted further out: go more rings at once.
        let mut from = 0;
        for _ in 0..=round / 3 {
            let edge = group[from..].to_vec();
            from = group.len();
            for c in edge {
                for v in cells.beside(c) {
                    if mark.of[v] != inside && of[v] == NONE && fits(v) {
                        mark.of[v] = inside;
                        group.push(v);
                    }
                }
            }
            if group.len() == from {
                break;
            }
        }
        if group.len() < LEAST_CELLS {
            return None;
        }
        if group.len() == kept && kept == before {
            break;
        }
    }
    let part = largest_part(cells, &group, mark);
    (part.len() >= LEAST_CELLS).then_some(part)
}

/// Grows planes until no flat place is left.
pub(super) fn grow(cells: &Cells) -> Pieces {
    let mut out = Pieces {
        of: vec![NONE; cells.all.len()],
        all: Vec::new(),
    };
    let mut mark = Marks {
        of: vec![0; cells.all.len()],
        last: 0,
    };
    for mut group in seeds(cells) {
        if out.of[group[0]] != NONE {
            continue;
        }
        group.retain(|&c| out.of[c] == NONE);
        if group.len() < 4 {
            continue;
        }
        let Some(group) = grow_one(cells, &out.of, group, &mut mark) else {
            continue;
        };
        let sum = total(cells, &group);
        let Some(plane) = sum.plane() else {
            continue;
        };
        for &c in &group {
            out.of[c] = out.all.len() as u32;
        }
        out.all.push(Piece {
            plane,
            sum,
            cells: group,
        });
    }
    out
}
