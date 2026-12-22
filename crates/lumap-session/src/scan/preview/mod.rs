//! What the scan sheet draws while a scan runs, worked out from the photos as they are taken.
//! Every pair of stripes the camera photographs halves the uncertainty about where each part
//! of its picture lands in the projector. From that, pair by pair:
//!
//! - the projector's pixel grid as it lies on the real wall (`drape`): the lines between
//!   stripes are where projector columns and rows land in the camera's picture;
//! - the wall as the projector sees it, sharpening like a photograph developing (`develop`);
//! - where any one spot is in the other view, and how exactly it is placed so far (`probe`).
//!
//! The camera's picture is judged in square cells, about 320 across whatever the camera's
//! size, so a pair costs a few milliseconds.

mod develop;
mod drape;
mod probe;

pub use drape::{aim_layers, Drape, Label};
pub use probe::{Run, Spot};

use lumap_vision::graycode::{Axis, GrayCode};
use lumap_vision::{Gray, Rgba};

/// Cells whose white-to-black contrast is under this percentage of the projection's strong
/// contrast (its 90th percentile) are bounced light, left out of the picture.
const BOUNCE: u32 = 50;
/// The camera's picture is about this many cells across.
const ACROSS: u32 = 320;
/// How many cells away a stripe's edge may be for an unsure cell to count as lying on it.
const EDGE: i64 = 2;

/// What one cell has read along one axis of the projector.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Reading {
    /// The stripes read so far, coarsest first, as a Gray-code prefix.
    gray: u32,
    /// How many.
    n: u32,
    /// Stopped: a stripe it could not read.
    done: bool,
}

impl Reading {
    /// Which of `2^n` equal bands of the code the cell is in.
    fn band(self) -> u32 {
        let mut bin = self.gray;
        let mut shift = self.gray >> 1;
        while shift != 0 {
            bin ^= shift;
            shift >>= 1;
        }
        bin
    }

    /// The band at a coarser depth (`k` stripes, at most what was read).
    fn band_at(self, k: u32) -> u32 {
        self.band() >> (self.n - k.min(self.n))
    }

    /// The projector pixels the band covers, from and up to, for a code `full` stripes deep
    /// on a projector `size` pixels along this axis. Empty when the band lies beyond it.
    fn span(self, full: u32, size: u32) -> (u32, u32) {
        let shift = full.saturating_sub(self.n).min(31);
        let from = (u64::from(self.band()) << shift).min(u64::from(size));
        let to = ((u64::from(self.band()) + 1) << shift).min(u64::from(size));
        (from as u32, to as u32)
    }

    fn read(&mut self, bit: bool) {
        self.gray = (self.gray << 1) | u32::from(bit);
        self.n += 1;
    }
}

/// What one cell knows so far.
#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    /// Inside the projection's outline.
    inside: bool,
    /// Lit by the projector itself, not by light bounced around it.
    lit: bool,
    /// Read across the projector.
    x: Reading,
    /// Read down it.
    y: Reading,
    /// Its colour with the projector white.
    rgb: [u8; 3],
}

impl Cell {
    fn reading(&self, axis: Axis) -> Reading {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
        }
    }
}

/// The picture of a scan in progress.
#[derive(Debug, Clone)]
pub struct Preview {
    /// Cells across and down.
    width: u32,
    height: u32,
    /// Projector size in pixels.
    size: (u32, u32),
    /// Stripes a full-resolution code takes, across and down.
    full: (u32, u32),
    cells: Vec<Cell>,
    /// Stripe pairs read so far, across and down.
    pairs: (u32, u32),
    /// The axis of the newest pair.
    newest: Option<Axis>,
}

