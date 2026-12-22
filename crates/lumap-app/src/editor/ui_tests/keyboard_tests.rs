//! The editor without a mouse: the ring shows which button has the keyboard also where the
//! button has colours of its own, cues move with keys and have their menu behind a "..." and the
//! menu key, and the canvas has a name and gives its handles to Tab.

#![allow(clippy::unwrap_used)]

use super::beat_cut_tests::{studio, until_listed};
use super::context_menu_tests::{item, right_click_at};
use super::*;
use crate::editor::canvas;
use crate::editor::handles::Handle;
use crate::editor::panels::confirm_delete;
use crate::editor::panels::steps::{cue_menu, music_menus, record_cut};
use crate::theme::focus::has_ring;
use egui_kittest::kittest::NodeT;

/// Whether the control called `label` has the keyboard, and whether it has the ring.
fn focus_and_ring(h: &Harness<'static, LumapApp>, label: &str) -> (bool, bool) {
    let node = h.get_by_label(label);
    (node.accesskit_node().is_focused(), has_ring(h, node.rect()))
}

#[test]
fn tab_to_delete_for_good_shows_that_it_has_the_keyboard() {
    let (mut h, _fake, _dir, film) = studio();
    click(&mut h, record_cut::HEADER);
    until_listed(&mut h);
    let line = record_cut::film_label(&film);
    h.get_by_label(&line).scroll_to_me();
    h.run_steps(6);
    let at = h.get_by_label(&line).rect().center();
    right_click_at(&mut h, at);
    item(&mut h, music_menus::DELETE_TAKE);

    // The dialog opens with the keyboard on the button that keeps the film.
    assert_eq!(focus_and_ring(&h, confirm_delete::CANCEL), (true, true));
    assert_eq!(focus_and_ring(&h, confirm_delete::DELETE), (false, false));
    h.key_press(Key::Tab);
    settle(&mut h);
    assert_eq!(focus_and_ring(&h, confirm_delete::CANCEL), (false, false));
    assert_eq!(focus_and_ring(&h, confirm_delete::DELETE), (true, true));
    assert!(film.is_file());
}

/// Three cues in Perform, none of them selected.
fn three_cues() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    cue_list(&mut h);
    for name in ["opening", "middle", "finale"] {
        h.state_mut().editor.store_cue(name, 0.5);
    }
    h.state_mut().editor.selected_cue = None;
    settle(&mut h);
    h
}

/// Gives the cue called `name` the keyboard, scrolled into view.
fn focus_cue(h: &mut Harness<'static, LumapApp>, name: &str) {
    h.get_by_label(name).scroll_to_me();
    h.run_steps(6);
    h.get_by_label(name).focus();
    settle(h);
}

fn order(h: &Harness<'static, LumapApp>) -> Vec<String> {
    let cues = &h.state().editor.project.cues;
    cues.iter().map(|c| c.name.clone()).collect()
}

#[test]
fn alt_down_and_alt_up_move_the_cue_that_has_the_keyboard_in_both_views() {
    let _settings = settings_guard();
    for view in ["Cue list", "Storyboard"] {
        let mut h = three_cues();
        click(&mut h, view);
        let steps = h.state().editor.history.undo_len();

        // Without the keyboard on a cue the keys move nothing.
        h.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
        settle(&mut h);
        assert_eq!(order(&h), ["opening", "middle", "finale"], "{view}");

        focus_cue(&mut h, "opening");
        h.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
        settle(&mut h);
        assert_eq!(order(&h), ["middle", "opening", "finale"], "{view}");
        assert_eq!(h.state().editor.status, "Moved opening down", "{view}");
        assert_eq!(h.state().editor.history.undo_len(), steps + 1, "{view}");

        // The keyboard went with it: the same key moves the same cue on.
        h.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
        settle(&mut h);
        assert_eq!(order(&h), ["middle", "finale", "opening"], "{view}");
        h.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
        settle(&mut h);
        assert_eq!(order(&h), ["middle", "finale", "opening"], "{view}");
        assert_eq!(h.state().editor.status, "It is the last cue already.");
        assert_eq!(h.state().editor.history.undo_len(), steps + 2, "{view}");

        h.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
        settle(&mut h);
        assert_eq!(order(&h), ["middle", "opening", "finale"], "{view}");
        assert_eq!(h.state().editor.status, "Moved opening up", "{view}");
        assert!(h.state_mut().editor.undo());
        assert_eq!(order(&h), ["middle", "finale", "opening"], "{view}");
    }
}

