//! Tests for trying an automation by hand and putting the room back.

use super::*;
use lumap_core::project::demo_project;
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};

/// An editor whose one rule, "r", does `actions`.
fn with_rule(actions: Vec<RuleAction>) -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(Rule {
        id: "r".into(),
        name: "r".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions,
        cooldown_seconds: 0.0,
    });
    e
}

#[test]
fn a_tried_rule_works_for_real_and_is_put_back() {
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    let (show, now) = (e.project.clone(), Instant::now());
    assert!(!e.can_put_back("r", now));
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.project.blackout && e.can_put_back("r", now));
    assert!(e.put_back_rule("r", now));
    assert_eq!(e.project, show);
    assert!(!e.can_put_back("r", now), "once is enough");
    // And again: the second time is like the first.
    e.try_rule("r", 2.0, now).unwrap();
    assert!(e.project.blackout);
    assert!(e.put_back_rule("r", now));
    assert!(!e.project.blackout);
}

#[test]
fn a_cue_and_the_ambient_scene_are_put_back_too() {
    let mut e = with_rule(vec![
        RuleAction::CueGo { cue: String::new() },
        RuleAction::Ambient { on: true },
    ]);
    e.store_cue("A look", 0.0);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.put_back_rule("r", now));
    assert!(!e.ambient.asked_for());
    assert!(e.cues.since.is_none(), "no cue is left running");
}

#[test]
fn what_a_zone_did_is_put_back() {
    let mut e = with_rule(Vec::new());
    let map = &mut e.project.camera.map;
    let key = lumap_core::cammap::CamKey::Zone {
        zone: "door".into(),
    };
    map.learn(key, "/show/blackout", lumap_core::midimap::MidiMode::Switch);
    let now = Instant::now();
    e.try_zone("door", 1.0, now).unwrap();
    assert!(e.project.blackout);
    assert!(e.put_back_rule(&zone_key("door"), now));
    assert!(!e.project.blackout);
}

#[test]
fn a_running_show_is_not_for_trying_things() {
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    e.enter_show_mode();
    let refused = e.try_rule("r", 1.0, Instant::now());
    assert_eq!(refused, Err(NOT_IN_A_SHOW.into()));
    assert!(!e.project.blackout);
}

#[test]
fn the_way_back_ends_with_time_and_with_the_next_edit() {
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(!e.can_put_back("r", now + PUT_BACK_FOR));
    e.edit(|p| p.surfaces[0].visible = false);
    assert!(!e.can_put_back("r", now), "it would take that edit away");
}

#[test]
fn trying_a_suggestion_for_ten_seconds_restores_project_byte_for_byte() {
    use lumap_core::rules::remap::RuleTargets;
    use lumap_core::rules::suggest::{suggest_for_room, RoomCapabilities};

    let mut e = Editor::new(demo_project(), None);
    let before_toml = toml::to_string(&e.project).unwrap();
    let before_dirty = e.dirty;
    let sug = suggest_for_room(&e.project, &RoomCapabilities::from_project(&e.project));
    let sunset = sug.featured[0].build_rule(&[0, 0], 0, &RuleTargets::of(&e.project));
    let now = Instant::now();

    e.try_preview_rule("suggest:sun_evening", &sunset, 1.0, now)
        .unwrap();
    assert!(e.ambient.asked_for(), "ambient scene turned on for real");
    assert!(
        e.project.rules.is_empty(),
        "preview must not add the rule yet"
    );
    assert!(e.can_put_back("suggest:sun_evening", now + Duration::from_secs(5)));
    assert!(!e.tick_rule_tries(now + Duration::from_secs(5)));

    assert!(e.tick_rule_tries(now + PUT_BACK_FOR));
    assert!(!e.ambient.asked_for());
    assert!(!e.dirty || e.dirty == before_dirty);
    assert_eq!(toml::to_string(&e.project).unwrap(), before_toml);

    // Blackout preview also restores byte-for-byte after 10 seconds.
    let blackout = sug
        .featured
        .iter()
        .find(|c| c.id == "night_schedule")
        .unwrap()
        .build_rule(&[0, 0], 0, &RuleTargets::of(&e.project));
    e.try_preview_rule("suggest:night_schedule", &blackout, 2.0, now)
        .unwrap();
    assert!(e.project.blackout);
    assert!(e.tick_rule_tries(now + PUT_BACK_FOR));
    assert!(!e.project.blackout);
    assert_eq!(toml::to_string(&e.project).unwrap(), before_toml);

    // Refused in show mode with a plain sentence.
    e.enter_show_mode();
    assert_eq!(
        e.try_preview_rule("suggest:sun_evening", &sunset, 3.0, now),
        Err(NOT_IN_A_SHOW.into())
    );
    assert!(!e.ambient.asked_for());
}

