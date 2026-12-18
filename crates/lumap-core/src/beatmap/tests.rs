//! Tests of the kept beat: tempo edits, tapping, the score it gives and the fingerprint.

use super::*;
use crate::soundtrack::Track;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn beat() -> SongBeat {
    SongBeat {
        path: "a.flac".into(),
        bpm: 120.0,
        bars: vec![0.5, 2.5, 4.5],
        energy: vec![0.2, 0.6, 1.0],
    }
}

fn two_songs() -> Soundtrack {
    let track = |path: &str, seconds: f64| Track {
        path: path.into(),
        title: String::new(),
        seconds,
    };
    Soundtrack {
        crossfade: 2.0,
        length: None,
        tracks: vec![track("a.flac", 10.0), track("b.flac", 8.0)],
    }
}

#[test]
fn a_song_is_as_loud_as_the_bar_it_is_in() {
    let b = beat();
    assert_eq!(b.energy_at(0.0), 0.0, "before the first bar");
    assert_eq!(b.energy_at(0.5), 0.2);
    assert_eq!(b.energy_at(3.0), 0.6);
    assert_eq!(b.energy_at(100.0), 1.0);
    assert_eq!(SongBeat::default().energy_at(1.0), 0.0);
}

#[test]
fn halving_and_doubling_the_tempo_join_and_split_bars() {
    let b = beat();
    let fast = b.scaled(2.0);
    assert_eq!(fast.bpm, 240.0);
    assert_eq!(fast.bars, vec![0.5, 1.5, 2.5, 3.5, 4.5, 5.5]);
    assert_eq!(fast.energy, vec![0.2, 0.2, 0.6, 0.6, 1.0, 1.0]);
    assert_eq!(fast.path, "a.flac");
    let slow = b.scaled(0.5);
    assert_eq!(slow.bpm, 60.0);
    assert_eq!(slow.bars, vec![0.5, 4.5]);
    assert_eq!(slow.energy, vec![0.6, 1.0], "the louder of each pair");
    assert_eq!(fast.scaled(0.5), b, "there and back");
    // Too fast, too slow, or neither half nor double: nothing changes.
    assert_eq!(fast.scaled(2.0), fast, "480 is too fast");
    assert_eq!(b.scaled(1.5), b);
    let crawl = SongBeat {
        bpm: 40.0,
        ..beat()
    };
    assert_eq!(crawl.scaled(0.5), crawl, "20 is too slow");
}

#[test]
fn a_tapped_tempo_lays_the_bars_out_evenly_and_keeps_the_loudness() {
    let b = beat();
    let at = b.at_bpm(96.0);
    assert_eq!(at.bpm, 96.0);
    assert_eq!(at.bars, vec![0.5, 3.0]);
    assert_eq!(at.energy, vec![0.2, 0.6]);
    let at = b.at_bpm(60.0);
    assert_eq!(at.bars, vec![0.5, 4.5]);
    assert_eq!(at.energy, vec![0.2, 1.0]);
    assert_eq!(b.at_bpm(f64::NAN), b);
    assert_eq!(b.at_bpm(500.0), b);
    let empty = SongBeat::default().at_bpm(100.0);
    assert_eq!((empty.bars, empty.energy), (vec![0.0], vec![0.0]));
}

#[test]
fn taps_give_the_tempo_of_their_newest_run() {
    assert_eq!(tapped_bpm(&[]), None);
    assert_eq!(tapped_bpm(&[1.0]), None);
    assert_eq!(tapped_bpm(&[10.0, 10.5, 11.0, 11.5]), Some(120.0));
    // A pause of more than two seconds starts a new count.
    let bpm = tapped_bpm(&[0.0, 0.5, 5.0, 5.6, 6.2]).unwrap();
    assert!(near(bpm, 100.0), "{bpm}");
    assert_eq!(
        tapped_bpm(&[0.0, 0.5, 5.0]),
        None,
        "one tap of the new count"
    );
    // Only the last eight count.
    let mut taps = vec![0.0, 0.4, 0.8];
    taps.extend((0..8).map(|i| 1.3 + f64::from(i) * 0.5));
    let bpm = tapped_bpm(&taps).unwrap();
    assert!(near(bpm, 120.0), "{bpm}");
    // Taps that make no sense as a tempo give none.
    assert_eq!(tapped_bpm(&[0.0, 0.1]), None, "600 is too fast");
    assert_eq!(tapped_bpm(&[3.0, 3.0]), None, "two taps at once");
}