#[test]
fn a_cues_menu_opens_from_its_more_button_and_with_the_menu_key() {
    let _settings = settings_guard();
    for view in ["Cue list", "Storyboard"] {
        let mut h = three_cues();
        click(&mut h, view);

        focus_cue(&mut h, "opening");
        assert!(h.query_by_label(cue_menu::DUPLICATE).is_none(), "{view}");
        h.key_press(Key::Menu);
        settle(&mut h);
        item(&mut h, cue_menu::DUPLICATE);
        assert_eq!(
            order(&h),
            ["opening", "opening copy", "middle", "finale"],
            "{view}"
        );

        // The list has the button on the cue in hand, the Storyboard on every card.
        h.state_mut().editor.selected_cue = Some(2);
        settle(&mut h);
        click(&mut h, "More for middle");
        for same in [cue_menu::GO, cue_menu::QUICK_FADE, cue_menu::DELETE] {
            assert!(h.query_by_label(same).is_some(), "{view}: {same}");
        }
        item(&mut h, cue_menu::MOVE_DOWN);
        assert_eq!(
            order(&h),
            ["opening", "opening copy", "finale", "middle"],
            "{view}"
        );
    }
}

#[test]
fn the_canvas_has_a_name_and_tab_goes_from_it_to_the_handles() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    let name = canvas::NAME;
    assert_eq!(
        h.get_by_label(name).accesskit_node().description(),
        Some(canvas::HOW_BY_KEYBOARD.to_string())
    );

    // With no surface selected there are no handles, and Tab goes on.
    assert_eq!(h.state().editor.selection, Selection::None);
    h.get_by_label(name).focus();
    settle(&mut h);
    assert!(h.get_by_label(name).accesskit_node().is_focused());
    h.key_press(Key::Tab);
    settle(&mut h);
    assert!(!h.get_by_label(name).accesskit_node().is_focused());
    assert_eq!(h.state().canvas.handles.active, None);

    h.state_mut().editor.select_surface("wall-left", false);
    settle(&mut h);
    h.get_by_label(name).focus();
    settle(&mut h);
    for corner in 0..2 {
        h.key_press(Key::Tab);
        settle(&mut h);
        assert_eq!(h.state().canvas.handles.active, Some(Handle::Warp(corner)));
    }
    let before = surface_warp(&h, "wall-left").points();
    h.key_press(Key::ArrowDown);
    settle(&mut h);
    let after = surface_warp(&h, "wall-left").points();
    assert!(
        after[1].y > before[1].y,
        "{:?} to {:?}",
        before[1],
        after[1]
    );
    assert_eq!(after[0], before[0]);
}

#[test]
fn tab_stops_at_the_canvas_before_it_chooses_a_corner() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.select_surface("wall-left", false);
    settle(&mut h);
    for _ in 0..300 {
        if focus_and_ring(&h, canvas::NAME).0 {
            break;
        }
        h.key_press(Key::Tab);
        settle(&mut h);
    }
    assert_eq!(focus_and_ring(&h, canvas::NAME), (true, true));
    assert_eq!(h.state().canvas.handles.active, None);
    h.key_press(Key::Tab);
    settle(&mut h);
    assert_eq!(h.state().canvas.handles.active, Some(Handle::Warp(0)));

    // The keyboard is nobody's now, so Blackout's key works.
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
}
