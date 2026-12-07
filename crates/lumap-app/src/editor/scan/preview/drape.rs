//! The projector's pixel grid as it lies on the real wall, in the camera's picture. Where two
//! neighbouring cells read different stripes, a boundary between projector columns (or rows)
//! runs between them: drawn, those boundaries are the projector's own grid bending over the
//! room. The first stripe pair draws one line down the middle of the projection, the next two
//! more, and so on, each line exactly where the camera just saw a stripe's edge.

use super::{Cell, Preview};
use lumap_vision::graycode::Axis;
use lumap_vision::{Gray, Rgba};
use std::collections::BTreeMap;

/// Lines are drawn down to this many halvings: 32 bands an axis. Finer ones would touch.
const FINEST: u32 = 5;
/// How strongly a line shows, coarsest first.
const STRENGTH: [u8; FINEST as usize] = [255, 232, 200, 164, 128];
/// A cell that read fewer stripes than this along an axis is not placed at all: the decoder's
/// own rule.
const PLACED: u32 = 3;
/// How strongly the newest pair's stripes show in its flash.
const STRIPE: u8 = 56;
/// The soft fill a cell gains for each stripe read beyond the drawn lines, and its most.
const LOCK_STEP: u32 = 9;
const LOCK_MOST: u32 = 96;
/// Lines this coarse carry their pixel number: the middle and the quarters.
const LABELLED: u32 = 2;

/// A projector pixel number to write beside a grid line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Label {
    /// Where the line starts, as shares of the camera picture's width and height.
    pub at: (f32, f32),
    /// The projector column (a line across) or row (a line down) the line is.
    pub pixel: u32,
    /// Which of the two.
    pub axis: Axis,
}

/// Layers over the camera's picture, one pixel a cell: white with alpha, for the sheet to tint.
#[derive(Debug, Clone, PartialEq)]
pub struct Drape {
    /// The grid: the projection's outline, the lines between stripes read so far (coarse ones
    /// stronger), and a soft fill that deepens as cells are placed more finely than the lines.
    pub grid: Rgba,
    /// What the newest stripe pair added: its lines, and faintly its stripes as they were read.
    pub fresh: Rgba,
    /// The room outside the projection, to dim it.
    pub room: Rgba,
    /// Inside the projection but not read: too dim, or the stripes stopped early. Hatched.
    pub unread: Rgba,
    /// Pixel numbers for the coarsest lines.
    pub labels: Vec<Label>,
}

/// A grid line through a cell: how coarse (1 is the coarsest, 0 none) and which projector
/// pixel it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Line {
    level: u32,
    pixel: u32,
}

const MASK: [u8; 4] = [255; 4];

fn mask(alpha: u32) -> [u8; 4] {
    [255, 255, 255, alpha.min(255) as u8]
}

