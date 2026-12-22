//! Nothing replaces an unsaved show, deletes a room or ends a live show without a question.

use super::*;
use crate::editor::playlist::PlaylistAction;
use crate::settings::Settings;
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
        if matches!(action, Pending::StartFromSpot(_)) {
            click(&mut h, "Ask first: 2 projectors, 3 surfaces");
        } else {
            // The box says which demo the button starts: ticked for the first, not for the second.
            click(&mut h, "One projector only");
            click(&mut h, "Start from the demo");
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

#[test]
fn closing_a_live_show_modal_keep_and_stop_and_dont_ask() {
    let _settings = settings_guard();
    let path = crate::settings::settings_path().unwrap();
    Settings::default().save_to(&path).unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);

    close_the_window(&mut h);
    settle(&mut h);
    assert!(h.state().panels.live_close_open);
    assert!(h.query_by_label("A show is running").is_some());
    assert!(h.query_by_label("Stop show & close").is_some());
    assert!(h.query_by_label("Keep running").is_some());
    assert!(h
        .query_by_label("Don't ask again while a show is running")
        .is_some());

    click(&mut h, "Keep running");
    settle(&mut h);
    assert!(!h.state().panels.live_close_open);
    assert!(h.state().editor.show_mode);
    assert!(!h.state().close_confirmed);
    assert_eq!(
        h.state().live.close_of_show,
        crate::editor::live::CloseOfShow::Running
    );

    close_the_window(&mut h);
    settle(&mut h);
    assert!(h.query_by_label("A show is running").is_some());
    click(&mut h, "Don't ask again while a show is running");
    click(&mut h, "Stop show & close");
    settle(&mut h);
    assert!(!h.state().panels.live_close_open);
    assert!(h.state().close_confirmed);
    assert!(h.state().settings.allow_close_during_show);
    assert!(Settings::load_from(&path).unwrap().allow_close_during_show);
}

/// Turns the first projector's right soft edge to 0.35 from a controller.
fn soft_edge() -> lumap_core::params::ParamPatch {
    lumap_core::params::ParamPatch {
        address: lumap_core::params::ParamAddress::parse("/output/left/blend/right/width").unwrap(),
        value: ParamValue::Number(0.35),
    }
}

/// A live show whose playlist played `a.lumap.toml` before: that one was changed live, and neither
/// its folder nor lumap's own could be written. With the file of that show.
fn after_a_show_kept_nowhere(dir: &std::path::Path) -> (Editor, PathBuf) {
    use crate::autosave::safety_copies;
    let show = dir.join("stick").join("a.lumap.toml");
    demo_project().save(&show).unwrap();
    let mut before = Editor::open(&show).unwrap();
    before.show_mode = true;
    std::fs::rename(dir.join("stick"), dir.join("unplugged")).unwrap();
    for taken in safety_copies(&show) {
        std::fs::create_dir_all(taken.parent().unwrap()).unwrap();
        std::fs::write(taken, "in the way").unwrap();
    }
    assert!(before.handle_control(&soft_edge(), 1.0));
    before.leave_the_wall();
    let mut now = Editor::new(demo_project(), None);
    now.adopt_services(&mut before);
    now.show_mode = true;
    now.go_on_in_playlist();
    (now, show)
}

/// Closing says so and waits, and the next close tries again.
#[test]
fn closing_says_when_what_was_changed_live_in_an_earlier_show_is_kept_nowhere() {
    use crate::autosave::safety_copies;
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let (now, show) = after_a_show_kept_nowhere(dir.path());
    let mut h = harness(now);

    close_the_window(&mut h);
    settle(&mut h);
    click(&mut h, "Stop show & close");
    settle(&mut h);
    assert!(!h.state().close_confirmed, "the close waits");
    let said = h.state().panels.error.clone().unwrap();
    assert!(
        said.contains("a.lumap.toml") && said.contains("not kept anywhere"),
        "{said}"
    );

    // Room is made, and the window is closed again: it is kept now.
    for taken in safety_copies(&show) {
        std::fs::remove_file(taken).unwrap();
    }
    close_the_window(&mut h);
    let copy = safety_copies(&show).next().unwrap();
    let kept = lumap_core::project::Project::load(&copy).unwrap();
    assert_eq!(kept.outputs[0].blend.right.width, 0.35);
}

#[test]
fn installing_an_update_waits_as_closing_does_for_what_is_kept_nowhere() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let (now, _) = after_a_show_kept_nowhere(dir.path());
    let mut h = harness(now);
    h.state_mut().editor.exit_show_mode();
    h.state_mut().editor.problem = None;
    assert!(!h.state_mut().perform(Pending::InstallUpdate));
    assert!(!h.state().close_confirmed);
    let said = h.state().editor.problem.clone().unwrap();
    assert!(said.contains("not kept anywhere"), "{said}");
}

