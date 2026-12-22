//! HTTP routing, caller resolution, binary icon serving, and Batch 7 route
//! adapters extracted from [`super`] so [`super`] stays concise and readable.

use super::auth::{self, handle_pair, RemoteAuth};
use super::crowd::{handle_crowd_route, CrowdRouteAction};
use super::phones::{
    apple_touch_icon_png, handle_phones_http, manifest_icon_512_png, too_many_wrong_pins,
    KnownPhoneSummary, PhoneStore, PinFrom, PinRefusal, PHONES_FULL,
};
use super::roles::RemoteRole;
use super::room_walk::{handle_room_walk_route, RoomWalkAction};
use super::routes::{self, ParsedWebRequest};
use super::trackpad_keyboard::{
    json_err, parse_trackpad_keyboard_route, TrackpadKeyboardCommand, ERR_YES_FROM_A_LINK,
};
use super::{
    cast, intake, mcp_route, send_http_text_opt, unix_secs, RequestMeta, Served, FORBIDDEN,
};
use lumap_core::couch_input::KeyRateLimiter;
use serde::Deserialize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Resolves a binary static icon asset by request path (`180x180` & `512x512` PNGs).
#[must_use]
pub(super) fn static_binary_asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    match path {
        "/apple-touch-icon.png" => Some(("image/png", apple_touch_icon_png())),
        "/icon-512.png" => Some(("image/png", manifest_icon_512_png())),
        _ => None,
    }
}

/// Sends a static binary asset response with long-lived icon caching headers.
pub(super) fn send_binary_asset(
    request: tiny_http::Request,
    mime: &str,
    bytes: &[u8],
    set_cookie: Option<String>,
) {
    let mut response = tiny_http::Response::from_data(bytes.to_vec()).with_status_code(200);
    for (name, value) in [
        ("Content-Type", Some(mime.to_string())),
        ("Cache-Control", Some("public, max-age=86400".to_string())),
        ("X-Content-Type-Options", Some("nosniff".to_string())),
        ("Set-Cookie", set_cookie),
    ] {
        if let Some(Ok(header)) = value.map(|v| tiny_http::Header::from_bytes(name, v.as_bytes())) {
            response = response.with_header(header);
        }
    }
    let _ = request.respond(response);
}

pub(super) fn token_from_header<'a>(name: &str, value: &'a str) -> Vec<&'a str> {
    if name.eq_ignore_ascii_case("Authorization") {
        value
            .get(..7)
            .filter(|scheme| scheme.eq_ignore_ascii_case("bearer "))
            .map(|_| vec![&value[7..]])
            .unwrap_or_default()
    } else if name.eq_ignore_ascii_case("X-Lumap-Token") {
        vec![value]
    } else if name.eq_ignore_ascii_case("Cookie") {
        value
            .split(';')
            .filter_map(|part| part.trim().split_once('='))
            .filter(|(k, _)| k.trim() == "lumap_session")
            .map(|(_, v)| v)
            .collect()
    } else {
        Vec::new()
    }
}

/// Every token a request presents, in the order they are tried: `?token=`, then the headers.
pub(super) fn presented_tokens<'a>(
    headers: &'a [(String, String)],
    url: &'a str,
) -> impl Iterator<Item = &'a str> {
    auth::query_value(url, "token")
        .into_iter()
        .chain(headers.iter().flat_map(|(k, v)| token_from_header(k, v)))
}

/// Resolves caller role and optional remembered phone identity from query/headers/cookies.
///
/// An MCP key ([`RemoteAuth::mcp_token`]) proves no role, except on the MCP endpoint, where it
/// lets the request in as a guest: [`dispatch_companion_mcp`] reads the key's profile again and
/// a guest may read no page and run nothing else on that path.
///
/// The server itself calls [`resolve_caller_at`]; this is the same without the party count.
#[cfg(test)]
#[must_use]
pub(super) fn resolve_caller(
    auth: &RemoteAuth,
    phones: &PhoneStore,
    headers: &[(String, String)],
    url: &str,
    now: u64,
) -> (Option<RemoteRole>, Option<KnownPhoneSummary>) {
    let (role, phone, _) = resolve_caller_at(auth, phones, headers, url, now);
    (role, phone)
}

