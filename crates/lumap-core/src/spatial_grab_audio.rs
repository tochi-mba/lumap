//! Spatial interaction sound pack, event kinds, and gyroscope pointer spatial audio config.

use serde::{Deserialize, Serialize};

/// Default volume for spatial interaction SFX (`0.0..=1.0`).
pub const DEFAULT_SOUND_VOLUME: f32 = 0.75;
/// Default volume for continuous gyroscope pointer audio (`0.0..=1.0`).
pub const DEFAULT_GYRO_AUDIO_VOLUME: f32 = 0.55;
/// Default angular velocity sensitivity multiplier for gyroscope pointer audio.
pub const DEFAULT_GYRO_AUDIO_SENSITIVITY: f32 = 1.0;

pub(super) fn clean_opt_path(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

const fn default_true() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(v: &bool) -> bool {
    *v
}

pub(super) const fn default_sound_volume() -> f32 {
    DEFAULT_SOUND_VOLUME
}

#[allow(clippy::trivially_copy_pass_by_ref)]
pub(super) fn is_default_sound_volume(v: &f32) -> bool {
    (*v - DEFAULT_SOUND_VOLUME).abs() < 1e-6
}

const fn default_gyro_volume() -> f32 {
    DEFAULT_GYRO_AUDIO_VOLUME
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_gyro_volume(v: &f32) -> bool {
    (*v - DEFAULT_GYRO_AUDIO_VOLUME).abs() < 1e-6
}

const fn default_gyro_sensitivity() -> f32 {
    DEFAULT_GYRO_AUDIO_SENSITIVITY
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_gyro_sensitivity(v: &f32) -> bool {
    (*v - DEFAULT_GYRO_AUDIO_SENSITIVITY).abs() < 1e-6
}

/// Built-in or custom spatial sound feedback style for grab, snap, drop, and wall UI events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrabSoundPack {
    /// Silent (no spatial grab sound cues).
    Off,
    /// Subtle, calm click when locking, snapping across walls, and dropping.
    #[default]
    SoftClick,
    /// Warm wooden tick and soft thud.
    WoodTick,
    /// Gentle glass chime on lock and snap.
    GlassChime,
    /// User-supplied custom sound files per interaction event.
    Custom,
}

impl GrabSoundPack {
    /// All sound pack choices in UI display order.
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::SoftClick,
        Self::WoodTick,
        Self::GlassChime,
        Self::Custom,
    ];

    /// Plain-English label for UI selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::SoftClick => "Soft click",
            Self::WoodTick => "Wood tick",
            Self::GlassChime => "Glass chime",
            Self::Custom => "Custom",
        }
    }

    /// True when at the default value (`SoftClick`).
    #[must_use]
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Discrete spatial interaction cue emitted at an item or wall surface position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpatialSoundEvent {
    /// Grab lock acquired on a follower or widget.
    Grab,
    /// Magnetic snap target shifted onto a different wall or boundary.
    Snap,
    /// Grabbed item dropped onto a destination wall.
    Drop,
    /// In-flight grab cancelled and glided back to its origin wall.
    Cancel,
    /// Physical or projected wall button tapped.
    WallButton,
    /// Saved Atmosphere / room layout recalled.
    LayoutRecall,
    /// Radial or wall menu opened.
    MenuOpen,
    /// Pointer hovered onto a new menu item.
    MenuHover,
    /// Hand/gaze dwell progress tick before selection.
    DwellTick,
    /// Menu option selected.
    MenuSelect,
}

impl SpatialSoundEvent {
    /// All interaction sound events in display order.
    pub const ALL: [Self; 10] = [
        Self::Grab,
        Self::Snap,
        Self::Drop,
        Self::Cancel,
        Self::WallButton,
        Self::LayoutRecall,
        Self::MenuOpen,
        Self::MenuHover,
        Self::DwellTick,
        Self::MenuSelect,
    ];

