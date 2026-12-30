//! *Sing to the door* in the app: its box, what it says, and its big moment. No surface shows
//! the look while the box is ticked here, so no microphone is ever opened.

use super::*;
use crate::editor::panels::steps::room::moment::NOW;
use crate::editor::panels::steps::sing_ui::{PROMISE, STOP};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::looks::find;
use lumap_core::project::demo_project;
use lumap_session::room_ear::LISTEN;

/// The settings of the look, on the wall or only in the show.
fn settings_of_the_look(on_the_wall: bool) -> Harness<'static, LumapApp> {
    let mut p = demo_project();
    let look = find("Sing to the door").unwrap();
    let id = if on_the_wall {
        assert!(look.apply(&mut p, "wall-left"));
        p.surface("wall-left").unwrap().source.clone()
    } else {
        look.put_source(&mut p)
    };
    let mut h = harness(Editor::new(p, None));
    h.state_mut().editor.selection = Selection::Source(id);
    settle(&mut h);
    h
}

#[test]
fn the_box_is_the_yes_to_the_microphone_and_says_where_the_sound_goes() {
    let _settings = settings_guard();
    let mut h = settings_of_the_look(false);
    assert!(!h.state().editor.project.room_ear, "off as it comes");
    assert!(h.query_by_label(PROMISE).is_some());
    assert!(h.query_by_label_contains("The microphone is off").is_some());
    click(&mut h, LISTEN);
    assert!(h.state().editor.project.room_ear);
    assert!(h.state().editor.status.contains("stays on this computer"));
    // Nothing shows the look, so the microphone stays closed, and it says so.
    assert!(!h.state().editor.wants_room_ear());
    let says = if lumap_sources::live_input::system_sound::microphone_works_here() {
        "opens when a surface shows this look"
    } else {
        "works on Windows only so far"
    };
    assert!(h.query_by_label_contains(says).is_some());
    click(&mut h, LISTEN);
    assert!(!h.state().editor.project.room_ear);
}

#[test]
fn the_look_has_a_big_moment_and_other_looks_have_no_box() {
    let _settings = settings_guard();
    let mut h = settings_of_the_look(true);
    let id = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .source
        .clone();
    click(&mut h, NOW);
    assert!(h.state().editor.moments.asked_at(&id).is_some());
    let fire = find("Campfire").unwrap();
    let fire = h.state_mut().editor.add_source(fire.source_kind());
    h.state_mut().editor.selection = Selection::Source(fire);
    settle(&mut h);
    assert!(h.query_by_label(LISTEN).is_none());
    assert!(h.query_by_label(STOP).is_none());
}
