//! Tests of a made show that follows the parts of its songs.

use super::super::{build, moments as all_moments};
use super::*;
use crate::cues::start_times;
use crate::project::demo_project;
use crate::song_parts::SongPart;

/// A song at 120 (bars of two seconds) starting at `start`, made of parts of so many bars.
fn song(start: f64, parts: &[(usize, u16, PartKind, f64)]) -> Song {
    let mut out = Song {
        start,
        bpm: 120.0,
        per_bar: 4,
        ..Song::default()
    };
    for &(bars, group, kind, energy) in parts {
        let from = start + out.bars.len() as f64 * 2.0;
        for k in 0..bars {
            out.bars.push(from + k as f64 * 2.0);
            out.energy.push(energy);
        }
        out.parts.push(SongPart {
            from,
            to: from + bars as f64 * 2.0,
            group,
            kind,
            sure: 1.0,
        });
    }
    out.end = start + out.bars.len() as f64 * 2.0;
    out
}

fn known() -> Song {
    use PartKind::{Big, Break, End, Rising, Start};
    song(
        0.0,
        &[
            (8, 0, Start, 0.1),
            (8, 1, Rising, 0.4),
            (16, 2, Big, 1.0),
            (8, 0, Break, 0.1),
            (8, 1, Rising, 0.4),
            (16, 2, Big, 1.0),
            (8, 0, End, 0.1),
        ],
    )
}

fn scenes(score: &Score, seconds: f64) -> Vec<Moment> {
    let mut all = all_moments(score, seconds);
    all.retain(|m| matches!(m.what, What::Scene(_)));
    all
}

#[test]
fn the_wall_changes_when_the_song_does_and_only_then() {
    let mut p = demo_project();
    let score = Score {
        songs: vec![known()],
    };
    build(&mut p, 144.0, Some(&score)).unwrap();
    let starts = start_times(&p.cues);
    let scenes: Vec<(f64, &str)> = p
        .cues
        .iter()
        .zip(&starts)
        .filter(|(c, _)| !c.is_hit() && c.name != "Dark")
        .map(|(c, t)| (*t, c.name.as_str()))
        .collect();
    let at: Vec<f64> = scenes.iter().map(|s| s.0.round()).collect();
    assert_eq!(
        at,
        vec![0.0, 16.0, 32.0, 64.0, 80.0, 96.0, 128.0],
        "{scenes:?}"
    );
    // The big part comes back, and its scene with it; the rise before it as well.
    assert_eq!(scenes[2].1, scenes[5].1);
    assert_eq!(scenes[1].1, scenes[4].1);
    assert_ne!(scenes[1].1, scenes[2].1);
    assert_ne!(scenes[3].1, scenes[2].1);
    assert_eq!(scenes[0].1, "First light");
    // Light on every bar of the big part but its first, and on the second half of the rise.
    let hits = |from: f64, to: f64| {
        p.cues
            .iter()
            .zip(&starts)
            .filter(|(c, t)| c.name == "Hit" && **t >= from - 1e-6 && **t < to - 1e-6)
            .count()
    };
    assert_eq!(hits(0.0, 16.0), 0, "nothing flashes in the quiet start");
    assert_eq!((hits(16.0, 24.0), hits(24.0, 32.0)), (0, 4));
    assert_eq!(hits(32.0, 64.0), 15);
    assert_eq!(hits(64.0, 80.0), 0, "nor in the break");
}

#[test]
fn a_song_that_never_changes_gets_a_slow_new_look_about_once_a_minute() {
    let even = song(0.0, &[(120, 0, PartKind::Steady, 0.9)]);
    let score = Score { songs: vec![even] };
    let at: Vec<f64> = scenes(&score, 240.0).iter().map(|m| m.at).collect();
    assert_eq!(at, vec![0.0, 64.0, 128.0, 192.0]);
    assert!(
        all_moments(&score, 240.0)
            .iter()
            .all(|m| m.what != What::Hit),
        "no hits in a song with no big part"
    );
    // Not for the last few seconds of a part.
    let short = song(0.0, &[(38, 0, PartKind::Steady, 0.9)]);
    let score = Score { songs: vec![short] };
    assert_eq!(scenes(&score, 76.0).len(), 1);
}

