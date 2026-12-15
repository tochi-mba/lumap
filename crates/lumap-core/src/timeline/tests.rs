//! Tests of changing one cue while the others keep their times.

use super::*;
use crate::autoshow::{build, Score};
use crate::cues::CueRole;
use crate::project::demo_project;
use proptest::prelude::*;
use std::collections::BTreeMap;

fn cue(id: &str, follow: Option<f64>) -> Cue {
    Cue {
        role: None,
        wait_for_go: false,
        id: id.into(),
        name: String::new(),
        fade_seconds: 1.0,
        follow_seconds: follow,
        values: BTreeMap::new(),
    }
}

fn hit(id: &str, follow: f64) -> Cue {
    Cue {
        role: Some(CueRole::Hit),
        ..cue(id, Some(follow))
    }
}

/// Four parts at 0, 10, 20 and 30 s, the last of which waits for GO, and one cue after it.
fn show() -> Vec<Cue> {
    vec![
        cue("a", Some(10.0)),
        cue("b", Some(10.0)),
        cue("c", Some(10.0)),
        cue("d", None),
        cue("mine", None),
    ]
}

/// When each cue goes, by its id. A first cue that waits for GO opens the show all the same.
fn times(cues: &[Cue]) -> BTreeMap<String, f64> {
    let mut at = start_times(cues);
    if at.is_empty() && !cues.is_empty() {
        at.push(0.0);
    }
    cues.iter().map(|c| c.id.clone()).zip(at).collect()
}

fn order(cues: &[Cue]) -> String {
    let ids: Vec<&str> = cues.iter().map(|c| c.id.as_str()).collect();
    ids.join(" ")
}

#[test]
fn a_cue_goes_in_on_the_beat_and_leads_on_to_what_came_next() {
    let bars: Vec<f64> = (0..16).map(|i| f64::from(i) * 2.0).collect();
    // A bar starts within half a second of the playhead: on it.
    let mut cues = show();
    assert_eq!(
        insert(&mut cues, cue("new", None), 13.7, NEAR_BAR, &bars),
        Some(2)
    );
    assert_eq!(order(&cues), "a b new c d mine");
    assert_eq!(times(&cues)["new"], 14.0);
    assert_eq!(times(&cues)["c"], 20.0);
    // None does: at the playhead itself, or on the nearest one when any will do.
    let mut cues = show();
    insert(&mut cues, cue("new", None), 13.0, NEAR_BAR, &bars).unwrap();
    assert_eq!(times(&cues)["new"], 13.0);
    let mut cues = show();
    insert(&mut cues, cue("new", None), 12.9, ANY_BAR, &bars).unwrap();
    assert_eq!(times(&cues)["new"], 12.0);
    // So near the next part that nobody would see it: the last bar before it.
    let mut cues = show();
    insert(&mut cues, cue("new", None), 19.9, NEAR_BAR, &bars).unwrap();
    assert_eq!(times(&cues)["new"], 18.0);
    // Past the last cue, which waits for GO, there is no time to go at, nor in a list that
    // waits from the start.
    let mut cues = show();
    assert_eq!(
        insert(&mut cues, cue("new", None), 31.0, NEAR_BAR, &bars),
        None
    );
    assert_eq!(cues, show());
    let mut plain = vec![cue("a", None), cue("b", None)];
    assert_eq!(
        insert(&mut plain, cue("new", None), 0.0, NEAR_BAR, &bars),
        None
    );
    // A list that loops goes round when it did, whatever is put after its last cue.
    let mut round = vec![cue("a", Some(4.0)), cue("b", Some(8.0))];
    assert_eq!(
        insert(&mut round, cue("new", None), 40.0, NEAR_BAR, &bars),
        Some(2)
    );
    assert_eq!(loop_end(&round), Some(12.0));
    assert_eq!(times(&round)["new"], 10.0);
}

