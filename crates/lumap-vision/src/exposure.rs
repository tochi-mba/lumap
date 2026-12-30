//! Exposure normalization across structured-light scan photos.
//!
//! A phone streamed as a webcam shifts its exposure from photo to photo, sometimes by a factor of
//! two within one scan. This module recovers a relative gain `g_k` per photo, so every photo can be
//! divided by its gain in floating point before anything is compared.
//!
//! - [`solve`] has every photo of a scan and needs no unlit place: light adds up, so a pattern and
//!   its inverse together always give what white and black give together, on the lit wall, beside
//!   it and where light only bounces (`exposure_solve.rs`).
//! - [`anchor_white_gain`] has the white and the black photo only. It needs a part of the picture
//!   the projector does not light, and looks for it along the picture's border. Where it cannot
//!   tell, it says so with `None`.
//!
//! Both compare small tiles of the picture and not pixels: a tile's mean carries a fraction of a
//! pixel's noise, and noise in what is compared pulls every ratio the same wrong way.

use crate::Gray;

#[path = "clean.rs"]
pub mod clean;
#[path = "response.rs"]
pub mod response;
#[path = "exposure_solve.rs"]
mod solving;
#[cfg(test)]
#[path = "exposure_tests.rs"]
mod tests;

pub use solving::solve;

/// Raw pixel brightness at or above which a sensor pixel is considered clipped.
pub const CLIPPED: u8 = 250;
/// Minimum fraction of the picture that has to be unlit for it to count as an anchor.
pub const MIN_ANCHOR_FRACTION: f64 = 0.01;
/// Maximum sum-rule relative spread tolerated before falling back when no anchor exists.
pub const MAX_NO_ANCHOR_SPREAD: f64 = 0.10;
/// Relative gain clamp bounds (`0.5 / 2.0 = 0.25` and `2.0 / 0.5 = 4.0` need margin).
const GAIN_MIN: f64 = 0.125;
const GAIN_MAX: f64 = 8.0;
/// Tiles along the picture's shorter side.
const TILES_ACROSS: u32 = 90;

/// Result of estimating per-photo exposure gains across a scan sequence.
#[derive(Debug, Clone, PartialEq)]
pub struct Exposure {
    /// Relative gain `g_k` for each photo slot (`black` at index 1 is `1.0`).
    pub gains: Vec<f64>,
    /// Share of the picture that is equally bright in every photo once divided by its gain: the
    /// places the projector does not reach (`0.0..=1.0`).
    pub anchor_fraction: f64,
    /// How far off the gains may be, as a share of them: the larger of how badly the photos obey
    /// the sum rule (`1.4826 * median(|sum_k - S| / S)`) and how well the black photo could be
    /// tied to the others. A black photo of a dark room is nearly the same at every exposure, and
    /// then this says so while the gains of the other photos among themselves still hold.
    pub spread: f64,
    /// True when no unlit place was found and the photos break the sum rule by over 10%, so
    /// balanced-pair fallback gains were used instead.
    pub fallback: bool,
}

/// How many pixels wide a tile of a `w` by `h` picture is.
fn tile_side(w: u32, h: u32) -> u32 {
    (w.min(h) / TILES_ACROSS).max(1)
}

/// The mean of every whole tile of `photo`, row by row. A tile with a clipped pixel has none
/// (`NaN`): what it lost cannot be known.
fn tile_means(photo: &Gray, side: u32) -> Vec<f64> {
    let (cols, rows) = (
        (photo.width / side) as usize,
        (photo.height / side) as usize,
    );
    let (side, width) = (side as usize, photo.width as usize);
    let mut means = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        for col in 0..cols {
            let (mut sum, mut top) = (0u32, 0u8);
            for y in row * side..(row + 1) * side {
                let from = y * width + col * side;
                for &v in &photo.data[from..from + side] {
                    sum += u32::from(v);
                    top = top.max(v);
                }
            }
            means.push(if top >= CLIPPED {
                f64::NAN
            } else {
                f64::from(sum) / (side * side) as f64
            });
        }
    }
    means
}

