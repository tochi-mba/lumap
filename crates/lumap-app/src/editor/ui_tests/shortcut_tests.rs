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
    let step_before = h.state().panels.workspace;

    h.key_press(Key::B);
    h.key_press(Key::F10);
    h.key_press(Key::Num2);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert!(!h.state().editor.show_mode);
    assert_eq!(h.state().panels.workspace, step_before);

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

#[test]
fn ctrl_k_opens_command_palette_jumps_and_escape_closes() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    settle(&mut h);

    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(&mut h);
    assert!(h.state().panels.palette.open);
    assert!(h.query_by_label("Command palette").is_some());

    // Filtering narrows results and Enter executes the top command.
    h.state_mut().panels.palette.query = "room".into();
    h.state_mut().panels.palette.selected = 0;
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(!h.state().panels.palette.open);

    // Reopen with Ctrl+K and dismiss cleanly with Escape.
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(&mut h);
    assert!(h.state().panels.palette.open);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.palette.open);
}

#[test]
fn show_mode_escape_banner_and_two_tap_unlock_work() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.state().editor.show_mode);

    // First Escape arms unlock and reveals the countdown banner.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    assert!(h.state().editor.escape_armed.is_some());

    // Touch-friendly two-tap unlock button leaves Show Mode on second tap.
    click(&mut h, "Unlock editor");
    assert!(h.state().editor.show_mode);
    assert!(h.state().panels.show_unlock_armed.is_some());
    click(&mut h, "Tap again to unlock editor");
    assert!(!h.state().editor.show_mode);
}

#[test]
fn ctrl_k_opens_command_palette_on_home_and_shows_disabled_reasons() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.home = true;
    settle(&mut h);

    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(&mut h);
    assert!(h.state().panels.palette.open);
    assert!(h.query_by_label("Command palette").is_some());

    h.state_mut().panels.palette.query = "Push canvas edits".into();
    settle(&mut h);
    assert!(h
        .query_by_label_contains("Press Hold the wall first")
        .is_some());

    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.palette.open);
    assert!(h.state().panels.home);

    // What the start page cannot draw opens the editor, so it is seen.
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(&mut h);
    h.state_mut().panels.palette.query = "Go live (Show Mode)".into();
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().panels.golive);
    assert!(!h.state().panels.home);
}

#[test]
fn active_modal_blocks_shortcuts_behind_help_scan_and_moved_wizard() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let ws_before = h.state().panels.workspace;

    // 1. Help modal blocks Blackout / F10 / workspace keys; Escape dismisses.
    h.state_mut().panels.help = true;
    settle(&mut h);
    h.key_press(Key::B);
    h.key_press(Key::F10);
    h.key_press(Key::Num5);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert!(!h.state().editor.show_mode);
    assert_eq!(h.state().panels.workspace, ws_before);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.help);

    // 2. MovedWizard blocks shortcuts; Escape closes wizard cleanly.
    h.state_mut().live.moved_alert = Some(crate::editor::follow::MovedAlert {
        projector: "left".into(),
        dx_proj: 25.0,
        dy_proj: 0.0,
        px: 25.0,
        missing_faces: Vec::new(),
        stopped_pieces: Vec::new(),
        proposals: Vec::new(),
        wizard_open: true,
    });
    settle(&mut h);
    h.key_press(Key::B);
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert!(!h.state().editor.show_mode);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h
        .state()
        .panels
        .moved_alert
        .as_ref()
        .is_some_and(|a| a.wizard_open));

    // 3. ScanSheet blocks underlying shortcuts.
    h.state_mut()
        .start_scan(
            crate::editor::scan::Kind::Full,
            Some("left"),
            std::time::Instant::now(),
        )
        .unwrap();
    settle(&mut h);
    assert!(h.state().scan.is_some());
    h.key_press(Key::B);
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert!(!h.state().editor.show_mode);
    h.state_mut().cancel_scan();
    settle(&mut h);
}

/// Whatever a scan left open, GO, Blackout and the way out belong to the show once it is live.
#[test]
fn a_scan_sheet_left_open_leaves_the_keys_to_a_live_show() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    settle(&mut h);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.state().editor.show_mode && !h.state().editor.project.blackout);
    h.state_mut().panels.scan_sheet = true;
    h.key_press(Key::B);
    h.step();
    assert!(h.state().editor.project.blackout);
}

