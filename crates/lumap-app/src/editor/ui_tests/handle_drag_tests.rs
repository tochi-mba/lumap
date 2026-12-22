//! Fitting a surface by hand on the canvas: whole surfaces, corners and sides, through the real
//! pointer and keys.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::handles::{lens, sides, Handle};
use super::*;
use lumap_core::warp::Quad;

fn quad(left: f64, top: f64, right: f64, bottom: f64) -> WarpKind {
    WarpKind::Quad(Quad {
        corners: [
            Vec2::new(left, top),
            Vec2::new(right, top),
            Vec2::new(right, bottom),
            Vec2::new(left, bottom),
        ],
    })
}

/// Design, with `wall-left` chosen and laid out as `warp`, and nothing to undo.
fn fitting(warp: WarpKind, snap: bool) -> (Harness<'static, LumapApp>, Mapping) {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.select_surface("wall-left", false);
    h.state_mut().editor.set_warp("wall-left", warp);
    h.state_mut().editor.commit();
    h.state_mut().editor.history.clear();
    h.state_mut().canvas.handles.snap = snap;
    h.state_mut().canvas.magnifier = true;
    h.state_mut().canvas.show_grid = false;
    settle(&mut h);
    let rect = h.state().canvas.last_rect.unwrap();
    (h, Mapping { rect })
}

fn points(h: &Harness<'static, LumapApp>) -> Vec<Vec2> {
    surface_warp(h, "wall-left").points()
}

/// Presses at `from` and goes by `by` in 40 small steps, a frame each. Does not let go.
fn slowly(h: &mut Harness<'static, LumapApp>, from: egui::Pos2, by: egui::Vec2) {
    h.hover_at(from);
    settle(h);
    h.drag_at(from);
    settle(h);
    for step in 1..=40u8 {
        h.hover_at(from + by * (f32::from(step) / 40.0));
        h.run_steps(1);
    }
}

#[test]
fn forty_slow_frames_off_a_line_end_where_the_pointer_ends() {
    let _settings = settings_guard();
    // The right side lies on the middle of the picture.
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.5, 0.6), true);
    let from = map.to_screen(Vec2::new(0.35, 0.4));
    slowly(&mut h, from, egui::vec2(40.0, 0.0));
    h.drop_at(from + egui::vec2(40.0, 0.0));
    settle(&mut h);
    let want = 0.5 + 40.0 / f64::from(map.rect.width());
    let p = points(&h);
    assert!((p[1].x - want).abs() < 1e-4, "{} is not {want}", p[1].x);
    assert!((p[1].y - 0.25).abs() < 1e-6);
    assert_eq!(h.state().editor.history.undo_len(), 1);
}

#[test]
fn forty_slow_frames_towards_a_line_catch_on_it_and_show_it() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.2, 0.25, 0.42, 0.6), true);
    let from = map.to_screen(Vec2::new(0.3, 0.4));
    let by = egui::vec2(0.08 * map.rect.width() - 5.0, 0.0);
    slowly(&mut h, from, by);
    assert!(
        !h.state().canvas.handles.snap_guides.is_empty(),
        "the line that holds it shows"
    );
    h.drop_at(from + by);
    settle(&mut h);
    let p = points(&h);
    assert!((p[1].x - 0.5).abs() < 1e-6, "{}", p[1].x);
    assert!((p[0].x - 0.28).abs() < 1e-6, "all of it moved");
    assert!(h.state().canvas.handles.snap_guides.is_empty());
}

