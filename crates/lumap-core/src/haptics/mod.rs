//! Granular controller haptics (dual-motor strength, duration, and Hz modulation) plus
//! `DualShock` 4 lightbar color and flash timing configuration.

use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// Maximum single rumble pulse duration in milliseconds (auto-zero guard).
pub const MAX_RUMBLE_MS: u32 = 4000;
/// Maximum pulse modulation frequency in Hertz (`0.0` = continuous solid rumble).
pub const MAX_RATE_HZ: f32 = 30.0;
/// Maximum configurable analog stick deadzone percent (`0..=40`).
pub const MAX_DEADZONE_PERCENT: u8 = 40;
/// Default analog stick deadzone percent.
pub const DEFAULT_DEADZONE_PERCENT: u8 = 15;
/// Default REX Signal Orange lightbar color.
pub const DEFAULT_LIGHTBAR_RGB: [u8; 3] = [232, 111, 44];

/// Dual-motor controller vibration pulse (`left` = heavy low-frequency motor, `right` = light
/// high-frequency motor), duration in milliseconds, and optional pulse speed in Hz (`0.0` = solid).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RumblePulse {
    /// Low-frequency (heavy) motor strength in `0.0..=1.0`.
    pub left: f32,
    /// High-frequency (sharp) motor strength in `0.0..=1.0`.
    pub right: f32,
    /// Duration in milliseconds (`0` stops vibration immediately).
    pub duration_ms: u32,
    /// Pulse modulation speed in Hertz (`0.0` = solid continuous rumble, up to `30.0` Hz).
    pub rate_hz: f32,
}

impl RumblePulse {
    /// Explicit zero-strength pulse that stops all vibration immediately.
    pub const STOP: Self = Self {
        left: 0.0,
        right: 0.0,
        duration_ms: 0,
        rate_hz: 0.0,
    };
    /// Crisp high-punch tap (paddle bounce or brick crack).
    pub const TAP: Self = Self {
        left: 0.55,
        right: 0.95,
        duration_ms: 110,
        rate_hz: 0.0,
    };
    /// Strong dual-motor thump on brick break.
    pub const BRICK: Self = Self {
        left: 0.90,
        right: 1.00,
        duration_ms: 180,
        rate_hz: 0.0,
    };
    /// Fast modulated shimmer (14 Hz) when warping through a room portal.
    pub const PORTAL: Self = Self {
        left: 0.85,
        right: 1.00,
        duration_ms: 320,
        rate_hz: 14.0,
    };
    /// Heavy metallic clank against a locked Boss Door.
    pub const LOCKED_DOOR: Self = Self {
        left: 0.95,
        right: 0.65,
        duration_ms: 220,
        rate_hz: 0.0,
    };
    /// Pulsing alarm celebration (8 Hz) when breaching the Boss Door.
    pub const DOOR_BREACH: Self = Self {
        left: 1.00,
        right: 1.00,
        duration_ms: 480,
        rate_hz: 8.0,
    };
    /// Long heavy slam when losing a life.
    pub const LIFE_LOST: Self = Self {
        left: 1.00,
        right: 0.90,
        duration_ms: 580,
        rate_hz: 0.0,
    };
    /// Slow 3 Hz heartbeat pulse for tension / low-health warnings.
    pub const HEARTBEAT: Self = Self {
        left: 1.00,
        right: 0.60,
        duration_ms: 620,
        rate_hz: 3.0,
    };
    /// Maximum-power test pulse (100% heavy + 100% light for 500ms).
    pub const MAX: Self = Self {
        left: 1.00,
        right: 1.00,
        duration_ms: 500,
        rate_hz: 0.0,
    };
    /// A soft low swell as a paced breath turns to breathing in: the heavy motor alone, faint.
    pub const BREATH_IN: Self = Self {
        left: 0.18,
        right: 0.0,
        duration_ms: 900,
        rate_hz: 0.0,
    };
    /// A fainter, shorter swell as the breath turns to breathing out.
    pub const BREATH_OUT: Self = Self {
        left: 0.10,
        right: 0.0,
        duration_ms: 600,
        rate_hz: 0.0,
    };
    /// Two gentle taps for a living-room moment (a timer done, the hour turning).
    pub const MILESTONE: Self = Self {
        left: 0.30,
        right: 0.22,
        duration_ms: 420,
        rate_hz: 4.0,
    };