/// A rule that changes two things in the show file, each its own step on its own.
fn two_changes() -> Editor {
    with_rule(vec![
        RuleAction::Blackout { on: true },
        RuleAction::ShowSurface {
            surface: "wall-left".into(),
            visible: false,
        },
    ])
}

fn wall_left_visible(e: &Editor) -> bool {
    e.project
        .surfaces
        .iter()
        .find(|s| s.id == "wall-left")
        .unwrap()
        .visible
}

#[test]
fn a_try_is_one_undo_step_and_putting_it_back_takes_it_away() {
    let mut e = two_changes();
    let (show, dirty, steps) = (e.project.clone(), e.dirty, e.history.undo_len());
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.project.blackout && !wall_left_visible(&e));
    assert_eq!(e.history.undo_len(), steps + 1, "two changes, one step");
    assert_eq!(e.history.undo_label(), Some(try_step_name("r").as_str()));
    assert!(e.tick_rule_tries(now + PUT_BACK_FOR));
    assert_eq!(e.project, show);
    assert_eq!(e.history.undo_len(), steps, "nothing left in Undo");
    assert_eq!(e.history.redo_len(), 0, "nor in Redo");
    assert_eq!(e.dirty, dirty);
    assert_eq!(e.status, PUT_BACK_DONE);
}

#[test]
fn an_edit_during_a_try_is_kept_and_the_try_says_so() {
    let mut e = two_changes();
    let steps = e.history.undo_len();
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    e.edit(|p| p.surfaces[0].opacity = 0.25);
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR));
    assert_eq!(e.status, NOT_PUT_BACK_CHANGED);
    assert!(
        e.project.blackout && !wall_left_visible(&e),
        "left as it is"
    );
    assert!(
        (e.project.surfaces[0].opacity - 0.25).abs() < 1e-9,
        "the edit stays"
    );
    assert_eq!(
        e.history.undo_len(),
        steps + 2,
        "the try is one step, the edit one"
    );
    assert!(e.undo());
    assert_eq!(e.history.undo_label(), Some(try_step_name("r").as_str()));
    assert!(e.undo());
    assert!(
        !e.project.blackout && wall_left_visible(&e),
        "one Undo takes the try away"
    );
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR * 2), "said once");
}

#[test]
fn starting_another_try_after_an_edit_says_so_too() {
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    e.edit(|p| p.surfaces[0].opacity = 0.25);
    assert!(!e.restore_any_rule_try());
    assert_eq!(e.status, NOT_PUT_BACK_CHANGED);
    assert!(e.project.blackout);
}

/// Goes live the way the Go live button, the lab and the phone do: through the command bus.
fn go_live(e: &mut Editor) {
    use lumap_core::command::{Actor, Command, CommandEnvelope};
    e.dispatch(CommandEnvelope::new(Actor::Person, Command::GoLive), 1.0)
        .unwrap();
    assert!(e.show_mode);
}

#[test]
fn going_live_puts_a_running_try_back_first_and_says_so() {
    let mut e = two_changes();
    let (show, dirty, steps) = (e.project.clone(), e.dirty, e.history.undo_len());
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.project.blackout && !wall_left_visible(&e));
    go_live(&mut e);
    assert_eq!(
        e.project, show,
        "the show goes live as it was before the try"
    );
    assert_eq!(
        e.history.undo_len(),
        steps,
        "the try's step left Undo with it"
    );
    assert_eq!(e.history.redo_len(), 0, "and is not waiting in Redo");
    assert_eq!(e.dirty, dirty);
    assert!(e.status.contains(PUT_BACK_FOR_THE_SHOW), "{}", e.status);
    assert!(e.status.starts_with("show mode"), "{}", e.status);
    assert!(!e.can_put_back("r", now), "nothing of the try is left");
    // Ten seconds on, live or not, the try does nothing more.
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR));
    e.exit_show_mode();
    let said = e.status.clone();
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR * 2));
    assert_eq!(e.project, show);
    assert_eq!(e.status, said);
}