#[test]
fn a_surface_that_lies_on_a_line_moves_off_it_a_little_and_catches_again_after_it_left() {
    let _settings = settings_guard();
    // The bottom lies on the middle of the picture.
    let (mut h, map) = fitting(quad(0.1, 0.25, 0.35, 0.5), true);
    let tall = f64::from(map.rect.height());
    let guides = |h: &Harness<'static, LumapApp>| h.state().canvas.handles.snap_guides.len();
    let from = map.to_screen(Vec2::new(0.2, 0.4));
    // 7 points down: less than the reach of a line, and enough to count as a drag.
    slowly(&mut h, from, egui::vec2(0.0, 7.0));
    let p = points(&h);
    assert!((p[2].y - 0.5 - 7.0 / tall).abs() < 1e-4, "{}", p[2].y);
    assert_eq!(guides(&h), 0, "no line holds it");
    // Two points off the line, without letting go.
    h.hover_at(from + egui::vec2(0.0, 2.0));
    h.run_steps(1);
    let p = points(&h);
    assert!((p[2].y - 0.5 - 2.0 / tall).abs() < 1e-4, "{}", p[2].y);
    assert_eq!(guides(&h), 0);
    // Away from the line and back: now it holds, and shows.
    for down in [12.0, 3.0] {
        h.hover_at(from + egui::vec2(0.0, down));
        h.run_steps(1);
    }
    assert!((points(&h)[2].y - 0.5).abs() < 1e-6);
    assert_eq!(guides(&h), 1);
    h.drop_at(from + egui::vec2(0.0, 12.0));
    settle(&mut h);
    let p = points(&h);
    assert!((p[2].y - 0.5 - 12.0 / tall).abs() < 1e-4, "{}", p[2].y);
    assert!((p[2].x - 0.35).abs() < 1e-9, "only down");
    assert_eq!(h.state().editor.history.undo_len(), 1);
}

#[test]
fn another_surface_dragged_up_to_the_line_one_lies_on_still_catches() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.1, 0.25, 0.35, 0.5), true);
    let other = h.state_mut().editor.add_surface("left").unwrap();
    h.state_mut()
        .editor
        .set_warp(&other, quad(0.6, 0.12, 0.85, 0.42));
    h.state_mut().editor.select_surface("wall-left", false);
    h.state_mut().editor.commit();
    settle(&mut h);
    let from = map.to_screen(Vec2::new(0.7, 0.3));
    let by = egui::vec2(0.0, 0.08 * map.rect.height() - 4.0);
    slowly(&mut h, from, by);
    assert_eq!(h.state().canvas.handles.snap_guides.len(), 1);
    h.drop_at(from + by);
    settle(&mut h);
    let p = surface_warp(&h, &other).points();
    assert!((p[2].y - 0.5).abs() < 1e-6, "{}", p[2].y);
    assert!((p[2].x - 0.85).abs() < 1e-9, "only down");
}

#[test]
fn a_corner_grabbed_beside_its_middle_waits_for_the_pointer() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.7, 0.7), false);
    let before = points(&h);
    let from = map.to_screen(before[2]) + egui::vec2(-5.6, -5.6);
    h.hover_at(from);
    settle(&mut h);
    h.drag_at(from);
    // Long enough that holding still counts as a drag.
    h.run_steps(70);
    assert_eq!(points(&h), before, "held still, nothing moves");
    let by = egui::vec2(30.0, 20.0);
    h.hover_at(from + by);
    settle(&mut h);
    h.drop_at(from + by);
    settle(&mut h);
    let after = points(&h);
    let want = map.to_norm(map.to_screen(before[2]) + by);
    assert!(after[2].distance(want) < 1e-4, "{:?}", after[2]);
    assert_eq!(after[..2], before[..2]);
    assert_eq!(after[3], before[3]);
    assert_eq!(h.state().editor.history.undo_len(), 1);
}

#[test]
fn a_dragged_side_takes_two_corners_straight_out() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.6, 0.7), false);
    let before = points(&h);
    let right = sides::along(&surface_warp(&h, "wall-left"), 1, 0.5);
    let from = map.to_screen(right);
    h.hover_at(from);
    settle(&mut h);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeHorizontal
    );
    drag(&mut h, from, from + egui::vec2(40.0, 15.0));
    let after = points(&h);
    let far = 40.0 / f64::from(map.rect.width());
    for k in [1, 2] {
        let want = before[k] + Vec2::new(far, 0.0);
        assert!(after[k].distance(want) < 1e-4, "{:?}", after[k]);
    }
    assert_eq!((after[0], after[3]), (before[0], before[3]));
    assert_eq!(h.state().editor.history.undo_len(), 1);
    assert!(h.state_mut().editor.undo());
    assert_eq!(points(&h), before);
}

