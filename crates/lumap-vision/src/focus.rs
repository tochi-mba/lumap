//! How sharp the projector's picture is where it lands.
//!
//! A projector has a depth of field: a box near it, or a lamp well in front of the wall, gets a
//! soft picture where the wall's is sharp, and text or a clock put there cannot be read. A scan
//! already shows stripes from 2 px to the whole picture, so for every camera pixel the contrast
//! of the fine stripes over that of the coarse ones says how much detail survives there. Both
//! come from photos of the same mean brightness (a pattern and its inverse each light half the
//! projector), so a phone's exposure, which moves between photos, cancels out; white over black
//! would not (in daylight the exposure shifts between them).

use crate::Rgba;

/// The stripe widths measured, projector pixels, finest first: one channel each.
pub const WIDTHS: [u32; 4] = [4, 8, 16, 32];
/// A channel that was not measured there (not lit, or not in the scan).
pub const UNKNOWN: u8 = 255;
/// Contrast is kept as a percentage of the coarse stripes', at most this.
const MOST: f64 = 250.0;
/// The share of the coarse stripes' contrast a width must keep to count as readable.
pub const HELD: f64 = 0.5;
/// The coarse stripes the fine ones are compared with: a pixel sits on an edge of at most one
/// of them, where its contrast dips, so the strongest is its full contrast.
pub const COARSE: [u32; 3] = [64, 128, 256];

/// The Gray-code bit whose stripes are `width` projector pixels wide.
pub fn bit_of(width: u32) -> u32 {
    width.max(2).ilog2() - 1
}

/// One camera pixel's reading: the contrast kept at each of [`WIDTHS`], from its stripes'
/// contrasts on one axis (`contrast(width)`, `None` where that width was not shown).
pub fn pixel(contrast: impl Fn(u32) -> Option<f64>, least: f64) -> [Option<f64>; 4] {
    let full = COARSE
        .iter()
        .filter_map(|w| contrast(*w))
        .fold(0.0f64, f64::max);
    if full < least {
        return [None; 4];
    }
    WIDTHS.map(|w| contrast(w).map(|c| c / full))
}

/// The two axes' readings as one pixel of the sharpness image: their mean, as a percentage.
pub fn encode(x: [Option<f64>; 4], y: [Option<f64>; 4]) -> [u8; 4] {
    let mut out = [UNKNOWN; 4];
    for (k, o) in out.iter_mut().enumerate() {
        let v = match (x[k], y[k]) {
            (Some(a), Some(b)) => (a + b) / 2.0,
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => continue,
        };
        *o = (v * 100.0).round().clamp(0.0, MOST) as u8;
    }
    out
}

/// How sharp a surface is, from the sharpness image's pixels on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Focus {
    /// The share of the coarse stripes' contrast kept at each of [`WIDTHS`]; `None` where not
    /// measured.
    pub kept: [Option<f64>; 4],
    /// The finest of [`WIDTHS`] that keeps [`HELD`] of its contrast; twice the widest when none
    /// does; `None` when nothing was measured.
    pub sharpest_px: Option<u32>,
}

impl Focus {
    /// Sharp enough for text and thin lines: 8 px stripes or finer read.
    pub fn sharp(&self) -> bool {
        self.sharpest_px.is_some_and(|w| w <= 8)
    }
}

/// The focus over the pixels `at` of a sharpness image (camera pixels, out of range ignored).
pub fn of(sharp: &Rgba, at: impl IntoIterator<Item = (u32, u32)>) -> Focus {
    let mut sum = [0.0f64; 4];
    let mut n = [0usize; 4];
    for (x, y) in at {
        if x >= sharp.width || y >= sharp.height {
            continue;
        }
        for (k, v) in sharp.get(x, y).iter().enumerate() {
            if *v != UNKNOWN {
                sum[k] += f64::from(*v) / 100.0;
                n[k] += 1;
            }
        }
    }
    let kept: [Option<f64>; 4] = std::array::from_fn(|k| (n[k] > 0).then(|| sum[k] / n[k] as f64));
    let sharpest_px = if kept.iter().all(Option::is_none) {
        None
    } else {
        Some(
            WIDTHS
                .iter()
                .zip(&kept)
                .find(|(_, k)| k.is_some_and(|k| k >= HELD))
                .map_or(WIDTHS[3] * 2, |(w, _)| *w),
        )
    };
    Focus { kept, sharpest_px }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripe_widths_name_their_bits() {
        assert_eq!(bit_of(2), 0);
        assert_eq!(bit_of(4), 1);
        assert_eq!(bit_of(64), 5);
    }

    #[test]
    fn a_soft_surface_is_told_from_a_sharp_one() {
        // A wall that keeps its fine stripes, and a box near the projector that loses them
        // (the rig's box: 0.08 at 8 px, 0.24 at 16, 0.56 at 32).
        let wall = |w: u32| Some(if w >= 64 { 100.0 } else { 95.0 });
        let boxed = |w: u32| {
            Some(match w {
                4 => 3.0,
                8 => 8.0,
                16 => 24.0,
                32 => 56.0,
                _ => 100.0,
            })
        };
        let px_wall = encode(pixel(wall, 10.0), pixel(wall, 10.0));
        let px_box = encode(pixel(boxed, 10.0), pixel(boxed, 10.0));
        let img = Rgba::from_fn(4, 1, |x, _| if x < 2 { px_wall } else { px_box });
        let wall = of(&img, [(0, 0), (1, 0)]);
        assert_eq!(wall.sharpest_px, Some(4));
        assert!(wall.sharp());
        let soft = of(&img, [(2, 0), (3, 0), (9, 9)]);
        assert_eq!(soft.sharpest_px, Some(32));
        assert!(!soft.sharp());
        assert!((soft.kept[1].unwrap_or(1.0) - 0.08).abs() < 0.01);
        // Exposure cancels: the same stripes twice as bright read the same.
        assert_eq!(
            encode(pixel(|w| boxed(w).map(|c| c * 2.0), 10.0), [None; 4]),
            px_box
        );
        // Unlit, or nothing measured.
        assert_eq!(pixel(|_| Some(2.0), 10.0), [None; 4]);
        assert_eq!(encode([None; 4], [None; 4]), [UNKNOWN; 4]);
        assert_eq!(of(&img, []).sharpest_px, None);
        // Softer than every width measured.
        let blur = encode(
            pixel(|w| Some(if w >= 64 { 100.0 } else { 10.0 }), 10.0),
            [None; 4],
        );
        let img = Rgba::from_fn(1, 1, |_, _| blur);
        assert_eq!(of(&img, [(0, 0)]).sharpest_px, Some(64));
    }
}
