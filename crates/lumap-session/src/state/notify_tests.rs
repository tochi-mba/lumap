#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use lumap_core::rules::{Rule, RuleAction};
use lumap_sources::live_input::notices::{FakeFeed, FeedState, Incoming};

fn note(title: &str) -> Notification {
    Notification::new("mail", title, "body")
}

/// Nothing holds the wall, and the app may show its words.
fn calm() -> Moment {
    Moment {
        shows: Shows::Words,
        ..Moment::default()
    }
}

/// Picks `shows` for `app`, as a person does once it is on the list.
fn pick(e: &mut Editor, app: &str, shows: Shows) {
    e.meet_notice_app(app);
    let key = lumap_core::notice_manners::app_key(app);
    assert!(e.choose_notice_app(&key, shows), "{app}");
}

fn rule(id: &str, topic: &str, actions: Vec<RuleAction>) -> Rule {
    Rule {
        id: id.into(),
        name: id.into(),
        enabled: true,
        trigger: RuleTrigger::Notification {
            topic: topic.into(),
        },
        conditions: Vec::new(),
        run_during_show: true,
        actions,
        cooldown_seconds: 0.0,
    }
}

#[test]
fn the_same_again_is_dropped_until_the_window_passes() {
    let mut g = NoticeGate::default();
    let web = NoticeOrigin::Web;
    assert!(matches!(
        g.judge(web, &note("Hi"), calm(), 1.0),
        Verdict::Pass(_)
    ));
    // Another source, same words: a mirrored message shows once.
    assert_eq!(
        g.judge(NoticeOrigin::System, &note("hi"), calm(), 3.0),
        Verdict::Same
    );
    assert_eq!(g.held_back, 1);
    assert!(matches!(
        g.judge(web, &note("Hi"), calm(), 1.0 + SAME_WITHIN + 0.5),
        Verdict::Pass(_)
    ));
    // On purpose: never dropped as the same.
    assert!(matches!(
        g.judge(NoticeOrigin::Hand, &note("Hi"), calm(), 10.0),
        Verdict::Pass(_)
    ));
    // Words-less notices are told apart by topic.
    let bell = Notification::new("doorbell", "", "");
    let alarm = Notification::new("alarm", "", "");
    assert!(matches!(
        g.judge(web, &bell, calm(), 20.0),
        Verdict::Pass(_)
    ));
    assert!(matches!(
        g.judge(web, &alarm, calm(), 20.0),
        Verdict::Pass(_)
    ));
    assert_eq!(g.judge(web, &bell, calm(), 21.0), Verdict::Same);
}

#[test]
fn a_flood_is_held_back_until_its_window_passes() {
    let mut g = NoticeGate::default();
    for i in 0..FLOOD_MAX {
        let v = g.judge(NoticeOrigin::Osc, &note(&format!("n{i}")), calm(), 1.0);
        assert!(matches!(v, Verdict::Pass(_)), "{i}");
    }
    assert_eq!(
        g.judge(NoticeOrigin::Osc, &note("one more"), calm(), 2.0),
        Verdict::Flood
    );
    assert!(matches!(
        g.judge(NoticeOrigin::Hand, &note("by hand"), calm(), 2.0),
        Verdict::Pass(_)
    ));
    assert!(matches!(
        g.judge(
            NoticeOrigin::Osc,
            &note("later"),
            calm(),
            1.0 + FLOOD_WINDOW + 0.5
        ),
        Verdict::Pass(_)
    ));
}

#[test]
fn the_route_keeps_the_wall_quiet_in_a_show_and_rules_off_their_own() {
    let mut g = NoticeGate::default();
    let route = |g: &mut NoticeGate, o, m, t| match g.judge(o, &note(&format!("{t}")), m, t) {
        Verdict::Pass(r) => r,
        v => panic!("{v:?}"),
    };
    let show = Moment {
        show_running: true,
        ..calm()
    };
    let r = route(&mut g, NoticeOrigin::Web, show, 1.0);
    assert!(!r.wall && r.rules && r.share_words);
    let allowed = Moment {
        show_allows: true,
        ..show
    };
    assert!(route(&mut g, NoticeOrigin::Web, allowed, 2.0).wall);
    let dark = Moment {
        blackout: true,
        ..calm()
    };
    assert!(!route(&mut g, NoticeOrigin::Web, dark, 3.0).wall);
    let own = route(&mut g, NoticeOrigin::Rule, calm(), 4.0);
    assert!(own.wall && !own.rules);
    assert!(!route(&mut g, NoticeOrigin::System, calm(), 5.0).share_words);
}

