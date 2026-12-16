//! Per-user settings: recent projects and preferences that are not part of a show.
//!
//! Stored as TOML under the platform config directory (`LUMAP_CONFIG_DIR` overrides it, which
//! the tests use). Missing or unreadable settings fall back to defaults; saving is best effort.

use crate::state::pad_book::PadBook;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Maximum entries in the recent list.
pub const MAX_RECENT: usize = 10;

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
    /// Grid divisions per axis.
    pub grid_divisions: u32,
    /// Seconds between autosaves.
    pub autosave_seconds: u64,
    /// Skip the welcome screen on launch.
    pub skip_welcome: bool,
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
    /// Folder for recordings; empty means `recordings` beside the show.
    pub record_folder: String,
    /// After a scan, read the places it is unsure of again close up.
    pub scan_closeups: bool,
    /// Before a scan, check that the camera sees the projectors' light.
    pub prove_camera: bool,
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
    /// Where each controller's sticks rest on this machine (`[lx, ly, rx, ry]`), by pad id
    /// (`mac:...` or `slot:N`), measured by "Centre sticks" and taken off before the deadzone.
    #[serde(default)]
    pub stick_rests: std::collections::BTreeMap<String, [f32; 4]>,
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

/// User preferences for the Claude room assistant sidecar and scan-review panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistantSettings {
    /// Master toggle allowing the assistant sidecar to run.
    pub enabled: bool,
    /// Preferred Claude model identifier.
    pub model: String,
    /// Soft session spend limit in USD before prompting/halting.
    pub max_budget_usd: f64,
    /// Explicit user consent to send captured room photos or views to Claude.
    pub allow_photos: bool,
    /// Auto-approve read-only inspection calls when not live.
    pub auto_approve_read_only: bool,
}

impl Default for AssistantSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            model: crate::assistant_anthropic::DEFAULT_MODEL.into(),
            max_budget_usd: 1.00,
            allow_photos: false,
            auto_approve_read_only: true,
        }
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
            grid_divisions: 10,
            autosave_seconds: 10,
            skip_welcome: false,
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
            record_folder: String::new(),
            scan_closeups: false,
            prove_camera: true,
            power: PowerSettings::default(),
            assistant: AssistantSettings::default(),
            ui_mode: UiMode::Starter,
            comfortable: false,
            reduce_motion: false,
            design_rail_widths: [0.0; 2],
            text_size: TextSize::Normal,
            wall_sim: WallSimSettings::default(),
            last_setlist: None,
            stick_rests: std::collections::BTreeMap::new(),
            games: crate::state::game_scores::RoomGameSettings::default(),
            pads: PadBook::default(),
            utc_offset: None,
            window: None,
        }
    }
}

/// Where settings live: `LUMAP_CONFIG_DIR` when set, else the platform config directory.
pub fn settings_path() -> Option<PathBuf> {
    settings_path_in(std::env::var_os("LUMAP_CONFIG_DIR"))
}

/// [`settings_path`] with the override passed in, so it is testable without touching the
/// process environment (which tests running in parallel share).
pub fn settings_path_in(override_dir: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let dir = match override_dir {
        Some(d) => PathBuf::from(d),
        None => dirs::config_dir()?.join("lumap"),
    };
    Some(dir.join("settings.toml"))
}

/// Writes `text` to `path` whole or not at all (`temp -> sync_all -> rename`), creating its
/// folder.
pub fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("settings.toml");
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    if let Err(e) = f.write_all(text.as_bytes()).and_then(|()| f.sync_all()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    drop(f);
    if let Err(err) = std::fs::rename(&tmp, path) {
        if err.kind() == std::io::ErrorKind::AlreadyExists
            || err.kind() == std::io::ErrorKind::PermissionDenied
        {
            let _ = std::fs::remove_file(path);
            if let Err(err2) = std::fs::rename(&tmp, path) {
                let _ = std::fs::remove_file(&tmp);
                return Err(err2.to_string());
            }
        } else {
            let _ = std::fs::remove_file(&tmp);
            return Err(err.to_string());
        }
    }
    Ok(())
}

impl Settings {
    /// Loads settings, falling back to defaults on any problem (see [`Self::load_saying`]).
    pub fn load() -> Self {
        Self::load_saying().0
    }

    /// Loads settings, with a sentence for the user when there were some that cannot be read.
    /// That file is set aside, or the next change would be saved over it.
    pub fn load_saying() -> (Self, Option<String>) {
        settings_path().map_or_else(|| (Self::default(), None), |p| Self::load_or_set_aside(&p))
    }

