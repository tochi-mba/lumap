//! A night in a dark room, by the clock: what is held, what is let through, who lifts it, and
//! what is said about it.

use super::*;
use crate::state::ambient_studio::RoomMode;
use crate::state::cast::CastRequest;
use crate::state::notify::{NoticeOrigin, WallToastDisplay};
use lumap_core::cast_rules::CastKind;
use lumap_core::command::Actor;
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::{demo_project, Piece, Source};
use lumap_core::rules::{Notification, Rule, RuleAction};
use std::time::Duration;

/// A room whose wall is `grey` all over, with a rule that does `actions` for any notification.
fn bedroom(grey: f32, actions: Vec<RuleAction>) -> Editor {
    let mut p = demo_project();
    for o in &mut p.outputs {
        (o.width, o.height) = (64, 36);
    }
    p.sources.push(Source {
        id: "card".into(),
        kind: SourceKind::Solid {
            color: [grey, grey, grey, 1.0],
        },
    });
    for s in &mut p.surfaces {
        s.source = "card".into();
        (s.opacity, s.level) = (1.0, 1.0);
    }
    let mut e = Editor::new(p, None);
    e.add_rule(Rule {
        id: "bell".into(),
        name: "Someone at the door".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: true,
        actions,
        cooldown_seconds: 0.0,
    });
    e
}

fn white_flash() -> RuleAction {
    RuleAction::FlashSurface {
        surface: "wall-left".into(),
        rgb: [255; 3],
        duration_ms: 4000,
    }
}

/// Runs the frames of `secs` seconds from `now` with the clock at `hour`; returns the time.
fn run(e: &mut Editor, hour: f64, now: f64, secs: f64) -> f64 {
    e.fixed_clock_secs = Some(hour * 3600.0);
    let frames = (secs * 2.0).round() as u32;
    for frame in 0..=frames {
        let t = now + f64::from(frame) * 0.5;
        e.sources.set_time(t);
        e.tick_show(t);
        let _ = wall(e);
    }
    now + secs
}

/// The wall as it is lit now.
fn wall(e: &mut Editor) -> lumap_render::RgbaImage {
    e.sources.poll_now();
    let scene = crate::helpers::scene_for_companion(e, "left", true).unwrap();
    lumap_render::software::render(&scene)
}

fn brightest(img: &lumap_render::RgbaImage) -> u8 {
    img.pixels()
        .flat_map(|p| [p.0[0], p.0[1], p.0[2]])
        .max()
        .unwrap()
}

/// Sends a notification from `topic` at `now`, and returns the wall two seconds later.
fn ring(e: &mut Editor, topic: &str, now: f64) -> lumap_render::RgbaImage {
    e.sources.set_time(now);
    e.dispatch_notification(Notification::new(topic, topic, "now"), now);
    e.sources.set_time(now + 2.0);
    wall(e)
}

fn bell_says(e: &Editor, now: f64) -> String {
    lumap_core::rules::trace::line(e.rules.engine.trace("bell"), now)
}

fn toast_light(e: &Editor) -> u8 {
    match e.active_wall_toast_or_dot(Instant::now() + Duration::from_millis(300)) {
        WallToastDisplay::Banner { light_byte, .. } => light_byte,
        other => panic!("a toast, not {other:?}"),
    }
}

/// The least light a held thing has, as a channel, with one for rounding.
fn floor_byte() -> u8 {
    (QUIET_FLOOR * 255.0).ceil() as u8 + 1
}

#[test]
fn in_a_whole_night_no_frame_is_brighter_than_the_scene_and_the_floor() {
    let mut e = bedroom(0.05, vec![white_flash()]);
    let mut now = 0.0;
    for half in 0..=18 {
        let hour = (22.0 + f64::from(half) * 0.5).rem_euclid(24.0);
        now = run(&mut e, hour, now, 4.0);
        let plain = wall(&mut e);
        let lit = ring(&mut e, "doorbell", now);
        now += 6.0;
        if (22.0..23.0).contains(&hour) {
            assert!(brightest(&lit) > 200, "{hour}: as ever in the evening");
            continue;
        }
        // At seven the held light only starts to come back.
        if hour >= 7.0 {
            continue;
        }
        assert_ne!(plain.as_raw(), lit.as_raw(), "{hour}: it is still seen");
        for (a, b) in lit.pixels().zip(plain.pixels()) {
            for k in 0..3 {
                assert!(
                    a.0[k] <= b.0[k].max(floor_byte()),
                    "{hour}: {a:?} over {b:?}"
                );
            }
        }
        assert!(
            bell_says(&e, now).ends_with("held to a glow: quiet until 7:00"),
            "{}",
            bell_says(&e, now)
        );
    }
    // By day it is as it was the evening before.
    now = run(&mut e, 9.0, now, 70.0);
    assert!(brightest(&ring(&mut e, "doorbell", now)) > 200);
    assert_eq!(bell_says(&e, now), "Fired just now");
}

