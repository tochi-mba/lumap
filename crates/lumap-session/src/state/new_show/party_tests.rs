//! The party, headless: what it leaves alone, how it follows music, and how it ends.

use super::*;
use crate::jukebox::Jukebox;
use crate::party::{room_of, PARTY_NAME};
use crate::showmaker::ShowMaker;
use lumap_core::project::demo_project;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use lumap_sources::live_input::camera::{CameraBackend, FakeCamera};
use lumap_sources::now_playing::OutsideHearing;
use std::time::{Duration, Instant};

/// The demo, with a player and an ear that need no sound card and no ffmpeg.
fn at_home() -> (Editor, FakeOut) {
    let cameras: Arc<dyn CameraBackend> = Arc::new(FakeCamera::solid("cam", 4, 4, [0, 0, 0, 255]));
    let mut e = Editor::with_cameras(demo_project(), None, cameras);
    let out = FakeOut::new(0.0);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    e.set_phone_store(Arc::new(
        lumap_control::web::phones::PhoneStore::new_in_memory(),
    ));
    (e, out)
}

fn begin(e: &mut Editor, songs: &[&str]) {
    let room = room_of(&e.project, &e.base_dir()).unwrap();
    let songs: Vec<PathBuf> = songs.iter().map(PathBuf::from).collect();
    e.begin_party(room, &songs).unwrap();
}

/// Moves the clock to `at` and lets the show see it, with this much sound from other apps.
fn at(e: &mut Editor, at: f64, level: Option<f32>) {
    e.sources.set_time(at);
    e.last_outside = OutsideHearing {
        level,
        ..OutsideHearing::default()
    };
    e.tick_cues(at);
}

/// The clock from `from` to `to`, half a second at a time, with this much sound from other apps.
fn run(e: &mut Editor, from: u32, to: u32, level: Option<f32>) {
    for half in from * 2..to * 2 {
        at(e, f64::from(half) / 2.0, level);
    }
}

fn lit(e: &Editor) -> Vec<String> {
    let on = e.project.surfaces.iter().filter(|s| s.opacity > 0.01);
    on.map(|s| s.id.clone()).collect()
}

#[test]
fn a_party_leaves_the_show_that_was_open_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, _) = at_home();
    e.path = Some(dir.path().join("mine.lumap.toml"));
    assert!(e.edit(|p| p.name = "Mine, not saved".into()));
    e.open_outputs = vec!["left".into()];
    e.selection = crate::Selection::Output("left".into());
    let (mine, session) = (e.project.clone(), e.session_id);
    begin(&mut e, &[]);
    assert!(e.party_on());
    assert_eq!(e.project.name, PARTY_NAME);
    assert!(e.path.is_none() && !e.dirty);
    assert_eq!(e.cues.current, Some(0), "the first look is on at once");
    at(&mut e, 5.0, Some(0.5));
    assert!(!lit(&e).is_empty());
    // An edit of the party's show is the party's.
    e.edit(|p| p.name = "Party of ours".into());

    assert!(e.end_party());
    assert_eq!(e.project, mine);
    assert_eq!(e.session_id, session);
    let kept = e.autosaved.clone().unwrap();
    assert!(
        kept.starts_with(dir.path()) && kept.is_file(),
        "had lumap stopped"
    );
    assert!(e.dirty, "its unsaved edit is still asked about");
    assert_eq!(e.open_outputs, vec!["left".to_string()]);
    assert_eq!(e.selection, crate::Selection::Output("left".into()));
    assert!(e.undo(), "and can still be undone");
    assert_eq!(e.project.name, "Two projector demo");
    assert!(!e.end_party(), "only once");
}

#[test]
fn the_partys_show_never_takes_the_place_of_an_unsaved_draft() {
    let (mut e, _) = at_home();
    begin(&mut e, &[]);
    e.edit(|p| p.name = "Changed".into());
    e.keep_unsaved();
    assert!(e.autosaved.is_none());
    e.enter_show_mode();
    assert!(e.autosaved.is_none());
}