#[test]
fn origins_follow_their_actors() {
    assert_eq!(NoticeOrigin::from_actor(Actor::Person), NoticeOrigin::Hand);
    assert_eq!(NoticeOrigin::from_actor(Actor::Mcp), NoticeOrigin::Agent);
    assert_eq!(
        NoticeOrigin::from_actor(Actor::PhoneRemote),
        NoticeOrigin::Phone
    );
    assert_eq!(NoticeOrigin::from_actor(Actor::Midi), NoticeOrigin::Osc);
    assert_eq!(NoticeOrigin::from_actor(Actor::Rule), NoticeOrigin::Rule);
    assert_eq!(NoticeOrigin::System.label(), "computer");
    assert_eq!(NoticeOrigin::Web.label(), "webhook");
}

#[test]
fn a_computer_notification_fires_rules_and_reaches_the_wall_without_sharing_its_words() {
    let mut e = Editor::new(demo_project(), None);
    e.companion_settings(|c| c.enabled = true);
    let feed = FakeFeed::new(FeedState::Listening);
    e.pump_system_notices(&feed, 0.5);
    assert!(!feed.wanted(), "no rule listens yet");
    pick(&mut e, "Discord", Shows::Words);
    e.add_rule(rule(
        "chat",
        "discord",
        vec![RuleAction::Rumble {
            spec: "heavy".into(),
        }],
    ));
    let before = notices::newest();
    feed.send(Incoming::words(
        "Discord",
        "Sam pinged",
        "secret plans 7f3a",
    ));
    assert_eq!(e.pump_system_notices(&feed, 1.0), 1);
    assert!(feed.wanted(), "a notification rule starts the reader");
    assert!(e.game.pending_rumble.is_some(), "the rule fired");
    let wall: Vec<_> = notices::since(before)
        .into_iter()
        .filter(|n| n.body == "secret plans 7f3a")
        .collect();
    assert_eq!(wall.len(), 1, "the banner and glow get it");
    assert_eq!(wall[0].app, "Discord");
    let rec = e.rules.recent.front().unwrap();
    assert_eq!((rec.title.as_str(), rec.body.as_str()), ("Discord", ""));
    assert_eq!(rec.fired_rules, 1);
    let ev = e.companion.events.back().unwrap();
    assert!(!ev.message.contains("Sam"), "{}", ev.message);
    assert!(ev.data.as_ref().unwrap().get("body").is_none());
    // The same toast twice (Windows writes some twice): once.
    feed.send(Incoming::words(
        "Discord",
        "Sam pinged",
        "secret plans 7f3a",
    ));
    assert_eq!(e.pump_system_notices(&feed, 2.0), 0);
    assert_eq!(e.rules.recent.len(), 1);
}

#[test]
fn a_rule_that_sends_a_notification_cannot_set_itself_off() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(rule(
        "echo",
        "*",
        vec![RuleAction::Param {
            address: "/notify/echo".into(),
            value: ParamValue::Text("again".into()),
        }],
    ));
    pick(&mut e, "mail", Shows::Words);
    let fired = e.receive_notice(NoticeOrigin::Web, note("start"), None, 1.0);
    assert_eq!(fired, Some(1));
    assert!(e.rules.recent.len() <= 2, "{:?}", e.rules.recent);
    assert_eq!(e.rules.recent.front().unwrap().title, "start");
}

