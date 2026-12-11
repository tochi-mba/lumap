//! The notifications banner's and glow's defaults.

use crate::params::ParamValue;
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

/// A choice among a fixed list, named in a project file and at a parameter address.
fn choose<T: Copy>(all: &[T], name: impl Fn(T) -> &'static str, v: &ParamValue) -> Option<T> {
    if let ParamValue::Text(t) = v {
        let t = t.trim().to_ascii_lowercase();
        if let Some(c) = all.iter().copied().find(|c| name(*c) == t) {
            return Some(c);
        }
    }
    let i = v.as_f64().filter(|i| i.is_finite() && *i > -0.5)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    all.get(i.round() as usize).copied()
}

/// How the banner draws a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BannerStyle {
    /// The app's name in a small-caps chip, the title bold, the words regular, on a faint plate
    /// in the app's colour, with an entrance, a glint, a spark and a pulsing new-badge.
    #[default]
    Rich,
    /// One line in one weight, the app's name in amber first: the banner's first look.
    Plain,
}

impl BannerStyle {
    /// Every style, in the order the inspector lists them.
    pub const ALL: [Self; 2] = [Self::Rich, Self::Plain];

    /// The name a project file and a parameter address use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Rich => "rich",
            Self::Plain => "plain",
        }
    }

    /// What the inspector calls it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Rich => "Rich (chip, plate, entrance)",
            Self::Plain => "Plain (one line)",
        }
    }

    /// The style a parameter value names: its name (any case) or an index into [`Self::ALL`].
    #[must_use]
    pub fn parse(v: &ParamValue) -> Option<Self> {
        choose(&Self::ALL, Self::name, v)
    }

    /// Whether it is the default, rich.
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
    #[must_use]
    pub fn is_rich(&self) -> bool {
        *self == Self::Rich
    }
}

/// How a new notification comes onto the band on its first pass (rich style only). Every one is
/// over in under a second; later passes simply scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BannerEntrance {
    /// A soft bar of light runs along the band and leaves the words behind it.
    #[default]
    Sweep,
    /// The letters rise into place one after another.
    Rise,
    /// No entrance: the words scroll in as they are.
    None,
}

impl BannerEntrance {
    /// Every entrance, in the order the inspector lists them.
    pub const ALL: [Self; 3] = [Self::Sweep, Self::Rise, Self::None];

    /// The name a project file and a parameter address use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sweep => "sweep",
            Self::Rise => "rise",
            Self::None => "none",
        }
    }

    /// What the inspector calls it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Sweep => "Light sweep",
            Self::Rise => "Letters rise",
            Self::None => "No entrance",
        }
    }

    /// The entrance a parameter value names: its name (any case) or an index into
    /// [`Self::ALL`].
    #[must_use]
    pub fn parse(v: &ParamValue) -> Option<Self> {
        choose(&Self::ALL, Self::name, v)
    }

    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
    fn is_sweep(&self) -> bool {
        *self == Self::Sweep
    }
}

/// How the banner's words are drawn: its style, entrance, backing plate and per-app colours.
/// Written beside the banner's other settings in a project file, each left out at its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BannerLook {
    /// Rich (the default) or plain.
    #[serde(default, skip_serializing_if = "BannerStyle::is_rich")]
    pub style: BannerStyle,
    /// How a new notification comes in.
    #[serde(default, skip_serializing_if = "BannerEntrance::is_sweep")]
    pub entrance: BannerEntrance,
    /// A faint plate in the accent colour behind the words, so they read on a grey wall.
    #[serde(default = "super::default_true", skip_serializing_if = "is_true")]
    pub plate: bool,
    /// Each app its own accent colour, from its name; off, every app takes the amber.
    #[serde(default = "super::default_true", skip_serializing_if = "is_true")]
    pub app_colours: bool,
}

impl Default for BannerLook {
    fn default() -> Self {
        Self {
            style: BannerStyle::Rich,
            entrance: BannerEntrance::Sweep,
            plate: true,
            app_colours: true,
        }
    }
}

impl BannerLook {
    /// The value at `/source/<id>/<name>`, if `name` is one of these settings.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<ParamValue> {
        Some(match name {
            "style" => ParamValue::Text(self.style.name().to_string()),
            "entrance" => ParamValue::Text(self.entrance.name().to_string()),
            "plate" => ParamValue::Bool(self.plate),
            "app_colours" => ParamValue::Bool(self.app_colours),
            _ => return None,
        })
    }

    /// Sets `name` to `v`: `None` when `name` is not one of these settings, `Some(false)` when
    /// `v` is not a value it takes.
    pub fn apply(&mut self, name: &str, v: &ParamValue) -> Option<bool> {
        let ok = match name {
            "style" => BannerStyle::parse(v).map(|s| self.style = s),
            "entrance" => BannerEntrance::parse(v).map(|e| self.entrance = e),
            "plate" => v.as_bool().map(|b| self.plate = b),
            "app_colours" => v.as_bool().map(|b| self.app_colours = b),
            _ => return None,
        };
        Some(ok.is_some())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "notice_tests.rs"]
mod tests;