#[test]
fn a_held_flash_is_about_as_bright_as_the_wall_already_is() {
    let mut e = bedroom(0.6, vec![white_flash()]);
    let now = run(&mut e, 2.0, 0.0, 8.0);
    let plain = brightest(&wall(&mut e));
    let lit = brightest(&ring(&mut e, "doorbell", now));
    assert!(lit <= plain, "{lit} over {plain}");
    let light = e.light_allowed(RoomKind::Flash, false);
    assert!(light > QUIET_FLOOR + 0.05, "{light}: not the floor");
}

#[test]
fn a_toast_a_lamp_and_a_buzz_are_held_too() {
    let mut e = Editor::new(demo_project(), None);
    let mut rule = Rule::preset("notification_rumble").unwrap();
    rule.id = "bell".into();
    e.add_rule(rule);
    let bell = || Notification::new("doorbell", "Front door", "Visitor");
    let now = run(&mut e, 3.0, 0.0, 4.0);
    e.dispatch_notification(bell(), now);
    let by_wall = (f32::from(brightest(&wall(&mut e))) + 1.0).max(f32::from(floor_byte()));
    assert!(f32::from(toast_light(&e)) <= by_wall && toast_light(&e) < 255);
    let (rgb, blink, _) = e.rules.notice_lightbar.unwrap();
    assert!(!blink, "a steady glow, not a blink");
    assert!(rgb.iter().all(|c| *c < 255), "{rgb:?}");
    assert!(e.game.pending_rumble.is_none(), "a pad on a table is loud");
    let says = bell_says(&e, now);
    assert!(says.contains("kept silent: quiet until 7:00"), "{says}");
    let held = e.quiet_held_line().unwrap();
    assert!(
        held.starts_with("Held ") && held.ends_with("at 3:00."),
        "{held}"
    );

    let now = run(&mut e, 12.0, now, 70.0);
    e.dispatch_notification(bell(), now);
    assert_eq!(toast_light(&e), 255);
    assert!(e.rules.notice_lightbar.unwrap().1, "by day it blinks");
    assert!(e.game.pending_rumble.is_some());
}

#[test]
fn a_rules_buzz_goes_through_the_command_bus_once_and_not_while_it_is_held() {
    let buzz = |spec: &str| RuleAction::Rumble { spec: spec.into() };
    // Whether each buzz a rule sent was done, oldest first.
    let sent = |e: &Editor| -> Vec<bool> {
        let log = e.bus.recent_audit().iter();
        log.filter(|a| a.actor == Actor::Rule && a.says == "set /game/rumble")
            .map(|a| a.accepted)
            .collect()
    };
    let mut e = bedroom(0.0, vec![buzz("heavy")]);
    let now = run(&mut e, 3.0, 0.0, 4.0);
    e.dispatch_notification(Notification::new("doorbell", "Door", "one"), now);
    assert!(e.game.pending_rumble.is_none());
    assert!(sent(&e).is_empty(), "held, so never sent");
    assert_eq!(
        e.quiet_held_line().as_deref(),
        Some("Held once: Someone at the door at 3:00.")
    );

    let now = run(&mut e, 12.0, now, 70.0);
    e.ambient_on_since = Some(1.0);
    e.dispatch_notification(Notification::new("doorbell", "Door", "two"), now);
    assert!(e.game.pending_rumble.is_some());
    assert_eq!(e.ambient_on_since, Some(1.0), "the room still idles");
    assert_eq!(sent(&e), [true], "once, in the log");

    // A buzz lumap does not know is said at the rule, not lost without a word.
    e.game.pending_rumble = None;
    e.project.rules[0].actions = vec![buzz("wobble")];
    let now = now + 60.0;
    e.dispatch_notification(Notification::new("doorbell", "Door", "three"), now);
    assert!(e.game.pending_rumble.is_none());
    assert_eq!(sent(&e), [true, false]);
    let says = bell_says(&e, now);
    assert!(says.contains("/game/rumble"), "{says}");
}