/// [`resolve_caller`], with the count of **Party's over** read before any token was checked.
/// A stream guarded from that count ends at a **Party's over** that comes while the request is
/// still on its way to its stream: one counted after the check would miss it, and a guest
/// whose token was just made dead would keep streaming.
#[must_use]
pub(super) fn resolve_caller_at(
    auth: &RemoteAuth,
    phones: &PhoneStore,
    headers: &[(String, String)],
    url: &str,
    now: u64,
) -> (Option<RemoteRole>, Option<KnownPhoneSummary>, u64) {
    let party_at = phones.parties();
    for tok in presented_tokens(headers, url) {
        if let Some(phone) = phones.verify_token(tok, now) {
            return (Some(phone.role), Some(phone), party_at);
        }
        if let Some(role) = auth.role_of_token(tok) {
            return (Some(role), None, party_at);
        }
    }
    let path = url.split_once('?').map_or(url, |(p, _)| p);
    if path == MCP_PATH && mcp_key_profile(auth, headers, url).is_some() {
        return (Some(RemoteRole::Guest), None, party_at);
    }
    (None, None, party_at)
}

/// The role this phone already holds by its session cookie alone: never by the link's
/// `?token=`, which is the thing being weighed against it.
#[must_use]
pub(super) fn cookie_role(
    auth: &RemoteAuth,
    phones: &PhoneStore,
    headers: &[(String, String)],
    now: u64,
) -> Option<RemoteRole> {
    headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("Cookie"))
        .flat_map(|(name, value)| token_from_header(name, value))
        .find_map(|tok| {
            phones
                .verify_token(tok, now)
                .map(|phone| phone.role)
                .or_else(|| auth.role_of_token(tok))
        })
}

/// What opening a link with `?token=` does to the phone's session cookie.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum LinkCookie {
    /// The link proves nothing, or carries no token: nothing is set.
    None,
    /// The phone takes the link's role: the `Set-Cookie` value.
    Set(String),
    /// The phone already holds the link's own role: its cookie stays.
    Kept,
    /// The phone already holds this greater role: its cookie stays, and the page says so.
    KeptAbove(RemoteRole),
}

/// Weighs a link's `?token=` against the cookie the phone already has. A lesser link never
/// replaces a greater cookie (the wall's guest code scanned by the owner's phone), and a
/// link for the same role never swaps a remembered phone's long cookie for a session one.
#[must_use]
pub(super) fn link_cookie(
    auth: &RemoteAuth,
    phones: &PhoneStore,
    headers: &[(String, String)],
    url: &str,
    now: u64,
) -> LinkCookie {
    let Some(link) = auth.query_role(url) else {
        return LinkCookie::None;
    };
    match cookie_role(auth, phones, headers, now) {
        Some(held) if held == link => LinkCookie::Kept,
        Some(held) if held.kept_over(link) => LinkCookie::KeptAbove(held),
        _ => LinkCookie::Set(auth.session_cookie_for(link)),
    }
}

/// Where a phone that keeps `held` is sent when it opened a lesser link: the page for the
/// role it has, told to say so, with the lesser token out of the address bar.
#[must_use]
pub(super) fn kept_role_location(held: RemoteRole) -> String {
    if held == RemoteRole::Full {
        "/?already=1".to_string()
    } else {
        format!("/?role={}&already=1", held.slug())
    }
}

/// Sends one of the page's files for a link that may carry `?token=` (see [`link_cookie`]).
pub(super) fn send_page_asset(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    mime: &str,
    text: &'static str,
) {
    let cookie = link_cookie(
        served.auth,
        served.phones,
        &meta.headers,
        &meta.url,
        unix_secs(),
    );
    match cookie {
        LinkCookie::KeptAbove(held) if matches!(meta.path(), "/" | "/index.html") => {
            let mut response = tiny_http::Response::empty(303);
            for (name, value) in [
                ("Location", kept_role_location(held)),
                ("Cache-Control", "no-store".to_string()),
            ] {
                if let Ok(header) = tiny_http::Header::from_bytes(name, value.as_bytes()) {
                    response = response.with_header(header);
                }
            }
            let _ = request.respond(response);
        }
        LinkCookie::Set(cookie) => super::send_static(request, mime, text, Some(cookie)),
        LinkCookie::None | LinkCookie::Kept | LinkCookie::KeptAbove(_) => {
            super::send_static(request, mime, text, None);
        }
    }
}

