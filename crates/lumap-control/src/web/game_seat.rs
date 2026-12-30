//! Game seats, joining, host round-control guards, and crowd watch cookie issuing.

use super::crowd::{handle_crowd_route, CrowdRouteAction};
use super::phones::KnownPhoneSummary;
use super::roles::RemoteRole;
use super::{caller, RemoteState, RequestMeta, Served, FORBIDDEN};

/// True when `role` and `caller_seat` are a non-host phone (`Guest` or `Game`) trying to
/// mutate host-only round controls (`difficulty` between or during rounds, or `restart`).
#[must_use]
pub(super) fn difficulty_blocked_while_running(
    role: RemoteRole,
    caller_seat: Option<u8>,
    state: &RemoteState,
) -> bool {
    !super::roles::may_change_round_in(state.game.as_ref(), caller_seat, role == RemoteRole::Full)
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
    let reply_body = build_game_join_response(&snap, &seat_id, role);
    let join = super::RemoteCommand::GameJoin {
        seat_id,
        is_full: role == RemoteRole::Full,
    };
    let _ = served.tx.send(caller::stamped(
        role,
        caller::said_party(body),
        party_at,
        join,
    ));
    served.wake.notify();
    super::send_http_text(
        request,
        200,
        "application/json",
        reply_body,
        set_cookie.as_deref(),
    );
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
        let watch = super::RemoteCommand::Crowd(CrowdRouteAction::Watch {
            phone_id,
            watching,
            seat_id: Some(code),
            seq,
        });
        let _ = served.tx.send(caller::stamped(
            role,
            caller::said_party(body),
            party_at,
            watch,
        ));
        served.wake.notify();
    }
    super::send_http_text(
        request,
        parsed.status,
        parsed.mime,
        parsed.body,
        set_cookie.as_deref(),
    );
}