    /// Creates a solid continuous clamped pulse (`0..=1` motors, `0..=MAX_RUMBLE_MS` ms).
    #[must_use]
    pub fn new(left: f32, right: f32, duration_ms: u32) -> Self {
        Self::with_rate(left, right, duration_ms, 0.0)
    }

    /// Creates a clamped pulse with optional pulse modulation rate (`0..=MAX_RATE_HZ` Hz).
    #[must_use]
    pub fn with_rate(left: f32, right: f32, duration_ms: u32, rate_hz: f32) -> Self {
        let clean = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let hz = if rate_hz.is_finite() {
            rate_hz.clamp(0.0, MAX_RATE_HZ)
        } else {
            0.0
        };
        Self {
            left: clean(left),
            right: clean(right),
            duration_ms: duration_ms.min(MAX_RUMBLE_MS),
            rate_hz: hz,
        }
    }

    /// True if this pulse turns both motors off.
    #[must_use]
    pub fn is_stop(self) -> bool {
        self.duration_ms == 0 || (self.left <= 0.0 && self.right <= 0.0)
    }

    /// Scales motor strengths by `percent` (`0..=100`), preserving pulse rate.
    #[must_use]
    pub fn scaled(self, percent: u8) -> Self {
        let k = f32::from(percent.min(100)) / 100.0;
        Self::with_rate(
            self.left * k,
            self.right * k,
            self.duration_ms,
            self.rate_hz,
        )
    }

    /// Coalesces two pulses from the same frame by keeping the strongest motor, duration, and rate.
    #[must_use]
    pub fn merge(self, other: Self) -> Self {
        if other.is_stop() {
            return self;
        }
        Self::with_rate(
            self.left.max(other.left),
            self.right.max(other.right),
            self.duration_ms.max(other.duration_ms),
            self.rate_hz.max(other.rate_hz),
        )
    }

    /// Parses a preset name (`"tap"`, `"brick"`, `"portal"`, `"door"`, `"heavy"`, `"heartbeat"`,
    /// `"max"`, `"stop"`, `"breath_in"`, `"breath_out"`, `"milestone"`) or
    /// `"left,right,ms[,rate_hz]"` spec (for `/game/rumble`).
    #[must_use]
    pub fn parse_spec(spec: &str) -> Option<Self> {
        let trimmed = spec.trim();
        match trimmed.to_ascii_lowercase().as_str() {
            "stop" | "off" | "0" => return Some(Self::STOP),
            "tap" | "bounce" => return Some(Self::TAP),
            "brick" | "hit" => return Some(Self::BRICK),
            "portal" | "warp" => return Some(Self::PORTAL),
            "door" | "breach" | "win" => return Some(Self::DOOR_BREACH),
            "heavy" | "fail" => return Some(Self::LIFE_LOST),
            "heartbeat" | "pulse" => return Some(Self::HEARTBEAT),
            "max" | "full" => return Some(Self::MAX),
            "breath_in" | "inhale" => return Some(Self::BREATH_IN),
            "breath_out" | "exhale" => return Some(Self::BREATH_OUT),
            "milestone" | "chime" => return Some(Self::MILESTONE),
            _ => {}
        }
        let mut parts = trimmed.split([',', ' ']).filter(|s| !s.is_empty());
        let l: f32 = parts.next()?.parse().ok()?;
        let r: f32 = parts.next().map_or(Ok(l), str::parse).ok()?;
        let ms: u32 = parts.next().map_or(Ok(180), str::parse).ok()?;
        let hz: f32 = parts.next().map_or(Ok(0.0), str::parse).ok()?;
        if !l.is_finite() || !r.is_finite() || !hz.is_finite() {
            return None;
        }
        Some(Self::with_rate(l, r, ms, hz))
    }
}

