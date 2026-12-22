//! Spatial audio topology, per-surface speaker panning matrix, pointer audio feedback
//! parameters, and OSC audio bus resolution helpers for games.

use super::{StageKit, StageSurface};
use crate::project::Project;
use crate::room_sound::{
    distance_hearing, place_on_wall, shares, Layout, Place, Speaker, STEREO_ANGLE_DEG, WALL_WIDTH,
};
use crate::spatial_grab::{GyroAudioConfig, GyroAudioStyle};
use serde::{Deserialize, Serialize};

/// Recognised room speaker topology modes exposed honestly in `stage.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerChannelMode {
    /// Single mono speaker (`1` channel): left/right panning collapses to center.
    Mono,
    /// Two-speaker stereo (`2` channels: `L`, `R`).
    #[default]
    Stereo,
    /// Four-corner quadraphonic (`4` channels: `FL`, `FR`, `RR`, `RL`).
    Quad,
    /// 5.1 surround (`5` directional speakers + LFE).
    Surround51,
    /// 7.1 surround (`7` directional speakers + LFE).
    Surround71,
    /// Arbitrary custom calibrated speaker ring.
    Custom,
}

impl SpeakerChannelMode {
    /// Infers the channel mode from a `room_sound::Layout`.
    #[must_use]
    pub fn from_layout(layout: &Layout) -> Self {
        match layout.channels() {
            0 | 1 => Self::Mono,
            2 => Self::Stereo,
            4 => Self::Quad,
            5 => Self::Surround51,
            7 => Self::Surround71,
            _ => Self::Custom,
        }
    }

    /// Canonical wire string written in `stage.json`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Quad => "quad",
            Self::Surround51 => "surround_5_1",
            Self::Surround71 => "surround_7_1",
            Self::Custom => "custom",
        }
    }
}

/// One speaker entry in `stage.json` (`speakers: [{ id, round_deg }]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageSpeaker {
    /// Short speaker label (`"M"`, `"L"`, `"R"`, `"C"`, `"LS"`, `"RS"`, ...).
    pub id: String,
    /// Horizontal angle in degrees (`0` front, `+90` right, `-90` left, `±180` behind).
    pub round_deg: f32,
}

/// Controller gyroscope pointer ray audio feedback parameters exposed in `stage.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointerAudioParams {
    /// True when gyro pointer audio synthesis is enabled in the room config.
    pub enabled: bool,
    /// Synthesis style slug (`"off"`, `"air_shimmer"`, `"laser_hum"`, ...).
    pub style: String,
    /// Base pointer audio gain (`0.0..=1.0`).
    pub gain: f32,
    /// Minimum pitch/filter frequency in Hz at rest.
    pub min_hz: f32,
    /// Maximum pitch/filter frequency in Hz at peak angular velocity.
    pub max_hz: f32,
    /// Horizontal pan span in degrees across the stage width.
    pub pan_span_deg: f32,
}

impl Default for PointerAudioParams {
    fn default() -> Self {
        Self {
            enabled: false,
            style: "off".to_string(),
            gain: 0.55,
            min_hz: 220.0,
            max_hz: 1_200.0,
            pan_span_deg: (WALL_WIDTH * STEREO_ANGLE_DEG) as f32,
        }
    }
}

