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
            "aim",
            "allow_phone_pointer",
            "allow_remote_keyboard",
            "ambient",
            "assistant",
            "auto_locked",
            "beam_dimming",
            "companion",
            "cues",
            "current",
            "dock",
            "game",
            "go",
            "has_lamp",
            "last_night",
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
            "tool_on_wall",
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
    assert_eq!(room["beam_dimming"], Value::Null);
    assert_eq!(show["beam_dimming"], Value::Null);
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
    assert_eq!(wire.as_object().unwrap().len(), 38);
    assert_eq!(wire["aim"], Value::Null);
    assert_eq!(wire["tool_on_wall"], Value::Null);
    assert_eq!(wire["beam_dimming"], Value::Null);
    assert_eq!(wire["last_night"], "");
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

#[test]
fn beam_dimming_and_hands_respect_role_visibility() {
    let mut state = busy();
    state.beam_dimming = Some("Dimming on people: on".into());
    state
        .params
        .insert("/camera/hands".into(), ParamValue::Bool(true));
    let full = wire_state(&state, RemoteRole::Full);
    assert_eq!(full["beam_dimming"], "Dimming on people: on");
    assert_eq!(full["params"]["/camera/hands"], true);
    let room = wire_state(&state, RemoteRole::Room);
    assert_eq!(room["beam_dimming"], Value::Null);
    assert_eq!(room["params"]["/camera/hands"], true);
    for role in [RemoteRole::Show, RemoteRole::Guest, RemoteRole::Game] {
        let wire = wire_state(&state, role);
        assert_eq!(wire["beam_dimming"], Value::Null, "{role:?}");
        assert!(wire["params"].get("/camera/hands").is_none(), "{role:?}");
    }
}

#[test]
fn last_night_note_is_visible_only_to_show_roles_and_clears_when_noted() {
    let mut state = RemoteState {
        name: "Studio".into(),
        last_night: "Projector left has moved since its scan. Live Show Mode stays off until you press Go live.".into(),
        ..RemoteState::default()
    };
    for role in [RemoteRole::Full, RemoteRole::Show] {
        assert_eq!(
            wire_state(&state, role)["last_night"],
            state.last_night,
            "{role:?}"
        );
        let r = super::super::routes::parse_request_with_seat(
            role,
            None,
            None,
            "POST",
            "/api/last-night/noted",
            "{}",
            &state,
        );
        assert_eq!(r.status, 200, "{role:?}");
    }
    for role in [RemoteRole::Room, RemoteRole::Guest, RemoteRole::Game] {
        assert_eq!(wire_state(&state, role)["last_night"], "", "{role:?}");
        let r = super::super::routes::parse_request_with_seat(
            role,
            None,
            None,
            "POST",
            "/api/last-night/noted",
            "{}",
            &state,
        );
        assert_eq!(r.status, 403, "{role:?}");
    }
    state.last_night.clear();
    assert_eq!(wire_state(&state, RemoteRole::Full)["last_night"], "");
    assert_eq!(wire_state(&state, RemoteRole::Show)["last_night"], "");
}

#[test]
fn tool_on_wall_is_visible_to_show_and_room_and_refused_for_guest_and_game() {
    let line = "On the wall: Grid, on projector left.";
    let mut state = RemoteState {
        name: "Studio".into(),
        tool_on_wall: Some(line.into()),
        ..RemoteState::default()
    };
    for role in [RemoteRole::Full, RemoteRole::Show, RemoteRole::Room] {
        assert_eq!(wire_state(&state, role)["tool_on_wall"], line, "{role:?}");
        let r = super::super::routes::parse_request_with_seat(
            role,
            None,
            None,
            "POST",
            "/api/tool/take-off",
            "{}",
            &state,
        );
        assert_eq!(r.status, 200, "{role:?}");
    }
    for role in [RemoteRole::Guest, RemoteRole::Game] {
        assert_eq!(
            wire_state(&state, role)["tool_on_wall"],
            Value::Null,
            "{role:?}"
        );
        let r = super::super::routes::parse_request_with_seat(
            role,
            None,
            None,
            "POST",
            "/api/tool/take-off",
            "{}",
            &state,
        );
        assert_eq!(r.status, 403, "{role:?}");
    }
    state.tool_on_wall = None;
    assert_eq!(
        wire_state(&state, RemoteRole::Full)["tool_on_wall"],
        Value::Null
    );
}

#[test]
fn aim_overlay_serializes_when_present_and_omits_when_none() {
    let mut state = RemoteState::default();
    let raw_none = serde_json::to_string(&state).unwrap();
    assert!(!raw_none.contains("\"aim\""));
    assert_eq!(wire_state(&state, RemoteRole::Full)["aim"], Value::Null);

    state.aim = Some(super::super::types::RemoteAimGuide {
        squares: vec!["seen".into(), "out_of_view".into()],
        arrow: "left".into(),
        words: "Turn it left".into(),
        border_signal: false,
    });
    let raw_some = serde_json::to_string(&state).unwrap();
    assert!(raw_some.contains("\"aim\""));
    for role in [RemoteRole::Full, RemoteRole::Room] {
        let aim = &wire_state(&state, role)["aim"];
        assert_eq!(aim["squares"], json!(["seen", "out_of_view"]));
        assert_eq!(aim["arrow"], "left");
        assert_eq!(aim["words"], "Turn it left");
        assert_eq!(aim["border_signal"], false);
    }
    for role in [RemoteRole::Guest, RemoteRole::Game, RemoteRole::Show] {
        assert_eq!(wire_state(&state, role)["aim"], Value::Null);
    }
}

#[test]
fn only_full_role_receives_host_screen_names() {
    let state = RemoteState {
        screens: vec![super::super::types::RemoteScreenSummary {
            id: "scr-1".into(),
            name: "Private Window".into(),
            covered: false,
        }],
        ..RemoteState::default()
    };
    let full = wire_state(&state, RemoteRole::Full);
    assert_eq!(full["screens"].as_array().unwrap().len(), 1);
    assert_eq!(full["screens"][0]["name"], "Private Window");
    for role in [
        RemoteRole::Room,
        RemoteRole::Show,
        RemoteRole::Guest,
        RemoteRole::Game,
    ] {
        assert_eq!(wire_state(&state, role)["screens"], json!([]), "{role:?}");
    }
}
