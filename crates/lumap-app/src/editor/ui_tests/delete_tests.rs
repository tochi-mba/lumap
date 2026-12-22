//! Delete takes what the window shows as selected and nothing else, whichever way it is asked.

use super::context_menu_tests::item;
use super::map_tests::click_canvas_with_modifiers;
use super::*;
use crate::editor::delete_key::NOT_HERE;
use lumap_core::project::{SourceKind, TestPattern};

fn on_design() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h
}

fn has(h: &Harness<'static, LumapApp>, id: &str) -> bool {
    h.state().editor.project.surface(id).is_some()
}

fn select(h: &mut Harness<'static, LumapApp>, id: &str, mask: Option<usize>, extra: &[&str]) {
    let e = &mut h.state_mut().editor;
    e.selection = Selection::Surface {
        id: id.into(),
        mask,
    };
    e.extra_selected = extra.iter().map(ToString::to_string).collect();
    settle(h);
}

fn logo_masks(h: &Harness<'static, LumapApp>) -> usize {
    h.state()
        .editor
        .project
        .surface("logo")
        .unwrap()
        .masks
        .len()
}

#[test]
fn after_escape_the_delete_key_takes_no_surface_that_was_shift_clicked() {
    let _settings = settings_guard();
    let mut h = on_design();
    select(&mut h, "wall-right", None, &[]);
    let rect = h.state().canvas.last_rect.unwrap();
    let logo = Mapping { rect }.to_screen(surface_warp(&h, "logo").centre());
    click_canvas_with_modifiers(&mut h, logo, Modifiers::SHIFT);
    assert_eq!(h.state().editor.selected_surfaces().len(), 2);
    h.key_press(Key::Escape);
    settle(&mut h);
    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(has(&h, "wall-right") && has(&h, "logo"));
}

#[test]
fn both_keys_take_every_surface_shown_as_selected_and_undo_brings_them_back() {
    let _settings = settings_guard();
    let mut h = on_design();
    for key in [Key::Delete, Key::Backspace] {
        select(&mut h, "logo", None, &["wall-right"]);
        h.key_press(key);
        settle(&mut h);
        assert!(!has(&h, "logo") && !has(&h, "wall-right"));
        assert_eq!(
            h.state().editor.status,
            "Deleted logo and 1 more. Ctrl+Z brings them back."
        );
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        settle(&mut h);
        assert!(has(&h, "logo") && has(&h, "wall-right"));
    }
}

#[test]
fn a_selected_surface_of_the_other_projector_is_not_on_screen_and_stays() {
    let _settings = settings_guard();
    let mut h = on_design();
    select(&mut h, "logo", None, &["wall-left"]);
    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(!has(&h, "logo"));
    assert!(has(&h, "wall-left"));
    assert!(
        h.state().editor.status.contains("Kept 1 selected surface"),
        "{}",
        h.state().editor.status
    );
    // The button beside the count goes by the same rule.
    h.state_mut().editor.undo();
    select(&mut h, "logo", None, &["wall-left", "wall-right"]);
    click(&mut h, "Delete selected");
    assert!(!has(&h, "logo") && !has(&h, "wall-right"));
    assert!(has(&h, "wall-left"));
}

#[test]
fn what_was_selected_in_design_is_not_deleted_from_another_workspace() {
    let _settings = settings_guard();
    let mut h = on_design();
    select(&mut h, "logo", None, &[]);
    for tab in ["Ambient", "Interactive", "Perform"] {
        workspace(&mut h, tab);
        h.key_press(Key::Delete);
        settle(&mut h);
        assert!(has(&h, "logo"), "{tab}");
        assert_eq!(h.state().editor.status, NOT_HERE, "{tab}");
        h.state_mut().editor.status.clear();
    }
}

