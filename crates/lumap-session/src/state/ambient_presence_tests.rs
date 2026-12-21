#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::project::{demo_project, ClockFace, Piece, Source, SourceKind};
use lumap_core::rules::{Rule, RuleTrigger};

/// A room with a picture and a clock on the first surface, Auto Between Shows, presence on
/// with quick timings: rest after 10 s quiet, dark after 120 s, wake on the first frame, an
/// override ends after 300 s of empty room.
fn room() -> Editor {
    let mut p = demo_project();
    let surface = p.surfaces[0].id.clone();
    let art = p.sources[0].id.clone();
    p.sources.push(Source {
        id: "rest-clock".into(),
        kind: SourceKind::Clock {
            face: ClockFace::Digital,
            seconds: false,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        },
    });
    p.ambient.pieces = vec![
        Piece::new("art", &surface, &art),
        Piece::new("clock", &surface, "rest-clock"),
    ];
    p.ambient.enabled = true;
    p.ambient.presence = PresenceConfig {
        enabled: true,
        motion_threshold: 0.1,
        stay_threshold: 0.03,
        wake_secs: 0.0,
        rest_after_secs: 10.0,
        dark_after_secs: 120.0,
        fade_secs: 1.0,
        override_expiry_secs: 300.0,
        ..PresenceConfig::default()
    };
    Editor::new(p, None)
}

/// The camera sees `motion` in the middle of the room.
#[allow(clippy::unnecessary_wraps)] // what `feed_presence` takes
fn see(motion: f64) -> Option<PresenceReading> {
    Some(PresenceReading {
        motion,
        at: Some([0.5, 0.5]),
    })
}

/// The ambient pieces drawn on the wall as presence has them now.
fn drawn(e: &Editor) -> Vec<String> {
    e.project
        .with_ambient_present(1.0, None, None, &e.presence_look())
        .surfaces
        .iter()
        .filter(|s| s.id.starts_with("ambient-piece-"))
        .map(|s| s.id.clone())
        .collect()
}

#[test]
fn synthetic_motion_rests_to_the_clock_goes_dark_and_tells_the_rules_the_room_is_empty() {
    let mut e = room();
    let mut rule = Rule::preset("nobody_home_blackout").unwrap();
    rule.trigger = RuleTrigger::RoomEmpty { minutes: 2 };
    let id = rule.id.clone();
    e.project.rules.push(rule);
    assert!(e.presence_wants_camera());

    e.feed_presence(0.0, see(0.5));
    assert!(e.presence.seeing);
    assert_eq!(e.presence_state(), PresenceState::Active);
    assert_eq!(drawn(&e), ["ambient-piece-art", "ambient-piece-clock"]);
    e.feed_presence(5.0, see(0.0));
    assert_eq!(e.presence_state(), PresenceState::Active);
    assert!(!e.presence_moved(), "nothing changed on the wall yet");

    // Quiet past the rest delay: Resting, only the clock, dimmed.
    e.feed_presence(11.0, see(0.0));
    assert_eq!(e.presence_state(), PresenceState::Resting);
    assert!(e.presence_look().clock_only);
    assert_eq!(drawn(&e), ["ambient-piece-clock"]);
    assert!(e.presence_look().shown_level() < 0.5);
    assert!(e.presence_moved());
    assert!(!e.presence_moved(), "said once");

    // One empty minute is not this rule's minute.
    e.feed_presence(61.0, see(0.0));
    assert!(!e.rules.last_fired_ui.contains_key(&id));
    assert!(!e.project.blackout);

    // Dark at two minutes: the rule hears the room is empty and blacks the show out.
    e.feed_presence(121.0, see(0.0));
    assert_eq!(e.presence_state(), PresenceState::Dark);
    assert_eq!(e.presence_look().shown_level(), 0.0);
    assert!(e.rules.last_fired_ui.contains_key(&id));
    assert!(e.project.blackout);

    // Somebody walks in: a greeting, the whole scene back.
    e.feed_presence(130.0, see(0.6));
    assert_eq!(e.presence_state(), PresenceState::Greeting);
    assert_eq!(drawn(&e).len(), 2);
}

