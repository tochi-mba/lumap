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
        ..Default::default()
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
        ..Default::default()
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
        ..Default::default()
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
        ..Default::default()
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
        ..Default::default()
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
        ..Default::default()
    };
    assert!(!beatless.has_clear_beat());
    assert_eq!(beatless.scaled(2.0), beatless);
    let tapped = beatless.at_bpm_anchored(120.0, Some(2.5));
    assert_eq!(tapped.bpm, 120.0);
    assert!(tapped.bars.len() >= 5);
    assert!(tapped.bars.iter().any(|b| near(*b, 2.5)));
}

/// 8 beats heard half a second apart, a bar on every fourth, as sure as 0.8.
fn kept() -> SongBeat {
    SongBeat {
        path: "k.flac".into(),
        bpm: 120.0,
        bars: vec![0.0, 2.0],
        energy: vec![0.3, 0.8],
        beats: (0..8).map(|i| f64::from(i) * 0.5).collect(),
        per_bar: 4,
        sure: Some(0.8),
        ..SongBeat::default()
    }
}

/// A song that slows down after its first bar: beats 0.5 s apart, then 0.52 s.
fn drifting() -> SongBeat {
    SongBeat {
        path: "d.flac".into(),
        bpm: 120.0,
        bars: vec![0.0, 2.0, 4.08],
        energy: vec![0.2, 0.6, 1.0],
        beats: vec![0.0, 0.5, 1.0, 1.5, 2.0, 2.52, 3.04, 3.56, 4.08],
        per_bar: 4,
        sure: Some(0.7),
        ..SongBeat::default()
    }
}

#[test]
fn beats_metre_and_sure_are_kept_and_an_older_file_still_loads() {
    let old = "path = \"a.flac\"\nbpm = 120.0\nbars = [0.5, 2.5]\nenergy = [0.2, 0.6]\n";
    let read: SongBeat = toml::from_str(old).unwrap();
    assert!(read.beats.is_empty() && read.per_bar == 0 && read.sure.is_none());
    assert_eq!(read.bars, vec![0.5, 2.5]);
    let plain = toml::to_string(&beat()).unwrap();
    assert!(
        !plain.contains("beats") && !plain.contains("per_bar") && !plain.contains("sure"),
        "nothing kept, nothing written: {plain}"
    );
    let text = toml::to_string(&kept()).unwrap();
    assert!(
        text.contains("per_bar = 4") && text.contains("sure = 0.8"),
        "{text}"
    );
    assert_eq!(toml::from_str::<SongBeat>(&text).unwrap(), kept());
}

#[test]
fn the_kept_metre_counts_the_bar_and_the_nearest_heard_beat_is_found() {
    // Bars two seconds apart at 120 are four beats, unless the bar was heard in three.
    let spaced_in_four = SongBeat {
        bars: vec![0.0, 2.0, 4.0],
        per_bar: 3,
        ..beat()
    };
    assert_eq!(spaced_in_four.beats_per_bar(), 3);
    let odd = SongBeat {
        per_bar: 7,
        ..spaced_in_four.clone()
    };
    assert_eq!(
        odd.beats_per_bar(),
        4,
        "not a metre lumap hears: told from the bars"
    );
    let beatless = SongBeat {
        bpm: 0.0,
        ..spaced_in_four
    };
    assert_eq!(beatless.beats_per_bar(), 4);
    let k = kept();
    assert_eq!(k.beat_near(0.74), Some(1));
    assert_eq!(k.beat_near(0.75), Some(1), "the earlier of two as near");
    assert_eq!(k.beat_near(-3.0), Some(0));
    assert_eq!(k.beat_near(9.0), Some(7));
    assert_eq!(k.beat_near(f64::NAN), None);
    assert_eq!(beat().beat_near(1.0), None, "no beats kept");
}

