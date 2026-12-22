//! Per-user settings: recent projects and preferences that are not part of a show.
//!
//! Stored as TOML under the platform config directory (`LUMAP_CONFIG_DIR` overrides it, which
//! the tests use). Missing settings fall back to defaults; a value that cannot be read falls
//! back alone (see [`salvage`]), to the cautious side where it has one (see [`cautious`]);
//! saving is best effort.

use crate::state::pad_book::PadBook;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Maximum entries in the recent list.
pub const MAX_RECENT: usize = 10;

/// How many times a settings file the system refuses is read before lumap gives up for this run.
const READ_TRIES: u32 = 5;

/// The pause between those reads (about a second in all).
const READ_PAUSE: std::time::Duration = std::time::Duration::from_millis(250);

/// User preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Settings {
    /// Most recent first.
    pub recent: Vec<PathBuf>,
    /// OSC port used when none is given on the command line (`0` disables).
    pub osc_port: u16,
    /// Accept OSC packets from any device on the local network (`0.0.0.0`); false binds `127.0.0.1` only.
    #[serde(default)]
    pub osc_lan: bool,
    /// Draw handles on the output windows while editing.
    pub edit_on_wall: bool,
    /// Show the alignment grid on the canvas.
    pub show_grid: bool,
    /// Snap handles to the grid, edges and centre.
    pub snap: bool,
    /// Show a magnifier beside the pointer while a corner or a side is dragged on the canvas.
    pub magnifier: bool,
    /// Grid divisions per axis.
    pub grid_divisions: u32,
    /// Seconds between autosaves.
    pub autosave_seconds: u64,
    /// Skip the welcome screen on launch.
    pub skip_welcome: bool,
    /// Allow closing the window immediately while a live show is running.
    #[serde(default)]
    pub allow_close_during_show: bool,
    /// Explicit ffmpeg binary; empty means "search the PATH".
    pub ffmpeg_path: String,
    /// Phone remote port (`0` off).
    pub remote_port: u16,
    /// The address the phone remote's links point at (one of this machine's); empty lets
    /// lumap pick the network a phone is most likely on.
    #[serde(default)]
    pub remote_host: String,
    /// MIDI input port name to open at start; empty means none.
    pub midi_port: String,
    /// OSC feedback destination `host:port`; empty means off.
    pub osc_feedback: String,
    /// How newer releases are treated, and the one lumap knows about.
    pub update: crate::update::flow::UpdateSettings,
    /// Which shows are recorded through the camera without being asked to. Files from before
    /// 2026-12-15 have `record_shows = true` (every live show) or `false`.
    #[serde(alias = "record_shows", deserialize_with = "record_policy")]
    pub record_policy: RecordPolicy,
    /// The other cameras that film each take beside the show's camera, by camera slot id
    /// (empty: the show's camera only).
    #[serde(default)]
    pub record_cameras: Vec<String>,
    /// The projectors flash for half a second at the start of a take (unless a show is
    /// running), so the cameras' films can be lined up by it.
    #[serde(default)]
    pub record_flash: bool,
    /// A small dot on every projector while lumap uses a camera.
    #[serde(default)]
    pub camera_dot: bool,
    /// Phones that may always open web pages on the wall, by id (**Always let this phone open
    /// web pages**).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub window_phones: Vec<String>,
    /// Folder for recordings; empty means `recordings` beside the show.
    pub record_folder: String,
    /// After a scan, read the places it is unsure of again close up.
    pub scan_closeups: bool,
    /// Before a scan, check that the camera sees the projectors' light.
    pub prove_camera: bool,
    /// For a scan, hold a webcam's focus and exposure, and put its own settings back after it.
    pub set_camera_for_scan: bool,
    /// While hands are followed, have a webcam take shorter pictures, and put its own settings
    /// back after it.
    pub set_camera_for_hands: bool,
    /// Power, battery, and OS Energy Saver efficiency preferences.
    pub power: PowerSettings,
    /// AI Assistant panel, budget, model, and photo-sending consent preferences.
    pub assistant: AssistantSettings,
    /// Studio disclosure complexity preference (`Starter` hides low-frequency tuning cleanly).
    #[serde(default)]
    pub ui_mode: UiMode,
    /// Give property rows and controls extra space independently of text zoom.
    #[serde(default)]
    pub comfortable: bool,
    /// Stop moving library previews and interface transitions.
    #[serde(default)]
    pub reduce_motion: bool,
    /// Preferred widths of the Design browser and inspector, in logical points. Zero uses the default.
    #[serde(default)]
    pub design_rail_widths: [f32; 2],
    /// How large the editor's text and controls are.
    #[serde(default)]
    pub text_size: TextSize,
    /// Offline Simulated Wall Mini-Window defaults (`EmbeddedPip` vs detached viewport, lighting).
    #[serde(default)]
    pub wall_sim: WallSimSettings,
    /// The setlist saved or opened last, offered as "Open last setlist".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_setlist: Option<PathBuf>,
    /// The show a guided first run was closed in the middle of, to go on with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_light: Option<PathBuf>,
    /// Where each controller's sticks rest on this machine (`[lx, ly, rx, ry]`), by pad id
    /// (`mac:...` or `slot:N`), measured by "Centre sticks" and taken off before the deadzone.
    #[serde(default)]
    pub stick_rests: std::collections::BTreeMap<String, [f32; 4]>,
    /// What each camera of this computer is set to while it films the show, by its name here.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub film_cameras: std::collections::BTreeMap<String, crate::film_camera::FilmCamera>,
    /// The built-in games' best scores, sound and rounds.
    #[serde(default)]
    pub games: crate::state::game_scores::RoomGameSettings,
    /// The numbers and names of the controllers this computer has met.
    #[serde(default, skip_serializing_if = "PadBook::is_empty")]
    pub pads: PadBook,
    /// Seconds local time was east of UTC when the system last said it: what the room goes by
    /// when a start finds the system not saying.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utc_offset: Option<i32>,
    /// The size the editor's window was last given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowSize>,
    /// Last night's show, open windows, and room state for one-click welcome resume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_night: Option<crate::recover::LastNight>,
}