#[test]
fn a_gentle_song_among_loud_ones_stays_gentle() {
    let loud = Song {
        loudness: Some(-8.0),
        ..known()
    };
    let gentle = Song {
        loudness: Some(-20.0),
        ..song(
            144.0,
            &[(16, 0, PartKind::Steady, 0.6), (16, 1, PartKind::Big, 1.0)],
        )
    };
    let tier_of_last_big = |songs: Vec<Song>| {
        let last = songs.len() - 1;
        scenes(&Score { songs }, 208.0)
            .iter()
            .find(|m| m.part == Some((last, 1)))
            .unwrap()
            .what
    };
    assert_eq!(
        tier_of_last_big(vec![loud.clone(), gentle.clone()]),
        What::Scene(Tier::Mid)
    );
    // By itself it is the loudest of the evening, and a song nobody measured is not gentle.
    assert_eq!(
        tier_of_last_big(vec![gentle.clone()]),
        What::Scene(Tier::High)
    );
    let unknown = Song {
        loudness: None,
        ..gentle
    };
    assert_eq!(
        tier_of_last_big(vec![loud, unknown]),
        What::Scene(Tier::High)
    );
    assert_eq!(loudest(&Score::default()), f64::NEG_INFINITY);
}

#[test]
fn parts_land_on_the_bars_there_are_after_the_tempo_was_put_right() {
    // Half the tempo: every other bar, and the big part began on one that is gone.
    let mut half = song(
        0.0,
        &[(9, 0, PartKind::Quiet, 0.1), (15, 1, PartKind::Big, 1.0)],
    );
    half.bpm = 60.0;
    half.bars = half.bars.into_iter().step_by(2).collect();
    half.energy = half.energy.into_iter().step_by(2).collect();
    let bars = half.bars.clone();
    let score = Score { songs: vec![half] };
    let found = scenes(&score, 48.0);
    assert_eq!(found.len(), 2);
    assert!(bars.contains(&found[1].at));
    assert!((found[1].at - 18.0).abs() <= 2.0, "{found:?}");
}

#[test]
fn a_song_without_parts_or_bars_is_lit_as_before() {
    let mut out = Vec::new();
    let mut plain = known();
    plain.parts.clear();
    assert!(!moments(&plain, 0, 0.0, 4.0, &mut out) && out.is_empty());
    let mut barless = known();
    barless.bars.clear();
    assert!(!moments(&barless, 0, 0.0, 4.0, &mut out) && out.is_empty());
    let before = all_moments(&Score { songs: vec![plain] }, 144.0);
    assert!(before.iter().all(|m| m.part.is_none()));
    // Without a beat the parts still turn the wall, slowly and with no hits.
    let mut swells = known();
    swells.bpm = 0.0;
    let score = Score {
        songs: vec![swells],
    };
    let all = all_moments(&score, 144.0);
    assert!(all.iter().all(|m| m.what != What::Hit));
    assert_eq!(scenes(&score, 144.0).len(), 7);
}

#[test]
fn a_song_begins_or_ends_as_lively_as_it_is_loud() {
    for kind in [PartKind::Start, PartKind::End] {
        assert_eq!(tier(kind, &[0.7, 0.8, 0.2], false), Tier::Mid);
        assert_eq!(tier(kind, &[0.1, 0.8, 0.2], false), Tier::Calm);
        assert_eq!(tier(kind, &[], false), Tier::Calm);
    }
    assert_eq!(nearest(&[0.0, 2.0, 4.0], 2.9), 1);
    assert_eq!(nearest(&[0.0, 2.0, 4.0], 3.1), 2);
    assert_eq!(nearest(&[0.0, 2.0, 4.0], 99.0), 2);
    assert_eq!(nearest(&[1.0], 0.0), 0);
}
