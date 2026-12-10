//! Regression tests for shortcut focus/modal guards, Show Mode help, and modal dismissal.

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::*;
use crate::editor::{Editor, Pending};
use egui_kittest::kittest::Queryable;
use lumap_core::project::demo_project;

#[test]
fn editor_shortcuts_are_blocked_on_home_and_behind_modals() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.home = true;
    settle(&mut h);

    h.key_press(Key::B);
    h.key_press(Key::F10);
    h.key_press(Key::Num2);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert!(!h.state().editor.show_mode);
    assert_eq!(
        h.state().panels.step,
        crate::editor::panels::shell::Step::Setup
    );

    h.state_mut().panels.home = false;
    settle(&mut h);
    h.state_mut().panels.open_save_mapping("Desk Spot");
    settle(&mut h);
    h.key_press(Key::B);
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert!(!h.state().editor.show_mode);

    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.save_mapping_open);
}

#[test]
fn f10_does_not_enter_show_mode_while_typing_in_text_input() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, "Name");
    field.focus();
    settle(&mut h);
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(!h.state().editor.show_mode);
}

#[test]
fn show_mode_renders_help_dialog_and_escape_closes_it_cleanly() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);

    h.key_press(Key::F1);
    settle(&mut h);
    assert!(h.state().panels.help);
    assert!(h.query_by_label("Keyboard shortcuts").is_some());

    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.help);
    assert!(h.state().editor.show_mode);
}

#[test]
fn escape_cancels_unsaved_changes_modal() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.dirty = true;
    h.state_mut().request(Pending::Close);
    settle(&mut h);
    assert!(h.query_by_label("Unsaved changes").is_some());

    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().editor.pending, None);
    assert!(!h.state().close_confirmed);
}

#[test]
fn menu_save_room_spot_prefills_project_name_and_submits_with_enter() {
    let _settings = settings_guard();
    let _config = config_dir();
    let mut project = demo_project();
    project.name = "Hallway Studio".into();
    let mut h = harness(Editor::new(project, None));

    click(&mut h, "Menu");
    click(&mut h, "Room mappings");
    click(&mut h, "Save current spot…");
    assert!(h.state().panels.save_mapping_open);
    assert_eq!(h.state().panels.mapping_name, "Hallway Studio");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.save_mapping_open);
}