#[test]
fn a_smoke_alarm_is_never_held_and_wakes_a_sleeping_room() {
    let toast = RuleAction::WallToast {
        text: String::new(),
        duration_ms: 4000,
    };
    let mut e = bedroom(0.0, vec![toast, white_flash()]);
    let computer = tempfile::tempdir().unwrap();
    e.use_this_computer_in(computer.path());
    e.edit_focus("Mark safety", |c| {
        c.safety_sources = vec!["Smoke alarm".into()];
    });
    let now = run(&mut e, 3.0, 0.0, 4.0);
    // Its words do not make it one.
    assert!(brightest(&ring(&mut e, "Chat", now)) <= floor_byte());
    assert!(toast_light(&e) < 255);
    assert!(brightest(&ring(&mut e, "smoke alarm", now + 5.0)) > 200);
    assert_eq!(toast_light(&e), 255);

    // Asleep at noon, outside every quiet hour.
    e.edit_night_mode("Sleep", |c| {
        c.enabled = true;
        c.sleep_after_minutes = 1;
    });
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    e.enter_follower_zone("bed", 100.0);
    for t in [
        100.0, 170.0, 200.0, 201.0, 202.0, 203.0, 204.0, 205.0, 206.0, 207.0,
    ] {
        e.sources.set_time(t);
        e.tick_night_mode(t, Some(12.0));
    }
    assert!(e.night_status().asleep && e.is_quiet());
    assert_eq!(e.quiet_state(), QuietState::Asleep);
    assert!(e.is_silent(RoomKind::Sound) && e.is_silent(RoomKind::Voice));
    assert_eq!(
        brightest(&ring(&mut e, "Chat", 208.0)),
        0,
        "under the sleep"
    );
    let says = bell_says(&e, 208.0);
    assert!(says.contains("kept dark: the room is asleep"), "{says}");
    ring(&mut e, "smoke alarm", 212.0);
    assert!(!e.night_status().asleep, "it wakes the room");
    assert_eq!(toast_light(&e), 255);
}

#[test]
fn the_one_thing_picked_is_let_through_and_undo_takes_the_pick_back() {
    let mut e = bedroom(0.0, vec![white_flash()]);
    assert!(e.edit_quiet_hours(|q| q.let_through = "doorbell".into()));
    let now = run(&mut e, 23.5, 0.0, 4.0);
    assert!(brightest(&ring(&mut e, "doorbell", now)) > 200);
    assert!(brightest(&ring(&mut e, "Mail", now + 5.0)) <= floor_byte());
    // A rule can be the one, by its name.
    assert!(e.edit_quiet_hours(|q| q.let_through = "Someone at the door".into()));
    assert!(brightest(&ring(&mut e, "Mail", now + 10.0)) > 200);
    assert!(e.undo() && e.undo());
    assert_eq!(e.quiet_hours(), &QuietHours::default());
    assert!(brightest(&ring(&mut e, "doorbell", now + 15.0)) <= floor_byte());
}

#[test]
fn what_can_be_picked_is_what_this_room_hears() {
    let mut e = bedroom(0.0, Vec::new());
    let ids = |e: &Editor| -> Vec<String> {
        let all = e.quiet_exceptions();
        all.into_iter().map(|(id, _)| id).collect()
    };
    assert_eq!(ids(&e), ["doorbell"], "a rule for anything names nothing");
    e.project.rules[0].trigger = RuleTrigger::Notification {
        topic: "Washing machine".into(),
    };
    for topic in ["mail", "DOORBELL", "Mail"] {
        e.dispatch_notification(Notification::new(topic, "x", topic), 1.0);
    }
    e.edit_quiet_hours(|q| q.let_through = "Baby monitor".into());
    assert_eq!(
        ids(&e),
        ["doorbell", "Washing machine", "Mail", "Baby monitor"]
    );
}