#[test]
fn osc_and_direct_notifications_take_the_same_road() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(Rule::preset("notification_rumble").unwrap());
    let n = e.dispatch_notification(Notification::new("doorbell", "Door", ""), 1.0);
    assert_eq!(n, 1);
    assert_eq!(e.rules.recent.front().unwrap().title, "Door");
    let out = e
        .dispatch(
            lumap_core::command::CommandEnvelope::new(
                Actor::Lab,
                lumap_core::command::Command::DispatchNotification {
                    topic: "doorbell".into(),
                    title: "Door".into(),
                    body: String::new(),
                },
            ),
            2.0,
        )
        .unwrap();
    assert!(out.ok);
    assert_eq!(e.rules.recent.len(), 2, "the direct one was by hand");
    let again = e
        .dispatch(
            lumap_core::command::CommandEnvelope::new(
                Actor::Lab,
                lumap_core::command::Command::DispatchNotification {
                    topic: "doorbell".into(),
                    title: "Door".into(),
                    body: String::new(),
                },
            ),
            3.0,
        )
        .unwrap();
    assert!(again.message.unwrap().contains("held back"));
    assert_eq!(e.rules.recent.len(), 2);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod focus_tests {
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_core::project::{demo_project, Output, Surface};
    use lumap_core::warp::{Quad, WarpKind};

    fn two_wall_editor() -> Editor {
        let mut p = demo_project();
        p.outputs = vec![Output {
            id: "out1".into(),
            width: 1920,
            height: 1080,
            enabled: true,
            ..p.outputs[0].clone()
        }];
        let base_surface = p.surfaces[0].clone();
        let mk = |id: &str, x0: f64, x1: f64| Surface {
            id: id.into(),
            output: "out1".into(),
            source: p.sources[0].id.clone(),
            warp: WarpKind::Quad(Quad {
                corners: [
                    Vec2::new(x0, 0.1),
                    Vec2::new(x1, 0.1),
                    Vec2::new(x1, 0.9),
                    Vec2::new(x0, 0.9),
                ],
            }),
            ..base_surface.clone()
        };
        p.surfaces = vec![mk("left", 0.05, 0.35), mk("right", 0.65, 0.95)];
        Editor::new(p, None)
    }

    #[test]
    fn focus_freezes_non_pinned_followers_and_resumes_cleanly_on_exit() {
        let mut e = two_wall_editor();
        let src = e.project.sources[0].id.clone();
        let slot_id = e.add_follower_slot("Primary", &src);
        let pinned_id = e.add_follower_slot("Pinned", &src);
        assert!(e.pin_follower_slot(&pinned_id, Some("left")));
        e.feed_follower_position(Some([0.15, 0.5]), 1.0);
        assert_eq!(
            e.follower_current_surface(&slot_id).as_deref(),
            Some("left")
        );
        assert!(e.set_focus_enabled(true));
        assert!(e.focus_should_freeze_followers());
        e.feed_follower_position(Some([0.85, 0.5]), 2.0);
        assert_eq!(
            e.follower_current_surface(&slot_id).as_deref(),
            Some("left")
        );
        assert!(e.set_focus_enabled(false));
        assert!(!e.focus_should_freeze_followers());
        assert_eq!(
            e.follower_current_surface(&slot_id).as_deref(),
            Some("right")
        );
        assert_eq!(
            e.follower_current_surface(&pinned_id).as_deref(),
            Some("left")
        );
    }

    #[test]
    fn focus_downgrades_casual_wall_toast_to_dot_but_keeps_safety_alerts_visible() {
        let mut e = Editor::new(demo_project(), None);
        let now = Instant::now();
        assert!(e.set_focus_enabled(true));
        let computer = tempfile::tempdir().unwrap();
        e.use_this_computer_in(computer.path());
        e.edit_focus("Mark safety", |c| c.safety_sources = vec!["safety".into()]);
        assert_eq!(
            e.dispatch_wall_toast("mail", "Sam sent a photo", [90, 180, 255], 3000, now),
            WallToastOutcome::CornerDot
        );
        assert!(e.active_wall_toast(now).is_none());
        match e.active_wall_toast_or_dot(now) {
            WallToastDisplay::CalmDot(dot) => {
                assert_eq!((dot.count, dot.summary.as_str()), (1, "Sam sent a photo"));
            }
            other => panic!("expected calm corner dot, got {other:?}"),
        }
        assert_eq!(
            e.dispatch_wall_toast(
                "safety",
                "Overheat warning on Projector 1",
                [240, 80, 80],
                4000,
                now
            ),
            WallToastOutcome::Banner
        );
        assert!(e.active_wall_toast(now).is_some());
        assert!(matches!(
            e.active_wall_toast_or_dot(now),
            WallToastDisplay::Banner { .. }
        ));
    }

    #[test]
    fn receive_notice_softens_casual_wall_toast_and_preserves_safety_alert_in_focus() {
        let mut e = Editor::new(demo_project(), None);
        assert!(e.set_focus_enabled(true));
        let computer = tempfile::tempdir().unwrap();
        e.use_this_computer_in(computer.path());
        e.edit_focus("Mark safety", |c| c.safety_sources = vec!["alarm".into()]);
        let before = notices::newest();
        e.receive_notice(
            NoticeOrigin::Web,
            Notification::new("chat", "Alex", "Lunch?"),
            None,
            1.0,
        );
        assert!(notices::since(before)
            .into_iter()
            .all(|n| n.body != "Lunch?"));
        assert_eq!(e.focus_toast_indicator().unwrap().count, 1);
        e.receive_notice(
            NoticeOrigin::Web,
            Notification::new("alarm", "Smoke alarm", "Hallway sensor triggered"),
            None,
            2.0,
        );
        assert!(notices::since(before)
            .into_iter()
            .any(|n| n.body == "Hallway sensor triggered"));
    }

    #[test]
    fn words_never_make_a_personal_notification_a_safety_alert() {
        let mut e = Editor::new(demo_project(), None);
        e.set_keep_personal_on_phone(true);
        let computer = tempfile::tempdir().unwrap();
        e.use_this_computer_in(computer.path());
        e.edit_focus("Mark safety", |c| {
            c.safety_sources = vec!["Smoke alarm".into()];
        });
        let before = notices::newest();
        // A bank's one-time code and an urgent chat message, worded like alarms, from sources
        // nobody marked: both stay on the phone, whatever they say.
        for (at, app, title, body) in [
            (
                1.0,
                "Bank",
                "Your security code is 4821",
                "Urgent: fire alarm emergency",
            ),
            (
                2.0,
                "Messages",
                "URGENT warning",
                "smoke leak critical error",
            ),
        ] {
            e.receive_notice(
                NoticeOrigin::System,
                Notification::new(app, title, body),
                None,
                at,
            );
        }
        assert!(notices::since(before)
            .into_iter()
            .all(|n| !n.title.contains("4821") && n.body != "smoke leak critical error"));
        assert_eq!(e.private_phone_inbox().len(), 2);
        // The same during Focus: a corner dot at most, never the words.
        assert!(e.set_focus_enabled(true));
        e.receive_notice(
            NoticeOrigin::Web,
            Notification::new("chat", "Security code 7310", "urgent"),
            None,
            5.0,
        );
        assert!(notices::since(before)
            .into_iter()
            .all(|n| !n.title.contains("7310")));
        // The marked source breaks through, whatever it says.
        e.receive_notice(
            NoticeOrigin::Web,
            Notification::new("smoke alarm", "Hallway", "Sensor triggered"),
            None,
            6.0,
        );
        assert!(notices::since(before)
            .into_iter()
            .any(|n| n.body == "Sensor triggered"));
        assert_eq!(e.private_phone_inbox().len(), 3);
    }

    #[test]
    fn companion_instant_hush_all_roads_and_night_show_game_focus_gates() {
        let mut e = Editor::new(demo_project(), None);
        e.project.companion.enabled = true;
        e.set_companion_talk_policy(TalkPolicy::NowAndThen);
        assert!(e.companion_speak_first(UnpromptedReason::OwnerTimer, "Timer finished", 1.0));
        assert!(e.companion.speech.is_some());
        assert!(e.handle_companion_phrase("shh", HushSource::TypedText, 1.1));
        assert!(e.companion.speech.is_none());
        assert!(e.companion.turn_effects.nod);
        assert!(e.companion_quiet_status().is_some());
        e.call_companion_back();
        assert_eq!(e.companion_quiet_status(), None);
        e.set_night_mode(true);
        assert!(!e.companion_speak_first(UnpromptedReason::OwnerDoorbell, "Doorbell", 2.0));
        e.set_night_mode(false);
        e.set_focus_enabled(true);
        assert!(!e.companion_speak_first(UnpromptedReason::OwnerDoorbell, "Doorbell", 3.0));
        e.set_focus_enabled(false);
        assert!(e.companion_speak_first(UnpromptedReason::OwnerDoorbell, "Doorbell", 4.0));
    }
}

