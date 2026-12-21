//! "Deep blacks": taking the grey veil off a dark photo, so the projector throws nothing where
//! the photo is meant to be black.
//!
//! Not connected to anything yet: nothing calls it until a surface has a switch for it.

use crate::Frame;

/// The most a photo's darkest level is lowered by: a pale, foggy photo keeps its fog.
pub const MOST_BLACK: u8 = 40;
/// The most a photo's levels are stretched.
pub const MOST_GAIN: f32 = 1.25;
/// The share of the pixels that may turn fully black, and fully white.
const BLACK_SHARE: f64 = 0.01;
const WHITE_SHARE: f64 = 0.005;

/// What "Deep blacks" does to a photo's levels: take `black` off, then multiply by `gain`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    /// Taken off every level, 0 to [`MOST_BLACK`].
    pub black: u8,
    /// Then multiplied by this, 1 to [`MOST_GAIN`].
    pub gain: f32,
}

impl Levels {
    /// Nothing changes.
    pub const NONE: Self = Self {
        black: 0,
        gain: 1.0,
    };

    /// The levels for `frame`, from how light its pixels are; clear pixels do not count.
    #[must_use]
    pub fn of(frame: &Frame) -> Self {
        let mut counts = [0u64; 256];
        for px in frame.rgba.chunks_exact(4).filter(|px| px[3] > 0) {
            let light =
                (u32::from(px[0]) * 2126 + u32::from(px[1]) * 7152 + u32::from(px[2]) * 722)
                    / 10_000;
            counts[light.min(255) as usize] += 1;
        }
        let total: u64 = counts.iter().sum();
        if total == 0 {
            return Self::NONE;
        }
        let level_at = |share: f64| {
            let wanted = (total as f64 * share) as u64;
            let mut seen = 0;
            counts
                .iter()
                .position(|n| {
                    seen += n;
                    seen > wanted
                })
                .unwrap_or(255)
        };
        let black = level_at(BLACK_SHARE).min(usize::from(MOST_BLACK)) as u8;
        let white = level_at(1.0 - WHITE_SHARE) as f32;
        let span = (white - f32::from(black)).max(1.0);
        Self {
            black,
            gain: (255.0 / span).clamp(1.0, MOST_GAIN),
        }
    }

    /// One level changed.
    #[must_use]
    pub fn level(self, v: u8) -> u8 {
        (f32::from(v.saturating_sub(self.black)) * self.gain + 0.5).clamp(0.0, 255.0) as u8
    }
}

/// `frame` with [`Levels::of`] it applied; transparency is left alone.
#[must_use]
pub fn deep_blacks(frame: &Frame) -> Frame {
    let levels = Levels::of(frame);
    let table: Vec<u8> = (0..=255u8).map(|v| levels.level(v)).collect();
    let mut out = frame.clone();
    for px in out.rgba.chunks_exact_mut(4) {
        for v in &mut px[..3] {
            *v = table[usize::from(*v)];
        }
    }
    out
}
