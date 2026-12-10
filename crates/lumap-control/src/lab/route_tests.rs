//! The routing table: every route, every refusal, and the wire format of every action.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::routes::{check, dispatch, Dispatch};
use super::{route, Action, Hold, Keep, LabRequest, LogLevel, Pattern, ScanImage, UiEvent};
use serde_json::json;

fn ok(method: &str, path: &str, body: &str) -> LabRequest {
    route(method, path, body.as_bytes()).unwrap()
}

fn refused(method: &str, path: &str, body: &str) -> (u16, String) {
    route(method, path, body.as_bytes()).unwrap_err()
}

fn status(method: &str, path: &str, body: &str) -> u16 {
    refused(method, path, body).0
}

#[test]
fn every_get_route() {
    assert_eq!(ok("GET", "/lab/state", ""), LabRequest::State);
    assert_eq!(
        ok("GET", "/lab/state", "a GET body is ignored"),
        LabRequest::State
    );
    assert_eq!(
        ok("GET", "/lab/camera.png", ""),
        LabRequest::Camera {
            settle_ms: None,
            frames: None
        }
    );
    assert_eq!(
        ok("GET", "/lab/camera.png?settle_ms=0&frames=60", ""),
        LabRequest::Camera {
            settle_ms: Some(0),
            frames: Some(60)
        }
    );
    assert_eq!(
        ok("GET", "/lab/camera.png?&frames=1&", ""),
        LabRequest::Camera {
            settle_ms: None,
            frames: Some(1)
        }
    );
    assert_eq!(ok("GET", "/lab/camera.json", ""), LabRequest::CameraInfo);
    assert_eq!(ok("GET", "/lab/camera/drift", ""), LabRequest::CameraDrift);
    assert_eq!(
        ok("GET", "/lab/surface/face/pins", ""),
        LabRequest::Pins {
            surface: "face".into()
        }
    );
    assert_eq!(
        ok("GET", "/lab/projector/left.png", ""),
        LabRequest::Projector { id: "left".into() }
    );
    assert_eq!(ok("GET", "/lab/ui.png", ""), LabRequest::Ui);
    assert_eq!(ok("GET", "/lab/ui/tree", ""), LabRequest::UiTree);
    for which in ScanImage::ALL {
        assert_eq!(
            ok("GET", &format!("/lab/scan/p_2-b/{}.png", which.name()), ""),
            LabRequest::ScanImage {
                projector: "p_2-b".into(),
                which
            }
        );
    }
    assert_eq!(
        ok("GET", "/lab/scan/p_2-b/features.json", ""),
        LabRequest::ScanFeatures {
            projector: "p_2-b".into()
        }
    );
    assert_eq!(
        ok("GET", "/lab/found/left", ""),
        LabRequest::Found {
            projector: "left".into()
        }
    );
    assert_eq!(
        ok("GET", "/lab/vision/shadow_mask.png", ""),
        LabRequest::Vision {
            name: "shadow_mask".into()
        }
    );
    assert_eq!(
        ok("GET", "/lab/companion/zones.json", ""),
        LabRequest::CompanionZones
    );
    assert_eq!(
        ok("GET", "/lab/companion/events.json", ""),
        LabRequest::CompanionEvents { since: 0 }
    );
    assert_eq!(
        ok("GET", "/lab/companion/events.json?since=7", ""),
        LabRequest::CompanionEvents { since: 7 }
    );
    assert_eq!(
        ok(
            "GET",
            "/lab/companion/view.png?mode=split&mask_blur=1&mask_fill=transparent&w=320&h=180",
            ""
        ),
        LabRequest::CompanionView {
            patch: Box::new(lumap_core::companion::CompanionVisionPatch {
                mode: Some(lumap_core::companion::CompanionViewMode::SplitCompare),
                mask_blurry_zones: Some(true),
                mask_fill: Some(lumap_core::companion::ZoneMaskStyle::Transparent),
                width: Some(320),
                height: Some(180),
                ..Default::default()
            })
        }
    );
}