mod timers_done_tests {
    use super::*;
    use lumap_core::room_clock::Zone;
    use lumap_sources::audio::mixer::{ClipDecoder, MixedAudioOut, BLOCK_FRAMES};
    use std::sync::Arc;

    /// A show at noon with the companion on, set to `policy`, and the room's sound.
    fn show(policy: TalkPolicy) -> (Editor, Arc<MixedAudioOut>) {
        let decoder: ClipDecoder = Arc::new(|_| Err("no files in this test".to_string()));
        let out = Arc::new(MixedAudioOut::headless(decoder));
        let mut e = Editor::new(demo_project(), None);
        e.fixed_clock_secs = Some(12.0 * 3600.0);
        e.project.companion.enabled = true;
        e.project.companion.speak_audio = false;
        e.use_room_mixer(Arc::clone(&out));
        e.set_companion_talk_policy(policy);
        (e, out)
    }

    /// Sets `timers` that are already due, lets the room's clock tick, and gives what is said.
    fn timers_end(e: &mut Editor, timers: usize) -> Option<String> {
        let wall = e.project.surfaces[0].id.clone();
        for _ in 0..timers {
            e.add_memory_pin(&wall, [0.5, 0.5], "Pasta", None, Some(1_000), None)
                .unwrap();
        }
        e.tick_rule_clock_at(2_000.0, Some(Zone::fixed(0)), 0.0);
        e.companion.speech.as_ref().map(|s| s.text.clone())
    }

