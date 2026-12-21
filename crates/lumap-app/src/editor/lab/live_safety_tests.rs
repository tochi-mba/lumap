//! What the lab can put on the wall around a live show and a Blackout: a pattern left up never
//! outlives Go live, taking one down is always allowed, and under Blackout nothing lights up.

#![allow(clippy::unwrap_used)]

use super::act;
use crate::editor::{Editor, LumapApp};
use eframe::egui;
use lumap_control::lab::{Action, Pattern};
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
