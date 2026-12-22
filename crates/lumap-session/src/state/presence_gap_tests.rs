//! A gap in the camera's pictures, through the real rules watch: the editor is fed what the
//! app feeds it each frame (`feed_presence`, then the rules' watches) and the rules that listen
//! for people say whether they fired.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::PresenceReading;
use super::{GONE_SECS, SETTLE_SECS};
use crate::Editor;
use lumap_core::presence::{PresenceConfig, PresenceOutput, PresenceState};
use lumap_core::project::{demo_project, Piece};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};

/// A rule that only puts up a wall toast, so it can listen for anything without side effects.
fn listener(id: &str, trigger: RuleTrigger) -> Rule {
    Rule {
        id: id.into(),
        name: id.into(),
        enabled: true,
        trigger,
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![RuleAction::WallToast {
            text: id.into(),
            duration_ms: 1000,
        }],
        cooldown_seconds: 0.0,
    }
}

fn presence(state: &str) -> RuleTrigger {
    RuleTrigger::Presence {
        state: state.into(),
    }
}

/// A room with a picture on the wall and presence on, quick timings (rest after 10 s quiet,
/// dark after 60 s, wake on one second of motion), and rules for everybody coming and going.
fn room() -> Editor {
    let mut p = demo_project();
    let surface = p.surfaces[0].id.clone();
    let art = p.sources[0].id.clone();
    p.ambient.pieces = vec![Piece::new("art", &surface, &art)];
    p.ambient.enabled = true;
    p.ambient.presence = PresenceConfig {
        enabled: true,
        motion_threshold: 0.1,
        stay_threshold: 0.03,
        wake_secs: 1.0,
        rest_after_secs: 10.0,
        dark_after_secs: 60.0,
        fade_secs: 1.0,
        ..PresenceConfig::default()
    };
    let mut e = Editor::new(p, None);
    for (id, trigger) in [
        ("comes in", RuleTrigger::RoomActive),
        ("any change", presence("*")),
        ("greeting", presence("greeting")),
        ("active", presence("active")),
        ("resting", presence("resting")),
        ("dark", presence("dark")),
        ("empty", RuleTrigger::RoomEmpty { minutes: 1 }),
    ] {
        e.project.rules.push(listener(id, trigger));
    }
    assert!(e.presence_wants_camera());
    e
}

/// One frame as the app runs it: the camera's reading (`None`: no fresh picture), then the
/// rules' watches.
fn frame(e: &mut Editor, now: f64, reading: Option<PresenceReading>) {
    e.feed_presence(now, reading);
    e.tick_rule_watches(now);
}

/// The camera sees `motion` in the middle of the room.
#[allow(clippy::unnecessary_wraps)] // what `feed_presence` takes
fn see(motion: f64) -> Option<PresenceReading> {
    Some(PresenceReading {
        motion,
        at: Some([0.5, 0.5]),
    })
}

/// Frames every half second from `from` up to (not including) `to`.
fn frames(e: &mut Editor, from: f64, to: f64, reading: Option<PresenceReading>) {
    let mut t = from;
    while t < to {
        frame(e, t, reading);
        t += 0.5;
    }
}

/// True when the rule `id` fired at `since` or later.
fn fired_since(e: &Editor, id: &str, since: f64) -> bool {
    e.rules.engine.last_fired(id).is_some_and(|t| t >= since)
}

/// Somebody was in at the start, then left; the room went dark and said it was empty. Ends at
/// 130 s.
fn dark_empty_room() -> Editor {
    let mut e = room();
    frame(&mut e, 0.0, see(0.5));
    frames(&mut e, 0.5, 130.0, see(0.0));
    assert_eq!(e.presence_state(), PresenceState::Dark);
    assert!(fired_since(&e, "dark", 0.0) && fired_since(&e, "empty", 0.0));
    e
}

