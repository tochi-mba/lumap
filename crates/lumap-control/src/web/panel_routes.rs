//! HTTP routing helpers for Nightstand Dock, Palette Sampler, Wall Sketchpad, Spatial
//! Soundboard, NFC Shortcuts (including public `/go/<id>` links), Second Screen, and inbound
//! webhooks.

use super::dock::{dock_state_from_remote, parse_dock_route};
use super::intake;
use super::palette::handle_palette_route;
use super::roles::RemoteRole;
use super::routes::ParsedWebRequest;
use super::second_screen::{handle_second_screen_route, parse_player_private_path};
use super::sketchpad::handle_sketch_json_route;
use super::soundboard::{
    handle_shortcut_manage_route, handle_shortcut_public_route, handle_soundboard_route,
};
use super::{RemoteCommand, RemoteState, RequestMeta, Served, FORBIDDEN};
use serde::Deserialize;
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Deserialize)]
struct PrivacyBody {
    keep_personal: bool,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Attempts to handle any panel JSON/static route, returning `Some` when matched.
#[must_use]
pub(super) fn parse_panel_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    state: &RemoteState,
    caller_seat: Option<u8>,
) -> Option<ParsedWebRequest> {
    if path == "/api/dock" {
        if method != "GET" {
            return Some(ParsedWebRequest {
                status: 405,
                mime: "application/json",
                body: r#"{"error":"method not allowed"}"#.into(),
                commands: Vec::new(),
            });
        }
        if !role.may_read("/api/dock") {
            return Some(forbidden_json());
        }
        let dock = state
            .dock
            .clone()
            .unwrap_or_else(|| dock_state_from_remote(state));
        return Some(ParsedWebRequest {
            status: 200,
            mime: "application/json",
            body: serde_json::to_string(&dock).unwrap_or_else(|_| "{}".into()),
            commands: Vec::new(),
        });
    }
    if let Some((status, mime, out, actions)) = parse_dock_route(method, path, body, state) {
        if method == "POST" && !role.runs_the_room() {
            return Some(forbidden_json());
        }
        return Some(ParsedWebRequest {
            status,
            mime,
            body: out,
            commands: actions.into_iter().map(RemoteCommand::Dock).collect(),
        });
    }
    if let Some(res) = parse_sketch_sound_and_shortcut_routes(role, method, path, body, state) {
        return Some(res);
    }
    if path == "/api/second-screen/privacy" && method == "POST" {
        return Some(parse_privacy_route(role, body));
    }
    if path == "/api/second-screen/clear" && method == "POST" {
        if !role.runs_the_room() {
            return Some(forbidden_json());
        }
        return Some(ParsedWebRequest {
            status: 200,
            mime: "application/json",
            body: r#"{"ok":true}"#.into(),
            commands: vec![RemoteCommand::ClearPrivateInbox],
        });
    }
    if path == "/api/pocket/pull" || parse_player_private_path(path).is_some() {
        let (status, mime, out, commands) = handle_second_screen_route(
            role,
            caller_seat,
            method,
            path,
            body,
            state,
            &state.player_hands,
            now_unix_secs(),
        );
        return Some(ParsedWebRequest {
            status,
            mime,
            body: out,
            commands,
        });
    }
    None
}

fn forbidden_json() -> ParsedWebRequest {
    ParsedWebRequest {
        status: 403,
        mime: "application/json",
        body: FORBIDDEN.into(),
        commands: Vec::new(),
    }
}

