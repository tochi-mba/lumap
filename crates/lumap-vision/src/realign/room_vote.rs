//! Whether a measured camera move is the camera's, asked of every part of the room on its own.
//!
//! The ECC scores the picture as a whole, so one big thing that moved (a cabinet pulled out)
//! can win it: the move that follows the cabinet scores better than none, although all the wall
//! round it stayed exactly where the scan saw it. A knocked camera moves the whole room.

use crate::{shift, Gray};
use lumap_core::geom::{Homography, Vec2};

/// How many tiles go along the longer side of the camera's picture.
const TILES_ACROSS: u32 = 8;
/// The fewest tiles with something to see in them that can answer at all.
const MIN_TILES: usize = 4;

/// The sums a tile's correlation is worked out from: the scan's value `t` and today's `v`.
#[derive(Clone, Copy, Default)]
struct Sums {
    n: f64,
    t: f64,
    v: f64,
    tt: f64,
    vv: f64,
    tv: f64,
}

impl Sums {
    fn add(&mut self, t: f64, v: f64) {
        self.n += 1.0;
        self.t += t;
        self.v += v;
        self.tt += t * t;
        self.vv += v * v;
        self.tv += t * v;
    }

    /// The correlation, or `None` where the scan or the photo now has nothing to see (the
    /// scan's texture under `min_signal` grey levels: only noise).
    fn correlation(&self, min_signal: f64) -> Option<f64> {
        if self.n < 1.0 {
            return None;
        }
        let tt = self.tt - self.t * self.t / self.n;
        let vv = self.vv - self.v * self.v / self.n;
        (tt >= min_signal * min_signal * self.n && vv > 1e-9 * self.n)
            .then(|| (self.tv - self.t * self.v / self.n) / (tt * vv).sqrt())
    }
}

/// Whether the room moved with `h` (scan camera to camera now): at least three in four of the
/// picture's tiles match the photo now better through `h` than where the scan saw them.
///
/// The threshold is from drawn rooms (the rates bench's, 2026-12-22): a camera knocked by 0.4
/// to 1.5 degrees wins nearly every tile, and the bench's cabinet moved 1 to 45 cm wins at
/// most two in three, with scores of the whole picture up to 0.98. One that covers over a quarter
/// of the picture can still win. An `h` that is no move at all wins no tile.
///
/// `scan` and `now` are the same size and `mask` marks the pixels of `scan` to read, as
/// `shift::ecc_homography_masked` was given them.
pub(super) fn room_moved_with(
    scan: &Gray,
    now: &Gray,
    mask: Option<&[bool]>,
    h: &Homography,
    min_signal: f64,
) -> bool {
    let (width, height) = (scan.width, scan.height);
    let high = |g: &Gray| {
        let v: Vec<f32> = g.data.iter().map(|&v| f32::from(v)).collect();
        shift::high_pass(&v, width, height)
    };
    let (then, live) = (high(scan), high(now));
    let stride = if width.max(height) > 260 { 2 } else { 1 };
    let tile = (width.max(height) / TILES_ACROSS).max(1);
    let columns = width.div_ceil(tile) as usize;
    // Each tile's sums with the photo now read in place, and read through `h`.
    let mut tiles =
        vec![(Sums::default(), Sums::default()); columns * height.div_ceil(tile) as usize];
    for y in (1..height.saturating_sub(1)).step_by(stride) {
        for x in (1..width.saturating_sub(1)).step_by(stride) {
            let i = y as usize * width as usize + x as usize;
            if mask.is_some_and(|m| !m[i]) {
                continue;
            }
            let Some(moved) = h
                .map(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))
                .and_then(|q| shift::sample_f32_bilinear(&live, width, height, q.x, q.y))
            else {
                continue;
            };
            let t = f64::from(then[i]);
            let (in_place, through) =
                &mut tiles[(y / tile) as usize * columns + (x / tile) as usize];
            in_place.add(t, f64::from(live[i]));
            through.add(t, moved);
        }
    }
    // A tile the mask leaves less than a quarter of says too little.
    let enough = 0.25 * (f64::from(tile) / stride as f64).powi(2);
    let votes: Vec<bool> = tiles
        .iter()
        .filter(|(in_place, _)| in_place.n >= enough)
        .filter_map(|(in_place, through)| {
            let (a, b) = (
                in_place.correlation(min_signal)?,
                through.correlation(min_signal)?,
            );
            Some(b > a)
        })
        .collect();
    let won = votes.iter().filter(|&&v| v).count();
    votes.len() >= MIN_TILES && won * 4 >= votes.len() * 3
}
