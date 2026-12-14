#![allow(clippy::unwrap_used)]

use super::*;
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
    assert_eq!(p.rules.len(), 11);
    for id in [
        "sunset_evening",
        "messages_hallway",
        "battery_low_status",
        "nobody_home_blackout",
        "friday_night_mix",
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
    };
    assert!(engine
        .evaluate_with_context(
            &[rule.clone()],
            &RuleEvent::RoomEmpty { minutes: 60 },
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
                &RuleEvent::RoomEmpty { minutes: 60 },
                &running,
                400.0
            )
            .len(),
        1
    );
}

#[test]
fn room_empty_fires_once_per_spell_at_its_own_minute() {
    let trigger = RuleTrigger::RoomEmpty { minutes: 15 };
    let at = |minutes| RuleEvent::RoomEmpty { minutes };
    assert!(!trigger.matches(&at(14)));
    assert!(trigger.matches(&at(15)));
    assert!(!trigger.matches(&at(16)), "not again every minute after");
    assert!(!trigger.matches(&RuleEvent::WifiLost));
}
