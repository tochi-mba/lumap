//! Synced per-piece horology, chimes, timer cues, and room-safe audio scheduling.
//!
//! Each piece carries an optional [`PieceAudioConfig`] (defaulting to silent via
//! `#[serde(default)]` without bumping `SCHEMA_VERSION`). [`PieceAudioScheduler`] steps
//! strictly on single [`crate::room_clock::RoomClock`] second and minute transitions so
//! waking from hours of computer sleep never triggers a burst of catch-up ticks or bells.

use crate::project::ambient_sound::{hearing, Hearing};
use crate::room_clock::Reading;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Default volume multiplier (`0.0..=1.0`) for piece audio.
pub const DEFAULT_PIECE_AUDIO_VOLUME: f32 = 0.7;
/// Default local start hour (`08:00`) when the active quiet-window schedule begins.
pub const DEFAULT_ACTIVE_START_HOUR: u8 = 8;
/// Default local end hour (`22:00`) when the active quiet-window schedule ends.
pub const DEFAULT_ACTIVE_END_HOUR: u8 = 22;
/// Seconds between consecutive hour tolls in [`HourStrikeMode::CountHourTolls`].
pub const TOLL_SPACING_SECS: f64 = 1.1;
/// Volume multiplier applied automatically during Evening Wind-Down.
pub const WIND_DOWN_AUDIO_SCALE: f32 = 0.45;
/// Maximum allowed queued toll delay (seconds) before discarding stale tolls after sleep/wake.
const MAX_TOLL_LATE_SECS: f64 = 5.0;

fn default_true() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(v: &bool) -> bool {
    *v
}

const fn default_volume() -> f32 {
    DEFAULT_PIECE_AUDIO_VOLUME
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_volume(v: &f32) -> bool {
    (*v - DEFAULT_PIECE_AUDIO_VOLUME).abs() < 1e-6
}

const fn default_start_hour() -> u8 {
    DEFAULT_ACTIVE_START_HOUR
}

const fn default_end_hour() -> u8 {
    DEFAULT_ACTIVE_END_HOUR
}

fn clean_opt_path(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// One-click preset profiles for piece horology and chime audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceAudioPreset {
    /// No ticks, detents, or chimes.
    #[default]
    Silent,
    /// Soft quartz second click and gentle hourly tone.
    SoftQuartz,
    /// Warm grandfather pendulum beat, brass minute detent, and quarter-hour chime.
    Grandfather,
    /// Mechanical escapement with cathedral/church hour tolls.
    ChurchBells,
    /// Soft pulse with temple singing bowl every half hour.
    ZenBowl,
    /// Custom per-slot styles and optional user audio files.
    Custom,
}

impl PieceAudioPreset {
    /// All presets in UI display order.
    pub const ALL: [Self; 6] = [
        Self::Silent,
        Self::SoftQuartz,
        Self::Grandfather,
        Self::ChurchBells,
        Self::ZenBowl,
        Self::Custom,
    ];

    /// Plain-English label for UI chips and selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Silent => "Silent",
            Self::SoftQuartz => "Soft Quartz",
            Self::Grandfather => "Grandfather",
            Self::ChurchBells => "Church Bells",
            Self::ZenBowl => "Zen Bowl",
            Self::Custom => "Custom",
        }
    }
}

/// Alternating second-hand `tick` / `tock` timbre style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockTickStyle {
    /// No second-hand ticks.
    #[default]
    Off,
    /// Crisp low-volume quartz pulse.
    QuartzClick,
    /// Traditional twin-impulse watch/clock escapement.
    MechanicalEscapement,
    /// Deep wooden pendulum beat.
    GrandfatherPendulum,
    /// Dry studio woodblock tick/tock.
    StudioWood,
    /// Ultra-soft low-harmonic pulse.
    SoftPulse,
    /// User-supplied `.wav`/`.ogg`/`.mp3` files.
    CustomFile,
}

impl ClockTickStyle {
    /// All tick styles in UI order.
    pub const ALL: [Self; 7] = [
        Self::Off,
        Self::QuartzClick,
        Self::MechanicalEscapement,
        Self::GrandfatherPendulum,
        Self::StudioWood,
        Self::SoftPulse,
        Self::CustomFile,
    ];