#[test]
fn a_cue_after_another_goes_a_bar_later_in_the_same_part() {
    let bars = [0.0, 3.0, 6.0, 9.0, 12.0, 15.0];
    let mut cues = show();
    assert_eq!(insert_after(&mut cues, cue("new", None), 0, &bars), Some(1));
    assert_eq!((times(&cues)["new"], times(&cues)["b"]), (3.0, 10.0));
    // No bar is known there: two seconds on.
    insert_after(&mut cues, cue("more", None), 3, &bars).unwrap();
    assert_eq!(times(&cues)["more"], 22.0);
    // The next part comes sooner than a bar: half way to it.
    let mut quick = vec![cue("a", Some(1.5)), cue("b", None)];
    assert_eq!(
        insert_after(&mut quick, cue("new", None), 0, &bars),
        Some(1)
    );
    assert_eq!(times(&quick)["new"], 0.75);
    // After the last, the list waits for GO: there is no time after it.
    assert_eq!(insert_after(&mut quick, cue("x", None), 2, &bars), None);
    assert_eq!(insert_after(&mut quick, cue("x", None), 9, &bars), None);
    assert_eq!(quick.len(), 3);
}

#[test]
fn a_moment_is_kept_clear_of_the_parts_round_it() {
    assert_eq!(settle(5.0, 0.0, 10.0, NEAR_BAR, &[]), 5.0);
    assert_eq!(settle(0.1, 0.0, 10.0, NEAR_BAR, &[]), ROOM);
    assert_eq!(settle(9.9, 0.0, 10.0, NEAR_BAR, &[]), 10.0 - ROOM);
    assert_eq!(settle(3.0, 3.0, 3.8, ANY_BAR, &[3.5]), 3.4, "too short");
    assert_eq!(settle(f64::NAN, 2.0, 4.0, ANY_BAR, &[2.5]), 3.0);
    assert_eq!(settle(4.0, 0.0, 8.0, ANY_BAR, &[0.0, 5.0, 8.0]), 5.0);
}

#[test]
fn a_cue_taken_out_leaves_its_time_to_the_one_before() {
    let mut cues = show();
    assert_eq!(remove(&mut cues, 1).unwrap().id, "b");
    assert_eq!(cues[0].follow_seconds, Some(20.0));
    assert_eq!(times(&cues)["c"], 20.0);
    // The first: the next one opens the show.
    assert_eq!(remove(&mut cues, 0).unwrap().id, "a");
    assert_eq!((times(&cues)["c"], times(&cues)["d"]), (0.0, 30.0));
    // The last: the list still ends, and what comes after it still waits for GO.
    assert_eq!(remove(&mut cues, 1).unwrap().id, "d");
    assert_eq!(order(&cues), "c mine");
    assert_eq!(cues[0].follow_seconds, None);
    assert_eq!(remove(&mut cues, 1).unwrap().id, "mine");
    assert_eq!(remove(&mut cues, 1), None);
}

#[test]
fn the_show_waits_for_go_at_the_same_moment_whatever_goes_in_before_it() {
    let mut cues = show();
    cues[1].wait_for_go = true;
    insert(&mut cues, cue("new", None), 15.0, NEAR_BAR, &[]).unwrap();
    let waits = |cues: &[Cue]| -> Vec<String> {
        let waiting = cues.iter().filter(|c| c.wait_for_go);
        waiting.map(|c| c.id.clone()).collect()
    };
    assert_eq!(order(&cues), "a b new c d mine");
    assert_eq!(
        waits(&cues),
        ["new"],
        "c still waits for GO, and new does not"
    );
    // A hit in the part leaves it be, and so does taking that out.
    let flash = insert(&mut cues, hit("flash", 0.0), 17.0, NEAR_BAR, &[]).unwrap();
    assert_eq!(waits(&cues), ["new"]);
    remove(&mut cues, flash).unwrap();
    assert_eq!(remove(&mut cues, 2).unwrap().id, "new");
    assert_eq!(waits(&cues), ["b"], "as it was");
    // The first one out: nothing comes before the next.
    cues[0].wait_for_go = true;
    remove(&mut cues, 0).unwrap();
    assert_eq!(waits(&cues), ["b"]);
}

