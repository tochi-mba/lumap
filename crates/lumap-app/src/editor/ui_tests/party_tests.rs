//! *Party now*, through the real window: from the welcome page to a made show on the wall, what
//! it says when something is missing, and how it ends.

use super::*;
use crate::editor::panels::shell::Workspace;
use crate::editor::panels::steps::controllers::party_over;
use crate::editor::party::{
    END, GUESTS, KEEP, MY_SONGS, PARTY_NOW, PLAYING, SCAN_FIRST, SHOW_CODE, WHOLE_WALL,
};
use lumap_core::cues::Cue;
use lumap_session::jukebox::Jukebox;
use lumap_session::showmaker::ShowMaker;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MINE: &str = "Living room";

/// The welcome page over `editor`, with a fake player and ear, and no other show or room known.
fn welcome(editor: Editor) -> Harness<'static, LumapApp> {
    let mut h = harness(editor);
    let app = h.state_mut();
    app.settings.recent.clear();
    app.panels.saved_mappings.clear();
    app.editor.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    app.editor.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    // A remote on any free port: no test takes the usual one.
    app.editor.start_ephemeral_remote();
    app.panels.home = true;
    settle(&mut h);
    h
}

/// A mapped room of the person's own, with an edit that is not saved.
fn my_room() -> Editor {
    let mut editor = Editor::new(demo_project(), None);
    editor.edit(|p| p.name = MINE.into());
    editor
}

/// The projector windows are windows of their own in the app; here they would lie over the
/// buttons.
fn click_live(h: &mut Harness<'static, LumapApp>, label: &str) {
    h.state_mut().editor.open_outputs.clear();
    settle(h);
    click(h, label);
}

fn end_the_party(h: &mut Harness<'static, LumapApp>) {
    click_live(h, END);
    assert!(h.state().editor.party_on(), "it asks first");
    click_live(h, party_over::END);
    settle(h);
}

#[test]
fn from_the_welcome_page_to_a_show_made_to_my_songs_in_three_clicks() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    let mine = h.state().editor.project.clone();
    fake(&mut h, |d| {
        d.songs = vec!["one.mp3".into(), "two.flac".into()];
    });
    // One, two, and the third in the box that picks the files.
    click(&mut h, PARTY_NOW);
    assert!(h.query_by_label("The room: Living room").is_some());
    click(&mut h, MY_SONGS);

    let deadline = Instant::now() + Duration::from_secs(20);
    while h.state().editor.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        h.run_steps(1);
    }
    settle(&mut h);
    let app = h.state();
    let e = &app.editor;
    assert!(e.party_on() && e.show_mode && !app.panels.home);
    assert!(e.show_running() && e.jukebox.playing());
    assert_eq!(e.project.soundtrack.tracks.len(), 2);
    assert!(e.has_made_show() && e.project.cues.iter().any(Cue::is_hit));
    assert_eq!(e.open_outputs.len(), mine.outputs.len());
    assert!(
        e.project.outputs.iter().any(|o| o
            .placement
            .as_ref()
            .is_some_and(|p| p.monitor == "DISPLAY2")),
        "on the projector that was free"
    );
    assert!(e.party_code().is_some(), "guests can come in");

    end_the_party(&mut h);
    let app = h.state();
    assert!(!app.editor.party_on() && !app.editor.show_mode);
    assert_eq!(app.editor.project, mine);
    assert!(app.editor.dirty && app.panels.home);
    assert!(app.editor.remote.is_some(), "it was on before");
}

#[test]
fn whatever_is_playing_is_two_clicks_and_no_guests_means_no_code() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    click(&mut h, PARTY_NOW);
    click(&mut h, GUESTS);
    click(&mut h, PLAYING);
    let e = &h.state().editor;
    assert!(e.party_on() && e.show_mode && e.show_running());
    assert!(e.project.outside_music && e.project.soundtrack.is_empty());
    assert!(e.party_code().is_none());
    // The code is one press away, and so is keeping the show.
    assert!(h.query_by_label(KEEP).is_some());
    click_live(&mut h, SHOW_CODE);
    assert!(h.state().editor.party_code().is_some());
}