    /// Plain-English label for UI selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::QuartzClick => "Quartz click",
            Self::MechanicalEscapement => "Mechanical escapement",
            Self::GrandfatherPendulum => "Grandfather pendulum",
            Self::StudioWood => "Studio wood",
            Self::SoftPulse => "Soft pulse",
            Self::CustomFile => "Custom file",
        }
    }
}

/// Minute-hand transition cue style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MinuteCueStyle {
    /// No minute transition sound.
    #[default]
    Off,
    /// Soft subtle click on minute change.
    SoftClick,
    /// Gentle brass mechanical detent.
    BrassDetent,
    /// Light calm ping on minute change.
    SubtlePing,
    /// User-supplied custom minute audio file.
    CustomFile,
}

impl MinuteCueStyle {
    /// All minute cue styles in UI order.
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::SoftClick,
        Self::BrassDetent,
        Self::SubtlePing,
        Self::CustomFile,
    ];

    /// Plain-English label for UI selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::SoftClick => "Soft click",
            Self::BrassDetent => "Brass detent",
            Self::SubtlePing => "Subtle ping",
            Self::CustomFile => "Custom file",
        }
    }
}

/// When scheduled clock chimes ring.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChimeInterval {
    /// Chimes disabled.
    #[default]
    Off,
    /// Ring at `:00` of every hour.
    EveryHour,
    /// Ring at `:00` and `:30`.
    Every30Min,
    /// Ring at `:00`, `:15`, `:30`, and `:45`.
    Every15Min,
    /// Ring every `N` minutes past midnight (`1..=720`).
    CustomMinutes(u16),
    /// Ring only at explicit `"HH:MM"` local times (24-hour format).
    ScheduledTimes(Vec<String>),
}

impl ChimeInterval {
    /// True when `minute_of_day` (`0..1440`) matches this chime schedule.
    #[must_use]
    pub fn matches_minute(&self, minute_of_day: u32) -> bool {
        let m = minute_of_day % 1440;
        match self {
            Self::Off => false,
            Self::EveryHour => m.is_multiple_of(60),
            Self::Every30Min => m.is_multiple_of(30),
            Self::Every15Min => m.is_multiple_of(15),
            Self::CustomMinutes(n) => {
                let step = u32::from((*n).max(1));
                m.is_multiple_of(step)
            }
            Self::ScheduledTimes(times) => times.iter().any(|t| parse_hhmm(t) == Some(m)),
        }
    }

    /// Plain-English summary label for UI controls.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Off => "Off".to_string(),
            Self::EveryHour => "Every hour".to_string(),
            Self::Every30Min => "Every 30 min".to_string(),
            Self::Every15Min => "Every 15 min".to_string(),
            Self::CustomMinutes(n) => format!("Every {n} min"),
            Self::ScheduledTimes(list) => {
                if list.is_empty() {
                    "Scheduled times".to_string()
                } else {
                    format!("Scheduled ({})", list.len())
                }
            }
        }
    }
}

/// Parses `"HH:MM"` (24-hour local time) into minutes past midnight (`0..1440`).
#[must_use]
pub fn parse_hhmm(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    let (hh, mm) = trimmed.split_once(':')?;
    let h: u32 = hh.trim().parse().ok()?;
    let m: u32 = mm.trim().parse().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Timbre for clock chimes and hour tolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChimeBellStyle {
    /// Silent bell.
    #[default]
    Off,
    /// Multi-partial bronze church bell.
    ChurchBell,
    /// Classic 4-note E-major Westminster quarters + hour strike.
    Westminster,
    /// Deep cathedral bronze toll.
    CathedralToll,
    /// Warm grandfather tubular chime.
    GrandfatherChime,
    /// Harmonic temple singing bowl with gentle beating partials.
    TempleBowl,
    /// Calm pure minimal chime tone.
    MinimalTone,
    /// User-supplied custom chime audio file.
    CustomFile,
}

impl ChimeBellStyle {
    /// All bell styles in UI display order.
    pub const ALL: [Self; 8] = [
        Self::Off,
        Self::ChurchBell,
        Self::Westminster,
        Self::CathedralToll,
        Self::GrandfatherChime,
        Self::TempleBowl,
        Self::MinimalTone,
        Self::CustomFile,
    ];

    /// Plain-English label for UI selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::ChurchBell => "Church bell",
            Self::Westminster => "Westminster",
            Self::CathedralToll => "Cathedral toll",
            Self::GrandfatherChime => "Grandfather chime",
            Self::TempleBowl => "Temple bowl",
            Self::MinimalTone => "Minimal tone",
            Self::CustomFile => "Custom file",
        }
    }
}

