//! Every lab action, run in every state a show can be in: on the demo show, on an empty show,
//! and live. An action may fail, but it never panics, never answers `ok` for an edit it did
//! not make. Which ones a live show refuses is the written-out list in `live_safety_tests.rs`.

#![allow(clippy::unwrap_used, clippy::too_many_lines, clippy::float_cmp)]

use super::act;
use crate::editor::{Editor, LumapApp, Selection};
use eframe::egui;
use lumap_control::lab::{Action, Hold, Pattern};
use lumap_core::project::{demo_project, Project};
use serde_json::{json, Value};
use std::time::Instant;

/// One of every action, aimed at the demo show's projectors, surfaces, content and cues.
pub(super) fn samples(save_path: &std::path::Path) -> Vec<Action> {
    let s = |v: Value| serde_json::from_value::<Action>(v).unwrap();
    vec![
        s(json!({"do": "open", "path": "no/such/show.lumap.toml"})),
        Action::Demo,
        s(json!({"do": "new"})),
        s(json!({"do": "save", "path": save_path})),
        Action::Step { step: 2 },
        s(json!({"do": "select", "what": "surface", "id": "logo"})),
        Action::AddSurface {
            projector: "left".into(),
            name: None,
            corners: None,
        },
        s(json!({"do": "rename_surface", "surface": "wall-left", "name": "Wall Left"})),
        s(json!({"do": "straight_screen", "projector": "left"})),
        s(json!({"do": "outline_surface", "projector": "left",
                 "points": [[0.1, 0.1], [0.5, 0.1], [0.3, 0.6]]})),
        Action::BalanceLevels,
        Action::FollowCamera { dx: 2.0, dy: 1.0 },
        s(json!({"do": "square_surface", "surface": "wall-left"})),
        s(json!({"do": "room_edge", "edge": "Long ledge, upper left", "on": true})),
        Action::Seek {
            source: "bars".into(),
            seconds: 1.0,
        },
        s(json!({"do": "across_room", "source": "bars"})),
        s(json!({"do": "share_picture", "surfaces": ["wall-left", "wall-right"]})),
        s(json!({"do": "own_picture"})),
        Action::Pin {
            surface: "wall-left".into(),
            name: "nose".into(),
            at: [0.4, 0.4],
        },
        Action::Unpin {
            surface: "wall-left".into(),
            name: "nose".into(),
        },
        Action::SetCorners {
            surface: "wall-left".into(),
            corners: [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
        },
        Action::ApplyLook {
            look: lumap_core::looks::LOOKS[0].name.into(),
            surface: Some("logo".into()),
        },
        Action::Param {
            address: "/show/master".into(),
            value: json!(0.5),
        },
        Action::StoreCue {
            name: "sweep".into(),
            fade: 1.0,
        },
        Action::Go { cue: None },
        Action::StopShow,
        Action::AddSongs {
            paths: vec!["no/such/song.mp3".into()],
        },
        Action::MakeShow { minutes: Some(1.0) },
        Action::ClearShow,
        Action::Identify,
        Action::Overlay {
            projector: "left".into(),
            overlay: Some("grid".into()),
        },
        Action::ShowPattern {
            projector: "left".into(),
            pattern: Pattern::Checker { size: 8 },
        },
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
        Action::Wait { ms: 1 },
        s(json!({"do": "camera", "device": "camera 1", "hold": true})),
        Action::Camera {
            device: None,
            camera: None,
            hold: Some(Hold::On(false)),
            busy: None,
        },
        s(json!({"do": "recording", "on": true, "name": "sweep"})),
        s(json!({"do": "camera_rotation", "degrees": 90})),
        s(json!({"do": "ambient", "on": true})),
        s(json!({"do": "ambient_put", "surface": "wall-left", "content": {"kind": "clock"}})),
        s(json!({"do": "ambient_remove", "id": "no-such-piece"})),
        Action::AmbientKeepWall,
        Action::AmbientClear,
        s(json!({"do": "notice", "title": "Dinner at 8", "body": "see you there"})),
        s(json!({"do": "notice", "title": "A photo", "image": "no/such/made-up.gif"})),
        s(json!({"do": "add_source", "content": {"kind": "clock"}})),
        s(json!({"do": "add_source", "content": {"kind": "device_status", "style": "neon"}})),
        s(json!({"do": "set_content", "surface": "wall-left", "source": "bars"})),
        s(json!({"do": "align_check"})),
        s(json!({"do": "map_room", "projector": "left"})),
        s(json!({"do": "align_check", "surfaces": ["wall-left"], "apply": true, "tolerance": 0.5})),
        s(json!({"do": "align_check", "auto": true, "tolerance": 0})),
        s(json!({"do": "scan_closer", "surface": "wall-left"})),
        s(json!({"do": "scan_closer", "box": [0, 0, 100, 100]})),
        s(json!({"do": "game", "enabled": true, "rumble": "tap"})),
        s(json!({"do": "lamp", "mode": "ambient", "ambient": "light_bridge", "brightness": 80})),
        s(json!({"do": "notify", "topic": "alert", "title": "Sweep notice"})),
        s(json!({"do": "rule", "preset": "notification_rumble"})),
        s(json!({"do": "save_mapping", "name": "sweep-spot", "include_scans": false})),
        s(json!({"do": "apply_mapping", "spot": "no-such-spot"})),
        s(
            json!({"do": "export_mapping", "path": save_path.with_extension("lumap-map.toml"), "name": "sweep-spot", "include_scans": false}),
        ),
        s(
            json!({"do": "import_mapping", "path": save_path.with_extension("no-such.lumap-map.toml")}),
        ),
        s(json!({"do": "delete_mapping", "spot": "no-such-spot"})),
        s(
            json!({"do": "companion", "enabled": true, "mood": "happy", "say": "Sweep", "speak": false}),
        ),
        s(json!({"do": "snap_edges", "surface": "wall-left", "reach": 8.0})),
        s(json!({"do": "make_level", "surface": "wall-left"})),
        s(json!({"do": "pace", "pace": "instant"})),
        s(json!({"do": "duplicate", "surface": "wall-left"})),
        s(json!({"do": "lock", "surface": "wall-left", "locked": true})),
        s(json!({"do": "align", "surface": "wall-left", "op": "flip_h"})),
        s(json!({"do": "curve", "surface": "wall-left", "curved": true})),
        s(json!({"do": "mask", "surface": "wall-left", "action": "add"})),
        s(json!({"do": "scan_control", "verb": "close"})),
        s(json!({
            "do": "illusion_viewpoint",
            "id": "doorway",
            "name": "Doorway",
            "pairs": [
                [[0.1, 0.1], [0.1, 0.1]],
                [[0.9, 0.1], [0.9, 0.1]],
                [[0.9, 0.9], [0.9, 0.9]],
                [[0.1, 0.9], [0.1, 0.9]]
            ]
        })),
        s(json!({"do": "delete", "surface": "wall-left-copy"})),
    ]
}

fn name(a: &Action) -> String {
    serde_json::to_value(a).unwrap()["do"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Every `do` the lab knows, read from the `Action` enum's source, so a new action without a
/// sample here fails the sweep rather than slipping past it.
fn every_name() -> Vec<String> {
    let src = include_str!("../../../../lumap-control/src/lab/actions.rs").replace("\r\n", "\n");
    let body = src
        .split("pub enum Action {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .unwrap();
    body.lines()
        .filter_map(|l| l.strip_prefix("    "))
        .filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()))
        .map(|l| {
            let ident: String = l.chars().take_while(char::is_ascii_alphanumeric).collect();
            let mut snake = String::new();
            for (i, c) in ident.chars().enumerate() {
                if c.is_ascii_uppercase() && i > 0 {
                    snake.push('_');
                }
                snake.push(c.to_ascii_lowercase());
            }
            snake
        })
        .collect()
}

fn app(project: Project) -> LumapApp {
    crate::editor::ui_tests::app(Editor::new(project, None))
}

fn run(app: &mut LumapApp, a: &Action) -> Value {
    act::run(app, &egui::Context::default(), a, Instant::now())
}

#[test]
fn every_action_has_a_sample() {
    let tmp = tempfile::tempdir().unwrap();
    let mut want = every_name();
    let mut have: Vec<String> = samples(&tmp.path().join("sweep.lumap.toml"))
        .iter()
        .map(name)
        .collect();
    want.sort();
    want.dedup();
    have.sort();
    have.dedup();
    assert!(want.len() > 30, "the enum was read: {want:?}");
    assert_eq!(have, want, "give every lab action a sample in this sweep");
}

#[test]
fn every_lab_action_is_documented() {
    let docs = include_str!("../../../../../docs/developers/lab.md");
    let missing: Vec<String> = every_name()
        .into_iter()
        .filter(|n| {
            !docs.contains(&format!("\"do\": \"{n}\"")) && !docs.contains(&format!("`{n}`"))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "docs/developers/lab.md does not name: {missing:?}"
    );
}

#[test]
fn no_action_panics_on_an_empty_show_live_or_not() {
    let tmp = tempfile::tempdir().unwrap();
    let save_path = tmp.path().join("sweep.lumap.toml");
    for live in [false, true] {
        for a in samples(&save_path) {
            let mut app = app(Project::default());
            if live {
                app.editor.enter_show_mode();
            }
            let reply = run(&mut app, &a);
            assert!(reply["ok"].is_boolean(), "{a:?} live={live}: {reply}");
        }
    }
}

#[test]
fn an_edit_that_answers_ok_was_made() {
    let tmp = tempfile::tempdir().unwrap();
    let save_path = tmp.path().join("sweep.lumap.toml");
    // Actions that only exist to edit the show: `ok` from one of these means the show changed.
    // (The picture actions need a scanned projector, so the demo show answers them with an error.)
    let edits = [
        "add_surface",
        "outline_surface",
        "set_corners",
        "apply_look",
        "store_cue",
        "pin",
        "ambient_put",
        "add_source",
    ];
    for a in samples(&save_path)
        .into_iter()
        .filter(|a| edits.contains(&name(a).as_str()))
    {
        let mut app = app(demo_project());
        let before = app.editor.project.clone();
        let reply = run(&mut app, &a);
        assert_eq!(reply["ok"], true, "{a:?} works on the demo show: {reply}");
        assert_ne!(
            app.editor.project, before,
            "{a:?} answered ok and changed nothing"
        );
    }
}

#[test]
fn a_wrong_name_is_an_error_never_a_quiet_ok() {
    let mut app = app(demo_project());
    for (what, id) in [
        ("surface", "nope"),
        ("projector", "nope"),
        ("source", "nope"),
        ("cue", "nope"),
        ("thing", "logo"),
    ] {
        let a = serde_json::from_value(json!({"do": "select", "what": what, "id": id})).unwrap();
        assert_eq!(run(&mut app, &a)["ok"], false, "select {what} {id}");
    }
    let look = Action::ApplyLook {
        look: lumap_core::looks::LOOKS[0].name.into(),
        surface: Some("nope".into()),
    };
    assert_eq!(run(&mut app, &look)["ok"], false);
    assert_eq!(run(&mut app, &Action::Undo)["ok"], false, "nothing to undo");
    assert_eq!(run(&mut app, &Action::Redo)["ok"], false, "nothing to redo");
    let open = serde_json::from_value(json!({"do": "open", "path": "no/such.lumap.toml"})).unwrap();
    let reply = run(&mut app, &open);
    assert_eq!(reply["ok"], false, "a show that is not there: {reply}");
    assert_eq!(
        app.editor.project.name,
        demo_project().name,
        "the show stays"
    );
}

#[test]
fn a_cue_is_selected_in_the_cue_list() {
    let mut app = app(demo_project());
    let id = app.editor.store_cue("one", 0.0);
    app.editor.selection = Selection::Output("left".into());
    let a = serde_json::from_value(json!({"do": "select", "what": "cue", "id": id})).unwrap();
    assert_eq!(run(&mut app, &a)["ok"], true);
    assert_eq!(app.editor.selected_cue, Some(0));
    assert_eq!(app.editor.selection, Selection::Output("left".into()));
}

#[test]
fn live_values_are_set_the_way_osc_sets_them() {
    let mut app = app(demo_project());
    app.editor.enter_show_mode();
    let a = Action::Param {
        address: "/show/master".into(),
        value: json!(0.25),
    };
    assert_eq!(run(&mut app, &a)["ok"], true);
    assert_eq!(app.editor.project.master, 0.25);
    assert_eq!(
        app.editor.history.undo_len(),
        0,
        "live control keeps no undo"
    );
}

#[test]
fn adding_a_surface_live_is_refused_not_a_panic() {
    // Live with no content: the grid a new surface would get cannot be added either.
    let mut e = Editor::new(Project::default(), None);
    e.enter_show_mode();
    assert_eq!(e.add_surface("main"), None);
    assert!(e.project.surfaces.is_empty());
}

#[test]
fn a_finished_scan_leaves_the_wall_free_for_checks() {
    let mut app = app(demo_project());
    let dir = tempfile::tempdir().unwrap();
    let scan = crate::editor::scan::ScanSession::start(
        crate::editor::scan::Kind::Full,
        &app.editor,
        &["left".to_string()],
        "Test camera",
        dir.path().to_path_buf(),
        Instant::now(),
    );
    app.scan = Some(scan);
    assert!(app.scan_running());
    let busy = super::placed::Run::start(&app, "left").err().unwrap();
    assert!(busy.contains("scan is running"), "{busy}");
    if let Some(s) = app.scan.as_mut() {
        s.cancel(&mut app.editor);
    }
    assert!(!app.scan_running(), "a cancelled scan has finished");
    // Whatever stops the check now, it is not the finished scan.
    if let Err(e) = super::placed::Run::start(&app, "left") {
        assert!(!e.contains("scan is running"), "{e}");
    }
}

#[test]
fn live_a_pattern_borrows_the_wall_only_while_no_show_runs() {
    let mut app = app(demo_project());
    app.editor.store_cue("Opening", 0.0);
    app.editor.store_cue("Closing", 0.0);
    app.editor.enter_show_mode();
    let identify = Action::Identify;
    // Live with nothing running, only the ambient scene: the wall can be borrowed.
    assert!(app.editor.wall_can_be_borrowed());
    assert_eq!(
        crate::editor::state::command_bus::refused_lab_action_live(&identify, true),
        None
    );
    // A show part way through has the room.
    assert!(app.editor.cue_go(0, 0.0));
    app.editor.tick_ambient(0.1);
    assert!(!app.editor.wall_can_be_borrowed());
    let reply = run(&mut app, &identify);
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(
        reply["error"],
        crate::editor::state::command_bus::refused_lab_action_live(&identify, false).unwrap(),
        "{reply}"
    );
    // So does a game, whoever starts it and whichever it is.
    let game = serde_json::from_value(json!({"do": "game", "builtin": "Light Chase"})).unwrap();
    let reply = run(&mut app, &game);
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(!app.editor.builtin_game_active());
    assert_eq!(app.editor.cues.current, Some(0), "the show goes on");
}

#[test]
fn opening_from_home_yields_a_frame_before_opening_a_window() {
    use lumap_control::lab::{LabRequest, Pending, Reply};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut app = app(Project::default());
    app.panels.home = true;
    let ctx = egui::Context::default();
    let actions = vec![
        Action::Open {
            path: path.to_string_lossy().into_owned(),
        },
        Action::OpenWindow {
            projector: "left".into(),
        },
    ];
    let (pending, rx) = Pending::new(LabRequest::Act(actions.clone()));
    let now = Instant::now();
    let plugin = app.lab.plugin_handle();
    // First frame: `open` leaves Home, then yields before `open_window` runs.
    let wait = super::advance_act(
        &mut app,
        &ctx,
        &plugin,
        super::ActBatch {
            pending,
            rest: actions,
            resume: now,
            done: Vec::new(),
            announced: false,
        },
        now,
        false,
    );
    assert!(!app.panels.home, "open leaves the Home screen");
    assert!(
        app.editor.open_outputs.is_empty(),
        "open_window waits one frame after leaving Home"
    );
    let Some(super::Wait::Act {
        pending,
        rest,
        resume,
        done,
        announced,
    }) = wait
    else {
        panic!("expected Wait::Act to yield for one frame");
    };
    assert_eq!(done.len(), 1);
    assert_eq!(rest.len(), 1);
    // Next frame: `open_window` runs on a normal editor frame and completes the batch.
    let after = super::advance_act(
        &mut app,
        &ctx,
        &plugin,
        super::ActBatch {
            pending,
            rest,
            resume,
            done,
            announced,
        },
        now,
        false,
    );
    assert!(after.is_none());
    assert_eq!(app.editor.open_outputs, vec!["left".to_string()]);
    match rx.try_recv().unwrap() {
        Reply::Json(v) => {
            let results = v["results"].as_array().unwrap();
            assert_eq!(results.len(), 2);
            assert_eq!(results[0]["ok"], true);
            assert_eq!(results[1]["ok"], true);
        }
        other => panic!("unexpected reply: {other:?}"),
    }
}

#[test]
fn add_surface_takes_name_and_corners_and_renames_while_idle_live() {
    use lumap_core::geom::Vec2;
    use lumap_core::warp::WarpKind;
    let mut app = app(demo_project());
    let ctx = egui::Context::default();
    let now = Instant::now();
    // Adding a named surface with corners while live & idle succeeds.
    app.editor.enter_show_mode();
    assert!(app.editor.wall_can_be_borrowed());
    let corners = [[0.1, 0.1], [0.4, 0.1], [0.4, 0.4], [0.1, 0.4]];
    let added = act::run(
        &mut app,
        &ctx,
        &Action::AddSurface {
            projector: "left".into(),
            name: Some("clock-spot".into()),
            corners: Some(corners),
        },
        now,
    );
    assert_eq!(added["ok"], true, "{added}");
    assert_eq!(added["result"]["surface"], "clock-spot");
    let surf = app.editor.project.surface("clock-spot").unwrap();
    assert_eq!(
        surf.warp,
        WarpKind::Quad(lumap_core::warp::Quad {
            corners: corners.map(|[x, y]| Vec2::new(x, y))
        })
    );

    // Put an ambient piece on it, then rename the surface while still live & idle.
    app.editor
        .ambient_put(crate::editor::state::ambient::Put {
            id: "clock-piece".into(),
            surface: "clock-spot".into(),
            content: crate::editor::state::ambient::Content::Source("bars".into()),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();
    let renamed = act::run(
        &mut app,
        &ctx,
        &Action::RenameSurface {
            surface: "clock-spot".into(),
            name: "bed-clock".into(),
        },
        now,
    );
    assert_eq!(renamed["ok"], true, "{renamed}");
    assert_eq!(renamed["result"]["surface"], "bed-clock");
    assert!(app.editor.project.surface("clock-spot").is_none());
    assert!(app.editor.project.surface("bed-clock").is_some());
    assert_eq!(
        app.editor
            .project
            .ambient
            .piece("clock-piece")
            .unwrap()
            .surface,
        "bed-clock"
    );

    // Once a cue show is actually running, live surface edits are refused.
    app.editor.exit_show_mode();
    app.editor.store_cue("Opening", 0.0);
    app.editor.store_cue("Closing", 0.0);
    app.editor.enter_show_mode();
    assert!(app.editor.cue_go(0, 0.0));
    app.editor.tick_ambient(0.1);
    assert!(!app.editor.wall_can_be_borrowed());
    let blocked = act::run(
        &mut app,
        &ctx,
        &Action::RenameSurface {
            surface: "bed-clock".into(),
            name: "denied".into(),
        },
        now,
    );
    assert_eq!(blocked["ok"], false, "{blocked}");
}

#[test]
fn lab_core_submits_without_http_server_and_answers_vision_routes() {
    use lumap_control::lab::{LabRequest, Reply};
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    assert!(!app.lab.has_server());
    let ctx = egui::Context::default();
    let now = Instant::now();

    let rx = app.lab.submit(LabRequest::State);
    let mut lab = std::mem::take(&mut app.lab);
    lab.tick(&mut app, &ctx, now);
    app.lab = lab;
    match rx.try_recv().unwrap() {
        Reply::Json(v) => assert!(v["projectors"].is_array()),
        other => panic!("expected Json reply, got {other:?}"),
    }

    // Install a synthetic scan on `left` and verify both VisionToProjector and VisionSnap.
    let dir = tempfile::tempdir().unwrap();
    let (cw, ch, pw, ph) = (40u32, 30u32, 80u32, 60u32);
    let mut corr = lumap_vision::correspondence::Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj: vec![[f32::NAN; 2]; (cw * ch) as usize],
        confidence: vec![255; (cw * ch) as usize],
        band: Vec::new(),
    };
    for y in 0..ch {
        for x in 0..cw {
            corr.proj[(y * cw + x) as usize] = [x as f32 * 2.0, y as f32 * 2.0];
        }
    }
    let cam_photo = lumap_vision::Rgba::from_fn(cw, ch, |x, y| {
        if (10..30).contains(&x) && (8..22).contains(&y) {
            [240, 240, 240, 255]
        } else {
            [15, 15, 15, 255]
        }
    });
    let gray = lumap_vision::Gray::from_rgba(&cam_photo);
    let scan = crate::editor::scan::ScanData::build(
        "left",
        dir.path().to_path_buf(),
        "",
        corr,
        gray.clone(),
        gray,
        &cam_photo,
        &lumap_vision::graycode::ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 0.8,
            bits_x: 6,
            bits_y: 5,
        },
    );
    app.editor.scans.put(scan);

    let rx_map = app.lab.submit(LabRequest::VisionToProjector {
        projector: "left".into(),
        points: vec![[0.5, 0.5]],
        normalized: true,
    });
    let rx_snap = app.lab.submit(LabRequest::VisionSnap {
        projector: "left".into(),
        points: vec![[22.0, 17.0], [58.0, 17.0], [58.0, 43.0], [22.0, 43.0]],
        reach: Some(6.0),
        step: "either".into(),
    });
    let mut lab = std::mem::take(&mut app.lab);
    lab.tick(&mut app, &ctx, now);
    app.lab = lab;

    match rx_map.try_recv().unwrap() {
        Reply::Json(v) => {
            assert_eq!(v["projector"], "left");
            let pt = &v["points"][0]["normalized"];
            assert!((pt[0].as_f64().unwrap() - 0.5).abs() < 0.05);
            assert!((pt[1].as_f64().unwrap() - 0.5).abs() < 0.05);
        }
        other => panic!("expected Json reply, got {other:?}"),
    }
    match rx_snap.try_recv().unwrap() {
        Reply::Json(v) => {
            assert_eq!(v["projector"], "left");
            assert!(v["found"].as_u64().unwrap() > 0);
        }
        other => panic!("expected Json reply, got {other:?}"),
    }
}

#[test]
fn rig_route_reports_holder_and_lab_scan_closes_sheet_on_finish() {
    use lumap_control::lab::{LabRequest, Reply};
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let ctx = egui::Context::default();
    let now = Instant::now();

    // Idle rig reports not busy and holder == null.
    let rx_idle = app.lab.submit(LabRequest::Rig);
    let mut lab = std::mem::take(&mut app.lab);
    lab.tick(&mut app, &ctx, now);
    app.lab = lab;
    match rx_idle.try_recv().unwrap() {
        Reply::Json(v) => {
            assert_eq!(v["busy"], false);
            assert!(v["holder"].is_null());
            assert_eq!(v["holds"]["camera_hold"], false);
        }
        other => panic!("expected Json reply, got {other:?}"),
    }

    // Active camera_hold reports holder == "camera_hold" with remaining seconds.
    app.live.camera_hold = Some(now + std::time::Duration::from_secs(5));
    let rx_held = app.lab.submit(LabRequest::Rig);
    let mut lab = std::mem::take(&mut app.lab);
    lab.tick(&mut app, &ctx, now);
    app.lab = lab;
    match rx_held.try_recv().unwrap() {
        Reply::Json(v) => {
            assert_eq!(v["busy"], true);
            assert_eq!(v["holder"], "camera_hold");
            assert_eq!(v["holds"]["camera_hold"], true);
            assert!(v["holds"]["hold_remaining_secs"].as_f64().unwrap() > 0.0);
        }
        other => panic!("expected Json reply, got {other:?}"),
    }
    app.live.camera_hold = None;

    // A lab-started scan closes its sheet automatically when it finishes while keeping scan_outcome.
    let mut p = demo_project();
    p.outputs[0].placement = None;
    let mut scan_app = crate::editor::ui_tests::app(Editor::new(p, None));
    scan_app
        .start_scan(crate::editor::scan::Kind::Full, Some("left"), now)
        .unwrap();
    scan_app.live.lab_scan = true;
    assert!(scan_app.panels.scan_sheet);
    scan_app.cancel_scan();
    scan_app.tick_scan(now + std::time::Duration::from_millis(16));
    assert!(
        !scan_app.panels.scan_sheet,
        "lab scan must close sheet on finish"
    );
    let state = super::images::state(&mut scan_app);
    assert_eq!(state["scan_outcome"], "cancelled");

    // A manual UI scan leaves its sheet open on completion/cancel.
    let mut ui_scan = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    ui_scan
        .start_scan(crate::editor::scan::Kind::Full, Some("left"), now)
        .unwrap();
    assert!(!ui_scan.live.lab_scan);
    ui_scan.cancel_scan();
    ui_scan.tick_scan(now + std::time::Duration::from_millis(16));
    assert!(ui_scan.panels.scan_sheet, "manual scan keeps sheet open");
}

#[test]
fn lint_route_checks_projector_frame_against_scan_and_blend() {
    use image::ImageEncoder;
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.editor.edit(|p| p.outputs[0].blend.left.width = 0.25);
    let out_id = app.editor.project.outputs[0].id.clone();

    let mut rgba = vec![0u8; 32 * 16 * 4];
    for y in 0..16 {
        for x in 0..6 {
            let k = (y * 32 + x) * 4;
            rgba[k..k + 4].copy_from_slice(&[240, 240, 240, 255]);
        }
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&rgba, 32, 16, image::ExtendedColorType::Rgba8)
        .unwrap();

    match super::lint::handle_frame_lint(&mut app, &out_id, &png) {
        lumap_control::lab::Reply::Json(v) => {
            assert_eq!(v["projector"], out_id);
            let codes: Vec<&str> = v["findings"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|f| f["code"].as_str())
                .collect();
            assert!(codes.contains(&"feathered_border"), "{v}");
        }
        other => panic!("expected Json reply, got {other:?}"),
    }
}

#[test]
fn editor_ops_mutate_project_and_viewpoints() {
    let mut app = app(demo_project());
    let dup: Action =
        serde_json::from_value(json!({"do": "duplicate", "surface": "wall-left"})).unwrap();
    let res = run(&mut app, &dup);
    assert_eq!(res["ok"], json!(true), "{res}");
    let copy_id = res["result"]["surface"].as_str().unwrap().to_string();
    assert!(app.editor.project.surface(&copy_id).is_some());

    let lock: Action =
        serde_json::from_value(json!({"do": "lock", "surface": copy_id, "locked": true})).unwrap();
    assert_eq!(run(&mut app, &lock)["ok"], json!(true));
    assert!(app.editor.is_locked(&copy_id));

    // Locked, its shape stays, and the answer says so.
    let locked = app.editor.project.clone();
    let corners = [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]];
    for edit in [
        json!({"do": "align", "surface": copy_id, "op": "flip_h"}),
        json!({"do": "curve", "surface": copy_id, "curved": true}),
        json!({"do": "mask", "surface": copy_id, "action": "add"}),
        json!({"do": "set_corners", "surface": copy_id, "corners": corners}),
        json!({"do": "param", "address": format!("/surface/{copy_id}/corner/0/x"), "value": 0.4}),
        json!({"do": "delete", "surface": copy_id}),
    ] {
        let reply = run(&mut app, &serde_json::from_value(edit.clone()).unwrap());
        assert_eq!(reply["ok"], json!(false), "{edit}: {reply}");
        assert!(reply.to_string().contains("is locked"), "{edit}: {reply}");
        assert_eq!(app.editor.project, locked, "{edit}");
    }
    app.editor.set_locked(&copy_id, false);

    let curve: Action =
        serde_json::from_value(json!({"do": "curve", "surface": copy_id, "curved": true})).unwrap();
    assert_eq!(run(&mut app, &curve)["ok"], json!(true));
    assert!(matches!(
        app.editor.project.surface(&copy_id).unwrap().warp,
        lumap_core::warp::WarpKind::Bezier(_)
    ));

    let mask: Action =
        serde_json::from_value(json!({"do": "mask", "surface": copy_id, "action": "add"})).unwrap();
    assert_eq!(run(&mut app, &mask)["ok"], json!(true));
    assert_eq!(app.editor.project.surface(&copy_id).unwrap().masks.len(), 1);

    let vp: Action = serde_json::from_value(json!({
        "do": "illusion_viewpoint",
        "id": "sofa",
        "name": "Sofa",
        "pairs": [
            [[0.1, 0.1], [0.2, 0.1]],
            [[0.9, 0.1], [0.8, 0.1]],
            [[0.9, 0.9], [0.85, 0.9]],
            [[0.1, 0.9], [0.15, 0.9]]
        ]
    }))
    .unwrap();
    assert_eq!(run(&mut app, &vp)["ok"], json!(true));
    assert!(app.editor.project.viewpoints.iter().any(|v| v.id == "sofa"));

    let del: Action = serde_json::from_value(json!({"do": "delete", "surface": copy_id})).unwrap();
    assert_eq!(run(&mut app, &del)["ok"], json!(true));
    assert!(app.editor.project.surface(&copy_id).is_none());
}

#[test]
fn deleting_the_selection_names_the_locked_surface_that_stays() {
    let mut app = app(demo_project());
    app.editor.set_locked("logo", true);
    app.editor.select_surface("logo", false);
    app.editor.select_surface("wall-left", true);
    let del: Action = serde_json::from_value(json!({"do": "delete"})).unwrap();
    let reply = run(&mut app, &del);
    assert_eq!(reply["ok"], json!(true), "{reply}");
    assert_eq!(reply["result"]["locked"], json!(["logo"]), "{reply}");
    assert!(app.editor.project.surface("wall-left").is_none());
    // Only the locked one is left chosen: nothing goes, and that is an error.
    let reply = run(&mut app, &del);
    assert_eq!(reply["ok"], json!(false), "{reply}");
    assert!(app.editor.project.surface("logo").is_some());
}

#[test]
fn the_companion_action_changes_the_ambient_scene_by_name() {
    let mut app = app(demo_project());
    let put: Action = serde_json::from_value(json!({
        "do": "companion",
        "ambient": {"op": "put", "what": {"illusion": "globe"}, "place": "surface 2"}
    }))
    .unwrap();
    assert_eq!(run(&mut app, &put)["ok"], json!(true));
    assert_eq!(
        app.editor.project.ambient.piece("globe").unwrap().surface,
        "wall-right"
    );
    let unclear: Action = serde_json::from_value(json!({
        "do": "companion",
        "ambient": {"op": "remove", "place": "the ceiling"}
    }))
    .unwrap();
    let reply = run(&mut app, &unclear);
    assert_eq!(reply["ok"], json!(false));
    assert!(
        reply["error"].as_str().unwrap().contains("wall-left"),
        "{reply}"
    );
    let off: Action = serde_json::from_value(json!({
        "do": "companion",
        "allow_ambient_edits": false,
        "ambient": {"op": "remove", "shows": "globe"}
    }))
    .unwrap();
    assert_eq!(run(&mut app, &off)["ok"], json!(false));
    assert!(!app.editor.project.companion.allow_ambient_edits);
    assert!(app.editor.project.ambient.piece("globe").is_some());
}

/// On purpose, not a hole: the lab has the owner's power (it listens on this computer only,
/// with the session's token, and can open any show), so, like opening a show, it may add a
/// widget that already names its file. What it may not do is change that file as a live value:
/// `set_param` on `/source/<id>/path` is refused for the lab as for a phone or OSC.
#[test]
fn the_lab_adds_a_widget_with_its_file_but_cannot_change_the_file_by_parameter() {
    use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind};
    let mut app = app(demo_project());
    let mut todo = WidgetConfig::preset(WidgetKind::TodoList);
    todo.path = "notes/todo.txt".into();
    let added = run(
        &mut app,
        &Action::AddSource {
            id: Some("todo".into()),
            content: SourceKind::Widget(todo),
        },
    );
    assert_eq!(added["ok"], true, "{added}");
    let path = |app: &LumapApp| match &app.editor.project.source("todo").unwrap().kind {
        SourceKind::Widget(cfg) => cfg.path.clone(),
        _ => unreachable!("a widget"),
    };
    assert_eq!(path(&app), "notes/todo.txt");
    let changed = run(
        &mut app,
        &Action::Param {
            address: "/source/todo/path".into(),
            value: json!("C:/Users/someone/.ssh/id_ed25519"),
        },
    );
    assert_eq!(changed["ok"], false, "{changed}");
    assert!(
        changed["error"]
            .as_str()
            .is_some_and(|e| e.contains("no parameter change sets it")),
        "{changed}"
    );
    assert_eq!(path(&app), "notes/todo.txt");
}