#[test]
fn a_dropout_in_an_empty_room_is_nobody_arriving() {
    for gap in [5.0, GONE_SECS + 20.0] {
        let mut e = dark_empty_room();
        // The pictures stop.
        frames(&mut e, 130.0, 130.0 + gap, None);
        assert_eq!(e.presence_state(), PresenceState::Dark, "gap {gap}");
        // They come back, and the first ones show motion nobody made (exposure settling, the
        // motion picture starting again), then the empty room.
        let back = 130.0 + gap;
        frames(&mut e, back, back + SETTLE_SECS, see(0.6));
        frames(&mut e, back + SETTLE_SECS, back + 40.0, see(0.0));
        assert_eq!(e.presence_state(), PresenceState::Dark, "gap {gap}");
        for id in ["comes in", "any change", "greeting", "active", "resting"] {
            assert!(
                !fired_since(&e, id, 130.0),
                "gap {gap}: {id} fired with nobody there"
            );
        }
        assert_eq!(
            e.presence_look().shown_level(),
            0.0,
            "gap {gap}: still dark"
        );
    }
}

#[test]
fn a_dropout_with_someone_in_is_nobody_leaving() {
    for gap in [5.0, GONE_SECS + 20.0] {
        let mut e = room();
        frames(&mut e, 0.0, 30.0, see(0.5));
        // Still for 8 s, 2 s short of resting.
        frames(&mut e, 30.0, 38.0, see(0.0));
        assert_eq!(e.presence_state(), PresenceState::Active);
        frames(&mut e, 38.0, 38.0 + gap, None);
        let back = 38.0 + gap;
        frames(&mut e, back, back + SETTLE_SECS, see(0.0));
        for id in ["any change", "resting", "dark", "empty", "comes in"] {
            assert!(
                !fired_since(&e, id, 38.0),
                "gap {gap}: {id} fired for the gap"
            );
        }
        assert_eq!(e.presence_state(), PresenceState::Active, "gap {gap}");
        // Still there and moving: nothing more is said.
        frames(&mut e, back + SETTLE_SECS, back + 30.0, see(0.5));
        assert!(!fired_since(&e, "any change", 38.0), "gap {gap}");
        assert!(!fired_since(&e, "greeting", 38.0), "gap {gap}");
    }
}

#[test]
fn somebody_who_came_in_during_the_gap_is_an_arrival_once_seen() {
    for gap in [5.0, GONE_SECS + 20.0] {
        let mut e = dark_empty_room();
        frames(&mut e, 130.0, 130.0 + gap, None);
        let back = 130.0 + gap;
        frames(&mut e, back, back + SETTLE_SECS, see(0.6));
        assert!(
            !fired_since(&e, "greeting", 130.0),
            "gap {gap}: not while it settles"
        );
        // They are seen for longer than the wake time once the picture has settled.
        frames(
            &mut e,
            back + SETTLE_SECS,
            back + SETTLE_SECS + 2.0,
            see(0.6),
        );
        assert_eq!(e.presence_state(), PresenceState::Greeting, "gap {gap}");
        assert!(fired_since(&e, "greeting", 130.0), "gap {gap}");
        assert!(fired_since(&e, "comes in", 130.0), "gap {gap}");
        assert_eq!(e.presence_look().shown_level(), 1.0, "gap {gap}");
    }
}

#[test]
fn a_camera_gone_for_good_lights_the_scene_and_presence_holds() {
    let mut e = dark_empty_room();
    frames(&mut e, 130.0, 130.0 + GONE_SECS - 1.0, None);
    assert_eq!(e.presence_look().shown_level(), 0.0, "a while is not gone");
    assert!(e.presence_held_through_gap());
    frames(
        &mut e,
        130.0 + GONE_SECS - 1.0,
        130.0 + GONE_SECS + 1.0,
        None,
    );
    assert!(e.presence_camera_gone());
    assert!(!e.presence_held_through_gap());
    assert_eq!(e.presence_look(), PresenceOutput::default());
    assert_eq!(e.presence_state(), PresenceState::Dark);
    assert_eq!(e.empty_room_minutes(), 0, "a room run by hand is not empty");
    assert!(!fired_since(&e, "any change", 130.0) && !fired_since(&e, "comes in", 130.0));
}