/// How top-of-the-hour strikes are counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HourStrikeMode {
    /// One single chime strike per scheduled chime.
    #[default]
    SingleStrike,
    /// Strike 1..=12 times on the top of the hour (`:00`), spaced ~1.1 s apart.
    CountHourTolls,
}

impl HourStrikeMode {
    /// All strike modes in UI display order.
    pub const ALL: [Self; 2] = [Self::SingleStrike, Self::CountHourTolls];

    /// Plain-English label for UI selectors.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SingleStrike => "Single strike",
            Self::CountHourTolls => "Count hour tolls (1-12)",
        }
    }
}

/// Audio cues for Timer / Pomodoro widgets and Memory Pin countdowns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct TimerAudioCues {
    /// Play a soft countdown tick on each of the final 10 seconds.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub final_ten_ticks: bool,
    /// Play a distinct completion chime when a work or break interval finishes.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub completion_chime: bool,
    /// Play a completion chime when a spatial memory-pin countdown finishes.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub memory_pin_countdown_chime: bool,
    /// Play a subtle cue at 75%, 50%, and 25% timer progress.
    #[serde(default)]
    pub quarter_progress_cue: bool,
}

impl Default for TimerAudioCues {
    fn default() -> Self {
        Self {
            final_ten_ticks: true,
            completion_chime: true,
            memory_pin_countdown_chime: true,
            quarter_progress_cue: false,
        }
    }
}

/// Active local-hour window restricting when piece audio may chime or tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuietWindow {
    /// When `true`, piece audio only plays during `[start_hour, end_hour)`.
    #[serde(default)]
    pub enabled: bool,
    /// Local hour (`0..=23`) when piece audio begins being audible (e.g. `8` for `08:00`).
    #[serde(default = "default_start_hour")]
    pub start_hour: u8,
    /// Local hour (`0..=23`) when piece audio goes quiet (e.g. `22` for `22:00`).
    #[serde(default = "default_end_hour")]
    pub end_hour: u8,
}

impl Default for QuietWindow {
    fn default() -> Self {
        Self {
            enabled: false,
            start_hour: default_start_hour(),
            end_hour: default_end_hour(),
        }
    }
}

impl QuietWindow {
    /// Returns a copy with hours clamped to `0..=23`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            enabled: self.enabled,
            start_hour: self.start_hour.min(23),
            end_hour: self.end_hour.min(23),
        }
    }

    /// True when `local_hour` (`0.0..24.0`) is permitted to play audio.
    #[must_use]
    pub fn allows_hour(self, local_hour: f64) -> bool {
        if !self.enabled {
            return true;
        }
        let hour = if local_hour.is_finite() {
            local_hour.rem_euclid(24.0)
        } else {
            return false;
        };
        let s = f64::from(self.start_hour.min(23));
        let e = f64::from(self.end_hour.min(23));
        if (s - e).abs() < 1e-6 {
            true
        } else if s < e {
            hour >= s && hour < e
        } else {
            hour >= s || hour < e
        }
    }
}

/// Live room conditions governing whether piece audio plays and at what scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct AudioGateState {
    /// Focus / Do Not Disturb mode is active.
    pub focus_active: bool,
    /// Room settled into sleep blackout (`0.0` gain).
    pub room_asleep: bool,
    /// Evening Wind-Down is active (auto-attenuated to `0.45x`).
    pub wind_down_active: bool,
    /// A live Cue show is running (`0.0` gain).
    pub show_running: bool,
}

impl AudioGateState {
    /// Combined room safety gain multiplier (`0.0`, `0.45`, or `1.0`).
    #[must_use]
    pub const fn gain_scale(self, mute_in_focus: bool) -> f32 {
        if self.room_asleep || self.show_running || (mute_in_focus && self.focus_active) {
            0.0
        } else if self.wind_down_active {
            WIND_DOWN_AUDIO_SCALE
        } else {
            1.0
        }
    }
}