/// Which shows are recorded without anyone pressing *Record now*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordPolicy {
    /// None.
    Off,
    /// Every show, from going live until it ends; a whole playlist is one film.
    EveryLiveShow,
    /// Those ticked in the playlist.
    #[default]
    PlaylistOptIn,
}

impl RecordPolicy {
    /// All of them, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Off, Self::PlaylistOptIn, Self::EveryLiveShow];

    /// The choice, in a few words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Never",
            Self::EveryLiveShow => "Every live show",
            Self::PlaylistOptIn => "Ticked in the setlist",
        }
    }

    /// What it does, in a sentence.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Off => "lumap records only when you press Record now.",
            Self::EveryLiveShow => {
                "Recording starts when a show goes live and stops when it ends. A playlist is one \
                 film."
            }
            Self::PlaylistOptIn => {
                "Only shows with Record this show ticked in the Setlist are recorded."
            }
        }
    }
}

/// Reads a [`RecordPolicy`], or the yes or no it was before.
fn record_policy<'de, D: serde::Deserializer<'de>>(from: D) -> Result<RecordPolicy, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        EveryShow(bool),
        Policy(RecordPolicy),
    }
    Ok(match Either::deserialize(from)? {
        Either::EveryShow(true) => RecordPolicy::EveryLiveShow,
        // What "no" meant: a show ticked in the playlist was recorded all the same.
        Either::EveryShow(false) => RecordPolicy::PlaylistOptIn,
        Either::Policy(policy) => policy,
    })
}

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

/// Default daily USD spend limit for the companion's small-talk Claude runs.
pub const DEFAULT_COMPANION_DAY_LIMIT_USD: f64 = 0.25;

fn default_companion_day_limit() -> f64 {
    DEFAULT_COMPANION_DAY_LIMIT_USD
}

/// User preferences for the Claude room assistant sidecar and scan-review panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct AssistantSettings {
    /// Master toggle allowing the assistant sidecar to run.
    pub enabled: bool,
    /// Preferred Claude model identifier.
    pub model: String,
    /// True once [`Self::move_old_default_model`] has looked at [`Self::model`]. Settings saved
    /// before the default changed lack it, which is how an untouched old default is told from
    /// the same model chosen by hand afterwards.
    #[serde(default)]
    pub model_default_moved: bool,
    /// Soft session spend limit in USD before prompting/halting.
    pub max_budget_usd: f64,
    /// Explicit user consent to send captured room photos or views to Claude.
    pub allow_photos: bool,
    /// Auto-approve read-only inspection calls when not live.
    pub auto_approve_read_only: bool,
    /// Daily USD spending limit for companion small-talk Claude runs (`0.25` default).
    #[serde(default = "default_companion_day_limit")]
    pub companion_day_limit_usd: f64,
    /// Use the full Co-Pilot model instead of the fast Haiku small-talk model for the companion.
    #[serde(default)]
    pub companion_use_full_model: bool,
    /// Epoch day (`unix_secs / 86400`) of [`Self::today_cost_usd`].
    #[serde(default)]
    pub today_day: u64,
    /// Accumulated USD spent by companion/assistant runs on [`Self::today_day`].
    #[serde(default)]
    pub today_cost_usd: f64,
}

