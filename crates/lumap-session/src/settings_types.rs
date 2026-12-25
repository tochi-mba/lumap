//! Display, wall-simulator, and editor appearance preference types re-exported from [`super::settings`].

use serde::{Deserialize, Serialize};

/// The size the editor's window was last given, in points of the display it was on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSize {
    /// Width of its inside.
    pub width: u32,
    /// Height of its inside.
    pub height: u32,
    /// It filled its display; the size is the one it goes back to.
    #[serde(default)]
    pub maximised: bool,
}

/// Host mode for the Offline Simulated Wall Mini-Window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallSimHost {
    /// Floating Picture-in-Picture overlay inside the main lumap window.
    #[default]
    EmbeddedPip,
    /// Separate OS viewport window (or embedded fallback in headless UI tests).
    DetachedViewport,
}

/// Persisted composite mode for the Offline Simulated Wall Mini-Window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallSimModeSetting {
    /// Physical wall albedo + additive light + cast shadows + controller glow.
    #[default]
    SimulatedWall,
    /// Raw black-backed projector output without wall photo simulation.
    RawProjector,
    /// Split-screen wipe comparing bare room photo against simulated projection.
    SplitWipeCompare,
}

/// How the Offline Simulated Wall Mini-Window chooses room ambient lighting level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmbientLightMode {
    /// Use the black-frame room brightness measured during calibration.
    MeasuredFromScan,
    /// Use the user's custom Darkness / Daylight slider (`0%` midnight .. `100%` daylight).
    #[default]
    CustomSlider,
}

/// Persisted user preferences for the Offline Simulated Wall Mini-Window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct WallSimSettings {
    /// Embedded floating `PiP` inside the editor or detached OS window.
    pub host: WallSimHost,
    /// Keep detached OS window above other desktop windows.
    pub always_on_top: bool,
    /// Lock resize proportions to the simulated wall or projector aspect ratio.
    pub aspect_locked: bool,
    /// Composite preview mode (`SimulatedWall`, `RawProjector`, `SplitWipeCompare`).
    pub mode: WallSimModeSetting,
    /// Custom ambient lighting level (`0.0` midnight .. `1.0` daylight).
    pub room_ambient: f32,
    /// Measured scan room light vs custom Darkness / Daylight slider.
    pub ambient_source: AmbientLightMode,
    /// Apply measured `RoomOptics` focus blur, cast shadows, and ambient washout.
    pub optics_sim: bool,
    /// Composite virtual controller lightbar glow on the wall photo.
    pub show_controller_glow: bool,
    /// Draw interactive corner handles in Raw Projector mode.
    pub show_handles: bool,
    /// Mirror frozen Hold Wall snapshot (`output_scene`) instead of live canvas drafts.
    pub follow_hold_wall: bool,
    /// Last detached OS window outer position (`x, y` points).
    pub detached_pos: Option<[f32; 2]>,
    /// Last detached OS window size (`width, height` points).
    pub detached_size: [f32; 2],
    /// Last Embedded `PiP` normalized position & size (`[x, y, w, h]`).
    pub pip_rect: Option<[f32; 4]>,
}

impl Default for WallSimSettings {
    fn default() -> Self {
        Self {
            host: WallSimHost::EmbeddedPip,
            always_on_top: true,
            aspect_locked: true,
            mode: WallSimModeSetting::SimulatedWall,
            room_ambient: 0.15,
            ambient_source: AmbientLightMode::CustomSlider,
            optics_sim: true,
            show_controller_glow: true,
            show_handles: false,
            follow_hold_wall: true,
            detached_pos: None,
            detached_size: [560.0, 340.0],
            pip_rect: None,
        }
    }
}

/// Complexity disclosure mode for the 5-workspace shell (`Starter` vs `Studio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiMode {
    /// Clean starter mode showing essential controls plus expandable inline `Advanced` links.
    #[default]
    Starter,
    /// Full studio mode keeping all advanced calibration and telemetry disclosures expanded.
    Studio,
}

impl UiMode {
    /// Short visible label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Starter => "Starter",
            Self::Studio => "Studio",
        }
    }

    /// True when full Studio disclosures are enabled.
    #[must_use]
    pub const fn is_studio(self) -> bool {
        matches!(self, Self::Studio)
    }
}

/// How large the editor's text and controls are. The picture on the wall does not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSize {
    /// As designed.
    #[default]
    Normal,
    /// A little larger.
    Large,
    /// Larger still, for a small or far screen.
    Larger,
}

impl TextSize {
    /// Every size, smallest first.
    pub const ALL: [Self; 3] = [Self::Normal, Self::Large, Self::Larger];

    /// Short human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Large => "Large",
            Self::Larger => "Larger",
        }
    }

    /// What everything in the editor's windows is multiplied by.
    #[must_use]
    pub const fn zoom(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Large => 1.15,
            Self::Larger => 1.3,
        }
    }
}