#[test]
fn a_try_ended_by_going_live_never_rolls_back_what_the_show_did() {
    let mut e = with_rule(vec![
        RuleAction::CueGo { cue: String::new() },
        RuleAction::Blackout { on: true },
    ]);
    e.store_cue("A look", 0.0);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.cues.since.is_some() && e.project.blackout);
    go_live(&mut e);
    assert!(e.cues.since.is_none(), "the try's cue ended with it");
    assert!(!e.project.blackout);
    // The operator runs the show; leaving it later, nothing of the try stops their cue.
    assert!(e.cue_go(0, 2.0));
    let live = e.project.clone();
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR));
    e.exit_show_mode();
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR * 2));
    assert!(e.cues.since.is_some(), "the show's own cue keeps running");
    assert_eq!(e.project, live);
}

#[test]
fn going_live_after_an_edit_keeps_the_try_and_the_edit_and_says_so() {
    let mut e = two_changes();
    let steps = e.history.undo_len();
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    e.edit(|p| p.surfaces[0].opacity = 0.25);
    go_live(&mut e);
    assert!(e.status.contains(NOT_PUT_BACK_CHANGED), "{}", e.status);
    assert!(
        e.project.blackout && !wall_left_visible(&e),
        "left as it is"
    );
    assert!((e.project.surfaces[0].opacity - 0.25).abs() < 1e-9);
    assert_eq!(
        e.history.undo_len(),
        steps + 2,
        "the try one step, the edit one"
    );
    let live = e.project.clone();
    e.exit_show_mode();
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR));
    assert_eq!(e.project, live, "nothing is put back after the show either");
}

#[test]
fn going_live_after_undoing_a_try_by_hand_says_nothing_of_it() {
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.undo());
    go_live(&mut e);
    assert!(!e.project.blackout);
    assert!(!e.status.contains("Not put back"), "{}", e.status);
    assert!(!e.status.contains(PUT_BACK_FOR_THE_SHOW), "{}", e.status);
}

#[test]
fn a_try_undone_by_hand_needs_no_word() {
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.undo());
    assert!(!e.project.blackout);
    let said = e.status.clone();
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR));
    assert_eq!(e.status, said);
}

#[test]
fn what_was_sent_out_is_said_when_putting_back() {
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    // As a Call webhook action does once its call is handed to the worker.
    e.rules.sent_out += 1;
    assert!(e.put_back_rule("r", now));
    assert_eq!(e.status, format!("{PUT_BACK_DONE}{SENT_OUT}"));
    assert!(!e.project.blackout);
}

#[test]
fn a_zone_try_is_one_step_named_like_try_it() {
    let mut e = with_rule(Vec::new());
    let key = lumap_core::cammap::CamKey::Zone {
        zone: "door".into(),
    };
    let map = &mut e.project.camera.map;
    map.learn(key, "/show/blackout", lumap_core::midimap::MidiMode::Switch);
    let steps = e.history.undo_len();
    e.try_zone("door", 1.0, Instant::now()).unwrap();
    assert_eq!(e.history.undo_len(), steps + 1);
    let name = try_step_name(&zone_key("door"));
    assert_eq!(e.history.undo_label(), Some(name.as_str()));
}

/// An editor whose one rule, "r", turns the blackout on and holds it for a minute.
fn held_blackout() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    let mut r = Rule {
        id: "r".into(),
        name: "r".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![RuleAction::Blackout { on: true }],
        cooldown_seconds: 0.0,
    };
    r.set_end_policy(lumap_core::rules::held::RuleEnd::ForMinutes { minutes: 1 });
    e.add_rule(r);
    e
}

#[test]
fn a_held_blackout_left_by_a_try_is_put_back_at_go_live_not_in_the_show() {
    let mut e = held_blackout();
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.project.blackout && e.rules.held.is_holding("r"));
    e.edit(|p| p.surfaces[0].opacity = 0.25);
    go_live(&mut e);
    assert!(
        !e.project.blackout,
        "lifted at Go live, before anyone sees the show"
    );
    assert!(
        !e.rules.held.is_holding("r"),
        "nothing of the try is left to end"
    );
    assert!(e.status.contains(NOT_PUT_BACK_CHANGED), "{}", e.status);
    assert!(e.status.contains(LET_GO.trim()), "{}", e.status);
    assert!(
        (e.project.surfaces[0].opacity - 0.25).abs() < 1e-9,
        "the edit stays"
    );
    // Well past the minute the try held it for, the show is left alone.
    e.tick_rule_watches(70.0);
    assert!(!e.project.blackout);
    assert!((e.project.surfaces[0].opacity - 0.25).abs() < 1e-9);
}

