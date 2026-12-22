//! *Party now*, through the real window: from the welcome page to a made show on the wall, what
//! it says when something is missing, and how it ends.

use super::*;
use crate::editor::panels::shell::Workspace;
use crate::editor::panels::steps::controllers::party_over;
use crate::editor::party::{
    DROP, END, GUESTS, KEEP, LISTENS_ALREADY, LISTENS_FOR_THE_PARTY, MY_SONGS, PARTY_NOW, PLAYING,
    SCAN_FIRST, SHOW_CODE, WHOLE_WALL,
};
use lumap_core::cues::Cue;
use lumap_core::project::DisplayIdentity;
use lumap_session::jukebox::Jukebox;
use lumap_session::showmaker::ShowMaker;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use lumap_sources::live_input::display_id::{Kind, Seen};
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

/// A phone remote that is off, and a port nobody uses for the party to start it on.
fn remote_off(h: &mut Harness<'static, LumapApp>) {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let app = h.state_mut();
    app.editor.remote = None;
    app.settings.remote_port = 0;
    app.panels.remote_port = port;
}

#[test]
fn the_tick_says_that_lumap_listens_and_a_remote_that_was_off_is_off_after() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    click(&mut h, PARTY_NOW);
    assert!(h.query_by_label(LISTENS_ALREADY).is_some());
    click(&mut h, "No party now");

    remote_off(&mut h);
    click(&mut h, PARTY_NOW);
    assert!(h.query_by_label(LISTENS_ALREADY).is_none());
    assert!(h.query_by_label(LISTENS_FOR_THE_PARTY).is_some());
    assert!(h.state().editor.remote.is_none(), "not before the answer");
    click(&mut h, PLAYING);
    assert!(h.state().editor.remote.is_some());
    assert_eq!(h.state().settings.remote_port, 0, "nor at the next start");
    end_the_party(&mut h);
    assert!(h.state().editor.remote.is_none());

    // Also when another show ends it.
    click(&mut h, PARTY_NOW);
    click(&mut h, PLAYING);
    assert!(h.state().editor.remote.is_some());
    h.state_mut().request(Pending::New);
    assert!(h.state().editor.remote.is_none());
}

/// A party with a change in its show, and a folder the show can be saved to.
fn changed_party(folder: &std::path::Path) -> Harness<'static, LumapApp> {
    let mut h = welcome(my_room());
    let other = folder.join("other.lumap.toml");
    demo_project().save(&other).unwrap();
    h.state_mut().settings.recent = vec![other];
    click(&mut h, PARTY_NOW);
    click(&mut h, PLAYING);
    let e = &mut h.state_mut().editor;
    assert_eq!(e.party_changes(), None);
    e.exit_show_mode();
    assert!(e.edit_named("Rename the show", |p| p.name = "Our party".into()));
    settle(&mut h);
    h
}

fn kept_party(folder: &std::path::Path) -> Option<lumap_core::Project> {
    lumap_core::Project::load(&folder.join("Our party.lumap.toml")).ok()
}

#[test]
fn partys_over_names_the_changes_once_and_can_keep_them() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = changed_party(dir.path());
    click_live(&mut h, END);
    assert!(h
        .query_by_label_contains("1 change (Rename the show)")
        .is_some());
    click_live(&mut h, party_over::KEEP_SHOW);
    settle(&mut h);
    assert!(!h.state().editor.party_on());
    assert_eq!(h.state().editor.project.name, MINE);
    assert_eq!(kept_party(dir.path()).unwrap().name, "Our party");
    assert!(h.query_by_label(DROP).is_none());

    // Ended without them: that was said, so it is not asked again.
    let dir = tempfile::tempdir().unwrap();
    let mut h = changed_party(dir.path());
    end_the_party(&mut h);
    assert!(!h.state().editor.party_on());
    assert!(h.query_by_label(DROP).is_none());
    assert!(kept_party(dir.path()).is_none());
}

#[test]
fn a_party_ended_from_the_owners_phone_asks_about_its_changes_here() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = changed_party(dir.path());
    h.state().editor.phone_store().party_over(1_700_000_000);
    settle(&mut h);
    assert!(!h.state().editor.party_on(), "the wall does not wait");
    assert!(h
        .query_by_label_contains("1 change (Rename the show)")
        .is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label(DROP).is_some(), "only an answer ends it");
    click(&mut h, party_over::KEEP_SHOW);
    assert!(h.query_by_label(DROP).is_none());
    assert_eq!(kept_party(dir.path()).unwrap().name, "Our party");
    assert_eq!(h.state().editor.project.name, MINE);
}

