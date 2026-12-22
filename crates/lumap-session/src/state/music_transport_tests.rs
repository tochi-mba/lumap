//! The running show's transport: pause and resume, the scrub, and the blackout's mute, driven
//! through the editor with a fake player whose clock the tests move.

use super::super::jukebox::{Jukebox, MUTE_RAMP};
use super::*;
use lumap_core::cues::Cue;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::demo_project;
use lumap_core::soundtrack::Track;
use lumap_sources::audio::player::FakeOut;
use std::collections::BTreeMap;

fn cue(id: &str, fade: f64, follow: Option<f64>, logo: f64) -> Cue {
    let mut values = BTreeMap::new();
    values.insert(
        "/surface/logo/opacity".to_string(),
        ParamValue::Number(logo),
    );
    Cue {
        role: None,
        wait_for_go: false,
        id: id.into(),
        name: id.into(),
        fade_seconds: fade,
        follow_seconds: follow,
        values,
    }
}

/// The demo with one song of `seconds` and three cues on a timeline at 0, 5 and 10 s: the
/// second fades over two seconds, the third waits for GO.
fn show(seconds: f64) -> (Editor, FakeOut) {
    let out = FakeOut::new(0.0);
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.project.soundtrack.tracks = vec![Track {
        path: "a.flac".into(),
        title: String::new(),
        seconds,
    }];
    e.project.cues = vec![
        cue("one", 0.0, Some(5.0), 0.2),
        cue("two", 2.0, Some(5.0), 0.8),
        cue("three", 0.0, None, 0.4),
    ];
    (e, out)
}

fn tick(e: &mut Editor, out: &FakeOut, now: f64) {
    out.set_now(now);
    e.tick_cues(now);
}

fn control(e: &mut Editor, address: &str, value: ParamValue, now: f64) -> bool {
    let address = ParamAddress::parse(address).unwrap();
    e.handle_control(&ParamPatch { address, value }, now)
}

fn logo(e: &Editor) -> f64 {
    e.project.surface("logo").unwrap().opacity
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_paused_show_stands_still_and_runs_on_from_where_it_was() {
    let (mut e, out) = show(30.0);
    assert!(
        !e.pause_show(0.0) && !e.resume_show(0.0),
        "nothing runs yet"
    );
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 106.0);
    assert_eq!(e.cues.current, Some(1));
    assert!(
        near(logo(&e), 0.5),
        "half way through the second cue's fade"
    );
    // Paused from a controller: the fade, the follow-on and the song all stand still.
    assert!(control(&mut e, "/cue/pause", ParamValue::Bool(true), 106.0));
    assert!(e.show_paused());
    assert_eq!(out.pauses(), [true], "the song is held, not stopped");
    assert!(
        control(&mut e, "/cue/pause", ParamValue::Number(0.0), 106.0),
        "a button let go of does nothing"
    );
    assert!(!e.pause_show(107.0), "paused already");
    tick(&mut e, &out, 200.0);
    assert!(near(logo(&e), 0.5));
    assert_eq!(e.cues.current, Some(1));
    let t = e.transport(200.0).unwrap();
    assert!(
        near(t.elapsed, 6.0) && near(t.next_in.unwrap(), 4.0),
        "{t:?}"
    );
    // Resumed long after: the two seconds of fade and four of waiting are still to come.
    out.set_now(300.0);
    assert!(control(
        &mut e,
        "/cue/resume",
        ParamValue::Bool(true),
        300.0
    ));
    assert!(!e.show_paused());
    assert_eq!(out.pauses(), [true, false]);
    tick(&mut e, &out, 301.0);
    assert!(near(logo(&e), 0.8));
    assert!(near(e.transport(301.0).unwrap().elapsed, 7.0));
    assert_eq!(out.started().len(), 1, "the same song plays on");
    tick(&mut e, &out, 304.5);
    assert_eq!(e.cues.current, Some(2));
    // The console's Pause button toggles.
    assert!(e.toggle_pause(305.0) && e.show_paused());
    assert!(e.toggle_pause(306.0) && !e.show_paused());
    assert!(!e.resume_show(307.0), "not paused");
}