/// Who controls the controller lightbar when Game Mode is not overriding it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LampMode {
    /// Follows show cues (`/lightbar/*`) and yields gracefully to Ambient when between shows.
    #[default]
    FollowShow,
    /// Follows the room's Ambient lamp schedule even when a show cue would otherwise run.
    Ambient,
    /// Stays on the user's fixed/manual lamp shade and effect.
    Manual,
    /// Keeps the lightbar LED dark (`[0, 0, 0]`).
    Off,
}

impl LampMode {
    /// All modes in UI menu order.
    pub const ALL: [Self; 4] = [Self::FollowShow, Self::Ambient, Self::Manual, Self::Off];

    /// Short label shown on segmented pills.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FollowShow => "Follow show",
            Self::Ambient => "Ambient lamp",
            Self::Manual => "Manual lamp",
            Self::Off => "Lamp off",
        }
    }

    /// Canonical wire slug used across OSC, Phone Remote, Lab API, and `CommandBus`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::FollowShow => "follow_show",
            Self::Ambient => "ambient",
            Self::Manual => "manual",
            Self::Off => "off",
        }
    }

    /// Parses text slugs (or legacy display labels) sent over OSC / MIDI / lab parameters.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "show" | "follow" | "follow_show" | "follow show" | "cue" => Some(Self::FollowShow),
            "ambient" | "ambient lamp" | "room" => Some(Self::Ambient),
            "manual" | "manual lamp" => Some(Self::Manual),
            "off" | "lamp off" | "dark" | "0" => Some(Self::Off),
            _ => None,
        }
    }
}

/// Animated modulation applied to the resolved lamp shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LampEffect {
    /// Steady colour without brightness modulation.
    #[default]
    Solid,
    /// Smooth slow sine breathing wave (4 s period).
    Breathe,
    /// Warm organic candle flicker modulation.
    Candle,
    /// Energetic 2 Hz accent pulse.
    Pulse,
    /// Swells with the music lumap plays, smoothed so it never moves faster than
    /// [`AUDIO_GLOW_MAX_HZ`]: a glow that listens, never a strobe.
    AudioPulse,
    /// Paced breathing: brightens for 5.5 s while breathing in and dims for 5.5 s while
    /// breathing out ([`breath_at`]), and can nudge the controller at each turn.
    BreathSync,
}

impl LampEffect {
    /// All effects in UI menu order.
    pub const ALL: [Self; 6] = [
        Self::Solid,
        Self::Breathe,
        Self::Candle,
        Self::Pulse,
        Self::AudioPulse,
        Self::BreathSync,
    ];

    /// Short label shown on effect chips.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Breathe => "Breathe",
            Self::Candle => "Candle",
            Self::Pulse => "Pulse",
            Self::AudioPulse => "Music glow",
            Self::BreathSync => "Paced breath",
        }
    }

    /// Canonical wire slug used across OSC, Phone Remote, Lab API, and `CommandBus`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Breathe => "breathe",
            Self::Candle => "candle",
            Self::Pulse => "pulse",
            Self::AudioPulse => "audio_pulse",
            Self::BreathSync => "breath_sync",
        }
    }

    /// Parses effect name for OSC `/lightbar/effect`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "solid" | "steady" => Some(Self::Solid),
            "breathe" | "breath" => Some(Self::Breathe),
            "candle" | "flicker" => Some(Self::Candle),
            "pulse" => Some(Self::Pulse),
            "audio_pulse" | "audio" | "music" | "music glow" => Some(Self::AudioPulse),
            "breath_sync" | "paced" | "paced breath" | "coherent" => Some(Self::BreathSync),
            _ => None,
        }
    }
}

