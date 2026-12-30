//! HTTP request parser and command router for the phone web remote.

use super::assistant::{assistant_reply, parse_approve, parse_ask_prompt};
use super::companion::{
    companion_events_reply, companion_json_reply, parse_companion_command, parse_companion_tell,
};
use super::roles::RemoteRole;
use super::types::{
    MemoryPinAddBody, MemoryPinDismissBody, PhonePointerBody, SaveAtmosphereBody,
    WallItemActionBody,
};
use super::wire::wire_state_for_caller;
use super::{
    static_asset, BackBody, CueBody, GameInputBody, LightBody, NotifyBody, ParamBody,
    RemoteCommand, RemoteState, RoomEdgeBody, StylePackBody, FORBIDDEN,
};
use lumap_core::params::{ParamAddress, ParamPatch};
/// Combined single-parse HTTP outcome and produced commands for a Phone Remote request.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedWebRequest {
    /// HTTP status code.
    pub status: u16,
    /// Response MIME type.
    pub mime: &'static str,
    /// Serialized HTTP response body.
    pub body: String,
    /// Validated domain commands emitted on HTTP 200 OK.
    pub commands: Vec<RemoteCommand>,
}

/// Parses a request once into both its HTTP reply and any validated [`RemoteCommand`]s, as
/// the full role (see [`parse_request_as`]).
pub fn parse_request(method: &str, url: &str, body: &str, state: &RemoteState) -> ParsedWebRequest {
    parse_request_as(RemoteRole::Full, method, url, body, state)
}

/// Parses a request made with `role`'s token and an optional in-memory seat code/number.
pub fn parse_request_as(
    role: RemoteRole,
    method: &str,
    url: &str,
    body: &str,
    state: &RemoteState,
) -> ParsedWebRequest {
    parse_request_with_seat(role, None, None, method, url, body, state)
}

/// Same as [`parse_request_as`], carrying the caller's optional cookie `seat_id` and resolved
/// 1-based `caller_seat` for multi-phone game pads and scoped private hands.
pub(super) fn parse_request_with_seat(
    role: RemoteRole,
    seat_id: Option<&str>,
    caller_seat: Option<u8>,
    method: &str,
    url: &str,
    body: &str,
    state: &RemoteState,
) -> ParsedWebRequest {
    parse_request_with_context(
        role,
        seat_id,
        caller_seat,
        None,
        None,
        method,
        url,
        body,
        state,
    )
}

/// Full live request context carrying optional caller phone id and shared key-rate limiter.
#[allow(clippy::too_many_arguments)]
pub(super) fn parse_request_with_context(
    role: RemoteRole,
    seat_id: Option<&str>,
    caller_seat: Option<u8>,
    phone_id: Option<&str>,
    key_limiter: Option<&std::sync::Mutex<lumap_core::couch_input::KeyRateLimiter>>,
    method: &str,
    url: &str,
    body: &str,
    state: &RemoteState,
) -> ParsedWebRequest {
    let reply = |status: u16, mime: &'static str, body: String| ParsedWebRequest {
        status,
        mime,
        body,
        commands: Vec::new(),
    };
    let path = url.split('?').next().unwrap_or("");
    if method == "GET" {
        if let Some((mime, text)) = static_asset(path) {
            return reply(200, mime, text.to_string());
        }
        if !role.may_read(path) {
            return reply(403, "application/json", FORBIDDEN.into());
        }
    }
    let parsed = parse_routes(
        role,
        seat_id,
        caller_seat,
        phone_id,
        key_limiter,
        method,
        url,
        body,
        state,
    );
    role.finish_parsed(phone_id, parsed)
}

/// Guards `/game/pause` and `/game/resume` so only seated players or the owner (`Full`) may
/// pause/resume, substituting the server-verified cookie `seat_id` so guests cannot spoof seats.
fn game_pause_request(
    role: RemoteRole,
    seat_id: Option<&str>,
    caller_seat: Option<u8>,
    address: &str,
    released: bool,
) -> ParsedWebRequest {
    let reply = |status: u16, body: String| ParsedWebRequest {
        status,
        mime: "application/json",
        body,
        commands: Vec::new(),
    };
    if !role.plays() {
        return reply(403, FORBIDDEN.into());
    }
    let value = if released && role == RemoteRole::Full {
        lumap_core::params::ParamValue::Bool(false)
    } else if let (Some(_), Some(sid)) = (caller_seat, seat_id) {
        lumap_core::params::ParamValue::Text(sid.to_string())
    } else if role == RemoteRole::Full {
        lumap_core::params::ParamValue::Bool(true)
    } else {
        return reply(
            403,
            r#"{"error":"Press Play to take a seat first."}"#.into(),
        );
    };
    match ParamAddress::parse(address) {
        Ok(addr) => ParsedWebRequest {
            status: 200,
            mime: "application/json",
            body: "{\"ok\":true}".into(),
            commands: vec![RemoteCommand::Param(ParamPatch {
                address: addr,
                value,
            })],
        },
        Err(e) => reply(400, format!("{{\"error\":{:?}}}", e.to_string())),
    }
}