    /// Plain-English label for UI pickers and tooltips.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Grab => "Grab lock",
            Self::Snap => "Wall snap",
            Self::Drop => "Drop onto wall",
            Self::Cancel => "Cancel grab",
            Self::WallButton => "Wall button",
            Self::LayoutRecall => "Atmosphere recall",
            Self::MenuOpen => "Menu open",
            Self::MenuHover => "Menu hover",
            Self::DwellTick => "Dwell tick",
            Self::MenuSelect => "Menu select",
        }
    }
}

/// Continuous velocity-reactive spatial audio style following gyroscope controller aim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GyroAudioStyle {
    /// Silent when aiming with gyroscope.
    #[default]
    Off,
    /// Soft airy shimmer blooming gently with angular sweep speed.
    AirShimmer,
    /// Focused sci-fi laser hum tracking beam motion.
    LaserHum,
    /// Resonant glass harp harmonic tone.
    GlassHarp,
    /// Gentle water ripple modulation following movement.
    WaterRipple,
    /// Warm filtered soft synthesizer pad.
    SoftSynth,
    /// A plain tone. No longer offered: it was to play a file and never did, but shows and the
    /// room file hold its name, so it still opens.
    CustomLoop,
}

impl GyroAudioStyle {
    /// The gyroscope pointer audio styles to choose from, in UI display order.
    pub const ALL: [Self; 6] = [
        Self::Off,
        Self::AirShimmer,
        Self::LaserHum,
        Self::GlassHarp,
        Self::WaterRipple,
        Self::SoftSynth,
    ];

    /// Plain-English label for UI selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::AirShimmer => "Air shimmer",
            Self::LaserHum => "Laser hum",
            Self::GlassHarp => "Glass harp",
            Self::WaterRipple => "Water ripple",
            Self::SoftSynth => "Soft synth",
            Self::CustomLoop => "Plain tone",
        }
    }

    /// True when at the default value (`Off`).
    #[must_use]
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Configuration for live velocity-reactive spatial audio tracking controller gyro aim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct GyroAudioConfig {
    /// Synthesis style for the gyro pointer beam.
    #[serde(default, skip_serializing_if = "GyroAudioStyle::is_default")]
    pub style: GyroAudioStyle,
    /// Master volume (`0.0..=1.0`, default `0.55`).
    #[serde(
        default = "default_gyro_volume",
        skip_serializing_if = "is_default_gyro_volume"
    )]
    pub volume: f32,
    /// Motion-to-amplitude/brightness sensitivity (`0.2..=3.0`, default `1.0`).
    #[serde(
        default = "default_gyro_sensitivity",
        skip_serializing_if = "is_default_gyro_sensitivity"
    )]
    pub sensitivity: f32,
    /// Emit crisp localized acoustic clicks when crossing wall borders or hoverable items.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub edge_detents: bool,
    /// Sustain a soft continuous shimmer while carrying a grabbed screen or widget.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub grab_shimmer: bool,
    /// Apply gentle harmonic interval offsets per controller seat when multiple players aim.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub multi_pad_harmony: bool,
    /// The file an older lumap kept for [`GyroAudioStyle::CustomLoop`]. Nothing plays or offers
    /// it; it is kept so that opening and saving an old show loses nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_loop_path: Option<String>,
}

impl Default for GyroAudioConfig {
    fn default() -> Self {
        Self {
            style: GyroAudioStyle::Off,
            volume: default_gyro_volume(),
            sensitivity: default_gyro_sensitivity(),
            edge_detents: true,
            grab_shimmer: true,
            multi_pad_harmony: true,
            custom_loop_path: None,
        }
    }
}

impl GyroAudioConfig {
    /// True when at default inactive settings.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Returns a copy with volume, sensitivity, and custom loop path clamped/trimmed.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            DEFAULT_GYRO_AUDIO_VOLUME
        };
        let sensitivity = if self.sensitivity.is_finite() {
            self.sensitivity.clamp(0.2, 3.0)
        } else {
            DEFAULT_GYRO_AUDIO_SENSITIVITY
        };
        Self {
            style: self.style,
            volume,
            sensitivity,
            edge_detents: self.edge_detents,
            grab_shimmer: self.grab_shimmer,
            multi_pad_harmony: self.multi_pad_harmony,
            custom_loop_path: clean_opt_path(self.custom_loop_path.as_deref()),
        }
    }
}