#[test]
fn another_show_waits_for_the_answer_about_the_partys() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = changed_party(dir.path());
    h.state_mut().request(Pending::New);
    settle(&mut h);
    let e = &h.state().editor;
    assert!(!e.party_on() && e.pending.is_none());
    assert_eq!(e.project.name, MINE, "nothing is opened over the question");
    click(&mut h, DROP);
    assert!(kept_party(dir.path()).is_none());
    assert_eq!(h.state().editor.pending, Some(Pending::New), "now mine");
}

#[test]
fn closing_lumap_waits_for_the_answer_about_the_partys() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = changed_party(dir.path());
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    settle(&mut h);
    let app = h.state();
    assert!(!app.close_confirmed && !app.editor.party_on());
    assert!(app.editor.pending.is_none());
    click(&mut h, party_over::KEEP_SHOW);
    assert!(kept_party(dir.path()).is_some());
    let app = h.state();
    assert_eq!(app.editor.pending, Some(Pending::Close), "and then mine");
    assert!(!app.close_confirmed);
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

/// How many of the open show's projectors are on the second display.
fn placed(h: &Harness<'static, LumapApp>) -> usize {
    let outputs = &h.state().editor.project.outputs;
    let there = |o: &&lumap_core::project::Output| {
        o.placement
            .as_ref()
            .is_some_and(|p| p.monitor == "DISPLAY2")
    };
    outputs.iter().filter(there).count()
}

/// What the system says of a display.
fn seen(name: &str, model: &str, kind: Kind) -> Seen {
    Seen {
        name: name.into(),
        identity: DisplayIdentity::new(model, model),
        kind,
    }
}

#[test]
fn a_late_projector_waits_until_lumap_knows_which_display_it_is() {
    let _settings = settings_guard();
    let laptop = || seen("DISPLAY1", "00000000000000aa", Kind::BuiltIn);
    let mut h = welcome(my_room());
    let app = h.state_mut();
    app.monitors.truncate(1);
    app.editor.screens.displays.heard(vec![laptop()]);
    settle(&mut h);
    click(&mut h, PARTY_NOW);
    click(&mut h, PLAYING);
    h.state_mut().take_displays(monitors());
    settle(&mut h);
    assert_eq!(placed(&h), 0, "still reading which display is which");
    let projector = seen("DISPLAY2", "00000000000000bb", Kind::Plain);
    let known = vec![laptop(), projector];
    h.state_mut().editor.screens.displays.heard(known);
    settle(&mut h);
    assert_eq!(placed(&h), 1);
    let e = &h.state().editor;
    assert!(e.party_on() && e.show_mode && e.show_running());
    assert_eq!(e.party_changes(), None, "nobody changed anything");
}

/// A party stops being live for a moment to place a projector: that takes no other display for
/// one that waits.
#[test]
fn a_party_takes_no_other_display_for_a_projector_that_is_lost() {
    let _settings = settings_guard();
    let laptop = || seen("DISPLAY1", "00000000000000aa", Kind::BuiltIn);
    let mut h = welcome(my_room());
    let app = h.state_mut();
    app.monitors.truncate(1);
    app.editor.screens.displays.heard(vec![laptop()]);
    settle(&mut h);
    click(&mut h, PARTY_NOW);
    click(&mut h, PLAYING);
    h.state_mut().take_displays(monitors());
    let projector = seen("DISPLAY2", "00000000000000bb", Kind::Plain);
    let known = vec![laptop(), projector];
    h.state_mut().editor.screens.displays.heard(known);
    settle(&mut h);
    let on_it = |o: &&lumap_core::project::Output| o.placement.is_some();
    let outputs = &h.state().editor.project.outputs;
    let first = outputs.iter().find(on_it).unwrap().id.clone();
    assert!(outputs.iter().any(|o| o.placement.is_none()), "one waits");

    // It goes, and another monitor comes in its place, with a second one beside it.
    let mut three = monitors();
    let alone = vec![three[0].clone()];
    let mut beside = three[1].clone();
    (beside.name, beside.x) = ("DISPLAY3".into(), 5000);
    three.push(beside);
    h.state_mut().take_displays(alone);
    h.state_mut().editor.screens.displays.heard(vec![laptop()]);
    settle(&mut h);
    h.state_mut().take_displays(three);
    h.state_mut().editor.screens.displays.heard(vec![
        laptop(),
        seen("DISPLAY2", "00000000000000cc", Kind::Plain),
        seen("DISPLAY3", "00000000000000dd", Kind::Plain),
    ]);
    settle(&mut h);
    let app = h.state();
    assert!(app.editor.show_mode);
    let lost = app.editor.project.output(&first).unwrap();
    assert!(crate::editor::displays::placed_on(lost, &app.monitors).is_none());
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

/// A party over my unsaved room, unlocked, with nothing changed in its show.
fn unlocked_party() -> Harness<'static, LumapApp> {
    let mut h = welcome(my_room());
    click(&mut h, PARTY_NOW);
    click(&mut h, PLAYING);
    h.state_mut().editor.exit_show_mode();
    assert!(h.state().editor.party_on() && !h.state().editor.dirty);
    h
}