impl Preview {
    /// A preview over the camera's picture for the projector `code` scans. `footprint` (camera
    /// resolution) is where the projector's light lands, `white` and `black` the camera's
    /// photos of it lit and dark, `colour` the lit photo in colour.
    pub fn new(
        code: &GrayCode,
        footprint: &Gray,
        white: &Gray,
        black: &Gray,
        colour: Option<&Rgba>,
    ) -> Self {
        let step = (footprint.width / ACROSS).max(1);
        let (width, height) = (footprint.width / step, footprint.height / step);
        let centre = |x: u32, y: u32| (x * step + step / 2, y * step + step / 2);
        let contrast = |x: u32, y: u32| {
            let (px, py) = centre(x, y);
            white
                .at(px.into(), py.into())
                .saturating_sub(black.at(px.into(), py.into()))
        };
        let inside = |x: u32, y: u32| {
            let (px, py) = centre(x, y);
            footprint.get(px, py) > 0
        };
        // Light bounced onto the room around the projection follows the stripes too, only
        // dimmer: cells far dimmer than the projection's own brightest stay out of the picture.
        let mut strong: Vec<u8> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .filter(|&(x, y)| inside(x, y))
            .map(|(x, y)| contrast(x, y))
            .collect();
        strong.sort_unstable();
        let floor = strong
            .get(strong.len() * 9 / 10)
            .map_or(0, |&c| (u32::from(c) * BOUNCE / 100) as u8);
        let colour = colour.filter(|c| (c.width, c.height) == (footprint.width, footprint.height));
        let cells = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let inside = inside(x, y);
                let (px, py) = centre(x, y);
                let grey = white.at(px.into(), py.into());
                Cell {
                    inside,
                    lit: inside && contrast(x, y) >= floor,
                    rgb: colour.map_or([grey; 3], |c| mean_colour(c, x * step, y * step, step)),
                    ..Cell::default()
                }
            })
            .collect();
        Self {
            width,
            height,
            size: code.size(),
            full: code.full_bits(),
            cells,
            pairs: (0, 0),
            newest: None,
        }
    }

    /// Takes the colours of a newer lit photo, the size of the first; one of another size is
    /// left out.
    pub fn recolour(&mut self, colour: &Rgba) {
        let step = (colour.width / self.width.max(1)).max(1);
        if (colour.width / step, colour.height / step) != (self.width, self.height) {
            return;
        }
        for y in 0..self.height {
            for x in 0..self.width {
                let i = (y * self.width + x) as usize;
                self.cells[i].rgb = mean_colour(colour, x * step, y * step, step);
            }
        }
    }

    /// Reads one stripe from photos of a pattern and its inverse (camera resolution).
    ///
    /// A cell the stripe's edge runs through is lit about as much by the pattern as by its
    /// inverse and cannot say which side it is on. Either answer is right: the code is a Gray
    /// code, so the two sides differ in this stripe alone and every finer stripe reads the
    /// same on both. Such a cell takes the side it leans to and reads on; only a cell with no
    /// edge beside it (something in the way, too little light) stops.
    pub fn add(&mut self, axis: Axis, pattern: &Gray, inverse: &Gray, white: &Gray, black: &Gray) {
        let step = (white.width / self.width.max(1)).max(1);
        // What each cell still reading saw: the side it leans to, and whether that is clear.
        let mut seen: Vec<Option<(bool, bool)>> = vec![None; self.cells.len()];
        for y in 0..self.height {
            for x in 0..self.width {
                let (px, py) = (x * step + step / 2, y * step + step / 2);
                let i = (y * self.width + x) as usize;
                let cell = &self.cells[i];
                if !cell.lit || cell.reading(axis).done {
                    continue;
                }
                let (a, b) = (
                    pattern.at(px.into(), py.into()),
                    inverse.at(px.into(), py.into()),
                );
                let contrast = white
                    .at(px.into(), py.into())
                    .saturating_sub(black.at(px.into(), py.into()));
                let need = (f64::from(contrast) * 0.3).max(6.0);
                seen[i] = Some((a > b, f64::from(a.abs_diff(b)) >= need));
            }
        }
        // An unsure cell lies on the stripe's edge when cells clearly on either side are near.
        let on_edge = |x: u32, y: u32| {
            let near = |lit: bool| {
                (-EDGE..=EDGE)
                    .flat_map(|dy| (-EDGE..=EDGE).map(move |dx| (dx, dy)))
                    .any(|(dx, dy)| {
                        let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                        nx >= 0
                            && ny >= 0
                            && nx < i64::from(self.width)
                            && ny < i64::from(self.height)
                            && seen[(ny * i64::from(self.width) + nx) as usize] == Some((lit, true))
                    })
            };
            near(true) && near(false)
        };
        let read: Vec<Option<bool>> = (0..self.height)
            .flat_map(|y| (0..self.width).map(move |x| (x, y)))
            .map(|(x, y)| match seen[(y * self.width + x) as usize] {
                Some((bit, clear)) => (clear || on_edge(x, y)).then_some(bit),
                None => None,
            })
            .collect();
        for ((cell, seen), read) in self.cells.iter_mut().zip(&seen).zip(read) {
            if seen.is_none() {
                continue;
            }
            let reading = match axis {
                Axis::X => &mut cell.x,
                Axis::Y => &mut cell.y,
            };
            match read {
                Some(bit) => reading.read(bit),
                None => reading.done = true,
            }
        }
        match axis {
            Axis::X => self.pairs.0 += 1,
            Axis::Y => self.pairs.1 += 1,
        }
        self.newest = Some(axis);
    }

    /// Stripe pairs read so far, across and down.
    pub fn pairs(&self) -> (u32, u32) {
        self.pairs
    }

    /// Cells across and down the camera's picture.
    pub fn cells(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The projector's size in pixels.
    pub fn projector(&self) -> (u32, u32) {
        self.size
    }

    fn cell(&self, x: u32, y: u32) -> &Cell {
        &self.cells[(y * self.width + x) as usize]
    }

    /// The cell at `(x, y)`, when that is inside the picture.
    fn get(&self, x: i64, y: i64) -> Option<&Cell> {
        (x >= 0 && y >= 0 && x < i64::from(self.width) && y < i64::from(self.height))
            .then(|| self.cell(x as u32, y as u32))
    }

    fn pairs_on(&self, axis: Axis) -> u32 {
        match axis {
            Axis::X => self.pairs.0,
            Axis::Y => self.pairs.1,
        }
    }

    fn full_on(&self, axis: Axis) -> u32 {
        match axis {
            Axis::X => self.full.0,
            Axis::Y => self.full.1,
        }
    }
}

/// The mean colour of a `step`-sized square of `image` from `(x0, y0)`.
fn mean_colour(image: &Rgba, x0: u32, y0: u32, step: u32) -> [u8; 3] {
    let mut sum = [0u32; 3];
    let mut n = 0u32;
    for y in y0..(y0 + step).min(image.height) {
        for x in x0..(x0 + step).min(image.width) {
            let p = image.get(x, y);
            for (total, v) in sum.iter_mut().zip(p) {
                *total += u32::from(v);
            }
            n += 1;
        }
    }
    sum.map(|total| (total / n.max(1)) as u8)
}

#[cfg(test)]
mod tests;
