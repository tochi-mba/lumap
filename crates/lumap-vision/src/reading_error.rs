//! How far off each stripe reading may be: two errors (across and down, in projector pixels)
//! and a chance of being plain wrong, for every camera pixel the decoder read.
//!
//! The decoder (`graycode`) works them out while it reads (see `graycode_error.rs`):
//!
//! - a reading the greys placed (`read-the-greys`) gets the error of its fit,
//!   `sigma^2 = s / (A^2 * sum(w m'^2))` with `A` the pixel's swing, `m'` the slope of the
//!   expected stripe value, `w` one over each pair's noise (the scan's noise, widened where
//!   `P/g + Q/h` misses `white + black` by more than three times its own noise), and `s` the
//!   fit's remainder over its degrees of freedom where that is over twice the middle one of its
//!   32 px tile (a misfit every fit of the tile shares is the model's, and the floor measures
//!   what it does to the readings); the swing is fitted too, so only the part of the slope it
//!   does not share counts. Plus a floor per tile for what one pixel's fit cannot see (a blur
//!   or slope the model has slightly wrong): the variance that puts 68.3 % of the tile's
//!   readings within one sigma of a plane through their neighbours, counting the plane's own
//!   error from its neighbours' variances. (It once matched the median instead, which states a
//!   misfit that is bounded rather than bell-shaped about a quarter too large.) Such a
//!   reading's error is close to Gaussian;
//! - a reading left in the middle of an unread band `W` wide, by a camera pixel `S` projector
//!   pixels across, gets `sqrt((W^2 + S^2) / 12)` (spread evenly over the band: not a Gaussian,
//!   nearly every one lies within `sqrt(3)` sigmas);
//! - a reading on a stripe edge, with every finer bit down to `2^u` read off, lies within
//!   `h = max(2^u, S / 2)` of the edge and gets `h / sqrt(3)` (again even, not Gaussian).
//!
//! The chance of being wrong (an error over [`WRONG_SIGMAS`] sigmas and over [`WRONG_PX`]
//! projector pixels) combines three things: that a stripe bit whose flip would move the reading
//! that far was flipped by noise (flipping Gray-code bit `b` mirrors a reading about the bit's
//! edge in its block, and only that bit tells the two places apart), that the true place lies
//! over 2 px from the fit's peak (the fit's own posterior over its search window, which also
//! covers the bits whose mirror falls inside that window), and that no neighbour agrees.
//!
//! Each reading is kept as four bytes ([`ReadingError::encode`]), saved as
//! `cam2proj-error.png` beside `cam2proj.png`: two logarithmic sigmas, the chance wrong on a
//! logarithmic scale, and a reason. A scan saved before it falls back to its `band`
//! ([`ReadingError::from_band`]), exactly today's error.

use crate::correspondence::Correspondence;
use crate::homography::{Limit, PairTrust};
use crate::Rgba;

/// A reading off by more than this many sigmas (and [`WRONG_PX`]) counts as wrong.
pub const WRONG_SIGMAS: f64 = 4.0;
/// A reading off by more than this many projector pixels (and [`WRONG_SIGMAS`]) counts as wrong.
pub const WRONG_PX: f64 = 2.0;

/// The greys placed it to a fraction of a projector pixel.
pub const KIND_FIT: u8 = 1;
/// The middle of a band of unread finest stripes.
pub const KIND_BAND: u8 = 2;
/// On a stripe edge.
pub const KIND_EDGE: u8 = 3;
/// Known only from its band: a scan from before errors were kept, or a reading put in later.
pub const KIND_OLD: u8 = 4;
/// A stripe bit whose flip would move it far stood only a little clear of the noise.
pub const FLAG_WEAK_BIT: u8 = 0x10;
/// The fit left a fair chance the true place is over 2 px from its peak.
pub const FLAG_RIVAL: u8 = 0x20;
/// No neighbour agrees with it.
pub const FLAG_ALONE: u8 = 0x40;
/// Its two axes are not of one kind: the kind is the one of the axis with the larger sigma.
pub const FLAG_MIXED: u8 = 0x80;

/// Smallest sigma that can be kept (projector pixels). A sharp, bright scan's fits are honestly
/// good to about 0.006 px (the bench's sharpest rooms), well under the 0.02 px this once was,
/// which stated every such reading three times too large.
const SIGMA_MIN: f64 = 0.002;
/// Codes per doubling of sigma: 255 codes then reach from 0.002 px to about 4700 px.
const SIGMA_STEPS: f64 = 12.0;
/// Codes per factor of ten in the chance of being wrong.
const WRONG_STEPS: f64 = 32.0;

