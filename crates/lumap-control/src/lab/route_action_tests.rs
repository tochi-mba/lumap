//! Wire-format and validation tests for scan, ambient, game, surface, and companion actions.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::routes::check;
use super::{Action, BuiltinGame, Hold, Keep};
use lumap_core::command::Command;
use serde_json::json;

/// The actions that make, lay and align pictures from the scan (a second list: one `json!`
/// that long passes the macro's recursion limit).
#[test]
fn the_wire_format_of_the_scan_actions() {
    let wire = json!([
        {"do": "balance_levels"},
        {"do": "across_room", "source": "film"},
        {"do": "share_picture", "surfaces": ["a", "b"]},
        {"do": "own_picture"},
        {"do": "seek", "source": "film", "seconds": 69.2},
        {"do": "square_surface", "surface": "box"},
        {"do": "square_surface", "surface": "box", "checker": true},
        {"do": "follow_camera", "dx": 6.5, "dy": -3},
        {"do": "room_edge", "edge": "Long ledge, upper left", "on": true, "look": "line"},
        {"do": "room_edge", "on": false},
        {"do": "pin", "surface": "face", "name": "nose", "at": [0.4, 0.3]},
        {"do": "unpin", "surface": "face", "name": "nose"},
        {"do": "camera", "hold": true},
        {"do": "camera", "device": "camera 2", "hold": 90},
        {"do": "camera", "hold": false},
        {"do": "camera", "busy": true},
        {"do": "new", "keep": "outputs"},
        {"do": "recording", "on": true, "name": "take one"},
    ]);
    let expected = vec![
        Action::BalanceLevels,
        Action::AcrossRoom {
            surfaces: Vec::new(),
            source: Some("film".into()),
        },
        Action::SharePicture {
            surfaces: vec!["a".into(), "b".into()],
            source: None,
        },
        Action::OwnPicture {
            surfaces: Vec::new(),
        },
        Action::Seek {
            source: "film".into(),
            seconds: 69.2,
        },
        Action::SquareSurface {
            surface: "box".into(),
            checker: false,
        },
        Action::SquareSurface {
            surface: "box".into(),
            checker: true,
        },
        Action::FollowCamera { dx: 6.5, dy: -3.0 },
        Action::RoomEdge {
            edge: Some("Long ledge, upper left".into()),
            projector: None,
            on: true,
            look: Some("line".into()),
        },
        Action::RoomEdge {
            edge: None,
            projector: None,
            on: false,
            look: None,
        },
        Action::Pin {
            surface: "face".into(),
            name: "nose".into(),
            at: [0.4, 0.3],
        },
        Action::Unpin {
            surface: "face".into(),
            name: "nose".into(),
        },
        Action::Camera {
            device: None,
            camera: None,
            hold: Some(Hold::On(true)),
            busy: None,
        },
        Action::Camera {
            device: Some("camera 2".into()),
            camera: None,
            hold: Some(Hold::For(90.0)),
            busy: None,
        },
        Action::Camera {
            device: None,
            camera: None,
            hold: Some(Hold::On(false)),
            busy: None,
        },
        Action::Camera {
            device: None,
            camera: None,
            hold: None,
            busy: Some(true),
        },
        Action::New {
            keep: Some(Keep::Outputs),
        },
        Action::Recording {
            on: true,
            name: Some("take one".into()),
        },
    ];
    let actions: Vec<Action> = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(actions, expected);
    let again: Vec<Action> =
        serde_json::from_value(serde_json::to_value(&actions).unwrap()).unwrap();
    assert_eq!(again, expected, "what serialises reads back the same");
}

