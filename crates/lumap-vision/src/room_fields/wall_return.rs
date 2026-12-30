//! Compact persistence, auto-exposure helpers, and 3x3 colour compensation built on top of
//! [`super::gives_back::GivesBack`] (`what-the-wall-gives-back`).
//!
//! [`GivesBack`] stores 36 bytes per projector pixel (`[[f32; 3]; 3]`), roughly 75 MB at
//! 1920x1080. This module packs it into a versioned 10-byte-per-pixel binary form (a 3.6x
//! reduction) where unknown spots remain explicitly unknown (`None`, never grey), builds the
//! unlit-region mask needed when a camera changes exposure between shots, and solves the
//! 3x3 mix to compensate projected colours for coloured walls and camera/projector crosstalk.

use super::gives_back::GivesBack;
use crate::exposure::CLIPPED;
use crate::image::Gray;
use std::fmt;

/// Magic header identifying a serialized [`PackedWallReturn`] blob (`version 1`).
pub const MAGIC: &[u8; 4] = b"LWR1";
/// Byte size of the fixed header before per-pixel records.
const HEADER_LEN: usize = 20;
/// Bytes per projector pixel in packed form: 9 quantized matrix entries + 1 validity flag.
const BYTES_PER_PIXEL: usize = 10;
/// Default max `(white - black)` luma lift (0..=255) for a pixel to count as unlit.
pub const DEFAULT_UNLIT_MAX_LIFT: u8 = 4;
/// Minimum unlit pixels required to trust a linear exposure gain ratio.
pub const MIN_UNLIT_PIXELS: usize = 64;
/// Minimum matrix determinant magnitude accepted before refusing inversion as singular.
const MIN_DET: f32 = 1e-6;

/// Plain-English message shown when a feature needs wall colours on a scan taken without them.
pub const RESCAN_FOR_COLOUR_MSG: &str = "Scan again to measure your wall's colour.";

/// Plain-English status returned when unpacking a saved [`PackedWallReturn`] blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallReturnError {
    /// File was shorter than the fixed header.
    TruncatedHeader,
    /// Magic bytes did not match [`MAGIC`].
    BadMagic,
    /// Pixel dimensions or scale factor were invalid.
    InvalidHeader,
    /// Remaining byte count did not match `width * height * 10`.
    LengthMismatch,
}

impl fmt::Display for WallReturnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader => f.write_str("Saved wall colour data is cut short."),
            Self::BadMagic => f.write_str("Saved wall colour data is not in a known format."),
            Self::InvalidHeader => f.write_str("Saved wall colour header is invalid."),
            Self::LengthMismatch => f.write_str("Saved wall colour size does not match header."),
        }
    }
}

impl std::error::Error for WallReturnError {}

/// Coverage summary for a measured wall-return map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallReturnSummary {
    /// Pixels with a valid 3x3 colour-return matrix.
    pub measured: usize,
    /// Pixels left unknown (too dark, burnt out, or shiny).
    pub unknown: usize,
    /// Total projector pixels (`width * height`).
    pub total: usize,
    /// Median `(R + G + B) / W` additivity ratio copied from [`GivesBack::adds_up`].
    pub adds_up: f32,
}

impl WallReturnSummary {
    /// Share of projector pixels with known colour return (`0.0..=1.0`).
    #[must_use]
    pub fn coverage(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.measured as f32 / self.total as f32
        }
    }

    /// True when at least 5 % of the projector's picture has known colour return.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        self.coverage() >= 0.05
    }
}

/// Compact, serializable wall colour-return map (10 bytes per projector pixel).
#[derive(Debug, Clone, PartialEq)]
pub struct PackedWallReturn {
    /// Width in projector pixels.
    pub width: u32,
    /// Height in projector pixels.
    pub height: u32,
    /// Median additivity ratio copied from [`GivesBack::adds_up`].
    pub adds_up: f32,
    /// Maximum matrix entry represented by `255`.
    pub max_scale: f32,
    /// Per-pixel records (`width * height * 10` bytes): 9 `u8` mix values + 1 flag (`1` valid,
    /// `0` unknown).
    packed: Vec<u8>,
}

impl PackedWallReturn {
    /// Packs a [`GivesBack`] into 10 bytes per pixel, preserving unknown spots as `None`.
    #[must_use]
    pub fn pack(gb: &GivesBack) -> Self {
        let total = gb.width as usize * gb.height as usize;
        let mut max_scale = 0.0_f32;
        for y in 0..gb.height {
            for x in 0..gb.width {
                if let Some(mix) = gb.get(x, y) {
                    for row in mix {
                        for v in row {
                            if v.is_finite() {
                                max_scale = max_scale.max(v);
                            }
                        }
                    }
                }
            }
        }
        let max_scale = if max_scale > 0.0 { max_scale } else { 1.0 };
        let inv = 255.0 / max_scale;
        let mut packed = vec![0u8; total * BYTES_PER_PIXEL];
        for y in 0..gb.height {
            for x in 0..gb.width {
                let Some(mix) = gb.get(x, y) else {
                    continue;
                };
                let off = (y as usize * gb.width as usize + x as usize) * BYTES_PER_PIXEL;
                for r in 0..3 {
                    for k in 0..3 {
                        packed[off + r * 3 + k] =
                            (mix[r][k].max(0.0) * inv).round().clamp(0.0, 255.0) as u8;
                    }
                }
                packed[off + 9] = 1;
            }
        }
        Self {
            width: gb.width,
            height: gb.height,
            adds_up: gb.adds_up,
            max_scale,
            packed,
        }
    }