impl Default for AssistantSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            model: crate::assistant_anthropic::DEFAULT_MODEL.into(),
            model_default_moved: true,
            max_budget_usd: 1.00,
            allow_photos: false,
            auto_approve_read_only: true,
            companion_day_limit_usd: DEFAULT_COMPANION_DAY_LIMIT_USD,
            companion_use_full_model: false,
            today_day: 0,
            today_cost_usd: 0.0,
        }
    }
}

impl AssistantSettings {
    /// Moves settings that still hold the old default model to the current one, once, and
    /// returns the sentence that tells the person. Any other model is one they chose and is
    /// kept; so is the old default when it is set again after this has run.
    pub fn move_old_default_model(&mut self) -> Option<String> {
        use crate::assistant_anthropic::{DEFAULT_MODEL, OLD_DEFAULT_MODEL};
        if std::mem::replace(&mut self.model_default_moved, true) || self.model != OLD_DEFAULT_MODEL
        {
            return None;
        }
        self.model = DEFAULT_MODEL.into();
        Some(format!(
            "The Co-Pilot now uses the newer Claude model {DEFAULT_MODEL} instead of \
             {OLD_DEFAULT_MODEL}. Nothing else in your settings changed."
        ))
    }
}

/// How lumap responds to OS Energy Saver and low laptop/controller batteries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerMode {
    /// Automatically activate Eco throttling and lightbar dimming when Windows Energy Saver is
    /// on, laptop battery is low, or controller battery is low.
    #[default]
    Auto,
    /// Force Eco throttling and controller lightbar dimming on even while plugged in.
    AlwaysOn,
    /// Disable automatic power-saving throttling and lightbar dimming.
    Off,
}

impl PowerMode {
    /// All modes in settings selector order.
    pub const ALL: [Self; 3] = [Self::Auto, Self::AlwaysOn, Self::Off];

    /// Short human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic (Energy Saver & low battery)",
            Self::AlwaysOn => "Always Eco",
            Self::Off => "Off (full performance)",
        }
    }
}

/// User preferences for OS Energy Saver, battery thresholds, and controller lightbar dimming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct PowerSettings {
    /// Automatic, Always Eco, or Off.
    pub mode: PowerMode,
    /// Laptop battery percent at or below which Eco activates while unplugged (`5..=60`).
    pub low_battery_percent: u8,
    /// Dim controller lightbar and trim rumble while OS Energy Saver or laptop battery Eco is active.
    pub dim_controller_on_energy_saver: bool,
    /// Dim controller lightbar and trim rumble when the game controller reports low/dying battery.
    pub dim_controller_on_pad_low_battery: bool,
    /// Target controller lightbar brightness percent while Eco dimmed (`0..=100`).
    pub controller_dim_percent: u8,
    /// Cap editor UI previews at ~30 FPS instead of 60 FPS during Eco mode (live shows excluded).
    pub cap_fps_in_energy_saver: bool,
    /// Pause heavy background preview renders (Companion web PNG & focus blur mip-pyramid) in Eco mode.
    pub pause_heavy_previews: bool,
    /// Optionally attenuate the room's Ambient mix during Eco mode.
    pub dim_ambient_on_energy_saver: bool,
    /// Ambient brightness percent during Eco dimming (`10..=100`).
    pub ambient_dim_percent: u8,
}

impl Default for PowerSettings {
    fn default() -> Self {
        Self {
            mode: PowerMode::Auto,
            low_battery_percent: 25,
            dim_controller_on_energy_saver: true,
            dim_controller_on_pad_low_battery: true,
            controller_dim_percent: 25,
            cap_fps_in_energy_saver: true,
            pause_heavy_previews: true,
            dim_ambient_on_energy_saver: false,
            ambient_dim_percent: 60,
        }
    }
}