#[test]
fn a_show_that_ran_comes_back_paused_where_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, _) = at_home();
    e.path = Some(dir.path().join("mine.lumap.toml"));
    e.make_show(60.0);
    assert!(e.cue_go(0, 0.0));
    at(&mut e, 12.0, None);
    let place = e.cues.place(&e.project.cues, 12.0).unwrap();
    begin(&mut e, &[]);
    at(&mut e, 500.0, Some(0.5));
    assert!(e.end_party());
    assert!(e.show_paused());
    let back = e.cues.place(&e.project.cues, 500.0).unwrap();
    assert!((back - place).abs() < 0.5, "{back} for {place}");
}

#[test]
fn no_party_begins_over_a_live_show_or_another_party_or_without_a_surface() {
    let (mut e, _) = at_home();
    let room = room_of(&e.project, &e.base_dir()).unwrap();
    e.enter_show_mode();
    assert!(e.begin_party(room.clone(), &[]).is_err());
    e.exit_show_mode();
    let before = e.project.clone();
    assert!(e.begin_party(Project::default(), &[]).is_err());
    assert_eq!(e.project, before);
    assert!(!e.party_on());
    e.begin_party(room.clone(), &[]).unwrap();
    assert!(e.begin_party(room, &[]).is_err());
}

#[test]
fn the_look_waits_through_ten_silent_minutes_and_goes_on_with_the_music() {
    let (mut e, _) = at_home();
    begin(&mut e, &[]);
    assert!(e.project.outside_music);
    run(&mut e, 0, 11, Some(0.4));
    assert!(e.cues.paused.is_none());
    run(&mut e, 11, 30, Some(0.0));
    assert!(e.cues.paused.is_none(), "a gap between songs is no end");
    // It waits as soon as a fade that is on is through.
    run(&mut e, 30, 70, Some(0.0));
    assert!(e.cues.paused.is_some());
    assert!(e.party_says().unwrap().contains("Nothing is playing"));
    let look = lit(&e);
    let current = e.cues.current;
    at(&mut e, 640.0, Some(0.0));
    assert_eq!((lit(&e), e.cues.current), (look, current));
    at(&mut e, 641.0, Some(0.4));
    assert!(e.cues.paused.is_none());
    assert_eq!(e.cues.current, current, "it goes on where it was");
}

#[test]
fn a_pause_by_hand_and_a_computer_that_cannot_listen_are_left_alone() {
    let (mut e, _) = at_home();
    begin(&mut e, &[]);
    // Muted, or no meter here: that is not silence.
    for t in [10.0, 40.0, 80.0] {
        at(&mut e, t, None);
        assert!(e.cues.paused.is_none());
    }
    assert!(e.pause_show(81.0));
    at(&mut e, 82.0, Some(0.5));
    assert!(e.cues.paused.is_some(), "the person paused it");
    assert!(e.resume_show(83.0));
    // Held by the silence and let run on by hand: it stays running.
    run(&mut e, 84, 130, Some(0.0));
    assert!(e.cues.paused.is_some());
    assert!(e.resume_show(130.0));
    run(&mut e, 131, 200, Some(0.0));
    assert!(e.cues.paused.is_none());
}

/// Ticks until the show maker has nothing left to do.
fn listened(e: &mut Editor, out: &FakeOut, mut t: f64) -> f64 {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        t += 0.01;
        out.set_now(t);
        at(e, t, None);
        if !e.maker.busy() || Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!e.maker.busy());
    t
}