fn parse_sketch_sound_and_shortcut_routes(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    state: &RemoteState,
) -> Option<ParsedWebRequest> {
    if path == "/api/room/palette" {
        let (mut res, pal) = handle_palette_route(role, method, path, body);
        if let Some(p) = pal {
            res.commands.push(RemoteCommand::RoomPalette(p));
        }
        return Some(res);
    }
    if matches!(
        path,
        "/api/sketch"
            | "/api/sketch/stroke"
            | "/api/sketch/undo"
            | "/api/sketch/clear"
            | "/api/sketch/guest"
    ) {
        let cfg = state.sketch_config.clone().unwrap_or_default();
        let (mut res, act) =
            handle_sketch_json_route(role, method, path, body, &cfg, state.sketch.as_ref());
        if let Some(a) = act {
            res.commands.push(RemoteCommand::Sketch(a));
        }
        return Some(res);
    }
    if path.starts_with("/api/soundboard") {
        let (mut res, cmd) = handle_soundboard_route(role, method, path, body, &state.soundboard);
        if let Some(c) = cmd {
            res.commands.push(RemoteCommand::Soundboard(c));
        }
        return Some(res);
    }
    if path.starts_with("/api/shortcuts") {
        let (mut res, act) =
            handle_shortcut_manage_route(role, method, path, body, &state.shortcuts);
        if let Some(a) = act {
            res.commands.push(RemoteCommand::Shortcut(a));
        }
        return Some(res);
    }
    None
}

fn parse_privacy_route(role: RemoteRole, body: &str) -> ParsedWebRequest {
    if !role.runs_the_room() {
        return forbidden_json();
    }
    match serde_json::from_str::<PrivacyBody>(body) {
        Ok(b) => ParsedWebRequest {
            status: 200,
            mime: "application/json",
            body: r#"{"ok":true}"#.into(),
            commands: vec![RemoteCommand::SetKeepPersonalOnPhone(b.keep_personal)],
        },
        Err(e) => ParsedWebRequest {
            status: 400,
            mime: "application/json",
            body: format!("{{\"error\":{:?}}}", e.to_string()),
            commands: Vec::new(),
        },
    }
}

/// Public scoped shortcut request (`/go/<id>?k=...`, `/api/shortcut/<id>...`) that never consults
/// `RemoteAuth` and never sets any master/role cookie.
#[must_use]
pub(super) fn handle_public_shortcut_http(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &str,
    state: &RemoteState,
) -> (u16, &'static str, String, Option<RemoteCommand>) {
    let (res, act) = handle_shortcut_public_route(method, url, headers, body, &state.shortcuts);
    (
        res.status,
        res.mime,
        res.body,
        act.map(RemoteCommand::Shortcut),
    )
}

pub(super) fn serve_public_shortcut(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    fixed_empty_body: bool,
) {
    let method = meta.method.as_str();
    let (request, body) = if method == "POST" {
        let Some((r, b)) = intake::read(request, false, served.gate) else {
            return;
        };
        if !served.gate.complete(&r) {
            served.gate.drop_addr(r.remote_addr().copied());
            return;
        }
        (r, b)
    } else {
        if !fixed_empty_body && !served.gate.complete(&request) {
            served.gate.drop_addr(request.remote_addr().copied());
            return;
        }
        (request, String::new())
    };
    let snap = served.hub.snapshot();
    let (st, mime, text, cmd) =
        handle_public_shortcut_http(method, &meta.url, &meta.headers, &body, &snap);
    if let Some(c) = cmd {
        let _ = served.tx.send(c);
        served.wake.notify();
    }
    super::send_http_text(request, st, mime, text, None);
}

pub(super) fn hook_secret_from(meta: &RequestMeta) -> Option<String> {
    if let Some(s) = meta
        .header("X-Webhook-Secret")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(s.to_string());
    }
    if let Some(auth_val) = meta.header("Authorization") {
        let trimmed = auth_val.trim();
        if trimmed.len() > 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
            let tok = trimmed[7..].trim();
            if !tok.is_empty() {
                return Some(tok.to_string());
            }
        }
    }
    None
}

const HOOK_RATE_WINDOW: Duration = Duration::from_mins(1);
const HOOK_MAX_PER_IP: usize = 20;
const HOOK_MAX_TRACKED_IPS: usize = 256;

