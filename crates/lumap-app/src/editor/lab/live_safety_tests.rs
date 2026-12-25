//! What the lab can put on the wall around a live show and a Blackout: a pattern left up never
//! outlives Go live, taking one down is always allowed, and under Blackout nothing lights up.
//! And the written-out list of every lab action a live show refuses and every one it lets
//! through, each driven through the lab's own way in.

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::act;
use crate::editor::{Editor, LumapApp};
use eframe::egui;
use lumap_control::lab::{Action, BuiltinGame, Pattern};
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::project::demo_project;
use serde_json::Value;
use std::time::Instant;

fn app() -> LumapApp {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    // Two cues, so the first one running holds the room (the wall is not free).
    app.editor.store_cue("first", 0.0);
    app.editor.store_cue("second", 0.0);
    app
}

fn run(app: &mut LumapApp, a: &Action) -> Value {
    act::run(app, &egui::Context::default(), a, Instant::now())
}

fn pattern(pattern: Pattern) -> Action {
    Action::ShowPattern {
        projector: "left".into(),
        pattern,
    }
}

const WHITE: Pattern = Pattern::Solid {
    rgb: [255, 255, 255],
};

#[test]
fn a_lab_pattern_is_taken_down_by_go_live_and_can_always_be_cleared() {
    let mut app = app();
    let reply = run(&mut app, &pattern(WHITE));
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.editor.scan_pattern.is_some());

    // Go live through the lab, as the lumap-show skill does: the show takes the wall back.
    let reply = run(&mut app, &Action::GoLive);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.editor.show_mode);
    assert!(
        app.editor.scan_pattern.is_none(),
        "the lab's pattern covers the live show"
    );
    let first = app.editor.project.cues[0].id.clone();
    let reply = run(&mut app, &Action::Go { cue: Some(first) });
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!app.editor.wall_can_be_borrowed(), "a cue holds the room");

    // Putting one up is refused while the cue runs; taking one down never is.
    let reply = run(&mut app, &pattern(WHITE));
    assert_eq!(reply["ok"], false, "{reply}");
    let frame = std::sync::Arc::new(lumap_sources::Frame::solid(4, 4, [255, 255, 255, 255]));
    app.editor.scan_pattern = Some(("left".into(), frame));
    let reply = run(&mut app, &pattern(Pattern::Clear));
    assert_eq!(
        reply["ok"], true,
        "clearing a pattern was refused live: {reply}"
    );
    assert!(app.editor.scan_pattern.is_none());
    let reply = run(
        &mut app,
        &Action::Overlay {
            projector: "left".into(),
            overlay: Some("off".into()),
        },
    );
    assert_eq!(
        reply["ok"], true,
        "clearing an overlay was refused live: {reply}"
    );

    // The same through the command bus, the way every other caller takes it down.
    let now = app.editor.sources.time();
    let clear = Command::SetOverlay {
        output: "left".into(),
        overlay: None,
    };
    assert!(app
        .editor
        .dispatch(CommandEnvelope::new(Actor::Lab, clear), now)
        .is_ok());
    let grid = Command::SetOverlay {
        output: "left".into(),
        overlay: Some(lumap_core::project::Overlay::Grid),
    };
    assert!(app
        .editor
        .dispatch(CommandEnvelope::new(Actor::Lab, grid), now)
        .is_err());
}

#[test]
fn under_blackout_no_pattern_scan_or_picker_outline_lights_the_wall() {
    let mut app = app();
    let clock = app.editor.sources.time();
    assert!(app.editor.toggle_blackout(clock));
    assert!(app.editor.project.blackout);

    let reply = run(&mut app, &pattern(WHITE));
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(reply["error"], act::BLACKED_OUT_PATTERN);
    assert!(app.editor.scan_pattern.is_none(), "white under Blackout");
    // Taking one down is still allowed.
    let reply = run(&mut app, &pattern(Pattern::Clear));
    assert_eq!(reply["ok"], true, "{reply}");

    let started = app.start_scan(
        crate::editor::scan::Kind::Full,
        Some("left"),
        Instant::now(),
    );
    assert_eq!(
        started.unwrap_err(),
        "The wall is blacked out: end the blackout to scan."
    );
    assert!(app.editor.scan_pattern.is_none());

    // The screens picker's outline: drawn with the wall lit, not under Blackout.
    let surface = app
        .editor
        .project
        .surfaces
        .iter()
        .find(|s| s.output == "left")
        .unwrap()
        .id
        .clone();
    app.editor.screens.picker.open = true;
    app.editor.screens.picker.hover_surface = Some(surface.clone());
    assert!(crate::editor::batch7_sync::picker_outline_on_wall(&app.editor, "left").is_none());
    let clock = app.editor.sources.time();
    assert!(app.editor.toggle_blackout(clock));
    assert_eq!(
        crate::editor::batch7_sync::picker_outline_on_wall(&app.editor, "left").map(|s| &s.id),
        Some(&surface)
    );
}