#[test]
fn a_camera_busy_elsewhere_holds_presence_still_and_a_gone_one_starts_it_again() {
    let mut e = room();
    let mut rule = Rule::preset("nobody_home_blackout").unwrap();
    rule.trigger = RuleTrigger::RoomEmpty { minutes: 2 };
    let id = rule.id.clone();
    e.project.rules.push(rule);
    e.feed_presence(0.0, see(0.5));
    // Every half minute a check has the camera for five seconds.
    let mut t = 1.0;
    while t < 100.0 {
        if t % 30.0 < 5.0 {
            e.pause_presence(t);
        } else {
            e.feed_presence(t, see(0.0));
        }
        t += 1.0;
    }
    assert_eq!(
        e.presence_state(),
        PresenceState::Resting,
        "it rested meanwhile"
    );
    assert!(!e.rules.last_fired_ui.contains_key(&id));
    // The checks only put it off: the room still goes dark, and the rule still hears it.
    while t < 180.0 {
        e.feed_presence(t, see(0.0));
        t += 1.0;
    }
    assert_eq!(e.presence_state(), PresenceState::Dark);
    assert!(e.rules.last_fired_ui.contains_key(&id));
    // Dark stays dark while the camera is away for a moment, and through a gap in its
    // pictures; once they have been gone a while the scene is lit, as it must be when nobody
    // can be seen, while presence still holds what it knew.
    e.pause_presence(181.0);
    assert_eq!(e.presence_state(), PresenceState::Dark);
    e.feed_presence(182.0, None);
    assert_eq!(e.presence_state(), PresenceState::Dark);
    assert_eq!(e.presence_look().shown_level(), 0.0);
    let _ = e.presence_moved();
    e.feed_presence(182.0 + gap::GONE_SECS, None);
    assert_eq!(e.presence_state(), PresenceState::Dark);
    assert_eq!(e.presence_look(), PresenceOutput::default());
    assert!(e.presence_moved(), "the lit scene is drawn");
}

#[test]
fn a_hand_on_the_brightness_pauses_presence_and_rules_until_resume_auto() {
    let mut e = room();
    e.feed_presence(0.0, see(0.5));
    e.feed_presence(11.0, see(0.0));
    assert_eq!(e.presence_state(), PresenceState::Resting);

    // Dimming by hand takes the room over: presence stops resting it.
    assert!(e.ambient_settings(|a| a.level = 0.5));
    let line = e.takeover_line().unwrap();
    assert!(line.starts_with("Manual override active"), "{line}");
    assert!(line.is_ascii());
    assert_eq!(e.presence_look(), PresenceOutput::default());
    assert_eq!(drawn(&e).len(), 2);
    assert!((e.ambient_mix() - e.ambient_wall_mix()).abs() < 1e-12);

    // A rule may not change the scene meanwhile.
    let rule_show = CommandEnvelope::new(Actor::Rule, Command::ShowAmbient { on: true });
    let refused = e.dispatch(rule_show, 12.0).unwrap_err();
    assert!(refused.contains("Manual override"), "{refused}");
    assert!(!e.ambient.asked_for());

    // Presence still follows the room underneath.
    e.feed_presence(20.0, see(0.0));
    assert_eq!(e.presence_state(), PresenceState::Resting);
    assert!(e.presence.takeover.is_some());

    // The phone's Room tab says so, with the line and presence's word.
    let phone = e.remote_ambient().unwrap();
    assert!(phone.override_on);
    assert_eq!(phone.override_line.as_deref(), Some(line.as_str()));
    assert_eq!(phone.presence_state.as_deref(), Some("resting"));

    // Resume Auto hands the room back: resting again, and the rules may act.
    assert!(e.resume_auto());
    let phone = e.remote_ambient().unwrap();
    assert!(!phone.override_on && phone.override_line.is_none());
    assert!(e.presence.takeover.is_none());
    assert!(e.takeover_line().is_none());
    assert_eq!(e.room_mode(), RoomMode::Auto);
    assert!(e.presence_look().clock_only);
    assert!(!e.resume_auto(), "nothing left to resume");
    let rule_hide = CommandEnvelope::new(Actor::Rule, Command::ShowAmbient { on: false });
    assert!(e.dispatch(rule_hide, 21.0).is_ok());
    assert!(e.presence.takeover.is_none(), "a rule is not a hand");
}

