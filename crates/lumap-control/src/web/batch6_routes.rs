//! HTTP routing helpers for Batch 6 Phone Remote panels (Nightstand Dock, Palette
//! Sampler, Wall Sketchpad, Spatial Soundboard, NFC Shortcuts, and Second Screen).

use super::dock::{dock_state_from_remote, parse_dock_route};
use super::palette::handle_palette_route;
use super::roles::RemoteRole;
use super::routes::ParsedWebRequest;
use super::second_screen::{handle_second_screen_route, parse_player_private_path};
use super::sketchpad::handle_sketch_json_route;
use super::soundboard::{
    handle_shortcut_manage_route, handle_shortcut_public_route, handle_soundboard_route,
};
use super::{RemoteCommand, RemoteState, FORBIDDEN};
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Deserialize)]
struct PrivacyBody {
    keep_personal: bool,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// True when `role` and `caller_seat` are a non-host phone (`Guest` or `Game`) trying to
/// mutate host-only round controls (`difficulty` between or during rounds, or `restart`).
#[must_use]
pub(super) fn difficulty_blocked_while_running(
    role: RemoteRole,
    caller_seat: Option<u8>,
    state: &RemoteState,
) -> bool {
    if role == RemoteRole::Full {
        return false;
    }
    let Some(game) = state.game.as_ref() else {
        return false;
    };
    if !game.seats.is_empty() {
        let is_host = caller_seat
            .and_then(|s| game.seats.iter().find(|info| info.seat == s))
            .is_some_and(|info| info.is_host);
        if !is_host || (game.active && !game.game_over) {
            return true;
        }
    }
    false
}

/// Builds the JSON payload returned by `POST /api/game/join` so phones immediately know
/// their assigned `seat`, `is_host`, `pad_kind`, and `hex_color`.
#[must_use]
pub(super) fn build_game_join_response(
    state: &RemoteState,
    seat_id: &str,
    role: RemoteRole,
) -> String {
    let existing_seat = state.seat_map.get(seat_id).copied();
    let used: std::collections::HashSet<u8> = state.seat_map.values().copied().collect();
    let free_seat = (1..=8_u8).find(|s| !used.contains(s));
    let overflowed_to_crowd = existing_seat.is_none() && free_seat.is_none();
    let assigned_seat = existing_seat.or(free_seat).unwrap_or(1);
    let is_host = !overflowed_to_crowd
        && (role == RemoteRole::Full
            || assigned_seat == 1
            || state
                .game
                .as_ref()
                .and_then(|g| g.seats.iter().find(|s| s.seat == assigned_seat))
                .is_some_and(|s| s.is_host));
    let pad_kind = state
        .game
        .as_ref()
        .map_or(lumap_core::arcade::lobby_seat::PadKind::Paddle, |g| {
            g.pad_kind
        });
    let rgb = lumap_core::arcade::player_rgb(assigned_seat.saturating_sub(1));
    let hex_color = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
    serde_json::json!({
        "ok": true,
        "seat": assigned_seat,
        "overflowed_to_crowd": overflowed_to_crowd,
        "is_host": is_host,
        "pad_kind": pad_kind,
        "hex_color": hex_color,
    })
    .to_string()
}

/// Attempts to handle any Batch 6 JSON/static route, returning `Some` when matched.
#[must_use]
pub(super) fn parse_batch6_route(
    role: RemoteRole,
    method: &str,
    path: &str,
    body: &str,
    state: &RemoteState,
    caller_seat: Option<u8>,
) -> Option<ParsedWebRequest> {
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
    if path == "/api/dock" {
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