#[test]
fn the_scrub_moves_the_cues_and_the_music_together_playing_or_paused() {
    let (mut e, out) = show(30.0);
    assert!(!e.seek_show(3.0, 0.0), "nothing runs to move");
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    // Six seconds in is one second into the second cue: its fade is half done.
    out.set_now(101.0);
    assert!(control(&mut e, "/cue/seek", ParamValue::Number(6.0), 101.0));
    assert_eq!(out.seeks(), [6.0], "the song is moved, not started again");
    tick(&mut e, &out, 101.0);
    assert_eq!((e.cues.current, e.selected_cue), (Some(1), Some(1)));
    assert!(near(logo(&e), 0.5));
    let t = e.transport(101.0).unwrap();
    assert!(
        near(t.elapsed, 6.0) && near(t.next_in.unwrap(), 4.0),
        "{t:?}"
    );
    assert_eq!(out.started().len(), 1);
    // Paused, then moved back to the first cue: it stays paused there.
    out.set_now(102.0);
    assert!(e.pause_show(102.0));
    out.set_now(150.0);
    assert!(e.seek_show(1.0, 150.0));
    assert_eq!(out.seeks(), [6.0, 1.0]);
    tick(&mut e, &out, 150.0);
    assert!(e.show_paused());
    assert_eq!(e.cues.current, Some(0));
    assert!(near(logo(&e), 0.2));
    let t = e.transport(150.0).unwrap();
    assert!(
        near(t.elapsed, 1.0) && near(t.next_in.unwrap(), 4.0),
        "{t:?}"
    );
    out.set_now(160.0);
    assert!(e.resume_show(160.0));
    tick(&mut e, &out, 164.5);
    assert_eq!(e.cues.current, Some(1), "the next cue went four seconds on");
    // A place that is no number is refused; past the end of the music, the music stops.
    assert!(!control(
        &mut e,
        "/cue/seek",
        ParamValue::Text("x".into()),
        165.0
    ));
    assert!(!e.seek_show(f64::NAN, 165.0));
    out.set_now(165.0);
    assert!(e.seek_show(40.0, 165.0));
    assert!(!e.jukebox.playing());
    assert_eq!(e.cues.current, Some(2), "the last cue, which waits for GO");
    tick(&mut e, &out, 165.0);
    assert!(near(logo(&e), 0.4));
    assert!(
        !e.seek_show(2.0, 166.0),
        "the show is over: nothing to move"
    );
}

#[test]
fn back_and_go_move_the_playing_song_by_part_and_never_open_it_again() {
    let (mut e, out) = show(30.0);
    let hit = |id: &str, follow| Cue {
        role: Some(lumap_core::cues::CueRole::Hit),
        ..cue(id, 0.0, Some(follow), 1.0)
    };
    e.project.cues = vec![
        cue("dawn", 0.0, Some(5.0), 0.2),
        cue("drop", 0.0, Some(3.0), 0.8),
        hit("flash", 0.0),
        hit("fall", 4.0),
        cue("end", 0.0, None, 0.4),
    ];
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 105.0);
    tick(&mut e, &out, 109.0);
    assert_eq!(e.cues.current, Some(3), "in the fall of a hit");
    // Once to the start of this part, once more to the one before.
    assert!(e.cue_back(109.0));
    assert_eq!(e.cues.current, Some(1));
    tick(&mut e, &out, 110.0);
    assert!(e.cue_back(110.0));
    assert_eq!(e.cues.current, Some(0));
    tick(&mut e, &out, 110.5);
    // GO goes by part as well.
    assert_eq!(e.cue_go_next(111.0), Some(1));
    tick(&mut e, &out, 114.5);
    assert_eq!(e.cues.current, Some(3));
    assert_eq!(e.cue_go_next(114.5), Some(4));
    tick(&mut e, &out, 114.5);
    assert_eq!(out.seeks(), [5.0, 0.0, 5.0, 12.0]);
    assert_eq!(out.started().len(), 1, "the song was never opened again");
    assert!(near(e.jukebox.position(115.5).unwrap(), 13.0));
}

#[test]
fn a_scrub_to_after_a_hit_shows_the_look_of_its_part() {
    let (mut e, out) = show(30.0);
    let light = |id: &str, follow, level| Cue {
        role: Some(lumap_core::cues::CueRole::Hit),
        values: [("/show/master".to_string(), ParamValue::Number(level))].into(),
        ..cue(id, 0.0, Some(follow), 0.0)
    };
    e.project.cues = vec![
        cue("dawn", 0.0, Some(5.0), 0.2),
        cue("drop", 2.0, Some(3.0), 0.8),
        light("flash", 0.0, 0.5),
        light("fall", 4.0, 1.0),
        cue("end", 0.0, None, 0.4),
    ];
    e.cue_go(1, 100.0);
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 101.0);
    assert!(e.cues.is_fading());
    assert!(e.seek_show(1.0, 101.0));
    tick(&mut e, &out, 101.0);
    assert!(near(logo(&e), 0.2));
    assert!(e.seek_show(9.0, 102.0));
    tick(&mut e, &out, 102.0);
    assert_eq!(e.cues.current, Some(3));
    assert!(near(logo(&e), 0.8), "{}", logo(&e));
    assert!(near(e.project.master, 1.0));
}

