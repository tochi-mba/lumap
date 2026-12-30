//! Whole-scan quality warnings for virtual-camera exposure swings, high ambient room floor,
//! and collapsed pixel decodes.

use crate::Gray;

/// Severe whole-scan gain spread (`max / min > 2.2`).
pub const MAX_GAIN_RATIO: f64 = 2.2;
/// Severe jump between adjacent stripe-pair gains (`> 1.8x`).
pub const MAX_ADJACENT_GAIN_RATIO: f64 = 1.8;
/// Ambient floor threshold on sensor-level `black.png` mean (`0..=255`).
pub const HIGH_AMBIENT_FLOOR: f64 = 20.0;
/// Valid decoded camera-pixel fraction below which a scan is collapsed.
pub const MIN_VALID_DECODE: f64 = 0.08;

/// Whole-scan quality warning surfaced before trusting surfaces or room geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct ScanWarning {
    /// Short stable code (`"exposure_swing"`, `"ambient_floor"`, `"collapsed_decode"`).
    pub kind: &'static str,
    /// Plain-English explanation and actionable fix for the user.
    pub text: String,
}

/// Detects severe auto-exposure gain swings across scan photos (e.g. phone/virtual cameras).
#[must_use]
pub fn exposure_swing_warning(gains: &[f64]) -> Option<ScanWarning> {
    let valid: Vec<f64> = gains
        .iter()
        .copied()
        .filter(|g| g.is_finite() && *g > 0.0)
        .collect();
    if valid.len() < 2 {
        return None;
    }
    let (mut min_g, mut max_g, mut max_adj) = (f64::INFINITY, 0.0_f64, 1.0_f64);
    for &g in &valid {
        min_g = min_g.min(g);
        max_g = max_g.max(g);
    }
    for w in valid.windows(2) {
        let (lo, hi) = if w[0] <= w[1] {
            (w[0], w[1])
        } else {
            (w[1], w[0])
        };
        max_adj = max_adj.max(hi / lo);
    }
    let ratio = max_g / min_g;
    if ratio <= MAX_GAIN_RATIO && max_adj <= MAX_ADJACENT_GAIN_RATIO {
        return None;
    }
    Some(ScanWarning {
        kind: "exposure_swing",
        text: format!(
            "The camera changed brightness mid-scan (gain swung {ratio:.1}x overall, \
             {max_adj:.1}x between adjacent pairs). Lock auto-exposure on the phone or \
             virtual camera, or use a USB webcam, then scan again."
        ),
    })
}

/// Detects a high ambient room floor on `black` (`mean > 20` in sensor levels).
#[must_use]
pub fn ambient_floor_warning(black: &Gray) -> Option<ScanWarning> {
    if black.data.is_empty() {
        return None;
    }
    let sum: u64 = black.data.iter().map(|&v| u64::from(v)).sum();
    let mean = sum as f64 / black.data.len() as f64;
    if mean <= HIGH_AMBIENT_FLOOR {
        return None;
    }
    Some(ScanWarning {
        kind: "ambient_floor",
        text: format!(
            "The room was bright with the projector black (black frame mean {mean:.0}/255). \
             Dim room lights, close curtains, or shield bounced light before scanning again."
        ),
    })
}

/// Detects a collapsed pixel decode (`valid_fraction < 0.08`) or missing lens fit on a poor scan.
#[must_use]
pub fn collapsed_decode_warning(valid_fraction: f64, has_lens_fit: bool) -> Option<ScanWarning> {
    let low = !valid_fraction.is_finite() || valid_fraction < MIN_VALID_DECODE;
    let missing_lens = !has_lens_fit && valid_fraction < 0.25;
    if !low && !missing_lens {
        return None;
    }
    let pct = if valid_fraction.is_finite() {
        valid_fraction.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    let why = if has_lens_fit {
        format!("Only {pct:.1} % of camera pixels decoded.")
    } else {
        format!("Only {pct:.1} % of camera pixels decoded and lens calibration failed.")
    };
    Some(ScanWarning {
        kind: "collapsed_decode",
        text: format!(
            "{why} The scan is too patchy to trust: dim room lights, lock camera exposure, \
             shield glare or bounce, and scan again."
        ),
    })
}

/// Collects all whole-scan quality warnings in plain English.
#[must_use]
pub fn scan_quality_warnings(
    gains: &[f64],
    black: &Gray,
    valid_fraction: f64,
    has_lens_fit: bool,
) -> Vec<ScanWarning> {
    [
        exposure_swing_warning(gains),
        ambient_floor_warning(black),
        collapsed_decode_warning(valid_fraction, has_lens_fit),
    ]
    .into_iter()
    .flatten()
    .collect()
}
