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
    /// `"max"`, `"stop"`) or `"left,right,ms[,rate_hz]"` spec (for `/game/rumble`).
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
}

impl LampEffect {
    /// All effects in UI menu order.
    pub const ALL: [Self; 4] = [Self::Solid, Self::Breathe, Self::Candle, Self::Pulse];

    /// Short label shown on effect chips.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Breathe => "Breathe",
            Self::Candle => "Candle",
            Self::Pulse => "Pulse",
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
            _ => None,
        }
    }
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
        }
    }
}

impl LightbarConfig {
    /// Reads `/lightbar/...` (`r`, `g`, `b`, `brightness`, `mode`, `effect`).
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["r"] => Some(ParamValue::Number(f64::from(self.rgb[0]) / 255.0)),
            ["g"] => Some(ParamValue::Number(f64::from(self.rgb[1]) / 255.0)),
            ["b"] => Some(ParamValue::Number(f64::from(self.rgb[2]) / 255.0)),
            ["brightness"] => Some(ParamValue::Number(f64::from(self.brightness) / 100.0)),
            ["mode"] => Some(ParamValue::Text(self.lamp_mode.slug().to_string())),
            ["effect"] => Some(ParamValue::Text(self.effect.slug().to_string())),
            _ => None,
        }
    }

    /// Writes `/lightbar/...`. `None`: unknown address. `Some(false)`: wrong value type.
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

/// Result of locating the controller in the room using its lightbar beacon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControllerLocation {
    /// Normalised `(x, y)` inside the webcam frame (`0.0..=1.0`).
    pub camera_pos: [f64; 2],
    /// Projector id if the controller sits inside a scanned projector's beam.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projector: Option<String>,
    /// Normalised `(x, y)` on that projector (`0.0..=1.0`), when visible in its scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projector_pos: Option<[f64; 2]>,
    /// Normalised `(x, y)` across the multi-projector stage canvas (`0.0..=1.0`).
    pub stage_pos: [f64; 2],
    /// Mapped surface id containing the controller, if any (e.g., `"table"` or `"mid_wall"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_id: Option<String>,
    /// Detection confidence in `0.0..=1.0`.
    pub confidence: f64,
}

/// Output of evaluating the deterministic Room Lamp priority stack for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LampEval {
    /// Final dimmed & effect-modulated RGB colour (`0..=255`).
    pub rgb: [u8; 3],
    /// DS4 hardware flash ON byte.
    pub flash_on: u8,
    /// DS4 hardware flash OFF byte.
    pub flash_off: u8,
    /// Human-readable active owner (`"Blackout"`, `"Game"`, `"Off"`, `"Manual"`, `"Ambient"`, `"Show Cue"`).
    pub owner: &'static str,
}

/// Smoothly maps a local clock hour (`0.0..24.0`) across the 8 room day parts (dawn through night).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn day_cycle_rgb(hour: f64) -> [u8; 3] {
    const STOPS: &[(f64, [u8; 3])] = &[
        (0.0, [48, 56, 140]),    // Midnight / Night
        (5.5, [255, 160, 110]),  // Dawn
        (8.5, [255, 232, 200]),  // Morning
        (12.0, [230, 240, 255]), // Midday
        (15.0, [255, 226, 185]), // Afternoon
        (17.5, [255, 148, 48]),  // Golden hour
        (19.5, [232, 92, 72]),   // Dusk
        (22.0, [255, 118, 36]),  // Evening ember
        (24.0, [48, 56, 140]),   // Wrap cleanly back to Night
    ];
    let h = if hour.is_finite() {
        hour.rem_euclid(24.0)
    } else {
        12.0
    };
    for win in STOPS.windows(2) {
        let (h0, c0) = win[0];
        let (h1, c1) = win[1];
        if h >= h0 && h <= h1 {
            let t = ((h - h0) / (h1 - h0).max(0.001)).clamp(0.0, 1.0);
            return lerp_rgb(c0, c1, t as f32);
        }
    }
    [48, 56, 140]
}

