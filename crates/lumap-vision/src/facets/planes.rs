//! Every flat face of a scanned room, found from the readings alone.
//!
//! The camera and the projector stand apart, so a reading says how far off a reference plane
//! its place is ([`crate::homography::TwoViewRule`]), and that number is linear on every flat
//! face. Small cells of readings that lie on one plane join while the plane still fits them
//! within what the readings can tell; then each border is settled pixel by pixel.
use super::border::{close_gaps, read_on, ON};
use super::cells::Cells;
use super::crossing::{lines, straighten, Fitted};
use super::grow::{grow, Pieces, LEAST_CELLS};
use super::moments::{doubt_at, Moments};
use super::readings::{Readings, NONE};
use super::sides::patches;
use super::PlaneFit;
use crate::correspondence::Correspondence;
use crate::homography::TwoViewRule;
use crate::lens::LensDistortion;
use lumap_core::geom::{Homography, Mat3, Vec2};

/// One plane of the room.
#[derive(Debug, Clone)]
pub struct FlatPlane {
    /// From *straightened* camera pixels ([`Planes::lens`]) to projector pixels. For places of
    /// the photo as it is, use [`Planes::to_projector`].
    pub map: Homography,
    /// The readings on it.
    pub readings: usize,
    /// The share (0 to 1) of the readings inside its own faces that lie on it.
    pub share: f64,
    /// How far its readings are off it, in projector pixels (root of the mean square).
    pub error_px: f64,
    /// How far off, in projector pixels, it may put the worst corner of its largest face: twice
    /// the spread its readings leave.
    pub corner_px: f64,
    /// How sure it is, 0 to 1: readings that agree, enough of them, and spread widely enough to
    /// hold its corners.
    pub sure: f64,
    pub(super) plane: [f64; 3],
    pub(super) doubt: Option<Mat3>,
}

/// One connected flat face. Two doors in one wall are two faces of one plane.
#[derive(Debug, Clone)]
pub struct FlatFace {
    /// Its plane, by number in [`Planes::flat`].
    pub plane: usize,
    /// Its outline on the camera's photo, clockwise, sides straight.
    pub outline: Vec<Vec2>,
    /// Its size in camera pixels.
    pub area: f64,
    /// The share (0 to 1) of it that was read; the rest is narrow gaps.
    pub read: f64,
}

/// Something bent: a round column, a curtain. It has no plane.
#[derive(Debug, Clone)]
pub struct BentPart {
    /// Its outline on the camera's photo, clockwise.
    pub outline: Vec<Vec2>,
    /// Its size in camera pixels.
    pub area: f64,
}

/// The straight line in which two flat faces meet.
#[derive(Debug, Clone, Copy)]
pub struct Crossing {
    /// The two planes, by number in [`Planes::flat`].
    pub planes: [usize; 2],
    /// Its ends on the camera's photo.
    pub ends: [Vec2; 2],
    /// How far off it may be, in camera pixels (one spread).
    pub off_px: f64,
}

/// Region label for one pixel of the camera's photo in [`Planes::label_at`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellLabel {
    /// Pixel lies on flat plane `n` (index into [`Planes::flat`]).
    Plane(usize),
    /// Pixel lies on a curved or bent sheet with no flat plane.
    Curved,
    /// Pixel has a valid reading, but fits no plane or curved sheet.
    Mixed,
    /// Pixel has no valid reading, or lies outside the camera frame.
    Unread,
}

/// The flat faces of a room, and which of them each place of the camera's photo is on.
#[derive(Debug, Clone)]
pub struct Planes {
    /// Every plane, the one with the most readings first.
    pub flat: Vec<FlatPlane>,
    /// Every flat face, the largest first.
    pub faces: Vec<FlatFace>,
    /// Bent things.
    pub bent: Vec<BentPart>,
    /// Where faces meet.
    pub crossings: Vec<Crossing>,
    /// The share (0 to 1) of all readings that lie on some plane.
    pub share: f64,
    pub(super) readings: Readings,
    /// The plane each camera pixel was read on; bent things have the numbers after the planes.
    pub(super) read: Vec<u32>,
}

