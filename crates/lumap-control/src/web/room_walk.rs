//! Guided 3-step **Walk the Room** Phone Remote calibration API:
//!
//! 1. **Step 1 -- Point & Name Walls**: aim phone pointer or tap a surface tile to set
//!    plain-English surface nicknames (`"bed wall"`, `"desk"`, `"door"`) and room zone tags.
//! 2. **Step 2 -- Sample Room Light**: read `AmbientLightSensor` lux or pick one of three
//!    presets (`Pitch Dark`, `Cozy Lamp`, `Bright Daylight`) to tune `SafeMap` legibility and
//!    the Evening Wind-Down luminance ceiling.
//! 3. **Step 3 -- Sit & Point Speaker Knock Calibration**: tap **"Knock next speaker"** and
//!    aim the phone toward where the knock comes from to save `lumap_core::room_sound::Layout`
//!    speaker angles.

use super::roles::RemoteRole;
use super::routes::ParsedWebRequest;
use super::types::RemoteRoomSurface;
use super::{RemoteState, FORBIDDEN};
use lumap_core::room_sound::{
    active_speaker_setup, nearest_clock_place, Layout, Speaker, SpeakerSetup,
};
use serde::{Deserialize, Serialize};

/// Maximum length for a surface nickname set during Walk the Room.
pub const MAX_NICKNAME_LEN: usize = 48;
/// Maximum length for a room zone tag.
pub const MAX_ZONE_TAG_LEN: usize = 32;

/// Built-in room zone tags offered as one-tap chips in Step 1.
pub const ROOM_ZONES: [(&str, &str); 7] = [
    ("desk", "Desk"),
    ("bed", "Bed"),
    ("door", "Door"),
    ("kitchen", "Kitchen"),
    ("sofa", "Sofa"),
    ("wall", "Wall"),
    ("ceiling", "Ceiling"),
];

/// Three clear visual room-light presets for Step 2 when `AmbientLightSensor` is unavailable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightPreset {
    /// Lights off / late night (`~1 lux`).
    PitchDark,
    /// Warm evening lamp (`~60 lux`).
    CozyLamp,
    /// Daylight / bright room (`~650 lux`).
    BrightDaylight,
}

impl LightPreset {
    /// All three presets in Step 2 display order.
    pub const ALL: [Self; 3] = [Self::PitchDark, Self::CozyLamp, Self::BrightDaylight];

    /// Wire slug (`"pitch_dark"`, `"cozy_lamp"`, `"bright_daylight"`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::PitchDark => "pitch_dark",
            Self::CozyLamp => "cozy_lamp",
            Self::BrightDaylight => "bright_daylight",
        }
    }

    /// Plain-English button label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PitchDark => "Pitch Dark",
            Self::CozyLamp => "Cozy Lamp",
            Self::BrightDaylight => "Bright Daylight",
        }
    }

    /// Parses a preset slug or label (case-insensitive).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace(' ', "_").as_str() {
            "pitch_dark" | "dark" => Some(Self::PitchDark),
            "cozy_lamp" | "cozy" | "lamp" => Some(Self::CozyLamp),
            "bright_daylight" | "daylight" | "bright" => Some(Self::BrightDaylight),
            _ => None,
        }
    }

    /// Representative `(lux, safemap_min_light, night_max_luminance)` tuple for this preset.
    #[must_use]
    pub const fn calibration(self) -> RoomLightCalibration {
        match self {
            Self::PitchDark => RoomLightCalibration {
                preset: Some(self),
                label: self.label(),
                lux: 1.0,
                safemap_min_light: 0.20,
                night_max_luminance: 0.25,
            },
            Self::CozyLamp => RoomLightCalibration {
                preset: Some(self),
                label: self.label(),
                lux: 60.0,
                safemap_min_light: 0.35,
                night_max_luminance: 0.50,
            },
            Self::BrightDaylight => RoomLightCalibration {
                preset: Some(self),
                label: self.label(),
                lux: 650.0,
                safemap_min_light: 0.55,
                night_max_luminance: 0.75,
            },
        }
    }
}