#[test]
fn every_post_route() {
    assert_eq!(
        ok("POST", "/lab/act", r#"[{"do":"demo"}]"#),
        LabRequest::Act(vec![Action::Demo])
    );
    assert_eq!(
        ok(
            "POST",
            "/lab/act",
            r#"[{"do":"snap_edges","surface":"box","reach":8},{"do":"make_level","surface":"box"}]"#
        ),
        LabRequest::Act(vec![
            Action::SnapEdges {
                surface: "box".into(),
                reach: Some(8.0),
            },
            Action::MakeLevel {
                surface: "box".into(),
            },
        ])
    );
    assert_eq!(
        refused(
            "POST",
            "/lab/act",
            r#"[{"do":"snap_edges","surface":"box","reach":50}]"#
        )
        .0,
        400
    );
    assert_eq!(
        ok(
            "POST",
            "/lab/act",
            " \n{\"actions\":[{\"do\":\"undo\"},{\"do\":\"redo\"}]}"
        ),
        LabRequest::Act(vec![Action::Undo, Action::Redo])
    );
    assert_eq!(
        ok(
            "POST",
            "/lab/act",
            r#"[{"do":"scan_closer","surface":"box"},
                {"do":"scan_closer","box":[10,20,110,90],"projector":"left"}]"#
        ),
        LabRequest::Act(vec![
            Action::ScanCloser {
                surface: Some("box".into()),
                area: None,
                projector: None
            },
            Action::ScanCloser {
                surface: None,
                area: Some([10, 20, 110, 90]),
                projector: Some("left".into())
            },
        ])
    );
    assert_eq!(
        refused(
            "POST",
            "/lab/act",
            r#"[{"do":"scan_closer","box":[1,2,3]}]"#
        )
        .0,
        400
    );
    assert_eq!(
        ok("POST", "/lab/ui", r#"{"kind":"click","label":"Map"}"#),
        LabRequest::UiInput(UiEvent::Click {
            label: "Map".into(),
            nth: None
        })
    );
    assert_eq!(
        ok("POST", "/lab/record", r#"{"seconds":5}"#),
        LabRequest::Record { seconds: 5.0 }
    );
    assert_eq!(
        ok("POST", "/lab/record", r#"{"seconds":120}"#),
        LabRequest::Record { seconds: 120.0 }
    );
    for every in ["", " \r\n", "{}"] {
        assert_eq!(
            ok("POST", "/lab/scan", every),
            LabRequest::Scan {
                projector: None,
                careful: false,
                closeups: true
            },
            "{every:?}"
        );
    }
    assert_eq!(
        ok("POST", "/lab/scan", r#"{"projector":"left"}"#),
        LabRequest::Scan {
            projector: Some("left".into()),
            careful: false,
            closeups: true
        }
    );
    assert_eq!(
        ok("POST", "/lab/scan", r#"{"careful":true}"#),
        LabRequest::Scan {
            projector: None,
            careful: true,
            closeups: true
        }
    );
    assert_eq!(
        ok("POST", "/lab/scan", r#"{"closeups":false}"#),
        LabRequest::Scan {
            projector: None,
            careful: false,
            closeups: false
        }
    );
    assert_eq!(refused("POST", "/lab/scan", r#"{"closeups":"no"}"#).0, 400);
    assert_eq!(refused("POST", "/lab/scan", r#"{"careful":"yes"}"#).0, 400);
    assert_eq!(ok("POST", "/lab/realign", ""), LabRequest::Realign);
    assert_eq!(
        ok("POST", "/lab/locate_controller", ""),
        LabRequest::LocateController
    );
    assert_eq!(
        ok("POST", "/lab/locate_controller", "{}"),
        LabRequest::LocateController
    );
    assert_eq!(status("GET", "/lab/locate_controller", ""), 405);
    assert_eq!(
        status("POST", "/lab/locate_controller", r#"{"bogus":1}"#),
        400
    );
    assert_eq!(
        ok("POST", "/lab/projector_check", r#"{"projector":"wall"}"#),
        LabRequest::ProjectorCheck {
            projector: "wall".into()
        }
    );
    assert_eq!(refused("POST", "/lab/projector_check", "{}").0, 400);
    assert_eq!(refused("GET", "/lab/projector_check", "").0, 405);
    assert_eq!(
        ok(
            "POST",
            "/lab/closeup",
            r#"{"projector":"wall","box":[480,840,256,256]}"#
        ),
        LabRequest::Closeup {
            projector: "wall".into(),
            area: [480, 840, 256, 256],
            levels: None,
            finest: None,
            slow: false,
        }
    );
    assert_eq!(
        ok(
            "POST",
            "/lab/closeup",
            r#"{"projector":"wall","box":[0,0,64,64],"level":50,"low":12,"finest":3}"#
        ),
        LabRequest::Closeup {
            projector: "wall".into(),
            area: [0, 0, 64, 64],
            levels: Some((50, 12)),
            finest: Some(3),
            slow: false,
        }
    );
    assert_eq!(
        ok(
            "POST",
            "/lab/closeup",
            r#"{"projector":"wall","box":[0,0,64,64],"slow":true}"#
        ),
        LabRequest::Closeup {
            projector: "wall".into(),
            area: [0, 0, 64, 64],
            levels: None,
            finest: None,
            slow: true,
        }
    );
    assert_eq!(
        ok(
            "POST",
            "/lab/outline_check",
            r#"{"projector":"wall","points":[[10,10],[90,12],[50,80]],"step":"darker"}"#
        ),
        LabRequest::OutlineCheck {
            projector: "wall".into(),
            outlines: vec![vec![[10.0, 10.0], [90.0, 12.0], [50.0, 80.0]]],
            many: false,
            step: "darker".into(),
            reach: None,
        }
    );
    assert_eq!(
        ok(
            "POST",
            "/lab/outline_check",
            r#"{"projector":"wall","outlines":[[[1,1],[9,1],[5,8]],[[20,1],[29,1],[25,8]]]}"#
        ),
        LabRequest::OutlineCheck {
            projector: "wall".into(),
            outlines: vec![
                vec![[1.0, 1.0], [9.0, 1.0], [5.0, 8.0]],
                vec![[20.0, 1.0], [29.0, 1.0], [25.0, 8.0]],
            ],
            many: true,
            step: "either".into(),
            reach: None,
        }
    );
    for bad in [
        r#"{"projector":"wall","points":[[1,1],[2,2]]}"#,
        r#"{"projector":"wall","points":[[1,1],[2,2],[3,9]],"step":"sideways"}"#,
        r#"{"projector":"wall","points":[[1,1],[2,2],[3,9]],"reach":40}"#,
        r#"{"projector":"wall"}"#,
        r#"{"projector":"wall","outlines":[]}"#,
        r#"{"projector":"wall","outlines":[[[1,1],[2,2]]]}"#,
        r#"{"projector":"wall","points":[[1,1],[2,2],[3,9]],"outlines":[[[1,1],[2,2],[3,9]]]}"#,
    ] {
        assert_eq!(refused("POST", "/lab/outline_check", bad).0, 400, "{bad}");
    }
    for bad in [
        r#"{"projector":"wall","box":[0,0,64,64],"level":50}"#,
        r#"{"projector":"wall","box":[0,0,64,64],"level":10,"low":12}"#,
        r#"{"projector":"wall","box":[0,0,64,64],"finest":9}"#,
    ] {
        assert_eq!(refused("POST", "/lab/closeup", bad).0, 400, "{bad}");
    }
}

#[test]
fn unknown_paths_and_wrong_methods() {
    for path in [
        "/",
        "/lab",
        "/lab/",
        "/lab/state/",
        "/lab/nope",
        "/api/state",
        "/lab/ping",
        "/lab/projector/left",
        "/lab/projector/left.jpg",
        "/lab/scan/left/photo",
        "/lab/scan/left/selfie.png",
        "/lab/scan/left/photo.png/more",
        "/lab/found",
        "/lab/vision/edges",
    ] {
        assert_eq!(status("GET", path, ""), 404, "{path}");
    }
    assert!(refused("GET", "/lab/nope", "").1.contains("/lab/nope"));
    assert_eq!(status("POST", "/lab/state", ""), 405);
    assert_eq!(status("GET", "/lab/act", ""), 405);
    assert_eq!(status("PUT", "/lab/act", "[]"), 405);
    assert_eq!(status("HEAD", "/lab/ui.png", ""), 405);
    assert_eq!(
        refused("GET", "/lab/record", "").1,
        "/lab/record answers POST, not GET"
    );
}

#[test]
fn dot_dot_and_bad_ids_are_refused() {
    for path in [
        "/lab/../secret",
        "/lab/projector/..png",
        "/lab/vision/a..b.png",
        "/lab/scan/../photo.png",
    ] {
        assert!(refused("GET", path, "").1.contains("`..`"), "{path}");
    }
    for path in [
        "/lab/projector/.png",
        "/lab/projector/my%20projector.png",
        "/lab/scan/a%2Fb/map.png",
        "/lab/found/a.b",
        "/lab/vision/x y.png",
    ] {
        assert_eq!(status("GET", path, ""), 400, "{path}");
    }
    assert!(refused("POST", "/lab/scan", r#"{"projector":"a/b"}"#)
        .1
        .contains("bad projector id"));
}

#[test]
fn queries_are_checked() {
    for query in [
        "frames=0",
        "frames=61",
        "frames=-1",
        "settle_ms=10001",
        "settle_ms=soon",
        "settle_ms",
        "exposure=1",
    ] {
        assert_eq!(
            status("GET", &format!("/lab/camera.png?{query}"), ""),
            400,
            "{query}"
        );
    }
    assert!(refused("GET", "/lab/camera.png?frames=0", "")
        .1
        .contains("frames must be a whole number from 1 to 60"));
    assert_eq!(
        refused("GET", "/lab/state?x=1", "").1,
        "/lab/state takes no query parameter `x`"
    );
}

#[test]
fn bodies_are_checked() {
    let bad = refused("POST", "/lab/act", "[{").1;
    assert!(
        bad.starts_with("bad JSON: ") && bad.contains("line 1"),
        "{bad}"
    );
    assert!(refused("POST", "/lab/act", r#"[{"do":"fly"}]"#)
        .1
        .contains("unknown variant `fly`"));
    assert!(
        refused("POST", "/lab/act", r#"[{"do":"go","cue_id":"c1"}]"#)
            .1
            .contains("unknown field `cue_id`"),
        "typos are caught, not ignored"
    );
    for body in [r#"{"actions":[{"do":"fly"}]}"#, r#"{"steps":[]}"#, "[]", ""] {
        assert_eq!(status("POST", "/lab/act", body), 400, "{body:?}");
    }
    assert_eq!(refused("POST", "/lab/act", "[]").1, "no actions to run");
    assert_eq!(status("POST", "/lab/ui", r#"{"kind":"tickle"}"#), 400);
    for body in ["{}", r#"{"seconds":0}"#, r#"{"seconds":120.5}"#] {
        assert_eq!(status("POST", "/lab/record", body), 400, "{body}");
    }
    assert_eq!(status("POST", "/lab/scan", "[1"), 400);
    assert_eq!(
        status("POST", "/lab/scan", r#"{"projector":"left","fast":true}"#),
        400
    );
}

#[test]
fn actions_are_checked() {
    let act = |actions: &str| route("POST", "/lab/act", actions.as_bytes());
    assert!(act(r#"[{"do":"step","step":1}]"#).is_ok());
    assert!(act(r#"[{"do":"step","step":4}]"#).is_ok());
    assert_eq!(act(r#"[{"do":"step","step":0}]"#).unwrap_err().0, 400);
    assert_eq!(
        act(r#"[{"do":"demo"},{"do":"step","step":5}]"#).unwrap_err(),
        (400, "actions[1]: step must be 1 to 4, not 5".into())
    );
    assert!(act(r#"[{"do":"param","address":"/show/master","value":0.5}]"#).is_ok());
    assert!(
        act(r#"[{"do":"param","address":"show master","value":0.5}]"#)
            .unwrap_err()
            .1
            .contains("must start with '/'")
    );
    assert!(act(r#"[{"do":"store_cue","name":"Intro","fade":2}]"#).is_ok());
    assert!(act(r#"[{"do":"store_cue","name":"Intro","fade":-1}]"#).is_err());
    let checker = |size: u32| {
        act(&format!(
            r#"[{{"do":"show_pattern","projector":"left","pattern":{{"kind":"checker","size":{size}}}}}]"#
        ))
    };
    assert!(checker(8).is_ok());
    assert!(checker(0).is_err());
    assert!(act(r#"[{"do":"wait","ms":15000},{"do":"wait","ms":5000}]"#).is_ok());
    assert!(act(r#"[{"do":"wait","ms":15000},{"do":"wait","ms":5001}]"#)
        .unwrap_err()
        .1
        .contains("20001 ms"));
    let huge = format!(
        r#"[{{"do":"wait","ms":{}}},{{"do":"wait","ms":9}}]"#,
        u64::MAX
    );
    assert!(act(&huge).is_err(), "adding waits does not overflow");
}

#[test]
fn ping_is_for_the_server_and_the_rest_for_the_app() {
    assert_eq!(dispatch("GET", "/lab/ping", b""), Ok(Dispatch::Ping));
    assert_eq!(dispatch("GET", "/lab/ping?t=1", b""), Ok(Dispatch::Ping));
    assert_eq!(
        dispatch("POST", "/lab/ping", b"").unwrap_err(),
        (405, "/lab/ping answers GET, not POST".into())
    );
    assert_eq!(
        dispatch("GET", "/lab/state", b""),
        Ok(Dispatch::App(LabRequest::State))
    );
    assert_eq!(dispatch("GET", "/lab/nope", b"").unwrap_err().0, 404);
}

#[test]
fn the_wire_format_of_every_action() {
    let wire = json!([
        {"do": "open", "path": "show.lumap.toml"},
        {"do": "demo"},
        {"do": "new"},
        {"do": "save"},
        {"do": "save", "path": "copy.lumap.toml"},
        {"do": "step", "step": 2},
        {"do": "select", "what": "surface", "id": "wall"},
        {"do": "add_surface", "projector": "left"},
        {"do": "straight_screen", "projector": "left"},
        {"do": "straight_screen", "projector": "left", "clear": true},
        {"do": "outline_surface", "projector": "left",
         "points": [[0.2, 0.2], [0.6, 0.25], [0.4, 0.7]]},
        {"do": "outline_surface", "projector": "left", "name": "bowl", "guard": 0,
         "points": [[0.2, 0.2], [0.6, 0.25], [0.4, 0.7]]},
        {"do": "set_corners", "surface": "wall",
         "corners": [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]]},
        {"do": "apply_look", "look": "Aurora"},
        {"do": "param", "address": "/show/master", "value": 0.5},
        {"do": "store_cue", "name": "Intro", "fade": 2.0},
        {"do": "go"},
        {"do": "go", "cue": "c2"},
        {"do": "stop_show"},
        {"do": "add_songs", "paths": ["a.flac", "b.mp3"]},
        {"do": "make_show"},
        {"do": "make_show", "minutes": 10.0},
        {"do": "clear_show"},
        {"do": "identify"},
        {"do": "overlay", "projector": "left", "overlay": "grid"},
        {"do": "show_pattern", "projector": "left", "pattern": {"kind": "solid", "rgb": [255, 255, 255]}},
        {"do": "show_pattern", "projector": "left", "pattern": {"kind": "grid"}},
        {"do": "show_pattern", "projector": "left", "pattern": {"kind": "checker", "size": 32}},
        {"do": "show_pattern", "projector": "left", "pattern": {"kind": "png", "path": "a.png"}},
        {"do": "show_pattern", "projector": "left", "pattern": {"kind": "clear"}},
        {"do": "open_window", "projector": "left"},
        {"do": "close_window", "projector": "left"},
        {"do": "go_live"},
        {"do": "leave_live"},
        {"do": "undo"},
        {"do": "redo"},
        {"do": "wait", "ms": 250},
        {"do": "camera", "device": "Integrated Webcam"},
        {"do": "recording", "on": true},
    ]);
    let pattern = |pattern| Action::ShowPattern {
        projector: "left".into(),
        pattern,
    };
    let expected = vec![
        Action::Open {
            path: "show.lumap.toml".into(),
        },
        Action::Demo,
        Action::New { keep: None },
        Action::Save { path: None },
        Action::Save {
            path: Some("copy.lumap.toml".into()),
        },
        Action::Step { step: 2 },
        Action::Select {
            what: "surface".into(),
            id: Some("wall".into()),
        },
        Action::AddSurface {
            projector: "left".into(),
            name: None,
            corners: None,
        },
        Action::StraightScreen {
            projector: "left".into(),
            clear: false,
        },
        Action::StraightScreen {
            projector: "left".into(),
            clear: true,
        },
        Action::OutlineSurface {
            projector: "left".into(),
            points: vec![[0.2, 0.2], [0.6, 0.25], [0.4, 0.7]],
            name: None,
            guard: None,
        },
        Action::OutlineSurface {
            projector: "left".into(),
            points: vec![[0.2, 0.2], [0.6, 0.25], [0.4, 0.7]],
            name: Some("bowl".into()),
            guard: Some(0.0),
        },
        Action::SetCorners {
            surface: "wall".into(),
            corners: [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
        },
        Action::ApplyLook {
            look: "Aurora".into(),
            surface: None,
        },
        Action::Param {
            address: "/show/master".into(),
            value: json!(0.5),
        },
        Action::StoreCue {
            name: "Intro".into(),
            fade: 2.0,
        },
        Action::Go { cue: None },
        Action::Go {
            cue: Some("c2".into()),
        },
        Action::StopShow,
        Action::AddSongs {
            paths: vec!["a.flac".into(), "b.mp3".into()],
        },
        Action::MakeShow { minutes: None },
        Action::MakeShow {
            minutes: Some(10.0),
        },
        Action::ClearShow,
        Action::Identify,
        Action::Overlay {
            projector: "left".into(),
            overlay: Some("grid".into()),
        },
        pattern(Pattern::Solid { rgb: [255; 3] }),
        pattern(Pattern::Grid),
        pattern(Pattern::Checker { size: 32 }),
        pattern(Pattern::Png {
            path: "a.png".into(),
        }),
        pattern(Pattern::Clear),
        Action::OpenWindow {
            projector: "left".into(),
        },
        Action::CloseWindow {
            projector: "left".into(),
        },
        Action::GoLive,
        Action::LeaveLive,
        Action::Undo,
        Action::Redo,
        Action::Wait { ms: 250 },
        Action::Camera {
            device: Some("Integrated Webcam".into()),
            hold: None,
            busy: None,
        },
        Action::Recording {
            on: true,
            name: None,
        },
    ];
    let actions: Vec<Action> = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(actions, expected);
    assert_eq!(
        ok("POST", "/lab/act", &wire.to_string()),
        LabRequest::Act(expected.clone())
    );
    let again: Vec<Action> =
        serde_json::from_value(serde_json::to_value(&actions).unwrap()).unwrap();
    assert_eq!(again, expected, "what serialises reads back the same");
}

#[test]
fn the_wire_format_of_every_ui_event() {
    let wire = json!([
        {"kind": "click", "label": "Map"},
        {"kind": "click", "label": "Delete", "nth": 1},
        {"kind": "click_at", "x": 10.5, "y": 20.0},
        {"kind": "type", "text": "Wall"},
        {"kind": "type", "label": "Name", "text": "Wall"},
        {"kind": "key", "key": "Enter"},
        {"kind": "key", "key": "Z", "modifiers": ["ctrl", "shift"]},
        {"kind": "drag", "from": [1.0, 2.0], "to": [3.0, 4.0]},
        {"kind": "scroll", "x": 5.0, "y": 6.0, "dy": -120.0},
    ]);
    let events: Vec<UiEvent> = serde_json::from_value(wire).unwrap();
    assert_eq!(
        events,
        vec![
            UiEvent::Click {
                label: "Map".into(),
                nth: None
            },
            UiEvent::Click {
                label: "Delete".into(),
                nth: Some(1)
            },
            UiEvent::ClickAt { x: 10.5, y: 20.0 },
            UiEvent::Type {
                label: None,
                text: "Wall".into()
            },
            UiEvent::Type {
                label: Some("Name".into()),
                text: "Wall".into()
            },
            UiEvent::Key {
                key: "Enter".into(),
                modifiers: vec![]
            },
            UiEvent::Key {
                key: "Z".into(),
                modifiers: vec!["ctrl".into(), "shift".into()]
            },
            UiEvent::Drag {
                from: [1.0, 2.0],
                to: [3.0, 4.0]
            },
            UiEvent::Scroll {
                x: 5.0,
                y: 6.0,
                dy: -120.0
            },
        ]
    );
    let again: Vec<UiEvent> =
        serde_json::from_value(serde_json::to_value(&events).unwrap()).unwrap();
    assert_eq!(again, events);
}

#[test]
fn requests_serialise_for_logs_and_read_back() {
    let requests = vec![
        LabRequest::State,
        LabRequest::Act(vec![Action::Demo]),
        LabRequest::Camera {
            settle_ms: Some(300),
            frames: Some(3),
        },
        LabRequest::ScanImage {
            projector: "left".into(),
            which: ScanImage::Footprint,
        },
        LabRequest::UiInput(UiEvent::ClickAt { x: 1.0, y: 2.0 }),
    ];
    let wire = serde_json::to_value(&requests).unwrap();
    assert_eq!(wire[0], json!("state"));
    assert_eq!(wire[2], json!({"camera": {"settle_ms": 300, "frames": 3}}));
    assert_eq!(wire[3]["scan_image"]["which"], json!("footprint"));
    let again: Vec<LabRequest> = serde_json::from_value(wire).unwrap();
    assert_eq!(again, requests);
}

#[test]
fn logs_take_lines_level_and_grep() {
    assert_eq!(
        ok("GET", "/lab/logs", ""),
        LabRequest::Logs {
            lines: 300,
            level: LogLevel::Debug,
            grep: None,
        }
    );
    assert_eq!(
        ok(
            "GET",
            "/lab/logs?lines=50&level=WARN&grep=scan+start%3A",
            ""
        ),
        LabRequest::Logs {
            lines: 50,
            level: LogLevel::Warn,
            grep: Some("scan start:".into()),
        }
    );
    assert_eq!(
        ok("GET", "/lab/logs?grep=100%&level=trace", ""),
        LabRequest::Logs {
            lines: 300,
            level: LogLevel::Trace,
            grep: Some("100%".into()),
        }
    );
    assert_eq!(status("GET", "/lab/logs?lines=0", ""), 400);
    assert_eq!(status("GET", "/lab/logs?lines=5001", ""), 400);
    assert_eq!(status("GET", "/lab/logs?level=loud", ""), 400);
    assert_eq!(status("GET", "/lab/logs?tail=1", ""), 400);
    assert_eq!(status("POST", "/lab/logs", ""), 405);
    assert_eq!(status("GET", "/lab/state?lines=1", ""), 400);
    for (level, want) in [
        (LogLevel::Error, log::Level::Error),
        (LogLevel::Warn, log::Level::Warn),
        (LogLevel::Info, log::Level::Info),
        (LogLevel::Debug, log::Level::Debug),
        (LogLevel::Trace, log::Level::Trace),
    ] {
        assert_eq!(level.to_log(), want);
    }
}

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
            hold: Some(Hold::On(true)),
            busy: None,
        },
        Action::Camera {
            device: Some("camera 2".into()),
            hold: Some(Hold::For(90.0)),
            busy: None,
        },
        Action::Camera {
            device: None,
            hold: Some(Hold::On(false)),
            busy: None,
        },
        Action::Camera {
            device: None,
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
        {"do": "lamp", "mode": "ambient", "ambient": "light_bridge", "effect": "solid", "brightness": 85, "rgb": [255, 160, 72]}
    ]);
    let actions: Vec<Action> = serde_json::from_value(wire).unwrap();
    assert_eq!(actions.len(), 4);
    assert!(check(&actions).is_ok());

    for bad in [
        json!([{"do": "game", "rumble": "nope"}]),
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
