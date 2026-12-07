//! Where one spot is in the other view, and how exactly the scan has placed things so far.
//! The scan is a map between two pictures (the camera's and the projector's); pointing at a
//! spot in one and seeing where it is in the other shows what that map is, and the box it
//! lands in shrinks with every stripe pair.

use super::Preview;
use lumap_vision::graycode::Axis;

/// A spot of the camera's picture, as far as it is placed in the projector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    /// The projector columns it lies within: from, and up to.
    pub x: (u32, u32),
    /// The rows.
    pub y: (u32, u32),
}

/// A run of cells in one row of the camera's picture: the row, from, and up to.
pub type Run = (u32, u32, u32);

impl Preview {
    /// Where the spot at `(u, v)` (shares of the camera picture's width and height) lies in
    /// the projector. `None` off the projection, or before it has read a stripe.
    pub fn in_projector(&self, u: f32, v: f32) -> Option<Spot> {
        let x = (u.clamp(0.0, 1.0) * self.width as f32) as u32;
        let y = (v.clamp(0.0, 1.0) * self.height as f32) as u32;
        let cell = self.get(
            i64::from(x.min(self.width.saturating_sub(1))),
            i64::from(y.min(self.height.saturating_sub(1))),
        )?;
        (cell.lit && cell.x.n + cell.y.n > 0).then(|| Spot {
            x: cell.x.span(self.full.0, self.size.0),
            y: cell.y.span(self.full.1, self.size.1),
        })
    }

    /// The cells of the camera's picture that may show projector pixel `(px, py)`, as runs
    /// along each row.
    pub fn in_camera(&self, px: u32, py: u32) -> Vec<Run> {
        let holds = |span: (u32, u32), p: u32| span.0 <= p && p < span.1;
        let mut runs: Vec<Run> = Vec::new();
        for y in 0..self.height {
            let mut open: Option<u32> = None;
            for x in 0..=self.width {
                let here = x < self.width && {
                    let c = self.cell(x, y);
                    c.lit
                        && c.x.n + c.y.n > 0
                        && holds(c.x.span(self.full.0, self.size.0), px)
                        && holds(c.y.span(self.full.1, self.size.1), py)
                };
                match (open, here) {
                    (None, true) => open = Some(x),
                    (Some(from), false) => {
                        runs.push((y, from, x));
                        open = None;
                    }
                    _ => {}
                }
            }
        }
        runs
    }

    /// How exactly a typical part of the projection is placed so far: give or take this many
    /// projector pixels across, and down. The median over what was really read, so it stops
    /// getting better where the camera can no longer tell the stripes apart. `None` when the
    /// projector lights nothing.
    pub fn precision(&self) -> Option<(f64, f64)> {
        let along = |axis: Axis| {
            let (full, size) = match axis {
                Axis::X => (self.full.0, self.size.0),
                Axis::Y => (self.full.1, self.size.1),
            };
            let mut halves: Vec<u32> = self
                .cells
                .iter()
                .filter(|c| c.lit)
                .map(|c| c.reading(axis).span(full, size))
                .filter(|(from, to)| to > from)
                .map(|(from, to)| to - from)
                .collect();
            halves.sort_unstable();
            halves.get(halves.len() / 2).map(|&w| f64::from(w) / 2.0)
        };
        Some((along(Axis::X)?, along(Axis::Y)?))
    }
}