/// How far off one reading may be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadingError {
    /// One standard deviation across and down, projector pixels.
    pub sigma: [f64; 2],
    /// The chance the reading is plain wrong, `0..=1`.
    pub wrong: f64,
    /// Why: one of the `KIND_*` values in the low four bits, `FLAG_*` bits above.
    pub reason: u8,
}

impl ReadingError {
    /// Today's error from a reading's `band` alone (`Correspondence::band_sigma` on both axes),
    /// for scans without an error layer. Its chance of being wrong is not known: `0`.
    #[must_use]
    pub fn from_band(band: u8) -> Self {
        let s = Correspondence::band_sigma(band);
        Self {
            sigma: [s, s],
            wrong: 0.0,
            reason: KIND_OLD,
        }
    }

    /// The `KIND_*` value.
    #[must_use]
    pub const fn kind(self) -> u8 {
        self.reason & 0x0f
    }

    /// Inverse-variance weight `1 / sigma^2` of one axis (`0` across, `1` down), scaled by the
    /// chance the reading is right.
    #[must_use]
    pub fn weight(self, axis: usize) -> f64 {
        let s = self.sigma[axis.min(1)].max(SIGMA_MIN);
        (1.0 - self.wrong.clamp(0.0, 1.0)) / (s * s)
    }

    /// Whether the reading is off by more than counts as wrong, given its true error.
    #[must_use]
    pub fn is_wrong(self, err: [f64; 2]) -> bool {
        (0..2).any(|a| err[a].abs() > (WRONG_SIGMAS * self.sigma[a]).max(WRONG_PX))
    }

    /// Four bytes: sigma across and down as `12 * log2(sigma / 0.002)` (`1..=255`, 0.002 to
    /// about 4700 projector pixels, 5.9 % a step), the chance wrong as `-32 * log10(p)` (`0` is certain,
    /// `255` under one in a hundred million), and the reason (never `0`, which means no reading).
    #[must_use]
    pub fn encode(self) -> [u8; 4] {
        let s = |v: f64| {
            let c = (SIGMA_STEPS * (v.max(SIGMA_MIN) / SIGMA_MIN).log2()).round();
            c.clamp(1.0, 255.0) as u8
        };
        let p = self.wrong.clamp(1e-12, 1.0);
        let w = (-WRONG_STEPS * p.log10()).round().clamp(0.0, 255.0) as u8;
        let reason = if self.kind() == 0 {
            self.reason | KIND_OLD
        } else {
            self.reason
        };
        [s(self.sigma[0]), s(self.sigma[1]), w, reason]
    }

    /// The reading kept in four bytes, `None` for a pixel with no reading.
    #[must_use]
    pub fn decode(px: [u8; 4]) -> Option<Self> {
        if px[3] == 0 {
            return None;
        }
        let s = |c: u8| SIGMA_MIN * (f64::from(c) / SIGMA_STEPS).exp2();
        let wrong = if px[2] == 255 {
            0.0
        } else {
            10f64.powf(-f64::from(px[2]) / WRONG_STEPS)
        };
        Some(Self {
            sigma: [s(px[0]), s(px[1])],
            wrong,
            reason: px[3],
        })
    }
}

/// The error of camera pixel `i` of `corr`: from `layer` (one [`ReadingError::encode`] per
/// camera pixel) where it holds one, from the reading's band where it does not (an empty
/// layer, a scan from before, or a reading put in after the decode); `None` without a reading.
#[must_use]
pub fn error_at(layer: &Rgba, corr: &Correspondence, i: usize) -> Option<ReadingError> {
    let p = corr.proj.get(i)?;
    if !(p[0].is_finite() && p[1].is_finite()) {
        return None;
    }
    let fits = (layer.width, layer.height) == (corr.cam_w, corr.cam_h);
    let kept = fits
        .then(|| layer.data.get(i * 4..i * 4 + 4))
        .flatten()
        .and_then(|px| ReadingError::decode([px[0], px[1], px[2], px[3]]));
    Some(kept.unwrap_or_else(|| ReadingError::from_band(corr.band(i))))
}

/// What a plane fit adds to every reading's error, however well it was read (projector pixels).
/// The phone's picture slides by about half a camera pixel between photos (seen in two saved
/// scans, `docs/plans/one-scan.md`), and neighbours share the slide, so it is in no reading's
/// own error. Without this a reading good to 0.01 px would count ten thousand times one good to
/// 1 px. The size is a choice, not a measurement: where a camera pixel spans several projector
/// pixels (about 3 in those scans) the slide is larger than this. Measure it again once the
/// slide is taken out of the photos.
pub(crate) const PLANE_PX: f64 = 0.5;

