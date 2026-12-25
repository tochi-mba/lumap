//! Where a hand that is missing is looked for: one piece of the picture at a time.
//!
//! The palm finder is shown 192 pixels across, so a hand across the room is only found in a piece
//! of the full-size picture. Looking at every piece of every picture would cost many times what
//! following a hand does, so each picture gets one: first where something moved, then where
//! somebody is known to stand, and in between the whole picture and the rest of it in turn, so
//! that nowhere is left out. What is black in the picture hands are looked for in is the
//! projector's own light, taken out; a piece with nothing else in it is not looked at.

#![allow(clippy::struct_field_names)]
use crate::hand_track::Cut;
use crate::{Gray, Rgba};

/// A piece of the picture is its longer side divided by this: a hand a tenth of a piece long is
/// found, so one a thirtieth of the picture is...
const PIECES_ACROSS: f32 = 3.0;
/// ...but no less than the palm finder's own picture: smaller pieces show it nothing more.
const SMALLEST_PIECE: f32 = 192.0;
/// From one piece to the next, in pieces: a hand on the edge of one is whole in the other.
const PIECE_STEP: f32 = 0.7;
/// Cells along the longer side of the picture that everything here is measured in.
const CELLS: u32 = 32;
/// A cell whose brightness changes by less than this many levels has not moved.
const STILL: f32 = 3.0;
/// How much of a movement is left in the next picture.
const FADES: f32 = 0.8;
/// A cell whose brightness spreads by this many levels is as full of things as any.
const DETAILED: f32 = 24.0;
/// How much sooner than a bare one a piece full of things has its turn.
const DETAIL_COUNTS: f32 = 2.0;

/// Why a piece is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// Something moved there.
    Moved,
    /// Somebody is there.
    People,
    /// It is its turn.
    Turn,
}

/// A piece of the picture palms are looked for in, and for how many looks it has waited.
#[derive(Debug, Clone, Copy)]
struct Piece {
    cut: Cut,
    waited: u16,
    /// It is the whole picture, for hands near by.
    whole: bool,
}

/// The pieces of one camera's picture, and whose turn it is.
#[derive(Debug, Default)]
pub(crate) struct Places {
    pieces: Vec<Piece>,
    turn: usize,
}

impl Places {
    /// For pictures of `size`.
    pub(crate) fn new(size: (u32, u32)) -> Self {
        let whole = Piece {
            cut: Cut::whole(size),
            // The first to be looked at: most hands are near.
            waited: 1,
            whole: true,
        };
        let mut pieces = vec![whole];
        pieces.extend(cuts(size).into_iter().map(|cut| Piece {
            cut,
            waited: 0,
            whole: false,
        }));
        Self { pieces, turn: 0 }
    }

    /// The piece to look at now. `cells` says what is where, and `known` are the hands that are
    /// followed already: what moves there is no news. `None` when there is nothing to look at.
    pub(crate) fn next(&mut self, cells: &Cells, known: &[Cut]) -> Option<Cut> {
        for piece in &mut self.pieces {
            piece.waited = piece.waited.saturating_add(1);
        }
        self.turn = self.turn.wrapping_add(1);
        let order: &[By] = match self.turn % 4 {
            1 => &[By::Moved, By::People, By::Turn],
            3 => &[By::People, By::Moved, By::Turn],
            _ => &[By::Turn],
        };
        let at = order.iter().find_map(|by| self.best(*by, cells, known))?;
        let piece = &mut self.pieces[at];
        piece.waited = 0;
        Some(piece.cut)
    }

