//! *This is a new room*, from the Menu: the room that was open keeps its ambient scene's file as
//! it was, and the new one starts with an empty show.

use super::*;
use crate::editor::panels::shell::room_ask::{put_in, FIELD, LEAVE, MENU, NONE_CHOSEN, USE};
use lumap_session::state::ambient::{Content, Put};
use lumap_session::state::rooms::{scene_file, NO_NAME};

/// lumap started in its first room with a look on the first wall.
fn bedroom(settings: &std::path::Path) -> Editor {
    let mut editor = Editor::new(demo_project(), None);
    editor.use_rooms(settings.join("rooms"));
    let surface = editor.project.surfaces[0].id.clone();
    let source = editor.project.sources[0].id.clone();
    editor
        .ambient_put(Put {
            id: "bedside".into(),
            surface,
            content: Content::Source(source),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();
    editor.dirty = false;
    editor
}

#[test]
fn this_is_a_new_room_starts_empty_and_leaves_the_first_rooms_file_alone() {
    let _lock = settings_guard();
    let tmp = tempfile::tempdir().unwrap();
    let rooms = tmp.path().join("rooms");
    let editor = bedroom(tmp.path());
    let first = scene_file(&rooms, &editor.room().unwrap().id);
    let mut h = harness(editor);
    let bytes = std::fs::read(&first).unwrap();

    click(&mut h, "Menu");
    h.get_by_label("Room: My room");
    click(&mut h, MENU);
    // No name is not a room, and Escape's button changes nothing.
    click(&mut h, USE);
    h.get_by_label(NO_NAME);
    click(&mut h, LEAVE);
    assert!(h.query_by_role_and_label(Role::TextInput, FIELD).is_none());
    assert_eq!(h.state().editor.room().unwrap().name, "My room");
    assert_eq!(h.state().editor.project.ambient.pieces.len(), 1);

    menu(&mut h, "Menu", MENU);
    let field = h.get_by_role_and_label(Role::TextInput, FIELD);
    field.focus();
    field.type_text("My room");
    settle(&mut h);
    click(&mut h, USE);
    h.get_by_label("There is already a room called My room.");
    click(&mut h, LEAVE);

    // Escape is the same answer.
    menu(&mut h, "Menu", MENU);
    h.get_by_role_and_label(Role::TextInput, FIELD);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.query_by_role_and_label(Role::TextInput, FIELD).is_none());
    assert_eq!(h.state().editor.room().unwrap().name, "My room");

    menu(&mut h, "Menu", MENU);
    let field = h.get_by_role_and_label(Role::TextInput, FIELD);
    field.focus();
    field.type_text("My room two");
    settle(&mut h);
    // Enter in the field is the same as the button.
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    settle(&mut h);

    let editor = &h.state().editor;
    assert_eq!(editor.room().unwrap().name, "My room two");
    assert!(editor.project.ambient.pieces.is_empty());
    assert!(editor.project.outputs.is_empty());
    assert_eq!(
        editor.status,
        "My room two starts empty. My room keeps its scene."
    );
    assert_eq!(std::fs::read(&first).unwrap(), bytes);
    click(&mut h, "Menu");
    h.get_by_label("Room: My room two");
}

#[test]
fn a_new_room_asks_about_an_unsaved_show_first() {
    let _lock = settings_guard();
    let tmp = tempfile::tempdir().unwrap();
    let mut h = harness(bedroom(tmp.path()));
    h.state_mut().editor.dirty = true;
    menu(&mut h, "Menu", MENU);
    let field = h.get_by_role_and_label(Role::TextInput, FIELD);
    field.focus();
    field.type_text("Den");
    settle(&mut h);
    click(&mut h, USE);
    assert_eq!(
        h.state().editor.pending,
        Some(Pending::NewRoom("Den".into()))
    );
    h.get_by_label("Create without saving");
    assert_eq!(h.state().editor.room().unwrap().name, "My room");
    assert_eq!(h.state().editor.project.ambient.pieces.len(), 1);
}

#[test]
fn a_room_that_cannot_be_made_starts_nothing_and_asks_again_with_the_reason() {
    let _lock = settings_guard();
    let tmp = tempfile::tempdir().unwrap();
    let mut h = harness(bedroom(tmp.path()));
    // A folder where the list of rooms should be: the new room cannot be written down.
    let list = tmp.path().join("rooms/rooms.toml");
    let names = std::fs::read(&list).unwrap();
    std::fs::remove_file(&list).unwrap();
    std::fs::create_dir(&list).unwrap();
    let open = h.state().editor.project.clone();
    menu(&mut h, "Menu", MENU);
    let field = h.get_by_role_and_label(Role::TextInput, FIELD);
    field.focus();
    field.type_text("Den");
    settle(&mut h);
    click(&mut h, USE);
    settle(&mut h);
    h.get_by_label_contains("The new room could not be kept");
    assert_eq!(h.state().editor.project, open, "the open show stays");
    assert_eq!(h.state().editor.room().unwrap().name, "My room");

    // The name is still there: with the way clear, the same button makes the room.
    std::fs::remove_dir(&list).unwrap();
    std::fs::write(&list, names).unwrap();
    click(&mut h, USE);
    settle(&mut h);
    assert_eq!(h.state().editor.room().unwrap().name, "Den");
    assert!(h.query_by_role_and_label(Role::TextInput, FIELD).is_none());
}

#[test]
fn a_friends_show_is_put_in_a_room_from_the_menu() {
    let _lock = settings_guard();
    let tmp = tempfile::tempdir().unwrap();
    let mut editor = Editor::new(demo_project(), None);
    editor.project.room = Some("their-room-7f3k2a".into());
    editor.use_rooms(tmp.path().join("rooms"));
    let mut h = harness(editor);
    click(&mut h, "Menu");
    h.get_by_label(NONE_CHOSEN);
    click(&mut h, &put_in("My room"));
    settle(&mut h);
    let editor = &h.state().editor;
    assert!(!editor.rooms.waits);
    assert_eq!(editor.project.room, editor.room().map(|r| r.id.clone()));
    click(&mut h, "Menu");
    h.get_by_label("Room: My room");
}