#[test]
fn a_scrub_back_into_music_that_played_out_starts_it_there() {
    let (mut e, out) = show(8.0);
    e.cue_go(0, 0.0);
    tick(&mut e, &out, 0.0);
    tick(&mut e, &out, 5.5);
    tick(&mut e, &out, 8.5);
    assert!(!e.jukebox.playing(), "the song played out");
    assert!(e.show_running(), "the cues run on");
    out.set_now(9.0);
    assert!(e.seek_show(2.0, 9.0));
    assert!(e.jukebox.playing());
    assert!(near(e.jukebox.position(9.0).unwrap(), 2.0));
    assert_eq!(e.cues.current, Some(0));
    tick(&mut e, &out, 9.0);
    let started = out.started();
    assert_eq!(started.len(), 2);
    assert_eq!(started[1].play.from, 2.0);
}

#[test]
fn a_blackout_mutes_the_music_and_its_end_brings_it_back_where_the_show_is() {
    let (mut e, out) = show(30.0);
    e.cue_go(0, 0.0);
    tick(&mut e, &out, 0.0);
    assert!(control(
        &mut e,
        "/show/blackout",
        ParamValue::Bool(true),
        1.0
    ));
    assert!(
        e.jukebox.playing() && e.jukebox.muted(),
        "muted, it plays on"
    );
    assert_eq!(out.ramps(), [(0.0, MUTE_RAMP)]);
    tick(&mut e, &out, 2.0);
    assert_eq!(out.ramps().len(), 1, "muted once");
    assert!(control(
        &mut e,
        "/show/blackout",
        ParamValue::Bool(false),
        3.0
    ));
    assert!(!e.jukebox.muted());
    assert_eq!(out.ramps(), [(0.0, MUTE_RAMP), (1.0, MUTE_RAMP)]);
    assert!(near(e.jukebox.position(3.0).unwrap(), 3.0));
    assert_eq!(out.stopped(), 0);
    // A player that cannot change a song that plays stops it, as it always did.
    let fixed = FakeOut::fixed(0.0);
    e.jukebox = Jukebox::new(Arc::new(fixed.clone()));
    e.cue_go(0, 10.0);
    tick(&mut e, &fixed, 10.0);
    assert!(e.jukebox.playing());
    assert!(control(
        &mut e,
        "/show/blackout",
        ParamValue::Bool(true),
        11.0
    ));
    assert!(!e.jukebox.playing());
}

#[test]
fn the_phone_remote_is_told_where_the_show_is_and_whether_it_is_paused() {
    let (mut e, out) = show(30.0);
    assert!(e.remote_transport(0.0).is_none(), "nothing runs");
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 106.0);
    let playing = e.remote_transport(106.0).unwrap();
    assert!(!playing.paused);
    assert!(near(playing.position, 6.0), "{playing:?}");
    assert!(playing.length.is_some_and(|l| l >= 30.0 - 1e-9));
    assert!(e.pause_show(106.0));
    let paused = e.remote_transport(200.0).unwrap();
    assert!(paused.paused && near(paused.position, 6.0), "{paused:?}");
}

#[test]
fn a_stop_is_taken_back_and_the_show_goes_on_from_where_it_was() {
    let (mut e, out) = show(30.0);
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 106.0);
    assert!(near(logo(&e), 0.5), "half way through the second fade");
    // Stopped from a controller, whose button sends once more when it is let go.
    let stop = |e: &mut Editor, on, now| control(e, "/cue/stop", ParamValue::Bool(on), now);
    assert!(stop(&mut e, true, 106.0) && stop(&mut e, false, 106.2));
    assert_eq!(e.status, "Stopped at 0:06.");
    assert!(!e.show_running() && !e.cues.is_fading() && !e.jukebox.playing());
    tick(&mut e, &out, 110.0);
    assert!(near(logo(&e), 0.5), "the look stays");
    assert!(e.can_take_back_stop(110.0));
    assert!(e.take_back_stop(110.0));
    let t = e.transport(110.0).unwrap();
    assert!(
        near(t.elapsed, 6.0) && near(t.next_in.unwrap(), 4.0),
        "{t:?}"
    );
    assert_eq!(e.jukebox.position(110.0), Some(6.0));
    // The second half of the fade, and the third cue four seconds on.
    tick(&mut e, &out, 111.0);
    assert!(near(logo(&e), 0.8), "{}", logo(&e));
    assert_eq!(out.started().last().unwrap().play.from, 6.0);
    tick(&mut e, &out, 113.9);
    assert_eq!(e.cues.current, Some(1));
    tick(&mut e, &out, 114.1);
    assert_eq!(e.cues.current, Some(2));
    assert!(!e.take_back_stop(114.2), "taken back once");
}

