//! The notifications banner's and glow's defaults.

use serde::{Deserialize, Serialize};

pub(super) fn default_notice_amber() -> [f32; 4] {
    [1.0, 0.82, 0.55, 1.0]
}

pub(super) fn default_notice_peak() -> f32 {
    0.6
}

pub(super) fn default_notice_speed() -> f32 {
    2.5
}

pub(super) fn default_notice_passes() -> u32 {
    2
}

pub(super) fn default_notice_wide() -> f32 {
    4.0
}

/// A notification picture's brightness cap when none is given.
pub const NOTICE_IMAGE_PEAK: f32 = 0.6;

pub(super) fn default_notice_image_peak() -> f32 {
    NOTICE_IMAGE_PEAK
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
pub(super) fn is_notice_image_peak(v: &f32) -> bool {
    (*v - NOTICE_IMAGE_PEAK).abs() < f32::EPSILON
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
pub(super) fn is_true(v: &bool) -> bool {
    *v
}

/// How tall a notification's framed picture is, as a share of the banner's band, when not given.
pub const PICTURE_SCALE: f32 = 0.92;
/// The least and most `picture_scale` takes.
pub const PICTURE_SCALE_RANGE: (f32, f32) = (0.4, 1.0);

/// How the frame's colour is found from the picture's own accent colour, on the `OKLCh` hue
/// wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameHarmony {
    /// Complementary for a grey or one-hue picture, analogous for a busy, saturated one, split
    /// between them.
    #[default]
    Auto,
    /// A neighbour of the accent, 30 degrees round.
    Analogous,
    /// Opposite the accent, 180 degrees round.
    Complementary,
    /// Beside the accent's opposite, 150 degrees round.
    Split,
}

impl FrameHarmony {
    /// Every rule, in the order the inspector lists them.
    pub const ALL: [Self; 4] = [
        Self::Auto,
        Self::Analogous,
        Self::Complementary,
        Self::Split,
    ];

    /// The name a project file and a parameter address use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Analogous => "analogous",
            Self::Complementary => "complementary",
            Self::Split => "split",
        }
    }

    /// The rule a name (any case) or an index into [`Self::ALL`] names.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_ascii_lowercase();
        if let Ok(i) = s.parse::<f64>() {
            return Self::from_index(i);
        }
        Self::ALL.into_iter().find(|h| h.name() == s)
    }

    /// The rule at index `i` (rounded) of [`Self::ALL`], for a fader or a MIDI note.
    #[must_use]
    pub fn from_index(i: f64) -> Option<Self> {
        if !i.is_finite() || i < -0.5 {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = i.round() as usize;
        Self::ALL.get(i).copied()
    }

    /// What the inspector calls it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (from the picture)",
            Self::Analogous => "Analogous",
            Self::Complementary => "Complementary",
            Self::Split => "Split complementary",
        }
    }

    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
    fn is_auto(&self) -> bool {
        *self == Self::Auto
    }
}

/// How a notification's picture is sized and framed on the banner. Written beside the banner's
/// other settings in a project file, each left out while it is at its default.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PictureFrame {
    /// How tall the picture and its frame are, as a share of the band's height (0.4 to 1).
    #[serde(
        default = "default_picture_scale",
        skip_serializing_if = "is_picture_scale"
    )]
    pub picture_scale: f32,
    /// A mat and a frame round the picture, in colours taken from it.
    #[serde(default = "super::default_true", skip_serializing_if = "is_true")]
    pub frame: bool,
    /// How the frame's colour is found from the picture's.
    #[serde(default, skip_serializing_if = "FrameHarmony::is_auto")]
    pub frame_harmony: FrameHarmony,
    /// The words take the frame's colour family (lifted for legibility) while a framed
    /// picture leads them.
    #[serde(default = "super::default_true", skip_serializing_if = "is_true")]
    pub text_follows_frame: bool,
}

impl Default for PictureFrame {
    fn default() -> Self {
        Self {
            picture_scale: PICTURE_SCALE,
            frame: true,
            frame_harmony: FrameHarmony::Auto,
            text_follows_frame: true,
        }
    }
}

fn default_picture_scale() -> f32 {
    PICTURE_SCALE
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_picture_scale(v: &f32) -> bool {
    (*v - PICTURE_SCALE).abs() < f32::EPSILON
}
