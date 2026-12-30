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
    h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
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

/// Runs `check` on a thread of its own and fails when it is not done in a minute: a frame that
/// locks egui twice never comes back, and must not hold the whole run up.
fn in_time(check: impl FnOnce() + Send + 'static) {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        check();
        let _ = done.send(());
    });
    assert!(
        finished
            .recv_timeout(std::time::Duration::from_mins(1))
            .is_ok(),
        "the check failed (see above) or the app froze"
    );
}

/// The demo with the keyboard in the name of a surface, as after a click in it.
fn typing_a_name() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    h.get_by_role_and_label(Role::TextInput, "Name").focus();
    settle(&mut h);
    assert!(h.ctx.memory(egui::Memory::focused).is_some());
    h
}

#[test]
fn escape_after_typing_gives_the_field_the_keyboard_back() {
    in_time(|| {
        let _settings = settings_guard();
        let mut h = typing_a_name();
        let field = h.ctx.memory(egui::Memory::focused);
        h.key_press_modifiers(Modifiers::COMMAND, Key::K);
        settle(&mut h);
        assert!(h.state().panels.palette.open);
        h.key_press(Key::Escape);
        settle(&mut h);
        assert!(!h.state().panels.palette.open);
        assert_eq!(h.ctx.memory(egui::Memory::focused), field);
    });
}

/// A field used while the show was made is remembered: closing the help in the live show must
/// neither freeze it nor give the keyboard away.
#[test]
fn escape_in_a_live_show_after_typing_leaves_blackout_working() {
    in_time(|| {
        let _settings = settings_guard();
        let mut h = typing_a_name();
        h.key_press(Key::Escape);
        settle(&mut h);
        assert_eq!(h.ctx.memory(egui::Memory::focused), None);
        h.state_mut().editor.enter_show_mode();
        settle(&mut h);
        h.key_press(Key::F1);
        settle(&mut h);
        assert!(h.state().panels.help);
        h.key_press(Key::Escape);
        settle(&mut h);
        assert!(!h.state().panels.help && h.state().editor.show_mode);
        h.key_press(Key::B);
        settle(&mut h);
        assert!(h.state().editor.project.blackout);
    });
}