#[test]
fn a_held_blackout_from_a_try_undone_by_hand_is_gone_at_go_live() {
    let mut e = held_blackout();
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.undo());
    assert!(!e.project.blackout);
    go_live(&mut e);
    assert!(
        !e.rules.held.is_holding("r"),
        "the try's hold ended with it"
    );
    assert!(!e.status.contains("Not put back"), "{}", e.status);
    assert!(!e.project.blackout);
    e.tick_rule_watches(70.0);
    assert!(!e.project.blackout, "nothing changes during the show");
}

#[test]
fn a_fader_and_a_cue_go_during_a_try_survive_go_live() {
    use lumap_core::command::{Actor, Command, CommandEnvelope};
    use lumap_core::params::{ParamAddress, ParamValue};
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    e.store_cue("A look", 0.0);
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    // The operator presses GO and moves the Master fader on a controller: neither is a step.
    assert!(e.cue_go(0, 2.0));
    let fader = Command::SetParam {
        address: "/show/master".into(),
        value: ParamValue::Number(0.4),
    };
    e.dispatch(CommandEnvelope::new(Actor::Osc, fader), 2.0)
        .unwrap();
    go_live(&mut e);
    let master = ParamAddress::parse("/show/master").unwrap();
    assert_eq!(e.project.get_param(&master), Some(ParamValue::Number(0.4)));
    assert!(e.cues.since.is_some(), "the operator's cue runs on");
    assert!(e.status.contains(NOT_PUT_BACK_CHANGED), "{}", e.status);
    assert!(!e.status.contains(PUT_BACK_FOR_THE_SHOW), "{}", e.status);
}

#[test]
fn a_save_during_a_try_never_keeps_the_try_as_the_clean_show() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("show.lumap.toml");
    let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
    e.save_as(&path).unwrap();
    let now = Instant::now();
    e.try_rule("r", 1.0, now).unwrap();
    assert!(e.project.blackout);
    e.save().unwrap();
    let disk = Project::load(&path).unwrap();
    assert!(
        !disk.blackout || e.dirty,
        "the try is on disk as the clean show"
    );
    assert!(
        !disk.blackout && !e.project.blackout,
        "put back, then saved"
    );
    assert!(e.status.contains(PUT_BACK_FOR_SAVING), "{}", e.status);
    // Ten seconds on, nothing is left to put back over the saved show.
    assert!(!e.tick_rule_tries(now + PUT_BACK_FOR));
    assert!(!Project::load(&path).unwrap().blackout && !e.project.blackout);
    assert!(!e.dirty);
}

#[test]
fn a_path_light_a_try_turned_on_fades_out_at_go_live() {
    use lumap_core::project::{day_part, Piece};
    // A sleeping room, set up as the night's own tests do (`ambient_night.rs`).
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    let mut evening = Piece::new("evening", &surface, &source);
    evening.hours = Some(day_part("evening").unwrap().hours);
    p.ambient.pieces = vec![evening];
    p.ambient.enabled = true;
    p.ambient.fade_seconds = 1.0;
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(21.0 * 3600.0);
    e.ambient_show(true);
    for now in [0.0, 1.0, 2.0, 5.0] {
        e.tick_show(now);
    }
    e.edit_night_mode("Configure sleep", |cfg| {
        cfg.enabled = true;
        cfg.sleep_after_minutes = 1;
        cfg.orientation_sliver = false;
        cfg.movement_wakes_at_night = true;
    });
    e.enter_follower_zone("bed", 10.0);
    let _ = e.tick_night_mode(10.0, Some(21.0));
    assert!(e.tick_night_mode(90.0, Some(21.0)).asleep);
    e.sources.set_time(100.0);
    assert!(
        e.path_light_remaining_secs(100.0) <= 0.0,
        "no Path Light yet"
    );
    e.add_rule(Rule {
        id: "r".into(),
        name: "r".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![RuleAction::PathLight {
            duration_secs: 120.0,
            max_luminance: 0.1,
            warmth: 0.9,
            surfaces: Vec::new(),
        }],
        cooldown_seconds: 0.0,
    });
    e.try_rule("r", 100.0, Instant::now()).unwrap();
    assert!(
        e.path_light_remaining_secs(100.0) > 60.0,
        "the try lit the floor"
    );
    go_live(&mut e);
    assert!(
        e.path_light_remaining_secs(100.0) <= 8.0 + 1e-6,
        "fading out, not lit for two more minutes: {}",
        e.path_light_remaining_secs(100.0)
    );
}