/// Evaluates the controller lamp priority stack (`Blackout > Game > Off > Manual > Ambient > Show Cue`).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn resolve_lamp(
    blackout: bool,
    game_reactive: Option<[u8; 3]>,
    ambient_mix: f32,
    hour: f64,
    time_s: f64,
    cfg: &LightbarConfig,
) -> LampEval {
    if blackout {
        return LampEval {
            rgb: [0, 0, 0],
            flash_on: 0,
            flash_off: 0,
            owner: "Blackout",
        };
    }
    let scale = f32::from(cfg.brightness.min(100)) / 100.0;
    if let Some(rgb) = game_reactive {
        return LampEval {
            rgb: scale_rgb(rgb, scale),
            flash_on: 0,
            flash_off: 0,
            owner: "Game",
        };
    }
    if cfg.lamp_mode == LampMode::Off {
        return LampEval {
            rgb: [0, 0, 0],
            flash_on: 0,
            flash_off: 0,
            owner: "Off",
        };
    }

    let ambient_shade = match cfg.ambient_lamp {
        AmbientLampMode::Off => cfg.rgb,
        AmbientLampMode::Fixed => cfg.ambient_rgb,
        AmbientLampMode::DayCycle => day_cycle_rgb(hour),
        AmbientLampMode::LightBridge => {
            crate::light_bridge::eval_light_bridge(time_s, [0.5, 0.5], &[]).lamp_rgb
        }
    };
    let (base_rgb, owner) = match cfg.lamp_mode {
        LampMode::Manual => (cfg.rgb, "Manual"),
        LampMode::Ambient => (ambient_shade, "Ambient"),
        LampMode::FollowShow => {
            let mix = ambient_mix.clamp(0.0, 1.0);
            if mix > 0.01 && cfg.ambient_lamp != AmbientLampMode::Off {
                (
                    lerp_rgb(cfg.rgb, ambient_shade, mix),
                    if mix >= 0.5 { "Ambient" } else { "Show Cue" },
                )
            } else {
                (cfg.rgb, "Show Cue")
            }
        }
        LampMode::Off => ([0, 0, 0], "Off"),
    };

    let t = if time_s.is_finite() {
        time_s.max(0.0)
    } else {
        0.0
    };
    let bridge_owns_motion = cfg.ambient_lamp == AmbientLampMode::LightBridge
        && (cfg.lamp_mode == LampMode::Ambient
            || (cfg.lamp_mode == LampMode::FollowShow && ambient_mix > 0.01));
    let eff = if bridge_owns_motion {
        1.0
    } else {
        match cfg.effect {
            LampEffect::Solid => 1.0,
            LampEffect::Breathe => {
                0.22 + 0.78 * (0.5 + 0.5 * (t * std::f64::consts::TAU / 4.0).sin()) as f32
            }
            LampEffect::Candle => {
                let w = (t * 7.3).sin() * 0.14 + (t * 17.1).sin() * 0.08 + (t * 2.9).cos() * 0.07;
                (0.76 + w as f32).clamp(0.42, 1.0)
            }
            LampEffect::Pulse => {
                0.15 + 0.85 * (0.5 + 0.5 * (t * std::f64::consts::TAU * 2.0).sin()) as f32
            }
        }
    };

    LampEval {
        rgb: scale_rgb(base_rgb, scale * eff),
        flash_on: cfg.flash_on,
        flash_off: cfg.flash_off,
        owner,
    }
}

/// Optional power-saving dim override applied to the resolved controller lamp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerDimConfig {
    /// Brightness scale factor (`0.0..=1.0`) applied to the lightbar colour.
    pub factor: f32,
    /// When `true`, suppresses hardware blink/flash duty cycle to draw less power.
    pub steady: bool,
}

