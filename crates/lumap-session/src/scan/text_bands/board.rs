//! One thing laid out in cells, and the biggest clear rectangle among them.

use super::room::{Plane, Room};
use super::things::Thing;
use lumap_core::companion::CellState;
use lumap_core::geom::{Homography, Vec2};
use lumap_core::mask::Mask;

/// Cells along a thing's longer side.
const ACROSS: f64 = 96.0;
/// The fewest cells along its shorter side.
const LEAST_ACROSS: f64 = 8.0;
/// A place keeps this share of the picture's shorter side clear of every edge and hole.
const MARGIN: f64 = 0.01;
/// It keeps at least this many projector pixels clear.
const LEAST_MARGIN: f64 = 4.0;
/// A line of text needs this many times its height across: a clock of five figures.
const WIDE: f64 = 2.5;

/// What one cell of a thing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cell {
    /// Text may go here.
    Clear,
    /// Too little of the projector's light arrives.
    Dim,
    /// The picture is too soft.
    Blurred,
    /// Not read, or off the thing's plane.
    Off,
    /// Not on the thing, or taken.
    Out,
}

/// A rectangle of cells: the first column and row, and the ones after the last.
pub(super) type Rect = [usize; 4];

/// One thing in cells.
pub(super) struct Board {
    /// The unit square to the thing's frame in projector pixels.
    to_picture: Homography,
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
    /// The middle of each cell in projector pixels.
    at: Vec<Vec2>,
    /// How well each cell reads.
    value: Vec<f64>,
    /// How many cells a place stays off everything that is not clear.
    margin: usize,
}

impl Board {
    /// `thing` in cells. `None` when it is too thin to hold any.
    pub fn new(
        room: &Room<'_>,
        thing: &Thing<'_>,
        plane: &Plane,
        frame: [Vec2; 4],
        standing: &[Mask],
    ) -> Option<Self> {
        let to_picture = Homography::unit_square_to(frame).ok()?;
        let [top, right, bottom, left] = sides(&frame);
        let longest = top.max(right).max(bottom).max(left);
        if !longest.is_finite() || longest < 1.0 {
            return None;
        }
        let count = |side: f64| {
            (side * ACROSS / longest)
                .round()
                .clamp(LEAST_ACROSS, ACROSS)
        };
        let (across, down) = (count(top.max(bottom)), count(left.max(right)));
        // Where the thing leans away its cells are smallest: the margin holds there too.
        let least = (top.min(bottom) / across).min(left.min(right) / down);
        if least < 1e-3 {
            return None;
        }
        let size = room.size();
        let keep = (size.x.min(size.y) * MARGIN).max(LEAST_MARGIN);
        let (cols, rows) = (across as usize, down as usize);
        let mut board = Self {
            to_picture,
            cols,
            rows,
            cells: Vec::with_capacity(cols * rows),
            at: Vec::with_capacity(cols * rows),
            value: Vec::with_capacity(cols * rows),
            margin: (keep / least).ceil() as usize,
        };
        for y in 0..rows {
            for x in 0..cols {
                let uv = Vec2::new((x as f64 + 0.5) / across, (y as f64 + 0.5) / down);
                let at = board.to_picture.map(uv).filter(|p| p.is_finite())?;
                let clear = !standing.iter().any(|s| s.contains(at));
                board.cells.push(if clear {
                    look(room, thing, plane, at)
                } else {
                    Cell::Out
                });
                board.at.push(at);
                board.value.push(room.at(at).value);
            }
        }
        board.close_specks();
        Some(board)
    }

    /// A single cell that misread, with clear ones all but one of the way round, is clear: one
    /// speck of the scan is no hole in a wall.
    fn close_specks(&mut self) {
        let clear = |x: usize, y: usize| self.cells[y * self.cols + x] == Cell::Clear;
        let mut specks = Vec::new();
        for y in 1..self.rows.saturating_sub(1) {
            for x in 1..self.cols.saturating_sub(1) {
                let i = y * self.cols + x;
                if self.cells[i] != Cell::Off {
                    continue;
                }
                let round = (y - 1..=y + 1)
                    .flat_map(|v| (x - 1..=x + 1).map(move |u| (u, v)))
                    .filter(|&(u, v)| clear(u, v))
                    .count();
                if round >= 7 {
                    specks.push(i);
                }
            }
        }
        for i in specks {
            self.cells[i] = Cell::Clear;
        }
    }

    /// Takes what lies under `place` out of it.
    pub fn take(&mut self, place: &Mask) {
        for (cell, at) in self.cells.iter_mut().zip(&self.at) {
            if place.contains(*at) {
                *cell = Cell::Out;
            }
        }
    }

    /// How well the best clear cell reads.
    pub fn best_value(&self) -> f64 {
        self.cells
            .iter()
            .zip(&self.value)
            .filter(|(c, _)| **c == Cell::Clear)
            .fold(0.0, |best, (_, v)| v.max(best))
    }

