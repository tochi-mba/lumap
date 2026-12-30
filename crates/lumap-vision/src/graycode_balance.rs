//! Balanced coarsest Gray-code stripe pair so wide patterns light about half the rows
//! (preventing camera auto-exposure from pumping 2x-4x across a scan).
//!
//! For an axis of `n` rows with full bit count `B = bits(n)` and `K = 2^(B-1)`:
//! - The lower `B - 1` bits encode `r = v` for `v < K` and `r = 2K - 1 - v` for `v >= K`.
//! - When the raw top bit lights outside `40%..=60%` of the axis, we project
//!   `T(v) = top_bit XOR (r < m)`, with `m = n/2 - (n - K)` rounded to a multiple of `32`
//!   so `r < m` stays readable even when the finest 5 stripe pairs are lost.
//! - On decode, the lower bits are read first and `top_bit = T XOR (r < m)`. If an uncertain
//!   lower-bit band straddles `m`, the axis reading is marked unread cleanly.
//!
//! Old scans captured with unbalanced patterns decode identically via
//! [`GrayCode::with_balanced_top`]`(false)`.

use super::{direct, gray_to_bin, Axis, AxisReading, GrayCode};

/// Computes the balanced fold threshold `m` for an axis of length `n`, or `None` when the
/// raw coarsest bit already lights `40%..=60%` (or the axis is too small for a 32-row fold).
#[must_use]
pub fn threshold(n: u32) -> Option<u32> {
    let full = super::bits(n);
    if full <= 1 {
        return None;
    }
    let k = 1u32 << (full - 1);
    if n <= k {
        return None;
    }
    let unbalanced_lit = f64::from(n - k) / f64::from(n);
    if (0.4..=0.6).contains(&unbalanced_lit) {
        return None;
    }
    let raw_m = (n / 2).saturating_sub(n - k);
    let m = if k >= 32 {
        ((raw_m + 16) / 32) * 32
    } else {
        raw_m
    };
    let m = m.min(k);
    (m > 0).then_some(m)
}

/// True when coordinate `v`'s reflected lower-bit index `r` is strictly below `m`.
#[inline]
pub(crate) const fn lower_below(v: u32, top_bit: u32, m: u32) -> bool {
    let k = 1u32 << top_bit;
    let r = if v < k {
        v
    } else {
        (2 * k - 1).saturating_sub(v)
    };
    r < m
}

/// Fraction (`0.0..=1.0`) of positions along `axis` that `bit` lights on `code`.
pub(super) fn lit_fraction(code: &GrayCode, axis: Axis, bit: u32) -> f64 {
    let n = match axis {
        Axis::X => code.w,
        Axis::Y => code.h,
    };
    if n == 0 {
        return 0.0;
    }
    let bal = code.balance_for(axis, bit);
    let on = (0..n)
        .filter(|&v| {
            let mut lit = (((v ^ (v >> 1)) >> bit) & 1) != 0;
            if let Some(m) = bal {
                lit ^= lower_below(v, bit, m);
            }
            lit
        })
        .count();
    on as f64 / f64::from(n)
}

/// Adjusts the subpixel observation for a balanced coarsest stripe pair so `softread` sees
/// the un-flipped top-bit contrast. Near the fold edge `r == m`, weight is zeroed so the
/// balanced fold is never mistaken for the `K` seam.
pub(crate) fn adjust_top_pair_obs(
    rough_coord: f32,
    axis_size: u32,
    top_bit: u32,
    m: u32,
    obs: &mut f32,
    weight: &mut f32,
) {
    if !rough_coord.is_finite() || axis_size == 0 {
        return;
    }
    let v = (rough_coord.floor().max(0.0) as u32).min(axis_size - 1);
    if lower_below(v, top_bit, m) {
        *obs = -*obs;
    }
    let k = 1u32 << top_bit;
    let r = if v < k {
        v
    } else {
        (2 * k - 1).saturating_sub(v)
    };
    if r.abs_diff(m) <= 2 {
        *weight = 0.0;
    }
}