/// The MCP endpoint's path.
const MCP_PATH: &str = "/api/companion/mcp";

/// The profile of the first MCP key a request presents, if it presents one.
fn mcp_key_profile(
    auth: &RemoteAuth,
    headers: &[(String, String)],
    url: &str,
) -> Option<crate::mcp_tools::McpProfile> {
    presented_tokens(headers, url).find_map(|tok| auth.mcp_profile_of_token(tok))
}

#[derive(Debug, Deserialize, Default)]
struct PinNameBody {
    pin: Option<String>,
    name: Option<String>,
}

/// Handles `POST /api/pair`, checking single-use 10-minute phone role PINs before session PIN/tokens.
///
/// The two kinds of PIN count wrong ones apart: a phone that waits before its next role PIN is
/// told so, but is still let in by the session's own PIN or a token.
pub(super) fn handle_pair_with_phones(
    from: PinFrom,
    auth: &RemoteAuth,
    phones: &PhoneStore,
    allowed: bool,
    body: &str,
    secure_cookie: bool,
    now: u64,
) -> (u16, &'static str, String, Option<String>) {
    let mut wait = None;
    if allowed {
        if let Ok(parsed) = serde_json::from_str::<PinNameBody>(body) {
            if let Some(pin) = parsed.pin.as_deref() {
                match phones.redeem_pin(from, pin, parsed.name.as_deref(), now, secure_cookie) {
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
                    Err(PinRefusal::PhonesFull) => {
                        let reply = serde_json::json!({ "error": PHONES_FULL }).to_string();
                        return (503, "application/json", reply, None);
                    }
                    Err(PinRefusal::Wait { secs }) => wait = Some(secs),
                    Err(PinRefusal::Wrong) => {}
                }
            }
        }
    }
    let answer = handle_pair(from.address(), auth, allowed, body);
    match wait {
        Some(secs) if answer.0 != 200 => too_many_wrong_pins(secs),
        _ => answer,
    }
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

/// Routes Batch 7 `/api/screens/*`, `/api/trackpad`, `/api/keyboard`, `/api/clipboard`,
/// `/api/room-walk*`, and `/api/game/crowd*` requests into validated [`ParsedWebRequest`]s.
#[must_use]
pub(super) fn parse_batch7_route(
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
    if let Some(mut res) = tk_res {
        if res
            .command
            .as_ref()
            .is_some_and(|c| c.is_a_yes_it_may_not_say(role, phone_id.is_some()))
        {
            res = json_err(403, ERR_YES_FROM_A_LINK);
        }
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

pub(super) fn handle_cast_upload_http(
    mut request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    role: Option<RemoteRole>,
) {
    let peer_addr = request.remote_addr().copied();
    let Some(role) = role else {
        served.gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            401,
            "application/json",
            r#"{"error":"authentication required"}"#.into(),
            None,
            true,
        );
        return;
    };
    if !routes::post_same_origin(&meta.method, meta.header("Origin"), meta.header("Host")) {
        served.gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            403,
            "application/json",
            FORBIDDEN.into(),
            None,
            true,
        );
        return;
    }
    if !served.gate.begin_upload(peer_addr) {
        served.gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            503,
            "application/json",
            intake::UPLOADS_BUSY.into(),
            None,
            true,
        );
        return;
    }
    let kind_hdr = meta.header("X-Lumap-Cast-Kind").unwrap_or("");
    let filename_hdr = meta.header("X-Lumap-Cast-Filename").unwrap_or("");
    let surface_hdr = meta.header("X-Lumap-Cast-Surface").unwrap_or("");
    let declared_len = request.body_length();
    let (resp, act) = cast::handle_cast_upload_stream(
        role,
        kind_hdr,
        filename_hdr,
        surface_hdr,
        declared_len,
        request.as_reader(),
    );
    if !served.gate.complete(&request) {
        served.gate.drop_addr(peer_addr);
        return;
    }
    if let Some(a) = act {
        let _ = served.tx.send(super::RemoteCommand::Cast(a));
        served.wake.notify();
    }
    send_http_text_opt(
        request,
        resp.status,
        resp.mime,
        resp.body,
        None,
        resp.status != 200,
    );
}

