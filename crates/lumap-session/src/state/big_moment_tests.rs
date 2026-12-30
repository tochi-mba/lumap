//! The one way to ask a room effect for its big moment.

#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::RoomEffect;
use lumap_core::project::{demo_project, RoomTuning, Source};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};

/// The demo show with each room effect of `wall` on one of its surfaces, in order, and its
/// other surfaces hidden.
fn show(wall: &[(&str, RoomEffect, &str)]) -> Editor {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.edit(|p| {
        for s in &mut p.surfaces {
            s.visible = false;
        }
        for (i, (id, effect, projector)) in wall.iter().enumerate() {
            p.sources.push(Source {
                id: (*id).into(),
                kind: SourceKind::Room {
                    projector: (*projector).into(),
                    effect: *effect,
                    color: [1.0; 4],
                    speed: 1.0,
                    text: String::new(),
                    tuning: RoomTuning::default(),
                },
            });
            p.surfaces[i].source = (*id).into();
            p.surfaces[i].visible = true;
        }
    }));
    e.dirty = false;
    e
}

fn send(e: &mut Editor, address: &str, value: ParamValue) -> bool {
    let address = ParamAddress::parse(address).unwrap();
    e.handle_control(&ParamPatch { address, value }, 0.0)
}

#[test]
fn an_effect_asked_a_hundred_times_a_second_does_one_moment_after_another() {
    let mut e = show(&[("arcs", RoomEffect::RoomArcs, "left")]);
    let start = Instant::now();
    let mut seen = Vec::new();
    for i in 0..1000 {
        let now = start + Duration::from_millis(10) * i;
        if e.call_moment("arcs", now).unwrap() {
            seen.push(i);
            assert_eq!(e.moments.asked_at("arcs"), Some(now), "at once");
        }
        assert!(e.moment("arcs", now).unwrap().busy);
    }
    assert_eq!(seen, [0, 300, 600, 900]);
    let after = start + Duration::from_secs(20);
    assert!(!e.moment("arcs", after).unwrap().busy);
}

#[test]
fn different_effects_take_turns_and_everything_at_once_is_one_flash() {
    let wall = [
        ("arcs", RoomEffect::RoomArcs, "left"),
        ("gold", RoomEffect::Kintsugi, "left"),
        ("flies", RoomEffect::Fireflies, "left"),
    ];
    let mut e = show(&wall);
    let start = Instant::now();
    let mut times = Vec::new();
    for (id, _, _) in wall {
        assert!(e.call_moment(id, start).unwrap());
        times.push(e.moments.asked_at(id).unwrap());
    }
    // Never more than three in a second, whoever asks for them.
    assert_eq!(times, [start, start + APART, start + APART * 2]);
    assert!(APART * 3 > Duration::from_secs(1));

    let later = start + Duration::from_secs(10);
    assert!(e.call_every_moment(later).unwrap());
    for (id, _, _) in wall {
        assert_eq!(e.moments.asked_at(id), Some(later), "{id}");
    }
    // Everything runs: nothing to do, and no reason to complain.
    assert_eq!(e.call_every_moment(later + APART), Ok(false));
}

#[test]
fn one_effect_over_two_projectors_is_asked_as_one() {
    let wall = [
        ("arcs-l", RoomEffect::RoomArcs, "left"),
        ("arcs-r", RoomEffect::RoomArcs, "right"),
        ("gold", RoomEffect::Kintsugi, "right"),
    ];
    let mut e = show(&wall);
    let now = Instant::now();
    let names: Vec<String> = e
        .moments_on_the_wall(now)
        .into_iter()
        .map(|m| m.name)
        .collect();
    assert_eq!(names, ["Tesla arcs", "Kintsugi"], "one button for the pair");
    assert!(e.call_moment("arcs-r", now).unwrap());
    assert_eq!(e.moments.asked_at("arcs-l"), Some(now));
    assert_eq!(e.moments.asked_at("gold"), None);
    assert!(e.moment("arcs-l", now).unwrap().busy);
    // Set up differently they are two, told apart by their ids.
    e.edit(|p| {
        let s = p.sources.iter_mut().find(|s| s.id == "arcs-r").unwrap();
        if let SourceKind::Room { speed, .. } = &mut s.kind {
            *speed = 2.0;
        }
    });
    let named = e.moment("arcs-r", now).unwrap().name;
    assert_eq!(named, "Tesla arcs (arcs-r)");
}