/// Resolved Step 2 room lighting calibration values applied to `SafeMap` and Evening Wind-Down.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RoomLightCalibration {
    /// Closest matching preset (`PitchDark`, `CozyLamp`, `BrightDaylight`).
    pub preset: Option<LightPreset>,
    /// Human-readable label (`"Pitch Dark"`, `"Cozy Lamp"`, `"Bright Daylight"`, or `"Sensor"`).
    pub label: &'static str,
    /// Measured or preset illuminance in lux (`>= 0.0`).
    pub lux: f32,
    /// Target `CompanionConfig::min_light` for `SafeMap` shadow/legibility threshold (`0.18..=0.60`).
    pub safemap_min_light: f32,
    /// Target `NightModeConfig::max_luminance` Evening Wind-Down ceiling (`0.22..=0.80`).
    pub night_max_luminance: f32,
}

/// Computes bounded `SafeMap` `min_light` and Evening Wind-Down `max_luminance` from `lux`.
#[must_use]
pub fn calibrate_from_lux(lux: f32) -> RoomLightCalibration {
    let clamped = if lux.is_finite() { lux.max(0.0) } else { 0.0 };
    let norm = ((1.0 + clamped).ln() / (1.0 + 1000.0_f32).ln()).clamp(0.0, 1.0);
    let safemap_min_light = (0.18 + norm * 0.42).clamp(0.18, 0.60);
    let night_max_luminance = (0.22 + norm * 0.58).clamp(0.22, 0.80);
    let preset = if clamped < 10.0 {
        LightPreset::PitchDark
    } else if clamped < 200.0 {
        LightPreset::CozyLamp
    } else {
        LightPreset::BrightDaylight
    };
    RoomLightCalibration {
        preset: Some(preset),
        label: preset.label(),
        lux: clamped,
        safemap_min_light,
        night_max_luminance,
    }
}

/// One speaker angle entry used in Step 3 calibration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WalkSpeakerAngle {
    /// Speaker short id (`"FL"`, `"FR"`, `"C"`, `"LS"`, `"RS"`, `"M"`, ...).
    pub id: String,
    /// Plain-English speaker label (`"Front left"`, ...).
    #[serde(default)]
    pub label: String,
    /// Hardware PCM channel index.
    #[serde(default)]
    pub channel_index: usize,
    /// True for LFE subwoofer channels (excluded from directional `Layout`).
    #[serde(default)]
    pub is_lfe: bool,
    /// Signed horizontal azimuth around the listener in `[-180, 180)`.
    pub angle_deg: f64,
    /// True when the listener heard nothing from this speaker ("Leave it out").
    #[serde(default)]
    pub omitted: bool,
    /// Optional knock test result (`Some(true)` = heard).
    #[serde(default)]
    pub heard: Option<bool>,
}

/// Commands emitted by the Walk-the-Room HTTP API for `Editor` to execute undoably.
#[derive(Debug, Clone, PartialEq)]
pub enum RoomWalkAction {
    /// Step 1: rename a surface and optionally set its room zone tag.
    SetSurfaceNickname {
        /// Target surface id.
        surface_id: String,
        /// Plain-English nickname (`"bed wall"`, `"desk"`, etc.).
        nickname: String,
        /// Optional room zone tag (`"bed"`, `"desk"`, `"door"`, etc.).
        zone_tag: Option<String>,
    },
    /// Step 2: update room lux, `SafeMap` `min_light`, and Evening Wind-Down luminance ceiling.
    SampleRoomLight(RoomLightCalibration),
    /// Step 3a: play a three-knock test cue on the specified speaker channel.
    KnockSpeaker {
        /// Target speaker id (`"FL"`, `"FR"`, ...), or empty for next directional speaker.
        speaker_id: Option<String>,
        /// Optional explicit PCM channel index.
        channel_index: Option<usize>,
    },
    /// Step 3b: save one speaker's aimed azimuth angle (and optional omit/heard state).
    SetSpeakerAngle {
        /// Speaker id.
        speaker_id: String,
        /// Signed azimuth in degrees (`[-180, 180)`).
        angle_deg: f64,
        /// Whether to omit this speaker.
        omitted: bool,
        /// Knock test heard flag.
        heard: Option<bool>,
    },
    /// Step 3c: apply full calibrated speaker angle list and optionally play finish bell walk.
    ApplySpeakerLayout {
        /// Calibrated speakers.
        speakers: Vec<WalkSpeakerAngle>,
        /// Play the soft confirmation bell walk around the room when true.
        bell_walk: bool,
    },
}