/// Applies power-saving lightbar dimming without altering `Blackout` or `Off` states.
#[must_use]
pub fn apply_power_dim(mut eval: LampEval, dim: Option<PowerDimConfig>) -> LampEval {
    let Some(cfg) = dim else {
        return eval;
    };
    if eval.owner == "Blackout" || eval.owner == "Off" || eval.rgb == [0, 0, 0] {
        return eval;
    }
    eval.rgb = scale_rgb(eval.rgb, cfg.factor);
    if cfg.steady {
        eval.flash_on = 0;
        eval.flash_off = 0;
    }
    eval
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| {
        (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn scale_rgb(rgb: [u8; 3], factor: f32) -> [u8; 3] {
    let k = factor.clamp(0.0, 1.0);
    rgb.map(|c| (f32::from(c) * k).round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn rumble_pulse_clamps_scales_merges_and_parses_rates() {
        let clamped = RumblePulse::with_rate(2.0, -0.5, 9999, 99.0);
        assert_eq!(clamped.left, 1.0);
        assert_eq!(clamped.right, 0.0);
        assert_eq!(clamped.duration_ms, MAX_RUMBLE_MS);
        assert_eq!(clamped.rate_hz, MAX_RATE_HZ);

        let scaled = RumblePulse::BRICK.scaled(50);
        assert!((scaled.left - 0.45).abs() < 1e-4);

        let merged = RumblePulse::TAP.merge(RumblePulse::PORTAL);
        assert_eq!(merged.right, RumblePulse::PORTAL.right);
        assert_eq!(merged.duration_ms, RumblePulse::PORTAL.duration_ms);
        assert_eq!(merged.rate_hz, RumblePulse::PORTAL.rate_hz);

        assert_eq!(RumblePulse::parse_spec("portal"), Some(RumblePulse::PORTAL));
        assert_eq!(RumblePulse::parse_spec("max"), Some(RumblePulse::MAX));
        assert_eq!(
            RumblePulse::parse_spec("heartbeat"),
            Some(RumblePulse::HEARTBEAT)
        );
        assert_eq!(RumblePulse::parse_spec("stop"), Some(RumblePulse::STOP));
        assert_eq!(
            RumblePulse::parse_spec("0.5, 0.8, 320, 12.5"),
            Some(RumblePulse::with_rate(0.5, 0.8, 320, 12.5))
        );
        assert_eq!(RumblePulse::parse_spec("invalid"), None);
    }

    #[test]
    fn lightbar_spec_parses_presets_hex_rgb_and_flash() {
        assert_eq!(
            LightbarConfig::parse_spec("cyan"),
            Some(([56, 189, 248], 0, 0))
        );
        assert_eq!(
            LightbarConfig::parse_spec("warm"),
            Some(([255, 188, 110], 0, 0))
        );
        assert_eq!(
            LightbarConfig::parse_spec("#E86F2C"),
            Some(([232, 111, 44], 0, 0))
        );
        assert_eq!(
            LightbarConfig::parse_spec("10, 200, 90, 24, 12"),
            Some(([10, 200, 90], 24, 12))
        );
        assert_eq!(LightbarConfig::parse_spec("off"), Some(([0, 0, 0], 0, 0)));
        assert_eq!(LightbarConfig::parse_spec("nope"), None);
    }

    #[test]
    fn resolve_lamp_respects_priority_day_cycle_and_effects() {
        let mut cfg = LightbarConfig {
            rgb: [200, 100, 50],
            brightness: 50,
            ambient_lamp: AmbientLampMode::DayCycle,
            ..LightbarConfig::default()
        };

        // Blackout beats Game and Manual.
        let black = resolve_lamp(true, Some([255, 0, 0]), 1.0, 12.0, 0.0, &cfg);
        assert_eq!(black.rgb, [0, 0, 0]);
        assert_eq!(black.owner, "Blackout");

        // Game beats FollowShow and scales by brightness.
        let game = resolve_lamp(false, Some([100, 200, 0]), 1.0, 12.0, 0.0, &cfg);
        assert_eq!(game.owner, "Game");
        assert_eq!(game.rgb, [50, 100, 0]);

        // Ambient mix blends Show Cue into DayCycle midday shade cleanly.
        let midday = day_cycle_rgb(12.0);
        let amb = resolve_lamp(false, None, 1.0, 12.0, 0.0, &cfg);
        assert_eq!(amb.owner, "Ambient");
        assert_eq!(amb.rgb, scale_rgb(midday, 0.5));

        // Breathe wave modulates brightness across its 4s cycle.
        cfg.lamp_mode = LampMode::Manual;
        cfg.effect = LampEffect::Breathe;
        cfg.brightness = 100;
        let peak = resolve_lamp(false, None, 0.0, 12.0, 1.0, &cfg).rgb[0];
        let trough = resolve_lamp(false, None, 0.0, 12.0, 3.0, &cfg).rgb[0];
        assert!(peak > trough);
    }

    #[test]
    fn lightbar_params_round_trip() {
        let mut cfg = LightbarConfig::default();
        assert_eq!(cfg.apply(&["r"], &ParamValue::Number(1.0)), Some(true));
        assert_eq!(cfg.apply(&["g"], &ParamValue::Number(0.0)), Some(true));
        assert_eq!(cfg.apply(&["b"], &ParamValue::Number(0.5)), Some(true));
        assert_eq!(
            cfg.apply(&["brightness"], &ParamValue::Number(0.5)),
            Some(true)
        );
        assert_eq!(
            cfg.apply(&["mode"], &ParamValue::Text("ambient".into())),
            Some(true)
        );
        assert_eq!(
            cfg.apply(&["effect"], &ParamValue::Text("candle".into())),
            Some(true)
        );
        assert_eq!(cfg.rgb, [255, 0, 128]);
        assert_eq!(cfg.brightness, 50);
        assert_eq!(cfg.lamp_mode, LampMode::Ambient);
        assert_eq!(cfg.effect, LampEffect::Candle);
        assert_eq!(cfg.param(&["brightness"]), Some(ParamValue::Number(0.5)));
        assert_eq!(
            cfg.param(&["mode"]),
            Some(ParamValue::Text("ambient".into()))
        );
        assert_eq!(
            cfg.param(&["effect"]),
            Some(ParamValue::Text("candle".into()))
        );
        for m in LampMode::ALL {
            assert_eq!(LampMode::parse(m.slug()), Some(m));
            assert_eq!(LampMode::parse(m.label()), Some(m));
        }
        for fx in LampEffect::ALL {
            assert_eq!(LampEffect::parse(fx.slug()), Some(fx));
            assert_eq!(LampEffect::parse(fx.label()), Some(fx));
        }
        for am in AmbientLampMode::ALL {
            assert_eq!(AmbientLampMode::parse(am.slug()), Some(am));
            assert_eq!(AmbientLampMode::parse(am.label()), Some(am));
        }

        assert_eq!(
            AmbientLampMode::parse("light_bridge"),
            Some(AmbientLampMode::LightBridge)
        );
        assert_eq!(
            AmbientLampMode::parse("day"),
            Some(AmbientLampMode::DayCycle)
        );
        cfg.ambient_lamp = AmbientLampMode::LightBridge;
        cfg.brightness = 100;
        let bridge_eval = resolve_lamp(false, None, 1.0, 12.0, 6.0, &cfg);
        let expected_bridge = crate::light_bridge::eval_light_bridge(6.0, [0.5, 0.5], &[]).lamp_rgb;
        assert_eq!(bridge_eval.rgb, expected_bridge);
        assert_eq!(bridge_eval.owner, "Ambient");

        let dimmed = apply_power_dim(
            LampEval {
                rgb: [200, 100, 40],
                flash_on: 12,
                flash_off: 12,
                owner: "Manual",
            },
            Some(PowerDimConfig {
                factor: 0.25,
                steady: true,
            }),
        );
        assert_eq!(dimmed.rgb, [50, 25, 10]);
        assert_eq!((dimmed.flash_on, dimmed.flash_off), (0, 0));

        let black = apply_power_dim(
            LampEval {
                rgb: [0, 0, 0],
                flash_on: 0,
                flash_off: 0,
                owner: "Blackout",
            },
            Some(PowerDimConfig {
                factor: 0.5,
                steady: true,
            }),
        );
        assert_eq!(black.rgb, [0, 0, 0]);
    }
}