/// Every API route: the reply, and the commands it would send, before anyone asks whether
/// the role may send them.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn parse_routes(
    role: RemoteRole,
    seat_id: Option<&str>,
    caller_seat: Option<u8>,
    phone_id: Option<&str>,
    key_limiter: Option<&std::sync::Mutex<lumap_core::couch_input::KeyRateLimiter>>,
    method: &str,
    url: &str,
    body: &str,
    state: &RemoteState,
) -> ParsedWebRequest {
    let ok = |commands: Vec<RemoteCommand>| ParsedWebRequest {
        status: 200,
        mime: "application/json",
        body: "{\"ok\":true}".into(),
        commands,
    };
    let reply = |status: u16, mime: &'static str, body: String| ParsedWebRequest {
        status,
        mime,
        body,
        commands: Vec::new(),
    };
    let path = url.split('?').next().unwrap_or("");
    match (method, path) {
        ("GET", "/api/state") => reply(
            200,
            "application/json",
            wire_state_for_caller(state, role, caller_seat, phone_id.is_some()).to_string(),
        ),
        ("POST", "/api/param") => match serde_json::from_str::<ParamBody>(body) {
            Ok(b) if lumap_core::project::owner_only_address(&b.address) => reply(
                403,
                "application/json",
                serde_json::json!({ "error": lumap_core::project::owner_only_refusal(&b.address) })
                    .to_string(),
            ),
            Ok(b) => {
                if b.address == "/game/pause" || b.address == "/game/resume" {
                    return game_pause_request(
                        role,
                        seat_id,
                        caller_seat,
                        &b.address,
                        b.value.as_bool() == Some(false),
                    );
                }
                if b.address == "/game/difficulty"
                    && super::game_seat::difficulty_blocked_while_running(role, caller_seat, state)
                {
                    return reply(403, "application/json", FORBIDDEN.into());
                }
                match ParamAddress::parse(&b.address) {
                    Ok(address) => ok(vec![RemoteCommand::Param(ParamPatch {
                        address,
                        value: b.value,
                    })]),
                    Err(e) => reply(
                        400,
                        "application/json",
                        format!("{{\"error\":{:?}}}", e.to_string()),
                    ),
                }
            }
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/cue/go") => {
            match serde_json::from_str::<CueBody>(if body.trim().is_empty() { "{}" } else { body })
            {
                Ok(b) => ok(vec![b.go()]),
                Err(e) => reply(
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", e.to_string()),
                ),
            }
        }
        ("POST", "/api/cue/back") => match serde_json::from_str::<BackBody>(body) {
            Ok(b) => ok(vec![RemoteCommand::CueExpect {
                back: true,
                expect: b.expect,
                skips: false,
            }]),
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/last-night/noted") => {
            match ParamAddress::parse(super::wire::LAST_NIGHT_NOTED_PARAM) {
                Ok(address) => ok(vec![RemoteCommand::Param(ParamPatch {
                    address,
                    value: lumap_core::params::ParamValue::Bool(true),
                })]),
                Err(e) => reply(
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", e.to_string()),
                ),
            }
        }
        ("POST", "/api/tool/take-off") => {
            match ParamAddress::parse(super::wire::TAKE_OFF_TOOL_PARAM) {
                Ok(address) => ok(vec![RemoteCommand::Param(ParamPatch {
                    address,
                    value: lumap_core::params::ParamValue::Bool(true),
                })]),
                Err(e) => reply(
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", e.to_string()),
                ),
            }
        }
        ("POST", "/api/cue/stop") => ok(vec![RemoteCommand::CueStop]),
        ("POST", "/api/put-back") => ok(vec![RemoteCommand::PutBack]),
        ("POST", "/remote/assistant/stop") => ok(vec![RemoteCommand::AssistantStop]),
        ("POST", "/remote/assistant/undo") => ok(vec![RemoteCommand::AssistantUndo]),
        ("POST", "/api/notify") => match serde_json::from_str::<NotifyBody>(body) {
            Ok(n) if n.valid() => ok(vec![RemoteCommand::Notify {
                topic: n.topic,
                title: n.title,
                body: n.body,
                color: n.color,
                written: n.written,
            }]),
            Ok(_) => reply(
                400,
                "application/json",
                r#"{"error":"give at least topic, title, or body"}"#.into(),
            ),
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("GET", "/api/companion") => {
            let (s, m, t) = companion_json_reply(
                state.companion.as_ref(),
                &serde_json::json!({
                    "protocol": lumap_core::companion::PROTOCOL_VERSION,
                    "enabled": false
                }),
            );
            reply(s, m, t)
        }
        ("GET", "/api/companion/zones") => {
            let (s, m, t) = companion_json_reply(
                state.companion_zones.as_ref(),
                &serde_json::json!({
                    "protocol": lumap_core::companion::PROTOCOL_VERSION,
                    "surfaces": [],
                    "dead_zones": [],
                    "safe_spots": []
                }),
            );
            reply(s, m, t)
        }
        ("GET", "/api/companion/ambient") => {
            let (s, m, t) = companion_json_reply(
                state.companion_ambient.as_ref(),
                &serde_json::json!({
                    "protocol": lumap_core::companion::PROTOCOL_VERSION,
                    "may_change": false,
                    "why_not": "the companion is off",
                    "surfaces": [],
                    "pieces": [],
                    "can_put": []
                }),
            );
            reply(s, m, t)
        }
        ("POST", "/api/companion/ambient") => {
            let parsed = serde_json::from_str::<serde_json::Value>(body)
                .map_err(|e| (400, serde_json::json!({ "error": e.to_string() })))
                .and_then(|v| super::companion_ambient_change(&v, state));
            match parsed {
                Ok((answer, op)) => ParsedWebRequest {
                    status: 200,
                    mime: "application/json",
                    body: answer.to_string(),
                    commands: vec![RemoteCommand::CompanionAmbient(op)],
                },
                Err((status, answer)) => reply(status, "application/json", answer.to_string()),
            }
        }
        ("GET", "/api/companion/events") => {
            let (s, m, t) = companion_events_reply(
                state.companion_events.as_ref(),
                url.split_once('?').map(|(_, q)| q),
            );
            reply(s, m, t)
        }
        (
            "POST",
            p @ ("/api/companion/move"
            | "/api/companion/say"
            | "/api/companion/card"
            | "/api/companion/mood"
            | "/api/companion/avatar"
            | "/api/companion/avatar_rig"
            | "/api/companion/dead_zones"
            | "/api/companion/vision"
            | "/api/companion/surfaces"),
        ) => match parse_companion_command(p, body) {
            Ok(cmd) => ok(vec![RemoteCommand::Companion(cmd)]),
            Err(e) => reply(400, "application/json", format!("{{\"error\":{e:?}}}")),
        },
        ("POST", "/api/companion/tell") => match parse_companion_tell(body) {
            Ok(command) => ok(vec![command]),
            Err(e) => reply(400, "application/json", format!("{{\"error\":{e:?}}}")),
        },
        ("POST", "/api/companion/hush") => ok(vec![RemoteCommand::CompanionHush]),
        ("POST", "/api/ambient/focus") => {
            let enabled = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| v.get("enabled").and_then(serde_json::Value::as_bool))
                .unwrap_or(true);
            ok(vec![RemoteCommand::SetFocus(enabled)])
        }
        ("POST", "/api/ambient/atmospheres/recall") => {
            let id = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| {
                    v.get("id")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_default();
            if id.trim().is_empty() {
                reply(
                    400,
                    "application/json",
                    r#"{"error":"give atmosphere id"}"#.into(),
                )
            } else {
                ok(vec![RemoteCommand::RecallAtmosphere(id)])
            }
        }
        ("POST", "/api/ambient/atmospheres/save") => {
            match serde_json::from_str::<SaveAtmosphereBody>(body) {
                Ok(b) => {
                    let name: String = b.name.trim().chars().take(80).collect();
                    if name.is_empty() {
                        reply(
                            400,
                            "application/json",
                            r#"{"error":"give atmosphere name"}"#.into(),
                        )
                    } else {
                        ok(vec![RemoteCommand::SaveAtmosphere { name }])
                    }
                }
                Err(e) => reply(
                    400,
                    "application/json",
                    format!("{{\"error\":{:?}}}", e.to_string()),
                ),
            }
        }
        ("POST", "/api/pointer/phone") => match serde_json::from_str::<PhonePointerBody>(body) {
            Ok(b) => {
                let game_on = state.game.as_ref().is_some_and(|g| g.active);
                let owner = b.owner(role, phone_id, seat_id);
                match owner.filter(|_| role.runs_the_room() || game_on) {
                    None => reply(403, "application/json", FORBIDDEN.into()),
                    Some(owner) => match b.into_input(owner) {
                        Ok(input) => ok(vec![RemoteCommand::PhonePointer(input)]),
                        Err(why) => {
                            reply(400, "application/json", format!("{{\"error\":{why:?}}}"))
                        }
                    },
                }
            }
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/wall/item/action") => match serde_json::from_str::<WallItemActionBody>(body)
        {
            Ok(b) => match b.into_action() {
                Ok(action) => ok(vec![RemoteCommand::WallItemAction(action)]),
                Err(why) => reply(400, "application/json", format!("{{\"error\":{why:?}}}")),
            },
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("GET" | "POST", "/api/cast" | "/api/cast/pin" | "/api/cast/undo" | "/api/cast/rules") => {
            let (mut res, act) =
                super::cast::handle_cast_json_route(role, method, path, body, &state.cast_rules);
            if let Some(a) = act {
                res.commands.push(RemoteCommand::Cast(a));
            }
            res
        }
        ("POST", "/api/game/input") => match serde_json::from_str::<GameInputBody>(body) {
            Ok(g) => match g.validate() {
                Ok(()) => {
                    if g.restart
                        && super::game_seat::difficulty_blocked_while_running(
                            role,
                            caller_seat,
                            state,
                        )
                    {
                        return reply(403, "application/json", FORBIDDEN.into());
                    }
                    ok(vec![RemoteCommand::GameInput {
                        steer: g.steer.map(|s| s.clamp(-1.0, 1.0)),
                        pointer_x: g.pointer_x.map(|p| p.clamp(0.0, 1.0)),
                        launch: g.launch,
                        restart: g.restart,
                        steer_y: g.steer_y.map(|s| s.clamp(-1.0, 1.0)),
                        pointer_y: g.pointer_y.map(|p| p.clamp(0.0, 1.0)),
                        seat_id: seat_id.map(str::to_string),
                        seq: g.seq,
                        heartbeat: g.heartbeat,
                        is_full: role == RemoteRole::Full,
                    }])
                }
                Err(e) => reply(400, "application/json", format!("{{\"error\":{e:?}}}")),
            },
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/light") => match serde_json::from_str::<LightBody>(body) {
            Ok(b) if b.lux.is_finite() && b.lux >= 0.0 => {
                ok(vec![RemoteCommand::RoomLightLux(b.lux)])
            }
            Ok(_) => reply(
                400,
                "application/json",
                r#"{"error":"lux must be a finite number >= 0"}"#.into(),
            ),
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/room/edge") => match serde_json::from_str::<RoomEdgeBody>(body) {
            Ok(b) => ok(vec![RemoteCommand::RoomEdge {
                projector: b.projector,
                id: b.id,
                on: b.on,
            }]),
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/ambient/style_pack") => match serde_json::from_str::<StylePackBody>(body) {
            Ok(b) => match b.resolve() {
                Ok(pack) => ok(vec![RemoteCommand::AmbientStylePack(pack)]),
                Err(why) => reply(400, "application/json", format!("{{\"error\":{why:?}}}")),
            },
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", p @ ("/api/widget/tile" | "/api/widget/habit" | "/api/widget/message")) => {
            let made = match p {
                "/api/widget/tile" => super::widget_routes::tile(body, state),
                "/api/widget/habit" => super::widget_routes::habit(body, state),
                _ => super::widget_routes::message(body, state),
            };
            match made {
                Ok(commands) => ok(commands),
                Err(why) => reply(400, "application/json", format!("{{\"error\":{why:?}}}")),
            }
        }
        ("GET", "/api/pins") => {
            let (s, m, t) = companion_json_reply(
                state.memory_pins.as_ref(),
                &serde_json::json!({
                    "hide_during_show": true,
                    "active_zones": [],
                    "pins": []
                }),
            );
            reply(s, m, t)
        }
        ("POST", "/api/pins") => match serde_json::from_str::<MemoryPinAddBody>(body) {
            Ok(b) if !b.text.trim().is_empty() => ok(vec![RemoteCommand::MemoryPinAdd {
                surface: b.surface,
                text: b.text,
                zone: b.zone,
                timer_minutes: b.timer_minutes,
            }]),
            Ok(_) => reply(
                400,
                "application/json",
                r#"{"error":"give pin text"}"#.into(),
            ),
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("POST", "/api/pins/dismiss") => match serde_json::from_str::<MemoryPinDismissBody>(body) {
            Ok(b) if !b.id.trim().is_empty() => {
                ok(vec![RemoteCommand::MemoryPinDismiss { id: b.id }])
            }
            Ok(_) => reply(400, "application/json", r#"{"error":"give pin id"}"#.into()),
            Err(e) => reply(
                400,
                "application/json",
                format!("{{\"error\":{:?}}}", e.to_string()),
            ),
        },
        ("GET", "/remote/assistant") => {
            let (s, m, t) = assistant_reply(
                state.assistant.as_ref(),
                url.split_once('?').map(|(_, q)| q),
            );
            reply(s, m, t)
        }
        ("POST", "/remote/ask") => match parse_ask_prompt(body) {
            Ok(prompt) => ok(vec![RemoteCommand::AssistantAsk(prompt)]),
            Err(why) => reply(400, "application/json", format!("{{\"error\":{why:?}}}")),
        },
        ("POST", "/remote/assistant/approve") => match parse_approve(body) {
            Ok((id, allow)) => ok(vec![RemoteCommand::AssistantApprove { id, allow }]),
            Err(why) => reply(400, "application/json", format!("{{\"error\":{why:?}}}")),
        },
        _ => {
            if let Some(res) =
                super::window_remote::parse_window_route(role, phone_id, method, url, body, state)
            {
                res
            } else if let Some(res) =
                super::panel_routes::parse_panel_route(role, method, path, body, state, caller_seat)
            {
                res
            } else if let Some(res) = super::device_routes::parse_device_route(
                role,
                phone_id.or(seat_id),
                method,
                path,
                body,
                state,
                key_limiter,
            ) {
                res
            } else {
                reply(404, "text/plain", "not found".into())
            }
        }
    }
}

/// Extracts an optional phone tap action `id` from `X-Lumap-Action-Id` or the JSON body.
/// Routes whose domain payload already uses `"id"` (`/api/cue/go`, `/api/room/edge`,
/// `/remote/assistant/approve`) read `"action_id"` from JSON so domain IDs are never confused
/// with tap tracking IDs.
#[must_use]
pub fn extract_action_id(path: &str, body: &str, header_id: Option<&str>) -> Option<String> {
    if let Some(id) = header_id.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(id.to_string());
    }
    if !body.trim_start().starts_with('{') {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(body).ok()?;
    if let Some(id) = val
        .get("action_id")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(id.to_string());
    }
    if matches!(
        path,
        "/api/cue/go"
            | "/api/cue/back"
            | "/api/room/edge"
            | "/remote/assistant/approve"
            | "/api/pins/dismiss"
            | "/api/ambient/atmospheres/recall"
            | "/api/wall/item/action"
            | "/api/pointer/phone"
            | "/api/cast"
            | "/api/cast/pin"
            | "/api/cast/rules"
    ) {
        return None;
    }
    val.get("id")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Parses a request into an HTTP status, mime type, and body. Pure, so the routing is unit-tested.
pub fn route(
    method: &str,
    url: &str,
    body: &str,
    state: &RemoteState,
) -> (u16, &'static str, String) {
    let parsed = parse_request(method, url, body, state);
    (parsed.status, parsed.mime, parsed.body)
}

/// Commands a request produces (only for accepted POSTs).
pub fn commands(method: &str, url: &str, body: &str) -> Vec<RemoteCommand> {
    let parsed = parse_request(method, url, body, &RemoteState::default());
    if parsed.status == 200 {
        parsed.commands
    } else {
        Vec::new()
    }
}

pub fn post_same_origin(method: &str, origin: Option<&str>, host: Option<&str>) -> bool {
    if method != "POST" {
        return true;
    }
    match origin {
        None => true,
        Some(o) => {
            let o_host = o.split_once("://").map_or(o, |(_, rest)| rest);
            host.is_some_and(|h| o_host.trim_end_matches('/').eq_ignore_ascii_case(h.trim()))
        }
    }
}

pub(super) fn post_body_limit(path: &str) -> usize {
    match path {
        "/api/pair" | "/api/phones/invite/redeem" | "/api/phones/pending" => 1024,
        "/api/cue/go"
        | "/api/cue/back"
        | "/api/cue/stop"
        | "/api/put-back"
        | "/api/param"
        | "/api/light"
        | "/api/room/edge"
        | "/api/ambient/focus"
        | "/api/ambient/style_pack"
        | "/api/ambient/atmospheres/recall"
        | "/api/ambient/atmospheres/save"
        | "/api/game/input"
        | "/api/game/join"
        | "/api/pointer/phone"
        | "/api/pins/dismiss"
        | "/api/second-screen/clear"
        | "/api/second-screen/privacy"
        | "/api/pocket/pull"
        | "/remote/assistant/stop"
        | "/remote/assistant/undo"
        | "/remote/assistant/approve"
        | "/api/phones/rename"
        | "/api/phones/remove"
        | "/api/phones/party-over"
        | "/api/room/palette" => 4096,
        _ => 64 * 1024,
    }
}

/// Whether a POST may change the show. It must be JSON and, when the browser names where it
/// came from, come from this page. A web page on another site can send a "simple"
/// cross-origin POST (`text/plain`, no preflight); requiring `application/json` makes the
/// browser ask first, and this server never says yes, while the Origin check catches the rest.
/// GETs only read and pass.
pub fn post_allowed(
    method: &str,
    content_type: Option<&str>,
    origin: Option<&str>,
    host: Option<&str>,
) -> bool {
    if method != "POST" {
        return true;
    }
    let json = content_type.is_some_and(|c| {
        c.split(';')
            .next()
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("application/json"))
    });
    json && post_same_origin(method, origin, host)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pin_routes_parse_add_and_dismiss_and_keep_domain_id_separate_from_action_id() {
        let st = RemoteState {
            memory_pins: Some(serde_json::json!({
                "surfaces": ["door"],
                "pins": [{ "pin": { "id": "keys", "text": "Keys" } }]
            })),
            ..RemoteState::default()
        };
        let get = parse_request("GET", "/api/pins", "", &st);
        assert_eq!(get.status, 200);
        assert!(get.body.contains("Keys"));

        let add = parse_request(
            "POST",
            "/api/pins",
            r#"{"surface":"door","text":"Take umbrella","timer_minutes":10}"#,
            &st,
        );
        assert_eq!(add.status, 200);
        assert_eq!(
            add.commands,
            vec![RemoteCommand::MemoryPinAdd {
                surface: "door".into(),
                text: "Take umbrella".into(),
                zone: None,
                timer_minutes: Some(10),
            }]
        );

        let dismiss = parse_request(
            "POST",
            "/api/pins/dismiss",
            r#"{"id":"keys","action_id":"tap-9"}"#,
            &st,
        );
        assert_eq!(dismiss.status, 200);
        assert_eq!(
            dismiss.commands,
            vec![RemoteCommand::MemoryPinDismiss { id: "keys".into() }]
        );
        assert_eq!(
            extract_action_id("/api/pins/dismiss", r#"{"id":"keys"}"#, None),
            None
        );
        assert_eq!(
            extract_action_id(
                "/api/pins/dismiss",
                r#"{"id":"keys","action_id":"tap-9"}"#,
                None
            ),
            Some("tap-9".into())
        );
    }

    #[test]
    fn phone_pointer_and_wall_item_routes_validate_and_enforce_roles() {
        let mut st = RemoteState::default();
        let ptr_body =
            r#"{"client_id":"phone-a","seq":7,"mode":"gyro","dx":0.04,"dy":-0.02,"active":true}"#;
        let full = parse_request_as(
            RemoteRole::Full,
            "POST",
            "/api/pointer/phone",
            ptr_body,
            &st,
        );
        assert_eq!(full.status, 200);
        assert!(matches!(
            full.commands.as_slice(),
            [RemoteCommand::PhonePointer(p)] if p.seq == 7 && p.active
        ));

        // Guest cannot steer outside Game Mode, and can only steer (not menu/grab) when Game Mode is active.
        let guest_off = parse_request_as(
            RemoteRole::Guest,
            "POST",
            "/api/pointer/phone",
            ptr_body,
            &st,
        );
        assert_eq!(guest_off.status, 403);

        st.game = Some(super::super::RemoteGame {
            active: true,
            ..Default::default()
        });
        let as_seat = |seat: &str, body: &str| {
            parse_request_with_seat(
                RemoteRole::Guest,
                Some(seat),
                Some(1),
                "POST",
                "/api/pointer/phone",
                body,
                &st,
            )
        };
        let guest_on = as_seat("seat-one", ptr_body);
        assert_eq!(guest_on.status, 200);
        let guest_menu = as_seat(
            "seat-one",
            r#"{"client_id":"phone-a","seq":8,"mode":"touchpad","action":"menu"}"#,
        );
        assert_eq!(guest_menu.status, 403);

        let bad_ptr = parse_request("POST", "/api/pointer/phone", r#"{"client_id":""}"#, &st);
        assert_eq!(bad_ptr.status, 400);
    }

    #[test]
    fn a_player_cannot_press_wall_buttons_or_steer_another_phones_pointer() {
        let st = RemoteState {
            game: Some(super::super::RemoteGame {
                active: true,
                ..Default::default()
            }),
            ..RemoteState::default()
        };
        let press =
            r#"{"client_id":"x","seq":1,"abs_x":0.3,"abs_y":0.4,"active":true,"action":"select"}"#;
        for role in [RemoteRole::Guest, RemoteRole::Game] {
            let res = parse_request_with_seat(
                role,
                Some("seat-two"),
                Some(2),
                "POST",
                "/api/pointer/phone",
                press,
                &st,
            );
            assert_eq!(res.status, 403, "{role:?} pressed a wall button");
        }
        // A packet naming someone else's tag still moves only the caller's own pointer.
        let steal = r#"{"client_id":"phone-a","seq":18446744073709551615,"active":true}"#;
        let res = parse_request_with_seat(
            RemoteRole::Guest,
            Some("seat-two"),
            Some(2),
            "POST",
            "/api/pointer/phone",
            steal,
            &st,
        );
        assert_eq!(res.status, 200, "{}", res.body);
        assert!(matches!(
            res.commands.as_slice(),
            [RemoteCommand::PhonePointer(p)] if p.owner == "seat:seat-two"
        ));
        // A player with neither a seat nor a remembered phone has no pointer to move.
        let anon = parse_request_as(RemoteRole::Guest, "POST", "/api/pointer/phone", steal, &st);
        assert_eq!(anon.status, 403);
    }

    #[test]
    fn wall_item_action_and_save_atmosphere_routes_enforce_roles() {
        let st = RemoteState::default();
        let wall_act = parse_request_as(
            RemoteRole::Room,
            "POST",
            "/api/wall/item/action",
            r#"{"kind":"piece","id":"clock","action":"move_wall","surface":"desk","action_id":"tap-11"}"#,
            &st,
        );
        assert_eq!(wall_act.status, 200);
        assert_eq!(
            extract_action_id(
                "/api/wall/item/action",
                r#"{"kind":"piece","id":"clock","action":"hide"}"#,
                None
            ),
            None
        );
        assert_eq!(
            extract_action_id(
                "/api/wall/item/action",
                r#"{"kind":"piece","id":"clock","action":"hide","action_id":"tap-11"}"#,
                None
            ),
            Some("tap-11".into())
        );

        let guest_wall = parse_request_as(
            RemoteRole::Guest,
            "POST",
            "/api/wall/item/action",
            r#"{"kind":"piece","id":"clock","action":"hide"}"#,
            &st,
        );
        assert_eq!(guest_wall.status, 403);

        let save_atmo = parse_request_as(
            RemoteRole::Room,
            "POST",
            "/api/ambient/atmospheres/save",
            r#"{"name":"Evening reading"}"#,
            &st,
        );
        assert_eq!(save_atmo.status, 200);
        assert_eq!(
            save_atmo.commands,
            vec![RemoteCommand::SaveAtmosphere {
                name: "Evening reading".into()
            }]
        );
        assert_eq!(
            parse_request(
                "POST",
                "/api/ambient/atmospheres/save",
                r#"{"name":"  "}"#,
                &st
            )
            .status,
            400
        );
    }
}
