//! Controller spatial location and ambient lamp color/power-dim solver.

use super::{AmbientLampMode, LampEffect, LampMode, LightbarConfig};
use serde::{Deserialize, Serialize};

/// Where a controller stands in the room: found by the camera from its light, or put there by
/// a person.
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
    /// A person put it there (pointed, clicked or dragged); no camera saw it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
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

/// The hour on [`day_cycle_rgb`]'s curve where its sunrise sits (between dawn and morning).
pub const CURVE_SUNRISE: f64 = 6.0;
/// The hour on [`day_cycle_rgb`]'s curve where its sunset sits (between golden hour and dusk).
pub const CURVE_SUNSET: f64 = 18.5;

/// The clock hour to feed [`day_cycle_rgb`] so its curve follows today's sun: the real sunrise
/// lands on [`CURVE_SUNRISE`] and the real sunset on [`CURVE_SUNSET`], with the day and the
/// night between stretched evenly. `None` (fixed hours), a non-finite hour or a polar day or
/// night (under half an hour of day or of night) returns the clock hour unchanged.
#[must_use]
pub fn solar_lamp_hour(hour: f64, sun: Option<crate::sun::SunTimes>) -> f64 {
    let Some(sun) = sun else {
        return hour;
    };
    if !hour.is_finite() || !sun.sunrise.is_finite() || !sun.sunset.is_finite() {
        return hour;
    }
    let rise = sun.sunrise.rem_euclid(24.0);
    let day = (sun.sunset - sun.sunrise).rem_euclid(24.0);
    if !(0.5..=23.5).contains(&day) {
        return hour;
    }
    let since_rise = (hour - rise).rem_euclid(24.0);
    let curve_day = CURVE_SUNSET - CURVE_SUNRISE;
    let mapped = if since_rise <= day {
        CURVE_SUNRISE + since_rise / day * curve_day
    } else {
        CURVE_SUNSET + (since_rise - day) / (24.0 - day) * (24.0 - curve_day)
    };
    mapped.rem_euclid(24.0)
}

/// Evaluates the controller lamp priority stack (`Blackout > Game > Off > Manual > Ambient > Show Cue`)
/// with no music playing: [`resolve_lamp_heard`] with a silent glow.
#[must_use]
pub fn resolve_lamp(
    blackout: bool,
    game_reactive: Option<[u8; 3]>,
    ambient_mix: f32,
    hour: f64,
    time_s: f64,
    cfg: &LightbarConfig,
) -> LampEval {
    resolve_lamp_heard(blackout, game_reactive, ambient_mix, hour, time_s, 0.0, cfg)
}

/// How bright an effect leaves the lamp at `t` seconds (`0..=1`). `glow` is the music glow
/// (`0..=1`, already smoothed by [`super::follow_audio_glow`]) that
/// [`LampEffect::AudioPulse`] follows.
#[must_use]
pub fn effect_gain(effect: LampEffect, t: f64, glow: f32) -> f32 {
    effect_gain_moving(effect, t, LampMotion { glow, pace: None })
}

/// What moves the lamp besides the clock: the music glow and the wall's breathing rhythm.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LampMotion {
    /// The smoothed music glow (`0..=1`) that [`LampEffect::AudioPulse`] follows.
    pub glow: f32,
    /// The rhythm of the Breath pacer on the wall, which [`LampEffect::BreathSync`] follows
    /// in place of its own 5.5 s breath ([`super::breath::lamp_breath`]).
    pub pace: Option<super::breath::BreathPace>,
}

/// [`effect_gain`] with everything that moves the lamp.
#[must_use]
pub fn effect_gain_moving(effect: LampEffect, t: f64, motion: LampMotion) -> f32 {
    let glow = motion.glow;
    match effect {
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
        // Never dark: a quiet room keeps a low ember, the music lifts it.
        LampEffect::AudioPulse => {
            let g = if glow.is_finite() {
                glow.clamp(0.0, 1.0)
            } else {
                0.0
            };
            0.25 + 0.75 * g
        }
        LampEffect::BreathSync => 0.18 + 0.82 * super::breath::lamp_breath(motion.pace, t).0,
    }
}

/// [`resolve_lamp`] with `glow`, the smoothed music glow (`0..=1`) that
/// [`LampEffect::AudioPulse`] follows.
#[must_use]
pub fn resolve_lamp_heard(
    blackout: bool,
    game_reactive: Option<[u8; 3]>,
    ambient_mix: f32,
    hour: f64,
    time_s: f64,
    glow: f32,
    cfg: &LightbarConfig,
) -> LampEval {
    let motion = LampMotion { glow, pace: None };
    resolve_lamp_moving(
        blackout,
        game_reactive,
        ambient_mix,
        hour,
        time_s,
        motion,
        cfg,
    )
}

/// [`resolve_lamp_heard`] with everything that moves the lamp: the music glow and the rhythm
/// of the Breath pacer on the wall ([`LampMotion`]).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn resolve_lamp_moving(
    blackout: bool,
    game_reactive: Option<[u8; 3]>,
    ambient_mix: f32,
    hour: f64,
    time_s: f64,
    motion: LampMotion,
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
        effect_gain_moving(cfg.effect, t, motion)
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
pub(super) fn scale_rgb(rgb: [u8; 3], factor: f32) -> [u8; 3] {
    let k = factor.clamp(0.0, 1.0);
    rgb.map(|c| (f32::from(c) * k).round().clamp(0.0, 255.0) as u8)
}
