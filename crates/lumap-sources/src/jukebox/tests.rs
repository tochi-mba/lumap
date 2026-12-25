//! The jukebox, played through a fake player whose clock the tests move.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::audio::player::FakeOut;
use lumap_core::soundtrack::Track;

fn two_songs() -> Soundtrack {
    Soundtrack {
        crossfade: 2.0,
        length: None,
        tracks: vec![
            Track {
                path: "a.flac".into(),
                title: String::new(),
                seconds: 10.0,
            },
            Track {
                path: "b.flac".into(),
                title: String::new(),
                seconds: 8.0,
            },
        ],
    }
}

fn tick(j: &mut Jukebox, out: &FakeOut, s: &Soundtrack, now: f64) -> Option<f64> {
    out.set_now(now);
    j.tick(s, Path::new("shows"), now)
}

#[test]
fn songs_start_in_turn_and_the_cues_wait_for_the_first_one() {
    let out = FakeOut::new(0.25);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    assert!(!j.playing());
    assert_eq!(tick(&mut j, &out, &s, 100.0), None, "nothing plays yet");
    j.play(0.0, 100.0);
    assert!(j.playing());
    assert_eq!(tick(&mut j, &out, &s, 100.0), None);
    let started = out.started();
    assert_eq!(started.len(), 1);
    assert!(started[0].path.ends_with("a.flac"));
    assert!(started[0].path.starts_with("shows"));
    assert_eq!(started[0].play.from, 0.0);
    assert_eq!(started[0].play.fade_out, 2.0);
    // Not heard yet: no opinion. Once it is, the cues are told how far behind it runs.
    assert_eq!(tick(&mut j, &out, &s, 100.1), None);
    let wait = tick(&mut j, &out, &s, 100.5).unwrap();
    assert!((wait - 0.25).abs() < 1e-9, "{wait}");
    assert!(
        (j.position(100.5).unwrap() - 0.25).abs() < 1e-9,
        "the timeline waited"
    );
    assert_eq!(tick(&mut j, &out, &s, 101.0), None, "told once");
    // The second song is asked for early by what the first one took, so it is on time.
    assert_eq!(tick(&mut j, &out, &s, 107.9), None);
    assert_eq!(out.started().len(), 1);
    assert_eq!(tick(&mut j, &out, &s, 108.0), None);
    let started = out.started();
    assert_eq!(started.len(), 2, "8 s in, less the lead");
    assert_eq!(started[1].play.from, 0.0);
    assert_eq!(
        (started[1].play.fade_in, started[1].play.fade_out),
        (2.0, 0.0)
    );
    assert_eq!(
        tick(&mut j, &out, &s, 108.6),
        None,
        "heard on time: no wait"
    );
    // The first plays out and goes; the second plays to the end and the music stops.
    tick(&mut j, &out, &s, 110.4);
    assert_eq!(out.stopped(), 1);
    tick(&mut j, &out, &s, 116.4);
    assert!(!j.playing());
    assert_eq!(out.stopped(), 2);
    assert_eq!(j.position(120.0), None);
}

#[test]
fn starting_in_the_middle_seeks_and_stop_silences() {
    let out = FakeOut::new(0.1);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.play(9.0, 50.0);
    tick(&mut j, &out, &s, 50.0);
    let started = out.started();
    assert_eq!(started.len(), 2, "both songs sound in the crossfade");
    assert_eq!(started[0].play.from, 9.0);
    assert_eq!(started[1].play.from, 1.0);
    let wait = tick(&mut j, &out, &s, 50.2).unwrap();
    assert!((wait - 0.1).abs() < 1e-9);
    j.stop();
    assert_eq!(out.stopped(), 2);
    assert!(!j.playing());
    // Playing again starts afresh; a negative place is the beginning.
    j.play(-4.0, 60.0);
    assert_eq!(j.position(60.0), Some(0.0));
}

#[test]
fn a_player_that_will_not_start_is_reported_once_and_the_show_goes_on() {
    let out = FakeOut::broken("no ffplay");
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.play(0.0, 0.0);
    assert_eq!(tick(&mut j, &out, &s, 0.0), None);
    assert_eq!(j.trouble.as_deref(), Some("no ffplay"));
    assert!(!j.can_play());
    j.forget();
    assert!(!j.can_play(), "asked again, and still not there");
    assert!(Jukebox::new(Arc::new(FakeOut::new(0.0))).can_play());
    assert!(j.playing(), "the timeline keeps running");
    tick(&mut j, &out, &s, 1.0);
    assert!(out.started().is_empty());
    tick(&mut j, &out, &s, 30.0);
    assert!(!j.playing(), "past the end");
    j.play(0.0, 40.0);
    assert_eq!(j.trouble, None, "a new start is a new try");
    // No songs: nothing to play, and the music is over at once.
    let mut empty = Jukebox::default();
    empty.play(0.0, 0.0);
    assert_eq!(
        empty.tick(&Soundtrack::default(), Path::new("."), 0.0),
        None
    );
    assert!(!empty.playing());
}

