//! The camera's picture cut into small squares, each with the sums of the readings in it that
//! lie on one plane.
use super::moments::Moments;
use super::readings::Readings;

/// The least readings that say anything about a cell.
const LEAST: usize = 4;
/// The share of a cell's readings that must lie on one plane; else an edge runs through it.
const AGREE: f64 = 0.7;
/// A group fits a plane when the squares of its misses, in the readings' own spreads, come to
/// no more than this a reading.
pub(super) const FITS: f64 = 2.25;

/// The cells of a scan, row by row.
#[derive(Debug, Clone)]
pub(super) struct Cells {
    pub across: usize,
    pub down: usize,
    /// The readings of each cell that lie on one plane; `None` where too few do.
    pub all: Vec<Option<Moments>>,
}

impl Cells {
    /// Cuts the picture. The noise of the readings is measured on the way: it widens
    /// [`Readings::slack`] when it is more than was allowed for.
    pub fn new(readings: &mut Readings) -> Self {
        let (cells, noise) = Self::cut(readings);
        if noise > readings.slack {
            readings.slack = noise;
            return Self::cut(readings).0;
        }
        cells
    }

    /// The cells, and the middle one's noise in projector pixels.
    fn cut(readings: &Readings) -> (Self, f64) {
        let side = readings.cell;
        let (across, down) = (
            readings.width.div_ceil(side),
            readings.height.div_ceil(side),
        );
        let mut all = Vec::with_capacity(across * down);
        let mut noise = Vec::new();
        let (mut ids, mut misses) = (Vec::new(), Vec::new());
        for c in 0..across * down {
            ids.clear();
            let (x0, y0) = (c % across * side, c / across * side);
            for y in y0..(y0 + side).min(readings.height) {
                for x in x0..(x0 + side).min(readings.width) {
                    let i = y * readings.width + x;
                    if readings.get(i).is_some() {
                        ids.push(i);
                    }
                }
            }
            let full = ids.len() * 2 >= side * side;
            let fit = one_plane(readings, &mut ids, &mut misses);
            if let Some((_, typical)) = fit.filter(|_| full) {
                noise.push(typical.sqrt() * readings.slack);
            }
            all.push(fit.filter(|f| f.1 <= FITS).map(|f| f.0));
        }
        noise.sort_by(f64::total_cmp);
        let middle = noise.get(noise.len() / 2).copied().unwrap_or(0.0);
        (Self { across, down, all }, middle)
    }

    /// The cells that share a side with `c`.
    pub fn beside(&self, c: usize) -> impl Iterator<Item = usize> {
        let (x, last, across) = (c % self.across, self.all.len(), self.across);
        [
            (x > 0).then(|| c - 1),
            (x + 1 < across).then_some(c + 1),
            c.checked_sub(across),
            Some(c + across).filter(|&v| v < last),
        ]
        .into_iter()
        .flatten()
    }

    /// The cells at most `by` from `c` across and down, and `c`.
    pub fn around(&self, c: usize, by: usize) -> impl Iterator<Item = usize> {
        let (x, y, across) = (c % self.across, c / self.across, self.across);
        let (x0, x1) = (x.saturating_sub(by), (x + by + 1).min(across));
        let (y0, y1) = (y.saturating_sub(by), (y + by + 1).min(self.down));
        (y0..y1).flat_map(move |v| (x0..x1).map(move |u| v * across + u))
    }
}

/// Drops from `ids` what is not on the plane of the rest, and gives the sums of what stays and
/// how well it fits. `None` when an edge runs through.
fn one_plane(
    readings: &Readings,
    ids: &mut Vec<usize>,
    misses: &mut Vec<f64>,
) -> Option<(Moments, f64)> {
    let all = ids.len();
    for round in 0..4 {
        if ids.len() < LEAST || (ids.len() as f64) < AGREE * all as f64 {
            return None;
        }
        let mut sum = Moments::default();
        for r in ids.iter().filter_map(|&i| readings.get(i)) {
            readings.add(&mut sum, r);
        }
        let plane = sum.plane()?;
        let off = |i: usize| readings.get(i).map_or(0.0, |r| readings.off(r, plane));
        misses.clear();
        misses.extend(ids.iter().map(|&i| off(i)));
        let middle = misses.len() / 2;
        let (_, &mut typical, _) = misses.select_nth_unstable_by(middle, f64::total_cmp);
        let most = (2.5 * typical).max(1.5);
        let before = ids.len();
        if round < 3 {
            ids.retain(|&i| off(i) <= most);
        }
        if ids.len() == before {
            return Some((sum, sum.typical(plane)));
        }
    }
    None
}
