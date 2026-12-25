//! A projector that is off when the show goes live, switched on during it by a cue or a
//! controller (`/output/<id>/enabled 1`), through the real Go live button.

use super::super::*;
use crate::editor::outputs::dark_in_show;
use crate::editor::Editor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{demo_project, Placement};

/// What OSC, MIDI and a cue's follow-on send: `/output/<id>/enabled`, through the control bus.
fn switch(editor: &mut Editor, id: &str, on: bool) {
    let patch = ParamPatch {
        address: ParamAddress::parse(&format!("/output/{id}/enabled")).unwrap(),
        value: ParamValue::Bool(on),
    };
    let now = editor.sources.time();
    assert!(editor.handle_control(&patch, now));
}

/// Goes live through the check, as a person does on a show that is not ready.
fn go_live(h: &mut Harness<'static, LumapApp>) {
    click(h, "Go live");
    click(h, "Go live anyway");
    assert!(h.state().editor.show_mode);
}

#[test]
fn a_projector_off_at_go_live_gets_a_dark_window_and_lights_when_switched_on() {
    let mut project = demo_project();
    let right = project
        .outputs
        .iter_mut()
        .find(|o| o.id == "right")
        .unwrap();
    right.enabled = false;
    right.placement = Some(Placement {
        monitor: "DISPLAY2".into(),
        x: 1920,
        y: 0,
    });
    let mut h = harness(Editor::new(project, None));
    go_live(&mut h);
    let open = h.state().editor.open_outputs.clone();
    assert!(
        open.contains(&"right".to_string()) && open.contains(&"left".to_string()),
        "the projector that is off had no window, so switching it on would light nothing: {open:?}"
    );
    settle(&mut h);
    assert!(
        h.state().wall.contains_key("right"),
        "its window is drawn from the start"
    );
    assert!(
        dark_in_show(&h.state().editor, "right"),
        "off, its window paints black"
    );
    assert!(!dark_in_show(&h.state().editor, "left"));

    switch(&mut h.state_mut().editor, "right", true);
    settle(&mut h);
    assert!(h.state().editor.show_mode, "still live");
    assert!(
        !dark_in_show(&h.state().editor, "right"),
        "switched on during the show, it shows"
    );
    assert!(h.state().wall.contains_key("right"));
    assert_eq!(
        h.state().editor.open_outputs,
        open,
        "no window was opened or closed mid-show"
    );
}

#[test]
fn a_projector_off_and_on_no_display_is_named_when_the_show_goes_live() {
    let mut project = demo_project();
    project
        .outputs
        .iter_mut()
        .find(|o| o.id == "right")
        .unwrap()
        .enabled = false;
    let mut h = harness(Editor::new(project.clone(), None));
    go_live(&mut h);
    assert_eq!(
        h.state().editor.open_outputs,
        vec!["left".to_string()],
        "no stray window for a projector that is on no display"
    );
    // What going live tells the person, read the moment it is said (later frames may say more).
    let mut editor = Editor::new(project, None);
    editor.enter_show_mode();
    assert!(
        editor
            .status
            .contains("Projector right is off and on no display, so it stays dark"),
        "going live says the off projector stays dark: {}",
        editor.status
    );
    // With every projector on or on a display there is nothing to say.
    let mut editor = Editor::new(demo_project(), None);
    editor.enter_show_mode();
    assert_eq!(editor.status, "show mode: press Escape twice to leave");
}

/// Puts projector `id` on `display` and switches it on or off.
fn put(project: &mut lumap_core::project::Project, id: &str, display: &str, on: bool) {
    let o = project.outputs.iter_mut().find(|o| o.id == id).unwrap();
    o.enabled = on;
    o.placement = Some(Placement {
        monitor: display.into(),
        x: if display == "DISPLAY2" { 1920 } else { 0 },
        y: 0,
    });
}

#[test]
fn a_projector_off_on_the_display_of_one_that_is_on_gets_no_window_over_the_show() {
    // The demo's "right", switched off, was once placed on the display "left" now uses.
    let mut project = demo_project();
    put(&mut project, "left", "DISPLAY2", true);
    put(&mut project, "right", "DISPLAY2", false);
    let mut h = harness(Editor::new(project.clone(), None));
    go_live(&mut h);
    assert_eq!(
        h.state().editor.open_outputs,
        vec!["left".to_string()],
        "a black full-screen window for the off projector would cover the live picture"
    );
    settle(&mut h);
    assert!(h.state().wall.contains_key("left"));
    assert!(!h.state().wall.contains_key("right"));
    // Going live says it stays dark, read the moment it is said.
    let mut editor = Editor::new(project, None);
    editor.tick_screens(&monitors(), Some("DISPLAY1"));
    editor.enter_show_mode();
    assert_eq!(editor.open_outputs, vec!["left".to_string()]);
    assert!(
        editor.status.contains(
            "Projector right is off and shares its display with another projector or this \
             window, so it stays dark for the whole show."
        ),
        "{}",
        editor.status
    );
}

#[test]
fn a_projector_off_on_the_editors_display_gets_no_window_over_the_operators_screen() {
    let mut project = demo_project();
    put(&mut project, "left", "DISPLAY2", true);
    put(&mut project, "right", "DISPLAY1", false);
    let mut h = harness(Editor::new(project, None));
    h.state_mut().editor_monitor = Some("DISPLAY1".into());
    settle(&mut h);
    go_live(&mut h);
    assert_eq!(
        h.state().editor.open_outputs,
        vec!["left".to_string()],
        "the off projector's stale place is the editor's display: no black window over it"
    );
    // On a display of its own it still gets its dark window, ready to be switched on.
    let mut project = demo_project();
    project
        .outputs
        .iter_mut()
        .find(|o| o.id == "left")
        .unwrap()
        .placement = None;
    put(&mut project, "right", "DISPLAY2", false);
    let mut editor = Editor::new(project, None);
    editor.tick_screens(&monitors(), Some("DISPLAY1"));
    editor.enter_show_mode();
    assert_eq!(
        editor.open_outputs,
        vec!["left".to_string(), "right".to_string()]
    );
    assert_eq!(editor.status, "show mode: press Escape twice to leave");
}