/// Per-piece horology, chime, timer cue, and custom sound configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PieceAudioConfig {
    /// Master switch for synced audio on this piece.
    #[serde(default)]
    pub enabled: bool,
    /// Selected 1-click preset profile (`Silent` by default).
    #[serde(default)]
    pub preset: PieceAudioPreset,
    /// Independent piece audio loudness (`0.0..=1.0`, default `0.7`).
    #[serde(default = "default_volume", skip_serializing_if = "is_default_volume")]
    pub volume: f32,
    /// Alternating second-hand `tick`/`tock` style.
    #[serde(default)]
    pub tick_style: ClockTickStyle,
    /// Minute-hand transition cue style.
    #[serde(default)]
    pub minute_cue: MinuteCueStyle,
    /// Interval or scheduled times for clock chimes.
    #[serde(default)]
    pub chime_interval: ChimeInterval,
    /// Bell timbre for chimes.
    #[serde(default)]
    pub bell_style: ChimeBellStyle,
    /// Whether top-of-the-hour chimes strike once or count 1..=12 hours.
    #[serde(default)]
    pub hour_strike_mode: HourStrikeMode,
    /// Timer, Pomodoro, and memory-pin countdown cue switches.
    #[serde(default)]
    pub timer_cues: TimerAudioCues,
    /// Emit a subtle synced visual pulse ripple on the piece's own surface when a chime strikes.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub visual_pulse_on_chime: bool,
    /// Mute this piece's synced audio while Focus / Do Not Disturb is active.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub mute_in_focus: bool,
    /// Optional active local-hour window outside which piece audio stays silent.
    #[serde(default)]
    pub quiet_window: QuietWindow,
    /// Optional custom `.wav`/`.ogg`/`.mp3` path for `tick` beats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_tick_path: Option<String>,
    /// Optional custom `.wav`/`.ogg`/`.mp3` path for `tock` beats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_tock_path: Option<String>,
    /// Optional custom `.wav`/`.ogg`/`.mp3` path for minute detents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_minute_path: Option<String>,
    /// Optional custom `.wav`/`.ogg`/`.mp3` path for chimes/bells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_chime_path: Option<String>,
}

impl Default for PieceAudioConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: PieceAudioPreset::Silent,
            volume: default_volume(),
            tick_style: ClockTickStyle::Off,
            minute_cue: MinuteCueStyle::Off,
            chime_interval: ChimeInterval::Off,
            bell_style: ChimeBellStyle::Off,
            hour_strike_mode: HourStrikeMode::SingleStrike,
            timer_cues: TimerAudioCues::default(),
            visual_pulse_on_chime: true,
            mute_in_focus: true,
            quiet_window: QuietWindow::default(),
            custom_tick_path: None,
            custom_tock_path: None,
            custom_minute_path: None,
            custom_chime_path: None,
        }
    }
}

impl PieceAudioConfig {
    /// True when at default silent settings (omitted cleanly from project files).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Builds a configuration initialised to `preset`.
    #[must_use]
    pub fn from_preset(preset: PieceAudioPreset) -> Self {
        let mut cfg = Self::default();
        cfg.apply_preset(preset);
        cfg
    }

    /// Applies `preset`, preserving quiet window, volume, and custom paths when switching to `Custom`.
    pub fn apply_preset(&mut self, preset: PieceAudioPreset) {
        self.preset = preset;
        match preset {
            PieceAudioPreset::Silent => {
                self.enabled = false;
                self.tick_style = ClockTickStyle::Off;
                self.minute_cue = MinuteCueStyle::Off;
                self.chime_interval = ChimeInterval::Off;
                self.bell_style = ChimeBellStyle::Off;
                self.hour_strike_mode = HourStrikeMode::SingleStrike;
            }
            PieceAudioPreset::SoftQuartz => {
                self.enabled = true;
                self.tick_style = ClockTickStyle::QuartzClick;
                self.minute_cue = MinuteCueStyle::SoftClick;
                self.chime_interval = ChimeInterval::EveryHour;
                self.bell_style = ChimeBellStyle::MinimalTone;
                self.hour_strike_mode = HourStrikeMode::SingleStrike;
            }
            PieceAudioPreset::Grandfather => {
                self.enabled = true;
                self.tick_style = ClockTickStyle::GrandfatherPendulum;
                self.minute_cue = MinuteCueStyle::BrassDetent;
                self.chime_interval = ChimeInterval::Every15Min;
                self.bell_style = ChimeBellStyle::GrandfatherChime;
                self.hour_strike_mode = HourStrikeMode::CountHourTolls;
            }
            PieceAudioPreset::ChurchBells => {
                self.enabled = true;
                self.tick_style = ClockTickStyle::MechanicalEscapement;
                self.minute_cue = MinuteCueStyle::SubtlePing;
                self.chime_interval = ChimeInterval::EveryHour;
                self.bell_style = ChimeBellStyle::ChurchBell;
                self.hour_strike_mode = HourStrikeMode::CountHourTolls;
            }
            PieceAudioPreset::ZenBowl => {
                self.enabled = true;
                self.tick_style = ClockTickStyle::SoftPulse;
                self.minute_cue = MinuteCueStyle::SubtlePing;
                self.chime_interval = ChimeInterval::Every30Min;
                self.bell_style = ChimeBellStyle::TempleBowl;
                self.hour_strike_mode = HourStrikeMode::SingleStrike;
            }
            PieceAudioPreset::Custom => {
                self.enabled = true;
            }
        }
    }