impl PointerAudioParams {
    /// Extracts pointer audio feedback parameters from the project's `GyroAudioConfig`.
    #[must_use]
    pub fn from_config(cfg: &GyroAudioConfig) -> Self {
        let style = match cfg.style {
            GyroAudioStyle::Off => "off",
            GyroAudioStyle::AirShimmer => "air_shimmer",
            GyroAudioStyle::LaserHum => "laser_hum",
            GyroAudioStyle::GlassHarp => "glass_harp",
            GyroAudioStyle::WaterRipple => "water_ripple",
            GyroAudioStyle::SoftSynth => "soft_synth",
            GyroAudioStyle::CustomLoop => "custom_loop",
        };
        let (min_hz, max_hz) = match cfg.style {
            GyroAudioStyle::LaserHum => (140.0, 960.0),
            GyroAudioStyle::GlassHarp => (330.0, 1_760.0),
            GyroAudioStyle::WaterRipple => (260.0, 1_040.0),
            GyroAudioStyle::SoftSynth => (180.0, 880.0),
            _ => (220.0, 1_200.0),
        };
        Self {
            enabled: cfg.style != GyroAudioStyle::Off,
            style: style.to_string(),
            gain: if cfg.volume.is_finite() {
                cfg.volume.clamp(0.0, 1.0)
            } else {
                0.55
            },
            min_hz,
            max_hz,
            pan_span_deg: (WALL_WIDTH * STEREO_ANGLE_DEG) as f32,
        }
    }
}

/// Precomputed spatial audio mapping and speaker weight vector for one surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfacePanEntry {
    /// Surface identifier.
    pub surface_id: String,
    /// Calibrated angle around the listener in degrees (`0` front, `-` left, `+` right).
    pub sound_angle_deg: f32,
    /// Normalised depth away from the near wall (`0.0..=1.0`).
    pub sound_depth: f32,
    /// Normalised stereo pan (`-1.0` hard left .. `+1.0` hard right).
    pub sound_pan: f32,
    /// Equal-power speaker gains matching `speakers` order.
    #[serde(default)]
    pub weights: Vec<f32>,
    /// Canonical 5.1 weight vector `[fl, fr, rl, rr, center, lfe]` for Unity/FMOD/Wwise/Godot.
    #[serde(default)]
    pub mix_5_1: [f32; 6],
}

/// Full spatial audio section exported in `stage.json` v2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StageSpatialAudio {
    /// Speaker channel mode (`"mono"`, `"stereo"`, `"quad"`, `"surround_5_1"`, `"surround_7_1"`, `"custom"`).
    pub channel_mode: String,
    /// Number of active speaker channels.
    pub speaker_channels: usize,
    /// Calibrated speakers (`[{ id, round_deg }]`).
    pub speakers: Vec<StageSpeaker>,
    /// Honest warning when running on Mono or an uncalibrated setup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration_warning: Option<String>,
    /// Controller gyro pointer ray audio feedback parameters.
    pub pointer_audio: PointerAudioParams,
    /// Per-surface precomputed spatial panning matrix.
    pub surface_matrix: Vec<SurfacePanEntry>,
}

impl Default for StageSpatialAudio {
    fn default() -> Self {
        build_stage_spatial_audio(&[], &Layout::stereo(), PointerAudioParams::default())
    }
}

/// Resolved mix result for `/lumap/stage/audio/sfx_at`.
#[derive(Debug, Clone, PartialEq)]
pub struct SpatialSfxMix {
    /// Cue or clip name.
    pub cue: String,
    /// Resolved surface id (`""` for raw stage coordinates).
    pub surface_id: String,
    /// Normalised stage coordinates `[x, y]`.
    pub stage_xy: [f32; 2],
    /// Directional room [`Place`].
    pub place: Place,
    /// Normalised stereo pan (`-1.0..=1.0`).
    pub pan: f32,
    /// Effective gain after distance attenuation (`0.0..=1.0`).
    pub gain: f32,
    /// Requested playback pitch multiplier.
    pub pitch: f32,
    /// Distance low-pass cutoff in Hz.
    pub lowpass_hz: f32,
    /// Per-speaker weights matching `layout`.
    pub weights: Vec<f32>,
    /// Canonical `[fl, fr, rl, rr, center, lfe]` weight vector.
    pub mix_5_1: [f32; 6],
}