#[derive(Default)]
struct HookRateLimiter {
    per_ip: HashMap<IpAddr, VecDeque<Instant>>,
}

impl HookRateLimiter {
    fn allow(&mut self, ip: IpAddr, now: Instant) -> bool {
        self.per_ip.retain(|_, hits| {
            while hits
                .front()
                .is_some_and(|t| now.saturating_duration_since(*t) >= HOOK_RATE_WINDOW)
            {
                hits.pop_front();
            }
            !hits.is_empty()
        });
        if !self.per_ip.contains_key(&ip) && self.per_ip.len() >= HOOK_MAX_TRACKED_IPS {
            return false;
        }
        let hits = self.per_ip.entry(ip).or_default();
        if hits.len() >= HOOK_MAX_PER_IP {
            return false;
        }
        hits.push_back(now);
        true
    }
}

fn check_hook_rate(ip: IpAddr) -> bool {
    static LIMITER: OnceLock<Mutex<HookRateLimiter>> = OnceLock::new();
    LIMITER
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .allow(ip, Instant::now())
}

pub(super) fn dispatch_inbound_hook(
    request: tiny_http::Request,
    served: &Served<'_>,
    meta: &RequestMeta,
    body: String,
    peer_ip: IpAddr,
) {
    let hook_id = meta.path().strip_prefix("/api/hook/").unwrap_or("").trim();
    if hook_id.is_empty() || hook_id.contains('/') {
        super::send_http_text(
            request,
            400,
            "application/json",
            r#"{"error":"invalid hook id"}"#.into(),
            None,
        );
        return;
    }
    if !check_hook_rate(peer_ip) {
        super::send_http_text(
            request,
            429,
            "application/json",
            r#"{"error":"too many hook requests"}"#.into(),
            None,
        );
        return;
    }
    let payload_json = if body.trim().is_empty() {
        "{}".to_string()
    } else {
        body
    };
    let _ = served.tx.send(RemoteCommand::InboundHook {
        hook_id: hook_id.to_string(),
        secret: hook_secret_from(meta),
        payload_json,
    });
    served.wake.notify();
    super::send_http_text(
        request,
        202,
        "application/json",
        r#"{"ok":true}"#.into(),
        None,
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn dock_route_enforces_get_and_role_check() {
        let state = RemoteState::default();
        for role in [RemoteRole::Guest, RemoteRole::Game, RemoteRole::Show] {
            for method in ["POST", "DELETE"] {
                let res = parse_panel_route(role, method, "/api/dock", "{}", &state, None).unwrap();
                assert_eq!(res.status, 405, "{role:?} {method} /api/dock");
                assert!(res.commands.is_empty());
            }
            let get_res = parse_panel_route(role, "GET", "/api/dock", "", &state, None).unwrap();
            assert_eq!(get_res.status, 403, "{role:?} GET /api/dock");
            assert!(get_res.commands.is_empty());
        }
        for role in [RemoteRole::Full, RemoteRole::Room] {
            let get_res = parse_panel_route(role, "GET", "/api/dock", "", &state, None).unwrap();
            assert_eq!(get_res.status, 200, "{role:?} GET /api/dock");
            for method in ["POST", "DELETE"] {
                let res = parse_panel_route(role, method, "/api/dock", "{}", &state, None).unwrap();
                assert_eq!(res.status, 405, "{role:?} {method} /api/dock");
            }
        }
    }

    #[test]
    fn hook_rate_limiter_caps_requests_per_ip() {
        let mut lim = HookRateLimiter::default();
        let ip: IpAddr = "192.168.1.10".parse().unwrap();
        let other: IpAddr = "192.168.1.11".parse().unwrap();
        let now = Instant::now();
        for _ in 0..HOOK_MAX_PER_IP {
            assert!(lim.allow(ip, now));
        }
        assert!(!lim.allow(ip, now));
        assert!(lim.allow(other, now));
        assert!(lim.allow(ip, now + HOOK_RATE_WINDOW));
    }
}