#[test]
fn a_moved_cue_goes_between_the_parts_round_its_new_place() {
    let mut cues = show();
    assert_eq!(move_to(&mut cues, 1, 2, &[26.0]), Some(2));
    assert_eq!(order(&cues), "a c b d mine");
    assert_eq!((times(&cues)["c"], times(&cues)["b"]), (20.0, 26.0));
    assert_eq!(cues[0].follow_seconds, Some(20.0));
    // To the front: it opens the show, and what did goes on the way to the next.
    let mut cues = show();
    assert_eq!(move_to(&mut cues, 2, 0, &[]), Some(0));
    assert_eq!(order(&cues), "c a b d mine");
    assert_eq!((times(&cues)["a"], times(&cues)["b"]), (5.0, 10.0));
    // Past the end: it waits for GO there. And back in from there.
    let mut cues = show();
    assert_eq!(move_to(&mut cues, 1, 3, &[]), Some(3));
    assert_eq!(order(&cues), "a c d b mine");
    assert_eq!(cues[3].follow_seconds, None);
    assert_eq!(move_to(&mut cues, 4, 1, &[]), Some(1));
    assert_eq!(times(&cues)["mine"], 10.0);
    // The last cue moved up: the one before it ends the show then.
    let mut cues = show();
    assert_eq!(move_to(&mut cues, 3, 1, &[]), Some(1));
    assert_eq!(order(&cues), "a d b c mine");
    assert_eq!((times(&cues)["d"], times(&cues)["c"]), (5.0, 20.0));
    assert_eq!(cues[3].follow_seconds, None);
    // Two cues change places.
    let mut two = vec![cue("a", Some(5.0)), cue("b", None)];
    assert_eq!(move_to(&mut two, 1, 0, &[]), Some(0));
    assert_eq!(order(&two), "b a");
    assert_eq!(times(&two)["a"], 5.0);
    let mut round = vec![cue("a", Some(6.0)), cue("b", Some(6.0))];
    assert_eq!(move_to(&mut round, 1, 0, &[]), Some(0));
    assert_eq!(times(&round)["a"], 6.0);
    assert_eq!(loop_end(&round), Some(12.0));
    // Nothing of it on a timeline.
    let mut cues = show();
    cues.push(cue("more", None));
    assert_eq!(move_to(&mut cues, 4, 5, &[]), None);
    assert_eq!(move_to(&mut cues, 1, 1, &[]), None);
    assert_eq!(move_to(&mut cues, 1, 9, &[]), None);
}

#[test]
fn a_part_goes_past_hits_and_a_hit_stays_in_its_part() {
    let mut cues = vec![
        cue("a", Some(4.0)),
        hit("flash", 0.0),
        hit("fall", 6.0),
        cue("b", Some(10.0)),
        cue("c", None),
    ];
    assert_eq!(reach(&cues, 0), None);
    assert_eq!(reach(&cues, 1), Some((0.0, 10.0)));
    assert_eq!(reach(&cues, 3), Some((0.0, 20.0)));
    assert_eq!(reach(&cues, 4), Some((10.0, f64::MAX)));
    assert_eq!(retime(&mut cues, 3, 2.0), Some(2.0));
    assert_eq!(order(&cues), "a b flash fall c");
    assert_eq!(times(&cues)["fall"], 4.0);
    assert_eq!(retime(&mut cues, 1, 99.0), Some(20.0));
    assert_eq!(retime(&mut cues, 1, f64::NAN), None);
    assert_eq!(retime(&mut cues, 0, 3.0), None, "the first opens the show");
    // Moved among the hits, the one between two at the same moment stays between them.
    let mut cues = vec![
        cue("a", Some(4.0)),
        hit("flash", 0.0),
        hit("fall", 2.0),
        hit("flash-2", 0.0),
        hit("fall-2", 4.0),
        cue("b", None),
    ];
    assert_eq!(move_to(&mut cues, 1, 3, &[]), Some(3));
    assert_eq!(order(&cues), "a fall flash-2 flash fall-2 b");
    assert_eq!(times(&cues)["flash"], 6.0);
    // A part goes in between parts, not between hits, and before a hit at its own moment.
    assert_eq!(
        insert(&mut cues, cue("new", None), 6.1, NEAR_BAR, &[6.0]),
        Some(2)
    );
    assert_eq!(order(&cues), "a fall new flash-2 flash fall-2 b");
}