/// Role guard: Walk the Room is available only to `Full` and `Room` remotes.
#[must_use]
pub const fn role_may_walk_room(role: RemoteRole) -> bool {
    matches!(role, RemoteRole::Full | RemoteRole::Room)
}

/// Wraps an angle in degrees into `[-180.0, 180.0)`.
#[must_use]
pub fn wrap_signed_deg(deg: f64) -> f64 {
    if !deg.is_finite() {
        return 0.0;
    }
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// Converts Web `DeviceOrientation.alpha` (`0..360` counter-clockwise) relative to a saved
/// front-wall `front_alpha_deg` into a `room_sound` signed azimuth (`0` front, `+90` right,
/// `-90` left, `+/-180` behind).
#[must_use]
pub fn azimuth_from_device_alpha(alpha_deg: f64, front_alpha_deg: f64) -> f64 {
    wrap_signed_deg(front_alpha_deg - alpha_deg)
}

/// Builds a directional [`lumap_core::room_sound::Layout`] from calibrated [`WalkSpeakerAngle`]s,
/// excluding omitted and LFE speakers.
#[must_use]
pub fn build_room_sound_layout(speakers: &[WalkSpeakerAngle]) -> Layout {
    let directional = speakers
        .iter()
        .filter(|s| !s.omitted && !s.is_lfe)
        .map(|s| Speaker::new(s.id.clone(), wrap_signed_deg(s.angle_deg)))
        .collect();
    Layout::custom(directional)
}

/// Snapshots the active speaker setup as [`WalkSpeakerAngle`] entries for Step 3 UI.
#[must_use]
pub fn walk_speakers_from_setup(setup: Option<&SpeakerSetup>) -> Vec<WalkSpeakerAngle> {
    let fallback = SpeakerSetup::default();
    let active = setup.unwrap_or(&fallback);
    active
        .speakers
        .iter()
        .map(|sp| WalkSpeakerAngle {
            id: sp.id.clone(),
            label: sp.label.clone(),
            channel_index: sp.channel_index,
            is_lfe: sp.is_lfe,
            angle_deg: wrap_signed_deg(sp.angle_deg),
            omitted: sp.omitted,
            heard: sp.heard,
        })
        .collect()
}

/// Resolves which [`RemoteRoomSurface`] a phone pointer `(aim_x, aim_y)` (`0..=1`) hits,
/// falling back to the nearest surface center if slightly outside every tile.
#[must_use]
pub fn resolve_surface_from_aim(
    surfaces: &[RemoteRoomSurface],
    aim_x: f64,
    aim_y: f64,
) -> Option<&RemoteRoomSurface> {
    if surfaces.is_empty() || !aim_x.is_finite() || !aim_y.is_finite() {
        return None;
    }
    let x = aim_x.clamp(0.0, 1.0);
    let y = aim_y.clamp(0.0, 1.0);
    if let Some(hit) = surfaces.iter().find(|s| {
        let [rx, ry, rw, rh] = s.rect;
        x >= rx && x <= rx + rw.max(0.01) && y >= ry && y <= ry + rh.max(0.01)
    }) {
        return Some(hit);
    }
    surfaces.iter().min_by(|a, b| {
        let dist = |s: &RemoteRoomSurface| {
            let cx = s.rect[0] + s.rect[2] * 0.5;
            let cy = s.rect[1] + s.rect[3] * 0.5;
            (cx - x).hypot(cy - y)
        };
        dist(a).total_cmp(&dist(b))
    })
}

fn sanitize_text(raw: &str, max_len: usize) -> Option<String> {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let clipped: String = collapsed.chars().take(max_len).collect();
    let trimmed = clipped.trim().to_string();
    (!trimmed.is_empty()).then_some(trimmed)
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SurfaceStepBody {
    surface_id: Option<String>,
    aim_x: Option<f64>,
    aim_y: Option<f64>,
    nickname: String,
    zone_tag: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct LightStepBody {
    preset: Option<String>,
    lux: Option<f32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SpeakerKnockBody {
    speaker_id: Option<String>,
    channel_index: Option<usize>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SpeakerAimBody {
    speaker_id: String,
    azimuth_deg: Option<f64>,
    alpha_deg: Option<f64>,
    front_alpha_deg: Option<f64>,
    omitted: bool,
    heard: Option<bool>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct SpeakerApplyBody {
    speakers: Vec<WalkSpeakerAngle>,
    bell_walk: bool,
}

/// Handles `/api/room-walk*` HTTP requests and returns `(ParsedWebRequest, Option<RoomWalkAction>)`.
#[must_use]
pub fn handle_room_walk_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    state: &RemoteState,
) -> (ParsedWebRequest, Option<RoomWalkAction>) {
    let reply = |status: u16, json: String| ParsedWebRequest {
        status,
        mime: "application/json",
        body: json,
        commands: Vec::new(),
    };
    if !role_may_walk_room(role) {
        return (reply(403, FORBIDDEN.into()), None);
    }
    match (method, path) {
        ("GET", "/api/room-walk") => (reply(200, build_walk_state_json(state)), None),
        ("POST", "/api/room-walk/surface") => handle_surface_step(body, state, &reply),
        ("POST", "/api/room-walk/light") => handle_light_step(body, &reply),
        ("POST", "/api/room-walk/speaker/knock") => handle_speaker_knock(body, &reply),
        ("POST", "/api/room-walk/speaker/aim") => handle_speaker_aim(body, &reply),
        ("POST", "/api/room-walk/speaker/apply") => handle_speaker_apply(body, &reply),
        _ => (
            reply(404, r#"{"error":"unknown room-walk route"}"#.into()),
            None,
        ),
    }
}

fn build_walk_state_json(state: &RemoteState) -> String {
    let speakers = walk_speakers_from_setup(active_speaker_setup().as_ref());
    let layout = build_room_sound_layout(&speakers);
    let presets: Vec<_> = LightPreset::ALL
        .iter()
        .map(|p| {
            let cal = p.calibration();
            serde_json::json!({
                "slug": p.slug(),
                "label": p.label(),
                "lux": cal.lux,
                "safemap_min_light": cal.safemap_min_light,
                "night_max_luminance": cal.night_max_luminance,
            })
        })
        .collect();
    let zones: Vec<_> = ROOM_ZONES
        .iter()
        .map(|(slug, label)| serde_json::json!({ "slug": slug, "label": label }))
        .collect();
    serde_json::json!({
        "ok": true,
        "surfaces": state.room_surfaces,
        "zones": zones,
        "light_presets": presets,
        "speakers": speakers,
        "layout": layout,
    })
    .to_string()
}

fn handle_surface_step(
    body: &str,
    state: &RemoteState,
    reply: &dyn Fn(u16, String) -> ParsedWebRequest,
) -> (ParsedWebRequest, Option<RoomWalkAction>) {
    let Ok(req) = serde_json::from_str::<SurfaceStepBody>(body) else {
        return (reply(400, r#"{"error":"expected JSON body"}"#.into()), None);
    };
    let Some(nickname) = sanitize_text(&req.nickname, MAX_NICKNAME_LEN) else {
        return (
            reply(
                400,
                r#"{"error":"give a plain-English nickname for this wall"}"#.into(),
            ),
            None,
        );
    };
    let surface_id = req
        .surface_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            let (ax, ay) = (req.aim_x?, req.aim_y?);
            resolve_surface_from_aim(&state.room_surfaces, ax, ay).map(|s| s.id.clone())
        });
    let Some(surface_id) = surface_id else {
        return (
            reply(
                400,
                r#"{"error":"tap a wall surface or aim the phone at one first"}"#.into(),
            ),
            None,
        );
    };
    let zone_tag = req
        .zone_tag
        .as_deref()
        .and_then(|z| sanitize_text(z, MAX_ZONE_TAG_LEN));
    let res_json = serde_json::json!({
        "ok": true,
        "surface_id": surface_id,
        "nickname": nickname,
        "zone_tag": zone_tag,
    })
    .to_string();
    (
        reply(200, res_json),
        Some(RoomWalkAction::SetSurfaceNickname {
            surface_id,
            nickname,
            zone_tag,
        }),
    )
}

fn handle_light_step(
    body: &str,
    reply: &dyn Fn(u16, String) -> ParsedWebRequest,
) -> (ParsedWebRequest, Option<RoomWalkAction>) {
    let Ok(req) = serde_json::from_str::<LightStepBody>(body) else {
        return (reply(400, r#"{"error":"expected JSON body"}"#.into()), None);
    };
    let cal = if let Some(preset_raw) = req.preset.as_deref() {
        let Some(preset) = LightPreset::parse(preset_raw) else {
            return (
                reply(400, r#"{"error":"unknown light preset"}"#.into()),
                None,
            );
        };
        preset.calibration()
    } else if let Some(lux) = req.lux {
        if !lux.is_finite() || lux < 0.0 {
            return (
                reply(
                    400,
                    r#"{"error":"lux must be a finite number >= 0"}"#.into(),
                ),
                None,
            );
        }
        calibrate_from_lux(lux)
    } else {
        return (
            reply(
                400,
                r#"{"error":"give either a light preset or lux reading"}"#.into(),
            ),
            None,
        );
    };
    let json = serde_json::json!({
        "ok": true,
        "preset": cal.preset.map(LightPreset::slug),
        "label": cal.label,
        "lux": cal.lux,
        "safemap_min_light": cal.safemap_min_light,
        "night_max_luminance": cal.night_max_luminance,
    })
    .to_string();
    (reply(200, json), Some(RoomWalkAction::SampleRoomLight(cal)))
}

fn handle_speaker_knock(
    body: &str,
    reply: &dyn Fn(u16, String) -> ParsedWebRequest,
) -> (ParsedWebRequest, Option<RoomWalkAction>) {
    let raw = if body.trim().is_empty() { "{}" } else { body };
    let Ok(req) = serde_json::from_str::<SpeakerKnockBody>(raw) else {
        return (reply(400, r#"{"error":"expected JSON body"}"#.into()), None);
    };
    let speaker_id = req
        .speaker_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let json = serde_json::json!({
        "ok": true,
        "speaker_id": speaker_id,
        "channel_index": req.channel_index,
    })
    .to_string();
    (
        reply(200, json),
        Some(RoomWalkAction::KnockSpeaker {
            speaker_id,
            channel_index: req.channel_index,
        }),
    )
}

fn handle_speaker_aim(
    body: &str,
    reply: &dyn Fn(u16, String) -> ParsedWebRequest,
) -> (ParsedWebRequest, Option<RoomWalkAction>) {
    let Ok(req) = serde_json::from_str::<SpeakerAimBody>(body) else {
        return (reply(400, r#"{"error":"expected JSON body"}"#.into()), None);
    };
    let speaker_id = req.speaker_id.trim().to_string();
    if speaker_id.is_empty() {
        return (reply(400, r#"{"error":"missing speaker_id"}"#.into()), None);
    }
    let angle = if let Some(az) = req.azimuth_deg {
        if !az.is_finite() {
            return (
                reply(400, r#"{"error":"azimuth_deg must be finite"}"#.into()),
                None,
            );
        }
        wrap_signed_deg(az)
    } else if let Some(alpha) = req.alpha_deg {
        if !alpha.is_finite() {
            return (
                reply(400, r#"{"error":"alpha_deg must be finite"}"#.into()),
                None,
            );
        }
        azimuth_from_device_alpha(alpha, req.front_alpha_deg.unwrap_or(0.0))
    } else {
        return (
            reply(400, r#"{"error":"give azimuth_deg or alpha_deg"}"#.into()),
            None,
        );
    };
    let (clock_label, _) = nearest_clock_place(angle);
    let json = serde_json::json!({
        "ok": true,
        "speaker_id": speaker_id,
        "angle_deg": angle,
        "clock_place": clock_label,
        "omitted": req.omitted,
        "heard": req.heard,
    })
    .to_string();
    (
        reply(200, json),
        Some(RoomWalkAction::SetSpeakerAngle {
            speaker_id,
            angle_deg: angle,
            omitted: req.omitted,
            heard: req.heard,
        }),
    )
}

fn handle_speaker_apply(
    body: &str,
    reply: &dyn Fn(u16, String) -> ParsedWebRequest,
) -> (ParsedWebRequest, Option<RoomWalkAction>) {
    let Ok(req) = serde_json::from_str::<SpeakerApplyBody>(body) else {
        return (reply(400, r#"{"error":"expected JSON body"}"#.into()), None);
    };
    if req.speakers.is_empty() {
        return (
            reply(400, r#"{"error":"provide at least one speaker"}"#.into()),
            None,
        );
    }
    let clean: Vec<WalkSpeakerAngle> = req
        .speakers
        .into_iter()
        .map(|mut s| {
            s.angle_deg = wrap_signed_deg(s.angle_deg);
            s
        })
        .collect();
    let layout = build_room_sound_layout(&clean);
    let json = serde_json::json!({
        "ok": true,
        "layout": layout,
        "bell_walk": req.bell_walk,
    })
    .to_string();
    (
        reply(200, json),
        Some(RoomWalkAction::ApplySpeakerLayout {
            speakers: clean,
            bell_walk: req.bell_walk,
        }),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn test_state() -> RemoteState {
        RemoteState {
            room_surfaces: vec![
                RemoteRoomSurface {
                    id: "surf-left".into(),
                    name: "Left".into(),
                    rect: [0.05, 0.1, 0.4, 0.8],
                },
                RemoteRoomSurface {
                    id: "surf-right".into(),
                    name: "Right".into(),
                    rect: [0.55, 0.1, 0.4, 0.8],
                },
            ],
            ..RemoteState::default()
        }
    }

    #[test]
    fn role_guard_permits_only_full_and_room() {
        let st = test_state();
        for role in [RemoteRole::Full, RemoteRole::Room] {
            let (res, _) = handle_room_walk_route(role, "GET", "/api/room-walk", "", &st);
            assert_eq!(res.status, 200);
        }
        for role in [RemoteRole::Show, RemoteRole::Guest, RemoteRole::Game] {
            let (res, act) = handle_room_walk_route(
                role,
                "POST",
                "/api/room-walk/light",
                r#"{"preset":"cozy_lamp"}"#,
                &st,
            );
            assert_eq!(res.status, 403);
            assert!(act.is_none());
        }
    }

    #[test]
    fn step1_resolves_aimed_surface_nickname_and_zone_tag() {
        let st = test_state();
        let (res, act) = handle_room_walk_route(
            RemoteRole::Room,
            "POST",
            "/api/room-walk/surface",
            r#"{"aim_x":0.7,"aim_y":0.5,"nickname":"bed wall","zone_tag":"bed"}"#,
            &st,
        );
        assert_eq!(res.status, 200);
        assert_eq!(
            act,
            Some(RoomWalkAction::SetSurfaceNickname {
                surface_id: "surf-right".into(),
                nickname: "bed wall".into(),
                zone_tag: Some("bed".into()),
            })
        );
    }

    #[test]
    fn step2_presets_and_lux_map_safemap_and_wind_down_monotonically() {
        let st = test_state();
        let dark = handle_room_walk_route(
            RemoteRole::Full,
            "POST",
            "/api/room-walk/light",
            r#"{"preset":"pitch_dark"}"#,
            &st,
        );
        let cozy = handle_room_walk_route(
            RemoteRole::Full,
            "POST",
            "/api/room-walk/light",
            r#"{"preset":"cozy_lamp"}"#,
            &st,
        );
        let bright = handle_room_walk_route(
            RemoteRole::Full,
            "POST",
            "/api/room-walk/light",
            r#"{"preset":"bright_daylight"}"#,
            &st,
        );
        let extract = |r: (ParsedWebRequest, Option<RoomWalkAction>)| match r.1 {
            Some(RoomWalkAction::SampleRoomLight(c)) => c,
            other => panic!("unexpected {other:?}"),
        };
        let (c_dark, c_cozy, c_bright) = (extract(dark), extract(cozy), extract(bright));
        assert!(c_dark.safemap_min_light < c_cozy.safemap_min_light);
        assert!(c_cozy.safemap_min_light < c_bright.safemap_min_light);
        assert!(c_dark.night_max_luminance < c_cozy.night_max_luminance);
        assert!(c_cozy.night_max_luminance < c_bright.night_max_luminance);

        let sensor = calibrate_from_lux(180.0);
        assert!(sensor.safemap_min_light > c_dark.safemap_min_light);
        assert!(sensor.night_max_luminance < c_bright.night_max_luminance);
    }

    #[test]
    fn step3_knock_aim_and_layout_produce_room_sound_layout_angles() {
        let st = test_state();
        let (k_res, k_act) = handle_room_walk_route(
            RemoteRole::Room,
            "POST",
            "/api/room-walk/speaker/knock",
            r#"{"speaker_id":"FL","channel_index":0}"#,
            &st,
        );
        assert_eq!(k_res.status, 200);
        assert_eq!(
            k_act,
            Some(RoomWalkAction::KnockSpeaker {
                speaker_id: Some("FL".into()),
                channel_index: Some(0),
            })
        );

        // Phone turned 45 degrees right from front alpha=180 => alpha=135 => azimuth=+45.
        assert_eq!(azimuth_from_device_alpha(135.0, 180.0), 45.0);
        assert_eq!(azimuth_from_device_alpha(225.0, 180.0), -45.0);

        let (a_res, a_act) = handle_room_walk_route(
            RemoteRole::Room,
            "POST",
            "/api/room-walk/speaker/aim",
            r#"{"speaker_id":"FR","alpha_deg":135,"front_alpha_deg":180,"heard":true}"#,
            &st,
        );
        assert_eq!(a_res.status, 200);
        assert_eq!(
            a_act,
            Some(RoomWalkAction::SetSpeakerAngle {
                speaker_id: "FR".into(),
                angle_deg: 45.0,
                omitted: false,
                heard: Some(true),
            })
        );

        let (apply_res, apply_act) = handle_room_walk_route(
            RemoteRole::Full,
            "POST",
            "/api/room-walk/speaker/apply",
            r#"{"speakers":[{"id":"FL","angle_deg":-35},{"id":"FR","angle_deg":40},{"id":"LFE","is_lfe":true,"angle_deg":0}],"bell_walk":true}"#,
            &st,
        );
        assert_eq!(apply_res.status, 200);
        assert!(matches!(
            apply_act,
            Some(RoomWalkAction::ApplySpeakerLayout {
                bell_walk: true,
                ..
            })
        ));
        let parsed: serde_json::Value = serde_json::from_str(&apply_res.body).unwrap();
        assert_eq!(parsed["layout"]["speakers"].as_array().unwrap().len(), 2);
        assert_eq!(parsed["layout"]["speakers"][0]["id"], "FL");
        assert_eq!(parsed["layout"]["speakers"][0]["round_deg"], -35.0);
        assert_eq!(parsed["layout"]["speakers"][1]["round_deg"], 40.0);
    }
}
