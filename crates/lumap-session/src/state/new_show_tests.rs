//! What the show maker finishes while a show is on waits for its end, whoever asked for it and
//! however long it took, and nothing that plays is stopped.

use super::super::jukebox::Jukebox;
use super::super::showmaker::ShowMaker;
use super::*;
use lumap_core::cues::start_times;
use lumap_core::project::demo_project;
use lumap_core::soundtrack::Track;
use lumap_sources::audio::player::FakeOut;
use lumap_sources::audio::FakeEar;
use std::time::Duration;

fn track(path: &str) -> Track {
    Track {
        path: path.into(),
        title: String::new(),
        seconds: 60.0,
    }
}

/// The demo with one song and a show made to it, a fake player and a fake ear.
fn made() -> (Editor, FakeOut) {
    let out = FakeOut::new(0.0);
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.maker = ShowMaker::new(Arc::new(FakeEar::default()));
    e.project.soundtrack.tracks = vec![track("one.flac")];
    e.make_show(60.0);
    heard(&mut e);
    assert!(e.has_made_show() && !e.show_is_on());
    (e, out)
}

/// A frame of the app at clock time `now`.
fn frame(e: &mut Editor, out: &FakeOut, now: f64) {
    out.set_now(now);
    e.sources.set_time(now);
    e.tick_cues(now);
}

/// Waits for the show maker's background work and picks it up.
fn heard(e: &mut Editor) {
    let deadline = Instant::now() + Duration::from_secs(20);
    e.poll_maker();
    while e.maker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        e.poll_maker();
    }
    assert!(!e.maker.busy(), "the show maker never finished");
}

#[test]
fn a_late_report_never_stops_a_live_show_and_goes_in_when_it_is_unlocked() {
    let (mut e, out) = made();
    let cues = e.project.cues.clone();
    e.listen_and_make(30.0);
    // Live before the listening is over.
    e.show_mode = true;
    e.cue_go(0, 100.0);
    frame(&mut e, &out, 100.0);
    heard(&mut e);
    assert_eq!(
        e.status,
        "The new show is ready. It waits until you unlock and this show is over."
    );
    let second = 100.1 + start_times(&cues)[1];
    frame(&mut e, &out, second);
    assert!(e.show_running() && e.jukebox.playing());
    assert_eq!((out.started().len(), out.stopped()), (1, 0), "it plays on");
    assert!(e.cues.current.unwrap() >= 1, "and so do its cues");
    assert_eq!(e.project.cues, cues, "nothing changed under it");
    // Over, but locked still.
    e.cue_stop();
    frame(&mut e, &out, second + 1.0);
    assert_eq!(
        e.new_show_note().unwrap(),
        "The new show is ready. It waits until you unlock."
    );
    assert_eq!(e.project.cues, cues);
    assert!(!e.show_busy(), "waiting costs no frames");
    e.exit_show_mode();
    assert!(e.show_busy(), "it goes in with the next frame");
    frame(&mut e, &out, second + 2.0);
    assert!(e.status.starts_with("The show is made"), "{}", e.status);
    assert_ne!(e.project.cues, cues);
    assert_eq!(e.new_show_note(), None);
    assert!(e.undo());
    assert_eq!(e.project.cues, cues, "one undo step");
}

#[test]
fn songs_read_while_live_join_the_music_after_it() {
    let (mut e, out) = made();
    assert_eq!(e.add_songs(&[PathBuf::from("two.flac")]), 1);
    e.show_mode = true;
    e.cue_go(0, 100.0);
    frame(&mut e, &out, 100.0);
    heard(&mut e);
    assert_eq!(
        e.status,
        "1 song is ready for the music. It waits until you unlock and this show is over."
    );
    assert_eq!(e.project.soundtrack.tracks.len(), 1);
    assert_eq!((out.started().len(), out.stopped()), (1, 0));
    // Unlocked with the show still on, they wait for its end.
    e.exit_show_mode();
    frame(&mut e, &out, 101.0);
    assert_eq!(
        e.new_show_note().unwrap(),
        "1 song is ready for the music. It waits until this show is over, or you press Stop all."
    );
    assert_eq!(out.stopped(), 0);
    e.cue_stop();
    frame(&mut e, &out, 102.0);
    assert_eq!(e.status, "Added 1 song to the music.");
    assert_eq!(e.project.soundtrack.tracks.len(), 2);
    // A file that is no song is said at once: there is nothing to wait for.
    e.cue_go(0, 110.0);
    e.add_songs(&[PathBuf::from("notes.txt")]);
    heard(&mut e);
    assert!(e.status.contains("notes.txt"), "{}", e.status);
    assert_eq!(e.new_show_note(), None);
}