/// The party is over and my unsaved show is still there, asked about before `action`.
fn asks_about_mine(app: &LumapApp, action: Pending) {
    let e = &app.editor;
    assert!(!e.party_on());
    assert_eq!(e.project.name, MINE, "nothing of mine is dropped unasked");
    assert!(e.dirty && e.history.can_undo());
    assert_eq!(e.pending, Some(action));
}

#[test]
fn a_playlist_started_in_a_party_ends_it_and_asks_about_my_own_show() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("a.lumap.toml");
    demo_project().save(&show).unwrap();
    for live in [false, true] {
        let mut h = unlocked_party();
        let app = h.state_mut();
        if live {
            app.editor.enter_show_mode();
        }
        let entry = lumap_core::playlist::PlaylistEntry::new(show.display().to_string());
        app.panels.playlist.playlist.add_entry(entry);
        let play = crate::editor::playlist::PlaylistAction::PlayFrom(0);
        app.run_playlist_action(play, Instant::now());
        asks_about_mine(app, Pending::Playlist(0));
        assert!(!app.panels.playlist.phase.is_active());
    }
}

#[test]
fn a_blank_show_from_the_home_page_in_a_party_asks_about_my_own_show() {
    let _settings = settings_guard();
    let mut h = unlocked_party();
    let ctx = h.ctx.clone();
    let actions = crate::editor::panels::Actions {
        new_blank: true,
        ..Default::default()
    };
    h.state_mut().run_actions(actions, &ctx);
    asks_about_mine(h.state(), Pending::New);

    // Nor does an action that was decided about the party's show skip the question.
    let mut h = unlocked_party();
    assert!(!h.state_mut().perform(Pending::New));
    asks_about_mine(h.state(), Pending::New);
}

#[test]
fn nothing_installs_during_a_party_also_with_the_editor_unlocked() {
    let _settings = settings_guard();
    let mut h = unlocked_party();
    let app = h.state_mut();
    app.editor.open_outputs.clear();
    let refused =
        |app: &LumapApp| crate::update::flow::install_refusal(app.update_moment(Instant::now()));
    assert!(refused(app).is_some());
    app.end_the_party();
    app.editor.open_outputs.clear();
    assert!(refused(app).is_none());
}

#[test]
fn the_co_pilots_undo_stays_with_the_show_it_changed() {
    let _settings = settings_guard();
    let mut h = welcome(my_room());
    let edit = |label: &str| lumap_session::assistant_bus::AssistantEdit {
        label: label.into(),
        before: Arc::new(demo_project()),
        after: Arc::new(demo_project()),
    };
    h.state_mut().live.assistant.ledger = vec![edit("mine")];
    click(&mut h, PARTY_NOW);
    click(&mut h, PLAYING);
    let app = h.state_mut();
    assert!(app.live.assistant.ledger.is_empty());
    app.live.assistant.ledger.push(edit("the party's"));
    app.live.assistant.running = true;
    app.end_the_party();
    assert!(!app.live.assistant.running, "it was at work on the party");
    let left: Vec<&str> = app
        .live
        .assistant
        .ledger
        .iter()
        .map(|e| e.label.as_str())
        .collect();
    assert_eq!(left, ["mine"]);
}
