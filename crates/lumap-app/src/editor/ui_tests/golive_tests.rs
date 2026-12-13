//! Go live through the real UI: the check before show mode, its one-click fixes, going live
//! when everything is ticked, and a first-timer's whole way from the start page to the show.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::shell::Workspace;
use crate::editor::panels::DesignTab;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, Playback, Source, SourceKind};

#[test]
fn go_live_checks_the_show_and_fixes_what_it_can() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("live.lumap.toml");
    let mut h = harness(Editor::new(demo_project(), None));
    click(&mut h, "Go live");
    assert!(!h.state().editor.show_mode, "the check comes first");
    assert!(h.query_by_label("Before you go live").is_some());
    // Two floating projectors and one spare display: Setup decides where they go.
    assert!(h
        .query_by_label("left and right have no display yet")
        .is_some());
    click(&mut h, "Open Setup");
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    assert!(!h.state().panels.golive);

    // Test patterns are not content: the fix goes to Design Library.
    click(&mut h, "Go live");
    assert!(h
        .query_by_label("3 surfaces still show a test pattern")
        .is_some());
    click(&mut h, "Choose content");
    assert_eq!(h.state().panels.workspace, Workspace::Design);
    assert_eq!(h.state().panels.design_tab, DesignTab::Library);
    assert!(!h.state().panels.golive);
    let look = lumap_core::looks::find("Campfire").unwrap();
    let ids: Vec<String> = h
        .state()
        .editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    for id in &ids {
        look.apply(&mut h.state_mut().editor.project, id);
    }
    h.state_mut().editor.reload_sources();

    // Video without ffmpeg sends you to Settings.
    h.state_mut().panels.ffmpeg_ok = false;
    h.state_mut().editor.project.sources.push(Source {
        id: "clip".into(),
        kind: SourceKind::Video {
            path: "clip.mp4".into(),
            playback: Playback::default(),
        },
    });
    click(&mut h, "Go live");
    assert!(h
        .query_by_label("Video needs ffmpeg, and lumap cannot find it")
        .is_some());
    click(&mut h, "Open Settings");
    assert!(h.state().panels.settings_open);
    assert!(!h.state().panels.golive);
    click(&mut h, "Close settings");
    h.state_mut()
        .editor
        .project
        .sources
        .retain(|s| s.id != "clip");

    // With one projector off in show, the other fits the spare display: placed in place.
    h.state_mut().editor.project.outputs[1].enabled = false;
    click(&mut h, "Go live");
    assert!(h.query_by_label("left has no display yet").is_some());
    click(&mut h, "Place on free displays");
    let placement = h
        .state()
        .editor
        .project
        .output("left")
        .unwrap()
        .placement
        .clone()
        .unwrap();
    assert_eq!(placement.monitor, "DISPLAY2");
    assert!(h.query_by_label("1 projector on its display").is_some());
    assert!(
        h.state().panels.golive,
        "fixes in place keep the sheet open"
    );

    // A first cue, then save: every line ticks.
    h.state_mut().pace = crate::editor::pace::Pace::default();
    click(&mut h, "Store the first cue");
    assert_eq!(h.state().editor.project.cues.len(), 1);
    assert!(h.query_by_label("1 cue ready for GO").is_some());
    fake(&mut h, |d| d.save = Some(path.clone()));
    // Prevent wall-clock CI VM slowdowns from tripping the busy-computer warning.
    h.state_mut().pace = crate::editor::pace::Pace::default();
    click(&mut h, "Save the show");
    assert!(path.exists());
    // Re-reset after save under instrumented builds so >2s frame gaps do not trip busy_fps.
    h.state_mut().pace = crate::editor::pace::Pace::default();
    h.step();
    assert!(h
        .query_by_label("Saved, and autosaved while you work")
        .is_some());
    assert!(h.query_by_label("Ready to go live").is_some());
    assert!(h.query_by_label("Go live anyway").is_none());

    // Not yet closes it; Go live now goes live.
    click(&mut h, "Not yet");
    assert!(!h.state().panels.golive);
    h.state_mut().pace = crate::editor::pace::Pace::default();
    click(&mut h, "Go live");
    h.state_mut().pace = crate::editor::pace::Pace::default();
    h.step();
    click(&mut h, "Go live now");
    assert!(h.state().editor.show_mode);
    assert!(!h.state().panels.golive);
    assert_eq!(h.state().editor.open_outputs, vec!["left".to_string()]);
}