/// Resolved mix result for `/lumap/stage/audio/emitter_pos`.
#[derive(Debug, Clone, PartialEq)]
pub struct SpatialEmitterMix {
    /// Emitter identifier.
    pub id: String,
    /// Directional room [`Place`].
    pub place: Place,
    /// Normalised stereo pan (`-1.0..=1.0`).
    pub pan: f32,
    /// Effective gain (`0.0..=1.0`).
    pub gain: f32,
    /// Distance low-pass cutoff in Hz.
    pub lowpass_hz: f32,
    /// Per-speaker weights matching `layout`.
    pub weights: Vec<f32>,
    /// Canonical `[fl, fr, rl, rr, center, lfe]` weight vector.
    pub mix_5_1: [f32; 6],
}

/// Reconstructs a `room_sound::Layout` from a `StageSpatialAudio` section.
#[must_use]
pub fn layout_from_stage_audio(audio: &StageSpatialAudio) -> Layout {
    if audio.speakers.is_empty() {
        return Layout::stereo();
    }
    Layout::custom(
        audio
            .speakers
            .iter()
            .map(|s| Speaker::new(s.id.clone(), f64::from(s.round_deg)))
            .collect(),
    )
}

/// Maps equal-power speaker `weights` for `layout` onto `[fl, fr, rl, rr, center, lfe]`.
#[must_use]
pub fn shares_to_5_1(layout: &Layout, weights: &[f64], depth: f64) -> [f32; 6] {
    let mut out = [0.0_f32; 6];
    for (spk, &w) in layout.speakers.iter().zip(weights) {
        let wf = (w as f32).clamp(0.0, 1.0);
        let id = spk.id.to_ascii_uppercase();
        if matches!(id.as_str(), "L" | "FL") {
            out[0] = (out[0] + wf).min(1.0);
        } else if matches!(id.as_str(), "R" | "FR") {
            out[1] = (out[1] + wf).min(1.0);
        } else if matches!(id.as_str(), "RL" | "LS" | "LB") {
            out[2] = (out[2] + wf).min(1.0);
        } else if matches!(id.as_str(), "RR" | "RS" | "RB") {
            out[3] = (out[3] + wf).min(1.0);
        } else if id == "C" {
            out[4] = (out[4] + wf).min(1.0);
        } else if id == "M" || id == "MONO" {
            let side = (wf * std::f32::consts::FRAC_1_SQRT_2).clamp(0.0, 1.0);
            out[0] = side;
            out[1] = side;
            out[4] = wf;
        } else if spk.round_deg < -60.0 {
            out[2] = (out[2] + wf).min(1.0);
        } else if spk.round_deg > 60.0 {
            out[3] = (out[3] + wf).min(1.0);
        } else if spk.round_deg < -5.0 {
            out[0] = (out[0] + wf).min(1.0);
        } else if spk.round_deg > 5.0 {
            out[1] = (out[1] + wf).min(1.0);
        } else {
            out[4] = (out[4] + wf).min(1.0);
        }
    }
    let d = if depth.is_finite() {
        depth.clamp(0.0, 1.0)
    } else {
        0.0
    };
    out[5] = (0.15 * (1.0 - d) as f32).clamp(0.0, 1.0);
    out
}

fn surface_sound_coords(s: &StageSurface) -> (f64, f64) {
    let cx = f64::from(s.bounds[0] + s.bounds[2] * 0.5).clamp(0.0, 1.0);
    let cy = f64::from(s.bounds[1] + s.bounds[3] * 0.5).clamp(0.0, 1.0);
    let depth = match s.role.as_str() {
        "door" | "window" => 0.25,
        "ceiling" => 0.2,
        "floor" => 0.15,
        _ => (cy * 0.2).clamp(0.0, 0.3),
    };
    (cx, depth)
}