#[test]
fn sound_that_stopped_reaching_the_speakers_is_said_once_and_the_music_runs_on() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert_eq!(j.trouble, None);
    // The mixer found its sink lost, after the song had started.
    out.tell_trouble(crate::audio::sink::SOUND_LOST);
    tick(&mut j, &out, &s, 0.5);
    assert_eq!(
        j.trouble.take().as_deref(),
        Some(crate::audio::sink::SOUND_LOST)
    );
    tick(&mut j, &out, &s, 1.0);
    assert_eq!(j.trouble, None, "said once");
    assert!(j.playing(), "the show's clock runs on");
    assert_eq!(out.stopped(), 0, "the song was not stopped for it");
}

#[test]
fn a_song_that_ends_without_being_heard_is_named() {
    let out = FakeOut::mute();
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert_eq!(j.trouble, None, "it has only just been asked for");
    tick(&mut j, &out, &s, 0.1);
    let why = j.trouble.take().unwrap();
    assert!(why.starts_with("a would not play"), "{why}");
    tick(&mut j, &out, &s, 0.2);
    assert_eq!(j.trouble, None, "said once: the song is not tried again");
    assert!(j.playing(), "the show's clock runs on");
}

#[test]
fn what_was_heard_is_noted_while_someone_takes_note() {
    let out = FakeOut::new(0.25);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    // Nobody takes note: nothing is kept.
    j.play(0.0, 10.0);
    tick(&mut j, &out, &s, 10.0);
    j.stop();
    assert!(j.heard(11.0).is_empty());
    // Music that already plays when the noting starts is noted from its start, at the
    // place the cues waited for it to be heard.
    j.play(0.0, 100.0);
    tick(&mut j, &out, &s, 100.0);
    j.note(true);
    j.note(true);
    tick(&mut j, &out, &s, 100.5);
    let heard = j.heard(103.0);
    assert_eq!(heard.len(), 1);
    assert_eq!(
        (heard[0].origin, heard[0].from, heard[0].until),
        (100.25, 0.0, 103.0)
    );
    let songs = &heard[0].songs;
    assert_eq!(songs.len(), 2);
    assert!(songs[0].0.ends_with("a.flac") && songs[0].0.starts_with("shows"));
    assert_eq!((songs[1].1.start, songs[1].1.fade_in), (8.0, 2.0));
    // Starting it somewhere else ends that stretch where the new one starts; stopping
    // ends the new one at the last time the jukebox saw.
    j.play(9.0, 104.0);
    tick(&mut j, &out, &s, 104.0);
    tick(&mut j, &out, &s, 105.0);
    j.stop();
    let heard = j.heard(200.0);
    assert_eq!(heard.len(), 2);
    assert_eq!(heard[0].until, 104.0);
    assert_eq!((heard[1].from, heard[1].until), (9.0, 105.0));
    assert!((heard[1].origin - 95.0).abs() < 0.26, "{}", heard[1].origin);
    // Music that plays out is noted to its end; no more noting forgets it all.
    j.play(16.0, 300.0);
    tick(&mut j, &out, &s, 300.0);
    assert!(!j.playing());
    let heard = j.heard(400.0);
    assert_eq!((heard.len(), heard[2].until), (3, 300.0));
    j.note(false);
    assert!(j.heard(400.0).is_empty());
}

#[test]
fn a_song_that_did_not_sound_is_not_noted_as_heard() {
    let s = two_songs();
    // The player will not start.
    let out = FakeOut::broken("no ffplay");
    let mut j = Jukebox::new(Arc::new(out.clone()));
    j.note(true);
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    let heard = j.heard(1.0);
    assert_eq!(heard[0].songs.len(), 1, "only the song not tried yet");
    assert_eq!(heard[0].songs[0].1.track, 1);
    // It starts and ends without a sound.
    let out = FakeOut::mute();
    let mut j = Jukebox::new(Arc::new(out.clone()));
    j.note(true);
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert_eq!(j.heard(0.0)[0].songs.len(), 2);
    tick(&mut j, &out, &s, 0.1);
    assert_eq!(j.heard(0.1)[0].songs.len(), 1);
    // Stopped before the first tick: a stretch with no songs.
    let mut j = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    j.note(true);
    j.play(0.0, 5.0);
    j.stop();
    assert!(j.heard(6.0)[0].songs.is_empty());
}