/// The fastest a [`LampEffect::AudioPulse`] glow follows the music, in hertz.
pub const AUDIO_GLOW_MAX_HZ: f64 = 3.0;

/// Seconds of one breath for [`LampEffect::BreathSync`]: 5.5 in, 5.5 out (coherent breathing,
/// about five and a half breaths a minute).
pub const BREATH_PERIOD_S: f64 = 11.0;

/// Where a paced breath is at `time_s`: how full (0 empty to 1 full, eased so it never jerks)
/// and whether it is the breath in (`true`, the first half) or out.
#[must_use]
pub fn breath_at(time_s: f64) -> (f32, bool) {
    let t = if time_s.is_finite() { time_s } else { 0.0 };
    let phase = t.rem_euclid(BREATH_PERIOD_S) / BREATH_PERIOD_S;
    let full = 0.5 - 0.5 * (phase * std::f64::consts::TAU).cos();
    (full as f32, phase < 0.5)
}

/// The music glow one frame on: `held` moved towards `heard` (both `0..=1`) by a smoothing
/// that lets nothing faster than [`AUDIO_GLOW_MAX_HZ`] through, `dt` seconds after the last
/// frame. Anything not a number holds still or reads as silence.
#[must_use]
pub fn follow_audio_glow(held: f32, heard: f32, dt: f64) -> f32 {
    let unit = |v: f32| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let dt = if dt.is_finite() {
        dt.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let k = 1.0 - (-std::f64::consts::TAU * AUDIO_GLOW_MAX_HZ * dt).exp();
    let held = unit(held);
    held + (unit(heard) - held) * k as f32
}

/// How the controller lamp behaves when the room enters Ambient Mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmbientLampMode {
    /// Do not change the lamp automatically in Ambient Mode.
    #[default]
    Off,
    /// Hold the Ambient card's chosen `ambient_rgb` shade while Ambient shows.
    Fixed,
    /// Shift colour smoothly across the 8 parts of the local day (`day_cycle_rgb`).
    DayCycle,
    /// Choreographed orb travels between projector surfaces and the controller's physical lightbar.
    LightBridge,
}

impl AmbientLampMode {
    /// All ambient lamp options in UI menu order.
    pub const ALL: [Self; 4] = [Self::Off, Self::Fixed, Self::DayCycle, Self::LightBridge];

    /// Human label shown in the Ambient card `ComboBox`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Fixed => "Fixed shade",
            Self::DayCycle => "Follow time of day",
            Self::LightBridge => "Light Bridge (projector <-> pad)",
        }
    }

    /// Canonical wire slug for `AmbientLampMode`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Fixed => "fixed",
            Self::DayCycle => "day_cycle",
            Self::LightBridge => "light_bridge",
        }
    }

    /// Parses ambient lamp mode from `/lab/act` text specifications.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" => Some(Self::Off),
            "fixed" | "fixed shade" | "shade" => Some(Self::Fixed),
            "day_cycle" | "day" | "clock" | "follow time of day" => Some(Self::DayCycle),
            "light_bridge" | "bridge" | "light bridge (projector <-> pad)" => {
                Some(Self::LightBridge)
            }
            _ => None,
        }
    }
}