/// Decodes an axis whose coarsest bit (`top_bit`) was balanced with fold threshold `m`.
/// Lower bits are decoded first so `top_bit = T XOR (r < m)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn decode_axis_balanced(
    axis: direct::AxisLayout,
    photos_f32: &[Option<Vec<f32>>],
    px: usize,
    black: f32,
    direct_l: f32,
    indirect_l: f32,
    need: f32,
    noise: f32,
    (top_bit, m): (u32, u32),
) -> AxisReading {
    let unread = AxisReading {
        value: 0,
        unknown: top_bit + 1,
        on_edge: false,
    };
    if axis.count < 2 {
        return unread;
    }
    let vote = |step: usize| {
        let (a, b) = direct::pair_at(photos_f32, axis.slot(step), px);
        direct::vote_bit(a, b, black, direct_l, indirect_l, need, noise)
    };
    let t_on = match vote(0) {
        direct::BitVote::On => true,
        direct::BitVote::Off => false,
        direct::BitVote::Undecided => return unread,
    };
    let mut lower_g = 0u32;
    let mut unknown = axis.start;
    let top = axis.start + axis.count;
    for step in 1..axis.count as usize {
        let bit = top - 1 - step as u32;
        match vote(step) {
            direct::BitVote::On => lower_g |= 1 << bit,
            direct::BitVote::Off => {}
            direct::BitVote::Undecided => {
                unknown = bit + 1;
                break;
            }
        }
    }
    let r_val = gray_to_bin(lower_g);
    let (r_lo, r_hi) = if unknown >= 32 {
        (0u32, u32::MAX)
    } else {
        let mask_bits = (1u32 << unknown) - 1;
        let lo = r_val & !mask_bits;
        (lo, lo.saturating_add(1u32 << unknown))
    };
    let mask = if r_hi <= m {
        true
    } else if r_lo >= m {
        false
    } else {
        // Lower bits straddle the fold boundary `m`: mark unreadable cleanly.
        return unread;
    };
    let top_val = u32::from(t_on ^ mask);
    let full_g = (top_val << top_bit) | lower_g;
    AxisReading {
        value: gray_to_bin(full_g),
        unknown,
        on_edge: false,
    }
}

impl GrayCode {
    /// Returns a copy with balanced coarsest stripe pairs enabled or disabled.
    /// Use `false` to decode scans captured with legacy unbalanced patterns.
    #[must_use]
    pub fn with_balanced_top(mut self, balanced: bool) -> Self {
        if balanced {
            self.balance_x = threshold(self.w);
            self.balance_y = threshold(self.h);
        } else {
            self.balance_x = None;
            self.balance_y = None;
        }
        self
    }

    /// Fold threshold `m` when `(axis, bit)` is a balanced coarsest pair.
    pub(super) fn balance_for(&self, axis: Axis, bit: u32) -> Option<u32> {
        let (full, bal) = match axis {
            Axis::X => (self.bx + self.sx, self.balance_x),
            Axis::Y => (self.by + self.sy, self.balance_y),
        };
        (full > 0 && bit == full - 1).then_some(bal).flatten()
    }

    /// Returns `(top_bit, m)` when this axis's coarsest pair is balanced.
    pub(super) fn balance_top(&self, axis: Axis, start: u32, count: u32) -> Option<(u32, u32)> {
        let top = start + count.checked_sub(1)?;
        self.balance_for(axis, top).map(|m| (top, m))
    }