#[test]
fn a_show_made_while_another_plays_waits_and_is_made_to_the_music_there_is_then() {
    let (mut e, out) = made();
    e.cue_go(0, 100.0);
    frame(&mut e, &out, 100.0);
    frame(&mut e, &out, 100.5);
    // Every song was heard before: ready at once, and it waits all the same.
    e.make_show(40.0);
    assert!(
        e.status.starts_with("The new show is ready."),
        "{}",
        e.status
    );
    assert!(e.show_running() && e.cues.current == Some(0));
    // With songs on the way too.
    e.add_songs(&["two.flac", "three.flac"].map(PathBuf::from));
    heard(&mut e);
    assert!(
        e.status
            .starts_with("The new show and 2 songs are ready. They wait until"),
        "{}",
        e.status
    );
    assert!(e.pause_show(101.0));
    frame(&mut e, &out, 102.0);
    assert_eq!(e.project.soundtrack.tracks.len(), 1, "paused is still on");
    assert_eq!(out.stopped(), 0);
    e.cue_stop();
    frame(&mut e, &out, 103.0);
    assert_eq!(e.project.soundtrack.tracks.len(), 3);
    // The frame can also pick up the finished analysis if the worker was quick enough.
    heard(&mut e);
    assert!(
        e.status.starts_with("The show is made: 0:40"),
        "{}",
        e.status
    );
    assert!(e.project.beatmap.covers(&e.project.soundtrack));
    // Music played by itself, to hear it, is no show: the new one goes in at once.
    e.toggle_music(200.0);
    assert!(e.jukebox.playing() && !e.show_is_on());
    e.make_show(50.0);
    assert!(
        e.status.starts_with("The show is made: 0:50"),
        "{}",
        e.status
    );
    assert!(!e.jukebox.playing());
    // Locked, none is even begun, and it says so.
    e.show_mode = true;
    e.make_show(30.0);
    assert!(e.status.contains("locked live"), "{}", e.status);
}

#[test]
fn a_countdown_to_the_show_is_not_taken_away_from_it() {
    let (mut e, out) = made();
    e.project.countdown.enabled = true;
    assert!(e.cue_go_with_countdown(None, 100.0));
    e.make_show(40.0);
    frame(&mut e, &out, 101.0);
    assert!(e.countdown.is_some());
    assert!(e.new_show_note().is_some());
    frame(&mut e, &out, 106.0);
    assert_eq!(e.cues.current, Some(0));
    assert!(e.show_running());
}

#[test]
fn rebuilding_one_song_leaves_the_show_playing_where_it_is() {
    let (mut e, out) = made();
    e.cue_go(0, 100.0);
    for now in [100.0, 110.0, 120.0] {
        frame(&mut e, &out, now);
    }
    let place = e.cues.place(&e.project.cues, 120.0).unwrap();
    assert!(e.rebuild_song_cues(0, 60.0), "{}", e.status);
    assert!((e.cues.place(&e.project.cues, 120.0).unwrap() - place).abs() < 1e-6);
    assert!(e.show_running() && e.jukebox.playing());
    assert_eq!((out.started().len(), out.stopped()), (1, 0));
    let next = e.transport(120.0).unwrap().next_in.unwrap();
    let current = e.cues.current.unwrap();
    frame(&mut e, &out, 120.1 + next);
    assert!(e.cues.current.unwrap() > current);
    // Paused, it stays paused there; not on, it starts from silence as before.
    let now = 121.0 + next;
    frame(&mut e, &out, now);
    assert!(e.pause_show(now));
    assert!(e.rebuild_song_cues(0, 60.0));
    assert!(e.show_paused() && e.cues.paused.is_some());
    e.cue_stop();
    assert!(e.rebuild_song_cues(0, 60.0));
    assert_eq!(e.cues.current, None);
}