/// The planes' sums over their pixels, and what they come to.
fn fit_pixels(readings: &Readings, read: &[u32], pieces: &Pieces) -> Vec<(Moments, [f64; 3])> {
    let mut sums = vec![Moments::default(); pieces.all.len()];
    for (i, &l) in read.iter().enumerate().filter(|(_, l)| **l != NONE) {
        if let Some(r) = readings.get(i) {
            readings.add(&mut sums[l as usize], r);
        }
    }
    sums.into_iter()
        .zip(&pieces.all)
        .map(|(sum, p)| {
            let plane = sum.plane().unwrap_or(p.plane);
            (sum, plane)
        })
        .collect()
}

/// The new number of every piece: planes by their readings, then the bent things. Pieces with no
/// pixels get [`NONE`]. Also how many planes there are.
fn numbered(sums: &[(Moments, [f64; 3])], bent: &[Option<usize>]) -> (Vec<u32>, usize) {
    let mut number = vec![NONE; sums.len()];
    let mut order: Vec<usize> = (0..sums.len())
        .filter(|&i| bent[i].is_none() && sums[i].0.count > 0)
        .collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(sums[i].0.count), i));
    for (n, &i) in order.iter().enumerate() {
        number[i] = n as u32;
    }
    let mut groups: Vec<usize> = bent.iter().copied().flatten().collect();
    groups.sort_unstable();
    groups.dedup();
    for (n, b) in number.iter_mut().zip(bent) {
        if let Some(g) = b.and_then(|b| groups.iter().position(|g| *g == b)) {
            *n = (order.len() + g) as u32;
        }
    }
    (number, order.len())
}

impl Planes {
    /// Finds every flat face of a scan. `lens` and `rule` are the scan's own when it has them;
    /// without a rule one is worked out. The same scan always gives the same planes. `None`
    /// when the scan read too little to hold any. It takes a good part of a second on a large
    /// photo: not for the thread that draws.
    #[must_use]
    pub fn find(
        corr: &Correspondence,
        lens: Option<&LensDistortion>,
        rule: Option<TwoViewRule>,
    ) -> Option<Self> {
        let mut readings = Readings::new(corr, lens, rule)?;
        let cells = Cells::new(&mut readings);
        let mut pieces = grow(&cells);
        pieces.settle(&cells, &readings, 6);
        pieces.drop_small(&cells);
        for rounds in [4, 2] {
            pieces.join_same(&cells, &readings);
            pieces.sheets(&cells, &readings);
            pieces.settle(&cells, &readings, rounds);
            pieces.drop_small(&cells);
        }
        let bent = pieces.sheets(&cells, &readings);
        if pieces.all.is_empty() {
            return None;
        }
        let mut read = read_on(&readings, &cells, &pieces);
        let sums = fit_pixels(&readings, &read, &pieces);
        let fitted: Vec<Fitted> = sums.iter().map(|(s, p)| (*p, s.doubt())).collect();
        let gap = readings.cell * 3 / 2;
        let mut filled = close_gaps(&read, readings.width, readings.height, gap);
        let mut crossings = lines(&readings, &fitted, &filled);
        crossings.retain(|c| c.pieces.iter().all(|p| bent[*p as usize].is_none()));
        for line in &crossings {
            straighten(&readings, &fitted, line, &mut read, &mut filled);
        }
        let (number, flats) = numbered(&sums, &bent);
        for l in read.iter_mut().chain(&mut filled).filter(|l| **l != NONE) {
            *l = number[*l as usize];
        }
        let mut out = Self {
            flat: Vec::new(),
            faces: Vec::new(),
            bent: Vec::new(),
            crossings: crossings
                .iter()
                .map(|c| {
                    let mut planes = c.pieces.map(|p| number[p as usize] as usize);
                    planes.sort_unstable();
                    Crossing {
                        planes,
                        ends: c.ends.map(|e| readings.eyes.photo(e)),
                        off_px: c.off,
                    }
                })
                .collect(),
            share: 0.0,
            readings,
            read,
        };
        out.outline(&filled, flats);
        for n in 0..flats {
            let Some(piece) = number.iter().position(|v| *v == n as u32) else {
                continue;
            };
            if let Some(plane) = out.judge(&filled, n as u32, fitted[piece]) {
                out.flat.push(plane);
            }
        }
        let on: usize = out.flat.iter().map(|p| p.readings).sum();
        out.share = on as f64 / out.readings.all.len().max(1) as f64;
        Some(out)
    }

