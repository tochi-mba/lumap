//! A cut that is moved lands on a bar, and is still there after the song is listened to again.

use super::super::{Beatmap, SongBeat};
use super::MovedCut;
use crate::song_parts::{plausible, PartKind, SongPart};
use crate::soundtrack::{Soundtrack, Track};

fn part(from: f64, to: f64, group: u16, kind: PartKind) -> SongPart {
    SongPart {
        from,
        to,
        group,
        kind,
        sure: 1.0,
    }
}

/// A minute at 120 BPM, a bar every two seconds, in three parts.
fn song() -> SongBeat {
    SongBeat {
        path: "a.flac".into(),
        bpm: 120.0,
        bars: (0..30).map(|i| f64::from(i) * 2.0).collect(),
        energy: vec![0.5; 30],
        beats: (0..120).map(|i| f64::from(i) * 0.5).collect(),
        per_bar: 4,
        parts: vec![
            part(0.0, 16.0, 0, PartKind::Start),
            part(16.0, 40.0, 1, PartKind::Big),
            part(40.0, 60.0, 0, PartKind::End),
        ],
        ..SongBeat::default()
    }
}

fn starts(s: &SongBeat) -> Vec<f64> {
    s.parts.iter().map(|p| p.from).collect()
}

#[test]
fn a_cut_snaps_to_a_bar_between_its_neighbours() {
    let s = song();
    let moved = s.with_cut(1, 20.7);
    assert_eq!(starts(&moved), vec![0.0, 20.0, 40.0]);
    assert_eq!(moved.parts[0].to, 20.0, "no gap is left");
    assert_eq!(moved.parts[1].kind, PartKind::Big);
    assert_eq!(
        moved.moved_cuts,
        vec![MovedCut {
            heard: 16.0,
            to: 20.0
        }]
    );
    assert_eq!(moved.cut_heard_at(1), Some(16.0));
    assert_eq!(moved.cut_heard_at(2), None);
    // Past the next cut it stops a bar short of it, and never at the start of the song.
    assert_eq!(starts(&s.with_cut(1, 55.0)), vec![0.0, 38.0, 40.0]);
    assert_eq!(starts(&s.with_cut(1, -3.0)), vec![0.0, 2.0, 40.0]);
    // There is no such cut, or no such place.
    for same in [
        s.with_cut(0, 8.0),
        s.with_cut(3, 8.0),
        s.with_cut(1, f64::NAN),
    ] {
        assert_eq!(same, s);
    }
}

#[test]
fn a_cut_moves_a_bar_at_a_time_and_goes_back_where_it_was_heard() {
    let s = song();
    assert_eq!(s.cut_one_bar(1, true), Some(18.0));
    assert_eq!(s.cut_one_bar(1, false), Some(14.0));
    let far = s.with_cut(1, 38.0);
    assert_eq!(far.cut_one_bar(1, true), None, "the next part begins there");
    // Moved twice, it is one moved cut that still knows where it was heard.
    let twice = s.with_cut(1, 20.0).with_cut(1, 24.0);
    assert_eq!(twice.moved_cuts.len(), 1);
    assert_eq!(twice.cut_heard_at(1), Some(16.0));
    assert_eq!(twice.with_cut_back(1), s);
    assert_eq!(s.with_cut(1, 20.0).with_cut(1, 16.0), s, "by hand too");
    assert_eq!(s.with_cut_back(1), s, "it was not moved");
    // With the next cut in its way it stays.
    let crossed = s.with_cut(1, 4.0).with_cut(2, 10.0);
    assert_eq!(crossed.with_cut_back(1), crossed);
}

#[test]
fn a_moved_cut_survives_listening_again() {
    let old = song().with_cut(1, 20.0);
    // Heard the same again, the song is as it was left.
    assert_eq!(song().keeping_cuts_of(&old), old);
    // Heard a little elsewhere, it is that cut.
    let mut fresh = song();
    fresh.parts[0].to = 17.0;
    fresh.parts[1].from = 17.0;
    let kept = fresh.keeping_cuts_of(&old);
    assert_eq!(starts(&kept), vec![0.0, 20.0, 40.0]);
    assert_eq!(kept.cut_heard_at(1), Some(17.0));
    // Not heard at all any more, it is made all the same, with what it was called.
    let whole = SongBeat {
        parts: vec![part(0.0, 60.0, 0, PartKind::Steady)],
        ..song()
    };
    let kept = whole.keeping_cuts_of(&old);
    assert_eq!(starts(&kept), vec![0.0, 20.0]);
    assert_eq!(
        (kept.parts[1].kind, kept.parts[1].to),
        (PartKind::Big, 60.0)
    );
    assert!(plausible(&kept.parts));
    // Nothing heard in it: the parts there were.
    let silent = SongBeat {
        parts: Vec::new(),
        ..song()
    };
    assert_eq!(silent.keeping_cuts_of(&old).parts, old.parts);
    // A song nobody touched is what was heard.
    assert_eq!(song().keeping_cuts_of(&song()), song());
}

#[test]
fn cuts_heard_between_the_old_place_and_the_new_one_are_gone() {
    let old = song().with_cut(1, 30.0);
    let mut fresh = song();
    fresh.parts = vec![
        part(0.0, 16.0, 0, PartKind::Start),
        part(16.0, 22.0, 1, PartKind::Rising),
        part(22.0, 40.0, 2, PartKind::Big),
        part(40.0, 60.0, 0, PartKind::End),
    ];
    let kept = fresh.keeping_cuts_of(&old);
    assert_eq!(starts(&kept), vec![0.0, 30.0, 40.0]);
    assert!(plausible(&kept.parts));
}

#[test]
fn a_moved_cut_goes_to_the_file_the_score_and_the_fingerprint() {
    let moved = song().with_cut(1, 20.0);
    let text = toml::to_string(&moved).unwrap();
    assert_eq!(toml::from_str::<SongBeat>(&text).unwrap(), moved);
    assert!(!toml::to_string(&song()).unwrap().contains("moved_cuts"));
    let music = Soundtrack {
        tracks: vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 60.0,
        }],
        ..Soundtrack::default()
    };
    let mut map = Beatmap::default();
    map.set(song());
    let before = map.fingerprint(&music);
    map.set(moved);
    assert_ne!(
        map.fingerprint(&music),
        before,
        "the made show is out of date"
    );
    assert_eq!(map.score(&music).songs[0].parts[1].from, 20.0);
    // A tempo put right leaves it where it is.
    assert_eq!(map.songs[0].scaled(2.0).cut_heard_at(1), Some(16.0));
}
