use super::{
    batch7_routes, send_http_text_opt, unix_secs, RemoteCommand, RemoteServer, RequestMeta, Served,
};
use serde::Deserialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// How long the companion's picture may be given out after it was published. Only a frame of
/// the app takes it down, and a sleeping app draws none, so the server ends it by itself.
const VIEW_LASTS_SECS: u64 = 30;

/// What a program is told when there is no picture to give.
pub(crate) const NO_VIEW: &str = "No picture to give: nobody has asked the companion anything in \
     the last 30 seconds, or its view is off in lumap. Ask the companion something, then try again.";

/// What a request that a followed link could have made is told.
pub(super) const HEADER_NEEDED: &str = "Send the token in a header: Authorization: Bearer \
     <token>. A followed link and a picture on a page cannot, so they are refused here.";

/// At most this many companion view image responses may stream concurrently on their own threads.
const MAX_VIEW_RESPONSES: usize = 16;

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

/// Empties `slot` when its picture's end has come at `now` (Unix seconds).
fn drop_ended_view(slot: &mut Option<Vec<u8>>, ends: &AtomicU64, now: u64) {
    let left = ends.load(Ordering::Acquire).saturating_sub(now);
    // More left than a picture ever has (a second over, for one published just after `now` was
    // read): the computer's clock was set back.
    if left == 0 || left > VIEW_LASTS_SECS + 1 {
        *slot = None;
    }
}

/// Empties the slot when its picture's end has come, whether or not anybody asks for it: called
/// from the server's own loop, so a picture of the room is not kept in memory while lumap is idle.
pub(super) fn empty_ended_view(served: &Served<'_>) {
    if let Ok(mut slot) = served.view.lock() {
        drop_ended_view(&mut slot, served.view_ends, unix_secs());
    }
}

/// The picture that may be given out at `now` (Unix seconds). One past its end is dropped here,
/// whichever door asked, whether or not the app draws a frame.
pub(crate) fn view_still_given(
    view: &Mutex<Option<Vec<u8>>>,
    ends: &AtomicU64,
    now: u64,
) -> Option<Vec<u8>> {
    let mut slot = view.lock().ok()?;
    drop_ended_view(&mut slot, ends, now);
    slot.clone()
}

/// True for a read of the companion's events or its picture that a link followed from
/// another site could have made: the session cookie comes with it (`SameSite=Lax`, see
/// [`super::RemoteAuth::session_cookie_for`]) and a header of its own does not. Both leave a mark
/// (lumap believes an outside AI listens, a picture is drawn), so both want a header: the token
/// in one, as a program sends it, or the page's `X-Lumap-Client`.
pub(super) fn a_link_could_have_asked(meta: &RequestMeta) -> bool {
    let guarded = matches!(
        meta.path(),
        "/api/companion/events" | "/api/companion/view.png"
    );
    meta.method == "GET"
        && guarded
        && !meta.headers.iter().any(|(name, value)| {
            if name.eq_ignore_ascii_case("X-Lumap-Client") {
                return !value.trim().is_empty();
            }
            // A browser sends `Authorization: Basic` for a link with a name in its address, so
            // only a token counts.
            !name.eq_ignore_ascii_case("Cookie")
                && batch7_routes::token_from_header(name, value)
                    .iter()
                    .any(|token| !token.trim().is_empty())
        })
}

/// Answers `GET /api/companion/view.png` from a thread of its own, and wakes the app: it may be
/// asleep, and only a frame of it draws the next picture.
pub(super) fn serve_view(request: tiny_http::Request, served: &Served<'_>) {
    served.view_req.store(unix_secs().max(1), Ordering::Relaxed);
    served.wake.notify();
    let response =
        companion_view_response(view_still_given(served.view, served.view_ends, unix_secs()));
    if served.view_responses.fetch_add(1, Ordering::SeqCst) >= MAX_VIEW_RESPONSES {
        served.view_responses.fetch_sub(1, Ordering::SeqCst);
        send_http_text_opt(
            request,
            503,
            "application/json",
            r#"{"error":"too many companion view requests"}"#.into(),
            None,
            true,
        );
        return;
    }
    let count = Arc::clone(served.view_responses);
    if std::thread::Builder::new()
        .name("lumap-remote-view".into())
        .spawn(move || {
            let _ = request.respond(response);
            count.fetch_sub(1, Ordering::SeqCst);
        })
        .is_err()
    {
        served.view_responses.fetch_sub(1, Ordering::SeqCst);
    }
}

fn companion_view_response(png: Option<Vec<u8>>) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let mut response = if let Some(bytes) = png {
        let mut r = tiny_http::Response::from_data(bytes).with_status_code(200);
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", "image/png") {
            r = r.with_header(h);
        }
        r
    } else {
        let why = serde_json::json!({ "error": NO_VIEW }).to_string();
        let mut r = tiny_http::Response::from_string(why).with_status_code(503);
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", "application/json") {
            r = r.with_header(h);
        }
        r
    };
    if let Ok(h) = tiny_http::Header::from_bytes("Cache-Control", "no-store") {
        response = response.with_header(h);
    }
    response
}

impl RemoteServer {
    /// Publishes the latest PNG frame served on `GET /api/companion/view.png`, for the next
    /// 30 seconds; `None` takes it down.
    pub fn publish_companion_view(&self, png: Option<Vec<u8>>) {
        if let Ok(mut v) = self.companion_view_png.lock() {
            let ends = png.as_ref().map_or(0, |_| unix_secs() + VIEW_LASTS_SECS);
            self.companion_view_ends.store(ends, Ordering::Release);
            *v = png;
        }
    }

    /// Returns the shared buffer storing `GET /api/companion/view.png` bytes for background workers.
    /// What is put in it may be given out for 30 seconds from this call, so ask for it anew for
    /// each picture. A picture already past its end is dropped, not given longer.
    #[must_use]
    pub fn view_png_target(&self) -> Arc<Mutex<Option<Vec<u8>>>> {
        if let Ok(mut slot) = self.companion_view_png.lock() {
            let now = unix_secs();
            drop_ended_view(&mut slot, &self.companion_view_ends, now);
            self.companion_view_ends
                .store(now + VIEW_LASTS_SECS, Ordering::Release);
        }
        Arc::clone(&self.companion_view_png)
    }

    /// True if an external client fetched `/api/companion/view.png` within `within_secs`.
    #[must_use]
    pub fn recent_view_request(&self, within_secs: u64) -> bool {
        let last = self.last_view_request.load(Ordering::Relaxed);
        last > 0 && unix_secs().saturating_sub(last) <= within_secs
    }

    /// True if a client read the companion's event feed (`GET /api/companion/events` or the
    /// MCP `companion_events` tool) within `within_secs`: an outside AI is listening.
    #[must_use]
    pub fn recent_events_read(&self, within_secs: u64) -> bool {
        let last = self.last_events_read.load(Ordering::Relaxed);
        last > 0 && unix_secs().saturating_sub(last) <= within_secs
    }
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
}
