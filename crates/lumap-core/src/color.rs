//! Shared colour-space, luminance, easing, and hex RGB helpers.

use crate::crypto::hex_nibble;

/// Rec. 709 relative luminance weights `[R, G, B]`.
pub const REC709_LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// Computes Rec. 709 relative luminance from linear RGB channels.
#[must_use]
pub fn luma_rec709(r: f64, g: f64, b: f64) -> f64 {
    REC709_LUMA[0] * r + REC709_LUMA[1] * g + REC709_LUMA[2] * b
}

/// Converts an sRGB-encoded channel to linear light in IEEE `f64` precision.
///
/// Matches the software reference oracle formula exactly.
#[must_use]
pub fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts a linear-light channel to sRGB, clamped to `0.0..=1.0`.
#[must_use]
pub fn linear_to_srgb(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Converts an sRGB-encoded `f32` channel to linear light, clamped to `0.0..=1.0`.
#[must_use]
pub fn srgb_to_linear_f32(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts a linear-light `f32` channel to sRGB, clamped to `0.0..=1.0`.
#[must_use]
pub fn linear_to_srgb_f32(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Clamps `v` to `0.0..=1.0`, mapping non-finite values to `0.0`.
#[must_use]
pub fn clamp_unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Clamps `v` to `0.0..=1.0`, mapping non-finite values to `0.0`.
#[must_use]
pub fn clamp_unit_f32(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Cubic Hermite smoothstep curve clamped to `[0.0, 1.0]`.
#[must_use]
pub fn smoothstep(t: f64) -> f64 {
    let x = clamp_unit(t);
    x * x * (3.0 - 2.0 * x)
}

/// Cubic Hermite smoothstep curve clamped to `[0.0, 1.0]` in `f32`.
#[must_use]
pub fn smoothstep_f32(t: f32) -> f32 {
    let x = clamp_unit_f32(t);
    x * x * (3.0 - 2.0 * x)
}

/// Parses a 6-digit ASCII hex RGB string (`#rrggbb` or `rrggbb`) into `[r, g, b]` bytes.
#[must_use]
pub fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let trimmed = s.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let b = hex.as_bytes();
    if b.len() != 6 {
        return None;
    }
    let byte = |i: usize| Some((hex_nibble(b[i])? << 4) | hex_nibble(b[i + 1])?);
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// Formats `[r, g, b]` bytes as a lowercase `#rrggbb` string.
#[must_use]
pub fn format_hex_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rec709_luma_weights_sum_to_one() {
        let sum = luma_rec709(1.0, 1.0, 1.0);
        assert!((sum - 1.0).abs() < 1e-12);
        assert!((luma_rec709(1.0, 0.0, 0.0) - REC709_LUMA[0]).abs() < 1e-12);
    }

    #[test]
    fn srgb_round_trip_matches_endpoints_and_midtones() {
        assert!((srgb_to_linear(0.0)).abs() < 1e-12);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-12);
        assert!((linear_to_srgb(0.0)).abs() < 1e-12);
        assert!((linear_to_srgb(1.0) - 1.0).abs() < 1e-12);
        for step in 0..=20 {
            let v = f64::from(step) / 20.0;
            let back = linear_to_srgb(srgb_to_linear(v));
            assert!((back - v).abs() < 1e-12, "{v} -> {back}");
            let vf = v as f32;
            let back_f = linear_to_srgb_f32(srgb_to_linear_f32(vf));
            assert!((back_f - vf).abs() < 1e-6, "{vf} -> {back_f}");
        }
    }

    #[test]
    fn clamp_and_smoothstep_guard_non_finite() {
        assert!((clamp_unit(f64::NAN)).abs() < 1e-12);
        assert!((clamp_unit(f64::INFINITY)).abs() < 1e-12);
        assert!((clamp_unit(1.5) - 1.0).abs() < 1e-12);
        assert!((clamp_unit_f32(f32::NAN)).abs() < 1e-6);
        assert!((smoothstep(0.0)).abs() < 1e-12);
        assert!((smoothstep(0.5) - 0.5).abs() < 1e-12);
        assert!((smoothstep(1.0) - 1.0).abs() < 1e-12);
        assert!((smoothstep(f64::NAN)).abs() < 1e-12);
        assert!((smoothstep_f32(0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn hex_rgb_parses_and_formats() {
        assert_eq!(parse_hex_rgb("#e86f2c"), Some([0xe8, 0x6f, 0x2c]));
        assert_eq!(parse_hex_rgb("  38BDF8 "), Some([0x38, 0xbd, 0xf8]));
        assert_eq!(parse_hex_rgb("#12345"), None);
        assert_eq!(parse_hex_rgb("#12345g"), None);
        assert_eq!(parse_hex_rgb(""), None);
        assert_eq!(format_hex_rgb([0xe8, 0x6f, 0x2c]), "#e86f2c");
    }
}
