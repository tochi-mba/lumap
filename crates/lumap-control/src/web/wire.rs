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

/// The state as `role` sees it (with no seat cookie resolved). Every key is always there
/// (`null` when it has nothing), so a later [`diff_wire`] can say that something went away.
#[must_use]
pub fn wire_state(state: &RemoteState, role: RemoteRole) -> Value {
    wire_state_for_seat(state, role, None)
}

/// Everything the phone should see for `role`, tagging `game.self_seat` and scoping any
/// per-seat private player hand to `caller_seat`.
#[must_use]
pub fn wire_state_for_seat(
    state: &RemoteState,
    role: RemoteRole,
    caller_seat: Option<u8>,
) -> Value {
    let mut base = wire_state_inner(state, role);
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

fn wire_state_inner(state: &RemoteState, role: RemoteRole) -> Value {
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
        "private_inbox": super::second_screen::wire_private_inbox(
            Some(&state.private_inbox),
            state.keep_personal_on_phone,
            role,
        ),
        "screens": state.screens,
        "window": state.window.wire(role),
        "allow_phone_pointer": role == RemoteRole::Full && state.couch_policy.allow_phone_pointer,
        "allow_remote_keyboard": room && state.couch_policy.allow_remote_keyboard,
        "auto_locked": role == RemoteRole::Full && state.auto_locked,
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
mod tests {
    use super::*;
    use crate::web::{RemoteCue, RemoteGame};
    use lumap_core::params::ParamValue;

    fn busy() -> RemoteState {
        let mut state = RemoteState {
            name: "Studio".into(),
            current: Some(1),
            recording: true,
            ..RemoteState::default()
        };
        for (address, value) in [
            ("/show/master", ParamValue::Number(0.8)),
            ("/show/blackout", ParamValue::Bool(false)),
            ("/surface/wall/opacity", ParamValue::Number(1.0)),
            ("/ambient/level", ParamValue::Number(0.5)),
            ("/lightbar/r", ParamValue::Number(0.25)),
            ("/lightbar/mode", ParamValue::Text("manual".into())),
        ] {
            state.params.insert(address.into(), value);
        }
        state.cues.push(RemoteCue {
            id: "c1".into(),
            name: "Opening".into(),
            fade: 2.0,
        });
        state.ambient = Some(RemoteAmbient {
            showing: true,
            level: 0.5,
            next_in: Some(11.25),
            room_light_luma: Some(0.41),
            ..RemoteAmbient::default()
        });
        state.companion = Some(json!({
            "protocol": "lumap.companion.v1",
            "enabled": true,
            "mood": "happy",
            "placement": "wall",
            "position": [0.123_456, 0.5],
            "target": Value::Null,
            "constraints": { "max_blur_px": 4 },
            "safe_spots": [[0.1, 0.1]],
            "dead_zones": [
                { "id": "dz1", "label": "Window", "rect": [0.1, 0.1, 0.2, 0.2], "reason": "window" },
                { "id": "broken" }
            ],
        }));
        state.companion_zones = Some(json!({ "surfaces": ["wall"], "dead_zones": [] }));
        state.companion_events = Some(json!({ "latest_seq": 3, "events": [{ "seq": 3 }] }));
        state.game = Some(RemoteGame {
            active: true,
            builtin: true,
            score: 120,
            lives: 3,
            wave: 2,
            ..RemoteGame::default()
        });
        state.assistant = Some(json!({
            "running": true,
            "cost_usd": 0.12,
            "max_budget_usd": 1.0,
            "latest_seq": 2,
            "events": [
                { "seq": 1, "kind": "prompt", "title": "Asked", "detail": "Align" },
                { "seq": 2, "kind": "step", "title": "Scan", "detail": "" }
            ],
            "pending_approval": { "id": "req-1", "action": "apply", "summary": "Snap", "uses_photo": true },
        }));
        state
    }

    #[test]
    fn a_running_show_and_an_override_reach_the_roles_that_run_them() {
        let mut state = busy();
        state.transport = Some(RemoteTransport {
            paused: true,
            position: 65.7,
            length: Some(179.2),
        });
        state.ambient = Some(RemoteAmbient {
            presence_state: Some("resting".into()),
            override_on: true,
            override_line: Some("Manual override active -- automation paused (fader).".into()),
            ..RemoteAmbient::default()
        });
        let full = wire_state(&state, RemoteRole::Full);
        // Whole seconds, so a playing show changes the state once a second.
        assert_eq!(
            full["transport"],
            json!({ "paused": true, "position": 65.0, "length": 180.0 })
        );
        assert_eq!(full["ambient"]["presence_state"], "resting");
        assert_eq!(full["ambient"]["override"], true);
        assert!(full["ambient"]["override_line"]
            .as_str()
            .unwrap()
            .starts_with("Manual override"));
        let show = wire_state(&state, RemoteRole::Show);
        assert_eq!(show["transport"]["paused"], true);
        // The page names the cue GO and Back fade to: lumap says which, to the links that run it.
        state.go = Some(super::super::RemoteGo {
            next: Some(2),
            back: None,
            running: true,
            countdown: Some(5),
        });
        let show = wire_state(&state, RemoteRole::Show);
        assert_eq!(
            show["go"],
            json!({ "next": 2, "back": null, "running": true, "countdown": 5 })
        );
        for role in [RemoteRole::Room, RemoteRole::Guest, RemoteRole::Game] {
            assert_eq!(wire_state(&state, role)["go"], Value::Null, "{role:?}");
        }
        let show = wire_state(&state, RemoteRole::Show);
        assert_eq!(show["ambient"], Value::Null);
        let room = wire_state(&state, RemoteRole::Room);
        assert_eq!(
            room["transport"],
            Value::Null,
            "the room does not run the show"
        );
        assert_eq!(room["ambient"]["override"], true);
        // A show with no end has no bar's end; nothing running is nothing at all.
        state.transport = Some(RemoteTransport {
            paused: false,
            position: f64::NAN,
            length: None,
        });
        let open = wire_state(&state, RemoteRole::Full);
        assert_eq!(
            open["transport"],
            json!({ "paused": false, "position": 0.0, "length": null })
        );
        state.transport = None;
        assert_eq!(
            wire_state(&state, RemoteRole::Full)["transport"],
            Value::Null
        );
    }

    #[test]
    fn the_full_view_is_slim() {
        let wire = wire_state(&busy(), RemoteRole::Full);
        let mut keys: Vec<&str> = wire
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "allow_phone_pointer",
                "allow_remote_keyboard",
                "ambient",
                "assistant",
                "auto_locked",
                "companion",
                "cues",
                "current",
                "dock",
                "game",
                "go",
                "has_lamp",
                "memory_pins",
                "moments",
                "name",
                "output_names",
                "params",
                "phone_pointers",
                "private_inbox",
                "recording",
                "role",
                "room_edges",
                "room_surfaces",
                "screens",
                "secure_port",
                "shortcuts",
                "sketch",
                "soundboard",
                "style_packs",
                "surface_names",
                "transport",
                "wall",
                "wall_items",
                "window"
            ],
            "no companion_zones, no companion_events"
        );
        assert_eq!(wire["role"], "full");
        assert_eq!(wire["name"], "Studio");
        assert_eq!(wire["current"], 1);
        assert_eq!(wire["recording"], true);
        assert_eq!(wire["cues"][0]["id"], "c1");
        assert_eq!(wire["params"]["/show/master"], 0.8);
        assert_eq!(wire["params"]["/lightbar/mode"], "manual");
        // The countdown ticks once a second, and the light reading is not the page's business.
        assert_eq!(wire["ambient"]["next_in"], 12.0);
        assert!(wire["ambient"].get("room_light_luma").is_none());
        assert_eq!(wire["ambient"]["showing"], true);
        // The companion: what the page draws, rounded, and nothing else.
        let companion = wire["companion"].as_object().unwrap();
        assert_eq!(companion.len(), 13);
        assert_eq!(
            wire["companion"]["question"],
            Value::Null,
            "none waits, and it says so"
        );
        assert_eq!(wire["companion"]["position"], json!([0.123, 0.5]));
        assert_eq!(wire["companion"]["target"], Value::Null);
        assert_eq!(
            wire["companion"]["dead_zones"],
            json!([{ "rect": [0.1, 0.1, 0.2, 0.2] }])
        );
        // The assistant: its state without the history.
        assert!(wire["assistant"].get("events").is_none());
        assert_eq!(wire["assistant"]["latest_seq"], 2);
        assert_eq!(wire["assistant"]["pending_approval"]["uses_photo"], true);
        assert_eq!(wire["game"]["score"], 120);
        assert_eq!(
            wire["game"]["difficulty"], "chill",
            "Chill unless the show chose"
        );
        // The style packs: every one the core has, a name and a label each, and nothing more.
        let packs = wire["style_packs"].as_array().unwrap();
        assert_eq!(packs.len(), StylePack::ALL.len());
        assert_eq!(packs[0], json!({ "name": "minimal", "label": "Minimal" }));
        assert!(packs.iter().all(|p| p.as_object().unwrap().len() == 2));
        assert!(serde_json::to_string(packs).unwrap().len() < 600);
        let text = serde_json::to_string(&wire).unwrap();
        for bloat in ["companion_zones", "companion_events", "safe_spots", "Asked"] {
            assert!(!text.contains(bloat), "{bloat} is still in the state");
        }
    }

    #[test]
    fn each_role_sees_only_its_part() {
        let state = busy();
        let show = wire_state(&state, RemoteRole::Show);
        assert_eq!(show["cues"].as_array().unwrap().len(), 1);
        assert_eq!(show["recording"], true);
        assert!(show["params"].get("/ambient/level").is_none());
        assert!(show["params"].get("/show/master").is_some());
        for key in [
            "ambient",
            "companion",
            "game",
            "assistant",
            "style_packs",
            "room_edges",
            "room_surfaces",
            "wall_items",
            "phone_pointers",
        ] {
            assert_eq!(show[key], Value::Null, "show sees {key}");
        }

        let room = wire_state(&state, RemoteRole::Room);
        assert_eq!(room["cues"], json!([]));
        assert_eq!(room["current"], Value::Null);
        assert_eq!(room["recording"], false);
        assert!(room["ambient"].is_object() && room["companion"].is_object());
        assert_eq!(
            room["style_packs"].as_array().unwrap().len(),
            StylePack::ALL.len()
        );
        assert_eq!(room["game"], Value::Null);
        assert_eq!(room["assistant"], Value::Null);
        // Whoever may ask for a big moment is told which there are.
        assert_eq!(
            (&show["moments"], &room["moments"]),
            (&json!([]), &json!([]))
        );
        for role in [RemoteRole::Guest, RemoteRole::Game] {
            assert_eq!(wire_state(&state, role)["moments"], Value::Null);
        }
        assert!(room["params"].get("/show/master").is_none());
        assert!(room["params"].get("/show/blackout").is_some());

        let guest = wire_state(&state, RemoteRole::Guest);
        let seen = |wire: &Value| {
            let mut keys: Vec<String> = wire["params"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
            keys.sort_unstable();
            keys
        };
        assert_eq!(
            seen(&guest),
            ["/lightbar/mode", "/lightbar/r", "/show/blackout"]
        );
        assert!(guest["game"].is_object());
        assert_eq!(guest["ambient"], Value::Null);
        assert_eq!(guest["role"], "guest");

        let game = wire_state(&state, RemoteRole::Game);
        assert_eq!(seen(&game), ["/show/blackout"]);
        assert!(game["game"].is_object());
        // Every phone that plays is told the difficulty, so its switch shows the same one.
        assert_eq!(game["game"]["difficulty"], guest["game"]["difficulty"]);
        assert_eq!(game["cues"], json!([]));
    }

    #[test]
    fn an_empty_state_has_every_key() {
        let wire = wire_state(&RemoteState::default(), RemoteRole::Full);
        // The very keys of a busy one: nothing is left out for being empty.
        let keys =
            |wire: &Value| -> Vec<String> { wire.as_object().unwrap().keys().cloned().collect() };
        assert_eq!(keys(&wire), keys(&wire_state(&busy(), RemoteRole::Full)));
        assert_eq!(wire.as_object().unwrap().len(), 34);
        assert_eq!(wire["secure_port"], Value::Null, "no secure door, no port");
        assert_eq!(wire["ambient"], Value::Null);
        assert_eq!(wire["memory_pins"], Value::Null);
        assert_eq!(wire["room_surfaces"], json!([]));
        assert_eq!(wire["wall_items"], json!([]));
        assert_eq!(wire["phone_pointers"], json!([]));
        assert_eq!(wire["assistant"], Value::Null);
        assert_eq!(wire["current"], Value::Null);
        assert_eq!(wire["params"], json!({}));
        // An assistant that is not an object passes through; a companion without zones has none.
        let odd = RemoteState {
            assistant: Some(json!("off")),
            companion: Some(json!({ "enabled": false, "position": ["left", 1] })),
            ..RemoteState::default()
        };
        let wire = wire_state(&odd, RemoteRole::Full);
        assert_eq!(wire["assistant"], "off");
        assert_eq!(wire["companion"]["dead_zones"], json!([]));
        assert_eq!(wire["companion"]["position"], json!(["left", 1]));
    }

    #[test]
    fn a_diff_names_only_what_changed() {
        let before = busy();
        let a = wire_state(&before, RemoteRole::Full);
        assert_eq!(diff_wire(&a, &a), None, "nothing changed, nothing sent");

        let mut after = before.clone();
        after.current = Some(0);
        after.recording = false;
        after
            .params
            .insert("/show/master".into(), ParamValue::Number(0.25));
        after.params.remove("/surface/wall/opacity");
        after
            .params
            .insert("/surface/door/opacity".into(), ParamValue::Number(1.0));
        after.ambient = None;
        let b = wire_state(&after, RemoteRole::Full);
        let patch = diff_wire(&a, &b).unwrap();
        assert_eq!(
            patch,
            json!({
                "set": { "ambient": null, "current": 0, "recording": false },
                "params": { "/show/master": 0.25, "/surface/door/opacity": 1.0 },
                "gone": ["/surface/wall/opacity"],
            })
        );

        // A countdown that moved by less than a second is no change at all.
        let mut ticking = before.clone();
        if let Some(ambient) = ticking.ambient.as_mut() {
            ambient.next_in = Some(11.9);
            ambient.room_light_luma = Some(0.2);
        }
        assert_eq!(diff_wire(&a, &wire_state(&ticking, RemoteRole::Full)), None);

        // Only parameters: no `set`. Only a key: no `params`.
        let mut one = before.clone();
        one.params
            .insert("/show/blackout".into(), ParamValue::Bool(true));
        assert_eq!(
            diff_wire(&a, &wire_state(&one, RemoteRole::Full)).unwrap(),
            json!({ "params": { "/show/blackout": true } })
        );
        let mut named = before;
        named.name = "Other".into();
        assert_eq!(
            diff_wire(&a, &wire_state(&named, RemoteRole::Full)).unwrap(),
            json!({ "set": { "name": "Other" } })
        );
        // Values that are not objects still give an answer rather than a panic.
        assert_eq!(diff_wire(&json!(1), &json!(2)), None);
    }

    #[test]
    fn the_assistant_steps_are_sent_once_and_again_after_a_reset() {
        let state = busy();
        let assistant = state.assistant.as_ref();
        let mut sent = 0;
        let first = ask_batch(assistant, &mut sent).unwrap();
        assert_eq!(first["events"].as_array().unwrap().len(), 2);
        assert_eq!(first["latest_seq"], 2);
        assert_eq!(first["reset"], false);
        assert_eq!(sent, 2);
        assert_eq!(ask_batch(assistant, &mut sent), None, "nothing new");

        // A page that already has step 1 is sent only step 2.
        let mut sent = 1;
        let rest = ask_batch(assistant, &mut sent).unwrap();
        assert_eq!(
            rest["events"],
            json!([{ "seq": 2, "kind": "step", "title": "Scan", "detail": "" }])
        );
        assert_eq!(sent, 2);

        // The app started again: its numbering is back at 1 while the page waits past 40.
        let mut sent = 40;
        let again = ask_batch(assistant, &mut sent).unwrap();
        assert_eq!(again["reset"], true);
        assert_eq!(again["events"].as_array().unwrap().len(), 2);
        assert_eq!(sent, 2);

        // A reset with no steps yet still tells the page to start over.
        let fresh = json!({ "latest_seq": 0, "events": [] });
        let mut sent = 9;
        let cleared = ask_batch(Some(&fresh), &mut sent).unwrap();
        assert_eq!(
            cleared,
            json!({ "latest_seq": 0, "reset": true, "events": [] })
        );
        assert_eq!(sent, 0);

        // No assistant, or one with nothing to say and no numbers: nothing.
        let mut sent = 0;
        assert_eq!(ask_batch(None, &mut sent), None);
        assert_eq!(
            ask_batch(Some(&json!({ "running": false })), &mut sent),
            None
        );
        // Steps without `latest_seq` are numbered by the steps themselves.
        let loose = json!({ "events": [{ "seq": 5, "title": "Step" }, { "title": "no number" }] });
        let batch = ask_batch(Some(&loose), &mut sent).unwrap();
        assert_eq!(batch["latest_seq"], 5);
        assert_eq!(batch["events"].as_array().unwrap().len(), 1);
        assert_eq!(sent, 5);
    }

    #[test]
    fn stopped_and_take_back_reach_only_show_roles_and_drop_when_expired_or_running() {
        let mut state = busy();
        state
            .params
            .insert(STOPPED_AT_PARAM.into(), ParamValue::Number(102.7));
        state
            .params
            .insert(TAKE_BACK_REMAINING_PARAM.into(), ParamValue::Number(8.2));
        state.transport = None;
        state.go = Some(super::super::RemoteGo {
            next: Some(0),
            back: None,
            running: false,
            countdown: None,
        });

        for role in [RemoteRole::Full, RemoteRole::Show] {
            let wire = wire_state(&state, role);
            assert_eq!(wire["params"][STOPPED_AT_PARAM], json!(102.0), "{role:?}");
            assert_eq!(
                wire["params"][TAKE_BACK_REMAINING_PARAM],
                json!(9.0),
                "{role:?}"
            );
        }
        for role in [RemoteRole::Room, RemoteRole::Guest, RemoteRole::Game] {
            let wire = wire_state(&state, role);
            assert!(wire["params"].get(STOPPED_AT_PARAM).is_none(), "{role:?}");
            assert!(
                wire["params"].get(TAKE_BACK_REMAINING_PARAM).is_none(),
                "{role:?}"
            );
        }

        // Fractional countdown ticks within the same second emit no diff patch.
        let mut ticked = state.clone();
        ticked
            .params
            .insert(TAKE_BACK_REMAINING_PARAM.into(), ParamValue::Number(8.9));
        let before = wire_state(&state, RemoteRole::Show);
        assert_eq!(
            diff_wire(&before, &wire_state(&ticked, RemoteRole::Show)),
            None
        );

        // Once expired, Take it back disappears via `gone` while stopped_at remains.
        let mut expired = state.clone();
        expired
            .params
            .insert(TAKE_BACK_REMAINING_PARAM.into(), ParamValue::Number(0.0));
        let patch = diff_wire(&before, &wire_state(&expired, RemoteRole::Show)).unwrap();
        assert_eq!(patch, json!({ "gone": [TAKE_BACK_REMAINING_PARAM] }));

        // Once the show runs again, both stopped fields are dropped.
        let mut resumed = state;
        resumed.transport = Some(RemoteTransport {
            paused: false,
            position: 103.0,
            length: Some(180.0),
        });
        let after = wire_state(&resumed, RemoteRole::Full);
        assert!(after["params"].get(STOPPED_AT_PARAM).is_none());
        assert!(after["params"].get(TAKE_BACK_REMAINING_PARAM).is_none());
    }
}
