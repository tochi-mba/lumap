//! Taps choose which heard beat is the one, and leave the heard beats alone.

use super::super::SongBeat;

/// Two minutes at 120 BPM that drift a little, four beats to the bar, the first bar on beat 0.
fn song() -> SongBeat {
    let mut beats = Vec::new();
    let mut t = 0.25;
    for i in 0..240_u32 {
        beats.push(t);
        t += 0.5 + 0.004 * f64::from(i % 5);
    }
    let bars: Vec<f64> = beats.iter().step_by(4).copied().collect();
    SongBeat {
        path: "a.flac".into(),
        bpm: 120.0,
        energy: vec![0.5; bars.len()],
        bars,
        beats,
        per_bar: 4,
        sure: Some(0.3),
        ..SongBeat::default()
    }
}

/// Which beat the first bar is on.
fn one(s: &SongBeat) -> usize {
    s.beats.iter().position(|b| *b == s.bars[0]).unwrap()
}

/// Taps a little late, as people are, on every `every`th beat from beat `from`.
fn taps(s: &SongBeat, from: usize, every: usize, count: usize) -> Vec<f64> {
    (0..count)
        .map(|k| s.beats[from + k * every] + 0.04 + 0.03 * (k % 2) as f64)
        .collect()
}

#[test]
fn one_press_makes_the_nearest_heard_beat_the_one() {
    let s = song();
    let moved = s.fit_taps(&[s.beats[41] + 0.09]);
    assert_eq!(one(&moved), 1);
    assert_eq!(moved.beats, s.beats, "the beats heard are kept");
    assert_eq!((moved.bpm, moved.per_bar), (120.0, 4));
    assert!(moved.bars.iter().all(|b| s.beats.contains(b)));
    assert_eq!(moved.sure, None, "it was put right by hand");
    // Before the first beat heard, the beats are counted on evenly.
    assert_eq!(one(&s.fit_taps(&[0.0])), 0);
    let mut late = s.clone();
    late.beats.drain(..8);
    late.bars.drain(..2);
    late.energy.drain(..2);
    assert_eq!(one(&late.fit_taps(&[s.beats[3]])), 3);
}

#[test]
fn tapping_along_counts_from_the_first_tap_and_one_bad_tap_does_no_harm() {
    let s = song();
    let along = s.fit_taps(&taps(&s, 22, 1, 4));
    assert_eq!(one(&along), 2);
    assert_eq!(along.beats, s.beats);
    // The first tap is nearly a beat late; the others say what was meant.
    let mut bad = taps(&s, 22, 1, 7);
    bad[0] = s.beats[22] + 0.28;
    assert_eq!(one(&s.fit_taps(&bad)), 2);
    // Once a bar: each tap is a one.
    let bars = s.fit_taps(&taps(&s, 9, 4, 3));
    assert_eq!((one(&bars), bars.bpm), (1, 120.0));
    // Two presses far from a beat or a bar apart: the last is what was meant.
    let twice = [s.beats[8] + 0.02, s.beats[11] + 0.02];
    assert_eq!(one(&s.fit_taps(&twice)), 3);
}

#[test]
fn half_the_tempo_or_another_one_is_believed_after_four_taps() {
    let s = song();
    let half = s.fit_taps(&taps(&s, 8, 2, 5));
    assert_eq!(half.bpm, 60.0);
    assert!(half.beats.iter().all(|b| s.beats.contains(b)));
    assert!(half.bars.iter().any(|b| (b - s.beats[8]).abs() < 1e-9));
    // Three taps like that change no tempo.
    assert_eq!(s.fit_taps(&taps(&s, 8, 2, 3)).bpm, 120.0);
    // Three beats where two were heard: a tempo of its own.
    let other: Vec<f64> = (0..8).map(|k| 10.0 + f64::from(k) / 3.0).collect();
    assert!((s.fit_taps(&other).bpm - 180.0).abs() < 1e-6);
}

#[test]
fn a_song_without_a_beat_takes_the_tempo_of_four_taps() {
    let quiet = SongBeat {
        path: "q.flac".into(),
        bars: (0..20).map(|i| f64::from(i) * 2.5).collect(),
        energy: vec![0.4; 20],
        ..SongBeat::default()
    };
    let four = [10.0, 10.6, 11.2, 11.8];
    assert_eq!(quiet.fit_taps(&four[..3]), quiet);
    let tapped = quiet.fit_taps(&four);
    assert!((tapped.bpm - 100.0).abs() < 1e-6);
    assert!(tapped.bars.iter().any(|b| (b - 10.0).abs() < 1e-6));
}

#[test]
fn taps_that_are_no_times_change_nothing() {
    let s = song();
    for bad in [vec![], vec![f64::NAN], vec![3.0, 3.0], vec![4.0, 2.0]] {
        assert_eq!(s.fit_taps(&bad), s, "{bad:?}");
    }
}
