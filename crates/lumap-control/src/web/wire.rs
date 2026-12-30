//! What the page is told: the state as one role sees it, the difference between two such
//! states, and the assistant's new steps. `GET /api/state` answers with the first and the
//! event stream (`/api/v1/events`) sends all three.
//!
//! The view is slim on purpose. The companion's zone report and event feed and the
//! assistant's step history have routes of their own; the page never read them from the
//! state, so they are not in it. Values that only jitter (a countdown's fraction of a second,
//! a moving dot's sixth decimal) are rounded, so a quiet show sends nothing. The style packs
//! the Room tab offers never change while lumap runs, so they go in the first state and in no
//! change after it.

use super::roles::RemoteRole;
use super::{RemoteAmbient, RemoteState, RemoteTransport};
use lumap_core::style_pack::StylePack;
use serde_json::{json, Map, Value};

pub use super::types::{
    PhonePointerAction, PhonePointerInput, PhonePointerMode, RemotePhonePointer, RemoteRoomSurface,
    RemoteWallItem, WallItemAction, WallItemKind, WallItemVerb,
};

/// The keys of the companion's snapshot the page draws.
const COMPANION_KEYS: [&str; 12] = [
    "enabled",
    "mood",
    "placement",
    "position",
    "target",
    "name",
    "turns",
    "listener_line",
    "quiet",
    "ambient_showing",
    "active_undo_count",
    "question",
];

/// Stopped show clock position (seconds), visible only to `Full` and `Show` roles.
pub const STOPPED_AT_PARAM: &str = "/cue/stopped_at";
/// Seconds left in the *Take it back* window after *Stop all*, visible only to `Full` and `Show`.
pub const TAKE_BACK_REMAINING_PARAM: &str = "/cue/take_back_remaining";
/// Control address sent by *Take it back* on the phone remote (`POST /api/param`).
pub const TAKE_BACK_PARAM: &str = "/cue/take_back";
/// Control address sent by *Noted* on the phone remote (`POST /api/last-night/noted`).
pub const LAST_NIGHT_NOTED_PARAM: &str = "/show/last_night_noted";
/// Control address sent by *Take it off* on the phone remote (`POST /api/tool/take-off`).
pub const TAKE_OFF_TOOL_PARAM: &str = "/show/take_off_tool";

/// The state as `role` sees it (with no seat cookie resolved). Every key is always there
/// (`null` when it has nothing), so a later [`diff_wire`] can say that something went away.
#[must_use]
pub fn wire_state(state: &RemoteState, role: RemoteRole) -> Value {
    wire_state_for_seat(state, role, None)
}

/// Everything the phone should see for `role`, tagging `game.self_seat` and scoping any
/// per-seat private player hand to `caller_seat`. Defaults to unpaired (redacts personal notes
/// when *Keep personal on phone* is enabled).
#[must_use]
pub fn wire_state_for_seat(
    state: &RemoteState,
    role: RemoteRole,
    caller_seat: Option<u8>,
) -> Value {
    wire_state_for_caller(state, role, caller_seat, false)
}

/// Everything the phone should see for `role`, with `is_paired` enforcing D12 for
/// *Keep personal on phone* so only paired `Full`/`Room` phones receive private notes and codes.
#[must_use]
pub fn wire_state_for_caller(
    state: &RemoteState,
    role: RemoteRole,
    caller_seat: Option<u8>,
    is_paired: bool,
) -> Value {
    let mut base = wire_state_inner(state, role, is_paired);
    if let (Some(seat), Some(obj)) = (caller_seat, base.as_object_mut()) {
        if let Some(game_obj) = obj.get_mut("game").and_then(Value::as_object_mut) {
            game_obj.insert("self_seat".into(), json!(seat));
            if super::second_screen::authorize_player_private_hand(role, Some(seat), seat).is_ok() {
                if let Some(hand) = state.player_hands.iter().find(|h| h.seat == seat) {
                    if let Ok(hv) = serde_json::to_value(hand) {
                        game_obj.insert("private_hand".into(), hv);
                    }
                }
            }
        }
    }
    base
}