#[test]
fn a_stop_is_not_taken_back_too_late_nor_over_what_was_started_since() {
    let stopped = || {
        let (mut e, out) = show(30.0);
        e.cue_go(0, 100.0);
        tick(&mut e, &out, 100.0);
        e.stop_show(102.0);
        assert!(e.can_take_back_stop(112.0));
        e
    };
    let mut e = stopped();
    assert!(!e.take_back_stop(112.1), "ten seconds are over");
    assert!(!e.show_running());
    // A GO since is the show now, also when that is stopped by what is not a person.
    let mut e = stopped();
    e.cue_go(2, 103.0);
    assert!(!e.can_take_back_stop(103.0));
    e.cue_stop();
    assert!(!e.can_take_back_stop(103.0) && e.stopped_place().is_none());
    // Cues that were changed since are not run from an old place in them.
    let mut e = stopped();
    e.project.cues[1].follow_seconds = Some(9.0);
    assert!(!e.take_back_stop(103.0));
}

#[test]
fn a_paused_show_and_a_countdown_come_back_as_they_were() {
    let (mut e, out) = show(30.0);
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    assert!(e.pause_show(103.0));
    e.stop_show(104.0);
    assert!(!e.show_paused());
    assert!(e.take_back_stop(108.0));
    assert!(e.show_paused() && e.jukebox.paused());
    tick(&mut e, &out, 120.0);
    assert!(near(e.transport(120.0).unwrap().elapsed, 3.0));
    assert!(e.resume_show(130.0));
    assert!(near(e.transport(131.0).unwrap().elapsed, 4.0));

    let (mut e, out) = show(30.0);
    e.project.countdown = lumap_core::cues::ShowCountdown {
        enabled: true,
        seconds: 5.0,
        message: "Welcome".into(),
    };
    assert!(e.cue_go_with_countdown(None, 200.0));
    e.stop_show(202.0);
    assert!(e.countdown.is_none());
    tick(&mut e, &out, 206.0);
    assert_eq!(e.cues.current, None, "a stopped countdown fires nothing");
    assert!(e.take_back_stop(206.0));
    assert!(near(e.countdown_remaining(206.0).unwrap().0, 3.0));
    tick(&mut e, &out, 209.0);
    assert_eq!(e.cues.current, Some(0));
}

#[test]
fn a_show_waiting_for_go_is_waiting_again_when_its_stop_is_taken_back() {
    let (mut e, out) = show(30.0);
    e.project.cues[0].wait_for_go = true;
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 105.5);
    assert!(e.cues.waiting.is_some());
    e.stop_show(107.0);
    assert!(e.take_back_stop(110.0));
    tick(&mut e, &out, 111.0);
    assert!(e.cues.waiting.is_some() && e.cues.current == Some(0));
    assert!(near(e.cues.place(&e.project.cues, 111.0).unwrap(), 5.0));
    assert_eq!(e.cue_go_next(112.0), Some(1));
}

#[test]
fn a_stopped_show_starts_again_from_where_it_was_or_is_moved_to() {
    let (mut e, out) = show(30.0);
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    tick(&mut e, &out, 106.0);
    e.stop_show(106.0);
    // Long after, when it can no longer be taken back.
    out.set_now(500.0);
    assert!(e.start_again_from_stop(500.0));
    assert_eq!(e.cues.current, Some(1));
    assert!(near(e.transport(500.0).unwrap().elapsed, 6.0));
    assert!(e.stopped_place().is_none());
    // The bar moves only the place while the show is stopped: no light and no sound.
    tick(&mut e, &out, 501.0);
    e.stop_show(501.0);
    let (look, played) = (logo(&e), out.started().len());
    assert!(control(&mut e, "/cue/seek", ParamValue::Number(2.0), 502.0));
    tick(&mut e, &out, 503.0);
    assert!(!e.show_running() && !e.jukebox.playing());
    assert_eq!((logo(&e), out.started().len()), (look, played));
    assert_eq!(e.stopped_place().unwrap().0, 2.0);
    assert!(e.start_again_from_stop(504.0));
    assert_eq!(e.cues.current, Some(0));
    assert_eq!(e.jukebox.position(504.0), Some(2.0));
}

#[test]
fn a_stopped_list_without_songs_and_a_song_without_cues_start_again_too() {
    let (mut e, out) = show(30.0);
    e.project.soundtrack.tracks.clear();
    e.cue_go(0, 100.0);
    tick(&mut e, &out, 100.0);
    e.stop_show(103.0);
    assert!(e.start_again_from_stop(200.0));
    assert!(near(e.transport(200.0).unwrap().elapsed, 3.0));

    let (mut e, out) = show(30.0);
    assert!(e.toggle_music(100.0));
    tick(&mut e, &out, 100.0);
    e.stop_show(107.0);
    assert!(e.start_again_from_stop(200.0));
    assert_eq!(e.jukebox.position(200.0), Some(7.0));
    assert_eq!(e.cues.current, None, "no cue goes with a song heard alone");
}
