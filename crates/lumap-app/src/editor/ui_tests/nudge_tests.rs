//! The arrow keys move the surface that is chosen, and a new surface lands beside the one it
//! would hide, through the real pointer and keys.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::editor::handles::Handle;
use lumap_core::warp::Quad;

/// Design, with `wall-left` over the middle of its projector, nothing chosen and nothing to undo.
fn on_canvas() -> (Harness<'static, LumapApp>, Mapping) {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    let editor = &mut h.state_mut().editor;
    editor.set_warp(
        "wall-left",
        WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.25, 0.25),
                Vec2::new(0.6, 0.25),
                Vec2::new(0.6, 0.7),
                Vec2::new(0.25, 0.7),
            ],
        }),
    );
    editor.commit();
    editor.selection = Selection::None;
    editor.history.clear();
    settle(&mut h);
    let rect = h.state().canvas.last_rect.unwrap();
    (h, Mapping { rect })
}

fn points(h: &Harness<'static, LumapApp>, id: &str) -> Vec<Vec2> {
    surface_warp(h, id).points()
}

/// Asserts that every point went `x` and `y` pixels of the 1920 x 1080 projector.
fn assert_all_moved(before: &[Vec2], after: &[Vec2], x: f64, y: f64) {
    assert_eq!(before.len(), after.len());
    let by = Vec2::new(x / 1920.0, y / 1080.0);
    for (was, is) in before.iter().zip(after) {
        assert!(is.distance(*was + by) < 1e-9, "{was:?} to {is:?}");
    }
}