/// Effective per-frame power & energy-saving policy derived from [`PowerSettings`], laptop power,
/// and connected controller battery telemetry.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct PowerStatus {
    /// True when laptop/manual Eco mode is active.
    pub eco_active: bool,
    /// True when OS Energy Saver specifically triggered.
    pub os_energy_saver: bool,
    /// True when the laptop is unplugged below `low_battery_percent`.
    pub laptop_low: bool,
    /// Current laptop battery percent when known.
    pub laptop_percent: Option<u8>,
    /// True when plugged into AC power.
    pub plugged: bool,
    /// True when the connected controller reports `Low` or `Dying` battery.
    pub pad_low: bool,
    /// True when the connected controller reports `Dying` battery.
    pub pad_critical: bool,
    /// Optional lightbar dim override passed into `apply_power_dim`.
    pub controller_dim: Option<lumap_core::haptics::PowerDimConfig>,
    /// Rumble scale multiplier (`0.0..=1.0`).
    pub rumble_scale: f32,
    /// The computer is saving power, so every controller's light bar is dimmed.
    pub dims_all_pads: bool,
    /// A controller whose own battery is low is dimmed.
    pub dims_low_pads: bool,
    /// How far a dimmed light bar is dimmed (`0.0..=1.0`).
    pub dim_factor: f32,
    /// Ambient wall mix scale (`0.0..=1.0`).
    pub ambient_scale: f64,
    /// Throttle editor UI previews to ~30 FPS outside live Show Mode.
    pub cap_30fps: bool,
    /// Pause heavy non-critical preview renders (web companion PNG, preview focus blur).
    pub pause_previews: bool,
    /// Concise human reason for status pills.
    pub reason: &'static str,
}

impl Default for PowerStatus {
    fn default() -> Self {
        Self {
            eco_active: false,
            os_energy_saver: false,
            laptop_low: false,
            laptop_percent: None,
            plugged: true,
            pad_low: false,
            pad_critical: false,
            controller_dim: None,
            rumble_scale: 1.0,
            dims_all_pads: false,
            dims_low_pads: false,
            dim_factor: 1.0,
            ambient_scale: 1.0,
            cap_30fps: false,
            pause_previews: false,
            reason: "Normal power",
        }
    }
}

impl PowerStatus {
    /// What saving power does to the controller reading `pad`: how its light bar is dimmed, and
    /// the share its rumble is cut to. Its own battery counts, not another controller's.
    #[must_use]
    pub fn for_pad(
        &self,
        pad: &lumap_sources::live_input::gamepad::GamepadState,
    ) -> (Option<lumap_core::haptics::PowerDimConfig>, f32) {
        let low = self.dims_low_pads && pad.is_low_battery();
        let critical = self.dims_low_pads && pad.is_critical_battery();
        let dim = (self.dims_all_pads || low).then(|| lumap_core::haptics::PowerDimConfig {
            factor: if critical {
                self.dim_factor.min(0.15)
            } else {
                self.dim_factor
            },
            steady: true,
        });
        let rumble = if critical {
            0.0
        } else if dim.is_some() {
            0.5
        } else {
            1.0
        };
        (dim, rumble)
    }
}