    /// Returns a copy with volume, quiet hours, custom minutes, and file paths sanitised.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            DEFAULT_PIECE_AUDIO_VOLUME
        };
        let chime_interval = match &self.chime_interval {
            ChimeInterval::CustomMinutes(n) => ChimeInterval::CustomMinutes((*n).clamp(1, 720)),
            ChimeInterval::ScheduledTimes(times) => ChimeInterval::ScheduledTimes(
                times
                    .iter()
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect(),
            ),
            other => other.clone(),
        };
        Self {
            enabled: self.enabled,
            preset: self.preset,
            volume,
            tick_style: self.tick_style,
            minute_cue: self.minute_cue,
            chime_interval,
            bell_style: self.bell_style,
            hour_strike_mode: self.hour_strike_mode,
            timer_cues: self.timer_cues.clone(),
            visual_pulse_on_chime: self.visual_pulse_on_chime,
            mute_in_focus: self.mute_in_focus,
            quiet_window: self.quiet_window.sanitised(),
            custom_tick_path: clean_opt_path(self.custom_tick_path.as_deref()),
            custom_tock_path: clean_opt_path(self.custom_tock_path.as_deref()),
            custom_minute_path: clean_opt_path(self.custom_minute_path.as_deref()),
            custom_chime_path: clean_opt_path(self.custom_chime_path.as_deref()),
        }
    }

    /// Effective linear gain (`0.0..=1.0`) given `local_hour` and live room `gate`.
    #[must_use]
    pub fn effective_gain(&self, local_hour: f64, gate: &AudioGateState) -> f32 {
        if !self.enabled || !self.quiet_window.allows_hour(local_hour) {
            return 0.0;
        }
        let vol = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            DEFAULT_PIECE_AUDIO_VOLUME
        };
        (vol * gate.gain_scale(self.mute_in_focus)).clamp(0.0, 1.0)
    }
}

/// Spatial [`Hearing`] parameters for a piece at `(x, depth, hidden)` under `cfg` and `gate`.
#[must_use]
pub fn piece_hearing(
    x: f64,
    depth: f64,
    hidden: bool,
    cfg: &PieceAudioConfig,
    local_hour: f64,
    gate: &AudioGateState,
) -> Hearing {
    let base = hearing(x, depth, hidden);
    let gain = (base.gain * f64::from(cfg.effective_gain(local_hour, gate))).clamp(0.0, 1.0);
    Hearing {
        gain,
        pan: base.pan,
        lowpass_hz: base.lowpass_hz,
    }
}

/// Discrete audio/visual events emitted by [`PieceAudioScheduler`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PieceSoundEvent {
    /// Second-hand transition (`tock == true` on odd seconds).
    SecondTick {
        /// True on alternating `tock` beats.
        tock: bool,
    },
    /// Minute-hand transition detent or timer quarter progress cue.
    MinuteDetent,
    /// Scheduled clock chime or one toll of a multi-toll hour strike.
    ChimeStrike {
        /// Bell timbre to synthesize/play.
        bell: ChimeBellStyle,
        /// 1-based strike index (`1..=total_tolls`).
        toll_index: u8,
        /// Total strikes in this chime sequence (`1` or `1..=12`).
        total_tolls: u8,
        /// True when the piece should flash a subtle surface light ripple.
        trigger_visual_pulse: bool,
    },
    /// Timer final-10-second countdown tick.
    TimerTick {
        /// Whole seconds remaining (`1..=10`).
        remaining_secs: u32,
    },
    /// Timer, Pomodoro, or memory-pin countdown completion chime.
    TimerComplete {
        /// True when a Pomodoro break interval ended (distinct timbre).
        is_break: bool,
    },
}

