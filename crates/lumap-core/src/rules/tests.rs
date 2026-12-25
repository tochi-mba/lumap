#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn a_shake_rule_fires_on_a_shake_and_nothing_else() {
    let t = RuleTrigger::GamepadShake;
    assert!(t.matches(&RuleEvent::GamepadShake));
    assert!(!t.matches(&RuleEvent::RoomActive));
    assert!(!RuleTrigger::RoomActive.matches(&RuleEvent::GamepadShake));
    assert!(!RuleTrigger::GamepadButton {
        button: "north".into()
    }
    .matches(&RuleEvent::GamepadShake));
    assert_eq!(t.kind_label(), "Controller shaken");
    assert_eq!(t.summary(), "Controller shaken");
    // It is kept in the show file like every trigger.
    let text = toml::to_string(&t).unwrap_or_default();
    assert!(text.contains("gamepad_shake"), "{text}");
    let back: RuleTrigger = toml::from_str(&text).unwrap_or(RuleTrigger::WifiLost);
    assert_eq!(back, t);
    // A shake really detected fires it.
    let mut d = shake::ShakeDetector::default();
    let fired = (0..60u32).any(|i| {
        let g = if i % 10 < 5 { 2.5 } else { 0.5 };
        d.feed(f64::from(i) * 0.01, [0.0, g, 0.0])
    });
    assert!(fired);
}
use crate::project::Project;

#[test]
fn wildcard_and_topic_rules_match_and_rate_limit_cleanly() {
    let rules = vec![
        Rule::preset("notification_rumble").unwrap(),
        Rule::preset("doorbell").unwrap(),
    ];
    let mut engine = RuleEngine::default();
    let event = RuleEvent::Notification(Notification::new(
        "doorbell",
        "Front Door",
        "Package delivered",
    ));

    let hit1 = engine.evaluate(&rules, &event, 10.0);
    assert_eq!(hit1.len(), 2, "both wildcard and doorbell rules fire");
    assert!(hit1[0].notification.is_some());

    // Inside cooldown (10.2 s): neither fires again.
    assert!(engine.evaluate(&rules, &event, 10.2).is_empty());

    // After 1.5 s (11.6 s): notification_rumble fires again while doorbell (2.0 s) still cools down.
    let hit2 = engine.evaluate(&rules, &event, 11.6);
    assert_eq!(hit2.len(), 1);
    assert_eq!(hit2[0].rule_id, "notification_rumble");
}