/// Evaluates runtime power policies from settings, laptop power telemetry, and controller battery.
#[must_use]
pub fn evaluate_power(
    cfg: &PowerSettings,
    reading: &lumap_sources::live_input::device_status::Reading,
    pad: Option<&lumap_sources::live_input::gamepad::GamepadState>,
) -> PowerStatus {
    if cfg.mode == PowerMode::Off {
        return PowerStatus {
            laptop_percent: reading.laptop.map(|b| b.percent),
            plugged: reading.laptop.is_none_or(|b| b.plugged),
            reason: "Power saving off",
            ..PowerStatus::default()
        };
    }
    let laptop_percent = reading.laptop.map(|b| b.percent);
    let plugged = reading.laptop.is_none_or(|b| b.plugged);
    let laptop_low = reading
        .laptop
        .is_some_and(|b| !b.plugged && b.percent <= cfg.low_battery_percent.clamp(5, 60));
    let os_energy_saver = reading.energy_saver;
    let eco_active = cfg.mode == PowerMode::AlwaysOn || os_energy_saver || laptop_low;
    let pad_low = pad.is_some_and(lumap_sources::live_input::gamepad::GamepadState::is_low_battery);
    let pad_critical =
        pad.is_some_and(lumap_sources::live_input::gamepad::GamepadState::is_critical_battery);

    let saving = PowerStatus {
        dims_all_pads: eco_active && cfg.dim_controller_on_energy_saver,
        dims_low_pads: cfg.dim_controller_on_pad_low_battery,
        dim_factor: f32::from(cfg.controller_dim_percent.min(100)) / 100.0,
        ..PowerStatus::default()
    };
    let (controller_dim, rumble_scale) = saving.for_pad(&pad.copied().unwrap_or_default());
    let ambient_scale = if eco_active && cfg.dim_ambient_on_energy_saver {
        f64::from(cfg.ambient_dim_percent.clamp(10, 100)) / 100.0
    } else {
        1.0
    };
    let reason = if pad_critical {
        "Controller battery critical"
    } else if pad_low {
        "Controller battery low"
    } else if os_energy_saver {
        "Windows Energy Saver"
    } else if laptop_low {
        "Laptop battery low"
    } else if cfg.mode == PowerMode::AlwaysOn {
        "Manual Eco mode"
    } else {
        "Normal power"
    };

    PowerStatus {
        eco_active,
        os_energy_saver,
        laptop_low,
        laptop_percent,
        plugged,
        pad_low,
        pad_critical,
        controller_dim,
        rumble_scale,
        ambient_scale,
        cap_30fps: eco_active && cfg.cap_fps_in_energy_saver,
        pause_previews: eco_active && cfg.pause_heavy_previews,
        reason,
        ..saving
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            osc_port: 9000,
            osc_lan: false,
            edit_on_wall: true,
            show_grid: false,
            snap: true,
            magnifier: true,
            grid_divisions: 10,
            autosave_seconds: 10,
            skip_welcome: false,
            allow_close_during_show: false,
            ffmpeg_path: String::new(),
            remote_port: 0,
            remote_host: String::new(),
            midi_port: String::new(),
            osc_feedback: String::new(),
            update: crate::update::flow::UpdateSettings::default(),
            record_policy: RecordPolicy::default(),
            record_cameras: Vec::new(),
            record_flash: false,
            camera_dot: false,
            window_phones: Vec::new(),
            record_folder: String::new(),
            scan_closeups: true,
            prove_camera: true,
            set_camera_for_scan: true,
            set_camera_for_hands: true,
            power: PowerSettings::default(),
            assistant: AssistantSettings::default(),
            ui_mode: UiMode::Starter,
            comfortable: false,
            reduce_motion: false,
            design_rail_widths: [0.0; 2],
            text_size: TextSize::Normal,
            wall_sim: WallSimSettings::default(),
            last_setlist: None,
            first_light: None,
            stick_rests: std::collections::BTreeMap::new(),
            film_cameras: std::collections::BTreeMap::new(),
            games: crate::state::game_scores::RoomGameSettings::default(),
            pads: PadBook::default(),
            utc_offset: None,
            window: None,
            last_night: None,
        }
    }
}

/// Where settings live: `LUMAP_CONFIG_DIR` when set, else the platform config directory (a
/// temporary folder in a test build, see [`crate::folders`]).
pub fn settings_path() -> Option<PathBuf> {
    settings_path_in(std::env::var_os("LUMAP_CONFIG_DIR"))
}

/// [`settings_path`] with the override passed in, so it is testable without touching the
/// process environment (which tests running in parallel share).
pub fn settings_path_in(override_dir: Option<std::ffi::OsString>) -> Option<PathBuf> {
    Some(crate::folders::config_dir_in(override_dir)?.join("settings.toml"))
}

/// Writes `text` to `path` whole or not at all (`temp -> sync_all -> rename`), creating its
/// folder.
pub fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    let tmp = spend::write_temp(path, text)?;
    spend::place(&tmp, path)
}

impl Settings {
    /// Loads settings, falling back to defaults on any problem (see [`Self::load_saying`]).
    pub fn load() -> Self {
        Self::load_saying().0
    }

    /// Loads settings, with a sentence for the user when there were some that cannot be read.
    /// That file is set aside, or the next change would be saved over it.
    pub fn load_saying() -> (Self, Option<String>) {
        settings_path().map_or_else(
            || (Self::default(), None),
            |p| {
                let (mut settings, said) = Self::load_or_set_aside(&p);
                // A run that could not save its settings kept the day's spend beside them.
                let today = crate::assistant_day::current_epoch_day_or(settings.utc_offset);
                spend::take_side(&mut settings, &p, today);
                (settings, said)
            },
        )
    }

