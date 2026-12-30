use super::RemoteCommand;
use serde::Deserialize;
use std::sync::Mutex;

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionMoveBody {
    x: Option<f32>,
    y: Option<f32>,
    surface: Option<String>,
    size: Option<[f32; 2]>,
    instant: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionTellBody {
    text: String,
    /// The question on the page that sends it (`0` for none); left out by a script.
    question: Option<u64>,
}

/// Validates and trims the request body for `POST /api/companion/tell`.
/// With `question` a yes or no in it answers that question only.
pub(crate) fn parse_companion_tell(body: &str) -> Result<RemoteCommand, String> {
    let b: CompanionTellBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let trimmed: String = b.text.trim().chars().take(2000).collect();
    if trimmed.is_empty() {
        return Err("message must not be empty".into());
    }
    Ok(match b.question {
        Some(question) => RemoteCommand::CompanionAnswer {
            question,
            text: trimmed,
        },
        None => RemoteCommand::CompanionTell(trimmed),
    })
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionSayBody {
    text: String,
    mood: Option<String>,
    duration: Option<f64>,
    speak: Option<bool>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionCardBody {
    title: String,
    body: String,
    bullets: Vec<String>,
    progress: Option<f32>,
    clear: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionMoodBody {
    mood: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionAvatarBody {
    path: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionDeadZoneBody {
    label: Option<String>,
    rect: Option<[f32; 4]>,
    reason: Option<String>,
    remove: Option<String>,
    clear: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct CompanionSurfacePolicyBody {
    allow: Option<Vec<String>>,
    block: Option<Vec<String>>,
    clear: bool,
}

fn parse_dead_zone_command(body: &str) -> Result<lumap_core::companion::CompanionCommand, String> {
    use lumap_core::companion::{CompanionCommand, DeadZoneReason};
    let b: CompanionDeadZoneBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    if b.clear {
        return Ok(CompanionCommand::ClearDeadZones);
    }
    if let Some(id) = b.remove {
        return Ok(CompanionCommand::RemoveDeadZone(id));
    }
    let rect = b
        .rect
        .ok_or_else(|| "give rect [x, y, w, h], remove, or clear".to_string())?;
    if rect.iter().any(|v| !v.is_finite()) || rect[2] <= 0.0 || rect[3] <= 0.0 {
        return Err("rect [x, y, w, h] must be finite with positive width/height".into());
    }
    let reason = match b.reason {
        Some(ref r) => {
            DeadZoneReason::parse(r).ok_or_else(|| format!("unknown dead zone reason {r:?}"))?
        }
        None => DeadZoneReason::UserBlocked,
    };
    Ok(CompanionCommand::AddDeadZone {
        label: b.label.unwrap_or_else(|| "Dead zone".into()),
        rect,
        reason,
    })
}

pub(super) fn companion_json_reply(
    value: Option<&serde_json::Value>,
    fallback: &serde_json::Value,
) -> (u16, &'static str, String) {
    let text = match value {
        Some(v) => serde_json::to_string(v).unwrap_or_else(|_| "{}".into()),
        None => serde_json::to_string(fallback).unwrap_or_else(|_| "{}".into()),
    };
    (200, "application/json", text)
}

pub(super) fn companion_events_reply(
    value: Option<&serde_json::Value>,
    query: Option<&str>,
) -> (u16, &'static str, String) {
    let mut since = 0_u64;
    if let Some(q) = query {
        for pair in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            if k == "since" {
                since = match v.parse::<u64>() {
                    Ok(n) => n,
                    Err(_) => {
                        return (
                            400,
                            "application/json",
                            r#"{"error":"since must be an unsigned integer"}"#.into(),
                        );
                    }
                };
            } else {
                return (
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", format!("unknown parameter {k}")),
                );
            }
        }
    }
    let Some(val) = value else {
        return companion_json_reply(
            None,
            &serde_json::json!({
                "protocol": lumap_core::companion::PROTOCOL_VERSION,
                "latest_seq": 0,
                "events": []
            }),
        );
    };
    if since == 0 {
        return companion_json_reply(Some(val), &serde_json::json!({}));
    }
    let filtered: Vec<serde_json::Value> = val
        .get("events")
        .and_then(serde_json::Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter(|ev| ev.get("seq").and_then(serde_json::Value::as_u64) > Some(since))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let payload = serde_json::json!({
        "protocol": val
            .get("protocol")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(lumap_core::companion::PROTOCOL_VERSION),
        "latest_seq": val
            .get("latest_seq")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
        "events": filtered,
    });
    (
        200,
        "application/json",
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into()),
    )
}

pub(crate) fn parse_companion_command(
    path: &str,
    body: &str,
) -> Result<lumap_core::companion::CompanionCommand, String> {
    use lumap_core::companion::{CompanionCommand, CompanionMood};
    match path {
        "/api/companion/move" => {
            let b: CompanionMoveBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            if let Some(s) = b.size {
                if !s[0].is_finite() || !s[1].is_finite() {
                    return Err("size must be finite".into());
                }
            }
            if b.x.is_some_and(|v| !v.is_finite()) || b.y.is_some_and(|v| !v.is_finite()) {
                return Err("coordinates must be finite".into());
            }
            if b.x.is_none() && b.y.is_none() && b.surface.is_none() && b.size.is_none() {
                return Err("give x/y, surface, or size".into());
            }
            Ok(CompanionCommand::Move {
                x: b.x,
                y: b.y,
                surface: b.surface,
                size: b.size,
                instant: b.instant,
            })
        }
        "/api/companion/say" => {
            let b: CompanionSayBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            let mood = match b.mood {
                Some(ref m) => {
                    Some(CompanionMood::parse(m).ok_or_else(|| format!("unknown mood {m:?}"))?)
                }
                None => None,
            };
            if b.duration.is_some_and(|d| !d.is_finite() || d <= 0.0) {
                return Err("duration must be positive".into());
            }
            Ok(CompanionCommand::Say {
                text: b.text,
                mood,
                duration: b.duration,
                speak: b.speak,
            })
        }
        "/api/companion/card" => {
            let b: CompanionCardBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::Card {
                title: b.title,
                body: b.body,
                bullets: b.bullets,
                progress: b.progress.filter(|p| p.is_finite()),
                clear: b.clear,
            })
        }
        "/api/companion/mood" => {
            let b: CompanionMoodBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            let mood = CompanionMood::parse(&b.mood)
                .ok_or_else(|| format!("unknown mood {:?}", b.mood))?;
            Ok(CompanionCommand::SetMood(mood))
        }
        "/api/companion/avatar" => {
            let b: CompanionAvatarBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::SetAvatar(b.path))
        }
        "/api/companion/avatar_rig" => {
            let val: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
            if val.get("clear").and_then(serde_json::Value::as_bool) == Some(true)
                || val.is_null()
                || val.get("rig").is_some_and(serde_json::Value::is_null)
            {
                return Ok(CompanionCommand::SetAvatarRig(None));
            }
            let rig_val = val.get("rig").cloned().unwrap_or(val);
            let rig: lumap_core::companion::AvatarRig =
                serde_json::from_value(rig_val).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::SetAvatarRig(Some(rig)))
        }
        "/api/companion/dead_zones" => parse_dead_zone_command(body),
        "/api/companion/vision" => {
            let patch: lumap_core::companion::CompanionVisionPatch =
                serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::SetVision(Box::new(patch)))
        }
        "/api/companion/surfaces" => {
            let b: CompanionSurfacePolicyBody =
                serde_json::from_str(body).map_err(|e| e.to_string())?;
            Ok(CompanionCommand::SetSurfacePolicy {
                allow: b.allow,
                block: b.block,
                clear: b.clear,
            })
        }
        _ => Err("unknown companion route".into()),
    }
}

/// Plain refusal reason when a program requests the live camera view without a recent person ask.
pub(crate) const NO_RECENT_ASK_REASON: &str = "no one has asked in the last 30 s";

/// Plain reason `/api/companion/view.png` or the MCP `companion_view` tool has no image.
pub(crate) fn companion_view_unavailable_reason(state: &super::RemoteState) -> &'static str {
    let Some(c) = state.companion.as_ref() else {
        return "the AI companion is turned off";
    };
    if c.get("enabled").and_then(serde_json::Value::as_bool) == Some(false) {
        return "the AI companion is turned off";
    }
    if c.get("vision")
        .and_then(|v| v.get("enabled"))
        .and_then(serde_json::Value::as_bool)
        == Some(false)
    {
        return "the AI companion vision feed is disabled";
    }
    let live_cam = c
        .get("vision")
        .and_then(|v| v.get("mode"))
        .and_then(serde_json::Value::as_str)
        == Some("live_camera");
    if live_cam {
        if c.get("permissions")
            .and_then(|p| p.get("allow_camera_view"))
            .and_then(serde_json::Value::as_bool)
            == Some(false)
        {
            return "live camera view is turned off";
        }
        return NO_RECENT_ASK_REASON;
    }
    "companion vision image not ready or disabled"
}

pub(super) fn companion_view_response(
    view: &Mutex<Option<Vec<u8>>>,
    state: &super::RemoteState,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let png = view.lock().ok().and_then(|g| g.clone());
    let mut response = if let Some(bytes) = png {
        let mut r = tiny_http::Response::from_data(bytes).with_status_code(200);
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", "image/png") {
            r = r.with_header(h);
        }
        r
    } else {
        let body = serde_json::json!({
            "error": companion_view_unavailable_reason(state),
        })
        .to_string();
        let mut r = tiny_http::Response::from_string(body).with_status_code(503);
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", "application/json") {
            r = r.with_header(h);
        }
        r
    };
    for (name, value) in [
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("X-Frame-Options", "DENY"),
        ("Referrer-Policy", "no-referrer"),
    ] {
        if let Ok(h) = tiny_http::Header::from_bytes(name, value) {
            response = response.with_header(h);
        }
    }
    response
}