#[test]
fn the_room_switch_takes_over_and_auto_hands_it_back() {
    let mut e = room();
    assert_eq!(e.room_mode(), RoomMode::Auto);
    assert!(e.set_room_mode(RoomMode::OnNow));
    let why = e.presence.takeover.as_ref().unwrap().why.clone();
    assert!(why.contains("On Now"), "{why}");
    assert!(e.set_room_mode(RoomMode::Off));
    assert!(e.presence.takeover.is_some());
    assert!(e.set_room_mode(RoomMode::Auto));
    assert!(e.presence.takeover.is_none());

    // A person's command through the bus takes over too.
    let person = CommandEnvelope::new(Actor::Person, Command::ShowAmbient { on: true });
    assert!(e.dispatch(person, 1.0).is_ok());
    assert!(e.presence.takeover.is_some());
    assert!(e.set_room_mode(RoomMode::Auto));

    // With no automation watching the scene there is nothing to override.
    e.project.ambient.presence.enabled = false;
    assert!(!e.automation_watches_ambient());
    assert!(e.set_room_mode(RoomMode::OnNow));
    assert!(e.presence.takeover.is_none());
    // A rule with an ambient action is automation to hold off.
    let mut rule = Rule::preset("nobody_home_blackout").unwrap();
    rule.actions = vec![RuleAction::Ambient { on: false }];
    e.project.rules.push(rule);
    assert!(e.automation_watches_ambient());
}

#[test]
fn an_empty_room_ends_the_override_and_without_a_camera_the_room_is_run_by_hand() {
    let mut e = room();
    e.feed_presence(0.0, see(0.5));
    assert!(e.take_over("a test"));
    e.feed_presence(200.0, see(0.0));
    assert!(e.presence.takeover.is_some(), "200 s empty is not 300");
    e.feed_presence(301.0, see(0.0));
    assert!(e.presence.takeover.is_none());
    assert!(e.status.contains("Nobody in the room"), "{}", e.status);

    // Pictures that stop (a frozen camera) are a gap: presence holds what it knew, and nothing
    // expires.
    assert!(e.take_over("again"));
    e.feed_presence(400.0, None);
    assert!(!e.presence.seeing);
    assert_eq!(e.presence_state(), PresenceState::Dark);
    e.feed_presence(2000.0, None);
    assert!(e.presence.takeover.is_some());
    let line = e.takeover_line().unwrap();
    assert!(!line.contains("ends by itself"), "{line}");

    // No camera at all: presence decides nothing.
    let mut none = room();
    none.feed_presence(0.0, None);
    assert!(!none.presence.seeing);
    assert_eq!(none.presence_state(), PresenceState::Active);
    assert_eq!(none.ambient.presence_output(), PresenceOutput::default());

    // Presence switched off: no camera wanted, and readings are ignored.
    e.project.ambient.presence.enabled = false;
    assert!(!e.presence_wants_camera());
    e.feed_presence(2001.0, see(0.9));
    assert!(!e.presence.seeing);
}

#[test]
fn controllers_take_over_by_address_and_resume_or_override_by_command() {
    let mut e = room();
    for yes in [
        "/ambient/level",
        "/ambient/piece/art/opacity",
        "/ambient/on",
    ] {
        assert!(takes_over(yes), "{yes}");
    }
    for no in [
        "/ambient/presence/enabled",
        "/ambient/resume",
        "/ambient/override",
        "/ambient/sound",
        "/show/blackout",
    ] {
        assert!(!takes_over(no), "{no}");
    }
    assert!(command_takes_over(&Command::ToggleAmbient));
    assert!(!command_takes_over(&Command::GoLive));

    let patch = |a: &str, value: ParamValue| ParamPatch {
        address: a.parse().unwrap(),
        value,
    };
    assert!(e.handle_control(&patch("/ambient/level", ParamValue::Number(0.3)), 1.0));
    assert!(e.presence.takeover.is_some());
    assert!(e.handle_control(&patch("/ambient/resume", ParamValue::Bool(true)), 2.0));
    assert!(e.presence.takeover.is_none());
    assert!(e.handle_control(&patch("/ambient/override", ParamValue::Bool(true)), 3.0));
    assert!(e.presence.takeover.is_some());
    // A button's release does not resume.
    assert!(e.handle_control(&patch("/ambient/resume", ParamValue::Bool(false)), 3.5));
    assert!(e.presence.takeover.is_some());
    assert!(e.handle_control(&patch("/ambient/override", ParamValue::Bool(false)), 4.0));
    assert!(e.presence.takeover.is_none());

    // The presence settings have addresses of their own and do not take over.
    let rest = patch(
        "/ambient/presence/rest_after_secs",
        ParamValue::Number(30.0),
    );
    assert!(e.handle_control(&rest, 5.0));
    assert_eq!(e.project.ambient.presence.rest_after_secs, 30.0);
    assert!(e.presence.takeover.is_none());
}
