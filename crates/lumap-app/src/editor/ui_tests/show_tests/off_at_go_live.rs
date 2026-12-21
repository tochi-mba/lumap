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
