//! Tests of making one song's cues again.

use super::*;
use crate::cues::{start_times, Cue};
use crate::params::ParamValue;
use crate::project::demo_project;

const EPS: f64 = 1e-6;

/// A song with a quiet start, a middle, a loud stretch and a quiet end (as in `tests.rs`).
fn song(start: f64, bpm: f64, bars: usize) -> Song {
    let bar = 4.0 * 60.0 / bpm;
    let times: Vec<f64> = (0..bars).map(|i| start + 0.4 + i as f64 * bar).collect();
    let energy = (0..bars)
        .map(|i| match i * 4 / bars {
            0 => 0.2,
            1 => 0.6,
            2 => 1.0,
            _ => 0.3,
        })
        .collect();
    Song {
        start,
        end: start + 0.4 + bars as f64 * bar,
        bpm,
        bars: times,
        energy,
        per_bar: 0,
        ..Song::default()
    }
}

/// Three songs of 32.4 s back to back: 0 to 32.4, 32.4 to 64.8, 64.8 to 97.2.
fn three_songs() -> Score {
    Score {
        songs: vec![
            song(0.0, 120.0, 16),
            song(32.4, 120.0, 16),
            song(64.8, 120.0, 16),
        ],
    }
}

/// The demo with a scanned projector, a made show to [`three_songs`], a cue of your own after
/// it, and the made show's first cue edited by hand.
fn made_show() -> Project {
    let mut p = demo_project();
    p.outputs[0].scan = Some("demo.scan/left".into());
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: "mine".into(),
        name: "Mine".into(),
        fade_seconds: 1.0,
        follow_seconds: None,
        values: BTreeMap::new(),
    });
    build(&mut p, 200.0, Some(&three_songs())).unwrap();
    p.cues[0].fade_seconds = 9.0;
    p
}

/// The index of the first cue that goes at or after `t`.
fn first_at(times: &[f64], t: f64) -> usize {
    times.iter().position(|x| *x >= t - EPS).unwrap()
}

#[test]
fn rebuilding_a_song_puts_its_made_cues_back_and_leaves_every_other_byte() {
    let expected = made_show();
    let mut edited = expected.clone();
    let times = start_times(&edited.cues);
    let k = first_at(&times, 40.0);
    assert!(times[k] < 64.8, "a cue inside the second song");
    edited.cues[k].name = "Edited".into();
    edited.cues[k].fade_seconds = 0.1;
    edited.cues[k].values.clear();
    let parts = cast_surfaces(&surface_cards(&edited));
    let made = rebuild_song(&mut edited, 200.0, &three_songs(), 1, &[], &parts, false).unwrap();
    // The hand edit in the first song and your own cue stay; the second song is as made.
    assert_eq!(edited, expected);
    assert_eq!(made.layers, 0);
    assert!(made.cues >= 2 && made.scenes >= 1, "{made:?}");
}