#[test]
fn a_click_on_a_surface_is_enough_for_the_arrows_to_move_it() {
    let _settings = settings_guard();
    let (mut h, map) = on_canvas();
    let start = points(&h, "wall-left");
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    assert_eq!(points(&h, "wall-left"), start, "nothing is chosen");

    click_at(&mut h, map.to_screen(Vec2::new(0.4, 0.4)));
    assert_eq!(h.state().editor.selected_surfaces(), ["wall-left"]);
    // Three quick presses, with frames between them, are one step to undo.
    for (key, modifiers) in [
        (Key::ArrowRight, Modifiers::NONE),
        (Key::ArrowDown, Modifiers::SHIFT),
        (Key::ArrowLeft, Modifiers::ALT),
    ] {
        h.key_press_modifiers(modifiers, key);
        h.run_steps(2);
    }
    assert_all_moved(&start, &points(&h, "wall-left"), 0.9, 10.0);
    assert_eq!(h.state().editor.history.undo_len(), 1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(points(&h, "wall-left"), start);

    // Blackout's key still works after it.
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
}

#[test]
fn quick_presses_on_several_surfaces_are_one_step_to_undo() {
    let _settings = settings_guard();
    let (mut h, _map) = on_canvas();
    let editor = &mut h.state_mut().editor;
    let other = editor.add_surface("left").unwrap();
    editor.select_surface("wall-left", true);
    editor.history.clear();
    settle(&mut h);
    let before = [points(&h, "wall-left"), points(&h, &other)];
    for _ in 0..3 {
        h.key_press(Key::ArrowUp);
        h.run_steps(2);
    }
    assert_all_moved(&before[0], &points(&h, "wall-left"), 0.0, -3.0);
    assert_all_moved(&before[1], &points(&h, &other), 0.0, -3.0);
    assert_eq!(h.state().editor.history.undo_len(), 1);
}

#[test]
fn a_new_surface_does_not_hide_the_last_and_the_arrows_move_all_of_it() {
    let _settings = settings_guard();
    let (mut h, map) = on_canvas();
    click(&mut h, "+ surface");
    let first = h.state().editor.selected_surfaces()[0].clone();
    assert_eq!(surface_warp(&h, &first), WarpKind::default());
    // A corner of the first one is chosen when the second comes.
    let corner = points(&h, &first)[2];
    click_at(&mut h, map.to_screen(corner) - egui::Vec2::new(3.0, 3.0));
    assert_eq!(h.state().canvas.handles.active, Some(Handle::Warp(2)));

    click(&mut h, "+ surface");
    let chosen = h.state().editor.selected_surfaces();
    let [second] = chosen.as_slice() else {
        panic!("one is chosen, not {chosen:?}")
    };
    assert_ne!(*second, first);
    assert_eq!(
        h.state().editor.status,
        format!("Added {second}. Ctrl+Z takes it back.")
    );
    let placed = points(&h, second);
    assert_all_moved(&points(&h, &first), &placed, 24.0, 24.0);
    h.key_press(Key::ArrowLeft);
    settle(&mut h);
    assert_all_moved(&placed, &points(&h, second), -1.0, 0.0);
    assert_eq!(surface_warp(&h, &first), WarpKind::default());
}

#[test]
fn a_duplicate_lands_beside_its_original() {
    let _settings = settings_guard();
    let (mut h, map) = on_canvas();
    click_at(&mut h, map.to_screen(Vec2::new(0.4, 0.4)));
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    settle(&mut h);
    assert_eq!(h.state().editor.selected_surfaces(), ["wall-left-copy"]);
    let original = points(&h, "wall-left");
    assert_all_moved(&original, &points(&h, "wall-left-copy"), 24.0, 24.0);
    assert_eq!(
        h.state().editor.status,
        "Added wall-left-copy. Ctrl+Z takes it back."
    );
}

#[test]
fn the_arrows_move_a_chosen_cut_out_and_not_its_surface() {
    let _settings = settings_guard();
    let (mut h, _map) = on_canvas();
    h.state_mut().editor.add_mask("wall-left");
    settle(&mut h);
    let cut = |h: &Harness<'static, LumapApp>| {
        let surface = h.state().editor.project.surface("wall-left").unwrap();
        surface.masks[0].points.clone()
    };
    let (surface, before) = (points(&h, "wall-left"), cut(&h));
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    let after = cut(&h);
    // A pixel of the projector is a larger share of a surface 0.35 of the picture wide.
    let by = 1.0 / 1920.0 / 0.35;
    for (was, is) in before.iter().zip(&after) {
        assert!((is.x - was.x - by).abs() < 1e-6, "{was:?} to {is:?}");
        assert!((is.y - was.y).abs() < 1e-6, "{was:?} to {is:?}");
    }
    assert_eq!(points(&h, "wall-left"), surface);
}

#[test]
fn the_arrows_move_nothing_from_a_field_under_a_menu_or_in_a_live_show() {
    let _settings = settings_guard();
    let (mut h, map) = on_canvas();
    let start = points(&h, "wall-left");
    let press_all = |h: &mut Harness<'static, LumapApp>| {
        // One way only: there and back again would hide a move.
        for key in [Key::ArrowRight, Key::ArrowDown] {
            h.key_press(key);
            settle(h);
        }
    };
    click_at(&mut h, map.to_screen(Vec2::new(0.4, 0.4)));
    h.get_by_role_and_label(Role::TextInput, "Name").focus();
    settle(&mut h);
    press_all(&mut h);
    assert_eq!(points(&h, "wall-left"), start, "a field has the keyboard");

    click_at(&mut h, map.to_screen(Vec2::new(0.4, 0.4)));
    click(&mut h, "Menu");
    assert!(egui::Popup::is_any_open(&h.ctx));
    press_all(&mut h);
    assert_eq!(points(&h, "wall-left"), start, "a menu is open");

    h.key_press(Key::Escape);
    settle(&mut h);
    h.state_mut().editor.select_surface("wall-left", false);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    press_all(&mut h);
    assert!(h.state().editor.show_mode);
    assert_eq!(points(&h, "wall-left"), start, "the show is live");
    assert_eq!(h.state().canvas.handles.active, None);
}