/// The value a `share` of `values` lie below, `None` when there are none.
pub(crate) fn quantile(values: &mut [f64], share: f64) -> Option<f64> {
    let last = values.len().checked_sub(1)?;
    let at = ((last as f64 * share).round() as usize).min(last);
    Some(*values.select_nth_unstable_by(at, f64::total_cmp).1)
}

/// One tile of the white and the black photo.
#[derive(Clone, Copy)]
struct Both {
    white: f64,
    black: f64,
}

/// The ratio white to black that the places the projector does not light share: the lowest ratio
/// that a fair part of `border` has and that few places lie just above. `all` is how many tiles
/// the border has, the burnt ones too.
fn unlit_ratio(border: &[Both], all: usize) -> Option<f64> {
    const BINS: usize = 184;
    const STEP: f64 = 0.02;
    const LEAST: f64 = 0.10;
    // Below this a level more or less changes the ratio by too much.
    const MIN_BLACK: f64 = 12.0;
    let logs: Vec<f64> = border
        .iter()
        .filter(|t| t.black >= MIN_BLACK && t.white >= 2.0)
        .map(|t| (t.white / t.black / LEAST).ln())
        .filter(|&l| (0.0..BINS as f64 * STEP).contains(&l))
        .collect();
    let mut counts = [0usize; BINS];
    for &l in &logs {
        counts[((l / STEP) as usize).min(BINS - 1)] += 1;
    }
    let around = |bin: usize, reach: usize| bin.saturating_sub(reach)..(bin + reach + 1).min(BINS);
    let mut smooth = [0usize; BINS];
    for (bin, slot) in smooth.iter_mut().enumerate() {
        *slot = around(bin, 2)
            .map(|j| counts[j] * (3 - j.abs_diff(bin)))
            .sum();
    }
    let window = |bin: usize| counts[around(bin, 2)].iter().sum::<usize>();
    let most = (0..BINS).map(window).max().unwrap_or(0);
    let need = (all as f64 * 0.3).max(8.0);
    (0..BINS - 9).find_map(|bin| {
        let (height, here) = (smooth[bin], window(bin));
        let top = around(bin, 2).all(|j| smooth[j] <= height);
        if height == 0 || !top || (here as f64) < need || here * 3 < most {
            return None;
        }
        // Lit places have every ratio from here up. Unlit ones stand alone.
        let dip = smooth[bin + 2..bin + 9].iter().min().copied().unwrap_or(0);
        if dip * 3 > height {
            return None;
        }
        let centre = (bin as f64 + 0.5) * STEP;
        let mut core: Vec<f64> = logs
            .iter()
            .copied()
            .filter(|l| (l - centre).abs() <= 0.05)
            .collect();
        let ratio = LEAST * quantile(&mut core, 0.5)?.exp();
        // Places darker than this ratio makes them say that the true one is lower.
        let darker = border
            .iter()
            .filter(|t| t.white < 0.85 * ratio * t.black - 1.5)
            .count();
        (darker * 4 <= here).then_some(ratio)
    })
}

