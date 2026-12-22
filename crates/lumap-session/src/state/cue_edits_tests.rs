//! Working on a show that runs itself: whatever is stored, deleted, moved, copied or given
//! another time, every other cue stays where it was in the music, playing or not.

use super::super::jukebox::Jukebox;
use super::*;
use lumap_core::beatmap::SongBeat;
use lumap_core::cues::{start_times, Cue};
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use lumap_core::soundtrack::Track;
use lumap_sources::audio::player::FakeOut;
use std::collections::BTreeMap;

fn cue(id: &str, follow: Option<f64>, logo: f64) -> Cue {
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
        fade_seconds: 0.0,
        follow_seconds: follow,
        values,
    }
}

/// The demo with a song of half a minute, a bar every two seconds, and four cues on its
/// timeline at 0, 5, 10 and 15 s, the last of which waits for GO.
fn show() -> (Editor, FakeOut) {
    let out = FakeOut::new(0.0);
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.project.soundtrack.tracks = vec![Track {
        path: "a.flac".into(),
        title: String::new(),
        seconds: 30.0,
    }];
    e.project.beatmap.set(SongBeat {
        path: "a.flac".into(),
        bpm: 120.0,
        bars: (0..15_u8).map(|i| f64::from(i) * 2.0).collect(),
        energy: vec![0.5; 15],
        ..Default::default()
    });
    e.project.cues = vec![
        cue("one", Some(5.0), 0.2),
        cue("two", Some(5.0), 0.4),
        cue("three", Some(5.0), 0.6),
        cue("four", None, 0.8),
    ];
    (e, out)
}

/// A frame of the app at clock time `now`.
fn frame(e: &mut Editor, out: &FakeOut, now: f64) {
    out.set_now(now);
    e.sources.set_time(now);
    e.tick_cues(now);
}

fn times(cues: &[Cue]) -> BTreeMap<String, f64> {
    let at = start_times(cues);
    cues.iter().map(|c| c.id.clone()).zip(at).collect()
}

fn live(e: &Editor) -> &str {
    &e.project.cues[e.cues.current.unwrap()].id
}

/// True when the live cue went at `at`.
fn went(e: &Editor, at: f64) -> bool {
    e.cues.since.is_some_and(|since| (since - at).abs() < 1e-6)
}

/// Every cue but `about` goes when it went before. A cue that opened the show, or opens it
/// now, is the one other that may have moved.
fn assert_in_time(before: &[Cue], after: &[Cue], about: &str, what: &str) {
    let (was, is) = (times(before), times(after));
    for (id, at) in &was {
        let opens = (about == before[0].id && *id == before[1].id)
            || (about == after[0].id && *id == before[0].id);
        if id == about || opens {
            continue;
        }
        let now = is.get(id);
        assert!(
            now.is_some_and(|now| (now - at).abs() < 1e-5),
            "{what}: {id} went at {at} and goes at {now:?}"
        );
    }
}

/// Something done to the cue at an index.
type Edit<'a> = &'a dyn Fn(&mut Editor, usize);