    fn outline(&mut self, filled: &[u32], flats: usize) {
        let size = (self.readings.width, self.readings.height);
        let least = LEAST_CELLS * self.readings.cell * self.readings.cell;
        let crossings: Vec<[Vec2; 2]> = self.crossings.iter().map(|c| c.ends).collect();
        for patch in patches(filled, size, least, &crossings) {
            let area = patch.pixels.len() as f64;
            if patch.label as usize >= flats {
                self.bent.push(BentPart {
                    outline: patch.outline,
                    area,
                });
                continue;
            }
            let read = patch
                .pixels
                .iter()
                .filter(|&&i| self.readings.get(i).is_some());
            self.faces.push(FlatFace {
                plane: patch.label as usize,
                outline: patch.outline,
                area,
                read: if area > 0.0 {
                    read.count() as f64 / area
                } else {
                    0.0
                },
            });
        }
    }

    /// How good plane `n` is.
    fn judge(&self, filled: &[u32], n: u32, (plane, doubt): Fitted) -> Option<FlatPlane> {
        let r = &self.readings;
        let (mut on, mut inside, mut squares) = (0_usize, 0_usize, 0.0);
        for (i, _) in filled.iter().enumerate().filter(|(_, l)| **l == n) {
            let Some(reading) = r.get(i) else { continue };
            inside += 1;
            if self.read[i] == n && r.off(reading, plane) <= ON {
                on += 1;
                let along = r.off(reading, plane) * r.allowed(reading.band);
                squares += along * along + f64::from(reading.aside).powi(2);
            }
        }
        let largest = self.faces.iter().find(|f| f.plane == n as usize);
        let corner_px = largest.map_or(f64::INFINITY, |f| {
            self.corner_px(&f.outline, plane, doubt.as_ref())
        });
        let share = on as f64 / inside.max(1) as f64;
        let error_px = (squares / on.max(1) as f64).sqrt();
        let enough = on as f64 / (on as f64 + 40.0);
        let sure = share * enough / (1.0 + corner_px / 4.0);
        Some(FlatPlane {
            map: r.eyes.map(plane)?,
            readings: on,
            share,
            error_px,
            corner_px,
            sure,
            plane,
            doubt,
        })
    }

    /// Twice the spread of `plane` at the worst of `outline`'s corners, in projector pixels.
    pub(super) fn corner_px(&self, outline: &[Vec2], plane: [f64; 3], doubt: Option<&Mat3>) -> f64 {
        let Some(doubt) = doubt else {
            return f64::INFINITY;
        };
        outline
            .iter()
            .map(|&c| {
                let spot = self.readings.eyes.spot(c);
                let step = self.readings.eyes.step(spot, plane);
                step.map_or(f64::INFINITY, |s| 2.0 * doubt_at(doubt, spot) / s)
            })
            .fold(0.0_f64, |acc, v| if v.is_nan() { acc } else { acc.max(v) })
    }

    /// The lens the photo was straightened with before the planes were fitted.
    #[must_use]
    pub fn lens(&self) -> LensDistortion {
        self.readings.eyes.lens
    }

    /// Where plane `n` puts the place `photo` of the camera's photo in the projector's picture,
    /// whether or not that place was read.
    #[must_use]
    pub fn to_projector(&self, n: usize, photo: Vec2) -> Option<Vec2> {
        let straight = self.readings.eyes.lens.undistort(photo);
        self.flat.get(n)?.map.map(straight)
    }

    /// The place of the photo that the projector's pixel `lit` lands on, on plane `n`.
    #[must_use]
    pub fn to_photo(&self, n: usize, lit: Vec2) -> Option<Vec2> {
        let straight = self.flat.get(n)?.map.unmap(lit)?;
        Some(self.readings.eyes.lens.distort(straight))
    }