    /// Reads the quantized 3x3 mix at projector pixel `(x, y)`, or `None` if unknown or out of
    /// bounds.
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> Option<[[f32; 3]; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let off = (y as usize * self.width as usize + x as usize) * BYTES_PER_PIXEL;
        if self.packed.get(off + 9).copied().unwrap_or(0) == 0 {
            return None;
        }
        let step = self.max_scale / 255.0;
        Some(std::array::from_fn(|r| {
            std::array::from_fn(|k| f32::from(self.packed[off + r * 3 + k]) * step)
        }))
    }

    /// Returns measured vs unknown pixel counts for this map.
    #[must_use]
    pub fn summary(&self) -> WallReturnSummary {
        let total = self.width as usize * self.height as usize;
        let measured = self
            .packed
            .chunks_exact(BYTES_PER_PIXEL)
            .filter(|c| c[9] != 0)
            .count();
        WallReturnSummary {
            measured,
            unknown: total.saturating_sub(measured),
            total,
            adds_up: self.adds_up,
        }
    }

    /// Encodes the header and packed pixel records into a little-endian byte buffer.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.packed.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&self.adds_up.to_le_bytes());
        out.extend_from_slice(&self.max_scale.to_le_bytes());
        out.extend_from_slice(&self.packed);
        out
    }

    /// Decodes a [`PackedWallReturn`] from bytes written by [`Self::to_bytes`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, WallReturnError> {
        if bytes.len() < HEADER_LEN {
            return Err(WallReturnError::TruncatedHeader);
        }
        if &bytes[0..4] != MAGIC {
            return Err(WallReturnError::BadMagic);
        }
        let width = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let height = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let adds_up = f32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let max_scale = f32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        if !adds_up.is_finite() || !max_scale.is_finite() || max_scale <= 0.0 {
            return Err(WallReturnError::InvalidHeader);
        }
        let Some(expected) = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(BYTES_PER_PIXEL))
        else {
            return Err(WallReturnError::InvalidHeader);
        };
        let rest = &bytes[HEADER_LEN..];
        if rest.len() != expected {
            return Err(WallReturnError::LengthMismatch);
        }
        Ok(Self {
            width,
            height,
            adds_up,
            max_scale,
            packed: rest.to_vec(),
        })
    }

    /// Total serialized byte size in memory or on disk.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        HEADER_LEN + self.packed.len()
    }
}

/// Builds an unlit-region mask (`255` = projector did not light this pixel, `0` = lit or burnt)
/// for [`GivesBack::measure`] when a camera changes exposure between the six photos.
#[must_use]
pub fn build_unlit_mask(white: &Gray, black: &Gray, max_lift: u8) -> Gray {
    let (w, h) = (white.width, white.height);
    if (black.width, black.height) != (w, h) || !white.is_consistent() || !black.is_consistent() {
        return Gray::new(w, h);
    }
    Gray::from_fn(w, h, |x, y| {
        let wp = white.get(x, y);
        let bp = black.get(x, y);
        if wp >= CLIPPED || bp >= CLIPPED {
            return 0;
        }
        if wp.abs_diff(bp) <= max_lift {
            255
        } else {
            0
        }
    })
}

/// Inverts a 3x3 colour-return matrix (`mix[cam][proj]`). Returns `None` if singular or
/// non-finite.
#[must_use]
pub fn invert_mix(m: [[f32; 3]; 3]) -> Option<[[f32; 3]; 3]> {
    let c00 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let c01 = -(m[1][0] * m[2][2] - m[1][2] * m[2][0]);
    let c02 = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det = m[0][0] * c00 + m[0][1] * c01 + m[0][2] * c02;
    if !det.is_finite() || det.abs() < MIN_DET {
        return None;
    }
    let inv = 1.0 / det;
    let out = [
        [
            c00 * inv,
            -(m[0][1] * m[2][2] - m[0][2] * m[2][1]) * inv,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv,
        ],
        [
            c01 * inv,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv,
            -(m[0][0] * m[1][2] - m[0][2] * m[1][0]) * inv,
        ],
        [
            c02 * inv,
            -(m[0][0] * m[2][1] - m[0][1] * m[2][0]) * inv,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv,
        ],
    ];
    out.iter().flatten().all(|v| v.is_finite()).then_some(out)
}