/// Estimates `white`'s relative gain against `black` from these two photos alone, by the places
/// along the picture's border that the projector does not light. `None` when they cannot be
/// told: the border is lit as well, the picture is too dark there, or nothing in it is lit.
///
/// Light that bounces off the lit wall reaches the unlit places too, so with a strong projector
/// in a dim room this is a few percent high. [`solve`] is exact and needs the stripe photos.
#[must_use]
pub fn anchor_white_gain(white: &Gray, black: &Gray) -> Option<f64> {
    if white.data.is_empty() || (white.width, white.height) != (black.width, black.height) {
        return None;
    }
    let side = tile_side(white.width, white.height);
    let (cols, rows) = (
        (white.width / side) as usize,
        (white.height / side) as usize,
    );
    let tiles: Vec<Both> = tile_means(white, side)
        .into_iter()
        .zip(tile_means(black, side))
        .map(|(white, black)| Both { white, black })
        .collect();
    // The black bars of an upright phone are not part of the picture.
    let seen = |t: &Both| !(t.white < 2.0 && t.black < 2.0);
    let full = |of: usize, along: usize| of * 10 >= along;
    let in_col = |c: usize| (0..rows).filter(|r| seen(&tiles[r * cols + c])).count();
    let in_row = |r: usize| {
        tiles[r * cols..(r + 1) * cols]
            .iter()
            .filter(|t| seen(t))
            .count()
    };
    let left = (0..cols).find(|&c| full(in_col(c), rows))?;
    let right = (0..cols).rfind(|&c| full(in_col(c), rows))?;
    let top = (0..rows).find(|&r| full(in_row(r), cols))?;
    let bottom = (0..rows).rfind(|&r| full(in_row(r), cols))?;
    let (wide, high) = (
        ((right + 1 - left) / 20).max(1),
        ((bottom + 1 - top) / 20).max(1),
    );
    let (mut border, mut inner) = (Vec::new(), Vec::new());
    for (i, tile) in tiles.iter().enumerate().filter(|(_, t)| seen(t)) {
        let (c, r) = (i % cols, i / cols);
        let inside = (left + wide..(right + 1).saturating_sub(wide)).contains(&c)
            && (top + high..(bottom + 1).saturating_sub(high)).contains(&r);
        let part = if inside { &mut inner } else { &mut border };
        part.push(*tile);
    }
    let whole = |t: &&Both| t.white.is_finite() && t.black.is_finite();
    let clear: Vec<Both> = border.iter().filter(whole).copied().collect();
    let ratio = unlit_ratio(&clear, border.len())?;
    // The projector lights the middle of the picture and not its border. Where the border is lit
    // as much, what looked unlit is a wall that is lit evenly.
    let lit = |tiles: &[Both]| {
        let over = |t: &&Both| !whole(t) || t.white > 1.06 * ratio * t.black + 1.0;
        tiles.iter().filter(over).count() as f64 / tiles.len().max(1) as f64
    };
    let (outside, middle) = (lit(&border), lit(&inner));
    (middle >= 0.01 && outside <= 0.75 * middle).then(|| ratio.clamp(GAIN_MIN, GAIN_MAX))
}

/// Divides `raw` by `gain` in `f32`, clamping negative/NaN values to `0.0` (never clamping
/// highlights to `255.0`).
#[must_use]
pub fn divide_f32(raw: &Gray, gain: f64) -> Vec<f32> {
    if !gain.is_finite() || gain <= 0.0 {
        return vec![0.0_f32; raw.data.len()];
    }
    let inv = (1.0 / gain) as f32;
    raw.data.iter().map(|&v| f32::from(v) * inv).collect()
}

/// The white and the black photo at one exposure, as 8-bit pictures to keep. Dividing by the
/// gains alone puts a wall the camera turned its exposure down for far above 255, and cut there
/// it is one flat white. When anything would pass 255 both pictures are given at the lower of
/// the two exposures instead: the white is then the photo as it was taken, the black is darker
/// by as much, and every difference between two places is kept.
#[must_use]
pub fn at_one_exposure(
    white: &Gray,
    black: &Gray,
    white_gain: f64,
    black_gain: f64,
) -> (Gray, Gray) {
    let (w, b) = (divide_f32(white, white_gain), divide_f32(black, black_gain));
    let top = w.iter().chain(&b).copied().fold(0.0f32, f32::max);
    let scale = if top > 255.0 {
        white_gain.min(black_gain) as f32
    } else {
        1.0
    };
    let kept = |photo: &Gray, levels: &[f32]| Gray {
        width: photo.width,
        height: photo.height,
        data: levels
            .iter()
            .map(|&v| (v * scale).round().clamp(0.0, 255.0) as u8)
            .collect(),
    };
    (kept(white, &w), kept(black, &b))
}
