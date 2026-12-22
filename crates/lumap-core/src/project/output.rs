//! Projector output configuration, colour adjustments, placement, and calibration overlays.

use super::{default_true, DisplayMark};
use crate::blend::EdgeBlend;
use serde::{Deserialize, Serialize};

/// Per-output colour adjustments applied after blending.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorAdjust {
    /// Multiplier, `1` is neutral.
    pub brightness: f64,
    /// Contrast around mid-grey, `1` is neutral.
    pub contrast: f64,
    /// Output gamma correction, `1` is neutral.
    pub gamma: f64,
    /// Sharpening, `0` off and `1` strong: an unsharp mask that crisps up a projector a little
    /// out of focus (focusing the lens comes first).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sharpen: f64,
    /// Per-channel output gain `[R, G, B]` in `0.0..=2.0` (`[1, 1, 1]` is neutral).
    #[serde(default = "default_gain", skip_serializing_if = "is_unit_gain")]
    pub gain: [f64; 3],
    /// Mix the surfaces in linear light, the way light itself adds up: a half-faded picture
    /// sends out half its light, two pictures crossfade without a dip, and soft mask edges and
    /// added layers keep their colour (`/output/<id>/linear_light`). Off by default: it
    /// makes everything partly see-through brighter than a show made without it expects.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub linear_light: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde hands `skip_serializing_if` a reference.
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn default_gain() -> [f64; 3] {
    [1.0, 1.0, 1.0]
}

fn is_unit_gain(g: &[f64; 3]) -> bool {
    g.iter().all(|v| (*v - 1.0).abs() < 1e-12)
}

impl Default for ColorAdjust {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            gamma: 1.0,
            sharpen: 0.0,
            gain: [1.0, 1.0, 1.0],
            linear_light: false,
        }
    }
}

/// Where an output window should live.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// Monitor name as reported by the OS, e.g. `\\.\DISPLAY2`.
    #[serde(default)]
    pub monitor: String,
    /// Window origin in virtual-desktop pixels.
    #[serde(default)]
    pub x: i32,
    /// Window origin in virtual-desktop pixels.
    #[serde(default)]
    pub y: i32,
}

/// A physical projector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Output {
    /// Unique id.
    pub id: String,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Enabled outputs open a window in show mode.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Edge blend.
    #[serde(default = "EdgeBlend::none")]
    pub blend: EdgeBlend,
    /// Colour adjustments.
    #[serde(default)]
    pub color: ColorAdjust,
    /// Window placement; `None` means "ask at first run".
    #[serde(default)]
    pub placement: Option<Placement>,
    /// Calibration overlay drawn on top of the content (never in show mode).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<Overlay>,
    /// Folder holding this projector's camera scan, relative to the project file when not
    /// absolute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scan: Option<String>,
    /// What is remembered of the display it is on, so it is known again under another name
    /// ([`Output::display_mark`] is the one that still belongs to the placement).
    #[serde(default, skip_serializing_if = "super::display_mark::nothing_to_keep")]
    pub display: Option<DisplayMark>,
}

/// A calibration pattern drawn over an output while aligning projectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Overlay {
    /// Fine alignment grid with a centre cross; content shows through the cells.
    Grid,
    /// Centre crosshair with diagonals, for aiming two projectors at one point.
    Crosshair,
    /// Colour bars, for colour matching.
    Bars,
    /// Eleven grey steps, for gamma matching across a seam.
    GreySteps,
    /// Flat white, so any visible seam is the blend's fault.
    BlendCheck,
    /// Checkerboard pattern for lens/keystone verification.
    Checker,
    /// Solid black output test pattern.
    Black,
}

impl Overlay {
    /// Every overlay, in menu order.
    pub const ALL: [Self; 5] = [
        Self::Grid,
        Self::Crosshair,
        Self::Bars,
        Self::GreySteps,
        Self::BlendCheck,
    ];

    /// Menu label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::Crosshair => "Crosshair",
            Self::Bars => "Colour bars",
            Self::GreySteps => "Grey steps",
            Self::BlendCheck => "Blend check (white)",
            Self::Checker => "Checker",
            Self::Black => "Black",
        }
    }
}