#[test]
fn the_music_makes_room_and_comes_back_to_its_level() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.set_volume(0.8);
    j.dip();
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert_eq!(out.started()[0].play.volume, 0.8, "no music, no dip");
    j.dip();
    j.dip();
    assert_eq!(out.volume_changes(), [0.4], "once");
    // A level set meanwhile is heard in full after it.
    j.set_volume(0.6);
    assert_eq!(out.volume_changes(), [0.4, 0.3]);
    tick(&mut j, &out, &s, 0.5);
    assert_eq!(out.volume_changes().len(), 2);
    tick(&mut j, &out, &s, 1.6);
    assert_eq!(out.volume_changes(), [0.4, 0.3, 0.6]);
    assert_eq!(j.volume(), 0.6);
}

#[test]
fn the_level_reaches_a_sounding_song_and_every_song_after_it() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    assert_eq!(j.volume(), 1.0);
    j.set_volume(0.5);
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert_eq!(out.started()[0].play.volume, 0.5, "it starts at the level");
    assert!(out.volume_changes().is_empty());
    // Changed while it sounds: this player can do that, so nothing waits.
    j.set_volume(0.25);
    assert_eq!(out.volume_changes(), [0.25]);
    assert!(!j.volume_waits());
    j.set_volume(0.25);
    assert_eq!(
        out.volume_changes(),
        [0.25],
        "the same level is not sent twice"
    );
    // Out of range and not-a-number are put right.
    j.set_volume(7.0);
    assert_eq!(j.volume(), 1.0);
    j.set_volume(-1.0);
    assert_eq!(j.volume(), 0.0);
    j.set_volume(f64::NAN);
    assert_eq!(j.volume(), 1.0);
    // The next song starts at the level set last.
    j.set_volume(0.75);
    tick(&mut j, &out, &s, 8.0);
    assert_eq!(out.started()[1].play.volume, 0.75);
    // This player has no meter until it is given one.
    assert_eq!(j.levels(), None);
    out.set_levels(Some([0.4, 0.2]));
    assert_eq!(j.levels(), Some([0.4, 0.2]));
}

/// A player like ffplay: its songs keep the level they started with.
struct Fixed;
struct FixedVoice;
impl Voice for FixedVoice {
    fn position(&self) -> Option<f64> {
        Some(0.0)
    }
    fn finished(&mut self) -> bool {
        false
    }
}
impl AudioOut for Fixed {
    fn start(&self, _: &Path, _: &Play) -> Result<Box<dyn Voice>, String> {
        Ok(Box::new(FixedVoice))
    }
    fn available(&self) -> bool {
        true
    }
}

#[test]
fn a_player_that_cannot_change_a_playing_song_says_the_level_waits() {
    let mut j = Jukebox::new(Arc::new(Fixed));
    let s = two_songs();
    j.play(0.0, 0.0);
    j.tick(&s, Path::new("shows"), 0.0);
    assert!(!j.volume_waits());
    j.set_volume(0.3);
    assert!(j.volume_waits(), "the song that sounds keeps its level");
    assert_eq!(j.levels(), None, "and this player has no meter");
    // Back at the level it plays at: nothing waits. Stopped: nothing sounds.
    j.set_volume(1.0);
    assert!(!j.volume_waits());
    j.set_volume(0.3);
    j.stop();
    assert!(!j.volume_waits());
}