impl Preview {
    /// The layers as they stand.
    pub fn drape(&self) -> Drape {
        let (w, h) = (self.width, self.height);
        let across = self.lines(Axis::X);
        let down = self.lines(Axis::Y);
        let newest = self.newest.map(|axis| (axis, self.pairs_on(axis)));
        let mut drape = Drape {
            grid: Rgba::new(w, h),
            fresh: Rgba::new(w, h),
            room: Rgba::new(w, h),
            unread: Rgba::new(w, h),
            labels: self.labels(Axis::X, &across),
        };
        drape.labels.extend(self.labels(Axis::Y, &down));
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let cell = self.cell(x, y);
                if !cell.inside {
                    drape.room.set(x, y, MASK);
                    continue;
                }
                let level = [across[i].level, down[i].level]
                    .into_iter()
                    .filter(|&l| l > 0)
                    .min();
                let line = level.map_or(0, |l| u32::from(STRENGTH[l as usize - 1]));
                let edge = if self.on_outline(x, y) { 255 } else { 0 };
                let alpha = line.max(edge).max(lock(cell));
                if alpha > 0 {
                    drape.grid.set(x, y, mask(alpha));
                }
                if self.is_unread(cell) {
                    // A hatch: every third diagonal strong, the rest a wash.
                    let strong = (x + y).is_multiple_of(3);
                    drape.unread.set(x, y, mask(if strong { 210 } else { 60 }));
                }
                if let Some((axis, n)) = newest {
                    let on = match axis {
                        Axis::X => across[i],
                        Axis::Y => down[i],
                    };
                    let reading = cell.reading(axis);
                    if on.level == n {
                        drape.fresh.set(x, y, MASK);
                    } else if cell.lit && reading.n == n && reading.gray & 1 == 1 {
                        drape.fresh.set(x, y, mask(u32::from(STRIPE)));
                    }
                }
            }
        }
        drape
    }

    /// Inside the projection with the room (not the picture's edge) right beside it.
    fn on_outline(&self, x: u32, y: u32) -> bool {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(|(dx, dy)| {
                self.get(i64::from(x) + dx, i64::from(y) + dy)
                    .is_some_and(|c| !c.inside)
            })
    }

    /// Inside the projection but not placed: too dim to read at all, or stopped within the
    /// first few stripes of an axis that has shown that many.
    fn is_unread(&self, cell: &Cell) -> bool {
        if !cell.lit {
            return true;
        }
        [Axis::X, Axis::Y].into_iter().any(|axis| {
            let r = cell.reading(axis);
            self.pairs_on(axis) >= PLACED && r.done && r.n < PLACED
        })
    }

    /// Each cell's band along `axis` at the depth lines are drawn to, with its depth; lone
    /// misreads take their neighbours' band so they do not draw a ring of their own.
    fn bands(&self, axis: Axis) -> Vec<Option<(u32, u32)>> {
        let raw: Vec<Option<(u32, u32)>> = self
            .cells
            .iter()
            .map(|c| {
                let r = c.reading(axis);
                let k = r.n.min(FINEST);
                (c.lit && k > 0).then(|| (r.band_at(k), k))
            })
            .collect();
        let at = |x: i64, y: i64| {
            (x >= 0 && y >= 0 && x < i64::from(self.width) && y < i64::from(self.height))
                .then(|| raw[(y * i64::from(self.width) + x) as usize])
                .flatten()
        };
        (0..self.height)
            .flat_map(|y| (0..self.width).map(move |x| (i64::from(x), i64::from(y))))
            .map(|(x, y)| {
                let (band, k) = at(x, y)?;
                // The bands around it, at its own depth.
                let around: Vec<u32> = (-1..=1)
                    .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
                    .filter(|&d| d != (0, 0))
                    .filter_map(|(dx, dy)| at(x + dx, y + dy))
                    .filter(|&(_, nk)| nk >= k)
                    .map(|(nb, nk)| nb >> (nk - k))
                    .collect();
                let outvoted = around
                    .iter()
                    .find(|&&b| b != band && around.iter().filter(|&&o| o == b).count() >= 6);
                Some((outvoted.copied().unwrap_or(band), k))
            })
            .collect()
    }

    /// The grid line through each cell along `axis`: a cell carries one when the cell to its
    /// right or below is in another band.
    fn lines(&self, axis: Axis) -> Vec<Line> {
        let bands = self.bands(axis);
        let (w, h) = (self.width as usize, self.height as usize);
        let full = self.full_on(axis);
        let mut lines = vec![Line::default(); w * h];
        for y in 0..h {
            for x in 0..w {
                let Some((a, ka)) = bands[y * w + x] else {
                    continue;
                };
                let beside = [
                    (x + 1 < w).then(|| y * w + x + 1),
                    (y + 1 < h).then(|| (y + 1) * w + x),
                ];
                for j in beside.into_iter().flatten() {
                    let Some((b, kb)) = bands[j] else { continue };
                    let m = ka.min(kb);
                    let (pa, pb) = (a >> (ka - m), b >> (kb - m));
                    if pa == pb {
                        continue;
                    }
                    // The coarsest boundary between the two bands: their first differing stripe.
                    let high = 31 - (pa ^ pb).leading_zeros();
                    let level = m - high;
                    let line = &mut lines[y * w + x];
                    if line.level == 0 || level < line.level {
                        let band = (pa.max(pb) >> high) << high;
                        *line = Line {
                            level,
                            pixel: (u64::from(band) << full.saturating_sub(m).min(31)) as u32,
                        };
                    }
                }
            }
        }
        // A line cell with no line beside it is a speck.
        let lone = |x: usize, y: usize| {
            !(y.saturating_sub(1)..=(y + 1).min(h - 1))
                .flat_map(|ny| (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |nx| (nx, ny)))
                .any(|(nx, ny)| (nx, ny) != (x, y) && lines[ny * w + nx].level > 0)
        };
        let specks: Vec<usize> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| lines[y * w + x].level > 0 && lone(x, y))
            .map(|(x, y)| y * w + x)
            .collect();
        for i in specks {
            lines[i] = Line::default();
        }
        lines
    }

    /// Where to write the pixel numbers of the coarsest lines: at the top of a line across the
    /// projector, at the left end of a line down it.
    fn labels(&self, axis: Axis, lines: &[Line]) -> Vec<Label> {
        let size = match axis {
            Axis::X => self.size.0,
            Axis::Y => self.size.1,
        };
        // For each labelled pixel: the cell where its line starts.
        let mut starts: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let line = lines[(y * self.width + x) as usize];
                if line.level == 0 || line.level > LABELLED || line.pixel >= size {
                    continue;
                }
                let start = starts.entry(line.pixel).or_insert((x, y));
                let earlier = match axis {
                    Axis::X => (y, x) < (start.1, start.0),
                    Axis::Y => (x, y) < *start,
                };
                if earlier {
                    *start = (x, y);
                }
            }
        }
        starts
            .into_iter()
            .map(|(pixel, (x, y))| Label {
                at: (
                    (x as f32 + 0.5) / self.width.max(1) as f32,
                    (y as f32 + 0.5) / self.height.max(1) as f32,
                ),
                pixel,
                axis,
            })
            .collect()
    }
}