/// How far a plane fit may trust camera pixel `i` of `corr`: by its own error in `layer`, each
/// axis by itself, or by its band where the layer holds none. `base` is how far any reading may
/// sit off the plane, projector pixels. `None` without a reading.
///
/// By its own error a reading weighs `right / (sigma^2 + PLANE_PX^2)`, and may miss by as far
/// as nearly every reading of its kind does: 3 sigmas for a fitted one, half its band and 2 px
/// for the rest (the band's own rule, [`Correspondence::band_tolerance`], in sigmas). So a
/// reading on a wide stripe's edge is no longer allowed to miss by half that stripe.
#[must_use]
pub fn trust_at(
    layer: Option<&Rgba>,
    corr: &Correspondence,
    i: usize,
    base: f64,
) -> Option<PairTrust> {
    let band = corr.band(i);
    let by_band = || {
        let limit = if band > 0 {
            base.max(Correspondence::band_tolerance(band))
        } else {
            base
        };
        PairTrust::round(Correspondence::band_weight(band), limit)
    };
    let e = match layer {
        Some(layer) => error_at(layer, corr, i)?,
        None => {
            return corr
                .proj
                .get(i)?
                .iter()
                .all(|v| v.is_finite())
                .then(by_band)
        }
    };
    if e.kind() == KIND_OLD {
        return Some(by_band());
    }
    let right = 1.0 - e.wrong.clamp(0.0, 1.0);
    let reach = |s: f64| match e.kind() {
        KIND_FIT => 3.0 * s,
        _ => 3f64.sqrt() * s + 2.0,
    };
    Some(PairTrust {
        weight: e.sigma.map(|s| right / (s * s + PLANE_PX * PLANE_PX)),
        limit: Limit::Axes(e.sigma.map(|s| base.max(reach(s)))),
    })
}

/// `layer` with every pixel whose reading differs between `before` and `after` forgotten (its
/// error falls back to the band): a reading a filter replaced or a close-up put in is not the
/// one the error was measured for. An empty or misfitting layer is returned as it is.
#[must_use]
pub fn forget_moved(layer: &Rgba, before: &[[f32; 2]], after: &[[f32; 2]]) -> Rgba {
    let mut out = layer.clone();
    if out.data.len() != before.len() * 4 || before.len() != after.len() {
        return out;
    }
    for (i, (b, a)) in before.iter().zip(after).enumerate() {
        if b[0].to_bits() != a[0].to_bits() || b[1].to_bits() != a[1].to_bits() {
            out.data[i * 4..i * 4 + 4].copy_from_slice(&[0; 4]);
        }
    }
    out
}

/// Fitted errors at or above this many projector pixels count as unsure for display.
pub const UNSURE_PX: f64 = 1.5;
/// Chance-wrong threshold above which a reading counts as unsure for display.
const UNSURE_WRONG: f64 = 0.10;
/// White-minus-black lift below this counts as too dark to read.
const DARK_LIFT: u8 = 16;

/// Plain-English reason a scan reading is marked unsure (never mentions "sigma" or "band").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsureWhy {
    /// Projector added too little light over the room's own.
    Dark,
    /// Bounced light or glare corrupted the stripe reading.
    Shiny,
    /// Stripes were too fine to resolve reliably.
    TooFine,
    /// Rival peak, weak stripe bit, or isolated reading.
    Unsure,
}

impl UnsureWhy {
    /// Short plain-English tooltip text.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Dark => "Too dark to read",
            Self::Shiny => "Shiny: the light bounced",
            Self::TooFine => "The stripes were too fine here",
            Self::Unsure => "The scan is unsure here",
        }
    }
}

/// Summary sentence for the *Show where the scan is unsure* view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsureSummary {
    /// Whole-number percent of read pixels marked unsure.
    pub percent: u32,
    /// Plain-English line shown beside the view toggle.
    pub line: String,
}

/// Why `error` at a pixel counts as unsure, or `None` when it is reliable (a clean stripe edge
/// without warning flags is never marked unsure).
#[must_use]
pub fn unsure_reason(error: ReadingError, glow: bool, dark: bool) -> Option<UnsureWhy> {
    if glow {
        return Some(UnsureWhy::Shiny);
    }
    if dark {
        return Some(UnsureWhy::Dark);
    }
    let flagged = (error.reason & (FLAG_WEAK_BIT | FLAG_RIVAL | FLAG_ALONE)) != 0;
    if error.kind() == KIND_EDGE && !flagged && error.wrong < UNSURE_WRONG {
        return None;
    }
    let worst = error.sigma[0].max(error.sigma[1]);
    if error.kind() == KIND_BAND || (error.kind() != KIND_EDGE && worst >= UNSURE_PX) {
        return Some(UnsureWhy::TooFine);
    }
    (flagged || error.wrong >= UNSURE_WRONG).then_some(UnsureWhy::Unsure)
}