/// What a live show answers a lab action with, written out here rather than asked of the policy
/// under test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Live {
    /// Refused all show long, with these words.
    Refused(&'static str),
    /// Refused with these words while a cue holds the room; let through between cues.
    WhileShowRuns(&'static str),
    /// Never refused for being live (the action may still refuse itself for its own reason).
    Allowed,
}

const SURFACES: Live = Live::Refused("Leave show mode to change the surfaces.");
const SURFACES_WHILE_SHOW_RUNS: Live = Live::WhileShowRuns(
    "A show is running: wait for it to end, or leave show mode, to change the surfaces.",
);
const PATTERN_WHILE_SHOW_RUNS: Live = Live::WhileShowRuns(
    "A show is running: wait for it to end, or leave show mode, to put up a pattern.",
);
const MAPPING: Live = Live::Refused("Leave show mode to change the room mapping.");
const ANOTHER_SHOW: Live = Live::Refused("Leave show mode to open or start another show.");
const MUSIC: Live = Live::Refused("Leave show mode to change the music or the made show.");
const UNDO: Live = Live::Refused("Leave show mode to undo or redo.");
const SCAN: Live = Live::Refused("Leave show mode to scan.");

/// Every lab action, classified. No catch-all: a new action does not compile until it is put in
/// one of these lists.
fn live(a: &Action) -> Live {
    match a {
        Action::Open { .. } | Action::Demo | Action::New { .. } => ANOTHER_SHOW,
        Action::StraightScreen { .. }
        | Action::MapRoom { .. }
        | Action::OutlineSurface { .. }
        | Action::BalanceLevels
        | Action::SquareSurface { .. }
        | Action::SnapEdges { .. }
        | Action::MakeLevel { .. }
        | Action::AcrossRoom { .. }
        | Action::SharePicture { .. }
        | Action::OwnPicture { .. }
        | Action::Pin { .. }
        | Action::Unpin { .. }
        | Action::SetCorners { .. }
        | Action::ApplyLook { .. }
        | Action::Delete { .. }
        | Action::Duplicate { .. }
        | Action::Lock { .. }
        | Action::Align { .. }
        | Action::Curve { .. }
        | Action::Mask { .. }
        | Action::IllusionViewpoint { .. } => SURFACES,
        Action::AddSurface { .. } | Action::RenameSurface { .. } => SURFACES_WHILE_SHOW_RUNS,
        Action::ApplyMapping { .. } | Action::ImportMapping { .. } => MAPPING,
        Action::AddSongs { .. } | Action::MakeShow { .. } | Action::ClearShow => MUSIC,
        Action::Undo | Action::Redo => UNDO,
        Action::ScanCloser { .. } | Action::ScanControl { .. } => SCAN,
        Action::StoreCue { .. } => Live::Refused("Leave show mode to store a cue."),
        Action::CloseWindow { .. } => {
            Live::Refused("A projector's window stays open during the show.")
        }
        Action::AlignCheck { .. } => Live::Refused("Leave show mode to check the alignment."),
        Action::CameraRotation { .. } => {
            Live::Refused("Leave show mode to turn the camera's picture.")
        }
        Action::Camera {
            device: Some(_), ..
        } => Live::Refused("Leave show mode to choose another camera."),
        Action::Identify => Live::WhileShowRuns(
            "A show is running: wait for it to end, or leave show mode, to identify the \
             projectors.",
        ),
        Action::Overlay { overlay, .. } => match overlay.as_deref() {
            None | Some("off" | "") => Live::Allowed,
            Some(_) => PATTERN_WHILE_SHOW_RUNS,
        },
        Action::Game {
            builtin: Some(BuiltinGame::On(true)),
            ..
        } => Live::WhileShowRuns("Stop the running show to launch Room Breaker."),
        Action::Game {
            builtin: Some(BuiltinGame::Named(_)),
            ..
        } => Live::WhileShowRuns("Stop the running show to launch a room game."),
        Action::Game {
            builtin: Some(BuiltinGame::On(false)) | None,
            ..
        }
        | Action::Camera { device: None, .. }
        | Action::ShowPattern {
            pattern: Pattern::Clear,
            ..
        }
        | Action::Save { .. }
        | Action::Step { .. }
        | Action::Select { .. }
        | Action::FollowCamera { .. }
        | Action::RoomEdge { .. }
        | Action::Seek { .. }
        | Action::Param { .. }
        | Action::Go { .. }
        | Action::StopShow
        | Action::OpenWindow { .. }
        | Action::GoLive
        | Action::LeaveLive
        | Action::Wait { .. }
        | Action::Recording { .. }
        | Action::Ambient { .. }
        | Action::AmbientPut { .. }
        | Action::AmbientRemove { .. }
        | Action::AmbientClear
        | Action::Notice { .. }
        | Action::AmbientKeepWall
        | Action::AddSource { .. }
        | Action::SetContent { .. }
        | Action::SaveMapping { .. }
        | Action::ExportMapping { .. }
        | Action::DeleteMapping { .. }
        | Action::Lamp { .. }
        | Action::Notify { .. }
        | Action::Rule { .. }
        | Action::Companion { .. }
        | Action::Pace { .. } => Live::Allowed,
        Action::ShowPattern { .. } => PATTERN_WHILE_SHOW_RUNS,
    }
}

/// The values the sweep's samples leave out that a live show answers differently: taking a
/// pattern or overlay down, and starting or stopping a built-in game.
fn other_samples() -> Vec<Action> {
    let s = |v: Value| serde_json::from_value::<Action>(v).unwrap();
    vec![
        s(serde_json::json!({"do": "overlay", "projector": "left", "overlay": "off"})),
        s(serde_json::json!({"do": "overlay", "projector": "left"})),
        pattern(Pattern::Clear),
        pattern(WHITE),
        s(serde_json::json!({"do": "game", "builtin": true})),
        s(serde_json::json!({"do": "game", "builtin": false})),
        s(serde_json::json!({"do": "game", "builtin": "light_chase"})),
    ]
}

/// The demo show live, with its first cue holding the room or with nothing running yet.
fn live_app(cue_running: bool) -> LumapApp {
    let mut app = app();
    app.editor.enter_show_mode();
    assert!(app.editor.show_mode);
    if cue_running {
        let first = app.editor.project.cues[0].id.clone();
        let reply = run(&mut app, &Action::Go { cue: Some(first) });
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(!app.editor.wall_can_be_borrowed(), "a cue holds the room");
    } else {
        assert!(app.editor.wall_can_be_borrowed(), "nothing holds the room");
    }
    app
}

/// How many tests share the actions in each state, so that they run beside each other: each
/// action needs a live show of its own.
const PARTS: usize = 2;

/// Runs every lab action of one part in a live show, with its first cue running or not.
fn every_action_live(cue_running: bool, part: usize) {
    let tmp = tempfile::tempdir().unwrap();
    let mut all = super::act_tests::samples(&tmp.path().join("live.lumap.toml"));
    all.extend(other_samples());
    // Every refusal the list above says, so a let-through action can be told apart from one the
    // live show turned away.
    let refusals: Vec<&str> = all
        .iter()
        .filter_map(|a| match live(a) {
            Live::Refused(words) | Live::WhileShowRuns(words) => Some(words),
            Live::Allowed => None,
        })
        .collect();
    assert!(
        refusals.len() > 25,
        "the list refuses something: {refusals:?}"
    );
    let state = if cue_running {
        "with a cue running"
    } else {
        "between cues"
    };
    for a in all.iter().skip(part).step_by(PARTS) {
        let refused = match live(a) {
            Live::Refused(words) => Some(words),
            Live::WhileShowRuns(words) if cue_running => Some(words),
            Live::WhileShowRuns(_) | Live::Allowed => None,
        };
        let mut app = live_app(cue_running);
        let before = app.editor.project.clone();
        let saved = before.to_toml().unwrap();
        let undo = app.editor.history.undo_len();
        let reply = run(&mut app, a);
        if let Some(words) = refused {
            assert_eq!(reply["ok"], false, "{a:?} {state} must be refused: {reply}");
            assert_eq!(reply["error"], words, "{a:?} {state} said the wrong thing");
            assert_eq!(
                app.editor.project.to_toml().unwrap(),
                saved,
                "{a:?} {state} changed the live show"
            );
            assert_eq!(app.editor.project, before, "{a:?} {state}");
            assert_eq!(
                app.editor.history.undo_len(),
                undo,
                "{a:?} {state} left an undo step"
            );
            assert!(app.editor.show_mode, "{a:?} {state} left show mode");
        } else {
            let said = reply["error"].as_str().unwrap_or_default();
            assert!(
                !refusals.contains(&said),
                "{a:?} {state} must not be refused for being live: {reply}"
            );
        }
    }
}

#[test]
fn live_every_lab_action_is_refused_or_let_through_as_written_out_here_with_a_cue_running_part_1() {
    every_action_live(true, 0);
}

#[test]
fn live_every_lab_action_is_refused_or_let_through_as_written_out_here_with_a_cue_running_part_2() {
    every_action_live(true, 1);
}

#[test]
fn live_every_lab_action_is_refused_or_let_through_as_written_out_here_between_cues_part_1() {
    every_action_live(false, 0);
}

#[test]
fn live_every_lab_action_is_refused_or_let_through_as_written_out_here_between_cues_part_2() {
    every_action_live(false, 1);
}