fn wire_params(
    state: &RemoteState,
    role: RemoteRole,
    show: bool,
    active_show: bool,
) -> Map<String, Value> {
    let mut params = Map::new();
    for (address, value) in &state.params {
        if !role.may_see(address) {
            continue;
        }
        let wire_value = match address.as_str() {
            STOPPED_AT_PARAM => {
                if !show || active_show {
                    continue;
                }
                let Some(s) = value.as_f64().filter(|s| s.is_finite() && *s >= 0.0) else {
                    continue;
                };
                json!(s.floor())
            }
            TAKE_BACK_REMAINING_PARAM => {
                if !show || active_show {
                    continue;
                }
                let Some(s) = value.as_f64().filter(|s| s.is_finite() && *s > 0.0) else {
                    continue;
                };
                json!(s.ceil())
            }
            _ => serde_json::to_value(value).unwrap_or(Value::Null),
        };
        params.insert(address.clone(), wire_value);
    }
    params
}

fn wire_state_inner(state: &RemoteState, role: RemoteRole, is_paired: bool) -> Value {
    let show = role.runs_the_show();
    let room = role.runs_the_room();
    let active_show = state.transport.is_some() || state.go.is_some_and(|g| g.running);
    let params = wire_params(state, role, show, active_show);
    let cues = if show {
        serde_json::to_value(&state.cues).unwrap_or(Value::Null)
    } else {
        json!([])
    };
    json!({
        "role": role.slug(),
        "name": state.name,
        "output_names": if show { json!(state.output_names) } else { Value::Null },
        "surface_names": if show || room { json!(state.surface_names) } else { Value::Null },
        "has_lamp": if room || role == RemoteRole::Guest { json!(state.has_lamp) } else { Value::Null },
        "params": params,
        "cues": cues,
        "current": if show { json!(state.current) } else { Value::Null },
        "go": if show { json!(state.go) } else { Value::Null },
        "recording": show && state.recording,
        "wall": if show || room { state.wall.as_str() } else { "" },
        "tool_on_wall": if show || room { json!(state.tool_on_wall) } else { Value::Null },
        "last_night": if show { state.last_night.as_str() } else { "" },
        "transport": state
            .transport
            .filter(|_| show)
            .map_or(Value::Null, |t| wire_transport(&t)),
        "ambient": state
            .ambient
            .as_ref()
            .filter(|_| room)
            .map_or(Value::Null, wire_ambient),
        "companion": state.companion.as_ref().filter(|_| room).map_or(Value::Null, wire_companion),
        "game": state
            .game
            .as_ref()
            .filter(|_| role.plays())
            .map_or(Value::Null, |g| serde_json::to_value(g).unwrap_or(Value::Null)),
        "assistant": state
            .assistant
            .as_ref()
            .filter(|_| role == RemoteRole::Full)
            .map_or(Value::Null, wire_assistant),
        "style_packs": if room { style_packs() } else { Value::Null },
        "room_edges": if room { json!(state.room_edges) } else { Value::Null },
        "moments": if show || room { json!(state.moments) } else { Value::Null },
        "memory_pins": state.memory_pins.as_ref().filter(|_| room).map_or(Value::Null, Clone::clone),
        "room_surfaces": if room { wire_room_surfaces(&state.room_surfaces) } else { Value::Null },
        "wall_items": if room { json!(state.wall_items) } else { Value::Null },
        "phone_pointers": if room || role.plays() { wire_phone_pointers(&state.phone_pointers) } else { Value::Null },
        "dock": state.dock.as_ref().filter(|_| room).map_or(Value::Null, |d| serde_json::to_value(d).unwrap_or(Value::Null)),
        "sketch": wire_sketch(state, role),
        "soundboard": if room { serde_json::to_value(&state.soundboard).unwrap_or(Value::Null) } else { Value::Null },
        "shortcuts": if room { json!(state.shortcuts.iter().map(super::soundboard::public_shortcut_view).collect::<Vec<_>>()) } else { Value::Null },
        "private_inbox": super::second_screen::wire_private_inbox_for_caller(
            Some(&state.private_inbox),
            state.keep_personal_on_phone,
            role,
            is_paired,
        ),
        "screens": if role == RemoteRole::Full { state.screens.as_slice() } else { &[] },
        "window": state.window.wire(role),
        "allow_phone_pointer": role == RemoteRole::Full && state.couch_policy.allow_phone_pointer,
        "allow_remote_keyboard": room && state.couch_policy.allow_remote_keyboard,
        "auto_locked": role == RemoteRole::Full && state.auto_locked,
        "beam_dimming": if role == RemoteRole::Full { json!(state.beam_dimming) } else { Value::Null },
        "aim": state
            .aim
            .as_ref()
            .filter(|_| room || role == RemoteRole::Full)
            .map_or(Value::Null, |a| serde_json::to_value(a).unwrap_or(Value::Null)),
        "secure_port": state.secure_port,
    })
}