#[test]
fn a_wait_too_long_to_be_the_player_is_ignored() {
    let out = FakeOut::new(5.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert_eq!(tick(&mut j, &out, &s, 5.5), None);
    assert_eq!(j.position(5.5), Some(5.5), "the cues are left alone");
}

fn one_song() -> Soundtrack {
    Soundtrack {
        crossfade: 0.0,
        length: None,
        tracks: vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 10.0,
        }],
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn the_music_is_held_where_it_is_and_let_go_from_there() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    assert!(!j.pause(0.0) && !j.resume(0.0), "nothing plays");
    j.play(0.0, 100.0);
    tick(&mut j, &out, &s, 100.0);
    tick(&mut j, &out, &s, 103.0);
    assert!(j.pause(103.0));
    assert!(j.paused() && j.playing());
    assert_eq!(out.pauses(), [true], "the song is held, not stopped");
    assert_eq!(out.stopped(), 0);
    assert_eq!(j.position(200.0), Some(3.0), "however long it is held");
    assert_eq!(tick(&mut j, &out, &s, 150.0), None);
    assert_eq!(out.started().len(), 1, "nothing starts while it is held");
    assert!(!j.pause(160.0), "it is held already");
    // Let go a hundred seconds later: it plays on from the same place, and is in step.
    out.set_now(203.0);
    assert!(j.resume(203.0));
    assert!(!j.paused() && !j.resume(203.0));
    assert_eq!(out.pauses(), [true, false]);
    assert_eq!(j.position(204.0), Some(4.0));
    assert_eq!(
        tick(&mut j, &out, &s, 204.0),
        None,
        "no wait: it was only held"
    );
    assert_eq!(out.started().len(), 1);
    // In a crossfade both songs are held and both are let go.
    tick(&mut j, &out, &s, 208.5);
    assert_eq!(out.started().len(), 2);
    out.set_now(209.0);
    assert!(j.pause(209.0));
    out.set_now(300.0);
    assert!(j.resume(300.0));
    assert_eq!(out.pauses(), [true, false, true, true, false, false]);
    assert_eq!(tick(&mut j, &out, &s, 300.5), None);
    assert!(near(j.position(300.5).unwrap(), 9.5));
    // Stopping held music forgets the hold.
    j.pause(301.0);
    j.stop();
    assert!(!j.paused() && !j.playing());
}