    /// The largest rectangle of cells that `allowed` lets in and that read at least `value`,
    /// its margin kept, that holds text `height` projector pixels high.
    pub fn largest(&self, allowed: &[Cell], value: f64, height: f64) -> Option<Rect> {
        let open = self.with_margin(allowed, value);
        let mut tall = vec![0usize; self.cols];
        let mut best: Option<(Rect, usize)> = None;
        // The usual sweep: down the rows, how far up each column is open, and for each run of
        // columns the widest rectangle that high.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for y in 0..self.rows {
            for (x, t) in tall.iter_mut().enumerate() {
                *t = if open[y * self.cols + x] { *t + 1 } else { 0 };
            }
            runs.clear();
            for x in 0..=self.cols {
                let now = tall.get(x).copied().unwrap_or(0);
                let mut start = x;
                while let Some(&(from, high)) = runs.last() {
                    if high <= now {
                        break;
                    }
                    runs.pop();
                    start = from;
                    let area = high * (x - from);
                    let rect = [from, y + 1 - high, x, y + 1];
                    if best.is_none_or(|(_, a)| area > a) && self.text_height(rect) >= height {
                        best = Some((rect, area));
                    }
                }
                if now > 0 && runs.last().is_none_or(|&(_, high)| high < now) {
                    runs.push((start, now));
                }
            }
        }
        best.map(|(rect, _)| rect)
    }

    /// The cells every cell within the margin of which is let in.
    fn with_margin(&self, allowed: &[Cell], value: f64) -> Vec<bool> {
        // How many cells above and left of each corner are let in.
        let wide = self.cols + 1;
        let mut sum = vec![0usize; wide * (self.rows + 1)];
        for y in 0..self.rows {
            for x in 0..self.cols {
                let i = y * self.cols + x;
                let ok = allowed.contains(&self.cells[i]) && self.value[i] >= value;
                sum[(y + 1) * wide + x + 1] =
                    usize::from(ok) + sum[y * wide + x + 1] + sum[(y + 1) * wide + x]
                        - sum[y * wide + x];
            }
        }
        let m = self.margin;
        let whole = (2 * m + 1) * (2 * m + 1);
        let mut open = vec![false; self.cols * self.rows];
        for y in m..self.rows.saturating_sub(m) {
            for x in m..self.cols.saturating_sub(m) {
                let (x0, y0, x1, y1) = (x - m, y - m, x + m + 1, y + m + 1);
                let inside = sum[y1 * wide + x1] + sum[y0 * wide + x0]
                    - sum[y0 * wide + x1]
                    - sum[y1 * wide + x0];
                open[y * self.cols + x] = inside == whole;
            }
        }
        open
    }

    /// The four corners of `rect` in projector pixels, `None` when they run off to infinity.
    pub fn corners(&self, rect: Rect) -> Option<[Vec2; 4]> {
        let [x0, y0, x1, y1] = self.shares(rect);
        let mut out = [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ];
        for c in &mut out {
            *c = self.to_picture.map(*c).filter(|p| p.is_finite())?;
        }
        Some(out)
    }

    /// `rect` in shares of the thing's frame: left, top, right, bottom.
    pub fn shares(&self, rect: Rect) -> [f64; 4] {
        let (w, h) = (self.cols as f64, self.rows as f64);
        [
            rect[0] as f64 / w,
            rect[1] as f64 / h,
            rect[2] as f64 / w,
            rect[3] as f64 / h,
        ]
    }

    /// How high a line of text fits in `rect`, projector pixels.
    pub fn text_height(&self, rect: Rect) -> f64 {
        self.corners(rect).map_or(0.0, |c| text_height(&c))
    }

    /// The middles of the cells of `rect`, in projector pixels.
    pub fn middles(&self, rect: Rect) -> impl Iterator<Item = Vec2> + '_ {
        let [x0, y0, x1, y1] = rect;
        (y0..y1).flat_map(move |y| (x0..x1).map(move |x| self.at[y * self.cols + x]))
    }
}

/// How high a line of text fits between four corners, projector pixels.
pub(super) fn text_height(corners: &[Vec2; 4]) -> f64 {
    let [top, right, bottom, left] = sides(corners);
    left.min(right).min(top.min(bottom) / WIDE)
}

/// The lengths of the top, right, bottom and left sides.
pub(super) fn sides(c: &[Vec2; 4]) -> [f64; 4] {
    std::array::from_fn(|i| c[i].distance(c[(i + 1) % 4]))
}

/// What the thing is at projector point `at`.
fn look(room: &Room<'_>, thing: &Thing<'_>, plane: &Plane, at: Vec2) -> Cell {
    let size = room.size();
    let inside = at.x >= 0.0 && at.y >= 0.0 && at.x < size.x && at.y < size.y;
    if !inside || !thing.outline.contains(at) || !thing.shows(at, size) {
        return Cell::Out;
    }
    // The owner's own surface says light belongs there, whatever the scan takes it for.
    if thing.surface.is_none() && room.cluttered(at) {
        return Cell::Out;
    }
    if !room
        .read(at)
        .is_some_and(|camera| room.on_plane(plane, at, camera))
    {
        return Cell::Off;
    }
    match room.at(at).state {
        CellState::Clear => Cell::Clear,
        CellState::AutoBlur => Cell::Blurred,
        CellState::AutoShadow => Cell::Dim,
        CellState::AutoClutter | CellState::Unmapped | CellState::UserDeadZone => Cell::Out,
    }
}