#[test]
fn a_first_timer_goes_from_the_start_page_to_a_live_show() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("first.lumap.toml");
    let mut h = harness(Editor::new(lumap_core::project::Project::default(), None));
    h.state_mut().panels.home = true;
    settle(&mut h);

    // Start page: one projector per spare display, each with a full-size surface.
    click(&mut h, "Create 1 projector(s)");
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    // The projector window is a separate OS window in the app; the harness embeds it.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    let projector = h.state().editor.project.outputs[0].id.clone();
    let surface = h.state().editor.project.surfaces[0].id.clone();

    // Rig is done: the coach line moves on to Design, where the surface is a layer.
    click(&mut h, "Open Design");
    assert_eq!(h.state().panels.workspace, Workspace::Design);
    assert!(h.query_by_label(&surface).is_some());

    // Drag a look onto the surface from Design Library.
    click(&mut h, "Library");
    let target = h.state().canvas.last_rect.unwrap().center();
    h.get_by_label("Anniversary").scroll_to_me();
    settle(&mut h);
    let tile = h.get_by_label("Anniversary").rect().center();
    drag(&mut h, tile, target);
    assert_eq!(
        h.state().editor.project.surface(&surface).unwrap().source,
        "look-anniversary"
    );

    // Perform: store the look as the first cue.
    workspace(&mut h, "Perform");
    assert_eq!(h.state().panels.workspace, Workspace::Perform);
    click(&mut h, "Store this look");
    assert_eq!(h.state().editor.project.cues.len(), 1);

    // Go live: only saving is left, and the check does it.
    click(&mut h, "Go live");
    assert!(h.query_by_label("Before you go live").is_some());
    assert!(h.query_by_label("1 projector on its display").is_some());
    assert!(h.query_by_label("Every surface has content").is_some());
    assert!(h.query_by_label("1 cue ready for GO").is_some());
    fake(&mut h, |d| d.save = Some(path.clone()));
    h.state_mut().pace = crate::editor::pace::Pace::default();
    click(&mut h, "Save the show");
    assert!(path.exists());
    h.state_mut().pace = crate::editor::pace::Pace::default();
    h.step();
    assert!(h.query_by_label("Ready to go live").is_some());
    click(&mut h, "Go live now");
    assert!(h.state().editor.show_mode);
    assert_eq!(h.state().editor.open_outputs, vec![projector]);
}

#[test]
fn the_displays_are_held_on_only_while_a_projector_window_is_open() {
    use lumap_sources::live_input::awake::Awake;
    let mut h = harness(Editor::new(demo_project(), None));
    settle(&mut h);
    h.state_mut().editor.open_outputs.push("left".into());
    settle(&mut h);
    assert!(
        !h.state().displays_held(),
        "tests leave the displays alone unless they ask"
    );
    // The app asks. Whether this system has a way to hold them is its own business.
    let can = Awake::hold().holding();
    h.state_mut().live.keep_awake = true;
    settle(&mut h);
    assert_eq!(h.state().displays_held(), can);
    // The last window closes: the displays may sleep again.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    assert!(!h.state().displays_held());
    // Show mode holds them too, with no window on this computer's own screens.
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert_eq!(h.state().displays_held(), can);
}

#[test]
fn busy_computer_warns_on_show_screen_and_go_live_sheet() {
    use std::time::{Duration, Instant};
    let mut h = harness(Editor::new(demo_project(), None));
    let mut at = Instant::now();
    // Feed enough slow frames to cover any initial partial window plus two 2s windows at ~10 fps.
    for _ in 0..65 {
        h.state_mut().pace.begin(at, true);
        h.state_mut().pace.done(
            crate::editor::pace::Part::Show,
            at + Duration::from_millis(60),
        );
        at += Duration::from_millis(100);
    }
    assert!(h.state().pace.is_busy());
    // Go-live sheet warns before entering show mode.
    click(&mut h, "Go live");
    assert!(h.query_by_label_contains("The computer is busy").is_some());
    click(&mut h, "Not yet");

    // In show mode, feeding slow frames keeps Pace busy and shows the banner.
    h.state_mut().editor.show_mode = true;
    for _ in 0..65 {
        h.state_mut().pace.begin(at, true);
        at += Duration::from_millis(100);
    }
    settle(&mut h);
    assert!(h
        .query_by_label_contains("The computer is busy: playing at")
        .is_some());
}