    #[test]
    fn a_timer_rings_whatever_is_chosen_and_is_spoken_of_only_now_and_then() {
        for (policy, said) in [
            (TalkPolicy::OnlyWhenAsked, None),
            (TalkPolicy::NowAndThen, Some("Your timer is done.")),
            (TalkPolicy::NeverSpeaks, None),
        ] {
            let (mut e, out) = show(policy);
            assert_eq!(timers_end(&mut e, 1).as_deref(), said, "{policy:?}");
            let _ = out.render_block(BLOCK_FRAMES);
            assert_eq!(out.active_channels(), 1, "it rings: {policy:?}");
        }
        let (mut e, _out) = show(TalkPolicy::NowAndThen);
        assert_eq!(
            timers_end(&mut e, 2).as_deref(),
            Some("Your timers are done.")
        );
    }

    #[test]
    fn a_timer_is_not_spoken_of_in_a_hush_or_over_an_answer() {
        let (mut e, _out) = show(TalkPolicy::NowAndThen);
        e.hush_companion(60.0, HushSource::CardButton);
        assert_eq!(timers_end(&mut e, 1), None);
        // The card's own button is a second hush, kept apart from the first.
        let (mut e, _out) = show(TalkPolicy::NowAndThen);
        e.companion.tell.quiet_until = Some(Instant::now() + Duration::from_secs(3600));
        assert_eq!(timers_end(&mut e, 1), None);

        let (mut e, _out) = show(TalkPolicy::NowAndThen);
        e.apply_companion_command(lumap_core::companion::CompanionCommand::Say {
            text: "It is noon.".into(),
            mood: None,
            duration: Some(60.0),
            speak: Some(false),
        });
        assert_eq!(timers_end(&mut e, 1).as_deref(), Some("It is noon."));
    }

    #[test]
    fn a_timer_is_not_spoken_of_live_over_a_recording_or_over_a_person() {
        let hold: [fn(&mut Editor); 4] = [
            |e| e.show_mode = true,
            |e| e.recording = true,
            |e| e.project.blackout = true,
            |e| e.companion.turn.start_listening(None),
        ];
        for (i, hold) in hold.into_iter().enumerate() {
            let (mut e, _out) = show(TalkPolicy::NowAndThen);
            hold(&mut e);
            assert_eq!(timers_end(&mut e, 1), None, "{i}");
        }
    }
}

mod second_screen_tests {
    use super::*;
    use lumap_core::companion::CompanionCommand;
    use lumap_core::project::demo_project;

    #[test]
    fn keep_personal_on_phone_routes_notices_and_companion_replies_off_wall() {
        let mut e = Editor::new(demo_project(), None);
        e.project.companion.enabled = true;
        e.set_keep_personal_on_phone(true);
        let note = Notification::new("Bank", "Code 4821", "Secret transfer");
        e.receive_notice(NoticeOrigin::System, note, None, 10.0);
        assert_eq!(e.private_phone_inbox()[0].title, "Code 4821");
        assert_eq!(
            e.wall_private_badge().as_deref(),
            Some("1 private note on phone")
        );
        assert_eq!(
            e.rules.wall_toast.as_ref().unwrap().0,
            "1 private note on phone"
        );
        e.apply_companion_command(CompanionCommand::Say {
            text: "Secret appointment at 3 PM.".into(),
            mood: None,
            duration: Some(10.0),
            speak: Some(true),
        });
        e.push_companion_render_state(12.0);
        let render = e.companion.shared.lock().unwrap().clone();
        assert!(!render.speaking && render.card.is_none());
        assert_eq!(render.speech.as_deref(), Some("2 private notes on phone"));
        assert!(e.set_focus_enabled(true));
        e.push_companion_render_state(12.0);
        assert_eq!(e.companion.shared.lock().unwrap().speech, None);
        assert_eq!(e.wall_private_badge(), None);
        assert_eq!(e.private_phone_inbox().len(), 2);
    }
}