#[test]
fn what_was_heard_gives_the_score_of_the_whole_music() {
    let st = two_songs();
    let mut bm = Beatmap::default();
    assert!(bm.is_empty() && !bm.covers(&st));
    bm.set(SongBeat {
        path: "b.flac".into(),
        bpm: 120.0,
        bars: vec![0.0, 2.0, 4.0, 6.0],
        energy: vec![1.0; 4],
    });
    assert!(!bm.is_empty() && !bm.covers(&st), "a is not heard yet");
    // A song nobody heard has no bars.
    let score = bm.score(&st);
    assert!(score.songs[0].bars.is_empty() && score.songs[0].bpm == 0.0);
    bm.set(SongBeat {
        path: "a.flac".into(),
        bpm: 120.0,
        bars: vec![0.0, 2.0, 4.0, 6.0, 8.0],
        energy: vec![0.1, 0.2, 0.3, 0.4, 0.5],
    });
    assert!(bm.covers(&st));
    assert!(!bm.covers(&Soundtrack::default()));
    let score = bm.score(&st);
    assert_eq!(score.songs.len(), 2);
    assert_eq!((score.songs[0].start, score.songs[0].end), (0.0, 8.0));
    assert_eq!(score.songs[0].bars, vec![0.0, 2.0, 4.0, 6.0]);
    assert_eq!(score.songs[0].energy, vec![0.1, 0.2, 0.3, 0.4]);
    assert_eq!((score.songs[1].start, score.songs[1].end), (8.0, 16.0));
    assert_eq!(score.songs[1].bars, vec![8.0, 10.0, 12.0, 14.0]);
    assert_eq!(score.songs[1].bpm, 120.0);
    // A cut music is scored whole, as the show maker hears it.
    let mut cut = st.clone();
    cut.length = Some(12.0);
    assert_eq!(bm.score(&cut), score);
    // Hearing a song again replaces what was kept; songs that left the music are forgotten.
    bm.set(SongBeat {
        bpm: 60.0,
        ..bm.song("a.flac").unwrap().clone()
    });
    assert_eq!(bm.songs.len(), 2);
    assert_eq!(bm.song("a.flac").unwrap().bpm, 60.0);
    let mut only_b = st.clone();
    only_b.tracks.remove(0);
    bm.retain_songs_of(&only_b);
    assert_eq!(bm.songs.len(), 1);
    assert!(bm.song("a.flac").is_none());
}

#[test]
fn a_made_show_is_out_of_date_once_its_music_or_tempo_changes() {
    let mut st = two_songs();
    let mut bm = Beatmap::default();
    bm.set(beat());
    assert!(!bm.stale(&st), "no show was made");
    let print = bm.fingerprint(&st);
    assert_eq!(print.len(), 16);
    assert_eq!(print, bm.fingerprint(&st), "the same every time");
    bm.made_from = Some(print.clone());
    assert!(!bm.stale(&st));
    st.crossfade = 3.0;
    assert!(bm.stale(&st), "the crossfade changed");
    st.crossfade = 2.0;
    assert!(!bm.stale(&st));
    st.tracks.swap(0, 1);
    assert!(bm.stale(&st), "the order changed");
    st.tracks.swap(0, 1);
    st.length = Some(9.0);
    assert!(!bm.stale(&st), "the cut is the made show's own");
    bm.set(beat().scaled(2.0));
    assert!(bm.stale(&st), "the tempo changed");
    bm.set(beat());
    bm.keep_surfaces = true;
    assert!(bm.stale(&st), "the surfaces are kept now");
    bm.keep_surfaces = false;
    assert!(!bm.stale(&st));
}