#[test]
fn an_outside_call_is_let_through_by_its_own_name() {
    let mut e = Editor::new(demo_project(), None);
    e.edit_quiet_hours(|q| q.let_through = "doorbell".into());
    let call = |id: &str| RuleEvent::InboundHook {
        hook_id: id.into(),
        payload_json: "{}".into(),
    };
    e.note_what_comes(Some(&call("doorbell")));
    assert!(e.rules.quiet.through);
    e.note_what_comes(Some(&call("washing")));
    assert!(!e.rules.quiet.through);
    e.note_what_comes(Some(&call("doorbell")));
    e.note_what_comes(None);
    assert!(!e.rules.quiet.through, "for that one call only");
}

#[test]
fn it_is_lifted_for_one_night_and_can_be_taken_back() {
    let mut e = bedroom(0.0, vec![white_flash()]);
    let mut now = run(&mut e, 23.5, 0.0, 4.0);
    assert_eq!(e.quiet_state(), QuietState::Until("7:00".into()));
    let steps = e.history.undo_len();
    assert!(e.lift_quiet_for_tonight());
    assert_eq!(e.history.undo_len(), steps, "nothing of the show changed");
    assert_eq!(e.quiet_state(), QuietState::Lifted("7:00".into()));
    now = run(&mut e, 1.0, now, 4.0);
    assert!(!e.is_quiet(), "over midnight too");
    assert!(
        brightest(&ring(&mut e, "doorbell", now)) > 200,
        "a party at one"
    );
    assert!(e.keep_quiet_again());
    assert!(e.is_quiet() && !e.keep_quiet_again());
    assert!(e.lift_quiet_for_tonight());
    now = run(&mut e, 7.5, now + 5.0, 2.0);
    assert_eq!(e.quiet_state(), QuietState::Open);
    now = run(&mut e, 23.2, now, 4.0);
    assert!(e.is_quiet(), "the next night is quiet again");
    // From a controller, and asked for in the evening before it starts.
    let send = |e: &mut Editor, on: f64, now: f64| {
        let address = ParamAddress::parse("/ambient/quiet").unwrap();
        let value = ParamValue::Number(on);
        e.handle_control(&ParamPatch { address, value }, now)
    };
    assert!(send(&mut e, 0.0, now) && !e.is_quiet());
    assert!(send(&mut e, 1.0, now) && e.is_quiet());
    now = run(&mut e, 8.0, now, 2.0);
    now = run(&mut e, 21.0, now, 2.0);
    assert!(send(&mut e, 0.0, now));
    run(&mut e, 2.0, now, 2.0);
    assert!(!e.is_quiet());
    assert!(!crate::state::ambient_presence::takes_over(
        "/ambient/quiet"
    ));
}

#[test]
fn a_show_and_a_scene_turned_on_in_the_night_lift_it() {
    let mut e = bedroom(0.0, vec![white_flash()]);
    for name in ["one", "two"] {
        e.store_cue(name, 0.0);
    }
    let mut now = run(&mut e, 1.0, 0.0, 4.0);
    assert!(e.is_quiet());
    assert!(e.cue_go(0, now));
    now = run(&mut e, 1.0, now, 4.0);
    assert_eq!(e.quiet_state(), QuietState::Show("7:00".into()));
    assert!(brightest(&ring(&mut e, "doorbell", now)) > 200);
    e.cue_stop();

    // On Now pressed at one in the morning is somebody who wants light.
    e.project.ambient.pieces = vec![Piece::new("lamp", "wall-left", "card")];
    now = run(&mut e, 1.0, now + 5.0, 4.0);
    assert!(e.is_quiet());
    assert!(e.set_room_mode(RoomMode::OnNow));
    assert!(!e.is_quiet());
    now = run(&mut e, 1.5, now, 4.0);
    assert!(!e.is_quiet(), "while it stays on");
    now = run(&mut e, 8.0, now, 4.0);
    // Left on, it does not keep the next night loud.
    run(&mut e, 23.5, now, 4.0);
    assert_eq!(e.room_mode(), RoomMode::OnNow);
    assert!(e.is_quiet());
}