#[test]
fn whatever_is_done_to_one_cue_of_a_made_show_the_others_stay_in_time() {
    let mut e = Editor::new(demo_project(), None);
    e.make_show(60.0);
    let before = e.project.cues.clone();
    assert!(before.iter().any(Cue::is_hit), "it has hits to pass");
    assert_eq!(e.selected_cue, None);
    // Nothing is selected: what is stored waits for GO after the show.
    e.store_cue("mine", 1.0);
    assert_eq!(e.project.cues.last().unwrap().name, "mine");
    assert!(e.status.contains("waits for GO"), "{}", e.status);
    assert_in_time(&before, &e.project.cues, "mine", "store after the end");
    assert!(e.undo());
    let edits: [(&str, Edit<'_>); 9] = [
        ("store after", &|e, i| {
            e.selected_cue = Some(i);
            e.store_cue("mine", 1.0);
        }),
        ("copy", &|e, i| {
            e.duplicate_cue(i);
        }),
        ("delete", &|e, i| {
            e.delete_cue(i);
        }),
        ("up", &|e, i| {
            e.move_cue(i, -1);
        }),
        ("down", &|e, i| {
            e.move_cue(i, 1);
        }),
        ("to the front", &|e, i| {
            e.move_cue_to(i, 0);
        }),
        ("later", &|e, i| {
            let at = start_times(&e.project.cues)[i];
            e.set_cue_time(i, at + 0.7);
        }),
        ("earlier", &|e, i| {
            let at = start_times(&e.project.cues)[i];
            e.set_cue_time(i, at - 0.7);
        }),
        ("wait for GO", &|e, i| {
            e.toggle_cue_follow(i);
        }),
    ];
    for (what, edit) in edits {
        for (i, cue) in before.iter().enumerate() {
            edit(&mut e, i);
            let what = format!("{what}, cue {i} ({})", cue.name);
            assert_in_time(&before, &e.project.cues, &cue.id, &what);
            if e.project.cues != before {
                assert!(e.undo(), "{what}");
                assert_eq!(e.project.cues, before, "{what}: one undo step");
            }
        }
    }
    // Up and down go past a scene and the hits in it, not from hit to hit.
    let scene = (1..before.len()).find(|i| !before[*i].is_hit()).unwrap();
    let next = (scene + 1..before.len())
        .find(|i| !before[*i].is_hit())
        .unwrap();
    assert!(e.move_cue(scene, 1));
    let at = |id: &str| e.project.cues.iter().position(|c| c.id == id).unwrap();
    assert!(at(&before[scene].id) > at(&before[next].id));
    assert_eq!(e.selected_cue, Some(at(&before[scene].id)));
}

#[test]
fn a_look_stored_while_the_show_plays_goes_in_where_it_is() {
    let (mut e, out) = show();
    let before = e.project.cues.clone();
    e.cue_go(0, 100.0);
    for now in [100.0, 105.0, 106.3] {
        frame(&mut e, &out, now);
    }
    assert_eq!(live(&e), "two");
    let id = e.store_cue("New", 0.0);
    assert_eq!(times(&e.project.cues)[&id], 6.0, "on the bar");
    assert_eq!(e.status, "Stored at 0:06. The rest stays in time.");
    assert_eq!(e.selected_cue, Some(2));
    assert_in_time(&before, &e.project.cues, &id, "store");
    frame(&mut e, &out, 106.4);
    assert_eq!(live(&e), id, "it is the one that is up");
    frame(&mut e, &out, 109.9);
    assert_eq!(live(&e), id);
    frame(&mut e, &out, 110.1);
    assert!(live(&e) == "three" && went(&e, 110.0));
    // Paused, at the very moment it was paused at.
    out.set_now(113.0);
    assert!(e.pause_show(113.0));
    e.sources.set_time(150.0);
    let id = e.store_cue("Held", 0.0);
    assert_eq!(times(&e.project.cues)[&id], 13.0);
    out.set_now(160.0);
    assert!(e.resume_show(160.0));
    frame(&mut e, &out, 160.1);
    assert_eq!(live(&e), id);
    frame(&mut e, &out, 162.1);
    assert_eq!(live(&e), "four", "two seconds on, as it was");
    assert_eq!(out.started().len(), 1, "the song plays on through it all");
    assert_eq!(out.stopped(), 0);
    // Over: after the last one, for GO.
    frame(&mut e, &out, 170.0);
    let id = e.store_cue("Encore", 0.0);
    assert_eq!(e.project.cues.last().unwrap().id, id);
    assert!(!times(&e.project.cues).contains_key(&id));
}

#[test]
fn a_show_that_plays_stays_at_its_moment_while_its_cues_change() {
    let (mut e, out) = show();
    e.cue_go(0, 100.0);
    for now in [100.0, 105.0, 106.3] {
        frame(&mut e, &out, now);
    }
    // The live cue goes: the one before it is up, and the next still comes when it was due.
    assert!(e.delete_cue(1));
    assert_eq!(e.status, "Deleted two. The rest stays in time.");
    assert!(live(&e) == "one" && went(&e, 100.0));
    frame(&mut e, &out, 109.9);
    assert_eq!(live(&e), "one");
    frame(&mut e, &out, 110.1);
    assert!(live(&e) == "three" && went(&e, 110.0));
    // Undone and done again, the live cue is the same one at another place in the list.
    assert!(e.undo());
    assert_eq!((live(&e), e.cues.current), ("three", Some(2)));
    assert!(e.redo());
    assert_eq!((live(&e), e.cues.current), ("three", Some(1)));
    // The live cue put later has not gone yet: the one before it is up until then.
    assert!(e.set_cue_time(1, 12.0));
    assert_eq!(live(&e), "one");
    frame(&mut e, &out, 111.9);
    assert_eq!(live(&e), "one");
    frame(&mut e, &out, 112.1);
    assert!(live(&e) == "three" && went(&e, 112.0));
    assert_eq!((out.started().len(), out.stopped()), (1, 0));
}

#[test]
fn a_part_that_waits_for_go_holds_the_song_and_go_runs_both_on() {
    let (mut e, out) = show();
    let before = times(&e.project.cues);
    assert!(e.set_cue_goes_on(1, false) && !e.cue_goes_on(1));
    assert!(!e.set_cue_goes_on(1, false), "it waits already");
    assert!(e.status.contains("waits for GO after two"), "{}", e.status);
    assert_eq!(times(&e.project.cues), before);
    e.cue_go(0, 100.0);
    for now in [100.0, 105.0, 110.1, 200.0] {
        frame(&mut e, &out, now);
    }
    assert_eq!((live(&e), e.cues.waiting), ("two", Some(110.0)));
    assert!(e.show_paused() && e.jukebox.paused() && e.show_running());
    assert_eq!(out.pauses(), [true]);
    assert_eq!(e.transport(200.0).unwrap().next_in, None);
    // GO: the next cue and the song go on together from where they stopped.
    out.set_now(200.0);
    assert_eq!(e.cue_go_next(200.0), Some(2));
    frame(&mut e, &out, 201.0);
    assert!(!e.show_paused());
    assert!((e.jukebox.position(201.0).unwrap() - 11.0).abs() < 1e-9);
    assert!((e.transport(201.0).unwrap().next_in.unwrap() - 4.0).abs() < 1e-9);
    frame(&mut e, &out, 205.1);
    assert_eq!(live(&e), "four");
    assert_eq!(out.started().len(), 1, "the song was never opened again");
    // Resume does as GO does there, and so does taking the wait away.
    e.cue_go(1, 300.0);
    frame(&mut e, &out, 300.0);
    frame(&mut e, &out, 305.1);
    assert!(e.cues.waiting.is_some());
    assert!(e.resume_show(306.0));
    assert_eq!(live(&e), "three");
    e.cue_go(1, 400.0);
    frame(&mut e, &out, 400.0);
    frame(&mut e, &out, 405.1);
    assert!(e.cues.waiting.is_some());
    assert!(e.set_cue_goes_on(1, true));
    frame(&mut e, &out, 406.0);
    assert_eq!(live(&e), "three");
    assert!(!e.show_paused());
}

#[test]
fn a_show_that_waits_for_go_waits_on_whatever_is_stored_or_deleted_there() {
    let (mut e, out) = show();
    e.set_cue_goes_on(1, false);
    e.cue_go(0, 100.0);
    for now in [100.0, 105.0, 110.1, 200.0] {
        frame(&mut e, &out, now);
    }
    assert_eq!((live(&e), e.cues.waiting), ("two", Some(110.0)));
    // A look stored there goes in the part that has just been, and is the one that is up.
    let id = e.store_cue("New", 0.0);
    assert_eq!(times(&e.project.cues)[&id], 6.0);
    assert!(live(&e) == id && went(&e, 106.0));
    frame(&mut e, &out, 201.0);
    assert_eq!(e.cues.waiting, Some(110.0), "three still waits for its GO");
    assert!(!e.cue_goes_on(2) && e.cue_goes_on(1));
    assert!(e.delete_cue(2));
    frame(&mut e, &out, 202.0);
    assert_eq!((live(&e), e.cues.waiting), ("two", Some(110.0)));
    assert_eq!(out.pauses(), [true], "the song was held all along");
    // The next one brought forward does not go without its GO.
    assert!(e.set_cue_time(2, 8.0));
    frame(&mut e, &out, 203.0);
    assert_eq!(live(&e), "two");
    out.set_now(204.0);
    e.cue_go_next(204.0);
    frame(&mut e, &out, 204.5);
    assert_eq!(live(&e), "three");
    assert!((e.jukebox.position(204.5).unwrap() - 8.5).abs() < 1e-9);
}

#[test]
fn go_never_starts_the_list_again_because_the_live_cue_was_deleted() {
    let mut e = Editor::new(demo_project(), None);
    for name in ["A", "B", "C"] {
        e.selected_cue = None;
        e.store_cue(name, 0.0);
    }
    e.cue_go(1, 1.0);
    assert!(e.delete_cue(1));
    assert_eq!(e.cues.current, Some(0));
    assert_eq!(e.cue_go_next(2.0), Some(1));
    assert_eq!(live(&e), "C");
    // The cue it was moved past stays behind it.
    assert!(e.move_cue_to(1, 0));
    assert_eq!((live(&e), e.cues.current), ("C", Some(0)));
    assert!(e.delete_cue(0));
    assert_eq!(e.cues.current, None, "nothing came before it");
}

#[test]
fn how_long_a_cue_lasts_moves_only_the_next_one() {
    let (mut e, _out) = show();
    let before = e.project.cues.clone();
    assert_eq!(e.cue_wait(0), Some(5.0));
    assert!(e.set_cue_wait(0, 7.0));
    assert_eq!(times(&e.project.cues)["two"], 7.0);
    assert_in_time(&before, &e.project.cues, "two", "wait");
    // No further than the one after it, and not before its own.
    assert!(e.set_cue_wait(0, 99.0));
    assert_eq!(times(&e.project.cues)["two"], 10.0);
    assert!(e.set_cue_time(1, -4.0));
    assert_eq!(times(&e.project.cues)["two"], 0.0);
    assert!(!e.set_cue_time(0, 3.0), "the first opens the show");
    assert!(!e.set_cue_time(9, 3.0) && !e.set_cue_wait(9, 3.0));
    assert!(!e.set_cue_time(1, f64::NAN) && !e.set_cue_wait(1, f64::NAN));
    assert_eq!(e.cue_wait(3), None);
    // The last of a list that loops says when it goes round.
    e.project.cues[3].follow_seconds = Some(4.0);
    assert!(e.set_cue_wait(3, 6.0));
    assert_eq!(e.project.cues[3].follow_seconds, Some(6.0));
    // In a list that waits for every GO it is the cue's own, as it always was.
    let mut plain = Editor::new(demo_project(), None);
    plain.store_cue("A", 0.0);
    plain.store_cue("B", 0.0);
    assert!(plain.set_cue_wait(0, 3.0));
    assert_eq!(plain.project.cues[0].follow_seconds, Some(3.0));
}

#[test]
fn a_live_show_stores_nothing_and_leaves_the_selection() {
    let (mut e, _out) = show();
    let before = e.project.cues.clone();
    e.selected_cue = Some(1);
    e.show_mode = true;
    let said = e.status.clone();
    e.store_cue("New", 0.0);
    assert!(!e.delete_cue(1) && !e.move_cue(1, 1) && !e.set_cue_time(1, 6.0));
    assert_eq!(e.duplicate_cue(1), None);
    assert_eq!(e.project.cues, before);
    assert_eq!(e.selected_cue, Some(1));
    assert_eq!(e.status, said, "and says nothing it did not do");
}

#[test]
fn saving_the_look_into_a_cue_keeps_what_else_it_sets() {
    let mut e = Editor::new(demo_project(), None);
    let paint = e.add_source(SourceKind::Solid {
        color: [0.25, 0.5, 1.0, 1.0],
    });
    e.store_cue("Opening", 1.0);
    let colour = format!("/source/{paint}/color/r");
    for (address, value) in [
        // Written by hand.
        ("/surface/logo/z", ParamValue::Number(4.0)),
        ("/music/volume", ParamValue::Number(0.3)),
        // As Remix look writes it.
        (colour.as_str(), ParamValue::Number(1.0)),
        // Its big moment, of a surface that is gone, and from a lumap that stored Blackout.
        ("/show/moment", ParamValue::Bool(true)),
        ("/surface/gone/opacity", ParamValue::Number(1.0)),
        ("/show/blackout", ParamValue::Bool(false)),
    ] {
        e.project.cues[0].values.insert(address.into(), value);
    }
    let before = e.project.cues[0].values.clone();
    let steps = e.history.undo_len();
    let mut kept = vec![
        "/music/volume".to_string(),
        colour.clone(),
        "/surface/logo/z".into(),
    ];
    kept.sort();
    assert_eq!(e.cue_keeps(0), kept);
    assert_eq!(
        crate::plain_words::cue_changes(&e, 0),
        [
            format!("{paint} color r: 100 % to 25 %"),
            "Blackout: this cue will not end it any more".into(),
            "gone opacity: no longer in the show".into(),
        ]
    );

    assert!(e.update_cue(0));
    let values = &e.project.cues[0].values;
    assert_eq!(values["/surface/logo/z"], ParamValue::Number(4.0));
    assert_eq!(values["/music/volume"], ParamValue::Number(0.3));
    assert_eq!(values[&colour], ParamValue::Number(0.25), "what is on now");
    assert_eq!(values["/show/moment"], ParamValue::Bool(true));
    assert!(!values.contains_key("/surface/gone/opacity"));
    assert!(!values.contains_key("/show/blackout"), "Blackout holds");
    assert_eq!(
        e.status,
        "Changed 3 settings in Opening. Kept 2 more that it sets."
    );
    assert!(crate::plain_words::cue_changes(&e, 0).is_empty());
    assert_eq!(e.history.undo_len(), steps + 1);
    assert!(e.undo());
    assert_eq!(e.project.cues[0].values, before);

    // A cue that turns Blackout on was meant to.
    let values = &mut e.project.cues[0].values;
    values.insert("/show/blackout".into(), ParamValue::Bool(true));
    assert!(e.update_cue(0));
    assert_eq!(
        e.project.cues[0].values["/show/blackout"],
        ParamValue::Bool(true)
    );
}
