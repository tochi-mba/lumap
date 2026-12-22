//! What a live show does when something goes wrong in front of people: an unplugged projector
//! and an error are said on the live console, and saving asks nothing.

#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::Placement;

fn display(name: &str, x: i32) -> MonitorInfo {
    MonitorInfo {
        name: name.into(),
        x,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    }
}

#[test]
fn an_unplugged_projector_is_said_on_the_live_console_and_so_is_its_return() {
    let mut h = harness(Editor::new(demo_project(), None));
    let both = vec![display("D1", 0), display("D2", 1920)];
    {
        let app = h.state_mut();
        app.monitors.clone_from(&both);
        app.editor.project.output_mut("left").unwrap().placement = Some(Placement {
            monitor: "D2".into(),
            x: 1920,
            y: 0,
        });
        app.editor.show_mode = true;
        app.editor.open_outputs = vec!["left".into()];
        app.take_displays(vec![display("D1", 0)]);
    }
    settle(&mut h);
    assert!(h.query_by_label("Projector: unplugged").is_some());
    assert!(h.query_by_label("Monitor left: unplugged").is_some());
    assert!(h.query_by_label("Projector left is unplugged.").is_some());
    assert!(h.query_by_label("Monitor right").is_some());
    assert!(h.query_by_label_contains("0 projector windows").is_some());
    assert!(h
        .query_by_label_contains("Plug it back in: the picture returns by itself")
        .is_some());
    // Back again: its window moves there, and the status says so.
    h.state_mut().take_displays(both);
    assert_eq!(
        h.state().editor.status,
        "The display of projector left is back, and its picture with it."
    );
    settle(&mut h);
    assert!(h.query_by_label("Projector: unplugged").is_none());
    assert!(h.query_by_label_contains("1 projector window ").is_some());
}

#[test]
fn one_line_says_what_is_on_the_wall_in_every_workspace() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.project.blackout = true;
    for ws in ["Rig", "Design", "Ambient", "Interactive", "Perform"] {
        workspace(&mut h, ws);
        assert!(
            h.query_by_label("Nothing is on the wall.").is_some(),
            "in {ws}"
        );
        assert!(h.query_by_label("No projector window is open.").is_some());
    }
    // The phone is told the same.
    assert_eq!(
        h.state().editor.stage.says.whole(),
        "Nothing is on the wall. No projector window is open."
    );
}

#[test]
fn an_error_during_a_show_is_seen_and_dismissed() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.show_mode = true;
    h.state_mut().panels.error = Some("The disk is full.".into());
    settle(&mut h);
    assert!(h.query_by_label("The disk is full.").is_some());
    click(&mut h, "Dismiss");
    assert!(h.query_by_label("The disk is full.").is_none());
    assert_eq!(h.state().panels.error, None);
}

#[test]
fn saving_a_live_show_that_has_no_file_asks_nothing() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let last = dir.path().join("last.lumap.toml");
    demo_project().save(&last).unwrap();
    let mut project = demo_project();
    project.name = "Friday".into();
    project.save(&dir.path().join("Friday.lumap.toml")).unwrap();
    let mut h = harness(Editor::new(project, None));
    h.state_mut().settings.recent = vec![last];
    h.state_mut().editor.show_mode = true;
    h.state_mut().save();
    let path = h.state().editor.path.clone().unwrap();
    assert_eq!(path, dir.path().join("Friday 2.lumap.toml"));
    assert!(path.is_file());
    assert!(h.state().editor.show_mode && !h.state().editor.dirty);
    h.state_mut().settings.recent.clear();
    h.state().settings.save();
}

#[test]
fn a_live_show_has_a_switch_that_stops_every_hand() {
    use super::super::panels::hands_pill::{OFF, ON};
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(h.query_by_label(ON).is_none(), "not while a show is made");
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    click(&mut h, ON);
    assert!(!h.state().editor.hands_on());
    assert!(h.query_by_label(ON).is_none());
    // Off the lock, and live again: it is as it was left, and the sheet says so.
    h.state_mut().editor.show_mode = false;
    settle(&mut h);
    assert!(h.query_by_label(OFF).is_none());
    click(&mut h, "Go live");
    assert!(h
        .query_by_label_contains("Follow hands, in Try your hands, turns them on")
        .is_some());
    click(&mut h, "Not yet");
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    click(&mut h, OFF);
    assert!(h.state().editor.hands_on());
}
