//! Direct and bounced light separation for Gray-code decoding.
//!
//! After stage one's exposure gains, each pixel's direct light `d` is the second largest
//! `|P - Q|` over stripe pairs 8 to 64 projector pixels wide (bits 2 to 5), and its indirect
//! (bounced) rest is `i = max(0, (white - black) - d)`.
//!
//! A pixel counts as reached by the projector when `d` exceeds 4 times the sensor noise on both
//! axes and at least 3 of the 5 widest pairs agree in swing within a factor of 2 (falling back
//! to `min_contrast` where fewer than 3 pairs exist). When `d > i`, the brighter photo wins;
//! otherwise a bit reads "on" only above `max(d, i)` and "off" only below `min(d, i)`, leaving
//! middle readings undecided rather than guessing. Wide pairs whose sign opposes neighbouring
//! reached pixels are flagged as bounced-light glow (skipping pure blur tiles).

use crate::{Gray, Rgba};

/// Finest Gray-code bit included in the 8 to 64 px direct-light estimate (`bit 2` = 8 px stripes).
pub(crate) const DIRECT_MIN_BIT: u32 = 2;
/// Coarsest Gray-code bit included in the 8 to 64 px direct-light estimate (`bit 5` = 64 px stripes).
pub(crate) const DIRECT_MAX_BIT: u32 = 5;
/// Noise multiplier required for direct light `d` to count as reached.
pub(crate) const REACH_NOISE_MULT: f32 = 4.0;
/// Number of widest stripe pairs checked for swing consistency per axis.
const WIDE_PAIRS: usize = 5;
/// Minimum count of widest pairs whose swing must stay within a factor of 2 of `d`.
const WIDE_MIN_CONSISTENT: usize = 3;
/// Factor tolerance for wide-pair swing consistency (`[d / 2, d * 2]`).
const WIDE_SWING_FACTOR: f32 = 2.0;
/// Minimum stripe pairs needed before applying direct-light rules instead of legacy fallback.
pub(crate) const MIN_DIRECT_PAIRS: usize = 3;
/// Default sensor noise floor (levels) when images are synthetic or nearly noiseless.
const NOISE_FLOOR: f32 = 0.5;
/// Upper clamp for estimated noise (levels) to avoid pathological scenes disabling decoding.
const NOISE_CEIL: f32 = 16.0;
/// Raw pixel brightness at or above which a sensor pixel is considered clipped.
const CLIPPED: u8 = 250;
/// Camera-space tile side used when distinguishing blur from bounced-light sign reversal.
const BLUR_TILE: u32 = 32;
/// Minimum reached neighbour count required to call a wide-pair sign reversal.
const MIN_NEIGHBOURS: usize = 3;
/// Minimum fraction of reached neighbours agreeing on the opposite sign.
const NEIGHBOUR_CONSENSUS: f32 = 0.75;
/// Kept 8 px / coarse contrast ratio below which a tile is treated as heavily blurred.
const BLUR_HELD_RATIO: u8 = 25;

/// Metadata for one stripe-code axis inside `photos_f32`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AxisLayout {
    /// Base slot index inside `photos_f32` for the coarsest pair of this axis.
    pub base: usize,
    /// Lowest bit index present in this sequence.
    pub start: u32,
    /// Number of stripe pairs on this axis.
    pub count: u32,
}

impl AxisLayout {
    /// Slot index inside `photos_f32` for `step` (0 = coarsest pair).
    #[inline]
    pub(crate) fn slot(self, step: usize) -> usize {
        self.base + 2 * step
    }

    /// Bit index for `step` (0 = coarsest pair).
    #[inline]
    pub(crate) fn bit(self, step: usize) -> u32 {
        self.start + self.count - 1 - step as u32
    }
}

/// Pair readings fetched for a single camera pixel.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DirectStats {
    /// Combined direct light across both axes.
    pub direct: f32,
    /// Indirect (bounced) rest: `(white - black - direct).max(0.0)`.
    pub indirect: f32,
    /// Whether both axes satisfy the direct-light reachability test (or legacy fallback).
    pub reached: bool,
}