/// Persisted `DualShock` 4 lightbar colour, Room Lamp mode/effect, and hardware blink timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightbarConfig {
    /// Lightbar RGB colour (`0..=255` each).
    pub rgb: [u8; 3],
    /// DS4 hardware flash ON byte (`0` = steady solid lightbar).
    pub flash_on: u8,
    /// DS4 hardware flash OFF byte (`0` = steady solid lightbar).
    pub flash_off: u8,
    /// Mirror Room Breaker game events (brick, portal, door, life lost) onto the lightbar.
    pub reactive: bool,
    /// Master brightness dimmer (`0..=100` percent) applied across Show, Ambient, and Game.
    pub brightness: u8,
    /// Priority source selecting who owns the controller LED.
    pub lamp_mode: LampMode,
    /// Animated brightness effect applied to the active lamp shade.
    pub effect: LampEffect,
    /// Behaviour while the room's Ambient Mode is active.
    pub ambient_lamp: AmbientLampMode,
    /// Fixed room-lamp shade used when `ambient_lamp` is [`AmbientLampMode::Fixed`].
    pub ambient_rgb: [u8; 3],
    /// With [`LampEffect::BreathSync`] and the ambient lamp shown: a faint swell of the
    /// controller's heavy motor as each breath turns ([`RumblePulse::BREATH_IN`] and
    /// [`RumblePulse::BREATH_OUT`]), for a breath kept with eyes closed.
    #[serde(skip_serializing_if = "is_off")]
    pub breath_rumble: bool,
    /// Flash the lamp once, briefly, when a Status tile on the wall turns to something that
    /// needs eyes (a door open, a leak). On unless switched off: a tile that reads `On` each
    /// time a light is switched on flashes it too.
    #[serde(skip_serializing_if = "is_on")]
    pub tile_alert: bool,
}

/// For serde: a switch that is off is left out of the file.
#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_off(v: &bool) -> bool {
    !*v
}

/// For serde: a switch that is on by default is left out of the file while it is on.
#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_on(v: &bool) -> bool {
    *v
}

impl Default for LightbarConfig {
    fn default() -> Self {
        Self {
            rgb: DEFAULT_LIGHTBAR_RGB,
            flash_on: 0,
            flash_off: 0,
            reactive: true,
            brightness: 100,
            lamp_mode: LampMode::FollowShow,
            effect: LampEffect::Solid,
            ambient_lamp: AmbientLampMode::Off,
            ambient_rgb: [255, 160, 72],
            breath_rumble: false,
            tile_alert: true,
        }
    }
}