#[test]
fn a_rebuilt_song_stays_inside_its_stretch_and_the_follow_ons_still_chain() {
    let before = made_show();
    let mut changed = three_songs();
    changed.songs[1].bpm = 90.0;
    for e in &mut changed.songs[1].energy {
        *e = 1.0 - *e;
    }
    let mut after = before.clone();
    let parts = cast_surfaces(&surface_cards(&after));
    let made = rebuild_song(&mut after, 200.0, &changed, 1, &[], &parts, false).unwrap();
    let (a, b) = (32.4, 64.8);
    let (old_t, new_t) = (start_times(&before.cues), start_times(&after.cues));
    let i0 = first_at(&old_t, a);
    let old_i1 = first_at(&old_t, b);
    let new_i1 = after.cues.len() - (before.cues.len() - old_i1);

    // Everything before the song is the same, byte for byte.
    assert_eq!(after.cues[..i0], before.cues[..i0]);
    // Everything after it is too, but the first scene after may turn the new layers off.
    let new_layers: Vec<String> = after
        .surfaces
        .iter()
        .filter(|s| !before.surfaces.iter().any(|o| o.id == s.id))
        .map(|s| opacity(&s.id))
        .collect();
    assert_eq!(new_layers.len(), made.layers);
    let mut gained = 0;
    for (old, new) in before.cues[old_i1..].iter().zip(&after.cues[new_i1..]) {
        assert_eq!(
            (&old.id, &old.name, old.fade_seconds, old.follow_seconds),
            (&new.id, &new.name, new.fade_seconds, new.follow_seconds)
        );
        for (address, value) in &old.values {
            assert_eq!(new.values.get(address), Some(value), "{address}");
        }
        for (address, value) in &new.values {
            if !old.values.contains_key(address) {
                assert_eq!(*value, ParamValue::Number(0.0));
                assert!(new_layers.contains(address), "{address}");
            }
        }
        gained += usize::from(old != new);
    }
    assert!(gained <= 1);

    // The rebuilt cues go inside the stretch and hand on inside it.
    assert!(new_i1 > i0);
    for (cue, t) in after.cues[i0..new_i1].iter().zip(&new_t[i0..new_i1]) {
        assert!(is_made(&cue.id), "{}", cue.id);
        assert!(*t >= a - EPS && *t < b - EPS, "{t}");
        let end = t + cue.follow_seconds.unwrap();
        assert!(end <= b + EPS, "{} ends at {end}", cue.id);
        assert!(cue.fade_seconds <= cue.follow_seconds.unwrap() + EPS);
    }
    assert_ne!(after.cues[i0..new_i1], before.cues[i0..old_i1]);
    // Into the song, out of it, and on to the dark.
    assert!((new_t[i0] - a).abs() < EPS);
    assert!((new_t[new_i1] - old_t[old_i1]).abs() < EPS);
    assert_eq!(
        new_t.len(),
        after.cues.len() - 1,
        "runs to the dark, yours after"
    );
    assert_eq!(after.cues[new_t.len() - 1].name, "Dark");
    // Every cue id is unique and every layer a cue sets is there.
    let mut ids: Vec<&str> = after.cues.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), after.cues.len());
    for cue in &after.cues {
        for address in cue.values.keys() {
            if let Some(id) = address
                .strip_prefix("/surface/")
                .and_then(|r| r.strip_suffix("/opacity"))
            {
                assert!(after.surfaces.iter().any(|s| s.id == id), "{id}");
            }
        }
    }
    assert!(
        after.validate().iter().all(|i| !i.error),
        "{:?}",
        after.validate()
    );
}

#[test]
fn your_own_cue_inside_the_song_stays_where_it_goes() {
    let mut p = made_show();
    let times = start_times(&p.cues);
    let k = first_at(&times, 40.0);
    p.cues.insert(
        k,
        Cue {
            role: None,
            wait_for_go: false,
            id: "mine-mid".into(),
            name: "Mine in the middle".into(),
            fade_seconds: 0.5,
            follow_seconds: Some(0.0),
            values: BTreeMap::new(),
        },
    );
    let before = p.clone();
    let parts = cast_surfaces(&surface_cards(&p));
    rebuild_song(&mut p, 200.0, &three_songs(), 1, &[], &parts, false).unwrap();
    assert_eq!(p, before);
}

#[test]
fn rebuilding_a_song_needs_a_made_show_and_a_song_in_the_score() {
    let mut p = made_show();
    let before = p.clone();
    let parts = cast_surfaces(&surface_cards(&p));
    assert!(rebuild_song(&mut p, 200.0, &three_songs(), 5, &[], &parts, false).is_err());
    assert_eq!(p, before);
    let mut bare = demo_project();
    let untouched = bare.clone();
    let bare_parts = cast_surfaces(&surface_cards(&bare));
    let why = rebuild_song(&mut bare, 200.0, &three_songs(), 0, &[], &bare_parts, false)
        .unwrap_err();
    assert!(why.contains("Make the show first"), "{why}");
    assert_eq!(bare, untouched);
}
