//! Each app's own accent colour, from its name: a stable hash of the name (FNV-1a with a
//! final mix, case and surrounding space ignored) picks one of [`SLOTS`] hues evenly round the
//! `OKLCh` hue ring, at one lightness and chroma for every app, so all of them are equally
//! bright and equally colourful and two apps are either the same colour or clearly apart. The
//! same app is the same colour on every computer and every run.

use super::layout::APP;
use crate::live_input::notice_colour::{from_lch, gamut_clamp, to_srgb};

/// Every app colour's `OKLCh` lightness: light enough to read on a grey wall.
pub const LIGHTNESS: f32 = 0.8;
/// Every app colour's `OKLCh` chroma: clearly coloured, never neon.
pub const CHROMA: f32 = 0.13;

/// How many hues the ring has: 30 degrees apart.
pub const SLOTS: u32 = 12;

/// The 32-bit FNV-1a hash of `s`, with `MurmurHash3`'s final mix so every bit counts.
fn hash(s: &str) -> u32 {
    let mut h = s.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

/// The hue an app's name gives, in degrees, 0 to 360.
#[must_use]
pub fn app_hue(app: &str) -> f32 {
    let slot = hash(&app.trim().to_lowercase()) % SLOTS;
    #[allow(clippy::cast_precision_loss)]
    let h = 20.0 + 360.0 * slot as f32 / SLOTS as f32;
    h
}

/// The app's accent colour, sRGB: its hue at `LIGHTNESS` and `CHROMA`, brought into gamut
/// by lowering only its chroma. An app with no name takes the banner's amber.
#[must_use]
pub fn app_colour(app: &str) -> [f32; 3] {
    if app.trim().is_empty() {
        return APP;
    }
    to_srgb(gamut_clamp(from_lch(LIGHTNESS, CHROMA, app_hue(app)))).map(|c| c.clamp(0.0, 1.0))
}