#[test]
fn a_player_that_cannot_hold_or_move_a_song_stops_it_and_starts_it_again_there() {
    let out = FakeOut::fixed(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    tick(&mut j, &out, &s, 4.0);
    assert!(j.pause(4.0));
    assert!(out.pauses().is_empty());
    assert_eq!(out.stopped(), 1, "it could not be held, so it was stopped");
    assert_eq!(j.position(9.0), Some(4.0));
    assert!(j.resume(10.0));
    tick(&mut j, &out, &s, 10.0);
    let started = out.started();
    assert_eq!(started.len(), 2);
    assert_eq!(started[1].play.from, 4.0, "and starts again where it was");
    // The same for a scrub.
    assert!(j.seek(7.0, 12.0));
    assert!(out.seeks().is_empty());
    assert_eq!(out.stopped(), 2);
    tick(&mut j, &out, &s, 12.0);
    let started = out.started();
    assert_eq!(started.len(), 3);
    assert_eq!(started[2].play.from, 7.0);
    assert_eq!(started[2].play.fade_out, 2.0, "with the fades of its place");
}

#[test]
fn the_scrub_moves_the_songs_that_still_sound_and_swaps_the_others() {
    let out = FakeOut::new(0.25);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    assert!(!j.seek(3.0, 0.0), "nothing plays");
    j.play(0.0, 100.0);
    tick(&mut j, &out, &s, 100.0);
    assert!(near(tick(&mut j, &out, &s, 100.5).unwrap(), 0.25));
    // Within the song that sounds: it is moved, not started again.
    out.set_now(102.0);
    assert!(j.seek(5.0, 102.0));
    assert_eq!(out.seeks(), [5.0]);
    assert_eq!((out.started().len(), out.stopped()), (1, 0));
    assert_eq!(j.position(102.0), Some(5.0));
    assert_eq!(tick(&mut j, &out, &s, 102.0), None, "not heard there yet");
    // The cues wait until the new place is heard, as they do for a new song.
    assert!(near(tick(&mut j, &out, &s, 102.5).unwrap(), 0.25));
    assert!(near(j.position(102.5).unwrap(), 5.25));
    // Into the crossfade: the song that sounds is moved, the one coming in is started.
    out.set_now(110.0);
    assert!(j.seek(9.0, 110.0));
    tick(&mut j, &out, &s, 110.0);
    assert_eq!(out.seeks(), [5.0, 9.0]);
    let started = out.started();
    assert_eq!(started.len(), 2);
    assert!(started[1].path.ends_with("b.flac"));
    assert_eq!(started[1].play.from, 1.0);
    // Past the first song: it stops, the second is moved.
    out.set_now(111.0);
    assert!(j.seek(12.0, 111.0));
    assert_eq!(out.seeks(), [5.0, 9.0, 4.0]);
    assert_eq!(out.stopped(), 1);
    // Back to the beginning: the second stops, and the first, long played out, starts again.
    out.set_now(112.0);
    assert!(j.seek(1.0, 112.0));
    assert_eq!(out.stopped(), 2);
    tick(&mut j, &out, &s, 112.0);
    let started = out.started();
    assert_eq!(started.len(), 3);
    assert!(started[2].path.ends_with("a.flac"));
    assert_eq!(started[2].play.from, 1.0);
    // A place that is no number is refused; a place before the beginning is the beginning.
    assert!(!j.seek(f64::NAN, 113.0));
    assert!(j.seek(-9.0, 113.0));
    assert_eq!(j.position(113.0), Some(0.0));
    // Held music is moved where it is held, and plays on from there.
    assert!(j.pause(114.0));
    assert!(j.seek(6.0, 120.0));
    assert_eq!(j.position(500.0), Some(6.0));
    assert!(j.paused());
    out.set_now(130.0);
    assert!(j.resume(130.0));
    assert_eq!(j.position(131.0), Some(7.0));
    j.stop();
    assert!(!j.seek(1.0, 140.0));
}

#[test]
fn a_blackout_mutes_the_music_over_a_ramp_and_it_comes_back_where_the_show_is() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert!(j.set_muted(true));
    assert!(j.muted() && j.playing(), "muted, the music runs on");
    assert_eq!(out.ramps(), [(0.0, MUTE_RAMP)]);
    assert!(!j.volume_waits());
    assert!(j.set_muted(true));
    assert_eq!(out.ramps().len(), 1, "asked twice, ramped once");
    // A song that starts while it is muted starts silent.
    tick(&mut j, &out, &s, 8.0);
    assert_eq!(out.started()[1].play.volume, 0.0);
    // The level set meanwhile is the one it comes back to.
    j.set_volume(0.5);
    assert_eq!(out.volume_changes(), [0.0], "nothing is heard of it yet");
    assert!(j.set_muted(false));
    assert!(!j.muted());
    assert_eq!(
        out.ramps(),
        [(0.0, MUTE_RAMP), (0.5, MUTE_RAMP), (0.5, MUTE_RAMP)],
        "both songs of the crossfade come back"
    );
    assert!(near(j.position(8.5).unwrap(), 8.5), "where the show is");
    assert!(j.set_muted(false));
    assert_eq!(out.ramps().len(), 3);
    // A player that cannot change a song that plays cannot mute: the music is to be stopped.
    let fixed = FakeOut::fixed(0.0);
    let mut j = Jukebox::new(Arc::new(fixed.clone()));
    j.play(0.0, 0.0);
    tick(&mut j, &fixed, &s, 0.0);
    assert!(!j.set_muted(true));
    assert!(!j.muted());
    j.stop();
    assert!(j.set_muted(true), "nothing plays: nothing to stop");
    j.play(0.0, 10.0);
    assert!(
        !j.set_muted(true),
        "and music started in the dark is refused too"
    );
    assert!(j.set_muted(false));
    assert!(!j.muted());
}

#[test]
fn a_song_that_drifts_while_it_plays_takes_the_cues_with_it() {
    // The fake player's clock is moved apart from the show's: the sound falls behind.
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = one_song();
    let at = |j: &mut Jukebox, sound: f64, show: f64| {
        out.set_now(sound);
        j.tick(&s, Path::new("shows"), show)
    };
    j.play(0.0, 0.0);
    assert_eq!(at(&mut j, 0.0, 0.0), None);
    assert_eq!(at(&mut j, 2.0, 2.0), None, "in step");
    // The sound stalled for 0.3 s: the cues wait that long, once.
    assert!(near(at(&mut j, 2.7, 3.0).unwrap(), 0.3));
    assert!(near(j.position(3.0).unwrap(), 2.7));
    assert_eq!(at(&mut j, 3.7, 4.0), None);
    // A song that stands still says nothing: a dead player does not hold the show.
    assert_eq!(at(&mut j, 3.7, 4.5), None);
    assert_eq!(at(&mut j, 3.7, 5.0), None);
    assert!(near(j.position(5.0).unwrap(), 4.7));
    // When it moves again the cues take up what it fell behind.
    assert!(near(at(&mut j, 4.3, 5.5).unwrap(), 0.9));
    // A little unevenness is left alone.
    assert_eq!(at(&mut j, 4.75, 6.0), None);
    // Sound that runs ahead pulls the cues forward.
    assert!(near(at(&mut j, 5.95, 7.0).unwrap(), -0.15));
    assert!(near(j.position(7.0).unwrap(), 5.95));
    // Too far apart to be the player: left alone.
    assert_eq!(at(&mut j, 6.5, 10.0), None);
    // And a song about to end is not followed.
    assert_eq!(at(&mut j, 9.2, 10.9), None);
    assert!(j.playing());
}

