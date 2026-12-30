//! Pairing with known phones, `/api/phones` dispatch, and routing adapters for
//! `/api/screens/*`, `/api/trackpad`, `/api/keyboard`, `/api/clipboard`, `/api/room-walk*`, and
//! `/api/game/crowd*`.

use super::auth::{handle_pair_tls, RemoteAuth};
use super::crowd::{handle_crowd_route, CrowdRouteAction};
use super::phones::{
    handle_phones_http, KnownPhoneSummary, PhoneStore, PinRedeemError, PHONES_FULL,
};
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
                match phones.redeem_pin_from(
                    Some(phone_ip),
                    pin,
                    parsed.name.as_deref(),
                    now,
                    secure_cookie,
                ) {
                    Ok((phone, _tok, set_cookie)) => {
                        let reply = serde_json::json!({
                            "ok": true,
                            "role": phone.role.slug(),
                            "phone": phone,
                        })
                        .to_string();
                        return (200, "application/json", reply, Some(set_cookie));
                    }
                    Err(PinRedeemError::Locked {
                        retry_after_secs,
                        message,
                    }) => {
                        let reply = serde_json::json!({
                            "error": message,
                            "retry_after_secs": retry_after_secs,
                        })
                        .to_string();
                        return (429, "application/json", reply, None);
                    }
                    // A right PIN that would remember one phone too many: say so, rather
                    // than the session PIN's "invalid pin" the page would show otherwise.
                    Err(PinRedeemError::PhonesFull) => {
                        let reply = serde_json::json!({ "error": PHONES_FULL }).to_string();
                        return (503, "application/json", reply, None);
                    }
                    Err(PinRedeemError::Invalid) => {}
                }
            }
        }
    }
    handle_pair_tls(phone_ip, auth, allowed, body, secure_cookie)
}

/// Serves `/api/phones` and `/api/phones/*` endpoints via [`PhoneStore`].
#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_phones(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    caller_phone: Option<&KnownPhoneSummary>,
    role: Option<RemoteRole>,
    body: &str,
    secure_cookie: bool,
) {
    let (status, mime, text, set_cookie) = handle_phones_http(
        served.phones,
        caller_phone,
        role,
        meta.method.as_str(),
        meta.path(),
        body,
        unix_secs(),
        secure_cookie,
    );
    super::send_http_text(request, status, mime, text, set_cookie.as_deref());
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::web::phones::{InviteLifetime, MAX_KNOWN_PHONES, MAX_PHONES_PER_INVITE};
    use serde_json::Value;
    use std::net::{IpAddr, Ipv4Addr};

    fn ip(last: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(192, 168, 1, last))
    }

    fn pair(
        addr: IpAddr,
        auth: &RemoteAuth,
        phones: &PhoneStore,
        pin: &str,
        now: u64,
    ) -> (u16, Value, Option<String>) {
        let body = serde_json::json!({ "pin": pin }).to_string();
        let (status, mime, text, cookie) =
            handle_pair_with_phones(addr, auth, phones, true, &body, false, now);
        assert_eq!(mime, "application/json");
        (status, serde_json::from_str(&text).unwrap(), cookie)
    }

    #[test]
    fn five_wrong_pins_lock_only_that_ip_with_429_and_countdown() {
        let auth = RemoteAuth::new();
        let phones = PhoneStore::new_in_memory();
        let pin = phones.issue_role_pin(RemoteRole::Guest, 1_000);
        for _ in 0..5 {
            let (status, _, cookie) = pair(ip(10), &auth, &phones, "000000", 1_000);
            assert_eq!((status, cookie.is_some()), (401, false));
        }

        let (status, body, cookie) = pair(ip(10), &auth, &phones, &pin.pin, 1_001);
        assert_eq!((status, cookie.is_some()), (429, false));
        assert_eq!(body["retry_after_secs"], 29);
        assert_eq!(
            body["error"],
            "Too many wrong PINs. Try again in 29 seconds."
        );

        let (status, body, cookie) = pair(ip(11), &auth, &phones, &pin.pin, 1_001);
        assert_eq!((status, cookie.is_some()), (200, true));
        assert_eq!(body["ok"], true);
        assert_eq!(body["role"], "guest");
    }

    #[test]
    fn shared_limit_returns_429_for_fresh_ip_then_allows_after_lockout() {
        let auth = RemoteAuth::new();
        let phones = PhoneStore::new_in_memory();
        let pin = phones.issue_role_pin(RemoteRole::Room, 2_000);
        for i in 0..30u8 {
            let (status, _, _) = pair(ip(50 + i), &auth, &phones, "111111", 2_000 + u64::from(i));
            assert_eq!(status, 401);
        }

        let (status, body, cookie) = pair(ip(200), &auth, &phones, &pin.pin, 2_029);
        assert_eq!((status, cookie.is_some()), (429, false));
        assert_eq!(body["retry_after_secs"], 30);
        assert_eq!(
            body["error"],
            "Too many wrong PINs. Try again in 30 seconds."
        );

        let (status, body, cookie) = pair(ip(200), &auth, &phones, &pin.pin, 2_059);
        assert_eq!((status, cookie.is_some()), (200, true));
        assert_eq!(body["role"], "room");
    }

    #[test]
    fn phones_full_returns_503_and_session_pin_still_falls_back() {
        let auth = RemoteAuth::new();
        let phones = PhoneStore::new_in_memory();
        let session_pin = auth.pin();
        let (status, body, cookie) = pair(ip(12), &auth, &phones, &session_pin, 3_000);
        assert_eq!((status, cookie.is_some()), (200, true));
        assert_eq!(body["role"], "full");

        let mut invite = phones.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 10);
        for i in 0..MAX_KNOWN_PHONES {
            if i % MAX_PHONES_PER_INVITE == 0 {
                invite = phones.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 10);
            }
            assert!(phones
                .redeem_invite(&invite.code, None, 11 + i as u64, false)
                .is_ok());
        }
        let pin = phones.issue_role_pin(RemoteRole::Guest, 3_001);
        let (status, body, cookie) = pair(ip(13), &auth, &phones, &pin.pin, 3_002);
        assert_eq!((status, cookie.is_some()), (503, false));
        assert_eq!(body["error"], PHONES_FULL);
    }
}