/// Decision for one Gray-code stripe bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BitVote {
    /// Clearly 1.
    On,
    /// Clearly 0.
    Off,
    /// Too ambiguous or conflicted to decide without guessing.
    Undecided,
}

/// Estimates per-frame sensor noise from exposure-normalized sum-rule residuals `P_k + Q_k`.
pub(crate) fn estimate_noise(
    raw_photos: &[Option<Gray>],
    photos_f32: &[Option<Vec<f32>>],
    n_pixels: usize,
) -> f32 {
    let n_pairs = photos_f32.len() / 2;
    if n_pairs < 3 || n_pixels == 0 {
        return NOISE_FLOOR;
    }
    let step = (n_pixels / 2048).max(1);
    let mut sums = Vec::with_capacity(n_pairs);
    let mut devs = Vec::with_capacity(8192);
    for px in (0..n_pixels).step_by(step) {
        sums.clear();
        for pair in 0..n_pairs {
            let (ia, ib) = (2 * pair, 2 * pair + 1);
            let (Some(ra), Some(rb)) = (
                raw_photos.get(ia).and_then(Option::as_ref),
                raw_photos.get(ib).and_then(Option::as_ref),
            ) else {
                continue;
            };
            if ra.data[px] >= CLIPPED || rb.data[px] >= CLIPPED {
                continue;
            }
            let (Some(fa), Some(fb)) = (
                photos_f32.get(ia).and_then(Option::as_ref),
                photos_f32.get(ib).and_then(Option::as_ref),
            ) else {
                continue;
            };
            sums.push(fa[px] + fb[px]);
        }
        if sums.len() < 3 {
            continue;
        }
        let med = median_f32(&mut sums);
        if med <= 4.0 {
            continue;
        }
        for &s in &sums {
            devs.push((s - med).abs());
        }
        if devs.len() >= 16384 {
            break;
        }
    }
    if devs.len() < 32 {
        return NOISE_FLOOR;
    }
    let mad = median_f32(&mut devs);
    let sigma = (1.4826 * mad) / std::f32::consts::SQRT_2;
    sigma.clamp(NOISE_FLOOR, NOISE_CEIL)
}