/// The outline of a projection and the room around it, from where the projector's light lands
/// (`footprint`, any size): two layers like a [`Drape`]'s, about as many cells across, for a
/// camera that is being aimed. The outline first.
pub fn aim_layers(footprint: &Gray) -> (Rgba, Rgba) {
    let step = footprint.width.div_ceil(super::ACROSS).max(1);
    let (w, h) = (
        (footprint.width / step).max(1),
        (footprint.height / step).max(1),
    );
    let lit = |x: i64, y: i64| {
        let (px, py) = (x * i64::from(step), y * i64::from(step));
        x >= 0 && y >= 0 && x < i64::from(w) && y < i64::from(h) && footprint.at(px, py) > 0
    };
    let mut outline = Rgba::new(w, h);
    let mut room = Rgba::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (cx, cy) = (i64::from(x), i64::from(y));
            if !lit(cx, cy) {
                room.set(x, y, MASK);
                continue;
            }
            // On the outline when the room, not the picture's edge, is beside it.
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .any(|(dx, dy)| {
                    let (nx, ny) = (cx + dx, cy + dy);
                    nx >= 0 && ny >= 0 && nx < i64::from(w) && ny < i64::from(h) && !lit(nx, ny)
                });
            if edge {
                outline.set(x, y, MASK);
            }
        }
    }
    (outline, room)
}

/// The soft fill of a cell placed more finely than the lines show.
fn lock(cell: &Cell) -> u32 {
    if !cell.lit {
        return 0;
    }
    let beyond = cell.x.n.saturating_sub(FINEST) + cell.y.n.saturating_sub(FINEST);
    (beyond * LOCK_STEP).min(LOCK_MOST)
}