#[test]
fn a_key_held_down_takes_the_cut_out_and_not_its_surface() {
    let _settings = settings_guard();
    let mut h = on_design();
    select(&mut h, "logo", Some(0), &["wall-right"]);
    // No release between: the second and third are the keyboard's repeats.
    for _ in 0..3 {
        h.event(egui::Event::Key {
            key: Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        settle(&mut h);
    }
    assert!(has(&h, "logo") && has(&h, "wall-right"));
    assert_eq!(logo_masks(&h), 0);
}

#[test]
fn a_cut_out_of_three_points_keeps_the_point_and_itself() {
    let _settings = settings_guard();
    let mut h = on_design();
    let mut masks = h
        .state()
        .editor
        .project
        .surface("logo")
        .unwrap()
        .masks
        .clone();
    masks[0].points.truncate(3);
    h.state_mut().editor.set_masks("logo", masks.clone());
    h.state_mut().editor.commit();
    select(&mut h, "logo", Some(0), &[]);
    let rect = h.state().canvas.last_rect.unwrap();
    let at = surface_warp(&h, "logo").uv_to_output(masks[0].points[0]);
    click_canvas_with_modifiers(&mut h, Mapping { rect }.to_screen(at), Modifiers::NONE);
    for _ in 0..2 {
        h.key_press(Key::Delete);
        settle(&mut h);
        assert_eq!(logo_masks(&h), 1);
        assert!(h
            .state()
            .editor
            .status
            .starts_with("A cut-out needs three points."));
    }
    // Let go and selected again, the cut-out itself goes.
    h.key_press(Key::Escape);
    settle(&mut h);
    select(&mut h, "logo", Some(0), &[]);
    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(logo_masks(&h), 0);
    assert!(has(&h, "logo"));
}

#[test]
fn the_delete_key_asks_before_a_projector_and_undo_opens_its_window_again() {
    let _settings = settings_guard();
    let mut h = on_design();
    h.state_mut().editor.selection = Selection::Output("left".into());
    settle(&mut h);
    let there = |h: &Harness<'static, LumapApp>| h.state().editor.project.output("left").is_some();
    h.key_press(Key::Delete);
    settle(&mut h);
    assert!(h.query_by_label("Delete left?").is_some());
    // Neither the key again nor Escape deletes; Enter is "Keep it".
    h.key_press(Key::Delete);
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(there(&h) && h.query_by_label("Delete left?").is_none());
    h.key_press(Key::Delete);
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(there(&h) && h.query_by_label("Delete left?").is_none());

    h.key_press(Key::Delete);
    settle(&mut h);
    let dark = "Its window is open now. It closes, and its wall goes dark.";
    assert!(h.query_by_label(dark).is_none());
    h.state_mut().editor.open_outputs.push("left".into());
    settle(&mut h);
    assert!(h.query_by_label(dark).is_some());
    click(&mut h, "Delete projector");
    assert!(!there(&h) && !has(&h, "wall-left"));
    assert!(h.state().editor.open_outputs.is_empty());
    assert!(h.state_mut().editor.undo());
    assert!(there(&h) && has(&h, "wall-left"));
    assert_eq!(h.state().editor.open_outputs, ["left"]);
}

#[test]
fn each_delete_button_takes_what_it_names_and_leaves_the_rest_of_a_selection() {
    let _settings = settings_guard();
    // The inspector's own button.
    let mut h = on_design();
    select(&mut h, "logo", None, &["wall-right"]);
    click(&mut h, "Delete logo");
    assert!(!has(&h, "logo") && has(&h, "wall-right"));

    // The list's right-click menu, on a surface that is not the selected one.
    let mut h = on_design();
    select(&mut h, "wall-right", None, &[]);
    h.get_by_label("logo").click_secondary();
    settle(&mut h);
    item(&mut h, "Delete this surface");
    assert!(!has(&h, "logo") && has(&h, "wall-right"));

    // The cut-out's button.
    let mut h = on_design();
    select(&mut h, "logo", Some(0), &["wall-right"]);
    click(&mut h, "Delete cut-out");
    assert!(has(&h, "logo") && has(&h, "wall-right"));
    assert_eq!(logo_masks(&h), 0);

    // Content nothing shows.
    let mut h = on_design();
    let spare = h.state_mut().editor.add_source(SourceKind::TestPattern {
        pattern: TestPattern::Checker,
    });
    h.state_mut().editor.selection = Selection::Source(spare.clone());
    h.state_mut().editor.extra_selected = vec!["wall-right".into()];
    settle(&mut h);
    click(&mut h, "Remove from the show");
    assert!(h.state().editor.project.source(&spare).is_none());
    assert!(has(&h, "wall-right"));
}