pub(super) fn serve_public_shortcut(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    fixed_empty_body: bool,
) {
    let method = meta.method.as_str();
    let (request, body) = if method == "POST" {
        // As every other POST: a page on another site may not send it, whatever code it holds.
        // An automation (iOS Shortcuts, a webhook) names no origin and needs only the code.
        if !routes::post_same_origin(method, meta.header("Origin"), meta.header("Host")) {
            served.gate.close_upload(request.remote_addr().copied());
            send_http_text_opt(
                request,
                403,
                "application/json",
                FORBIDDEN.into(),
                None,
                true,
            );
            return;
        }
        let Some((r, b)) = intake::read(request, false, served.gate) else {
            return;
        };
        (r, b)
    } else {
        if !fixed_empty_body && !served.gate.complete(&request) {
            served.gate.drop_addr(request.remote_addr().copied());
            return;
        }
        (request, String::new())
    };
    let snap = served.hub.snapshot();
    let (st, mime, text, cmd) = super::batch6_routes::handle_public_shortcut_http(
        method,
        &meta.url,
        &meta.headers,
        &body,
        &snap,
    );
    if let Some(c) = cmd {
        let _ = served.tx.send(c);
        served.wake.notify();
    }
    super::send_http_text(request, st, mime, text, None);
}

pub(super) fn dispatch_companion_mcp(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    body: &str,
    snapshot: &super::RemoteState,
) {
    let keyed = mcp_key_profile(served.auth, &meta.headers, &meta.url);
    let profile = match mcp_route::choose_profile(keyed, auth::query_value(&meta.url, "profile")) {
        Ok(profile) => profile,
        Err((status, why)) => {
            let _ = request.respond(mcp_route::reply(status, "text/plain", why));
            return;
        }
    };
    let answer = mcp_route::respond(
        body,
        snapshot,
        served.view,
        served.view_ends,
        served.view_req,
        served.tx,
        profile,
    );
    served.wake.notify();
    match answer {
        mcp_route::McpAnswer::Now(response) => {
            let _ = request.respond(response);
        }
        mcp_route::McpAnswer::Wait(wait) => {
            mcp_route::answer_later(request, wait, served.previews);
        }
    }
}

/// The **Party's over** count a guest's request belongs to: the count the page says it
/// was given, but never newer than `party_at`, the count read before the request's link was
/// checked ([`resolve_caller_at`]). A link is good for one party only, so a page that says no
/// count (one loaded before lumap sent it) is of the party its link was checked under: a phone
/// sent home is refused at the door, and one checked just before the **Party's over** is
/// stamped with the old count and dropped by the session.
#[must_use]
pub(super) fn party_of(said: Option<u64>, party_at: u64) -> u64 {
    said.map_or(party_at, |p| p.min(party_at))
}

/// The **Party's over** count a request's JSON `body` says its page was given, if it says one.
fn said_party(body: &str) -> Option<u64> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("party").and_then(serde_json::Value::as_u64))
}

/// Says which address each crowd action in `commands` came from, so one phone cannot use up the
/// crowd ([`super::crowd::CrowdAggregator::admit`]). The other commands are left as they are.
pub(super) fn say_crowd_address(
    commands: &mut [super::RemoteCommand],
    address: Option<std::net::IpAddr>,
) {
    let Some(address) = address else {
        return;
    };
    for command in commands {
        if let super::RemoteCommand::Crowd(action) = command {
            *action = CrowdRouteAction::From {
                address,
                action: Box::new(action.clone()),
            };
        }
    }
}

/// `command`, sent with `role`'s token, stamped with the party it belongs to ([`party_of`])
/// in a [`super::RemoteCommand::OfParty`] when `role` is a party's link (a guest's or a
/// player's, [`RemoteRole::ends_at_party`]); the owner's links are never stale, so theirs
/// is passed on as it is.
fn stamped(
    role: RemoteRole,
    said: Option<u64>,
    party_at: u64,
    command: super::RemoteCommand,
) -> super::RemoteCommand {
    if role.ends_at_party() {
        super::RemoteCommand::OfParty {
            party: party_of(said, party_at),
            command: Box::new(command),
        }
    } else {
        command
    }
}