#[test]
fn holds_end_the_stretch_that_is_noted_and_letting_go_starts_another() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.note(true);
    j.play(0.0, 10.0);
    tick(&mut j, &out, &s, 10.0);
    out.set_now(13.0);
    assert!(j.pause(13.0));
    let heard = j.heard(20.0);
    assert_eq!(heard.len(), 1, "nothing is heard while it is held");
    assert_eq!(
        (heard[0].origin, heard[0].from, heard[0].until),
        (10.0, 0.0, 13.0)
    );
    out.set_now(30.0);
    assert!(j.resume(30.0));
    tick(&mut j, &out, &s, 30.0);
    let heard = j.heard(31.0);
    assert_eq!(heard.len(), 2);
    assert_eq!(
        (heard[1].origin, heard[1].from, heard[1].until),
        (27.0, 3.0, 31.0)
    );
    assert_eq!(heard[1].songs.len(), 2);
    // A scrub ends a stretch too, and starts the next at the new place.
    out.set_now(32.0);
    assert!(j.seek(6.0, 32.0));
    let heard = j.heard(33.0);
    assert_eq!(heard.len(), 3);
    assert_eq!(heard[1].until, 32.0);
    assert_eq!(
        (heard[2].origin, heard[2].from, heard[2].until),
        (26.0, 6.0, 33.0)
    );
}

#[test]
fn the_computers_own_player_is_not_made_until_it_is_needed() {
    let mut j = Jukebox::default();
    assert!(matches!(&j.player, Player::System(made) if made.get().is_none()));
    assert_eq!(j.levels(), None, "no player yet, so no meter");
    assert!(j.set_muted(true), "nothing plays: no player is asked");
    j.set_volume(0.4);
    j.forget();
    assert!(matches!(&j.player, Player::System(made) if made.get().is_none()));
    // Needed: made, and kept until it is forgotten while nothing plays.
    let _ = j.out();
    assert!(matches!(&j.player, Player::System(made) if made.get().is_some()));
    j.play(0.0, 0.0);
    j.forget();
    assert!(
        matches!(&j.player, Player::System(made) if made.get().is_some()),
        "music plays through it: it stays"
    );
    j.stop();
    j.forget();
    assert!(matches!(&j.player, Player::System(made) if made.get().is_none()));
}

#[test]
fn the_song_heard_is_where_its_sound_is_once_it_is_heard() {
    let out = FakeOut::new(0.25);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    assert_eq!(j.heard_place(), None, "nothing plays");
    j.play(0.0, 100.0);
    tick(&mut j, &out, &s, 100.0);
    tick(&mut j, &out, &s, 100.1);
    assert_eq!(j.heard_place(), None, "asked for, not heard yet");
    tick(&mut j, &out, &s, 100.5);
    let (track, into) = j.heard_place().unwrap();
    assert_eq!(track, 0);
    assert!(
        (into - 0.25).abs() < 1e-9,
        "the sound came a quarter late: {into}"
    );
    tick(&mut j, &out, &s, 103.0);
    let (_, into) = j.heard_place().unwrap();
    assert!((into - 2.75).abs() < 1e-9, "{into}");
    assert!(j.pause(103.0));
    assert_eq!(j.heard_place(), None, "held");
}

#[test]
fn replanning_preserves_the_voice_and_clock_until_its_file_changes() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let before = two_songs();
    j.play(0.0, 100.0);
    tick(&mut j, &out, &before, 100.0);
    let mut after = before.clone();
    after.tracks[1].path = "new.flac".into();
    assert!(!j.replan(&before, &after));
    tick(&mut j, &out, &after, 101.0);
    assert_eq!(out.started().len(), 1);

    // Changing crossfade or track 1 while track 0 is playing keeps track 0 alive cleanly.
    let mut faded = after.clone();
    faded.crossfade = 2.0;
    faded.tracks[1].seconds = 15.0;
    assert!(!j.replan(&after, &faded));
    tick(&mut j, &out, &faded, 101.5);
    assert_eq!(out.started().len(), 1);

    // Swapping track 0 stops track 0 so the next tick starts the new song.
    let mut changed = faded.clone();
    changed.tracks.swap(0, 1);
    let clock = j.position(102.0);
    assert!(j.replan(&faded, &changed));
    assert_eq!(j.position(102.0), clock);
    tick(&mut j, &out, &changed, 102.1);
    assert_eq!(out.started().len(), 2);

    // Removing the currently playing track stops it; editing while stopped starts nothing.
    let mut removed = changed.clone();
    removed.tracks.remove(0);
    assert!(j.replan(&changed, &removed));
    j.stop();
    assert!(!j.replan(&removed, &before));
    tick(&mut j, &out, &before, 103.0);
    assert_eq!(out.started().len(), 2);
}