#[test]
fn with_alt_a_side_goes_any_way() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.6, 0.7), true);
    let before = points(&h);
    let from = map.to_screen(Vec2::new(0.6, 0.475));
    let to = from + egui::vec2(40.0, 15.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::ALT,
    };
    h.event_modifiers(egui::Event::PointerMoved(from), Modifiers::ALT);
    settle(&mut h);
    h.event_modifiers(button(from, true), Modifiers::ALT);
    settle(&mut h);
    h.event_modifiers(egui::Event::PointerMoved(to), Modifiers::ALT);
    h.run_steps(1);
    h.event_modifiers(button(to, false), Modifiers::ALT);
    settle(&mut h);
    let by = map.to_norm(to) - map.to_norm(from);
    let after = points(&h);
    assert!(after[1].distance(before[1] + by) < 1e-4, "{:?}", after[1]);
    assert!(after[2].distance(before[2] + by) < 1e-4, "{:?}", after[2]);
    assert_eq!(after[0], before[0]);
}

#[test]
fn a_locked_surface_has_no_side_to_drag() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.6, 0.7), false);
    let before = points(&h);
    h.state_mut().editor.set_locked("wall-left", true);
    settle(&mut h);
    assert!(h.query_by_label("Right side of wall-left").is_none());
    let from = map.to_screen(Vec2::new(0.6, 0.475));
    drag(&mut h, from, from + egui::vec2(40.0, 0.0));
    assert_eq!(points(&h), before);
}

/// `wall-left` over most of the picture, and in front of it a locked surface as large as the
/// picture, with nothing to undo.
fn under_a_locked_one() -> (Harness<'static, LumapApp>, Mapping, String) {
    let (mut h, map) = fitting(quad(0.2, 0.2, 0.7, 0.7), false);
    let editor = &mut h.state_mut().editor;
    let top = editor.add_surface("left").unwrap();
    editor.set_locked(&top, true);
    editor.selection = Selection::None;
    editor.history.clear();
    settle(&mut h);
    (h, map, top)
}

fn chosen(h: &Harness<'static, LumapApp>) -> Vec<String> {
    h.state().editor.selected_surfaces()
}

#[test]
fn a_surface_under_a_locked_one_is_dragged_through_it() {
    let _settings = settings_guard();
    let (mut h, map, top) = under_a_locked_one();
    // Also while the locked one is the chosen one, as after it was picked in the list.
    for locked_chosen in [false, true] {
        if locked_chosen {
            h.state_mut().editor.select_surface(&top, false);
            settle(&mut h);
        }
        let (before, lid) = (points(&h), surface_warp(&h, &top));
        let steps = h.state().editor.history.undo_len();
        let from = map.to_screen(Vec2::new(0.45, 0.45));
        let by = egui::vec2(24.0, 16.0);
        drag(&mut h, from, from + by);
        let want = before[0] + (map.to_norm(from + by) - map.to_norm(from));
        let got = points(&h)[0];
        assert!(got.distance(want) < 1e-4, "{got:?} is not {want:?}");
        assert_eq!(surface_warp(&h, &top), lid);
        assert_eq!(chosen(&h), ["wall-left"]);
        assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    }
}

#[test]
fn a_click_goes_through_a_locked_surface_and_says_so_where_nothing_is_under_it() {
    let _settings = settings_guard();
    let (mut h, map, top) = under_a_locked_one();
    click_at(&mut h, map.to_screen(Vec2::new(0.45, 0.45)));
    assert_eq!(chosen(&h), ["wall-left"]);
    click_at(&mut h, map.to_screen(Vec2::new(0.9, 0.45)));
    assert!(chosen(&h).is_empty());
    assert_eq!(
        h.state().editor.status,
        format!("{top} is locked, so clicks go through it. Right-click it to unlock it.")
    );
}

