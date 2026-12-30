//! Tests for the room-confirmation card, recent-show grouping, and missing-camera wording.

use super::*;
use egui_kittest::kittest::Queryable as _;
use egui_kittest::Harness;
use lumap_core::project::demo_project;

fn card(editor: Editor) -> Harness<'static, Editor> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(520.0, 260.0))
        .build_ui_state(
            |ui, ed: &mut Editor| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                show(ui, ed);
            },
            editor,
        );
    h.run_steps(2);
    h
}

fn editor_in(room: &str) -> Editor {
    let mut p = demo_project();
    write_room_id(&mut p, room);
    let e = Editor::new(p, None);
    clear_session(e.session_id);
    e
}

#[test]
fn asks_once_for_changed_displays_and_never_during_a_live_show() {
    let e = editor_in("bedroom");
    let sid = e.session_id;
    let d1 = vec!["HDMI-1".to_string()];
    assert!(!maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DisplaysChanged,
        &d1,
        true
    ));
    assert!(!is_asked(sid));
    assert!(maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DisplaysChanged,
        &d1,
        false
    ));
    assert!(is_asked(sid));
    // Same display set does not re-raise on the next frame.
    assert!(!maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DisplaysChanged,
        &d1,
        false
    ));
    clear_session(sid);
}

#[test]
fn yes_answer_confirms_room_and_dismisses_card() {
    let e = editor_in("bedroom");
    let sid = e.session_id;
    maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DisplaysChanged,
        &["D1".into()],
        false,
    );
    let mut h = card(e);
    assert!(h.query_by_label("Is this still Bedroom?").is_some());
    assert!(h
        .query_by_label("The screens plugged in are not the ones lumap knows for Bedroom.")
        .is_some());
    h.get_by_label("Yes, this is Bedroom").click();
    h.run_steps(2);
    assert!(h.query_by_label("Is this still Bedroom?").is_none());
    assert!(!is_asked(sid));
    clear_session(sid);
}

#[test]
fn new_room_validates_empty_and_duplicate_names_then_switches_cleanly() {
    let e = editor_in("bedroom");
    let sid = e.session_id;
    maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DifferentWall,
        &["D1".into()],
        false,
    );
    let mut h = card(e);
    assert!(h
        .query_by_label("The camera sees a different wall.")
        .is_some());
    h.get_by_label("A new room").click();
    h.run_steps(2);
    assert!(h.query_by_label("What do you call this room?").is_some());

    // Empty name is refused.
    h.get_by_label("Use this name").click();
    h.run_steps(2);
    assert!(h
        .query_by_label("Give the room a name, for example Living room")
        .is_some());

    // Existing room name is refused.
    h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "What do you call this room?",
    )
    .focus();
    h.run_steps(1);
    h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "What do you call this room?",
    )
    .type_text("Bedroom");
    h.run_steps(1);
    h.get_by_label("Use this name").click();
    h.run_steps(2);
    assert!(h
        .query_by_label("There is already a room called that. Use it?")
        .is_some());

    // Valid new room switches, leaves undo step, and offers Scan this projector.
    h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "What do you call this room?",
    )
    .focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.key_press(egui::Key::Backspace);
    h.run_steps(1);
    h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "What do you call this room?",
    )
    .type_text("Studio");
    h.run_steps(1);
    h.get_by_label("Use this name").click();
    h.run_steps(2);
    assert_eq!(read_room_id(&h.state().project).as_deref(), Some("studio"));
    assert!(h.query_by_label("Scan this projector").is_some());
    assert!(h.state_mut().undo());
    assert_eq!(read_room_id(&h.state().project).as_deref(), Some("bedroom"));
    clear_session(sid);
}

#[test]
fn escape_defers_with_room_not_confirmed_and_answer_now() {
    let e = editor_in("bedroom");
    let sid = e.session_id;
    maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DisplaysChanged,
        &["D1".into()],
        false,
    );
    let mut h = card(e);
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    assert!(h.query_by_label("Room not confirmed").is_some());
    assert!(h.query_by_label("Answer now").is_some());
    h.get_by_label("Answer now").click();
    h.run_steps(2);
    assert!(h.query_by_label("Is this still Bedroom?").is_some());
    clear_session(sid);
}

#[test]
fn pick_known_room_switches_without_guessing_and_camera_copy_matches() {
    let e = editor_in("bedroom");
    let sid = e.session_id;
    maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DisplaysChanged,
        &["D1".into()],
        false,
    );
    let mut h = card(e);
    h.get_by_label("Another room I have used").click();
    h.run_steps(2);
    assert!(h.query_by_label("Use room Bedroom").is_some());
    h.get_by_label("Use room Bedroom").click();
    h.run_steps(2);
    assert!(!is_asked(sid));
    assert_eq!(
        missing_camera_message("Desk Cam"),
        "The camera this show used (Desk Cam) is not here. Choose the one in this room."
    );
    clear_session(sid);
}

#[test]
fn live_show_hides_room_card() {
    let mut e = editor_in("bedroom");
    let sid = e.session_id;
    maybe_ask(
        sid,
        "bedroom",
        RoomWhy::DisplaysChanged,
        &["D1".into()],
        false,
    );
    e.show_mode = true;
    let h = card(e);
    assert!(h.query_by_label("Is this still Bedroom?").is_none());
    clear_session(sid);
}

#[test]
fn groups_recent_shows_by_room_with_current_first_and_no_room_last() {
    let tmp = tempfile::tempdir().unwrap();
    let save = |name: &str, room: Option<&str>| {
        let mut p = demo_project();
        if let Some(r) = room {
            write_room_id(&mut p, r);
        }
        let path = tmp.path().join(name);
        p.save(&path).unwrap();
        path
    };
    let plain = save("plain.lumap.toml", None);
    let attic = save("attic.lumap.toml", Some("attic"));
    let bed = save("bed.lumap.toml", Some("bedroom"));
    let groups = group_recent_by_room(
        &[plain.clone(), attic.clone(), bed.clone()],
        Some("bedroom"),
    );
    let titles: Vec<&str> = groups.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(titles, vec!["Bedroom", "Attic", "No room yet"]);
    assert_eq!(groups[0].1, vec![bed]);
    assert_eq!(groups[1].1, vec![attic]);
    assert_eq!(groups[2].1, vec![plain]);
}

#[test]
fn unsaved_warning_card_shows_message_open_button_and_marks_warned() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("draft-1");
    std::fs::create_dir_all(&folder).unwrap();
    let warn = lumap_session::scan::home::UnsavedWarning {
        folder: folder.clone(),
        name: "draft-1".into(),
        created_label: "12 December".into(),
        removes_label: "11 January".into(),
        message: "The scan of an unsaved show from 12 December will be removed on 11 January. Save the show to keep it.".into(),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 200.0))
        .build_ui_state(
            |ui, actions: &mut super::super::panels::Actions| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                unsaved_warnings_card(ui, std::slice::from_ref(&warn), actions);
            },
            super::super::panels::Actions::default(),
        );
    h.run_steps(3);
    assert!(h.query_by_label(&warn.message).is_some());
    assert!(dir.path().join(".draft-1.removal-warned").is_file());
    h.get_by_label("Open it").click();
    h.run_steps(1);
    assert!(h.state().open);
}