#[test]
fn halving_and_doubling_keep_the_bars_on_heard_beats() {
    let fast = kept().scaled(2.0);
    assert_eq!(fast.bpm, 240.0);
    let quarters: Vec<f64> = (0..15).map(|i| f64::from(i) * 0.25).collect();
    assert_eq!(fast.beats, quarters, "a beat half way between every two");
    assert_eq!(fast.bars, vec![0.0, 1.0, 2.0, 3.0]);
    assert_eq!(fast.energy, vec![0.3, 0.3, 0.8, 0.8]);
    assert_eq!((fast.per_bar, fast.sure), (4, None), "put right by hand");
    let back = SongBeat {
        sure: None,
        ..kept()
    };
    assert_eq!(fast.scaled(0.5), back, "there and back");
    let slow = kept().scaled(0.5);
    assert_eq!(slow.bpm, 60.0);
    assert_eq!(slow.beats, vec![0.0, 1.0, 2.0, 3.0]);
    assert_eq!(slow.bars, vec![0.0]);
    assert_eq!(
        slow.energy,
        vec![0.8],
        "the louder of the two bars it joins"
    );
    let longer = SongBeat {
        beats: (0..12).map(|i| f64::from(i) * 0.5).collect(),
        ..kept()
    };
    let joined = longer.scaled(0.5);
    assert_eq!(joined.bars, vec![0.0, 4.0]);
    assert_eq!(
        joined.energy,
        vec![0.8, 0.8],
        "past the last heard bar, as loud as it"
    );
    // A waltz whose odd bars are the strong ones: halving keeps the beats of those bars.
    let waltz = SongBeat {
        bars: vec![0.0, 1.5, 3.0, 4.5],
        energy: vec![0.1, 0.9, 0.1, 0.9],
        beats: (0..12).map(|i| f64::from(i) * 0.5).collect(),
        per_bar: 3,
        ..kept()
    };
    let halved = waltz.scaled(0.5);
    assert_eq!(halved.beats, vec![0.5, 1.5, 2.5, 3.5, 4.5, 5.5]);
    assert_eq!(halved.bars, vec![1.5, 4.5]);
    assert_eq!(halved.energy, vec![0.9, 0.9]);
}

#[test]
fn a_tapped_tempo_lands_on_the_heard_beats_of_a_song_that_drifts() {
    let d = drifting();
    // A tap a little slow: every beat laid lands on a heard one, so nothing piles up.
    let tapped = d.at_bpm(118.0);
    assert_eq!(tapped.bpm, 118.0);
    assert_eq!(tapped.beats, d.beats);
    assert_eq!(tapped.bars, vec![0.0, 2.0, 4.08], "not 0, 2.03, 4.07");
    assert_eq!(tapped.energy, vec![0.2, 0.6, 1.0]);
    assert_eq!((tapped.per_bar, tapped.sure), (4, None));
    // Half the tempo: every other heard beat.
    let half = d.at_bpm(60.0);
    assert_eq!(half.beats, vec![0.0, 1.0, 2.0, 3.04, 4.08]);
    assert_eq!(half.bars, vec![0.0, 4.08]);
    assert_eq!(half.energy, vec![0.2, 1.0]);
    // Tapped from a bar that starts at 2.52: laid both ways from there.
    let anchored = d.at_bpm_anchored(118.0, Some(2.52));
    assert_eq!(anchored.beats, d.beats);
    assert_eq!(anchored.bars, vec![0.5, 2.52]);
    assert_eq!(anchored.energy, vec![0.2, 0.6]);
}

#[test]
fn the_one_moves_along_heard_beats_and_the_metre_regroups_them() {
    let d = drifting();
    let later = d.shift_bars(1);
    assert_eq!(later.bars, vec![0.5, 2.52]);
    assert_eq!(later.energy, vec![0.2, 0.6]);
    assert_eq!(later.beats, d.beats, "the beats stay where they were heard");
    assert_eq!(d.shift_bars(-1).bars, vec![1.5, 3.56]);
    let untold = SongBeat {
        per_bar: 0,
        ..drifting()
    };
    let moved = untold.shift_bars(1);
    assert_eq!(moved.bars, vec![0.5, 2.52], "four, told from the bars");
    assert_eq!(moved.per_bar, 0);
    // A click near a heard beat makes that beat the one.
    let here = d.bar_starts_at(3.1);
    assert_eq!(here.bars, vec![1.0, 3.04]);
    assert_eq!(here.energy, vec![0.2, 0.6]);
    // A click between heard beats moves the whole grid there.
    let between = d.bar_starts_at(2.26);
    assert!(between.bars.iter().any(|b| near(*b, 2.26)), "{between:?}");
    assert_eq!(between.beats.len(), 9);
    assert!(near(between.beats[0], 0.26), "{between:?}");
    // Three beats to the bar, on the heard beats, the first bar keeping its one.
    let waltz = d.with_metre(3);
    assert_eq!(waltz.bars, vec![0.0, 1.5, 3.04]);
    assert_eq!(waltz.energy, vec![0.2, 0.2, 0.6]);
    assert_eq!((waltz.per_bar, waltz.beats_per_bar()), (3, 3));
    assert_eq!(d.with_metre(4), d, "already in four");
}

#[test]
fn the_kept_beats_and_metre_are_part_of_the_music_and_go_to_the_score() {
    let st = two_songs();
    let mut bm = Beatmap::default();
    bm.set(beat());
    let plain = bm.fingerprint(&st);
    bm.set(SongBeat {
        per_bar: 4,
        ..beat()
    });
    let metre = bm.fingerprint(&st);
    assert_ne!(plain, metre, "the metre changed");
    bm.set(SongBeat {
        per_bar: 4,
        beats: vec![0.5, 1.0],
        ..beat()
    });
    assert_ne!(metre, bm.fingerprint(&st), "the beats changed");
    bm.set(SongBeat {
        sure: Some(0.3),
        ..beat()
    });
    assert_eq!(
        plain,
        bm.fingerprint(&st),
        "how sure listening was is not the music"
    );
    bm.set(SongBeat {
        per_bar: 3,
        ..beat()
    });
    assert_eq!(bm.score(&st).songs[0].per_bar, 3);
}