/// A change to the ambient scene asked for by the companion's AI (`POST
/// /api/companion/ambient`, the MCP `companion_ambient_change` tool): the request is resolved
/// against the published listing, so an unclear place or piece is answered at once with its
/// candidates (409), and a refused one (a show has the room, the person has not allowed it)
/// with why (403). On success, the reply says what will be done and the op to queue.
pub(crate) fn companion_ambient_change(
    body: &serde_json::Value,
    state: &super::RemoteState,
) -> Result<(serde_json::Value, lumap_core::companion::ambient::AmbientOp), (u16, serde_json::Value)>
{
    use lumap_core::companion::ambient::{AmbientListing, AmbientRequest};
    let req: AmbientRequest = serde_json::from_value(body.clone()).map_err(|e| {
        (
            400,
            serde_json::json!({
                "error": format!("not an ambient request: {e}"),
                "ops": ["put", "remove", "replace", "move", "set", "show", "hide"],
            }),
        )
    })?;
    let listing: AmbientListing = state
        .companion_ambient
        .clone()
        .and_then(|v| serde_json::from_value(v).ok())
        .ok_or_else(|| {
            (
                503,
                serde_json::json!({ "error": "the companion is off: turn Companion Mode on first" }),
            )
        })?;
    if !listing.may_change {
        return Err((
            403,
            serde_json::json!({ "error": listing.why_not.unwrap_or_default() }),
        ));
    }
    match listing.resolve(&req) {
        Ok(op) => Ok((serde_json::json!({ "ok": true, "will": op.says() }), op)),
        Err(unclear) => Err((
            409,
            serde_json::json!({ "error": unclear.message, "candidates": unclear.candidates }),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_companion_tell, RemoteCommand};

    #[test]
    fn parse_companion_tell_trims_and_rejects_empty_bodies() {
        assert_eq!(
            parse_companion_tell(r#"{"text":"  put a globe on the shelf  "}"#),
            Ok(RemoteCommand::CompanionTell(
                "put a globe on the shelf".into()
            ))
        );
        assert_eq!(
            parse_companion_tell(r#"{"text":" yes ","question":7}"#),
            Ok(RemoteCommand::CompanionAnswer {
                question: 7,
                text: "yes".into()
            })
        );
        assert!(
            parse_companion_tell(r#"{"text":"yes","question":"the last"}"#).is_err(),
            "a question it cannot read is not a yes to whatever waits"
        );
        assert!(parse_companion_tell(r#"{"text":"   "}"#).is_err());
        assert!(parse_companion_tell(r#"{"other":"x"}"#).is_err());
    }

    #[test]
    fn parse_companion_tell_caps_at_2000_chars() {
        let long = "a".repeat(2500);
        let body = format!(r#"{{"text":"{long}"}}"#);
        let expected = "a".repeat(2000);
        assert_eq!(
            parse_companion_tell(&body),
            Ok(RemoteCommand::CompanionTell(expected))
        );
    }

    #[test]
    fn companion_view_response_reports_no_recent_ask_and_refusal_reasons() {
        use super::{
            companion_view_response, companion_view_unavailable_reason, NO_RECENT_ASK_REASON,
        };
        use crate::web::RemoteState;
        use std::io::Read;
        use std::sync::Mutex;

        let off = RemoteState::default();
        assert_eq!(
            companion_view_unavailable_reason(&off),
            "the AI companion is turned off"
        );
        let vision_off = RemoteState {
            companion: Some(serde_json::json!({
                "enabled": true,
                "vision": { "enabled": false, "mode": "live_camera" },
                "permissions": { "allow_camera_view": true }
            })),
            ..RemoteState::default()
        };
        assert_eq!(
            companion_view_unavailable_reason(&vision_off),
            "the AI companion vision feed is disabled"
        );
        let cam_off = RemoteState {
            companion: Some(serde_json::json!({
                "enabled": true,
                "vision": { "enabled": true, "mode": "live_camera" },
                "permissions": { "allow_camera_view": false }
            })),
            ..RemoteState::default()
        };
        assert_eq!(
            companion_view_unavailable_reason(&cam_off),
            "live camera view is turned off"
        );
        let live_no_ask = RemoteState {
            companion: Some(serde_json::json!({
                "enabled": true,
                "vision": { "enabled": true, "mode": "live_camera" },
                "permissions": { "allow_camera_view": true }
            })),
            ..RemoteState::default()
        };
        assert_eq!(
            companion_view_unavailable_reason(&live_no_ask),
            NO_RECENT_ASK_REASON
        );
        let resp = companion_view_response(&Mutex::new(None), &live_no_ask);
        assert_eq!(resp.status_code().0, 503);
        let mut body = String::new();
        let _ = resp.into_reader().read_to_string(&mut body);
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        assert_eq!(parsed["error"], NO_RECENT_ASK_REASON);
        let sim = RemoteState {
            companion: Some(serde_json::json!({
                "enabled": true,
                "vision": { "enabled": true, "mode": "simulated_wall" }
            })),
            ..RemoteState::default()
        };
        assert_eq!(
            companion_view_unavailable_reason(&sim),
            "companion vision image not ready or disabled"
        );
    }
}