#[derive(Debug, Clone)]
struct QueuedToll {
    due_at_s: f64,
    bell: ChimeBellStyle,
    toll_index: u8,
    total_tolls: u8,
    trigger_visual_pulse: bool,
}

/// Deterministic per-piece scheduler stepped on `RoomClock` and timer transitions.
#[derive(Debug, Clone, Default)]
pub struct PieceAudioScheduler {
    last_unix_second: Option<i64>,
    last_minute_key: Option<(i64, u32)>,
    pending_tolls: VecDeque<QueuedToll>,
    last_timer_remaining: Option<u32>,
    last_pin_remaining: Option<u32>,
}

impl PieceAudioScheduler {
    /// Creates a fresh scheduler with no prior transitions.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all pending tolls and transition history.
    pub fn reset(&mut self) {
        self.last_unix_second = None;
        self.last_minute_key = None;
        self.pending_tolls.clear();
        self.last_timer_remaining = None;
        self.last_pin_remaining = None;
    }

    /// Number of upcoming spaced hour tolls currently queued.
    #[must_use]
    pub fn pending_toll_count(&self) -> usize {
        self.pending_tolls.len()
    }

    /// Advances the clock horology & chime scheduler for one frame at `now_s` (Unix seconds)
    /// and [`Reading`] from [`crate::room_clock::RoomClock::tick`].
    pub fn step_clock(
        &mut self,
        now_s: f64,
        reading: &Reading,
        cfg: &PieceAudioConfig,
        gate: &AudioGateState,
    ) -> Vec<PieceSoundEvent> {
        let mut events = Vec::new();
        if !now_s.is_finite() {
            return events;
        }
        let whole_sec = now_s.floor() as i64;
        let clean = cfg.sanitised();
        let audible = clean.effective_gain(reading.hour, gate) > 1e-4;

        let prev_sec = self.last_unix_second;
        self.last_unix_second = Some(whole_sec);

        if !audible || reading.fresh {
            self.pending_tolls.clear();
            if let Some(last_p) = reading.passed.last() {
                self.last_minute_key = Some((last_p.day, last_p.minute));
            }
            return events;
        }

        // Detect first tick, backward jumps, or sleep/wake jumps (> 2 seconds): never replay missed events.
        let reset_jump = prev_sec.is_none_or(|p| whole_sec < p || (whole_sec - p) > 2);
        if reset_jump {
            self.pending_tolls.clear();
            if let Some(last_p) = reading.passed.last() {
                self.last_minute_key = Some((last_p.day, last_p.minute));
            }
            return events;
        }

        // Drain due queued tolls (works cleanly across sub-second frames at ~1.1 s spacing).
        while let Some(front) = self.pending_tolls.front() {
            if now_s - front.due_at_s > MAX_TOLL_LATE_SECS {
                self.pending_tolls.clear();
                break;
            }
            if now_s >= front.due_at_s {
                if let Some(toll) = self.pending_tolls.pop_front() {
                    events.push(PieceSoundEvent::ChimeStrike {
                        bell: toll.bell,
                        toll_index: toll.toll_index,
                        total_tolls: toll.total_tolls,
                        trigger_visual_pulse: toll.trigger_visual_pulse,
                    });
                }
            } else {
                break;
            }
        }

        let new_second = prev_sec.is_some_and(|p| whole_sec > p);
        if !new_second {
            return events;
        }

        // Single-step second tick (alternating tick/tock).
        if clean.tick_style != ClockTickStyle::Off {
            let tock = whole_sec.rem_euclid(2) == 1;
            events.push(PieceSoundEvent::SecondTick { tock });
        }

        // Only evaluate current (`late == 0`) minute transitions; ignore slept-through minutes.
        if let Some(curr) = reading.passed.iter().rev().find(|p| p.late == 0) {
            let key = (curr.day, curr.minute);
            if self.last_minute_key != Some(key) {
                self.last_minute_key = Some(key);
                if clean.minute_cue != MinuteCueStyle::Off {
                    events.push(PieceSoundEvent::MinuteDetent);
                }
                if clean.bell_style != ChimeBellStyle::Off
                    && clean.chime_interval.matches_minute(curr.minute)
                {
                    self.enqueue_chime(now_s, curr.minute, &clean, &mut events);
                }
            }
        }

        events
    }