/// A beat from a damaged file: two bars a hundred thousand million seconds apart.
fn far_apart() -> SongBeat {
    SongBeat {
        path: "far.flac".into(),
        bpm: 120.0,
        bars: vec![0.0, 1e12],
        energy: vec![0.5, 0.5],
        ..Default::default()
    }
}

#[test]
fn bars_from_a_damaged_file_are_laid_at_most_max_laid_times() {
    let laid = far_apart().at_bpm(120.0);
    assert_eq!(laid.bars.len(), MAX_LAID);
    let metre = far_apart().with_metre(3);
    assert_eq!(metre.bars.len(), MAX_LAID);
    // A span that is not a number lays one bar, as an empty span does.
    assert_eq!(bar_count(f64::NAN, 2.0), 1);
    assert_eq!(bar_count(-4.0, 2.0), 1);
    assert_eq!(bar_count(4.0, 2.0), 3);
}

#[test]
fn bar_starts_here_takes_whole_bars_off_at_once() {
    // The median bar is a tenth of a second; the last bar is a hundred thousand million
    // seconds on. One bar at a time, this never ended.
    let damaged = SongBeat {
        bars: vec![0.0, 0.1, 0.2, 1e12],
        energy: vec![0.5; 4],
        ..far_apart()
    };
    let moved = damaged.bar_starts_at(5e11);
    assert!(moved.bars.iter().all(|b| b.is_finite()));
    let small = SongBeat {
        bars: vec![0.0, 0.1, 0.2, 10.0],
        energy: vec![0.5; 4],
        ..far_apart()
    };
    // 4.07 s after the bar at 0.2: forty whole bars off, then 0.07 is nearer the next start.
    let up = small.bar_starts_at(4.27);
    assert!(near(up.bars[2], 0.17), "{:?}", up.bars);
    // 3.97 s before the bar at 10: thirty-nine bars off, then -0.07 is nearer the one before.
    let down = small.bar_starts_at(6.03);
    assert!(near(down.bars[2], 0.23), "{:?}", down.bars);
}

fn with_parts() -> SongBeat {
    use crate::song_parts::PartKind;
    let part = |from: f64, to: f64, group: u16, kind: PartKind| SongPart {
        from,
        to,
        group,
        kind,
        sure: 0.9,
    };
    SongBeat {
        loudness: Some(-9.5),
        parts: vec![
            part(0.0, 2.0, 0, PartKind::Start),
            part(2.0, 4.0, 1, PartKind::Big),
        ],
        ..kept()
    }
}

#[test]
fn the_parts_are_kept_and_an_older_file_opens_without_them() {
    let text = toml::to_string(&with_parts()).unwrap();
    assert!(text.contains("kind = \"big\"") && text.contains("loudness = -9.5"));
    assert_eq!(toml::from_str::<SongBeat>(&text).unwrap(), with_parts());
    // A song saved before lumap kept its parts has none, and is written as it was.
    let old = toml::to_string(&kept()).unwrap();
    assert!(!old.contains("parts") && !old.contains("loudness"));
    let read: SongBeat = toml::from_str(&old).unwrap();
    assert!(read.parts.is_empty() && read.loudness.is_none());
}

#[test]
fn a_tempo_put_right_by_hand_leaves_the_parts_where_they_are() {
    let song = with_parts();
    for changed in [
        song.scaled(2.0),
        song.scaled(0.5),
        song.at_bpm(60.0),
        song.shift_bars(1),
        song.with_metre(3),
    ] {
        assert_ne!(changed.bars, song.bars);
        assert_eq!(changed.parts, song.parts);
        assert_eq!(changed.loudness, song.loudness);
    }
}

#[test]
fn the_parts_go_to_the_score_and_changing_them_makes_the_show_out_of_date() {
    let st = two_songs();
    let mut bm = Beatmap::default();
    let path = st.tracks[0].path.clone();
    let plain = SongBeat {
        path: path.clone(),
        ..kept()
    };
    bm.set(plain);
    let before = bm.fingerprint(&st);
    assert!(bm.score(&st).songs[0].parts.is_empty());
    let mut song = SongBeat {
        path,
        ..with_parts()
    };
    bm.set(song.clone());
    let heard = bm.fingerprint(&st);
    assert_ne!(before, heard);
    let on = &bm.score(&st).songs[0];
    assert_eq!((on.parts.len(), on.loudness), (2, Some(-9.5)));
    assert_eq!(on.parts[1].from, on.start + 2.0);
    song.parts[1].from = 1.5;
    song.parts[0].to = 1.5;
    bm.set(song);
    assert_ne!(heard, bm.fingerprint(&st), "a cut was moved");
}