/// Returns the second largest value in `vals` (or the largest if len == 1, or 0.0 if empty).
pub(crate) fn second_largest(vals: &[f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    if vals.len() == 1 {
        return vals[0];
    }
    let (mut first, mut second) = (0.0f32, 0.0f32);
    for &v in vals {
        if v >= first {
            second = first;
            first = v;
        } else if v > second {
            second = v;
        }
    }
    second
}

/// Reads `(P, Q)` in exposure-normalized `f32` for slot `at` at pixel `px`.
#[inline]
pub(crate) fn pair_at(photos_f32: &[Option<Vec<f32>>], at: usize, px: usize) -> (f32, f32) {
    let a = photos_f32
        .get(at)
        .and_then(Option::as_ref)
        .map_or(0.0, |p| p[px]);
    let b = photos_f32
        .get(at + 1)
        .and_then(Option::as_ref)
        .map_or(0.0, |p| p[px]);
    (a, b)
}

/// Computes the second largest swing over 8..=64 px stripes on one axis (falling back to all
/// pairs on that axis when none fall inside 8..=64 px).
fn axis_direct(photos_f32: &[Option<Vec<f32>>], axis: AxisLayout, px: usize) -> (f32, usize) {
    let mut band_swings = [0.0f32; 8];
    let mut band_len = 0usize;
    let mut all_swings = [0.0f32; 16];
    let mut all_len = 0usize;
    for step in 0..axis.count as usize {
        let (a, b) = pair_at(photos_f32, axis.slot(step), px);
        let diff = (a - b).abs();
        let bit = axis.bit(step);
        if (DIRECT_MIN_BIT..=DIRECT_MAX_BIT).contains(&bit) && band_len < band_swings.len() {
            band_swings[band_len] = diff;
            band_len += 1;
        }
        if all_len < all_swings.len() {
            all_swings[all_len] = diff;
            all_len += 1;
        }
    }
    if band_len > 0 {
        (second_largest(&band_swings[..band_len]), band_len)
    } else {
        (second_largest(&all_swings[..all_len]), all_len)
    }
}

/// Checks whether at least 3 of the 5 widest pairs on `axis` have swing within a factor of 2 of
/// `d_axis`. Returns `None` when fewer than [`MIN_DIRECT_PAIRS`] pairs exist on `axis`.
fn wide_pairs_consistent(
    photos_f32: &[Option<Vec<f32>>],
    axis: AxisLayout,
    px: usize,
    d_axis: f32,
) -> Option<bool> {
    let n = axis.count as usize;
    if n < MIN_DIRECT_PAIRS {
        return None;
    }
    let check = n.min(WIDE_PAIRS);
    let lo = d_axis / WIDE_SWING_FACTOR;
    let hi = d_axis * WIDE_SWING_FACTOR;
    let mut ok = 0usize;
    for step in 0..check {
        let (a, b) = pair_at(photos_f32, axis.slot(step), px);
        let diff = (a - b).abs();
        if (lo..=hi).contains(&diff) {
            ok += 1;
        }
    }
    Some(ok >= WIDE_MIN_CONSISTENT)
}

/// Evaluates direct light, bounced rest, and reachability for camera pixel `px`.
pub(crate) fn measure_pixel(
    photos_f32: &[Option<Vec<f32>>],
    x_axis: AxisLayout,
    y_axis: AxisLayout,
    px: usize,
    contrast: f32,
    noise: f32,
    min_contrast: f32,
) -> DirectStats {
    let (d_x, nx) = axis_direct(photos_f32, x_axis, px);
    let (d_y, ny) = axis_direct(photos_f32, y_axis, px);

    // Combined direct light: second largest swing over 8..=64 px pairs across both axes.
    let mut combined = [0.0f32; 16];
    let mut clen = 0usize;
    for axis in [x_axis, y_axis] {
        for step in 0..axis.count as usize {
            let bit = axis.bit(step);
            if (DIRECT_MIN_BIT..=DIRECT_MAX_BIT).contains(&bit) && clen < combined.len() {
                let (a, b) = pair_at(photos_f32, axis.slot(step), px);
                combined[clen] = (a - b).abs();
                clen += 1;
            }
        }
    }
    let direct = if clen > 0 {
        second_largest(&combined[..clen])
    } else {
        d_x.max(d_y)
    };
    let indirect = (contrast - direct).max(0.0);

    let floor = REACH_NOISE_MULT * noise;
    let cx = wide_pairs_consistent(photos_f32, x_axis, px, d_x);
    let cy = wide_pairs_consistent(photos_f32, y_axis, px, d_y);

    let fallback = cx.is_none() || cy.is_none() || nx == 0 || ny == 0;
    let reached = if fallback {
        contrast >= min_contrast
    } else {
        d_x > floor && d_y > floor && cx == Some(true) && cy == Some(true)
    };

    DirectStats {
        direct,
        indirect,
        reached,
    }
}

/// Decides one bit according to step 3 of `direct-light-decides`.
///
/// When `direct > indirect`, the brighter photo wins once `|P - Q| >= need`.
/// Otherwise "on" requires `P - black > max(d, i) + margin` and "off" requires
/// `P - black < min(d, i) - margin`; readings in between stay [`BitVote::Undecided`].
#[inline]
pub(crate) fn vote_bit(
    a: f32,
    b: f32,
    black: f32,
    direct: f32,
    indirect: f32,
    need: f32,
    noise: f32,
) -> BitVote {
    if direct > indirect {
        if (a - b).abs() < need {
            BitVote::Undecided
        } else if a > b {
            BitVote::On
        } else {
            BitVote::Off
        }
    } else {
        let p = a - black;
        let hi = direct.max(indirect);
        let lo = direct.min(indirect);
        let margin = (2.0 * noise).max(0.5);
        if p > hi + margin {
            BitVote::On
        } else if p < lo - margin {
            BitVote::Off
        } else {
            BitVote::Undecided
        }
    }
}

/// Inputs for bounced-light sign-reversal ("glow") detection.
pub(crate) struct GlowInput<'a> {
    /// Camera width.
    pub width: u32,
    /// Camera height.
    pub height: u32,
    /// Exposure-normalized photos.
    pub photos_f32: &'a [Option<Vec<f32>>],
    /// Raw solid white photo (for clipping guard).
    pub raw_white: &'a Gray,
    /// Exposure-normalized white minus black contrast per pixel.
    pub contrast: &'a [f32],
    /// Per-pixel direct light estimate (`f32`).
    pub direct: &'a [f32],
    /// Per-pixel indirect (bounced) rest (`f32`).
    pub indirect: &'a [f32],
    /// Per-pixel reachability flag.
    pub reached: &'a [bool],
    /// Per-pixel sharpness image (`crate::focus`).
    pub sharp: &'a Rgba,
    /// Estimated sensor noise level.
    pub noise: f32,
    /// X axis layout.
    pub x_axis: AxisLayout,
    /// Y axis layout.
    pub y_axis: AxisLayout,
}

