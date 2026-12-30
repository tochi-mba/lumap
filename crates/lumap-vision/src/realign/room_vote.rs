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
/// High-pass correlation above which an in-place tile strongly matches the scan.
const STRONG_STAY: f64 = 0.75;
/// Margin by which an unchanged tile must beat the candidate move to veto it.
const STRONG_STAY_MARGIN: f64 = 0.12;
/// Unchanged tiles needed to veto a candidate camera move even when a wide object wins
/// three quarters of the tiles.
const MIN_STRONG_STAY: usize = 2;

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
/// picture's tiles match the photo now better through `h` than where the scan saw them, and
/// when `moved` claims a real camera move, fewer than [`MIN_STRONG_STAY`] unchanged tiles
/// strongly prefer staying in place.
///
/// The threshold is from drawn rooms (the rates bench's, 2026-12-22): a camera knocked by 0.4
/// to 1.5 degrees wins nearly every tile, and the bench's cabinet moved 1 to 45 cm wins at
/// most two in three, with scores of the whole picture up to 0.98. A wide cabinet covering
/// over a quarter of the picture can still win three in four tiles, so unchanged wall tiles
/// that strongly prefer in-place veto the move. An `h` that is no move at all wins no tile.
///
/// `scan` and `now` are the same size and `mask` marks the pixels of `scan` to read, as
/// `shift::ecc_homography_masked` was given them.
pub(super) fn room_moved_with(
    scan: &Gray,
    now: &Gray,
    mask: Option<&[bool]>,
    h: &Homography,
    min_signal: f64,
    moved: bool,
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
            let Some(moved_px) = h
                .map(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))
                .and_then(|q| shift::sample_f32_bilinear(&live, width, height, q.x, q.y))
            else {
                continue;
            };
            let t = f64::from(then[i]);
            let (in_place, through) =
                &mut tiles[(y / tile) as usize * columns + (x / tile) as usize];
            in_place.add(t, f64::from(live[i]));
            through.add(t, moved_px);
        }
    }
    // A tile the mask leaves less than a quarter of says too little.
    let enough = 0.25 * (f64::from(tile) / stride as f64).powi(2);
    let stats: Vec<(f64, f64)> = tiles
        .iter()
        .filter(|(in_place, _)| in_place.n >= enough)
        .filter_map(|(in_place, through)| {
            Some((
                in_place.correlation(min_signal)?,
                through.correlation(min_signal)?,
            ))
        })
        .collect();
    let won = stats.iter().filter(|&&(a, b)| b > a).count();
    let stayed = stats
        .iter()
        .filter(|&&(a, b)| a >= STRONG_STAY && a > b + STRONG_STAY_MARGIN)
        .count();
    stats.len() >= MIN_TILES && won * 4 >= stats.len() * 3 && (!moved || stayed < MIN_STRONG_STAY)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn room_tex(x: f64, y: f64) -> u8 {
        let v =
            128.0 + 42.0 * (x * 0.22).sin() * (y * 0.20).cos() + 26.0 * (x * 0.51 + y * 0.37).sin();
        v.clamp(0.0, 255.0) as u8
    }

    fn shift_h(dx: f64, dy: f64) -> Homography {
        let c = shift::image_corners(128, 72);
        Homography::from_points(c, c.map(|p| p + Vec2::new(dx, dy))).unwrap()
    }

    #[test]
    fn wide_moved_cabinet_is_vetoed_by_unchanged_wall_tiles() {
        let (w, h) = (128u32, 72u32);
        let scan = Gray::from_fn(w, h, |x, y| room_tex(f64::from(x), f64::from(y)));
        // Camera really shifted 5 px right: every tile agrees.
        let cam_shifted = Gray::from_fn(w, h, |x, y| room_tex(f64::from(x) - 5.0, f64::from(y)));
        let move_h = shift_h(5.0, 0.0);
        assert!(room_moved_with(
            &scan,
            &cam_shifted,
            None,
            &move_h,
            1.0,
            true
        ));

        // Wide cabinet covering ~78 % of the picture (100 of 128 cols) shifted 5 px right,
        // while the right strip of unchanged wall stays put: strong-stay wall tiles veto it.
        let wide_cab = Gray::from_fn(w, h, |x, y| {
            if x < 100 {
                room_tex(f64::from(x) - 5.0, f64::from(y))
            } else {
                room_tex(f64::from(x), f64::from(y))
            }
        });
        assert!(!room_moved_with(&scan, &wide_cab, None, &move_h, 1.0, true));
    }
}