    /// True when the stripe pair `(axis, bit)` lights between `40%` and `60%` of the axis.
    #[must_use]
    pub fn is_pair_balanced(&self, axis: Axis, bit: u32) -> bool {
        (0.4..=0.6).contains(&lit_fraction(self, axis, bit))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{super::DecodeSettings, super::Decoder, super::Gray, super::PatternFrame, *};

    #[test]
    fn balanced_coarsest_pair_lights_half_and_roundtrips_standard_heights() {
        for rows in [720u32, 768, 800, 1080, 1200, 2160] {
            let code = GrayCode::new(16, rows);
            let top_y = code.full_bits().1 - 1;
            let share = lit_fraction(&code, Axis::Y, top_y);
            assert!(
                (0.45..=0.55).contains(&share),
                "rows={rows}: coarsest lit share {share:.3} outside 45%..=55%"
            );
            assert!(code.is_pair_balanced(Axis::Y, top_y));
            assert!(code.balance_for(Axis::Y, top_y).is_some());

            // Simulate a 16-column camera viewing every row 0..rows cleanly.
            let mut dec = Decoder::new(&code, 16, rows);
            for (i, frame) in code.frames().iter().enumerate() {
                let rendered = code.render(frame);
                let photo = Gray::from_fn(16, rows, |x, y| {
                    (20 + u16::from(rendered.get(x, y)) * 3 / 4) as u8
                });
                dec.add(i, &photo);
            }
            let scan = dec.finish(&DecodeSettings::default());
            for y in 0..rows {
                let got = scan
                    .correspondence
                    .get(8, y)
                    .unwrap_or_else(|| panic!("rows={rows}: row {y} dropped"));
                assert!(
                    (got.y - (f64::from(y) + 0.5)).abs() <= 0.6,
                    "rows={rows} y={y}: got {}",
                    got.y
                );
            }
        }
    }

    #[test]
    fn legacy_unbalanced_scan_still_decodes_every_row() {
        let rows = 720u32;
        let legacy = GrayCode::new(16, rows).with_balanced_top(false);
        let top_y = legacy.full_bits().1 - 1;
        assert!(legacy.balance_for(Axis::Y, top_y).is_none());
        let raw_share = lit_fraction(&legacy, Axis::Y, top_y);
        assert!(raw_share < 0.35, "legacy 720p raw share: {raw_share}");

        let mut dec = Decoder::new(&legacy, 16, rows);
        for (i, frame) in legacy.frames().iter().enumerate() {
            let rendered = legacy.render(frame);
            let photo = Gray::from_fn(16, rows, |x, y| {
                (20 + u16::from(rendered.get(x, y)) * 3 / 4) as u8
            });
            dec.add(i, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        for y in 0..rows {
            let got = scan
                .correspondence
                .get(8, y)
                .unwrap_or_else(|| panic!("legacy row {y} dropped"));
            assert!(
                (got.y - (f64::from(y) + 0.5)).abs() <= 0.6,
                "legacy y={y}: got {}",
                got.y
            );
        }
    }

    #[test]
    fn unread_lower_bits_straddling_fold_mark_pixel_unread() {
        // For n=1080, top_bit=10, m=480 (multiple of 32).
        let m = threshold(1080).unwrap();
        assert_eq!(m, 480);
        // Coarse band [448, 512) straddles 480 -> must be marked unread (unknown == 11).
        let axis = direct::AxisLayout {
            base: 0,
            start: 0,
            count: 11,
        };
        let mut photos: Vec<Option<Vec<f32>>> = Vec::new();
        // Top bit = On (clear), bits 9..=6 encode 448..512 (prefix of 480), bits 5..=0 ambiguous!
        let index = 480u32;
        let g480 = index ^ (index >> 1);
        for step in 0..11usize {
            let bit = 10 - step as u32;
            if step == 0 {
                photos.push(Some(vec![220.0]));
                photos.push(Some(vec![20.0]));
            } else if bit >= 6 {
                let on = ((g480 >> bit) & 1) != 0;
                photos.push(Some(vec![if on { 220.0 } else { 20.0 }]));
                photos.push(Some(vec![if on { 20.0 } else { 220.0 }]));
            } else {
                // Tied pair -> Undecided!
                photos.push(Some(vec![120.0]));
                photos.push(Some(vec![120.0]));
            }
        }
        let reading = decode_axis_balanced(axis, &photos, 0, 20.0, 200.0, 0.0, 30.0, 1.0, (10, m));
        assert_eq!(reading.unknown, 11, "band straddling m=480 must be unread");
        // Verify White/Black pattern frames remain unaffected by balancing.
        let code = GrayCode::new(16, 1080);
        assert_eq!(code.render(&PatternFrame::White).get(0, 0), 255);
        assert_eq!(code.render(&PatternFrame::Black).get(0, 0), 0);
    }
}
