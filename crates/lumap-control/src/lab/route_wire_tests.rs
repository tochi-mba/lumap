//! Wire format serialization tests for `/lab` actions, events, logs, and preview.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::route_tests::{ok, status};
use super::{Action, LabRequest, LogLevel, Pattern, ScanImage, UiEvent};
use serde_json::json;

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
        {"do": "map_room"},
        {"do": "map_room", "projector": "left", "leave_out": ["door"]},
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
        Action::MapRoom {
            projector: None,
            leave_out: vec![],
        },
        Action::MapRoom {
            projector: Some("left".into()),
            leave_out: vec!["door".into()],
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
            camera: None,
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
            camera: None,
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
fn why_takes_a_run_or_none() {
    assert_eq!(ok("GET", "/lab/why", ""), LabRequest::Why { run: None });
    assert_eq!(
        ok("GET", "/lab/why?run=20261220-032100-4711", ""),
        LabRequest::Why {
            run: Some("20261220-032100-4711".into()),
        }
    );
    assert_eq!(status("GET", "/lab/why?run=", ""), 400);
    assert_eq!(status("GET", "/lab/why?last=1", ""), 400);
    assert_eq!(status("POST", "/lab/why", ""), 405);
    let wire = serde_json::to_value(LabRequest::Why { run: None }).unwrap();
    let again: LabRequest = serde_json::from_value(wire).unwrap();
    assert_eq!(again, LabRequest::Why { run: None });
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

#[test]
fn preview_route_validates_base64_png_seconds_and_projector() {
    let png_bytes = b"\x89PNG\r\n\x1a\n";
    let b64 = "iVBORw0KGgo=";
    let body = format!(r#"{{"projector":"wall","png":"{b64}","seconds":2.5}}"#);
    assert_eq!(
        ok("POST", "/lab/preview", &body),
        LabRequest::Preview {
            projector: "wall".into(),
            png: png_bytes.to_vec(),
            seconds: 2.5,
        }
    );
    let data_url = format!(r#"{{"projector":"wall","png":"data:image/png;base64,{b64}"}}"#);
    assert_eq!(
        ok("POST", "/lab/preview", &data_url),
        LabRequest::Preview {
            projector: "wall".into(),
            png: png_bytes.to_vec(),
            seconds: 1.2,
        }
    );
    assert_eq!(status("GET", "/lab/preview", ""), 405);
    assert_eq!(
        status(
            "POST",
            "/lab/preview",
            &format!(r#"{{"projector":"../bad","png":"{b64}"}}"#)
        ),
        400
    );
    assert_eq!(
        status(
            "POST",
            "/lab/preview",
            &format!(r#"{{"projector":"wall","png":"{b64}","seconds":12.0}}"#)
        ),
        400
    );
    assert_eq!(
        status(
            "POST",
            "/lab/preview",
            r#"{"projector":"wall","png":"not-valid-base64!"}"#
        ),
        400
    );
    assert_eq!(
        status(
            "POST",
            "/lab/preview",
            r#"{"projector":"wall","png":"aGVsbG8="}"#
        ),
        400
    );
}

#[test]
fn activity_route_and_is_mutating_classification() {
    assert_eq!(
        ok("GET", "/lab/activity", ""),
        LabRequest::Activity { since: None }
    );
    assert_eq!(
        ok("GET", "/lab/activity?since=5", ""),
        LabRequest::Activity { since: Some(5) }
    );
    assert_eq!(status("GET", "/lab/activity?since=abc", ""), 400);
    assert_eq!(status("POST", "/lab/activity", ""), 405);

    assert!(!LabRequest::State.is_mutating());
    assert!(!LabRequest::Activity { since: None }.is_mutating());
    assert!(LabRequest::Act(vec![Action::Undo]).is_mutating());
    // A picture through the camera is refused while paused; one of a scan is not.
    let vision = |name: &str| LabRequest::Vision { name: name.into() };
    assert!(vision("camera").refused_while_paused() && vision("spot").refused_while_paused());
    assert!(!vision("edges-left").refused_while_paused());
    assert!(LabRequest::Preview {
        projector: "wall".into(),
        png: b"\x89PNG\r\n\x1a\n".to_vec(),
        seconds: 1.0,
    }
    .is_mutating());

    assert_eq!(
        ok("POST", "/lab/act", r#"[{"do":"pace","pace":"watch"}]"#),
        LabRequest::Act(vec![Action::Pace {
            pace: crate::lab::Pace::Watch
        }])
    );
    assert_eq!(
        ok("POST", "/lab/act", r#"[{"do":"pace","pace":"slow"}]"#),
        LabRequest::Act(vec![Action::Pace {
            pace: crate::lab::Pace::Slow
        }])
    );
}

#[test]
fn rig_route_is_read_only_and_rejects_post() {
    assert_eq!(ok("GET", "/lab/rig", ""), LabRequest::Rig);
    assert!(!LabRequest::Rig.is_mutating());
    assert_eq!(status("POST", "/lab/rig", ""), 405);
}