#[test]
fn a_press_nobody_would_see_says_why() {
    let mut e = show(&[
        ("arcs", RoomEffect::RoomArcs, "left"),
        ("snow", RoomEffect::Snow, "left"),
    ]);
    let now = Instant::now();
    // An effect with no moment gets no button at all.
    if RoomEffect::Snow.moment().is_none() {
        assert_eq!(e.moment("snow", now), None);
        let why = e.call_moment("snow", now).unwrap_err();
        assert!(why.contains("no big moment"), "{why}");
    }
    assert_eq!(e.moment("grid", now), None);
    assert!(e.call_moment("grid", now).is_err() && e.call_moment("nobody", now).is_err());

    e.edit(|p| p.surfaces[0].visible = false);
    assert!(e.moment("arcs", now).unwrap().cannot.is_some());
    assert!(e.call_moment("arcs", now).unwrap_err().contains("surface"));
    e.edit(|p| {
        p.surfaces[0].visible = true;
        p.blackout = true;
    });
    assert!(e.call_moment("arcs", now).unwrap_err().contains("blacked"));
    assert!(e.call_every_moment(now).unwrap_err().contains("blacked"));
    e.edit(|p| {
        p.blackout = false;
        let s = p.sources.iter_mut().find(|s| s.id == "arcs").unwrap();
        if let SourceKind::Room { speed, .. } = &mut s.kind {
            *speed = 0.0;
        }
    });
    assert!(e.call_moment("arcs", now).unwrap_err().contains("speed 0"));
    assert_eq!(
        e.moments.asked_at("arcs"),
        None,
        "none of them was saved up"
    );
}

#[test]
fn a_controller_a_cue_list_and_the_phone_ask_with_no_step_in_undo() {
    let mut e = show(&[("arcs", RoomEffect::RoomArcs, "left")]);
    let steps = e.history.undo_len();
    let (one, zero) = (ParamValue::Number(1.0), ParamValue::Number(0.0));
    // A button's letting go is heard and does nothing.
    assert!(send(&mut e, "/source/arcs/moment", zero.clone()));
    assert_eq!(e.moments.asked_at("arcs"), None);
    // In a live show too, from everyone who may set a value.
    e.enter_show_mode();
    for (actor, to) in [
        (Actor::Osc, "/source/arcs/moment"),
        (Actor::Midi, EVERY),
        (Actor::PhoneRemote, "/source/arcs/moment"),
        (Actor::Person, EVERY),
    ] {
        e.moments = Asked::default();
        let command = Command::SetParam {
            address: to.into(),
            value: one.clone(),
        };
        e.dispatch(CommandEnvelope::new(actor, command), 0.0)
            .unwrap();
        assert!(e.moments.asked_at("arcs").is_some(), "{to}");
    }
    e.exit_show_mode();
    assert_eq!(e.history.undo_len(), steps);
    assert!(!e.dirty, "nothing to save");
    // Refused, the sender hears the reason.
    let command = Command::SetParam {
        address: address("nobody"),
        value: one,
    };
    let why = e
        .dispatch(CommandEnvelope::new(Actor::Osc, command), 0.0)
        .unwrap_err();
    assert!(why.contains("no content called nobody"), "{why}");
    assert_eq!(e.status, why);
}

#[test]
fn a_rule_and_a_wall_button_ask_for_it_too() {
    let mut e = show(&[("arcs", RoomEffect::RoomArcs, "left")]);
    let asks = |effect: &str| RuleAction::EffectMoment {
        effect: effect.into(),
    };
    for (id, effect) in [("all", ""), ("one", "arcs"), ("gone", "nobody")] {
        e.add_rule(Rule {
            id: id.into(),
            name: id.into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: false,
            actions: vec![asks(effect)],
            cooldown_seconds: 0.0,
        });
    }
    let steps = e.history.undo_len();
    for rule in ["all", "one"] {
        e.moments = Asked::default();
        e.test_rule(rule, 1.0);
        assert!(e.moments.asked_at("arcs").is_some(), "{rule}");
    }
    assert_eq!(e.history.undo_len(), steps, "nothing to undo");
    e.test_rule("gone", 2.0);
    let said = e.rules.engine.trace("gone").unwrap().line(2.0);
    assert!(said.contains("no content called nobody"), "{said}");

    e.moments = Asked::default();
    e.execute_wall_rule_action(&asks(""), 3.0).unwrap();
    assert!(e.moments.asked_at("arcs").is_some());
}