#[test]
fn songs_play_at_once_and_their_show_fades_in_while_live() {
    let (mut e, out) = at_home();
    begin(&mut e, &["one.mp3", "two.flac"]);
    e.enter_show_mode();
    assert!(!lit(&e).is_empty() || e.cues.is_fading());
    let t = listened(&mut e, &out, 5.0);
    assert!(e.show_mode, "nobody was asked to unlock");
    assert_eq!(e.project.soundtrack.tracks.len(), 2);
    assert!(e.jukebox.playing());
    assert!(!e.project.outside_music);
    assert!(e.project.cues.iter().any(lumap_core::cues::Cue::is_hit));
    // The cues are where the music is, and the change is a fade from what was lit.
    let music = e.jukebox.position(t).unwrap();
    let cues = e.cues.place(&e.project.cues, t).unwrap();
    assert!((music - cues).abs() < 0.5, "{music} and {cues}");
    assert!(e.cues.is_fading());
    assert!(!lit(&e).is_empty(), "never dark in between");
    // Two songs of a minute with a crossfade: the list and the music start again together.
    let whole = e.project.soundtrack.seconds();
    let mut later = t;
    while later < t + whole + 5.0 {
        later += 0.1;
        out.set_now(later);
        at(&mut e, later, None);
    }
    assert!(e.jukebox.playing() && e.show_running());
    let again = e.cues.place(&e.project.cues, later).unwrap();
    assert!(again < whole / 2.0, "it came round: {again} of {whole}");
}

#[test]
fn files_that_are_no_songs_leave_the_room_dancing_to_what_plays() {
    let (mut e, out) = at_home();
    begin(&mut e, &["holiday.png"]);
    listened(&mut e, &out, 5.0);
    assert!(e.problem.is_some());
    assert!(e.party_on() && e.project.outside_music);
    assert!(e.show_running());
}

#[test]
fn the_wall_shows_the_guest_link_and_no_other_for_twenty_seconds() {
    let (mut e, _) = at_home();
    begin(&mut e, &[]);
    assert!(!e.show_party_code(), "no remote, no code");
    e.start_ephemeral_remote();
    at(&mut e, 100.0, None);
    assert!(e.show_party_code());
    let shown = e.party_code().map(|(n, dark)| (n, dark.to_vec()));
    let guest = e
        .remote_plain_role_url(RemoteRole::Guest)
        .or_else(|| e.remote_role_url(RemoteRole::Guest))
        .unwrap();
    assert_eq!(shown, qr_modules(&guest));
    let full = e.remote_role_url(RemoteRole::Full).unwrap();
    assert_ne!(shown, qr_modules(&full));
    at(&mut e, 119.0, None);
    assert!(e.party_code().is_some());
    at(&mut e, 120.5, None);
    assert!(e.party_code().is_none());
}

#[test]
fn partys_over_is_heard_from_the_computer_and_stops_a_remote_started_for_it() {
    let (mut e, _) = at_home();
    begin(&mut e, &[]);
    e.start_ephemeral_remote();
    e.party_started_the_remote();
    assert!(!e.party_is_over());
    e.party_over();
    assert!(e.party_is_over());
    assert!(e.end_party());
    assert!(e.remote.is_none());
    assert!(!e.party_is_over());

    // One that ran before the party runs after it.
    e.start_ephemeral_remote();
    begin(&mut e, &[]);
    assert!(e.remote.is_some());
    assert!(!e.party_is_over(), "the last party's end is not this one's");
    assert!(e.end_party());
    assert!(e.remote.is_some());
}

#[test]
fn the_owners_phone_ends_it_too() {
    let (mut e, _) = at_home();
    begin(&mut e, &[]);
    // What the owner's phone does is said to the store the remote and the editor share.
    e.phone_store().party_over(1_700_000_000);
    assert!(e.party_is_over());
}

#[test]
fn a_layer_that_shows_something_else_in_the_new_show_fades_out_under_its_own_name() {
    let mut old = demo_project();
    old.surfaces.truncate(2);
    old.surfaces[0].opacity = 0.8;
    old.surfaces[1].opacity = 0.6;
    let mut new = old.clone();
    let other = new
        .sources
        .iter()
        .find(|s| s.id != new.surfaces[1].source)
        .unwrap()
        .id
        .clone();
    new.surfaces[1].source = other;
    let leaving = keep_what_is_lit(&old, &mut new);
    assert_eq!(leaving.len(), 1);
    assert!((new.surfaces[0].opacity - 0.8).abs() < 1e-9);
    assert!(
        new.surfaces[1].opacity.abs() < 1e-9,
        "no jump to new content"
    );
    let going = new.surface_mut(&leaving[0]).unwrap();
    assert!((going.opacity - 0.6).abs() < 1e-9);
    assert_eq!(going.source, old.surfaces[1].source);
}
