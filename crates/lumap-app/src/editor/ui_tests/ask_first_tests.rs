//! Nothing replaces an unsaved show, deletes a room or ends a live show without a question.

use super::*;
use crate::editor::playlist::PlaylistAction;
use lumap_core::params::ParamValue;
use std::time::Instant;

/// Saves the demo's room as `name` and returns its file.
fn saved_room(name: &str) -> PathBuf {
    config_dir();
    let dir = crate::mappings::mappings_dir().unwrap();
    crate::mappings::save_in(&dir, &demo_project(), None, name, "", false)
        .unwrap()
        .path
}

/// The start page over a show with an edit nobody saved.
fn home_with_an_edit() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.refresh_mappings();
    h.state_mut()
        .editor
        .set_param("/show/master", ParamValue::Number(0.4));
    h.state_mut().panels.home = true;
    settle(&mut h);
    h
}

fn close_the_window(h: &mut Harness<'static, LumapApp>) {
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
}

#[test]
fn the_start_page_asks_before_it_replaces_an_unsaved_show() {
    let _settings = settings_guard();
    let room = saved_room("Ask first");
    let mut h = home_with_an_edit();
    for action in [
        Pending::StartFromSpot(room),
        Pending::Demo(1),
        Pending::Demo(2),
    ] {
        match &action {
            Pending::StartFromSpot(_) => click(&mut h, "Ask first (2p · 3s)"),
            // The box says which demo the button starts: ticked for the first, not for the second.
            _ => {
                click(&mut h, "One projector only");
                click(&mut h, "Start from the demo");
            }
        }
        assert_eq!(h.state().editor.pending.as_ref(), Some(&action));
        assert!(h.query_by_label("Unsaved changes").is_some());
        click(&mut h, "Cancel");
        assert_eq!(h.state().editor.project.master, 0.4, "{action:?}");
        assert!(h.state().panels.home);
    }
    click(&mut h, "Start from the demo");
    click(&mut h, "Open without saving");
    assert_eq!(h.state().editor.project.master, 1.0);
    assert!(!h.state().panels.home);
}

#[test]
fn a_playlist_asks_before_it_replaces_an_unsaved_show() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("friday.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut h = home_with_an_edit();
    let app = h.state_mut();
    let entry = lumap_core::playlist::PlaylistEntry::new(path.display().to_string());
    app.panels.playlist.playlist.add_entry(entry);
    app.run_playlist_action(PlaylistAction::PlayFrom(0), Instant::now());
    assert_eq!(app.editor.pending, Some(Pending::Playlist(0)));
    assert_eq!(app.editor.path, None);
    settle(&mut h);
    click(&mut h, "Play without saving");
    assert_eq!(h.state().editor.path, Some(path));
}

#[test]
fn a_room_that_cannot_be_read_leaves_the_show_and_its_phone_remote() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.lumap-map.toml");
    std::fs::write(&broken, "not a room").unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    let osc = lumap_control::OscServer::bind("127.0.0.1:0").unwrap();
    h.state_mut().editor.osc = Some(osc);
    assert!(!h.state_mut().perform(Pending::StartFromSpot(broken)));
    assert!(h.state().editor.osc.is_some());
    assert!(h.state().panels.error.is_some());
    assert_eq!(h.state().editor.project.name, demo_project().name);
}

#[test]
fn deleting_a_room_asks_by_name_and_can_be_taken_back() {
    let _settings = settings_guard();
    let room = saved_room("Bedroom");
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.refresh_mappings();
    h.state_mut().panels.home = true;
    settle(&mut h);
    click(&mut h, "Delete the room Bedroom");
    assert!(h.query_by_label("Delete the room \"Bedroom\"?").is_some());
    click(&mut h, "Keep it");
    assert!(room.is_file());
    click(&mut h, "Delete the room Bedroom");
    click(&mut h, "Delete the room");
    assert!(!room.is_file());
    assert!(h.query_by_label("Delete the room Bedroom").is_none());
    click(&mut h, "Bring it back");
    assert!(room.is_file());
    assert!(h.query_by_label("Delete the room Bedroom").is_some());
}

#[test]
fn closing_a_live_show_takes_two_presses() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    close_the_window(&mut h);
    assert!(h.state().editor.show_mode);
    assert_eq!(
        h.state().editor.status,
        "The show is running. Close again to stop it."
    );
    let asked = h.state().live.close_of_show;
    assert!(matches!(asked, crate::editor::live::CloseOfShow::Asked(_)));
    close_the_window(&mut h);
    let agreed = h.state().live.close_of_show;
    assert_eq!(agreed, crate::editor::live::CloseOfShow::Agreed);
}