    /// [`Self::load_saying`] for the file at `path`. Only a file that was read and makes no
    /// sense is moved; one that is missing is a first start, and one the system will not let
    /// lumap read is left exactly as it is (see `read_patiently`). A setting that is
    /// there but cannot be read, and a whole file that cannot be, take the cautious side (see
    /// [`cautious`]).
    pub fn load_or_set_aside(path: &Path) -> (Self, Option<String>) {
        let bytes = match Self::read_patiently(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => return Self::cautious_for_now(path, &e),
        };
        let (text, replaced) = salvage::decode(&bytes);
        if !replaced {
            if let Ok(settings) = toml::from_str(&text) {
                return Self::with_current_model(settings, path);
            }
        }
        let mut table = match toml::from_str::<toml::Table>(&text) {
            Ok(table) => table,
            Err(e) => return Self::start_cautious(path, &e.to_string()),
        };
        let mut dropped = Vec::new();
        // Only bytes that were not text leave the mark: one a person typed stays.
        if replaced {
            salvage::drop_replaced(&mut table, "", &mut dropped);
        }
        let (mut settings, unreadable) = salvage::keep_readable(table);
        dropped.extend(unreadable);
        if dropped.is_empty() {
            return (settings, None);
        }
        log::warn!(
            "settings {} could not all be read; dropped {dropped:?}",
            path.display()
        );
        let today = crate::assistant_day::current_epoch_day_or(settings.utc_offset);
        let careful = cautious::after_dropping(&mut settings, &dropped, today);
        let what = Self::dropped_says(&dropped, &careful);
        let kept = match salvage::set_aside(path, salvage::Aside::Copy) {
            Ok(aside) => {
                if let Err(e) = settings.save_to(path) {
                    log::warn!("cannot rewrite the settings {}: {e}", path.display());
                }
                format!(" The old file is kept beside it as {aside}.")
            }
            Err(e) => {
                log::warn!("cannot keep a copy of the settings {}: {e}", path.display());
                salvage::hold(path);
                " A copy of the old file could not be kept, so lumap leaves it as it is.".into()
            }
        };
        (settings, Some(format!("{what}{kept}")))
    }

    /// Reads `path`, trying again for about a second while the system refuses (an antivirus
    /// or a backup holding the file at start). A missing file is said at once.
    fn read_patiently(path: &Path) -> std::io::Result<Vec<u8>> {
        let mut tries = 1;
        loop {
            match std::fs::read(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound && tries < READ_TRIES => {
                    log::warn!("cannot read the settings {} yet: {e}", path.display());
                    tries += 1;
                    std::thread::sleep(READ_PAUSE);
                }
                read => return read,
            }
        }
    }

    /// The settings for this run only when the file at `path` is there but the system will not
    /// let lumap read it: nothing is moved or written, and the file is never saved over in this
    /// run, so the next start reads it again.
    fn cautious_for_now(path: &Path, error: &std::io::Error) -> (Self, Option<String>) {
        log::warn!("cannot read the settings {}: {error}", path.display());
        salvage::hold(path);
        let careful = cautious::WHOLE_FILE_SAYS;
        let said = format!(
            "Your settings file could not be opened ({error}), so lumap uses cautious settings \
             until it is started again. {careful} The file is left as it is and nothing is saved \
             over it."
        );
        (
            Self::cautious(crate::assistant_day::current_epoch_day()),
            Some(said),
        )
    }

    /// The sentences naming the settings that were dropped, and those of them that were set to
    /// the cautious choice instead of lumap's own.
    fn dropped_says(dropped: &[String], careful: &[String]) -> String {
        let own: Vec<String> = dropped
            .iter()
            .filter(|d| !careful.iter().any(|c| c == *d))
            .cloned()
            .collect();
        let mut said = Vec::new();
        if !own.is_empty() {
            let keys = salvage::and_list(&own);
            said.push(if own.len() == 1 {
                format!("The setting {keys} could not be read and is back to lumap's own.")
            } else {
                format!("The settings {keys} could not be read and are back to lumap's own.")
            });
        }
        if !careful.is_empty() {
            let keys = salvage::and_list(careful);
            said.push(if careful.len() == 1 {
                format!(
                    "The setting {keys} could not be read, so it is set to the cautious choice."
                )
            } else {
                format!(
                    "The settings {keys} could not be read, so they are set to the cautious choice."
                )
            });
        }
        said.join(" ")
    }