#[test]
fn a_cue_brings_it_once_its_look_stands_and_keeps_it_when_the_look_is_saved_again() {
    let mut e = show(&[("arcs", RoomEffect::RoomArcs, "left")]);
    e.store_cue("Finale", 2.0);
    let steps = e.history.undo_len();
    assert!(e.set_cue_brings_moment(0, true) && e.cue_brings_moment(0));
    assert_eq!(e.history.undo_len(), steps + 1);
    // Saving the look into the cue again keeps it, and it is no change of the look.
    assert!(crate::plain_words::cue_changes(&e, 0).is_empty());
    e.edit(|p| p.surfaces[0].opacity = 0.5);
    assert!(e.update_cue(0) && e.cue_brings_moment(0));

    assert!(e.cue_go(0, 10.0));
    e.tick_cues(11.0);
    assert_eq!(e.moments.asked_at("arcs"), None, "still fading in");
    e.tick_cues(12.1);
    let asked = e.moments.asked_at("arcs");
    assert!(asked.is_some());
    e.tick_cues(12.2);
    assert_eq!(e.moments.asked_at("arcs"), asked, "once");
    // Stopped half way, it does not come.
    e.moments = Asked::default();
    e.cue_go(0, 20.0);
    e.cue_stop();
    e.tick_cues(30.0);
    assert_eq!(e.moments.asked_at("arcs"), None);
    assert!(e.set_cue_brings_moment(0, false) && !e.cue_brings_moment(0));
}

#[test]
fn a_look_with_a_big_moment_is_asked_like_an_effect_and_the_show_is_not_changed() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.edit(|p| {
        for s in &mut p.surfaces {
            s.visible = false;
        }
        let look = lumap_core::looks::find("Christmas tree").unwrap();
        assert!(look.apply(p, "wall-left"));
        p.surface_mut("wall-left").unwrap().visible = true;
    }));
    let id = "look-christmas-tree";
    e.dirty = false;
    let token = |e: &Editor| match &e.project.source(id).unwrap().kind {
        SourceKind::Generator { own, .. } => own.moment_token,
        other => panic!("{other:?}"),
    };
    let steps = e.history.undo_len();
    let now = Instant::now();
    let moment = e.moment(id, now).unwrap();
    assert_eq!(
        (moment.name.as_str(), moment.cannot),
        ("Christmas tree", None)
    );
    assert!(e.call_moment(id, now).unwrap());
    assert_eq!(token(&e), 1, "the look is told");
    assert!(
        !e.dirty && e.history.undo_len() == steps,
        "no edit of the show"
    );
    // It is let finish its story: longer than an effect takes.
    assert!(!e.call_moment(id, now + Duration::from_secs(5)).unwrap());
    assert_eq!(token(&e), 1);
    // With everything on the wall, and from other apps.
    let later = now + Duration::from_secs(8);
    assert_eq!(e.moments_on_the_wall(later).len(), 1);
    assert!(e.call_every_moment(later).unwrap());
    assert_eq!(token(&e), 2);
    // Undo of an edit before it does not take the calls back.
    e.edit(|p| p.blackout = true);
    e.edit(|p| p.blackout = false);
    e.undo();
    assert_eq!(token(&e), 2);
    // A look without one says so.
    let why = e.call_moment("grid", later).unwrap_err();
    assert!(why.contains("no big moment"), "{why}");
    e.project.blackout = false;
    let scheduled = later + Duration::from_secs(8);
    e.put_moment(id, scheduled);
    e.tick_look_moments(scheduled.checked_sub(Duration::from_millis(1)).unwrap());
    assert_eq!(token(&e), 2, "the look waits for its turn");
    e.tick_look_moments(scheduled);
    assert_eq!(token(&e), 3, "the look starts when its turn arrives");
}