/// Stamps every command a request sent with `role`'s token asks for with the party it belongs
/// to ([`stamped`]): the one place a request's commands are stamped before they are queued, so
/// every kind a guest's link may send (a join, a move, a sketch stroke, a vote or cheer, the
/// lamp's colour) is dropped alike when it comes from a party that has ended.
pub(super) fn stamp_party(
    commands: &mut Vec<super::RemoteCommand>,
    role: RemoteRole,
    body: &str,
    party_at: u64,
) {
    if !role.ends_at_party() {
        return;
    }
    let said = said_party(body);
    *commands = std::mem::take(commands)
        .into_iter()
        .map(|c| stamped(role, said, party_at, c))
        .collect();
}

/// `POST /api/game/join` and `POST /api/game/crowd/watch`: the two requests that give a phone its
/// seat code, so one that never played can watch, vote and cheer without taking a seat first.
pub(super) fn dispatch_game_seat(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    role: RemoteRole,
    caller_phone: Option<&KnownPhoneSummary>,
    body: &str,
    party_at: u64,
) {
    if !role.plays() {
        super::send_http_text(request, 403, "application/json", FORBIDDEN.into(), None);
        return;
    }
    let (seat_id, set_cookie) = served
        .auth
        .get_or_issue_seat_code_for(&meta.headers, role == RemoteRole::Full);
    if meta.path() == "/api/game/crowd/watch" {
        dispatch_crowd_watch(
            request,
            served,
            role,
            caller_phone,
            body,
            party_at,
            (seat_id, set_cookie),
        );
        return;
    }
    let snap = served.hub.snapshot();
    let reply_body = super::batch6_routes::build_game_join_response(&snap, &seat_id, role);
    let join = super::RemoteCommand::GameJoin {
        seat_id,
        is_full: role == RemoteRole::Full,
    };
    let _ = served
        .tx
        .send(stamped(role, said_party(body), party_at, join));
    served.wake.notify();
    super::send_http_text(request, 200, "application/json", reply_body, set_cookie);
}

/// `POST /api/game/crowd/watch` from the phone with `seat` (its code, and the cookie for a new
/// one). It watches and votes as its remembered phone when it is one, as every crowd route does.
fn dispatch_crowd_watch(
    request: tiny_http::Request,
    served: &Served<'_>,
    role: RemoteRole,
    caller_phone: Option<&KnownPhoneSummary>,
    body: &str,
    party_at: u64,
    seat: (String, Option<String>),
) {
    let (code, set_cookie) = seat;
    let voter = caller_phone.map_or(code.as_str(), |p| p.id.as_str());
    let path = "/api/game/crowd/watch";
    let Some((parsed, action)) = handle_crowd_route(role, Some(voter), "POST", path, body, None)
    else {
        return;
    };
    if let Some(CrowdRouteAction::Watch {
        phone_id,
        watching,
        seq,
        ..
    }) = action
    {
        let mut watch = [super::RemoteCommand::Crowd(CrowdRouteAction::Watch {
            phone_id,
            watching,
            seat_id: Some(code),
            seq,
        })];
        say_crowd_address(&mut watch, served.gate.peer(&request));
        let [watch] = watch;
        let _ = served
            .tx
            .send(stamped(role, said_party(body), party_at, watch));
        served.wake.notify();
    }
    super::send_http_text(request, parsed.status, parsed.mime, parsed.body, set_cookie);
}

/// What ends an event stream: its remembered `phone` removed, or a **Party's over** after the
/// `party_at`th for a guest or game link (the count [`resolve_caller_at`] read before it
/// checked the caller's token).
#[must_use]
pub(super) fn stream_phone_guard(
    phones: &Arc<PhoneStore>,
    phone: Option<&KnownPhoneSummary>,
    party_at: u64,
) -> super::stream::StreamGuard {
    super::stream::StreamGuard::new(phones, phone, party_at)
}