#[test]
fn a_selection_box_leaves_locked_surfaces_out() {
    let _settings = settings_guard();
    let (mut h, map, _top) = under_a_locked_one();
    let from = map.to_screen(Vec2::new(0.1, 0.1));
    drag(&mut h, from, map.to_screen(Vec2::new(0.8, 0.8)));
    assert_eq!(chosen(&h), ["wall-left"]);
}

#[test]
fn the_arrow_keys_and_a_drag_leave_a_chosen_locked_surface_and_say_why() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.6, 0.7), false);
    h.state_mut().editor.set_locked("wall-left", true);
    let steps = h.state().editor.history.undo_len();
    let before = points(&h);
    let inside = map.to_screen(Vec2::new(0.4, 0.4));
    h.hover_at(inside);
    settle(&mut h);
    let said = "wall-left is locked. Press L to unlock it.";
    h.state_mut().editor.status.clear();
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    assert_eq!(h.state().editor.status, said);
    h.state_mut().editor.status.clear();
    drag(&mut h, inside, inside + egui::vec2(30.0, 0.0));
    assert_eq!(h.state().editor.status, said);
    assert_eq!(chosen(&h), ["wall-left"], "L still finds it");
    assert_eq!(points(&h), before);
    assert_eq!(h.state().editor.history.undo_len(), steps);
}

#[test]
fn dragging_another_surface_leaves_the_chosen_one_alone() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.1, 0.2, 0.35, 0.5), false);
    let other = h.state_mut().editor.add_surface("left").unwrap();
    h.state_mut()
        .editor
        .set_warp(&other, quad(0.6, 0.2, 0.85, 0.5));
    h.state_mut().editor.select_surface("wall-left", false);
    h.state_mut().editor.commit();
    h.state_mut().editor.history.clear();
    settle(&mut h);
    let before = points(&h);
    let from = map.to_screen(Vec2::new(0.7, 0.35));
    let by = egui::vec2(-30.0, 24.0);
    drag(&mut h, from, from + by);
    assert_eq!(points(&h), before);
    let moved = surface_warp(&h, &other).points()[0];
    let want = Vec2::new(0.6, 0.2) + (map.to_norm(from + by) - map.to_norm(from));
    assert!(moved.distance(want) < 1e-4, "{moved:?} is not {want:?}");
    assert_eq!(h.state().editor.history.undo_len(), 1);
}

#[test]
fn tab_goes_round_corners_then_sides_and_the_arrows_move_a_side() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.6, 0.7), false);
    for side in ["Top", "Right", "Bottom", "Left"] {
        let name = format!("{side} side of wall-left");
        assert!(h.query_by_label(&name).is_some(), "{name}");
    }
    h.hover_at(map.to_screen(Vec2::new(0.4, 0.4)));
    settle(&mut h);
    for corner in 0..4 {
        h.key_press(Key::Tab);
        settle(&mut h);
        assert_eq!(
            h.state().canvas.handles.active,
            Some(Handle::Warp(corner)),
            "corner {corner}"
        );
    }
    h.key_press(Key::Tab);
    settle(&mut h);
    assert_eq!(h.state().canvas.handles.active, Some(Handle::Side(0)));
    let before = points(&h);
    h.key_press(Key::ArrowDown);
    settle(&mut h);
    let after = points(&h);
    let by = after[0] - before[0];
    assert!(by.y > 0.0 && by.x == 0.0, "{by:?}");
    assert!((after[1] - before[1]).distance(by) < 1e-12);
    assert_eq!(after[2..], before[2..]);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    settle(&mut h);
    assert_eq!(h.state().canvas.handles.active, Some(Handle::Warp(3)));
}

