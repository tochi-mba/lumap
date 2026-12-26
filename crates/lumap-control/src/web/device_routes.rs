//! Pairing with known phones, `/api/phones` dispatch, and routing adapters for
//! `/api/screens/*`, `/api/trackpad`, `/api/keyboard`, `/api/clipboard`, `/api/room-walk*`, and
//! `/api/game/crowd*`.

use super::auth::{handle_pair, RemoteAuth};
use super::crowd::{handle_crowd_route, CrowdRouteAction};
use super::phones::{handle_phones_http, KnownPhoneSummary, PhoneStore};
use super::roles::RemoteRole;
use super::room_walk::{handle_room_walk_route, RoomWalkAction};
use super::routes::ParsedWebRequest;
use super::trackpad_keyboard::{parse_trackpad_keyboard_route, TrackpadKeyboardCommand};
use super::{unix_secs, RequestMeta, Served};
use lumap_core::couch_input::KeyRateLimiter;
use serde::Deserialize;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Deserialize, Default)]
struct PinNameBody {
    pin: Option<String>,
    name: Option<String>,
}

/// Handles `POST /api/pair`, checking single-use 10-minute phone role PINs before session PIN/tokens.
pub(super) fn handle_pair_with_phones(
    phone_ip: std::net::IpAddr,
    auth: &RemoteAuth,
    phones: &PhoneStore,
    allowed: bool,
    body: &str,
    secure_cookie: bool,
    now: u64,
) -> (u16, &'static str, String, Option<String>) {
    if allowed {
        if let Ok(parsed) = serde_json::from_str::<PinNameBody>(body) {
            if let Some(pin) = parsed.pin.as_deref() {
                match phones.redeem_pin(pin, parsed.name.as_deref(), now, secure_cookie) {
                    Ok((phone, _tok, set_cookie)) => {
                        let reply = serde_json::json!({
                            "ok": true,
                            "role": phone.role.slug(),
                            "phone": phone,
                        })
                        .to_string();
                        return (200, "application/json", reply, Some(set_cookie));
                    }
                    // A right PIN that would remember one phone too many: say so, rather
                    // than the session PIN's "invalid pin" the page would show otherwise.
                    Err(why) if why == super::phones::PHONES_FULL => {
                        let reply = serde_json::json!({ "error": why }).to_string();
                        return (503, "application/json", reply, None);
                    }
                    Err(_) => {}
                }
            }
        }
    }
    handle_pair(phone_ip, auth, allowed, body)
}

/// Serves `/api/phones` and `/api/phones/*` endpoints via [`PhoneStore`].
pub(super) fn dispatch_phones(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    caller_phone: Option<&KnownPhoneSummary>,
    role: Option<RemoteRole>,
    body: &str,
) {
    let (status, mime, text, set_cookie) = handle_phones_http(
        served.phones,
        caller_phone,
        role,
        meta.method.as_str(),
        meta.path(),
        body,
        unix_secs(),
        false,
    );
    super::send_http_text(request, status, mime, text, set_cookie);
}

/// Routes `/api/screens/*`, `/api/trackpad`, `/api/keyboard`, `/api/clipboard`,
/// `/api/room-walk*`, and `/api/game/crowd*` requests into validated [`ParsedWebRequest`]s.
#[must_use]
pub(super) fn parse_device_route(
    role: RemoteRole,
    phone_id: Option<&str>,
    method: &str,
    path: &str,
    body: &str,
    state: &super::RemoteState,
    key_limiter: Option<&Mutex<KeyRateLimiter>>,
) -> Option<ParsedWebRequest> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let mut local_limiter = KeyRateLimiter::default();
    let tk_res = if let Some(shared) = key_limiter {
        let mut guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
        parse_trackpad_keyboard_route(
            role,
            method,
            path,
            body,
            &state.couch_policy,
            &mut guard,
            now_ms,
        )
    } else {
        parse_trackpad_keyboard_route(
            role,
            method,
            path,
            body,
            &state.couch_policy,
            &mut local_limiter,
            now_ms,
        )
    };
    if let Some(res) = tk_res {
        return Some(wrap_tk_result(res.status, res.body, res.command));
    }
    if path == "/api/room-walk" || path.starts_with("/api/room-walk/") {
        let (mut parsed, act): (ParsedWebRequest, Option<RoomWalkAction>) =
            handle_room_walk_route(role, method, path, body, state);
        if parsed.status == 200 {
            if let Some(a) = act {
                parsed.commands.push(super::RemoteCommand::RoomWalk(a));
            }
        }
        return Some(parsed);
    }
    let crowd_ref = state.game.as_ref().and_then(|g| g.crowd.as_ref());
    if let Some((mut parsed, act)) =
        handle_crowd_route(role, phone_id, method, path, body, crowd_ref)
    {
        if parsed.status == 200 {
            if let Some(a) = act {
                let cmd: CrowdRouteAction = a;
                parsed.commands.push(super::RemoteCommand::Crowd(cmd));
            }
        }
        return Some(parsed);
    }
    None
}

fn wrap_tk_result(
    status: u16,
    body: String,
    command: Option<TrackpadKeyboardCommand>,
) -> ParsedWebRequest {
    ParsedWebRequest {
        status,
        mime: "application/json",
        body,
        commands: command
            .filter(|_| status == 200)
            .map(super::RemoteCommand::TrackpadKeyboard)
            .into_iter()
            .collect(),
    }
}