#[test]
fn replan_seeks_shifted_voice_and_stops_when_list_ends_before_position() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let before = Soundtrack {
        crossfade: 0.0,
        length: None,
        tracks: vec![
            Track {
                path: "a.flac".into(),
                title: String::new(),
                seconds: 5.0,
            },
            Track {
                path: "b.flac".into(),
                title: String::new(),
                seconds: 10.0,
            },
        ],
    };
    j.play(0.0, 100.0);
    tick(&mut j, &out, &before, 107.0);
    assert_eq!(out.started().len(), 1);
    assert!(out.started()[0].path.ends_with("b.flac"));

    // Removing the earlier song shifts b.flac earlier on the timeline: a live player seeks it.
    let mut after = before.clone();
    after.tracks.remove(0);
    assert!(j.replan(&before, &after));
    assert_eq!(out.seeks(), [7.0]);
    assert_eq!(out.stopped(), 0);
    assert!(j.playing());

    // Removing the last song while past the end stops the jukebox immediately.
    let empty = Soundtrack::default();
    assert!(j.replan(&after, &empty));
    assert!(!j.playing());
    assert_eq!(out.stopped(), 1);

    // On a fixed player that cannot seek, shifting starts the replacement at the same second.
    let fixed = FakeOut::fixed(0.0);
    let mut j = Jukebox::new(Arc::new(fixed.clone()));
    j.play(0.0, 100.0);
    tick(&mut j, &fixed, &before, 107.0);
    assert!(j.replan(&before, &after));
    assert_eq!(fixed.stopped(), 1);
    tick(&mut j, &fixed, &after, 107.0);
    assert_eq!(fixed.started().len(), 2);
    assert!(near(fixed.started()[1].play.from, 7.0));
}

#[test]
fn a_song_the_show_names_by_web_address_or_share_is_refused_and_never_played() {
    for path in [
        "http://example.invalid/song.mp3",
        r"\\host\share\song.mp3",
        "//host/share/song.mp3",
        r"\\.\pipe\song",
    ] {
        let out = FakeOut::new(0.0);
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = Soundtrack {
            crossfade: 0.0,
            length: None,
            tracks: vec![Track {
                path: path.into(),
                title: String::new(),
                seconds: 10.0,
            }],
        };
        j.play(0.0, 100.0);
        tick(&mut j, &out, &s, 100.0);
        assert!(out.started().is_empty(), "{path} must not reach the player");
        let why = j.trouble.clone().unwrap();
        assert!(why.contains(path), "{why}");
        assert!(why.contains("not a file on this computer"), "{why}");
        assert!(why.ends_with("so lumap did not play it."), "{why}");
    }
}

#[test]
fn a_late_speaker_makes_the_cues_wait_and_the_next_song_is_asked_for_that_much_earlier() {
    for late in [0.0, 0.034, 0.19, 0.4] {
        let out = FakeOut::new(0.1);
        let mut j = Jukebox::new(Arc::new(out.clone()));
        let s = two_songs();
        j.set_delay(late);
        j.play(0.0, 100.0);
        let (mut now, mut waited) = (100.0, 0.0);
        for ms in 0..9000 {
            now = 100.0 + f64::from(ms) / 1000.0;
            waited += tick(&mut j, &out, &s, now).unwrap_or(0.0);
            if out.started().len() == 2 {
                break;
            }
        }
        // The player's tenth and what the speaker adds, told to the cues.
        assert!((waited - 0.1 - late).abs() < 1e-6, "{late}: {waited}");
        let asked = j.position(now).unwrap();
        assert!((asked - (7.9 - late)).abs() < 0.002, "{late}: {asked}");
        // So the room hears it when the cues are at its place, 8 s in.
        let heard = j.position(now + 0.1 + late).unwrap();
        assert!((heard - 8.0).abs() < 0.002, "{late}: {heard}");
    }
}