/// Computes per-tile median kept contrast at 8 px stripes (`sharp` channel 1) to guard against
/// confusing lens blur with bounced-light glow.
fn tile_blur_flags(sharp: &Rgba, w: u32, h: u32) -> (u32, Vec<bool>) {
    let cols = w.div_ceil(BLUR_TILE);
    let rows = h.div_ceil(BLUR_TILE);
    let mut vals: Vec<Vec<u8>> = vec![Vec::new(); (cols * rows) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let v = sharp.data[i * 4 + 1];
            if v != crate::focus::UNKNOWN {
                let c = (y / BLUR_TILE) * cols + (x / BLUR_TILE);
                vals[c as usize].push(v);
            }
        }
    }
    let flags = vals
        .into_iter()
        .map(|mut v| {
            if v.len() < 8 {
                return false;
            }
            v.sort_unstable();
            v[v.len() / 2] < BLUR_HELD_RATIO
        })
        .collect();
    (cols, flags)
}

/// Checks whether wide-pair sign at `(x, y)` disagrees with a strong majority of reached
/// neighbours at radius `r` (`d > i` and `|P - Q| >= floor`).
///
/// Returns `Some(true)` when neighbours strongly oppose the pixel, `Some(false)` when they
/// strongly agree or split (indicating a real stripe edge), and `None` if no reached neighbours
/// were found.
fn wide_pair_opposes_neighbours(
    input: &GlowInput<'_>,
    x: u32,
    y: u32,
    slot: usize,
    floor: f32,
) -> Option<bool> {
    let w = input.width as i32;
    let h = input.height as i32;
    let idx = (y * input.width + x) as usize;
    let (pa, pb) = pair_at(input.photos_f32, slot, idx);
    let diff = pa - pb;
    if diff.abs() < floor {
        return None;
    }
    let my_sign = diff > 0.0;
    let mut saw_any = false;
    for r in [4i32, 12, 24] {
        let mut total = 0usize;
        let mut opposite = 0usize;
        for (dx, dy) in [
            (-r, 0),
            (r, 0),
            (0, -r),
            (0, r),
            (-r, -r),
            (r, -r),
            (-r, r),
            (r, r),
        ] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let ni = (ny as u32 * input.width + nx as u32) as usize;
            if !input.reached[ni] || input.direct[ni] <= input.indirect[ni] {
                continue;
            }
            let (na, nb) = pair_at(input.photos_f32, slot, ni);
            let ndiff = na - nb;
            if ndiff.abs() < floor {
                continue;
            }
            total += 1;
            if (ndiff > 0.0) != my_sign {
                opposite += 1;
            }
        }
        if total >= MIN_NEIGHBOURS {
            saw_any = true;
            if opposite as f32 / total as f32 >= NEIGHBOUR_CONSENSUS {
                return Some(true);
            }
        }
    }
    saw_any.then_some(false)
}