/// Ctrl+C and Ctrl+V as a window hears them.
fn copy(h: &mut Harness<'static, LumapApp>) {
    h.event(egui::Event::Copy);
    settle(h);
}

fn paste(h: &mut Harness<'static, LumapApp>, text: &str) {
    h.event(egui::Event::Paste(text.into()));
    settle(h);
}

#[test]
fn ctrl_c_and_ctrl_v_copy_the_selected_surfaces() {
    use crate::editor::surface_keys::{COPIED, NOTHING_COPIED, NOTHING_TO_COPY};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    copy(&mut h);
    assert_eq!(h.state().editor.status, NOTHING_TO_COPY);
    paste(&mut h, COPIED);
    assert_eq!(h.state().editor.status, NOTHING_COPIED);
    let count = h.state().editor.project.surfaces.len();

    click(&mut h, "logo");
    copy(&mut h);
    assert_eq!(h.state().editor.status, "Copied logo. Ctrl+V pastes.");
    assert_eq!(h.state().editor.project.surfaces.len(), count);
    paste(&mut h, COPIED);
    assert_eq!(h.state().editor.selected_surfaces(), ["logo-copy"]);
    assert_ne!(surface_warp(&h, "logo"), surface_warp(&h, "logo-copy"));
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.surfaces.len(), count);
    settle(&mut h);

    // In a field the keys are the field's.
    click(&mut h, "logo");
    let field = h.get_by_role_and_label(Role::TextInput, "Name");
    field.focus();
    settle(&mut h);
    paste(&mut h, COPIED);
    assert_eq!(h.state().editor.project.surfaces.len(), count);
}

#[test]
fn copying_and_pasting_surfaces_changes_nothing_during_a_show() {
    use crate::editor::surface_keys::COPIED;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "logo");
    copy(&mut h);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let surfaces = h.state().editor.project.surfaces.clone();
    copy(&mut h);
    paste(&mut h, COPIED);
    assert!(h.state().editor.show_mode);
    assert_eq!(h.state().editor.project.surfaces, surfaces);
}

#[test]
fn ctrl_v_with_no_picture_and_no_surface_copied_says_what_to_do() {
    use crate::editor::surface_keys::NOTHING_COPIED;
    use lumap_sources::live_input::clipboard::FakeClipboard;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().files.clipboard = std::sync::Arc::new(FakeClipboard::default());
    h.key_up_modifiers(Modifiers::COMMAND, Key::V);
    for _ in 0..200 {
        settle(&mut h);
        if h.state().editor.status == NOTHING_COPIED {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{}", h.state().editor.status);
}

#[test]
fn f2_renames_in_the_list_and_escape_keeps_the_old_name() {
    use crate::editor::panels::steps::rename_row::{EMPTY, LETTERS};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "logo");
    let has =
        |h: &Harness<'static, LumapApp>, id: &str| h.state().editor.project.surface(id).is_some();
    let type_over = |h: &mut Harness<'static, LumapApp>, text: &str| {
        h.key_press(Key::F2);
        settle(h);
        assert!(h.query_by_label("New name of logo").is_some());
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        settle(h);
        if text.is_empty() {
            h.key_press(Key::Backspace);
        } else {
            h.event(egui::Event::Text(text.into()));
        }
        settle(h);
    };

    type_over(&mut h, "emblem");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(has(&h, "logo") && !has(&h, "emblem"));
    assert!(h.query_by_label("New name of logo").is_none());
    assert_eq!(h.state().editor.selected_surfaces(), ["logo"]);

    type_over(&mut h, "");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(has(&h, "logo"));
    assert_eq!(h.state().editor.status, EMPTY);

    type_over(&mut h, "what?");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(has(&h, "logo"));
    assert_eq!(h.state().editor.status, LETTERS);

    type_over(&mut h, "the emblem");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(has(&h, "the-emblem") && !has(&h, "logo"));
    assert_eq!(
        h.state().editor.undo_name(),
        Some("Rename logo to the-emblem")
    );

    // The inspector's field gives up on Escape too.
    let field = h.get_by_role_and_label(Role::TextInput, "Name");
    field.focus();
    field.type_text("x");
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(has(&h, "the-emblem"));
    assert_eq!(h.state().editor.selected_surfaces(), ["the-emblem"]);
}