    /// lumap's own settings with every caution taken: what a file that cannot be read at all
    /// starts from.
    #[must_use]
    pub fn cautious(today: u64) -> Self {
        let mut settings = Self::default();
        cautious::all(&mut settings, today);
        settings
    }

    /// Starts from [`Self::cautious`] because the file at `path` was read but makes no sense
    /// at all (`error`): the file is set aside whole and the cautious settings are written in its
    /// place, so the next start reads them and says nothing. A file that cannot be moved is left
    /// as it is and never written over.
    fn start_cautious(path: &Path, error: &str) -> (Self, Option<String>) {
        let settings = Self::cautious(crate::assistant_day::current_epoch_day());
        let careful = cautious::WHOLE_FILE_SAYS;
        let said = match salvage::set_aside(path, salvage::Aside::Move) {
            Ok(aside) => {
                log::warn!("the settings cannot be read and are set aside as {aside}: {error}");
                if let Err(e) = settings.save_to(path) {
                    log::warn!("cannot write the settings {}: {e}", path.display());
                }
                format!(
                    "Your settings file could not be read, so lumap starts with its own, \
                     cautious settings. {careful} The old file is kept beside it as {aside}."
                )
            }
            Err(e) => {
                log::warn!("the settings cannot be read nor set aside ({e}): {error}");
                salvage::hold(path);
                format!(
                    "Your settings file could not be read, so lumap starts with its own, \
                     cautious settings. {careful} The old file could not be kept aside, so \
                     lumap leaves it as it is and does not save over it."
                )
            }
        };
        (settings, Some(said))
    }

    /// Settings just read from `path`, with an untouched old default model moved on. The move
    /// is saved at once so it happens, and is said, only one time.
    fn with_current_model(mut settings: Self, path: &Path) -> (Self, Option<String>) {
        let was_looked_at = settings.assistant.model_default_moved;
        let said = settings.assistant.move_old_default_model();
        if !was_looked_at {
            if let Err(e) = settings.save_to(path) {
                log::warn!("cannot save settings to {}: {e}", path.display());
            }
        }
        (settings, said)
    }

    /// Loads from a specific file, as it is (nothing is moved on or written).
    pub fn load_from(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        toml::from_str(&text).map_err(|e| e.to_string())
    }

    /// Saves to the default location. Errors are logged, never fatal.
    pub fn save(&self) {
        if let Some(p) = settings_path() {
            if let Err(e) = self.save_to(&p) {
                log::warn!("cannot save settings to {}: {e}", p.display());
            }
        }
    }

    /// Saves to a specific file atomically (`temp -> sync_all -> rename`), creating its folder.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if salvage::held(path) {
            return Err(
                "the old settings file could not be set aside, so it is kept as it is".into(),
            );
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        // Written outside the gate; only looking again and the rename wait for the spend
        // writer (see [`spend`]).
        let tmp = spend::write_temp(path, &text)?;
        let _gate = spend::gate();
        if salvage::held(path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(
                "the old settings file could not be set aside, so it is kept as it is".into(),
            );
        }
        spend::place(&tmp, path)
    }

    /// Moves `path` to the front of the recent list, dropping duplicates and the overflow.
    pub fn push_recent(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }

    /// The last setlist, when its file is still there.
    pub fn existing_last_setlist(&self) -> Option<&Path> {
        self.last_setlist.as_deref().filter(|p| p.is_file())
    }

    /// Recent entries that still exist on disk.
    pub fn existing_recent(&self) -> Vec<PathBuf> {
        self.recent.iter().filter(|p| p.exists()).cloned().collect()
    }

    /// Last night's session from `last-night.toml` or `settings.toml` (newest first).
    pub fn effective_last_night(&self) -> (Option<crate::recover::LastNight>, Option<String>) {
        crate::recover::resolve_last_night(self.last_night.as_ref())
    }
}

#[path = "settings_salvage.rs"]
pub mod salvage;

#[path = "settings_cautious.rs"]
pub mod cautious;

#[path = "settings_spend.rs"]
pub mod spend;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "settings_tests.rs"]
mod tests;