#[test]
fn the_kept_beat_goes_to_the_project_file_and_back() {
    let mut bm = Beatmap::default();
    bm.set(beat());
    bm.keep_surfaces = true;
    bm.made_from = Some("00ff00ff00ff00ff".into());
    let mut project = crate::project::demo_project();
    project.beatmap = bm.clone();
    let text = project.to_toml().unwrap();
    assert!(text.contains("[beatmap]"), "{text}");
    let back = crate::project::Project::from_toml(&text).unwrap();
    assert_eq!(back.beatmap, bm);
    // Nothing kept: nothing written, and an older file without it reads as empty.
    let plain = crate::project::demo_project().to_toml().unwrap();
    assert!(!plain.contains("beatmap"));
    assert!(crate::project::Project::from_toml(&plain)
        .unwrap()
        .beatmap
        .is_empty());
}

#[test]
fn waltz_metre_downbeat_shift_and_beatless_tap_work() {
    // 3/4 waltz at 120 BPM has 1.5s bars; doubling and tapping preserve 3/4.
    let waltz = SongBeat {
        path: "waltz.flac".into(),
        bpm: 120.0,
        bars: vec![0.2, 1.7, 3.2, 4.7],
        energy: vec![0.3, 0.7, 0.5, 0.9],
    };
    assert_eq!(waltz.beats_per_bar(), 3);
    let doubled = waltz.scaled(2.0);
    assert_eq!(doubled.bpm, 240.0);
    assert!(near(doubled.bars[1], 0.95));
    let tapped_waltz = waltz.at_bpm(90.0);
    assert!(near(tapped_waltz.bars[1] - tapped_waltz.bars[0], 2.0));
    assert_eq!(tapped_waltz.beats_per_bar(), 3);

    // Switching metre between 3/4 and 4/4 keeps tempo and resamples energy.
    let four_four = waltz.with_metre(4);
    assert_eq!(four_four.bpm, 120.0);
    assert_eq!(four_four.beats_per_bar(), 4);
    assert!(near(four_four.bars[1] - four_four.bars[0], 2.0));

    // Halving prefers the stronger bar parity when odd bars hold the drops.
    let odd_drop = SongBeat {
        path: "drop.flac".into(),
        bpm: 160.0,
        bars: vec![0.0, 1.5, 3.0, 4.5, 6.0],
        energy: vec![0.1, 0.95, 0.15, 0.9, 0.1],
    };
    let halved = odd_drop.scaled(0.5);
    assert_eq!(halved.bpm, 80.0);
    assert_eq!(halved.bars, vec![1.5, 4.5]);

    // Shifting bar start moves "one" by whole beats or snaps to a tap point.
    let shifted = beat().shift_bars(1);
    assert!(near(shifted.bars[0], 1.0));
    let snapped = beat().bar_starts_at(2.75);
    assert!(snapped.bars.iter().any(|b| near(*b, 2.75)));

    // Beatless song with loudness windows supports tapping BPM across its full length.
    let beatless = SongBeat {
        path: "ambient.flac".into(),
        bpm: 0.0,
        bars: vec![0.0, 2.5, 5.0, 7.5, 10.0],
        energy: vec![0.1, 0.3, 0.9, 0.6, 0.2],
    };
    assert!(!beatless.has_clear_beat());
    assert_eq!(beatless.scaled(2.0), beatless);
    let tapped = beatless.at_bpm_anchored(120.0, Some(2.5));
    assert_eq!(tapped.bpm, 120.0);
    assert!(tapped.bars.len() >= 5);
    assert!(tapped.bars.iter().any(|b| near(*b, 2.5)));
}