impl LightbarConfig {
    /// Reads `/lightbar/...` (`r`, `g`, `b`, `rgb`, `brightness`, `mode`, `effect`,
    /// `breath_rumble`, `tile_alert`).
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["r"] => Some(ParamValue::Number(f64::from(self.rgb[0]) / 255.0)),
            ["g"] => Some(ParamValue::Number(f64::from(self.rgb[1]) / 255.0)),
            ["b"] => Some(ParamValue::Number(f64::from(self.rgb[2]) / 255.0)),
            ["rgb"] => Some(ParamValue::Text(format!(
                "#{:02x}{:02x}{:02x}",
                self.rgb[0], self.rgb[1], self.rgb[2]
            ))),
            ["brightness"] => Some(ParamValue::Number(f64::from(self.brightness) / 100.0)),
            ["mode"] => Some(ParamValue::Text(self.lamp_mode.slug().to_string())),
            ["effect"] => Some(ParamValue::Text(self.effect.slug().to_string())),
            ["breath_rumble"] => Some(ParamValue::Bool(self.breath_rumble)),
            ["tile_alert"] => Some(ParamValue::Bool(self.tile_alert)),
            _ => None,
        }
    }

    /// Writes `/lightbar/...`. `None`: unknown address. `Some(false)`: wrong value type.
    /// `rgb` takes the whole colour in one patch (`#RRGGBB`, `r,g,b` or a preset name), so a
    /// colour picker never shows a frame with one channel from the old colour.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        let unit = || {
            value
                .as_f64()
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 1.0))
        };
        match rest {
            ["r"] => Some(
                unit()
                    .map(|v| self.rgb[0] = (v * 255.0).round() as u8)
                    .is_some(),
            ),
            ["g"] => Some(
                unit()
                    .map(|v| self.rgb[1] = (v * 255.0).round() as u8)
                    .is_some(),
            ),
            ["b"] => Some(
                unit()
                    .map(|v| self.rgb[2] = (v * 255.0).round() as u8)
                    .is_some(),
            ),
            ["rgb"] => match value {
                ParamValue::Text(t) => Some(
                    Self::parse_spec(t)
                        .map(|(rgb, _, _)| self.rgb = rgb)
                        .is_some(),
                ),
                _ => Some(false),
            },
            ["brightness"] => Some(
                unit()
                    .map(|v| self.brightness = (v * 100.0).round() as u8)
                    .is_some(),
            ),
            ["mode"] => match value {
                ParamValue::Text(t) => {
                    Some(LampMode::parse(t).map(|m| self.lamp_mode = m).is_some())
                }
                _ => Some(false),
            },
            ["effect"] => match value {
                ParamValue::Text(t) => {
                    Some(LampEffect::parse(t).map(|e| self.effect = e).is_some())
                }
                _ => Some(false),
            },
            ["breath_rumble"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| self.breath_rumble = v >= 0.5)
                    .is_some(),
            ),
            ["tile_alert"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| self.tile_alert = v >= 0.5)
                    .is_some(),
            ),
            _ => None,
        }
    }

    /// Parses a named preset (`"off"`, `"candle"`, `"warm"`, `"daylight"`, `"signal"`, `"cyan"`,
    /// `"violet"`, `"gold"`, `"green"`, `"red"`, `"blue"`, `"white"`), hex colour (`"#RRGGBB"`),
    /// `"r,g,b"`, or `"r,g,b,on,off"` into `(rgb, flash_on, flash_off)` for `/game/lightbar`.
    #[must_use]
    pub fn parse_spec(spec: &str) -> Option<([u8; 3], u8, u8)> {
        let trimmed = spec.trim();
        let named = match trimmed.to_ascii_lowercase().as_str() {
            "off" | "black" => Some([0, 0, 0]),
            "candle" => Some([255, 132, 40]),
            "warm" => Some([255, 188, 110]),
            "daylight" => Some([232, 240, 255]),
            "signal" | "orange" => Some(DEFAULT_LIGHTBAR_RGB),
            "cyan" | "portal" => Some([56, 189, 248]),
            "violet" | "purple" => Some([168, 85, 247]),
            "gold" | "yellow" => Some([250, 204, 21]),
            "green" | "live" => Some([34, 197, 94]),
            "red" | "danger" => Some([239, 68, 68]),
            "blue" => Some([37, 99, 235]),
            "white" => Some([235, 235, 245]),
            _ => None,
        };
        if let Some(rgb) = named {
            return Some((rgb, 0, 0));
        }

        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(([r, g, b], 0, 0));
        }

        let parts: Vec<&str> = trimmed
            .split([',', ' '])
            .filter(|s| !s.is_empty())
            .collect();
        if !(parts.len() == 3 || parts.len() == 5) {
            return None;
        }
        let r: u8 = parts[0].parse().ok()?;
        let g: u8 = parts[1].parse().ok()?;
        let b: u8 = parts[2].parse().ok()?;
        let (on, off) = if parts.len() == 5 {
            (parts[3].parse().ok()?, parts[4].parse().ok()?)
        } else {
            (0, 0)
        };
        Some(([r, g, b], on, off))
    }
}

pub mod breath;
mod choice;
mod clip;
mod lamp;
mod roles;
pub use choice::{
    chip_hidden, gate_light_bridge, priority_text, GlowKind, LampChoice, LampTile, LAMP_PRIORITY,
};
pub use clip::{Ease, HapticClip, HapticKey, CLIP_PRESETS, PULSE_DUTY};
pub use lamp::{
    apply_power_dim, day_cycle_rgb, effect_gain, effect_gain_moving, resolve_lamp,
    resolve_lamp_heard, resolve_lamp_moving, solar_lamp_hour, ControllerLocation, LampEval,
    LampMotion, PowerDimConfig, CURVE_SUNRISE, CURVE_SUNSET,
};
pub use roles::{
    assign_roles, assign_roles_held, bind_role, ControllerRole, RoleBinding, RoleLookup, Seats,
};

#[cfg(test)]
mod tests;