    /// [`Self::load_saying`] for the file at `path`. Only a file that was read and makes no
    /// sense is moved; one that is missing is a first start.
    pub fn load_or_set_aside(path: &Path) -> (Self, Option<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => {
                log::warn!("cannot read the settings {}: {e}", path.display());
                let said = format!("Your settings could not be read, so lumap uses its own: {e}");
                return (Self::default(), Some(said));
            }
        };
        match toml::from_str(&text) {
            Ok(settings) => (settings, None),
            Err(e) => {
                let aside = path.with_file_name("settings.bad.toml");
                let moved = std::fs::rename(path, &aside);
                log::warn!(
                    "the settings make no sense and are set aside in {} ({moved:?}): {e}",
                    aside.display()
                );
                let said = "Your settings file is damaged, so lumap starts with its own settings. \
                            The old file is kept beside it as settings.bad.toml.";
                (Self::default(), Some(said.into()))
            }
        }
    }

    /// Loads from a specific file.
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
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_whole(path, &text)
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
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn settings_that_make_no_sense_are_set_aside_and_said_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        assert_eq!(Settings::load_or_set_aside(&path).1, None, "a first start");
        std::fs::write(&path, "recent = [").unwrap();
        let (settings, said) = Settings::load_or_set_aside(&path);
        assert_eq!(settings.recent, Settings::default().recent);
        assert!(said.unwrap().contains("settings.bad.toml"));
        let aside = std::fs::read_to_string(dir.path().join("settings.bad.toml")).unwrap();
        assert_eq!(aside, "recent = [", "the old file can still be looked at");
        assert_eq!(Settings::load_or_set_aside(&path).1, None);
    }

    #[test]
    fn round_trip_and_recent_rules() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cfg").join("settings.toml");
        let mut s = Settings::default();
        for i in 0..12 {
            s.push_recent(&dir.path().join(format!("show{i}.toml")));
        }
        assert_eq!(s.recent.len(), MAX_RECENT);
        assert!(s.recent[0].ends_with("show11.toml"));
        s.push_recent(&dir.path().join("show5.toml"));
        assert!(s.recent[0].ends_with("show5.toml"));
        assert_eq!(
            s.recent
                .iter()
                .filter(|p| p.ends_with("show5.toml"))
                .count(),
            1
        );
        s.save_to(&path).unwrap();
        let back = Settings::load_from(&path).unwrap();
        assert_eq!(back, s);
        assert!(back.existing_recent().is_empty(), "none of the files exist");
        std::fs::write(dir.path().join("show5.toml"), "").unwrap();
        assert_eq!(back.existing_recent().len(), 1);
        assert!(Settings::load_from(&dir.path().join("missing.toml")).is_err());
        std::fs::write(&path, "not = [toml").unwrap();
        assert!(Settings::load_from(&path).is_err());
        std::fs::write(dir.path().join("file-as-dir"), b"not a directory").unwrap();
        assert!(Settings::default()
            .save_to(&dir.path().join("file-as-dir").join("x").join("s.toml"))
            .is_err());
    }

    #[test]
    fn the_last_setlist_is_kept_and_says_when_its_file_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let setlist = dir.path().join("friday.lumap-setlist.toml");
        assert_eq!(Settings::default().last_setlist, None);
        let s = Settings {
            last_setlist: Some(setlist.clone()),
            ..Settings::default()
        };
        s.save_to(&path).unwrap();
        let back = Settings::load_from(&path).unwrap();
        assert_eq!(back.last_setlist, Some(setlist.clone()));
        assert_eq!(back.existing_last_setlist(), None, "not written yet");
        std::fs::write(&setlist, "").unwrap();
        assert_eq!(back.existing_last_setlist(), Some(setlist.as_path()));
        // A file from before there was one reads as none, and none is not written.
        Settings::default().save_to(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("last_setlist"), "{text}");
        assert_eq!(Settings::load_from(&path).unwrap().last_setlist, None);
    }

    #[test]
    fn the_windows_size_is_kept_and_an_old_file_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let size = WindowSize {
            width: 1400,
            height: 700,
            maximised: true,
        };
        let s = Settings {
            window: Some(size),
            ..Settings::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap().window, Some(size));
        std::fs::write(&path, "osc_port = 9001\n").unwrap();
        assert_eq!(Settings::load_from(&path).unwrap().window, None);
    }

    #[test]
    fn the_recording_policy_is_kept_and_an_old_files_yes_or_no_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        for policy in RecordPolicy::ALL {
            let s = Settings {
                record_policy: policy,
                ..Settings::default()
            };
            s.save_to(&path).unwrap();
            assert_eq!(Settings::load_from(&path).unwrap().record_policy, policy);
        }
        for (old, policy) in [
            ("record_shows = true\n", RecordPolicy::EveryLiveShow),
            ("record_shows = false\n", RecordPolicy::PlaylistOptIn),
            ("osc_port = 9001\n", RecordPolicy::PlaylistOptIn),
        ] {
            std::fs::write(&path, old).unwrap();
            assert_eq!(Settings::load_from(&path).unwrap().record_policy, policy);
        }
    }

    #[test]
    fn partial_files_fill_defaults() {
        let s: Settings = toml::from_str("osc_port = 1").unwrap();
        assert_eq!(s.osc_port, 1);
        assert!(s.snap && s.edit_on_wall);
        assert_eq!(s.grid_divisions, 10);
        assert_eq!(s.ui_mode, UiMode::Starter);
        let studio: Settings = toml::from_str("ui_mode = \"studio\"").unwrap();
        assert_eq!(studio.ui_mode, UiMode::Studio);
        assert!(studio.ui_mode.is_studio());
        assert_eq!(studio.ui_mode.label(), "Studio");
        assert_eq!(s.text_size, TextSize::Normal);
        let larger: Settings = toml::from_str("text_size = \"larger\"").unwrap();
        assert_eq!(larger.text_size, TextSize::Larger);
        assert!(TextSize::ALL.windows(2).all(|w| w[0].zoom() < w[1].zoom()));
        assert_eq!(UiMode::Starter.label(), "Starter");
        assert!(s.stick_rests.is_empty(), "an old file has no stick rests");
        assert!(s.pads.is_empty(), "nor any controller's name");
    }

    #[test]
    fn stick_rests_round_trip_by_pad_id() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let mut s = Settings::default();
        s.pads.meet(&["mac:01".into()]);
        assert!(s.pads.rename("mac:01", "Shelf").is_ok());
        s.stick_rests
            .insert("slot:0".into(), [0.0, 0.15, -0.02, 0.0]);
        s.stick_rests
            .insert("mac:aabbccddeeff".into(), [0.01, 0.0, 0.0, 0.0]);
        s.save_to(&path).unwrap();
        let back = Settings::load_from(&path).unwrap();
        assert_eq!(back.stick_rests, s.stick_rests);
        assert_eq!(back.pads.name("mac:01").as_deref(), Some("Shelf"));
    }

    #[test]
    fn env_override_and_default_path() {
        // The override is tested through the pure helper: the process environment is shared
        // with the UI tests running alongside.
        let dir = tempfile::tempdir().unwrap();
        let path = settings_path_in(Some(dir.path().as_os_str().to_owned())).unwrap();
        assert_eq!(path, dir.path().join("settings.toml"));
        let default = settings_path_in(None);
        assert!(default.is_none_or(|p| p.ends_with("lumap/settings.toml")));
        let s = Settings {
            osc_port: 7,
            ..Settings::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path).unwrap().osc_port, 7);
        assert!(settings_path().is_some());
    }

    #[test]
    fn power_status_dims_controller_on_energy_saver_and_low_battery() {
        use lumap_sources::live_input::device_status::{Phone, Power, Reading};
        use lumap_sources::live_input::gamepad::GamepadState;

        let cfg = PowerSettings::default();
        let ac_reading = Reading {
            laptop: Some(Power {
                percent: 90,
                plugged: true,
            }),
            wifi: None,
            phone: Phone::Unknown,
            energy_saver: false,
        };
        let normal = evaluate_power(&cfg, &ac_reading, None);
        assert!(!normal.eco_active);
        assert_eq!(normal.controller_dim, None);
        assert!((normal.rumble_scale - 1.0).abs() < 1e-6);

        let saver_reading = Reading {
            energy_saver: true,
            ..ac_reading.clone()
        };
        let saver = evaluate_power(&cfg, &saver_reading, None);
        assert!(saver.eco_active);
        assert!(saver.cap_30fps && saver.pause_previews);
        assert_eq!(saver.controller_dim.map(|d| d.factor), Some(0.25));
        assert_eq!(saver.reason, "Windows Energy Saver");

        let dying_pad = GamepadState {
            connected: true,
            battery: Some("Dying"),
            ..GamepadState::default()
        };
        let pad_crit = evaluate_power(&cfg, &ac_reading, Some(&dying_pad));
        assert!(pad_crit.pad_low && pad_crit.pad_critical);
        assert!((pad_crit.rumble_scale - 0.0).abs() < 1e-6);
        assert_eq!(pad_crit.controller_dim.map(|d| d.factor), Some(0.15));
    }
}