#[test]
fn an_edit_leaves_the_bits_of_the_follow_times_it_does_not_concern() {
    let mut p = demo_project();
    build(&mut p, 120.0, Some(&Score::silent(120.0))).unwrap();
    let before = p.cues.clone();
    let new = insert(&mut p.cues, cue("new", None), 61.0, NEAR_BAR, &[]).unwrap();
    let mut changed = 0;
    for old in &before {
        let now = p.cues.iter().find(|c| c.id == old.id).unwrap();
        changed += usize::from(now != old);
    }
    assert!(changed <= 1, "only the cue it goes in changes: {changed}");
    remove(&mut p.cues, new);
    let (a, b) = (times(&before), times(&p.cues));
    assert!(a.iter().all(|(id, at)| (at - b[id]).abs() < EPS));
    assert!(edit_timeline(&mut p.cues, |_| ()));
    assert_eq!(p.cues.len(), before.len());
}

/// As close as two times are held to be the same after an edit.
const SAME: f64 = 1e-5;

/// One edit of a list.
#[derive(Debug, Clone, Copy)]
enum Edit {
    Insert(f64),
    Remove(usize),
    Move(usize, usize),
    Retime(usize, f64),
}

fn lists() -> impl Strategy<Value = Vec<Cue>> {
    let one = (prop_oneof![Just(0.0), 0.1..20.0], 0..3_u8);
    let run = prop::collection::vec(one, 2..18);
    (run, any::<bool>(), 0..3_usize).prop_map(|(run, loops, rest)| {
        let n = run.len();
        let mut cues: Vec<Cue> = run
            .into_iter()
            .enumerate()
            .map(|(i, (wait, kind))| Cue {
                role: (kind == 2).then_some(CueRole::Hit),
                ..cue(&format!("c{i}"), Some(wait))
            })
            .collect();
        if !loops {
            cues[n - 1].follow_seconds = None;
            cues.extend((0..rest).map(|i| cue(&format!("rest{i}"), None)));
        }
        cues
    })
}

fn edits() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (0.0..200.0).prop_map(Edit::Insert),
        (0..20_usize).prop_map(Edit::Remove),
        (0..20_usize, 0..20_usize).prop_map(|(a, b)| Edit::Move(a, b)),
        (0..20_usize, 0.0..200.0).prop_map(|(i, at)| Edit::Retime(i, at)),
    ]
}

proptest! {
    /// Whatever one edit does, every cue it was not about goes when it went, and none that
    /// waited for GO goes by itself. The one exception is the opening: something has to open
    /// the show, so a cue that takes that place, or gives it up, changes its time.
    #[test]
    fn one_edit_leaves_every_other_cue_at_its_time(
        before in lists(),
        edit in edits(),
        bar in 0.5..4.0,
    ) {
        let bars: Vec<f64> = (0..200).map(|i| f64::from(i) * bar).collect();
        let n = before.len();
        let mut cues = before.clone();
        let id = |i: usize| before[i].id.clone();
        let (about, opening) = match edit {
            Edit::Insert(at) => {
                insert(&mut cues, cue("new", None), at, NEAR_BAR, &bars);
                ("new".to_string(), None)
            }
            Edit::Remove(i) => {
                let i = i % n;
                remove(&mut cues, i);
                (id(i), (i == 0).then(|| id(1)))
            }
            Edit::Move(from, to) => {
                let (from, to) = (from % n, to % n);
                move_to(&mut cues, from, to, &bars);
                let opening = match (from, to) {
                    (0, _) => Some(id(1)),
                    (_, 0) => Some(id(0)),
                    _ => None,
                };
                (id(from), opening)
            }
            Edit::Retime(i, at) => {
                retime(&mut cues, i % n, at);
                (id(i % n), None)
            }
        };
        let (was, is) = (times(&before), times(&cues));
        for c in &before {
            if c.id == about || Some(&c.id) == opening.as_ref() {
                continue;
            }
            match (was.get(&c.id), is.get(&c.id)) {
                (Some(a), Some(b)) => prop_assert!((a - b).abs() < SAME, "{}: {a} {b}", c.id),
                (None, None) => {}
                (a, b) => prop_assert!(false, "{}: {a:?} {b:?}", c.id),
            }
        }
        // Nothing is lost, and nothing but the cue it was about and the opening one is changed
        // in any other way.
        for c in before.iter().filter(|c| c.id != about) {
            let now = cues.iter().find(|n| n.id == c.id);
            prop_assert!(now.is_some_and(|n| n.fade_seconds == c.fade_seconds));
        }
        if loop_end(&cues).is_some() {
            prop_assert!(loop_end(&before)
                .is_some_and(|end| (end - loop_end(&cues).unwrap()).abs() < SAME));
        }
    }
}