#[test]
fn the_wire_format_of_the_ambient_actions() {
    use lumap_core::project::{BlendMode, ClockFace, SourceKind};
    let wire = json!([
        {"do": "ambient", "enabled": true, "after": 20, "fade": 3, "level": 0.8},
        {"do": "ambient", "on": true},
        {"do": "ambient", "hold": false},
        {"do": "ambient_put", "surface": "lamp", "content": {"kind": "clock"}},
        {"do": "ambient_put", "id": "glow", "surface": "door", "look": "Aurora",
         "opacity": 0.5, "blend": "add"},
        {"do": "ambient_put", "surface": "box", "source": "film"},
        {"do": "ambient_remove", "id": "glow"},
        {"do": "ambient_clear"},
        {"do": "ambient_keep_wall"},
        {"do": "add_source", "content": {"kind": "clock", "face": "digital", "seconds": false}},
        {"do": "set_content", "surface": "box", "source": "film"},
    ]);
    let actions: Vec<Action> = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(actions.len(), 11);
    assert_eq!(
        actions[0],
        Action::Ambient {
            enabled: Some(true),
            on: None,
            hold: None,
            after: Some(20.0),
            fade: Some(3.0),
            level: Some(0.8),
            hour: None,
            sound: None,
            sound_level: None,
        }
    );
    assert_eq!(
        actions[3],
        Action::AmbientPut {
            id: None,
            surface: "lamp".into(),
            source: None,
            look: None,
            content: Some(SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: None,
            blend: None,
            when: None,
            from: None,
            until: None,
            sound: None,
        }
    );
    let timed: Vec<Action> = serde_json::from_value(json!([
        {"do": "ambient", "hour": 23.5},
        {"do": "ambient", "hour": null},
        {"do": "ambient", "on": true},
        {"do": "ambient_put", "surface": "room", "source": "film", "when": "golden"},
        {"do": "ambient_put", "surface": "room", "source": "film", "from": 22, "until": 6.5},
        {"do": "ambient_put", "surface": "room", "source": "film", "when": "always"},
    ]))
    .unwrap();
    let held = |a: &Action| match a {
        Action::Ambient { hour, .. } => *hour,
        _ => None,
    };
    // An hour held, the clock given back, and nothing said about the hour at all.
    assert_eq!(held(&timed[0]), Some(Some(23.5)));
    assert_eq!(held(&timed[1]), Some(None));
    assert_eq!(held(&timed[2]), None);
    assert!(matches!(
        &timed[3],
        Action::AmbientPut { when: Some(w), from: None, until: None, .. } if w == "golden"
    ));
    assert!(matches!(
        &timed[4],
        Action::AmbientPut {
            when: None,
            from: Some(_),
            until: Some(_),
            ..
        }
    ));
    assert!(check(&timed).is_ok());
    assert!(matches!(
        &actions[4],
        Action::AmbientPut { blend: Some(BlendMode::Add), opacity: Some(o), .. } if (*o - 0.5).abs() < 1e-12
    ));
    assert!(check(&actions).is_ok());
    for bad in [
        json!([{"do": "ambient", "after": -1}]),
        json!([{"do": "ambient", "hour": 25}]),
        json!([{"do": "ambient", "hour": -1}]),
        json!([{"do": "ambient_put", "surface": "lamp", "source": "film", "when": "teatime"}]),
        json!([{"do": "ambient_put", "surface": "lamp", "source": "film", "from": 6}]),
        json!([{"do": "ambient_put", "surface": "lamp", "source": "film", "from": 6, "until": 30}]),
        json!([{"do": "ambient_put", "surface": "lamp", "source": "film", "when": "dawn",
                "from": 6, "until": 9}]),
        json!([{"do": "ambient_put", "surface": "lamp"}]),
        json!([{"do": "ambient_put", "surface": "lamp", "look": "Aurora", "source": "film"}]),
        json!([{"do": "ambient_put", "surface": "lamp", "source": "film", "opacity": 2}]),
    ] {
        let actions: Vec<Action> = serde_json::from_value(bad.clone()).unwrap();
        assert!(check(&actions).is_err(), "{bad}");
    }
    assert!(serde_json::from_value::<Vec<Action>>(json!([{"do": "ambient", "speed": 1}])).is_err());
}

#[test]
fn the_wire_format_of_game_and_lamp_actions() {
    let wire = json!([
        {"do": "game", "builtin": true, "rumble": "portal"},
        {"do": "game", "restart": true, "export": "C:/tmp/kit"},
        {"do": "game", "enabled": false, "sender": "my-game"},
        {"do": "game", "builtin": "Light Chase"},
        {"do": "game", "builtin": false},
        {"do": "lamp", "mode": "ambient", "ambient": "light_bridge", "effect": "solid", "brightness": 85, "rgb": [255, 160, 72]}
    ]);
    let actions: Vec<Action> = serde_json::from_value(wire).unwrap();
    assert_eq!(actions.len(), 6);
    assert!(check(&actions).is_ok());
    let commands: Vec<Option<Command>> = actions
        .iter()
        .map(|a| match a {
            Action::Game { builtin, .. } => builtin.as_ref().map(BuiltinGame::command),
            _ => None,
        })
        .collect();
    assert_eq!(commands[0], Some(Command::PlayRoomBreaker));
    assert_eq!(commands[1], None);
    assert_eq!(
        commands[3],
        Some(Command::PlayRoomGame {
            game: "Light Chase".into()
        })
    );
    assert_eq!(commands[4], Some(Command::StopRoomBreaker));

    for bad in [
        json!([{"do": "game", "rumble": "nope"}]),
        json!([{"do": "game", "builtin": "pong"}]),
        json!([{"do": "lamp", "mode": "laser"}]),
        json!([{"do": "lamp", "effect": "strobe_fast"}]),
        json!([{"do": "lamp", "ambient": "lava"}]),
        json!([{"do": "lamp", "brightness": 101}]),
        json!([{"do": "rule", "preset": "not_a_preset"}]),
    ] {
        let parsed: Vec<Action> = serde_json::from_value(bad.clone()).unwrap();
        assert!(check(&parsed).is_err(), "{bad}");
    }

    let ifttt = json!([
        {"do": "rule", "preset": "notification_rumble"},
        {"do": "notify", "topic": "alert", "title": "Build Done", "body": "0 failures", "color": [34, 197, 94]},
        {"do": "rule", "disable": "notification_rumble", "test": "notification_rumble"}
    ]);
    let parsed_ifttt: Vec<Action> = serde_json::from_value(ifttt).unwrap();
    assert_eq!(parsed_ifttt.len(), 3);
    assert!(check(&parsed_ifttt).is_ok());
}

#[test]
fn add_surface_with_name_corners_and_rename_wire_format() {
    let ok = json!([
        {
            "do": "add_surface",
            "projector": "left",
            "name": "wall-clock",
            "corners": [[0.1, 0.2], [0.4, 0.2], [0.4, 0.5], [0.1, 0.5]]
        },
        {
            "do": "rename_surface",
            "surface": "wall-clock",
            "name": "hall-clock"
        }
    ]);
    let parsed: Vec<Action> = serde_json::from_value(ok).unwrap();
    assert_eq!(parsed.len(), 2);
    assert!(check(&parsed).is_ok());

    for bad in [
        json!([{"do": "add_surface", "projector": "left", "name": "bad name"}]),
        json!([{"do": "rename_surface", "surface": "wall-clock", "name": ""}]),
        json!([{"do": "rename_surface", "surface": "wall-clock", "name": "two words"}]),
    ] {
        let parsed: Vec<Action> = serde_json::from_value(bad.clone()).unwrap();
        assert!(check(&parsed).is_err(), "{bad}");
    }
}

#[test]
fn companion_action_wire_format_and_validation() {
    let ok = json!([
        {
            "do": "companion",
            "enabled": true,
            "name": "Aria",
            "x": 0.45,
            "y": 0.5,
            "say": "Hey there!",
            "mood": "happy",
            "follow_camera": "beside_user",
            "add_dead_zone": {"label": "TV", "rect": [0.0, 0.0, 0.25, 0.3], "reason": "window"}
        },
        {
            "do": "companion",
            "allow_ambient_edits": true,
            "ambient": {"op": "put", "what": {"illusion": "globe"}, "place": "the shelf"}
        }
    ]);
    let parsed: Vec<Action> = serde_json::from_value(ok).unwrap();
    assert!(check(&parsed).is_ok());

    for bad in [
        json!([{"do": "companion", "mood": "angry"}]),
        json!([{"do": "companion", "follow_camera": "orbit"}]),
        json!([{"do": "companion", "max_blur_px": 0.0}]),
        json!([{"do": "companion", "add_dead_zone": {"label": "bad", "rect": [0.0, 0.0, 0.0, 0.2]}}]),
    ] {
        let parsed: Vec<Action> = serde_json::from_value(bad.clone()).unwrap();
        assert!(check(&parsed).is_err(), "{bad}");
    }
}

#[test]
fn editor_ops_actions_wire_format_and_validation() {
    let ok = json!([
        {"do": "duplicate", "surface": "wall-left"},
        {"do": "lock", "surface": "wall-left", "locked": true},
        {"do": "align", "surface": "wall-left", "op": "flip_h"},
        {"do": "curve", "surface": "wall-left", "curved": true},
        {"do": "mask", "surface": "wall-left", "action": "add", "points": [[0.2, 0.2], [0.8, 0.2], [0.5, 0.8]]},
        {"do": "scan_control", "verb": "close"},
        {
            "do": "illusion_viewpoint",
            "id": "sofa",
            "name": "Sofa",
            "pairs": [
                [[0.1, 0.1], [0.1, 0.1]],
                [[0.9, 0.1], [0.9, 0.1]],
                [[0.9, 0.9], [0.9, 0.9]],
                [[0.1, 0.9], [0.1, 0.9]]
            ]
        },
        {"do": "delete", "surface": "wall-left"}
    ]);
    let parsed: Vec<Action> = serde_json::from_value(ok).unwrap();
    assert_eq!(parsed.len(), 8);
    assert!(check(&parsed).is_ok());

    for bad in [
        json!([{"do": "align", "surface": "wall-left", "op": "skew"}]),
        json!([{"do": "mask", "surface": "wall-left", "action": "add", "points": [[0.1, 0.1], [0.9, 0.9]]}]),
        json!([{"do": "scan_control", "verb": "rewind"}]),
        json!([{"do": "illusion_viewpoint", "id": "bad id", "pairs": [[[0.0,0.0],[0.0,0.0]],[[1.0,0.0],[1.0,0.0]],[[1.0,1.0],[1.0,1.0]],[[0.0,1.0],[0.0,1.0]]]}]),
        json!([{"do": "illusion_viewpoint", "id": "sofa", "pairs": [[[0.0,0.0],[0.0,0.0]]]}]),
    ] {
        let parsed: Vec<Action> = serde_json::from_value(bad.clone()).unwrap();
        assert!(check(&parsed).is_err(), "{bad}");
    }
}