#[test]
fn master_set_by_hand_live_is_asked_about_though_a_projector_setting_was_written() {
    let _settings = settings_guard();
    for (answer, master) in [("Quit without saving", 1.0), ("Save and quit", 0.4)] {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("a.lumap.toml");
        demo_project().save(&show).unwrap();
        let on_disk = || lumap_core::project::Project::load(&show).unwrap();
        assert_eq!(on_disk().master, 1.0);
        let mut h = harness(Editor::open(&show).unwrap());
        let editor = &mut h.state_mut().editor;
        editor.enter_show_mode();
        let clock = editor.sources.time();
        let by_hand = lumap_core::params::ParamPatch {
            address: lumap_core::params::ParamAddress::parse("/show/master").unwrap(),
            value: ParamValue::Number(0.4),
        };
        assert!(editor.handle_control(&by_hand, clock));
        assert!(editor.handle_control(&soft_edge(), clock));
        assert!(editor.write_kept(clock + 10.0), "the projector's setting");
        assert_eq!(on_disk().outputs[0].blend.right.width, 0.35);
        assert_eq!(on_disk().master, 1.0);
        settle(&mut h);

        close_the_window(&mut h);
        settle(&mut h);
        click(&mut h, "Stop show & close");
        settle(&mut h);
        assert!(h.query_by_label("Unsaved changes").is_some(), "{answer}");
        assert!(!h.state().close_confirmed);
        click(&mut h, answer);
        settle(&mut h);
        assert!(h.state().close_confirmed, "{answer}");
        assert_eq!(on_disk().master, master, "{answer}");
        assert_eq!(on_disk().outputs[0].blend.right.width, 0.35);
    }
}

#[test]
fn another_show_opened_from_a_live_one_does_not_drop_the_last_change() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("a.lumap.toml");
    let other = dir.path().join("b.lumap.toml");
    demo_project().save(&show).unwrap();
    demo_project().save(&other).unwrap();
    let mut h = harness(Editor::open(&show).unwrap());
    let app = h.state_mut();
    app.editor.show_mode = true;
    let clock = app.editor.sources.time();
    assert!(app.editor.handle_control(&soft_edge(), clock));
    // Within the two seconds a fader has to settle.
    assert!(app.perform(Pending::Open(other)));
    let kept = lumap_core::project::Project::load(&show).unwrap();
    assert_eq!(kept.outputs[0].blend.right.width, 0.35);
}

#[test]
fn closing_a_live_show_with_unsaved_changes_prompts_after_modal() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut()
        .editor
        .set_param("/show/master", ParamValue::Number(0.5));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);

    close_the_window(&mut h);
    settle(&mut h);
    assert!(h.query_by_label("A show is running").is_some());

    click(&mut h, "Stop show & close");
    settle(&mut h);
    assert!(!h.state().panels.live_close_open);
    assert_eq!(h.state().editor.pending, Some(Pending::Close));
    assert!(h.query_by_label("Unsaved changes").is_some());
    assert!(!h.state().close_confirmed);

    click(&mut h, "Cancel");
    settle(&mut h);
    assert!(h.state().editor.show_mode);
    assert_eq!(
        h.state().live.close_of_show,
        crate::editor::live::CloseOfShow::Running
    );

    close_the_window(&mut h);
    settle(&mut h);
    assert!(h.query_by_label("A show is running").is_some());
    click(&mut h, "Stop show & close");
    settle(&mut h);
    click(&mut h, "Quit without saving");
    settle(&mut h);
    assert!(h.state().close_confirmed);
}

#[test]
fn closing_a_live_show_when_allowed_skips_modal() {
    let _settings = settings_guard();
    let path = crate::settings::settings_path().unwrap();
    Settings::default().save_to(&path).unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.settings_open = true;
    settle(&mut h);

    assert!(h
        .query_by_label("When off, lumap asks before closing during a live show.")
        .is_some());
    click(&mut h, "Allow closing while a show is running");
    settle(&mut h);
    assert!(h.state().settings.allow_close_during_show);
    assert!(Settings::load_from(&path).unwrap().allow_close_during_show);

    h.state_mut().panels.settings_open = false;
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    close_the_window(&mut h);
    assert!(!h.state().panels.live_close_open);
    assert!(h.query_by_label("A show is running").is_none());
    assert!(h.state().closing.get());
    assert_eq!(
        h.state().live.close_of_show,
        crate::editor::live::CloseOfShow::Running
    );

    h.state_mut().editor.dirty = true;
    close_the_window(&mut h);
    settle(&mut h);
    assert!(!h.state().panels.live_close_open);
    assert_eq!(h.state().editor.pending, Some(Pending::Close));
    assert!(h.query_by_label("Unsaved changes").is_some());
}