/// Solves the projector linear RGB needed to make a spot with colour-return matrix `mix` appear
/// as `desired_linear`, clamped to `[0.0, 1.0]` while preserving hue when scaling down.
#[must_use]
pub fn compensate_rgb(mix: [[f32; 3]; 3], desired_linear: [f32; 3]) -> Option<[f32; 3]> {
    let inv = invert_mix(mix)?;
    let mut raw = [0.0_f32; 3];
    for r in 0..3 {
        raw[r] = inv[r][0] * desired_linear[0]
            + inv[r][1] * desired_linear[1]
            + inv[r][2] * desired_linear[2];
        if !raw[r].is_finite() {
            return None;
        }
        raw[r] = raw[r].max(0.0);
    }
    let peak = raw[0].max(raw[1]).max(raw[2]);
    let scale = if peak > 1.0 { 1.0 / peak } else { 1.0 };
    Some([raw[0] * scale, raw[1] * scale, raw[2] * scale])
}

/// Fraction of reflected energy sitting off the diagonal (`0.0` = pure uncoupled RGB channels).
#[must_use]
pub fn crosstalk_share(mix: [[f32; 3]; 3]) -> f32 {
    let mut diag = 0.0_f32;
    let mut total = 0.0_f32;
    for (r, row) in mix.iter().enumerate() {
        for (k, &v) in row.iter().enumerate() {
            let clean = v.max(0.0);
            total += clean;
            if r == k {
                diag += clean;
            }
        }
    }
    if total <= 0.0 {
        0.0
    } else {
        ((total - diag) / total).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn sample_packed(w: u32, h: u32, valid: bool) -> PackedWallReturn {
        let total = (w * h) as usize;
        let mut packed = vec![0u8; total * BYTES_PER_PIXEL];
        if valid {
            // Identity-like diagonal matrix at (0, 0).
            packed[0] = 255;
            packed[4] = 200;
            packed[8] = 150;
            packed[9] = 1;
        }
        PackedWallReturn {
            width: w,
            height: h,
            adds_up: 0.98,
            max_scale: 0.8,
            packed,
        }
    }

    #[test]
    fn packed_wall_return_round_trips_and_keeps_unknown_as_none() {
        let orig = sample_packed(4, 2, true);
        assert_eq!(orig.byte_len(), HEADER_LEN + 8 * BYTES_PER_PIXEL);
        let bytes = orig.to_bytes();
        let back = PackedWallReturn::from_bytes(&bytes).unwrap();
        assert_eq!(back, orig);
        let m0 = back.get(0, 0).unwrap();
        assert!((m0[0][0] - 0.8).abs() < 1e-3);
        assert!(back.get(1, 0).is_none(), "unmeasured pixel stays None");
        let sum = back.summary();
        assert_eq!((sum.measured, sum.unknown, sum.total), (1, 7, 8));
        assert!(sum.is_usable());
    }

    #[test]
    fn invalid_and_truncated_blobs_fail_cleanly() {
        assert_eq!(
            PackedWallReturn::from_bytes(b"short"),
            Err(WallReturnError::TruncatedHeader)
        );
        let mut bad = sample_packed(2, 2, false).to_bytes();
        bad[0] = b'X';
        assert_eq!(
            PackedWallReturn::from_bytes(&bad),
            Err(WallReturnError::BadMagic)
        );
        let mut cut = sample_packed(2, 2, false).to_bytes();
        cut.pop();
        assert_eq!(
            PackedWallReturn::from_bytes(&cut),
            Err(WallReturnError::LengthMismatch)
        );
    }

    #[test]
    fn build_unlit_mask_marks_dark_stable_border_and_skips_lit_or_burnt() {
        let white = Gray::from_fn(4, 1, |x, _| match x {
            0 => 20,  // unlit
            1 => 180, // lit
            2 => 254, // burnt
            _ => 22,  // unlit within lift
        });
        let black = Gray::from_fn(4, 1, |x, _| if x == 2 { 254 } else { 20 });
        let mask = build_unlit_mask(&white, &black, DEFAULT_UNLIT_MAX_LIFT);
        assert_eq!(mask.data, vec![255, 0, 0, 255]);
    }

    #[test]
    fn invert_and_compensate_undo_crosstalk_and_refuse_singular() {
        let mix = [[0.80, 0.12, 0.04], [0.08, 0.65, 0.10], [0.03, 0.09, 0.50]];
        assert!(crosstalk_share(mix) > 0.15);
        let desired = [0.20, 0.20, 0.20];
        let proj = compensate_rgb(mix, desired).unwrap();
        for (r, row) in mix.iter().enumerate() {
            let got = row[0] * proj[0] + row[1] * proj[1] + row[2] * proj[2];
            assert!((got - desired[r]).abs() < 1e-4, "row {r}: {got}");
        }
        let singular = [[0.0; 3]; 3];
        assert!(invert_mix(singular).is_none());
        assert!(compensate_rgb(singular, desired).is_none());
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn empty_summary_is_not_usable_and_message_is_plain() {
        let empty = sample_packed(4, 4, false).summary();
        assert!(!empty.is_usable());
        assert_eq!(empty.coverage(), 0.0);
        assert!(RESCAN_FOR_COLOUR_MSG.contains("Scan again"));
    }
}