#[test]
fn the_empty_minutes_stand_still_through_a_gap() {
    let mut e = dark_empty_room();
    let before = e.empty_room_minutes();
    assert!(before >= 2, "{before}");
    frames(&mut e, 130.0, 150.0, None);
    assert_eq!(
        e.empty_room_minutes(),
        before,
        "held, not 0 and not counting on"
    );
    let back = 150.0;
    frames(&mut e, back, back + SETTLE_SECS, see(0.0));
    assert_eq!(e.empty_room_minutes(), before);
    // The gap is not counted: the next minute comes a minute of watching later.
    frames(
        &mut e,
        back + SETTLE_SECS,
        back + SETTLE_SECS + 20.0,
        see(0.0),
    );
    assert_eq!(e.empty_room_minutes(), before);
}

#[test]
fn no_camera_at_all_still_leaves_the_room_to_be_run_by_hand() {
    let mut e = room();
    frames(&mut e, 0.0, 120.0, None);
    assert!(!e.presence.seeing);
    assert!(!e.presence_held_through_gap() && !e.presence_camera_gone());
    assert_eq!(e.presence_state(), PresenceState::Active);
    // The first pictures are read at once: there was no gap to settle from.
    frame(&mut e, 120.0, see(0.0));
    assert!(e.presence.seeing);
    assert!(!e.presence.paused);
}

#[test]
fn a_held_room_says_when_somebody_was_last_seen_and_why_it_cannot_tell() {
    let mut e = room();
    frame(&mut e, 0.0, None);
    assert_eq!(e.presence_held_line(0.0), None, "no camera to wait for");
    frame(&mut e, 1.0, see(0.0));
    frame(&mut e, 2.0, None);
    let line = e.presence_held_line(2.0).unwrap();
    assert!(line.starts_with("Nobody seen yet."), "{line}");

    // Somebody is seen, sits still, and the picture stops with them in the room.
    frames(&mut e, 3.0, 10.0, see(0.5));
    let last = 9.5;
    frames(&mut e, 10.0, 12.0, see(0.0));
    assert_eq!(e.presence_held_line(12.0), None, "it can tell");
    frames(&mut e, 12.0, 14.0, None);
    assert_eq!(
        e.presence_held_line(14.0).unwrap(),
        "Last seen less than a minute ago. The camera's picture has stopped. Holding the room \
         as it was."
    );
    // The time is the time by the clock, held or not, and the room is never called empty.
    frames(&mut e, 14.0, last + 245.0, None);
    assert_eq!(e.presence_state(), PresenceState::Active);
    assert_eq!(
        e.presence_held_line(last + 245.0).unwrap(),
        "Last seen 4 min ago. The camera's picture has stopped. The scene is on as you set it \
         until the camera is back."
    );
    let hours = e.presence_held_line(last + 7300.0).unwrap();
    assert!(hours.starts_with("Last seen 2 h ago."), "{hours}");
    assert!(!fired_since(&e, "empty", 0.0));
    frame(&mut e, 300.0, see(0.0));
    assert_eq!(e.presence_held_line(300.0), None, "the picture is back");
}

#[test]
fn an_hour_of_a_picture_too_dark_to_judge_is_never_an_empty_room() {
    let mut e = room();
    frames(&mut e, 0.0, 5.0, see(0.5));
    frames(&mut e, 5.0, 3605.0, Some(PresenceReading::cannot_see()));
    assert_eq!(e.presence_state(), PresenceState::Active);
    assert_eq!(e.presence_look().shown_level(), 1.0);
    assert_eq!(e.empty_room_minutes(), 0);
    assert!(!fired_since(&e, "empty", 0.0) && !fired_since(&e, "resting", 0.0));
    assert_eq!(
        e.presence_held_line(3605.0).unwrap(),
        "Last seen 1 h ago. The camera's picture is too dark to judge. Holding the room as it \
         was."
    );
    // The light comes on in a room everybody has left: it rests after the usual quiet time.
    frames(&mut e, 3605.0, 3620.0, see(0.0));
    assert_eq!(e.presence_state(), PresenceState::Resting);
}