/// Expert pixel-error phrasing (for example `"about 1.5 projector pixels"`).
#[must_use]
pub fn expert_error_words(error: ReadingError) -> String {
    format!(
        "about {:.1} projector pixels",
        error.sigma[0].max(error.sigma[1])
    )
}

fn layer_fits(layer: &Rgba, corr: &Correspondence) -> bool {
    layer.width > 0
        && layer.height > 0
        && (layer.width, layer.height) == (corr.cam_w, corr.cam_h)
        && layer.data.len() == layer.width as usize * layer.height as usize * 4
}

fn pixel_flags(
    white: &crate::Gray,
    black: &crate::Gray,
    glow: Option<&crate::Gray>,
    x: u32,
    y: u32,
) -> (bool, bool) {
    let is_glow = glow.is_some_and(|g| g.width > x && g.height > y && g.get(x, y) > 0);
    let lift = if white.width > x && white.height > y && black.width > x && black.height > y {
        white.get(x, y).saturating_sub(black.get(x, y))
    } else {
        u8::MAX
    };
    (is_glow, lift < DARK_LIFT)
}

/// Builds a summary line for `layer`; `None` when the scan has no error picture.
#[must_use]
pub fn unsure_summary(
    layer: &Rgba,
    corr: &Correspondence,
    white: &crate::Gray,
    black: &crate::Gray,
    glow: Option<&crate::Gray>,
) -> Option<UnsureSummary> {
    if !layer_fits(layer, corr) {
        return None;
    }
    let (mut read, mut unsure, mut shiny, mut dark, mut fine) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            let i = (y * corr.cam_w + x) as usize;
            let Some(err) = ReadingError::decode([
                layer.data[i * 4],
                layer.data[i * 4 + 1],
                layer.data[i * 4 + 2],
                layer.data[i * 4 + 3],
            ]) else {
                continue;
            };
            read += 1;
            let (is_glow, is_dark) = pixel_flags(white, black, glow, x, y);
            if let Some(why) = unsure_reason(err, is_glow, is_dark) {
                unsure += 1;
                match why {
                    UnsureWhy::Shiny => shiny += 1,
                    UnsureWhy::Dark => dark += 1,
                    UnsureWhy::TooFine => fine += 1,
                    UnsureWhy::Unsure => {}
                }
            }
        }
    }
    if read == 0 || unsure == 0 {
        return Some(UnsureSummary {
            percent: 0,
            line: "Every reading looks solid.".into(),
        });
    }
    let percent = ((unsure * 100) + read / 2) / read;
    let mut ranked = [(shiny, "shiny"), (dark, "dark"), (fine, "fine-stripe")];
    ranked.sort_by_key(|item| std::cmp::Reverse(item.0));
    let top: Vec<&str> = ranked
        .iter()
        .filter(|(n, _)| *n > 0)
        .take(2)
        .map(|(_, label)| *label)
        .collect();
    let line = if top.is_empty() {
        format!("Unsure: {percent} % of the picture.")
    } else {
        format!(
            "Unsure: {percent} % of the picture, mostly {} things.",
            top.join(" and ")
        )
    };
    Some(UnsureSummary {
        percent: percent as u32,
        line,
    })
}

/// Camera-sized hatched mask (`255` on diagonal hatch stripes over unsure pixels, `0`
/// elsewhere); `None` when the scan has no error picture.
#[must_use]
pub fn unsure_hatch_mask(
    layer: &Rgba,
    corr: &Correspondence,
    white: &crate::Gray,
    black: &crate::Gray,
    glow: Option<&crate::Gray>,
) -> Option<crate::Gray> {
    if !layer_fits(layer, corr) {
        return None;
    }
    let mut mask = crate::Gray::new(corr.cam_w, corr.cam_h);
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            let i = (y * corr.cam_w + x) as usize;
            let Some(err) = ReadingError::decode([
                layer.data[i * 4],
                layer.data[i * 4 + 1],
                layer.data[i * 4 + 2],
                layer.data[i * 4 + 3],
            ]) else {
                continue;
            };
            let (is_glow, is_dark) = pixel_flags(white, black, glow, x, y);
            if unsure_reason(err, is_glow, is_dark).is_some() && (x + y) % 6 < 2 {
                mask.data[i] = 255;
            }
        }
    }
    Some(mask)
}

#[cfg(test)]
#[path = "reading_error_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "reading_trust_tests.rs"]
mod trust_tests;