/// Builds a [`StageSpatialAudio`] summary + per-surface panning matrix for `surfaces` and `layout`.
#[must_use]
pub fn build_stage_spatial_audio(
    surfaces: &[StageSurface],
    layout: &Layout,
    pointer_audio: PointerAudioParams,
) -> StageSpatialAudio {
    let mode = SpeakerChannelMode::from_layout(layout);
    let speaker_channels = layout.channels().max(1);
    let speakers: Vec<StageSpeaker> = if layout.speakers.is_empty() {
        vec![StageSpeaker {
            id: "M".to_string(),
            round_deg: 0.0,
        }]
    } else {
        layout
            .speakers
            .iter()
            .map(|s| StageSpeaker {
                id: s.id.clone(),
                round_deg: s.round_deg as f32,
            })
            .collect()
    };
    let calibration_warning = if mode == SpeakerChannelMode::Mono {
        Some(
            "Mono speaker output active: directional left/right panning collapses to center."
                .to_string(),
        )
    } else {
        None
    };

    let surface_matrix = surfaces
        .iter()
        .map(|s| {
            let (cx, depth) = surface_sound_coords(s);
            let (place, _, _) = place_on_wall(cx, depth, false);
            let weights_f64 = shares(place, layout);
            let weights: Vec<f32> = weights_f64.iter().map(|&w| w as f32).collect();
            let mix_5_1 = shares_to_5_1(layout, &weights_f64, depth);
            let pan = (cx * 2.0 - 1.0).clamp(-1.0, 1.0) as f32;
            SurfacePanEntry {
                surface_id: s.id.clone(),
                sound_angle_deg: place.round as f32,
                sound_depth: depth as f32,
                sound_pan: pan,
                weights,
                mix_5_1,
            }
        })
        .collect();

    StageSpatialAudio {
        channel_mode: mode.as_str().to_string(),
        speaker_channels,
        speakers,
        calibration_warning,
        pointer_audio,
        surface_matrix,
    }
}

/// Populates `kit.spatial_audio` using `layout` and `pointer_audio`.
pub fn apply_spatial_audio(kit: &mut StageKit, layout: &Layout, pointer_audio: PointerAudioParams) {
    kit.spatial_audio = build_stage_spatial_audio(&kit.surfaces, layout, pointer_audio);
}

/// Extracts [`PointerAudioParams`] from a [`Project`].
#[must_use]
pub fn pointer_audio_from_project(project: &Project) -> PointerAudioParams {
    PointerAudioParams::from_config(&project.followers.grab.gyro_audio)
}