#[test]
fn every_place_told_is_what_the_room_hears() {
    let out = FakeOut::new(0.1);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.set_delay(0.2);
    j.play(0.0, 100.0);
    tick(&mut j, &out, &s, 100.0);
    // Played for a tenth, still on its way to the room: the cues wait, no song is heard.
    assert!(near(tick(&mut j, &out, &s, 100.2).unwrap(), 0.3));
    assert_eq!(j.position(100.2), Some(0.0));
    assert_eq!(j.heard_place(), None);
    assert_eq!(tick(&mut j, &out, &s, 102.0), None, "told once");
    // The player is at 1.9 s; the room hears what it played 0.2 s ago.
    assert!(near(j.position(102.0).unwrap(), 1.7));
    assert!(near(j.last_position().unwrap(), 1.7));
    assert!(near(j.heard_place().unwrap().1, 1.7));
    assert!(near(j.authoritative_position().unwrap(), 1.7));
    assert!(near(j.heard_past_last_tick().unwrap(), 0.0));
    // A scrub is heard there as late as a new song is.
    out.set_now(103.0);
    assert!(j.seek(5.0, 103.0));
    assert_eq!(out.seeks(), [5.0], "none of the song is skipped");
    assert!(near(tick(&mut j, &out, &s, 103.5).unwrap(), 0.3));
}

#[test]
fn a_projector_slower_than_the_sound_makes_the_cues_run_ahead() {
    let out = FakeOut::new(0.05);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.set_delay(-0.1);
    j.play(0.0, 100.0);
    tick(&mut j, &out, &s, 100.0);
    assert_eq!(out.started()[0].play.from, 0.0);
    // The player is at 0.15 s; the picture made now is seen when it is at 0.25 s.
    assert!(near(tick(&mut j, &out, &s, 100.2).unwrap(), -0.05));
    assert!(near(j.position(100.2).unwrap(), 0.25));
    // Joined midway, the song starts from what the picture seen now belongs to.
    j.play(5.0, 200.0);
    tick(&mut j, &out, &s, 200.0);
    assert!(near(out.started()[1].play.from, 4.9));
}

#[test]
fn a_delay_changed_while_a_song_plays_is_taken_up_whole_and_once() {
    let out = FakeOut::new(0.0);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = one_song();
    j.play(0.0, 0.0);
    tick(&mut j, &out, &s, 0.0);
    assert_eq!(tick(&mut j, &out, &s, 2.0), None);
    // Far less than the drift that is followed, and still heard to the letter.
    j.set_delay(0.01);
    assert!(near(tick(&mut j, &out, &s, 2.1).unwrap(), 0.01));
    assert_eq!(tick(&mut j, &out, &s, 2.2), None);
    assert!(near(j.position(2.2).unwrap(), 2.19));
    // Changed while the music is held: taken up when it plays on.
    out.set_now(3.0);
    assert!(j.pause(3.0));
    j.set_delay(0.31);
    assert_eq!(tick(&mut j, &out, &s, 4.0), None);
    out.set_now(5.0);
    assert!(j.resume(5.0));
    assert!(near(tick(&mut j, &out, &s, 5.1).unwrap(), 0.3));
    // Not-a-number is no delay, and more than half a second is half a second.
    j.set_delay(f64::NAN);
    assert_eq!(j.delay(), 0.0);
    j.set_delay(9.0);
    assert_eq!(j.delay(), 0.5);
}

#[test]
fn the_song_coming_in_is_not_the_one_heard_until_the_room_hears_it() {
    let out = FakeOut::new(0.1);
    let mut j = Jukebox::new(Arc::new(out.clone()));
    let s = two_songs();
    j.set_delay(0.2);
    j.play(0.0, 100.0);
    tick(&mut j, &out, &s, 100.0);
    assert!(near(tick(&mut j, &out, &s, 100.2).unwrap(), 0.3));
    assert_eq!(
        j.authoritative_position(),
        None,
        "played, but still on its way to the room"
    );
    // The second song, due at 8 s, is played 0.2 s before the room hears it.
    tick(&mut j, &out, &s, 108.01);
    assert_eq!(out.started().len(), 2);
    tick(&mut j, &out, &s, 108.2);
    let (track, into) = j.heard_place().unwrap();
    assert!(track == 0 && near(into, 7.9), "{track}: {into}");
    tick(&mut j, &out, &s, 108.4);
    let (track, into) = j.heard_place().unwrap();
    assert!(track == 1 && near(into, 0.1), "{track}: {into}");
}