/// Detects pixels where bounced light switched the sign of wide stripes ("glow").
///
/// Marks `255` in the returned camera-resolution mask where indirect light beats direct light
/// (or reaches at least half of it) and a wide stripe swings strongly with opposite sign to
/// surrounding reached pixels, without falsely flagging normal stripe edges or out-of-focus blur.
pub(crate) fn detect_glow(input: &GlowInput<'_>) -> Gray {
    let (w, h) = (input.width, input.height);
    let mut out = Gray::new(w, h);
    if w == 0 || h == 0 {
        return out;
    }
    let floor = (REACH_NOISE_MULT * input.noise).max(2.0);
    let (blur_cols, blurred_tile) = tile_blur_flags(input.sharp, w, h);

    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if input.raw_white.data[i] >= CLIPPED || input.contrast[i] < floor {
                continue;
            }
            let d = input.direct[i];
            let ind = input.indirect[i];
            // Require meaningful indirect light so clean direct-light edges never flag as glow.
            if ind <= d * 0.5 || ind < floor {
                continue;
            }
            let tile_idx = ((y / BLUR_TILE) * blur_cols + (x / BLUR_TILE)) as usize;
            let is_blurred = blurred_tile.get(tile_idx).copied().unwrap_or(false);

            let mut flipped = false;
            let mut strong_unreached_bounce = false;
            for axis in [input.x_axis, input.y_axis] {
                if axis.count < MIN_DIRECT_PAIRS as u32 {
                    continue;
                }
                let wide_n = (axis.count as usize).min(3);
                for step in 0..wide_n {
                    let slot = axis.slot(step);
                    let (pa, pb) = pair_at(input.photos_f32, slot, i);
                    if (pa - pb).abs() < floor {
                        continue;
                    }
                    match wide_pair_opposes_neighbours(input, x, y, slot, floor) {
                        Some(true) => {
                            flipped = true;
                            break;
                        }
                        Some(false) => {}
                        None => {
                            // Unreached glowing shadow with no nearby direct-lit pixels to vote:
                            // strong wide-stripe bounce without direct light flags as glow unless
                            // the tile is simply out of focus.
                            if !input.reached[i] && ind > d && !is_blurred {
                                strong_unreached_bounce = true;
                            }
                        }
                    }
                }
                if flipped {
                    break;
                }
            }
            if flipped || (strong_unreached_bounce && !input.reached[i] && d <= floor) {
                out.set(x, y, 255);
            }
        }
    }
    out
}