#[test]
fn a_cast_a_notice_and_the_companion_are_dimmed_and_say_so() {
    let mut e = bedroom(0.0, Vec::new());
    e.project.sources.push(Source {
        id: "glow".into(),
        kind: SourceKind::NoticeGlow {
            color: [1.0; 4],
            peak: 0.6,
            speed: 2.5,
            passes: 1,
            wide: 8.0,
            images: false,
            style: lumap_core::project::BannerStyle::Rich,
        },
    });
    let now = run(&mut e, 4.0, 0.0, 4.0);
    let mail = Notification::new("Mail", "Hello", "there");
    e.receive_notice(NoticeOrigin::Hand, mail, None, now);
    let kept = "(held to a glow: quiet until 7:00)";
    assert!(e.status.ends_with(kept), "{}", e.status);
    let cast = CastRequest {
        cast_id: None,
        kind: CastKind::Url,
        surface_id: "wall-left".into(),
        payload: "https://example.com/menu".into(),
        title: Some("Menu".into()),
        policy_override: None,
        now_s: now,
    };
    e.cast_onto_surface(cast).unwrap();
    let kept = "-> wall-left, held to a glow: quiet until 7:00";
    assert!(e.status.ends_with(kept), "{}", e.status);

    let light = f64::from(e.light_allowed(RoomKind::Cast, false));
    let scene = crate::helpers::scene_for_companion(&mut e, "left", false).unwrap();
    let held = e.held_look(now).unwrap();
    for (id, source, dimmed) in [
        ("ambient-piece-cast-link-1", "card", true),
        (COMPANION_SURFACE_ID, "card", true),
        (COMPANION_BUBBLE_SURFACE_ID, "card", true),
        ("a-banner", "glow", true),
        ("wall-left", "card", false),
    ] {
        let mut scene = scene.clone();
        scene.draws.truncate(1);
        (scene.draws[0].id, scene.draws[0].source_id) = (id.into(), source.into());
        scene.draws[0].tint = [1.0; 3];
        held.lay_on(&mut scene, &e.project);
        let want = if dimmed { light } else { 1.0 };
        assert!((scene.draws[0].tint[0] - want).abs() < 1e-6, "{id}");
    }
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    run(&mut e, 12.0, now, 70.0);
    assert_eq!(e.held_look(now + 70.0), None, "nothing is touched by day");
}

#[test]
fn sounds_and_the_voice_are_off_and_say_why() {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.project.companion.speak_audio = true;
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    assert!(!e.companion_voice_silenced(0.0));
    assert_eq!(e.voice_quiet_words(), None);
    e.fixed_clock_secs = Some(23.0 * 3600.0);
    assert!(e.companion_voice_silenced(0.0));
    assert_eq!(
        e.voice_quiet_words().as_deref(),
        Some("No voice: quiet until 7:00")
    );
    assert!(e.companion_listener_line().contains("not spoken"));
    assert!(!e.play_soundboard_sfx(Some("wall-left"), None, "bell"));
    assert_eq!(e.status, "The sound was kept silent: quiet until 7:00.");
}

#[test]
fn a_blackout_stays_black_and_is_what_is_said() {
    let mut e = bedroom(0.3, vec![white_flash()]);
    let now = run(&mut e, 3.0, 0.0, 4.0);
    e.edit(|p| p.blackout = true);
    assert_eq!(brightest(&ring(&mut e, "doorbell", now)), 0);
    let says = bell_says(&e, now);
    assert!(says.ends_with("the room is blacked out"), "{says}");
    assert_eq!(e.quiet_held_line(), None, "the blackout did it");
}

#[test]
fn the_light_comes_back_slowly_in_the_morning_and_at_once_by_hand() {
    let mut e = bedroom(0.0, Vec::new());
    let mut now = run(&mut e, 6.9, 0.0, 4.0);
    let held = e.light_allowed(RoomKind::Cast, false);
    assert!((held - QUIET_FLOOR).abs() < 1e-6, "{held}");
    now = run(&mut e, 7.0, now, 6.0);
    let soon = e.light_allowed(RoomKind::Cast, false);
    assert!(soon > held && soon < 0.4, "{soon}");
    now = run(&mut e, 7.1, now, 60.0);
    assert_eq!(e.light_allowed(RoomKind::Cast, false), 1.0);
    now = run(&mut e, 23.0, now, 4.0);
    assert!((e.light_allowed(RoomKind::Cast, false) - QUIET_FLOOR).abs() < 1e-6);
    e.lift_quiet_for_tonight();
    run(&mut e, 23.1, now, 4.0);
    assert_eq!(e.light_allowed(RoomKind::Cast, false), 1.0);
}