#[test]
fn a_question_that_is_not_answered_changes_nothing() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    let mine = h.state().editor.project.clone();
    click(&mut h, PARTY_NOW);
    // No file picked: the question is still there.
    click(&mut h, MY_SONGS);
    assert!(h.query_by_label(PLAYING).is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label(PLAYING).is_none());
    click(&mut h, PARTY_NOW);
    click(&mut h, "No party now");
    let app = h.state();
    assert!(!app.editor.party_on() && app.panels.home);
    assert_eq!(app.editor.project, mine);
}

#[test]
fn with_no_mapped_room_it_says_what_to_do_and_can_still_begin() {
    let _settings = settings_guard();
    // The demo as lumap opens it is nobody's room.
    let mut h = welcome(Editor::new(demo_project(), None));
    click(&mut h, PARTY_NOW);
    assert!(h.query_by_label(PLAYING).is_none());
    assert!(h.query_by_label(SCAN_FIRST).is_some());
    click(&mut h, WHOLE_WALL);
    click(&mut h, PLAYING);
    let e = &h.state().editor;
    assert!(e.party_on() && e.show_mode && e.show_running());
    assert_eq!(e.project.outputs.len(), 1, "one projector, one picture");
}

#[test]
fn the_party_comes_back_to_mind_once_the_room_is_scanned() {
    let _settings = settings_guard();
    let mut h = welcome(Editor::new(demo_project(), None));
    click(&mut h, PARTY_NOW);
    click(&mut h, SCAN_FIRST);
    assert!(!h.state().panels.home);
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    assert_eq!(h.state().editor.project.name, "Room with 1 projector");
    assert!(h.query_by_label(PLAYING).is_none());

    // The scan is put away and its result is on the show.
    let projector = h.state().editor.project.outputs[0].id.clone();
    h.state_mut().cancel_scan();
    settle(&mut h);
    let app = h.state_mut();
    app.close_scan();
    app.scan = None;
    let scan = crate::editor::wall::tests::leaning_scan(&projector);
    let folder = scan.folder.to_string_lossy().into_owned();
    app.editor.scan_pattern = None;
    app.editor.project.outputs[0].scan = Some(folder);
    app.editor.scans.put(scan);
    settle(&mut h);
    settle(&mut h);
    assert!(h.query_by_label(PLAYING).is_some(), "it asks by itself");
}

#[test]
fn without_a_projector_it_says_so_and_moves_there_when_one_comes() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    h.state_mut().monitors.truncate(1);
    settle(&mut h);
    click(&mut h, PARTY_NOW);
    assert!(h.query_by_label_contains("No projector found").is_some());
    click(&mut h, PLAYING);
    let placed = |h: &Harness<'static, LumapApp>| {
        let outputs = &h.state().editor.project.outputs;
        outputs
            .iter()
            .filter(|o| {
                o.placement
                    .as_ref()
                    .is_some_and(|p| p.monitor == "DISPLAY2")
            })
            .count()
    };
    assert!(h.state().editor.show_mode);
    assert_eq!(placed(&h), 0);
    h.state_mut().take_displays(monitors());
    settle(&mut h);
    assert_eq!(placed(&h), 1);
    let e = &h.state().editor;
    assert!(
        e.party_on() && e.show_mode && e.show_running(),
        "and goes on"
    );
}

#[test]
fn perform_offers_it_and_a_live_show_is_never_taken_over() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    h.state_mut().panels.home = false;
    cue_list(&mut h);
    assert!(h.query_by_label(PARTY_NOW).is_some());
    h.state_mut().editor.enter_show_mode();
    let live = h.state().editor.project.clone();
    h.state_mut().ask_party();
    let said = h.state().editor.problem.clone().unwrap();
    assert!(said.contains("live"), "{said}");
    settle(&mut h);
    let app = h.state();
    assert!(!app.party.open && !app.editor.party_on());
    assert_eq!(app.editor.project, live);
}

#[test]
fn another_show_ends_the_party_and_asks_about_my_own_unsaved_one() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    click(&mut h, PARTY_NOW);
    click(&mut h, PLAYING);
    h.state_mut().editor.exit_show_mode();
    h.state_mut().request(Pending::New);
    let e = &h.state().editor;
    assert!(!e.party_on());
    assert_eq!(e.project.name, MINE);
    assert_eq!(
        e.pending,
        Some(Pending::New),
        "nothing of mine is dropped unasked"
    );
}