/// The sketchpad as `role` sees it: the owner's view, scoped per role
/// ([`super::sketchpad::sketch_view_for_role`]), so a guest's page is never sent the labels
/// of the wall items or the strokes of walls it may not draw on.
fn wire_sketch(state: &RemoteState, role: RemoteRole) -> Value {
    let Some(owners) = state.sketch.as_ref() else {
        return Value::Null;
    };
    let none = lumap_core::sketchpad::SketchConfig::default();
    let cfg = state.sketch_config.as_ref().unwrap_or(&none);
    super::sketchpad::sketch_view_for_role(owners, cfg, role)
}

fn round3(v: f64) -> f64 {
    if v.is_finite() {
        (v * 1000.0).round() / 1000.0
    } else {
        0.0
    }
}

fn wire_room_surfaces(surfaces: &[RemoteRoomSurface]) -> Value {
    Value::Array(
        surfaces
            .iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "name": s.name,
                    "rect": s.rect.map(round3),
                })
            })
            .collect(),
    )
}

fn wire_phone_pointers(pointers: &[RemotePhonePointer]) -> Value {
    Value::Array(
        pointers
            .iter()
            .map(|p| {
                json!({
                    "slot": p.slot,
                    "client_id": p.client_id,
                    "label": p.label,
                    "mode": p.mode,
                    "active": p.active,
                    "locked_beam": p.locked_beam,
                    "x": round3(p.x),
                    "y": round3(p.y),
                    "rgb": p.rgb,
                    "aim_surface_id": p.aim_surface_id,
                    "aim_piece_id": p.aim_piece_id,
                    "grabbing_id": p.grabbing_id,
                })
            })
            .collect(),
    )
}

/// Every style pack the core has, in its order, as `{name, label}` for the Room tab's menu.
fn style_packs() -> Value {
    StylePack::ALL
        .iter()
        .map(|p| json!({ "name": p.name(), "label": p.label() }))
        .collect()
}

/// The ambient scene for the page: the countdown in whole seconds, and no light reading.
fn wire_ambient(a: &RemoteAmbient) -> Value {
    json!({
        "showing": a.showing,
        "held": a.held,
        "enabled": a.enabled,
        "level": a.level,
        "next_in": a.next_in.filter(|s| s.is_finite()).map(f64::ceil),
        "has_sound": a.has_sound,
        "sound": a.sound,
        "sound_level": a.sound_level,
        "style_pack": a.style_pack,
        "presence_state": a.presence_state,
        "override": a.override_on,
        "override_line": a.override_line,
        "night_active": a.night_active,
        "night_phase": a.night_phase,
        "has_followers": a.has_followers,
        "followers_pinned": a.followers_pinned,
        "grab_enabled": a.grab_enabled,
        "grab_status": a.grab_status,
        "focus_active": a.focus_active,
        "friends": a.friends,
        "custom_atmospheres": a.custom_atmospheres,
    })
}

/// A running show's place for the page, in whole seconds, so a playing show sends one change
/// a second and not one a frame.
fn wire_transport(t: &RemoteTransport) -> Value {
    let whole = |s: f64| {
        if s.is_finite() {
            s.max(0.0).floor()
        } else {
            0.0
        }
    };
    json!({
        "paused": t.paused,
        "position": whole(t.position),
        "length": t.length.filter(|s| s.is_finite() && *s > 0.0).map(f64::ceil),
    })
}

