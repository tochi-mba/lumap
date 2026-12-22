//! Saving what is on now into a cue keeps what a person wrote into that cue.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::{item, right_click_at};
use super::*;
use crate::editor::panels::steps::cue_menu;
use lumap_core::params::ParamValue;

/// A cue called "opening" that holds the live look and two addresses written by hand, selected
/// in the cue list; then the logo is dimmed.
fn a_hand_written_cue() -> Harness<'static, LumapApp> {
    let mut e = Editor::new(demo_project(), None);
    e.store_cue("opening", 1.0);
    let values = &mut e.project.cues[0].values;
    values.insert("/surface/logo/z".into(), ParamValue::Number(4.0));
    values.insert("/show/master".into(), ParamValue::Number(0.6));
    let mut h = harness(e);
    cue_list(&mut h);
    let editor = &mut h.state_mut().editor;
    editor.selected_cue = Some(0);
    editor.set_param("/surface/logo/opacity", ParamValue::Number(0.25));
    editor.commit();
    settle(&mut h);
    h
}

/// The two are still there, the logo is as it is on the wall, and one undo takes it back.
fn saved_and_kept(h: &mut Harness<'static, LumapApp>, steps: usize) {
    let editor = &h.state().editor;
    let values = &editor.project.cues[0].values;
    assert_eq!(values["/surface/logo/z"], ParamValue::Number(4.0));
    assert_eq!(values["/show/master"], ParamValue::Number(0.6));
    assert_eq!(values["/surface/logo/opacity"], ParamValue::Number(0.25));
    let said = "Changed 1 setting in opening. Kept 2 more that it sets.";
    assert_eq!(editor.status, said);
    assert_eq!(editor.history.undo_len(), steps + 1);
    assert!(h.query_all_by_label(said).next().is_some(), "on screen");

    assert!(h.state_mut().editor.undo());
    let values = &h.state().editor.project.cues[0].values;
    assert_eq!(values["/surface/logo/opacity"], ParamValue::Number(0.8));
    assert_eq!(values["/surface/logo/z"], ParamValue::Number(4.0));
}

#[test]
fn the_save_button_keeps_what_was_written_by_hand_and_the_card_lists_it() {
    let _settings = settings_guard();
    let mut h = a_hand_written_cue();
    assert!(h.query_by_label("logo z: 4.00").is_none(), "folded away");
    click(&mut h, "Also sets 2 more things");
    h.run_steps(20);
    assert!(h.query_by_label("logo z: 4.00").is_some());
    assert!(h.query_by_label("Master: 60 %").is_some());

    let steps = h.state().editor.history.undo_len();
    click(&mut h, "Save what is on now into opening");
    saved_and_kept(&mut h, steps);
}

#[test]
fn the_cues_menu_keeps_what_was_written_by_hand() {
    let _settings = settings_guard();
    let mut h = a_hand_written_cue();
    let steps = h.state().editor.history.undo_len();
    h.get_by_label("opening").scroll_to_me();
    h.run_steps(6);
    let at = h.get_by_label("opening").rect().center();
    right_click_at(&mut h, at);
    item(&mut h, cue_menu::UPDATE);
    saved_and_kept(&mut h, steps);
}

#[test]
fn a_plain_cue_has_no_fold() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    cue_list(&mut h);
    h.state_mut().editor.store_cue("opening", 1.0);
    settle(&mut h);
    assert!(h.query_by_label("Delete cue").is_some(), "its card is open");
    assert!(h.query_by_label_contains("Also sets").is_none());
}