/// Resolves `sfx_at(cue, surface_id, u, v, volume, pitch)` into speaker weights and mix guidance.
#[must_use]
pub fn resolve_sfx_at(
    kit: &StageKit,
    cue: &str,
    surface_id: &str,
    u: f32,
    v: f32,
    volume: f32,
    pitch: f32,
) -> SpatialSfxMix {
    let u = if u.is_finite() {
        u.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let v = if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let vol = if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let pitch = if pitch.is_finite() {
        pitch.clamp(0.25, 4.0)
    } else {
        1.0
    };
    let (resolved_surface, stage_x, stage_y) = kit
        .surfaces
        .iter()
        .find(|s| !surface_id.is_empty() && s.id == surface_id)
        .map_or((String::new(), u, v), |s| {
            let sx = (s.bounds[0] + s.bounds[2] * u).clamp(0.0, 1.0);
            let sy = (s.bounds[1] + s.bounds[3] * v).clamp(0.0, 1.0);
            (s.id.clone(), sx, sy)
        });
    let layout = layout_from_stage_audio(&kit.spatial_audio);
    let depth = f64::from(stage_y) * 0.25;
    let (place, dist_gain, lp_hz) = place_on_wall(f64::from(stage_x), depth, false);
    let weights_f64 = shares(place, &layout);
    let mix_5_1 = shares_to_5_1(&layout, &weights_f64, depth);
    SpatialSfxMix {
        cue: cue.to_string(),
        surface_id: resolved_surface,
        stage_xy: [stage_x, stage_y],
        place,
        pan: (stage_x * 2.0 - 1.0).clamp(-1.0, 1.0),
        gain: (vol * dist_gain as f32).clamp(0.0, 1.0),
        pitch,
        lowpass_hz: lp_hz as f32,
        weights: weights_f64.into_iter().map(|w| w as f32).collect(),
        mix_5_1,
    }
}

/// Resolves a 3D emitter `emitter_pos(id, x, y, z, radius)` around the listener (`x` right, `z` forward).
#[must_use]
pub fn resolve_emitter_pos(
    layout: &Layout,
    id: &str,
    x: f32,
    y: f32,
    z: f32,
    radius: f32,
) -> SpatialEmitterMix {
    let xf = if x.is_finite() { f64::from(x) } else { 0.0 };
    let yf = if y.is_finite() { f64::from(y) } else { 0.0 };
    let zf = if z.is_finite() { f64::from(z) } else { 1.0 };
    let r = if radius.is_finite() && radius > 0.05 {
        f64::from(radius)
    } else {
        1.0
    };
    let dist = (xf * xf + yf * yf + zf * zf).sqrt();
    let round_deg = xf.atan2(zf).to_degrees();
    let far = ((dist - 0.5).max(0.0) / (r * 4.0).max(1.0)).clamp(0.0, 1.0);
    let spread = (r / (dist + r)).clamp(0.0, 1.0) * 0.5;
    let place = Place::new(round_deg, far, spread);
    let (gain, lp_hz) = distance_hearing(far, false);
    let weights_f64 = shares(place, layout);
    let mix_5_1 = shares_to_5_1(layout, &weights_f64, far);
    let pan = (round_deg / 90.0).clamp(-1.0, 1.0) as f32;
    SpatialEmitterMix {
        id: id.to_string(),
        place,
        pan,
        gain: gain as f32,
        lowpass_hz: lp_hz as f32,
        weights: weights_f64.into_iter().map(|w| w as f32).collect(),
        mix_5_1,
    }
}

/// Resolves `/game/sound/place <cue> <x> <y> <gain>` into `(Place, gain, lowpass_hz, mix_5_1)`.
#[must_use]
pub fn resolve_sound_place(
    x: f32,
    y: f32,
    gain: f32,
    layout: &Layout,
) -> (Place, f64, f64, [f32; 6]) {
    let sx = if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let sy = if y.is_finite() {
        y.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let g = if gain.is_finite() {
        f64::from(gain.clamp(0.0, 1.0))
    } else {
        1.0
    };
    let depth = f64::from(sy) * 0.25;
    let (place, dist_gain, lp_hz) = place_on_wall(f64::from(sx), depth, false);
    let weights = shares(place, layout);
    let mix_5_1 = shares_to_5_1(layout, &weights, depth);
    (place, (g * dist_gain).clamp(0.0, 1.0), lp_hz, mix_5_1)
}

/// Formats controller gyro pointer ray audio feedback for `/lumap/stage/audio/pointer/<seat>`.
#[must_use]
pub fn pointer_audio_osc_payload(
    seat: usize,
    x: f32,
    y: f32,
    trigger: bool,
    params: &PointerAudioParams,
    layout: &Layout,
) -> (String, Vec<f32>) {
    let sx = if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let sy = if y.is_finite() {
        y.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let (place, _, _) = place_on_wall(f64::from(sx), f64::from(sy) * 0.2, false);
    let _ = shares(place, layout);
    let pan = (sx * 2.0 - 1.0).clamp(-1.0, 1.0);
    let freq_hz = params.min_hz + (params.max_hz - params.min_hz) * (1.0 - sy);
    let gain = if params.enabled {
        params.gain * if trigger { 1.0 } else { 0.45 }
    } else {
        0.0
    };
    (
        format!("/lumap/stage/audio/pointer/{seat}"),
        vec![
            pan,
            gain.clamp(0.0, 1.0),
            freq_hz,
            place.round as f32,
            if trigger { 1.0 } else { 0.0 },
        ],
    )
}

/// Parses `"cue x y gain"` or `"cue,x,y,gain"` sent to `/game/sound/place`.
#[must_use]
pub fn parse_sound_place_spec(spec: &str) -> Option<(String, f32, f32, f32)> {
    let parts: Vec<&str> = spec
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    let cue = (*parts.first()?).to_string();
    let x = parts
        .get(1)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let y = parts
        .get(2)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let gain = parts
        .get(3)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    Some((cue, x, y, gain))
}

/// Live normalized room audio features streamed over Vision OSC when active.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LiveAudioFeatures {
    /// Beat pulse strength (`0.0..=1.0`).
    pub beat: f32,
    /// Overall loudness / energy (`0.0..=1.0`).
    pub energy: f32,
    /// Three-band energy `[low, mid, high]` (`0.0..=1.0`).
    pub bands: [f32; 3],
    /// True while music or ambient sound is actively playing.
    pub active: bool,
    /// True when this is the sound of another program, whose beats are guessed as they are
    /// heard; false for lumap's own sound.
    pub heard: bool,
}

/// Collapses lumap's 16-band spectrum into normalized `[low, mid, high]` floats (`0..1`).
#[must_use]
pub fn bands_3_from_16(bands16: &[f32; 16]) -> [f32; 3] {
    let avg = |slice: &[f32]| -> f32 {
        let sum: f32 = slice.iter().copied().filter(|v| v.is_finite()).sum();
        (sum / slice.len().max(1) as f32).clamp(0.0, 1.0)
    };
    [
        avg(&bands16[0..5]),
        avg(&bands16[5..11]),
        avg(&bands16[11..16]),
    ]
}

/// Maps a game SFX cue name (`/game/sound/place` or `sfx_at`) to a built-in [`crate::arcade::ArcadeSfx`].
#[must_use]
pub fn cue_to_arcade_sfx(cue: &str) -> crate::arcade::ArcadeSfx {
    use crate::arcade::ArcadeSfx;
    match cue.trim().to_ascii_lowercase().as_str() {
        "paddle" | "bounce" | "hit" => ArcadeSfx::PaddleBounce,
        "brick" | "break" => ArcadeSfx::BrickBreak,
        "portal" | "warp" => ArcadeSfx::PortalWarp,
        "unlock" | "door_unlock" => ArcadeSfx::DoorUnlock,
        "door" | "breach" | "door_breach" => ArcadeSfx::DoorBreach,
        "wave" | "clear" | "wave_clear" => ArcadeSfx::WaveClear,
        "life" | "lost" | "life_lost" => ArcadeSfx::LifeLost,
        "power" | "powerup" | "power_up" => ArcadeSfx::PowerUp,
        "pulse" => ArcadeSfx::Pulse,
        "start" => ArcadeSfx::Start,
        "winner" | "win" => ArcadeSfx::Winner,
        "echo1" => ArcadeSfx::Echo1,
        "echo2" => ArcadeSfx::Echo2,
        "echo3" => ArcadeSfx::Echo3,
        "echo4" => ArcadeSfx::Echo4,
        "echo5" => ArcadeSfx::Echo5,
        "echo6" => ArcadeSfx::Echo6,
        _ => ArcadeSfx::Tick,
    }
}

/// Pre-resolved `/game/sound/place` packet bundle `(sfx, place, gain, lp_hz, game_sound, osc_pkt)`.
pub type PlacedSoundPacket = (
    crate::arcade::ArcadeSfx,
    Place,
    f32,
    f64,
    crate::arcade::GameSound,
    (String, Vec<f32>),
);

/// Parses `/game/sound/place` spec and builds `(sfx, place, gain, lp_hz, game_sound, osc_pkt)`.
#[must_use]
pub fn resolve_sound_place_packet(spec: &str) -> Option<PlacedSoundPacket> {
    let (cue, x, y, gain) = parse_sound_place_spec(spec)?;
    let sfx = cue_to_arcade_sfx(&cue);
    let layout = crate::room_sound::active_room_layout();
    let (place, eff, lp, mix) = resolve_sound_place(x, y, gain, &layout);
    let eff_f = eff as f32;
    let sound = crate::arcade::GameSound {
        sfx,
        player: None,
        at: Some([x, y]),
        loud: eff_f,
    };
    let pan = (x * 2.0 - 1.0).clamp(-1.0, 1.0);
    let osc = (
        "/lumap/stage/audio/mix".to_string(),
        audio_mix_osc_args(pan, eff_f, lp as f32, mix),
    );
    Some((sfx, place, eff_f, lp, sound, osc))
}

/// Formats `/lumap/stage/audio/mix` float payload `[pan, gain, lp_hz, fl, fr, rl, rr, center, lfe]`.
#[must_use]
pub fn audio_mix_osc_args(pan: f32, gain: f32, lp_hz: f32, mix_5_1: [f32; 6]) -> Vec<f32> {
    vec![
        pan, gain, lp_hz, mix_5_1[0], mix_5_1[1], mix_5_1[2], mix_5_1[3], mix_5_1[4], mix_5_1[5],
    ]
}

/// Resolves `/lumap/stage/audio/sfx_at` and formats its `/lumap/stage/audio/mix` OSC packet.
#[must_use]
pub fn stage_audio_sfx_at_osc(
    kit: &StageKit,
    cue: &str,
    surface_id: &str,
    uv: [f32; 2],
    vol_pitch: [f32; 2],
) -> (SpatialSfxMix, (String, Vec<f32>)) {
    let mix = resolve_sfx_at(
        kit,
        cue,
        surface_id,
        uv[0],
        uv[1],
        vol_pitch[0],
        vol_pitch[1],
    );
    let pkt = (
        "/lumap/stage/audio/mix".to_string(),
        audio_mix_osc_args(mix.pan, mix.gain, mix.lowpass_hz, mix.mix_5_1),
    );
    (mix, pkt)
}

/// Resolves `/lumap/stage/audio/emitter_pos` and formats its `/lumap/stage/audio/emitter/<id>/mix` OSC packet.
#[must_use]
pub fn stage_audio_emitter_pos_osc(
    layout: &Layout,
    id: &str,
    pos: [f32; 3],
    radius: f32,
) -> (SpatialEmitterMix, (String, Vec<f32>)) {
    let mix = resolve_emitter_pos(layout, id, pos[0], pos[1], pos[2], radius);
    let pkt = (
        format!("/lumap/stage/audio/emitter/{id}/mix"),
        audio_mix_osc_args(mix.pan, mix.gain, mix.lowpass_hz, mix.mix_5_1),
    );
    (mix, pkt)
}

/// Builds [`LiveAudioFeatures`] from optional stereo levels, 16-band spectrum, beat age, and playback state.
#[must_use]
pub fn build_live_audio_features(
    levels: Option<[f32; 2]>,
    bands16: Option<[f32; 16]>,
    beat_since: Option<f32>,
    playing: bool,
) -> LiveAudioFeatures {
    let energy = levels.map_or(0.0, |[l, r]| l.max(r).clamp(0.0, 1.0));
    let bands = bands16.map_or([energy; 3], |b| bands_3_from_16(&b));
    let beat = beat_since.map_or(0.0, |s| (1.0 - s / 0.25).clamp(0.0, 1.0));
    LiveAudioFeatures {
        beat,
        energy,
        bands,
        active: playing || energy > 0.01,
        heard: false,
    }
}

/// Formats `/lumap/stage/layout` live summary floats from a [`StageKit`].
#[must_use]
pub fn stage_layout_osc_args(kit: &StageKit) -> (String, Vec<f32>) {
    let lp = &kit.layout_profile;
    let [px, py, pw, ph] = lp.playable_bounds;
    (
        "/lumap/stage/layout".to_string(),
        vec![
            kit.surfaces.len() as f32,
            kit.canvas_width as f32,
            kit.canvas_height as f32,
            px,
            py,
            pw,
            ph,
            if lp.has_door { 1.0 } else { 0.0 },
            if lp.has_ledges { 1.0 } else { 0.0 },
            if lp.minimum_viable_room == "multi_surface" {
                1.0
            } else {
                0.0
            },
            kit.spatial_audio.speaker_channels as f32,
        ],
    )
}