fn median_f32(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    let mid = vals.len() / 2;
    let (_, m, _) = vals.select_nth_unstable_by(mid, f32::total_cmp);
    *m
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::graycode::{Axis, DecodeSettings, Decoder, GrayCode, PatternFrame};

    #[test]
    fn second_largest_ignores_single_seam_dip_and_noise_spike() {
        assert_eq!(second_largest(&[]), 0.0);
        assert_eq!(second_largest(&[42.0]), 42.0);
        assert_eq!(second_largest(&[100.0, 100.0, 0.0, 98.0]), 100.0);
        assert_eq!(second_largest(&[10.0, 12.0, 200.0, 11.0]), 12.0);
    }

    #[test]
    fn vote_bit_applies_direct_and_indirect_thresholds() {
        // Direct dominates: brighter photo wins once |a - b| >= need.
        assert_eq!(
            vote_bit(120.0, 80.0, 10.0, 40.0, 5.0, 8.0, 0.5),
            BitVote::On
        );
        assert_eq!(
            vote_bit(80.0, 120.0, 10.0, 40.0, 5.0, 8.0, 0.5),
            BitVote::Off
        );
        assert_eq!(
            vote_bit(102.0, 98.0, 10.0, 40.0, 5.0, 8.0, 0.5),
            BitVote::Undecided
        );

        // Indirect dominates (d = 10, i = 40, black = 20):
        // "on" only over max(d, i) = 40 (+ margin), "off" only under min(d, i) = 10 (- margin).
        assert_eq!(
            vote_bit(70.0, 20.0, 20.0, 10.0, 40.0, 6.0, 0.5),
            BitVote::On
        );
        assert_eq!(
            vote_bit(20.0, 70.0, 20.0, 10.0, 40.0, 6.0, 0.5),
            BitVote::Off
        );
        assert_eq!(
            vote_bit(30.0, 60.0, 20.0, 10.0, 40.0, 6.0, 0.5),
            BitVote::Undecided
        );
        assert_eq!(
            vote_bit(60.0, 30.0, 20.0, 10.0, 40.0, 6.0, 0.5),
            BitVote::Undecided
        );
    }

    #[test]
    fn dark_wood_reads_while_glowing_shadow_is_rejected_and_flagged() {
        // 128 x 64 projector seen 1:1.
        // Left half: dark wood (black=10, direct=12, indirect=0) -> previously dropped by min_contrast 20.
        // Right half: shadow that merely glows from a white wall (black=15, direct=0, indirect=50).
        // Inside x in [80..112], y in [16..48], wide stripes bounce with inverted sign from a bright wall.
        let (w, h) = (128, 64);
        let code = GrayCode::new(w, h);
        let mut dec = Decoder::new(&code, w, h);
        for (k, frame) in code.frames().iter().enumerate() {
            let pat = code.render(frame);
            let photo = Gray::from_fn(w, h, |x, y| {
                if x < 64 {
                    let on = f32::from(pat.get(x, y)) / 255.0;
                    (10.0 + 12.0 * on).round() as u8
                } else {
                    let base: f64 = match *frame {
                        PatternFrame::White => 65.0,
                        PatternFrame::Black => 15.0,
                        PatternFrame::Bit {
                            axis: Axis::X,
                            bit,
                            inverted,
                        } if bit >= 5 => {
                            let inv_on = if inverted { 1.0 } else { 0.0 };
                            15.0 + 50.0 * inv_on
                        }
                        PatternFrame::Bit { .. } => 40.0,
                    };
                    base.round() as u8
                }
            });
            dec.add(k, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        // Dark wood is reached and decoded accurately.
        let p_wood = scan
            .correspondence
            .get(32, 32)
            .unwrap_or_else(|| panic!("dark wood decoded"));
        assert!((p_wood.x - 32.5).abs() <= 1.0);
        assert!((p_wood.y - 32.5).abs() <= 1.0);
        assert!(scan.direct.get(32, 32) >= 10);

        // Glowing shadow has high white-black (50) yet near-zero direct light -> NOT decoded, flagged glow.
        assert!(scan.correspondence.get(96, 32).is_none());
        assert!(scan.direct.get(96, 32) <= 2);
        assert!(scan.indirect.get(96, 32) >= 40);
        assert_eq!(scan.glow.get(96, 32), 255);
    }

    #[test]
    fn switched_wide_pair_opposing_neighbours_flags_glow_without_guessing() {
        let (w, h) = (128, 64);
        let code = GrayCode::new(w, h);
        let mut dec = Decoder::new(&code, w, h);
        for (k, frame) in code.frames().iter().enumerate() {
            let pat = code.render(frame);
            let photo = Gray::from_fn(w, h, |x, y| {
                // Keep the patch well inside x < 64 so neighbours on all sides share bit 6 = 0.
                let in_patch = (28..36).contains(&x) && (24..40).contains(&y);
                let direct_on = f32::from(pat.get(x, y)) / 255.0;
                if in_patch {
                    // Weak direct light (20) beaten by strong opposite-sign bounce (60) on bit 6,
                    // while finer stripes average to 0.5 on the reflecting wall.
                    let bounced_on = match *frame {
                        PatternFrame::White => 1.0,
                        PatternFrame::Black => 0.0,
                        PatternFrame::Bit {
                            axis: Axis::X,
                            bit: 6,
                            ..
                        } => 1.0 - direct_on,
                        PatternFrame::Bit { .. } => 0.5,
                    };
                    (15.0 + 20.0 * direct_on + 60.0 * bounced_on).round() as u8
                } else {
                    (15.0 + 120.0 * direct_on).round() as u8
                }
            });
            dec.add(k, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        assert_eq!(scan.glow.get(32, 32), 255);
        assert!(scan.correspondence.get(32, 32).is_none());
        assert_eq!(scan.glow.get(16, 32), 0);
        assert!(scan.correspondence.get(16, 32).is_some());
    }

    /// The bench of `direct-light-decides`: a white wall lights a side wall. Wrong readings
    /// fall to a quarter of the brightness rule's (in fact to none) and correct ones do not fall.
    #[test]
    fn a_white_wall_lighting_a_side_wall_gives_a_quarter_of_the_wrong_readings() {
        // A 256 x 64 projector seen one to one. Left half (x < 128): the white wall, lit only
        // directly (black 15, stripes 120). Right half: the side wall, lit weakly (30) by the
        // projector and strongly (60) by light bounced off the whole white wall. Bounced light
        // is the white wall's mean brightness in each photo: half lit for every stripe except
        // the widest across, which the white wall never shows and its inverse always shows, so
        // the bounce flips that stripe on the side wall.
        let (w, h) = (256u32, 64u32);
        let code = GrayCode::new(w, h);
        let photos: Vec<Gray> = code
            .frames()
            .iter()
            .map(|frame| {
                let pat = code.render(frame);
                let lit_share = (0..h)
                    .flat_map(|y| (0..128).map(move |x| (x, y)))
                    .map(|(x, y)| f64::from(pat.get(x, y)) / 255.0)
                    .sum::<f64>()
                    / f64::from(128 * h);
                let bounce = (60.0 * lit_share).round();
                Gray::from_fn(w, h, |x, y| {
                    let on = f64::from(pat.get(x, y)) / 255.0;
                    let v = if x < 128 {
                        15.0 + 120.0 * on
                    } else {
                        15.0 + 30.0 * on + bounce
                    };
                    v.round() as u8
                })
            })
            .collect();
        let mut dec = Decoder::new(&code, w, h);
        for (k, p) in photos.iter().enumerate() {
            dec.add(k, p);
        }
        let scan = dec.finish(&DecodeSettings::default());

        // The brightness rule: white minus black over `min_contrast`, then each stripe read
        // against its inverse with `need = min_bit_contrast + contrast * min_bit_ratio`.
        let s = DecodeSettings::default();
        let (bx, by) = code.bits();
        let brightness_rule = |x: u32, y: u32| -> Option<(f32, f32)> {
            let at = |k: usize| f32::from(photos[k].get(x, y));
            let contrast = at(0) - at(1);
            if contrast < f32::from(s.min_contrast) {
                return None;
            }
            let need = f32::from(s.min_bit_contrast) + contrast * s.min_bit_ratio as f32;
            let mut coords = [0.0f32; 2];
            for (c, (base, n)) in [(2usize, bx), (2 + 2 * bx as usize, by)]
                .into_iter()
                .enumerate()
            {
                let r = crate::graycode::decode_axis_f32(0, n, need, |step| {
                    (at(base + 2 * step), at(base + 2 * step + 1))
                });
                if r.unknown + s.min_bits.min(n) > n {
                    return None;
                }
                coords[c] = r.coord();
            }
            Some((coords[0], coords[1]))
        };

        // A reading is correct within 2 projector pixels of the truth (the pixel's middle) on
        // both axes, wrong beyond that.
        let (mut old_ok, mut old_wrong, mut new_ok, mut new_wrong) = (0u32, 0u32, 0u32, 0u32);
        for y in 0..h {
            for x in 0..w {
                let (tx, ty) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                if let Some((ox, oy)) = brightness_rule(x, y) {
                    if (f64::from(ox) - tx).abs().max((f64::from(oy) - ty).abs()) <= 2.0 {
                        old_ok += 1;
                    } else {
                        old_wrong += 1;
                    }
                }
                if let Some(p) = scan.correspondence.get(x, y) {
                    if (p.x - tx).abs().max((p.y - ty).abs()) <= 2.0 {
                        new_ok += 1;
                    } else {
                        new_wrong += 1;
                    }
                }
            }
        }
        // The bench shows the fault: the brightness rule reads the whole side wall 128 px out.
        assert!(old_wrong >= 8000, "brightness rule wrong {old_wrong}");
        assert!(
            new_wrong * 4 <= old_wrong,
            "wrong readings {new_wrong} against {old_wrong} before"
        );
        // Flipping the widest bit mirrors a place about the seam, so the brightness rule gets the
        // one column beside the seam "right" by luck (128 reads as 127): that column is not owed.
        assert!(
            new_ok + h >= old_ok,
            "correct readings {new_ok} against {old_ok} before"
        );
        assert!(old_ok >= 8000, "the white wall reads: {old_ok}");
    }
}