    /// The plane camera pixel `(x, y)` was read on: `None` where it was not read, fits none, or
    /// is on something bent.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> Option<usize> {
        let (x, y) = (x as usize, y as usize);
        if x >= self.readings.width || y >= self.readings.height {
            return None;
        }
        let l = self.read[y * self.readings.width + x] as usize;
        (l < self.flat.len()).then_some(l)
    }

    /// Plane `n` as the older calls give theirs.
    #[must_use]
    pub fn fit(&self, n: usize) -> Option<PlaneFit> {
        let p = self.flat.get(n)?;
        Some(PlaneFit {
            map: p.map.matrix().0,
            error_px: p.error_px,
            readings: p.readings,
            share_fitting: p.share,
            flat: (p.share / (1.0 + p.error_px * 0.25)).clamp(0.0, 1.0),
        })
    }

    /// Region label for camera pixel `(x, y)`: flat plane index, curved sheet, mixed reading, or
    /// unread place.
    #[must_use]
    pub fn label_at(&self, x: u32, y: u32) -> CellLabel {
        let (x, y) = (x as usize, y as usize);
        if x >= self.readings.width || y >= self.readings.height {
            return CellLabel::Unread;
        }
        let i = y * self.readings.width + x;
        let l = self.read[i];
        if l == NONE {
            if self.readings.get(i).is_some() {
                CellLabel::Mixed
            } else {
                CellLabel::Unread
            }
        } else if (l as usize) < self.flat.len() {
            CellLabel::Plane(l as usize)
        } else {
            CellLabel::Curved
        }
    }

    /// Number of connected unread regions inside the lit picture of at least `LEAST_CELLS` (3)
    /// cells, ignoring the unlit outer camera margin outside the projector beam.
    #[must_use]
    pub fn unread_places(&self) -> usize {
        let side = self.readings.cell.max(1);
        let (w, h) = (self.readings.width, self.readings.height);
        let (across, down) = (w.div_ceil(side), h.div_ceil(side));
        let mut unread = vec![false; across * down];
        for (cy, row) in unread.chunks_exact_mut(across).enumerate() {
            let y0 = cy * side;
            let y1 = (y0 + side).min(h);
            for (cx, slot) in row.iter_mut().enumerate() {
                let x0 = cx * side;
                let x1 = (x0 + side).min(w);
                let (mut total, mut missing) = (0usize, 0usize);
                for y in y0..y1 {
                    let base = y * w;
                    for x in x0..x1 {
                        let i = base + x;
                        total += 1;
                        if self.read[i] == NONE && self.readings.get(i).is_none() {
                            missing += 1;
                        }
                    }
                }
                *slot = total > 0 && missing * 2 > total;
            }
        }
        count_components(&unread, across, down, LEAST_CELLS)
    }

    /// Per-plane residual error in projector pixels, paired with its plane index in
    /// [`Planes::flat`].
    #[must_use]
    pub fn face_errors_px(&self) -> Vec<(usize, f64)> {
        self.flat
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.error_px))
            .collect()
    }
}

/// Counts interior 4-connected `true` components in an `across x down` grid with at least
/// `min_cells`, ignoring components that touch the outer camera frame border.
fn count_components(grid: &[bool], across: usize, down: usize, min_cells: usize) -> usize {
    let mut seen = vec![false; grid.len()];
    let mut stack = Vec::new();
    let mut count = 0usize;
    for start in 0..grid.len() {
        if !grid[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut size = 0usize;
        let mut touches_border = false;
        while let Some(c) = stack.pop() {
            size += 1;
            let (cx, cy) = (c % across, c / across);
            if cx == 0 || cx + 1 == across || cy == 0 || cy + 1 == down {
                touches_border = true;
            }
            let neighbors = [
                (cx > 0).then(|| c - 1),
                (cx + 1 < across).then_some(c + 1),
                (cy > 0).then(|| c - across),
                (cy + 1 < down).then_some(c + across),
            ];
            for n in neighbors.into_iter().flatten() {
                if grid[n] && !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        if size >= min_cells && !touches_border {
            count += 1;
        }
    }
    count
}