    fn enqueue_chime(
        &mut self,
        now_s: f64,
        minute_of_day: u32,
        cfg: &PieceAudioConfig,
        events: &mut Vec<PieceSoundEvent>,
    ) {
        self.pending_tolls.clear();
        let m = minute_of_day % 1440;
        let total_tolls: u8 =
            if cfg.hour_strike_mode == HourStrikeMode::CountHourTolls && m.is_multiple_of(60) {
                let h12 = ((m / 60) % 12) as u8;
                if h12 == 0 {
                    12
                } else {
                    h12
                }
            } else {
                1
            };

        events.push(PieceSoundEvent::ChimeStrike {
            bell: cfg.bell_style,
            toll_index: 1,
            total_tolls,
            trigger_visual_pulse: cfg.visual_pulse_on_chime,
        });

        for idx in 2..=total_tolls {
            self.pending_tolls.push_back(QueuedToll {
                due_at_s: now_s + TOLL_SPACING_SECS * f64::from(idx - 1),
                bell: cfg.bell_style,
                toll_index: idx,
                total_tolls,
                trigger_visual_pulse: cfg.visual_pulse_on_chime,
            });
        }
    }

    /// Advances Timer / Pomodoro audio cues (`final_ten_ticks`, `quarter_progress_cue`,
    /// `completion_chime`) on downward remaining-second transitions.
    pub fn step_timer(
        &mut self,
        remaining_secs: u32,
        running: bool,
        is_break: bool,
        total_secs: u32,
        cfg: &PieceAudioConfig,
        local_hour: f64,
        gate: &AudioGateState,
    ) -> Vec<PieceSoundEvent> {
        let mut events = Vec::new();
        let clean = cfg.sanitised();
        let prev = self.last_timer_remaining;
        self.last_timer_remaining = Some(remaining_secs);

        if !running || clean.effective_gain(local_hour, gate) <= 1e-4 {
            return events;
        }
        let Some(prev_rem) = prev else {
            return events;
        };
        if remaining_secs >= prev_rem || prev_rem - remaining_secs > 15 {
            return events;
        }

        if remaining_secs == 0 && prev_rem > 0 && clean.timer_cues.completion_chime {
            events.push(PieceSoundEvent::TimerComplete { is_break });
        } else if (1..=10).contains(&remaining_secs) && clean.timer_cues.final_ten_ticks {
            events.push(PieceSoundEvent::TimerTick { remaining_secs });
        } else if clean.timer_cues.quarter_progress_cue && total_secs >= 60 {
            for q in [1, 2, 3] {
                let mark = (total_secs * q) / 4;
                if prev_rem > mark && remaining_secs <= mark {
                    events.push(PieceSoundEvent::MinuteDetent);
                    break;
                }
            }
        }
        events
    }

    /// Advances spatial memory-pin countdown audio cues when crossing to completion (`0`).
    pub fn step_memory_pin_countdown(
        &mut self,
        remaining_secs: u32,
        active: bool,
        cfg: &PieceAudioConfig,
        local_hour: f64,
        gate: &AudioGateState,
    ) -> Vec<PieceSoundEvent> {
        let mut events = Vec::new();
        let clean = cfg.sanitised();
        let prev = self.last_pin_remaining;
        self.last_pin_remaining = Some(remaining_secs);

        if !active || clean.effective_gain(local_hour, gate) <= 1e-4 {
            return events;
        }
        let Some(prev_rem) = prev else {
            return events;
        };
        if remaining_secs >= prev_rem || prev_rem - remaining_secs > 15 {
            return events;
        }
        if remaining_secs == 0 && prev_rem > 0 && clean.timer_cues.memory_pin_countdown_chime {
            events.push(PieceSoundEvent::TimerComplete { is_break: false });
        } else if (1..=10).contains(&remaining_secs) && clean.timer_cues.final_ten_ticks {
            events.push(PieceSoundEvent::TimerTick { remaining_secs });
        }
        events
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "piece_audio_tests.rs"]
mod tests;