#[test]
fn all_presets_round_trip_through_project_toml() {
    let p = Project {
        rules: Rule::presets(),
        ..Project::default()
    };
    assert_eq!(p.rules.len(), 14);
    for id in [
        "sunset_evening",
        "messages_hallway",
        "battery_low_status",
        "nobody_home_blackout",
        "friday_night_mix",
        "night_standup_path_light",
    ] {
        assert!(Rule::preset(id).is_some(), "missing preset {id}");
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.lumap.toml");
    p.save(&path).unwrap();
    let loaded = Project::load(&path).unwrap();
    assert_eq!(loaded.rules, p.rules);
}

#[test]
fn disabled_rule_never_fires_on_event_but_can_be_manual_tested() {
    let mut rule = Rule::preset("urgent_alert").unwrap();
    rule.enabled = false;
    let mut engine = RuleEngine::default();
    let ev = RuleEvent::Notification(Notification::new("alert", "Smoke", ""));
    assert!(engine.evaluate(&[rule.clone()], &ev, 1.0).is_empty());

    let tested = engine.trigger_one(&rule, Some(Notification::new("alert", "Test", "")), 2.0);
    assert_eq!(tested.rule_id, "urgent_alert");
    assert_eq!(tested.actions.len(), 3);
    assert_eq!(engine.last_fired("urgent_alert"), Some(2.0));
}

#[test]
fn fake_triggers_and_clock_events_fire_matching_presets() {
    let presets = [
        Rule::preset("sunset_evening").unwrap(),
        Rule::preset("messages_hallway").unwrap(),
        Rule::preset("battery_low_status").unwrap(),
        Rule::preset("nobody_home_blackout").unwrap(),
        Rule::preset("friday_night_mix").unwrap(),
    ];
    let mut engine = RuleEngine::default();
    let idle = RuleContext {
        hour: 21,
        ambient_on: true,
        show_running: false,
        sun_up: false,
    };
    assert_eq!(
        engine
            .evaluate_with_context(
                &presets,
                &RuleEvent::SunEvent {
                    event: "sunset".into()
                },
                &idle,
                10.0,
            )
            .len(),
        1
    );
    assert_eq!(
        engine
            .evaluate_with_context(
                &presets,
                &RuleEvent::BatteryLow {
                    percent: 15,
                    charging: false,
                    from: Some(21),
                },
                &idle,
                20.0,
            )
            .len(),
        1
    );
    // Charging suppresses battery-low rule.
    assert!(engine
        .evaluate_with_context(
            &presets,
            &RuleEvent::BatteryLow {
                percent: 10,
                charging: true,
                from: None,
            },
            &idle,
            90.0,
        )
        .is_empty());
    // Friday 21:00 fires Friday mix; Saturday 21:00 does not.
    assert_eq!(
        engine
            .evaluate_with_context(
                &presets,
                &RuleEvent::ClockTick {
                    weekday: "Friday".into(),
                    hour: 21,
                    minute: 0,
                },
                &idle,
                100.0,
            )
            .len(),
        1
    );
    assert!(engine
        .evaluate_with_context(
            &presets,
            &RuleEvent::ClockTick {
                weekday: "Saturday".into(),
                hour: 21,
                minute: 0,
            },
            &idle,
            200.0,
        )
        .is_empty());
}

#[test]
fn conditions_and_show_guard_control_rule_firing() {
    let mut rule = Rule::preset("nobody_home_blackout").unwrap();
    let mut engine = RuleEngine::default();
    let running = RuleContext {
        hour: 21,
        ambient_on: false,
        show_running: true,
        sun_up: false,
    };
    assert!(engine
        .evaluate_with_context(
            &[rule.clone()],
            &RuleEvent::RoomEmpty {
                minutes: 60,
                from: 59
            },
            &running,
            300.0,
        )
        .is_empty());

    rule.run_during_show = true;
    rule.conditions = vec![RuleCondition::TimeBetween {
        start_hour: 20,
        end_hour: 6,
    }];
    assert_eq!(
        engine
            .evaluate_with_context(
                &[rule],
                &RuleEvent::RoomEmpty {
                    minutes: 60,
                    from: 59
                },
                &running,
                400.0
            )
            .len(),
        1
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn every_trigger_matches_its_own_event_and_nothing_else() {
    let pairs: Vec<(RuleTrigger, RuleEvent)> = vec![
        (
            RuleTrigger::Notification { topic: "*".into() },
            RuleEvent::Notification(Notification::new("a", "b", "")),
        ),
        (
            RuleTrigger::CueGo { cue: "c1".into() },
            RuleEvent::CueGo {
                id: "c1".into(),
                name: "One".into(),
            },
        ),
        (
            RuleTrigger::AmbientChanged { on: true },
            RuleEvent::AmbientChanged { on: true },
        ),
        (
            RuleTrigger::CameraZone {
                zone: "door".into(),
            },
            RuleEvent::CameraZone {
                zone: "DOOR".into(),
            },
        ),
        (
            RuleTrigger::HandGesture {
                gesture: "pinch".into(),
            },
            RuleEvent::HandGesture {
                gesture: "pinch".into(),
            },
        ),
        (
            RuleTrigger::GamepadButton {
                button: "south".into(),
            },
            RuleEvent::GamepadButton {
                button: "south".into(),
            },
        ),
        (
            RuleTrigger::DayPart {
                part: "evening".into(),
            },
            RuleEvent::DayPart {
                part: "evening".into(),
            },
        ),
        (
            RuleTrigger::SunEvent {
                event: "sunrise".into(),
            },
            RuleEvent::SunEvent {
                event: "sunrise".into(),
            },
        ),
        (
            RuleTrigger::Schedule {
                weekday: None,
                hour: 7,
                minute: 30,
            },
            RuleEvent::ClockTick {
                weekday: "Tuesday".into(),
                hour: 7,
                minute: 30,
            },
        ),
        (
            RuleTrigger::BatteryLow { threshold_pct: 20 },
            RuleEvent::BatteryLow {
                percent: 20,
                charging: false,
                from: None,
            },
        ),
        (RuleTrigger::WifiLost, RuleEvent::WifiLost),
        (
            RuleTrigger::RoomEmpty { minutes: 5 },
            RuleEvent::RoomEmpty {
                minutes: 6,
                from: 4,
            },
        ),
        (
            RuleTrigger::MusicChanged {
                playing: Some(false),
                song: String::new(),
            },
            RuleEvent::MusicChanged {
                playing: false,
                song: "x".into(),
            },
        ),
        (RuleTrigger::ProjectorMoved, RuleEvent::ProjectorMoved),
        (
            RuleTrigger::Presence {
                state: "resting".into(),
            },
            RuleEvent::Presence {
                state: "resting".into(),
            },
        ),
        (RuleTrigger::RoomActive, RuleEvent::RoomActive),
    ];
    for (i, (trigger, _)) in pairs.iter().enumerate() {
        for (j, (_, event)) in pairs.iter().enumerate() {
            assert_eq!(
                trigger.matches(event),
                i == j,
                "{} vs {event:?}",
                trigger.summary()
            );
        }
        assert!(!trigger.kind_label().is_empty());
    }
}

#[test]
fn battery_and_quiet_room_fire_once_at_the_crossing() {
    let low = RuleTrigger::BatteryLow { threshold_pct: 20 };
    let at = |percent, from| RuleEvent::BatteryLow {
        percent,
        charging: false,
        from,
    };
    assert!(low.matches(&at(19, Some(21))));
    assert!(!low.matches(&at(18, Some(19))), "already low: no repeat");
    assert!(!low.matches(&at(25, Some(30))));
    let empty = RuleTrigger::RoomEmpty { minutes: 60 };
    let quiet = |minutes, from| RuleEvent::RoomEmpty { minutes, from };
    assert!(empty.matches(&quiet(60, 59)));
    assert!(empty.matches(&quiet(62, 58)), "skipped minutes still cross");
    assert!(!empty.matches(&quiet(61, 60)));
    assert!(!empty.matches(&quiet(30, 29)));
}

#[test]
fn new_summaries_read_plainly() {
    assert_eq!(
        RuleTrigger::Presence { state: "*".into() }.summary(),
        "Presence changes"
    );
    assert_eq!(
        RuleTrigger::Presence {
            state: "dark".into()
        }
        .summary(),
        "Room turns dark"
    );
    assert_eq!(RuleTrigger::RoomActive.summary(), "Someone comes in");
    assert_eq!(RuleCondition::SunIs { up: false }.summary(), "After sunset");
    assert_eq!(
        RuleAction::AmbientPreset {
            preset: "Warm room".into()
        }
        .summary(),
        "Atmosphere Warm room"
    );
    assert_eq!(
        RuleAction::StylePack {
            pack: crate::style_pack::StylePack::Neon
        }
        .summary(),
        "Style pack Neon"
    );
    assert_eq!(
        RuleAction::AmbientPieceVisible {
            piece: "clock".into(),
            visible: false
        }
        .summary(),
        "Hide piece clock"
    );
    assert_eq!(
        RuleAction::CreatureAct {
            creature: String::new(),
            pose: "greet".into()
        }
        .summary(),
        "Pet greet"
    );
    assert_eq!(
        RuleAction::CreatureAct {
            creature: "mote".into(),
            pose: "sit".into()
        }
        .summary(),
        "Pet mote sit"
    );
    let moment = |effect: &str| RuleAction::EffectMoment {
        effect: effect.into(),
    };
    assert_eq!(moment("").summary(), "Big moment now");
    assert_eq!(moment("arcs").summary(), "Big moment of arcs");
}

#[test]
fn a_rules_pause_goes_on_while_the_computer_sleeps() {
    let mut rule = Rule::preset("urgent_alert").unwrap();
    rule.enabled = true;
    rule.cooldown_seconds = 3600.0;
    let rules = [rule];
    let ev = RuleEvent::Notification(Notification::new("alert", "Smoke", ""));
    let mut engine = RuleEngine::default();
    assert_eq!(engine.evaluate(&rules, &ev, 10.0).len(), 1);
    engine.missed(600.0);
    assert!(engine.evaluate(&rules, &ev, 11.0).is_empty());
    // Asleep for the rest of the hour: the pause is over, though show time hardly moved.
    engine.missed(3000.0);
    assert_eq!(engine.evaluate(&rules, &ev, 12.0).len(), 1);
}