#[test]
fn the_magnifier_is_beside_the_pointer_while_a_corner_is_held() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(quad(0.25, 0.25, 0.6, 0.7), false);
    let from = map.to_screen(Vec2::new(0.25, 0.25));
    // To each corner of the picture in turn, without letting go.
    h.hover_at(from);
    settle(&mut h);
    h.drag_at(from);
    settle(&mut h);
    let r = map.rect;
    for to in [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ] {
        h.hover_at(to);
        settle(&mut h);
        let lens::Lens { centre, radius } = h.state().canvas.magnified.unwrap();
        assert!(centre.distance(to) > radius + 5.0, "it covers {to:?}");
    }
    h.drop_at(r.left_bottom());
    settle(&mut h);
    assert!(h.state().canvas.magnified.is_none(), "gone when let go");

    click(&mut h, "Magnifier");
    assert!(!h.state().canvas.magnifier);
    let from = map.to_screen(Vec2::new(0.6, 0.7));
    h.hover_at(from);
    settle(&mut h);
    h.drag_at(from);
    settle(&mut h);
    h.hover_at(from + egui::vec2(-30.0, -30.0));
    settle(&mut h);
    assert!(h.state().canvas.handles.dragging);
    assert!(h.state().canvas.magnified.is_none(), "turned off");
    h.drop_at(from + egui::vec2(-30.0, -30.0));
    settle(&mut h);
    // The settings file is shared with the other tests.
    h.state_mut().canvas.magnifier = true;
    settle(&mut h);
}

/// `wall-left` as a flat 2 x 2 curve: 7 points across and 7 down, number 24 in the middle.
fn curve() -> WarpKind {
    let flat = quad(0.25, 0.25, 0.75, 0.75);
    WarpKind::Bezier(flat.to_bezier(2, 2).unwrap())
}

fn bend_handles(h: &Harness<'static, LumapApp>) -> usize {
    h.query_all_by_label_contains("Bend handle, point").count()
}

#[test]
fn only_the_chosen_point_of_a_curve_shows_its_bend_handles_and_tab_walks_them_all() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(curve(), false);
    assert_eq!(bend_handles(&h), 0, "no point is chosen");
    let at = map.to_screen(points(&h)[24]);
    click_at(&mut h, at);
    assert_eq!(h.state().canvas.handles.active, Some(Handle::Warp(24)));
    assert_eq!(bend_handles(&h), 8);
    let right = "Bend handle, point 26 of wall-left";
    assert!(h.query_by_label(right).is_some());

    let at = map.to_screen(points(&h)[0]);
    click_at(&mut h, at);
    assert_eq!(h.state().canvas.handles.active, Some(Handle::Warp(0)));
    assert_eq!(bend_handles(&h), 3, "a corner has three");
    assert!(h.query_by_label(right).is_none());

    // The Tab key still goes to every point, and what it stops at shows.
    for at in 1..49 {
        h.key_press(Key::Tab);
        settle(&mut h);
        assert_eq!(h.state().canvas.handles.active, Some(Handle::Warp(at)));
        if at == 2 {
            assert_eq!(bend_handles(&h), 5, "those of the point on the top edge");
        }
    }
    h.key_press(Key::Tab);
    settle(&mut h);
    assert_eq!(h.state().canvas.handles.active, Some(Handle::Side(0)));
    assert_eq!(bend_handles(&h), 0);
}

#[test]
fn a_bend_handle_is_dragged_only_while_it_shows() {
    let _settings = settings_guard();
    let (mut h, map) = fitting(curve(), false);
    let by = egui::vec2(30.0, 20.0);
    // Where one would be if its point were chosen: this is the surface itself.
    let before = points(&h);
    let from = map.to_screen(before[8]);
    drag(&mut h, from, from + by);
    let whole = points(&h);
    let far = whole[0] - before[0];
    assert!(far.x > 0.0 && far.y > 0.0, "{far:?}");
    for (was, is) in before.iter().zip(&whole) {
        assert!(is.distance(*was + far) < 1e-9, "all of it moved");
    }

    click_at(&mut h, map.to_screen(whole[24]));
    let from = map.to_screen(whole[25]);
    drag(&mut h, from, from + by);
    let after = points(&h);
    assert!(after[25].distance(whole[25]) > 1e-3);
    for (k, (was, is)) in whole.iter().zip(&after).enumerate() {
        assert!(k == 25 || was == is, "point {k} stays");
    }
}