    /// The piece that should be looked at first, going `by`.
    fn best(&self, by: By, cells: &Cells, known: &[Cut]) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (i, piece) in self.pieces.iter().enumerate() {
            if by != By::Turn && piece.whole {
                continue;
            }
            let due = match by {
                By::Moved => cells.moved(&piece.cut, known),
                By::People => cells.people(&piece.cut, known),
                By::Turn if piece.whole => cells.whole_worth(),
                By::Turn => cells.worth(&piece.cut),
            } * f32::from(piece.waited);
            if due > 0.0 && best.is_none_or(|(most, _)| due > most) {
                best = Some((due, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// How many pieces there are, the whole picture among them.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.pieces.len()
    }
}

/// The pieces a picture of `size` is looked through in, overlapping. None for a picture so
/// small that they would show no more than the whole does.
pub(crate) fn cuts(size: (u32, u32)) -> Vec<Cut> {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let side = (w.max(h) / PIECES_ACROSS).max(SMALLEST_PIECE);
    if side >= w.max(h) {
        return Vec::new();
    }
    let middles = |long: f32| -> Vec<f32> {
        let spare = long - side;
        if spare <= 0.0 {
            return vec![long / 2.0];
        }
        let steps = (spare / (PIECE_STEP * side)).ceil().max(1.0);
        (0..=steps as u16)
            .map(|i| side / 2.0 + spare * f32::from(i) / steps)
            .collect()
    };
    let across = middles(w);
    middles(h)
        .iter()
        .flat_map(|y| across.iter().map(move |x| Cut::square([*x, *y], side)))
        .collect()
}

/// One cell of the picture.
#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    /// How bright it is.
    mean: f32,
    /// By how many levels more than [`STILL`] that changed since the picture before.
    change: f32,
    /// The same over the last few pictures: not every one of them is looked at.
    moved: f32,
    /// How much its brightness spreads, 0 to 1.
    detail: f32,
    /// How much of it is somebody, 0 to 1.
    people: f32,
    /// It holds anything but black.
    lit: bool,
}

/// What is known of each part of the newest picture, in coarse cells.
#[derive(Debug, Default)]
pub(crate) struct Cells {
    /// Pixels along a cell's side, and cells in a row.
    side: u32,
    row: usize,
    cells: Vec<Cell>,
}

impl Cells {
    /// Takes the next picture hands are looked for in.
    pub(crate) fn notice(&mut self, picture: &Rgba) {
        let (w, h) = (picture.width, picture.height);
        let side = w.max(h).div_ceil(CELLS).max(1);
        let row = w.div_ceil(side) as usize;
        let count = row * h.div_ceil(side) as usize;
        // The number, the sum and the sum of squares of the places read in each cell.
        let mut sums = vec![(0.0f32, 0.0f32, 0.0f32); count];
        // Eight places along a cell are plenty.
        let step = (side / 8).max(1) as usize;
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let [r, g, b, _] = picture.get(x, y);
                let v = (f32::from(r) + f32::from(g) + f32::from(b)) / 3.0;
                let sum = &mut sums[(y / side) as usize * row + (x / side) as usize];
                *sum = (sum.0 + 1.0, sum.1 + v, sum.2 + v * v);
            }
        }
        let same = self.row == row && self.side == side && self.cells.len() == count;
        let mut now: Vec<Cell> = sums
            .iter()
            .map(|(n, sum, squares)| {
                let mean = sum / n.max(1.0);
                let spread = (squares / n.max(1.0) - mean * mean).max(0.0).sqrt();
                Cell {
                    mean,
                    detail: (spread / DETAILED).min(1.0),
                    lit: *sum > 0.0,
                    ..Cell::default()
                }
            })
            .collect();
        if same {
            let by = |i: usize| now[i].mean - self.cells[i].mean;
            // What the whole picture does together is the camera's exposure.
            let (sum, lit_both) = now
                .iter()
                .zip(&self.cells)
                .filter(|(n, b)| n.lit && b.lit)
                .fold((0.0f32, 0usize), |(s, k), (n, b)| {
                    (s + n.mean - b.mean, k + 1)
                });
            let all = if lit_both > 0 {
                sum / lit_both as f32
            } else {
                0.0
            };
            let change: Vec<f32> = (0..count)
                .map(|i| {
                    if now[i].lit {
                        ((by(i) - all).abs() - STILL).max(0.0)
                    } else {
                        0.0
                    }
                })
                .collect();
            for (cell, change) in now.iter_mut().zip(change) {
                cell.change = change;
                cell.moved = change;
            }
        }
        if same {
            for (cell, before) in now.iter_mut().zip(&self.cells) {
                let left = before.moved * FADES;
                cell.moved = cell.moved.max(if left < 0.5 { 0.0 } else { left });
            }
        }
        (self.side, self.row, self.cells) = (side, row, now);
    }

    /// Takes where people, or their shadows, are in the same picture: anything but black in
    /// `mask`. Several masks add up.
    pub(crate) fn see_people(&mut self, mask: &Gray) {
        let (w, h) = (mask.width as usize, mask.height as usize);
        let side = self.side as usize;
        if side == 0 || self.row != w.div_ceil(side) || mask.data.len() < w * h {
            return;
        }
        let step = (side / 8).max(1);
        let each = (side.div_ceil(step) * side.div_ceil(step)) as f32;
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let cell = self.cells.get_mut((y / side) * self.row + x / side);
                if let Some(cell) = cell.filter(|_| mask.data[y * w + x] > 127) {
                    cell.people = (cell.people + 1.0 / each).min(1.0);
                }
            }
        }
    }

    /// Whether anything moved since the picture before. True while no picture was taken in.
    pub(crate) fn stirs(&self) -> bool {
        self.cells.is_empty() || self.cells.iter().any(|c| c.change > 0.0)
    }

    /// The cells whose middle is in `cut`.
    fn within(&self, cut: &Cut) -> impl Iterator<Item = ([f32; 2], &Cell)> {
        let cut = *cut;
        self.cells
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                let at = [i % self.row, i / self.row].map(|v| (v as f32 + 0.5) * self.side as f32);
                (at, cell)
            })
            .filter(move |(at, _)| cut.holds(*at))
    }

    /// How much `of` there is in `cut`, leaving out what is in any of `known`.
    fn news(&self, cut: &Cut, known: &[Cut], of: impl Fn(&Cell) -> f32) -> f32 {
        self.within(cut)
            .filter(|(at, _)| !known.iter().any(|k| k.holds(*at)))
            .map(|(_, cell)| of(cell))
            .sum()
    }

    fn moved(&self, cut: &Cut, known: &[Cut]) -> f32 {
        self.news(cut, known, |c| if c.lit { c.moved } else { 0.0 })
    }

    fn people(&self, cut: &Cut, known: &[Cut]) -> f32 {
        self.news(cut, known, |c| if c.lit { c.people } else { 0.0 })
    }

    /// What [`Cells::worth`] is for the whole picture: its turn comes as soon as any.
    fn whole_worth(&self) -> f32 {
        if self.cells.is_empty() {
            1.0
        } else if self.cells.iter().any(|c| c.lit) {
            1.0 + DETAIL_COUNTS
        } else {
            0.0
        }
    }

    /// How much sooner than a bare piece `cut` has its turn; 0 when there is nothing in it.
    fn worth(&self, cut: &Cut) -> f32 {
        if self.cells.is_empty() {
            return 1.0;
        }
        let mut worth = 0.0f32;
        for (_, cell) in self.within(cut).filter(|(_, c)| c.lit) {
            worth = worth.max(1.0 + DETAIL_COUNTS * cell.detail);
        }
        worth
    }
}

#[cfg(test)]
#[path = "hand_places_tests.rs"]
mod tests;