/// The companion for the page: on or off, mood, where it is and is going, and the zones it
/// keeps out of. `GET /api/companion` still gives the whole snapshot.
fn wire_companion(full: &Value) -> Value {
    let mut out = Map::new();
    for key in COMPANION_KEYS {
        let value = full.get(key).cloned().unwrap_or(Value::Null);
        out.insert(key.to_string(), round_point(value));
    }
    let zones: Vec<Value> = full
        .get("dead_zones")
        .and_then(Value::as_array)
        .map(|zones| {
            zones
                .iter()
                .filter_map(|z| z.get("rect"))
                .map(|rect| json!({ "rect": rect }))
                .collect()
        })
        .unwrap_or_default();
    out.insert("dead_zones".into(), Value::Array(zones));
    Value::Object(out)
}

/// A `[x, y]` pair rounded to a thousandth of the wall; anything else untouched.
fn round_point(value: Value) -> Value {
    match value {
        Value::Array(items) if items.iter().all(Value::is_number) => Value::Array(
            items
                .into_iter()
                .map(|n| {
                    n.as_f64()
                        .map_or(n, |f| json!((f * 1000.0).round() / 1000.0))
                })
                .collect(),
        ),
        other => other,
    }
}

/// The assistant for the page: everything but its step history, which the stream sends once
/// (see [`ask_batch`]) and `GET /remote/assistant` serves in full.
fn wire_assistant(full: &Value) -> Value {
    match full {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| key.as_str() != "events")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// What changed from `prev` to `next`, both from [`wire_state`]: `set` holds the top-level
/// keys with a new value, `params` the addresses with a new value, `gone` the addresses that
/// are no longer there. `None` when nothing changed.
#[must_use]
pub fn diff_wire(prev: &Value, next: &Value) -> Option<Value> {
    let empty = Map::new();
    let before = prev.as_object().unwrap_or(&empty);
    let after = next.as_object().unwrap_or(&empty);
    let set: Map<String, Value> = after
        .iter()
        .filter(|(key, value)| key.as_str() != "params" && before.get(key.as_str()) != Some(*value))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let params_of = |state: &Map<String, Value>| {
        state
            .get("params")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let (old, new) = (params_of(before), params_of(after));
    let params: Map<String, Value> = new
        .iter()
        .filter(|(address, value)| old.get(address.as_str()) != Some(*value))
        .map(|(address, value)| (address.clone(), value.clone()))
        .collect();
    let gone: Vec<Value> = old
        .keys()
        .filter(|address| !new.contains_key(address.as_str()))
        .map(|address| Value::String(address.clone()))
        .collect();
    let mut out = Map::new();
    if !set.is_empty() {
        out.insert("set".into(), Value::Object(set));
    }
    if !params.is_empty() {
        out.insert("params".into(), Value::Object(params));
    }
    if !gone.is_empty() {
        out.insert("gone".into(), Value::Array(gone));
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// The assistant's steps a stream has not sent yet. `sent` is the last sequence number it
/// sent and is moved on. When the assistant's numbering starts again (a new session: its
/// latest number is below `sent`), everything is sent again with `reset` set, so the page
/// drops what it shows instead of waiting for a number that will never come.
#[must_use]
pub fn ask_batch(assistant: Option<&Value>, sent: &mut u64) -> Option<Value> {
    let assistant = assistant?;
    let seq_of = |event: &Value| event.get("seq").and_then(Value::as_u64);
    let events: &[Value] = assistant
        .get("events")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let latest = assistant
        .get("latest_seq")
        .and_then(Value::as_u64)
        .or_else(|| events.iter().filter_map(seq_of).max())
        .unwrap_or(0);
    let reset = latest < *sent;
    if reset {
        *sent = 0;
    }
    let fresh: Vec<Value> = events
        .iter()
        .filter(|event| seq_of(event).is_some_and(|seq| seq > *sent))
        .cloned()
        .collect();
    if fresh.is_empty() && !reset {
        return None;
    }
    *sent = latest.max(fresh.iter().filter_map(seq_of).max().unwrap_or(0));
    Some(json!({ "latest_seq": latest, "reset": reset, "events": fresh }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "wire_tests.rs"]
mod tests;
