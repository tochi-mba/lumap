use super::*;
use lumap_core::cammap::Gesture;
use lumap_core::geom::Vec2;
use lumap_core::presence::PresenceConfig;
use lumap_core::project::{demo_project, SourceKind};
use lumap_core::rules::{Outcome, RuleCondition, RuleEnd};
use lumap_sources::live_input::device_status::{Phone, Power, Reading, Wifi};
use std::time::Duration;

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

fn doer(id: &str, actions: Vec<RuleAction>) -> Rule {
    Rule {
        actions,
        ..listener(id, RuleTrigger::Notification { topic: "*".into() })
    }
}

/// The rules' clock at local day `day` (counted from 1970) and `hour`.
fn tick_clock(e: &mut Editor, day: i64, hour: f64, now_s: f64) {
    let utc = (day * 86_400) as f64 + hour * 3600.0;
    e.tick_rule_clock_at(utc, Some(lumap_core::room_clock::Zone::fixed(0)), now_s);
}

fn fired(e: &Editor, id: &str) -> bool {
    e.rules.engine.last_fired(id).is_some()
}

fn reading(percent: u8, plugged: bool, wifi: bool) -> Reading {
    Reading {
        laptop: Some(Power { percent, plugged }),
        wifi: Some(Wifi {
            connected: wifi,
            signal: Some(80),
            mbps: None,
            ssid: None,
        }),
        phone: Phone::NotLinked,
        energy_saver: false,
    }
}

#[test]
fn notification_fires_controller_rumble_lightbar_flash_and_wall_toast() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(Rule::preset("notification_rumble").unwrap());

    let count = e.dispatch_notification(
        Notification::new("doorbell", "Front Door", "Visitor waiting"),
        10.0,
    );
    assert_eq!(count, 1);
    assert!(e.game.pending_rumble.is_some());
    assert!(e.rules.notice_lightbar.is_some());
    assert_eq!(e.rules.recent.len(), 1);
    assert_eq!(e.rules.recent[0].fired_rules, 1);

    let toast = e.active_wall_toast(Instant::now() + Duration::from_millis(250));
    assert!(toast.is_some());
    assert_eq!(toast.unwrap().0, "Front Door: Visitor waiting");

    let (_, on, off) = e.eval_lamp(10.0);
    assert_eq!(e.game.lamp_owner, "Notification");
    assert_eq!((on, off), (22, 22));
}

#[test]
fn blackout_suppresses_haptics_lightbar_flash_and_wall_toast() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(Rule::preset("urgent_alert").unwrap());
    e.edit(|p| p.blackout = true);

    let count = e.dispatch_notification(Notification::new("alert", "Test Alert", ""), 5.0);
    assert_eq!(count, 1);
    assert!(e.game.pending_rumble.is_none());
    assert!(e.rules.notice_lightbar.is_none());
    assert!(e.rules.wall_toast.is_none());
}

#[test]
fn gamepad_button_edge_triggers_rule_when_game_is_off() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(Rule::preset("pad_ambient").unwrap());
    e.tick_rule_edges(1.0, 0, true);
    assert!(e.game.pending_rumble.is_none());

    // Press Triangle / North button -> fires rule once.
    e.tick_rule_edges(2.0, GamepadButtons::NORTH, true);
    assert!(e.game.pending_rumble.take().is_some());

    // Holding it down on next frame does not re-trigger.
    e.tick_rule_edges(3.0, GamepadButtons::NORTH, true);
    assert!(e.game.pending_rumble.is_none());
}

#[test]
fn the_clock_fires_schedules_day_parts_and_the_sun() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(listener(
        "fri9",
        RuleTrigger::Schedule {
            weekday: Some("Friday".into()),
            hour: 21,
            minute: 0,
        },
    ));
    e.add_rule(listener(
        "evening",
        RuleTrigger::DayPart {
            part: "evening".into(),
        },
    ));
    e.add_rule(listener(
        "sunset",
        RuleTrigger::SunEvent {
            event: "sunset".into(),
        },
    ));
    e.add_rule(listener(
        "sunrise",
        RuleTrigger::SunEvent {
            event: "sunrise".into(),
        },
    ));
    // 2026-12-18 (a Friday) is local day 20_805.
    let friday = 20_805;
    tick_clock(&mut e, friday, 17.5, 1.0);
    assert!(
        !fired(&e, "sunset"),
        "the first reading only sets where it starts"
    );
    // The fixed day parts put sunset at the start of dusk, 18:00.
    tick_clock(&mut e, friday, 18.0, 2.0);
    assert!(fired(&e, "sunset"));
    assert!(!fired(&e, "evening"));
    tick_clock(&mut e, friday, 20.0, 3.0);
    assert!(fired(&e, "evening"));
    assert!(!fired(&e, "fri9"));
    tick_clock(&mut e, friday, 21.0, 4.0);
    assert!(fired(&e, "fri9"));
    tick_clock(&mut e, friday + 1, 7.0, 5.0);
    assert!(fired(&e, "sunrise"));
}

#[test]
fn day_parts_and_the_sun_follow_the_real_sun_when_the_room_does() {
    use lumap_core::sun::{SunLocation, SunSchedule};
    let mut e = Editor::new(demo_project(), None);
    e.project.ambient.sun_schedule = SunSchedule::Solar;
    e.project.ambient.location = Some(SunLocation {
        latitude: 51.5,
        longitude: 0.0,
    });
    let sun = e.today_sun().unwrap();
    assert!(e.sun_up_at(f64::midpoint(sun.sunrise, sun.sunset)));
    assert!(!e.sun_up_at(sun.sunset + 0.25));
    e.add_rule(listener(
        "sunset",
        RuleTrigger::SunEvent {
            event: "sunset".into(),
        },
    ));
    tick_clock(&mut e, 1, sun.sunset - 0.1, 1.0);
    tick_clock(&mut e, 1, sun.sunset + 0.1, 2.0);
    assert!(fired(&e, "sunset"));
}

#[test]
fn battery_and_wifi_fire_from_the_device_reader() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(Rule::preset("battery_low_status").unwrap());
    e.add_rule(listener("wifi", RuleTrigger::WifiLost));
    assert!(e.rules_need_device());
    e.tick_rule_device(&reading(40, false, true), 1.0);
    assert!(!fired(&e, "battery_low_status"));
    assert!(!fired(&e, "wifi"));
    e.tick_rule_device(&reading(19, false, false), 2.0);
    assert!(fired(&e, "battery_low_status"));
    assert!(fired(&e, "wifi"));
    // The show has no "status" surface or piece: the trace says so.
    let trace = e.rules.engine.trace("battery_low_status").unwrap();
    assert!(
        matches!(&trace.outcome, Outcome::FiredWithNote(n) if n.contains("\"status\"")),
        "{trace:?}"
    );
}

#[test]
fn the_quiet_room_and_who_comes_back_fire_from_the_camera() {
    let mut e = Editor::new(demo_project(), None);
    e.project.camera.zones.push(lumap_core::project::Zone {
        id: "sofa".into(),
        points: vec![
            Vec2::new(0.1, 0.1),
            Vec2::new(0.4, 0.1),
            Vec2::new(0.4, 0.4),
        ],
        sensitivity: 1.0,
    });
    e.add_rule(listener("empty", RuleTrigger::RoomEmpty { minutes: 2 }));
    e.add_rule(listener("back", RuleTrigger::RoomActive));
    let sofa = |v: f64| CamEvent {
        key: CamKey::Zone {
            zone: "sofa".into(),
        },
        value: v,
    };
    e.note_room_levels(&[sofa(1.0)], 0.0);
    e.tick_rule_watches(0.0);
    for t in [30.0, 60.0, 90.0, 119.0] {
        e.note_room_levels(&[sofa(0.0)], t);
        e.tick_rule_watches(t);
    }
    assert!(!fired(&e, "empty"));
    e.note_room_levels(&[sofa(0.0)], 121.0);
    e.tick_rule_watches(121.0);
    assert!(fired(&e, "empty"));
    assert_eq!(e.room_quiet_minutes(), 2);
    assert!(!fired(&e, "back"));
    e.note_room_levels(&[sofa(0.9)], 130.0);
    e.tick_rule_watches(130.0);
    assert!(fired(&e, "back"));
}

#[test]
fn a_room_the_camera_does_not_watch_is_never_empty() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(listener("empty", RuleTrigger::RoomEmpty { minutes: 1 }));
    // Camera reports, but there is no zone and presence is off: nobody could be seen.
    for t in [0.0, 50.0, 100.0, 200.0] {
        e.note_room_levels(&[], t);
        e.tick_rule_watches(t);
    }
    assert!(!fired(&e, "empty"));
}

#[test]
fn presence_changes_fire_presence_rules() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(listener(
        "resting",
        RuleTrigger::Presence {
            state: "resting".into(),
        },
    ));
    let cfg = PresenceConfig {
        enabled: true,
        ..PresenceConfig::default()
    };
    e.ambient.tick_presence(0.0, 0.0, None, &cfg);
    e.tick_rule_watches(1.0);
    assert!(!fired(&e, "resting"));
    e.ambient
        .tick_presence(cfg.rest_after_secs + 20.0, 0.0, None, &cfg);
    e.tick_rule_watches(2.0);
    assert!(fired(&e, "resting"));
}

#[test]
fn music_cues_cameras_and_the_rig_fire_their_rules() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(listener(
        "music",
        RuleTrigger::MusicChanged {
            playing: Some(true),
            song: "rain".into(),
        },
    ));
    e.add_rule(listener("moved", RuleTrigger::ProjectorMoved));
    e.add_rule(listener("cue", RuleTrigger::CueGo { cue: String::new() }));
    e.add_rule(listener(
        "zone",
        RuleTrigger::CameraZone { zone: "*".into() },
    ));
    e.add_rule(listener(
        "fist",
        RuleTrigger::HandGesture {
            gesture: "fist".into(),
        },
    ));
    e.add_rule(listener(
        "ambient",
        RuleTrigger::AmbientChanged { on: true },
    ));
    assert!(e.rules_need_music());

    e.tick_rule_music(Some((false, String::new())), 1.0);
    e.tick_rule_music(Some((true, "Morning Rain - Band".into())), 2.0);
    assert!(fired(&e, "music"));

    assert_eq!(e.note_rig_moved(3.0), 1);
    assert!(fired(&e, "moved"));

    e.store_cue("Opening", 0.0);
    assert!(e.cue_go(0, 4.0));
    assert!(fired(&e, "cue"));

    e.dispatch_camera_rules(
        &[
            CamEvent {
                key: CamKey::Zone { zone: "z".into() },
                value: 1.0,
            },
            CamEvent {
                key: CamKey::Gesture {
                    gesture: Gesture::Fist,
                },
                value: 1.0,
            },
        ],
        5.0,
    );
    assert!(fired(&e, "zone"));
    assert!(fired(&e, "fist"));

    e.dispatch_rule_event(RuleEvent::AmbientChanged { on: true }, 6.0);
    assert!(fired(&e, "ambient"));
}

#[test]
fn a_flash_lights_the_target_surface_pixels_on_the_projector() {
    let mut p = demo_project();
    for o in &mut p.outputs {
        o.width = 64;
        o.height = 36;
    }
    let mut e = Editor::new(p, None);
    e.sources.set_time(10.0);
    let before = crate::helpers::scene_for_companion(&mut e, "right", true).unwrap();
    assert!(before.draws.iter().all(|d| !d.id.starts_with("flash:")));

    e.add_rule(doer(
        "flash",
        vec![RuleAction::FlashSurface {
            surface: "wall-right".into(),
            rgb: [255, 0, 0],
            duration_ms: 2000,
        }],
    ));
    // Fired half a second ago: the flash is at full strength now.
    assert!(e.test_rule("flash", 9.5));
    let lit = e.active_surface_flashes(10.0);
    assert_eq!(lit.len(), 1);
    assert_eq!(lit[0].0, "wall-right");
    assert!(lit[0].2 > 0.6, "{lit:?}");
    let after = crate::helpers::scene_for_companion(&mut e, "right", true).unwrap();
    assert!(after.draws.iter().any(|d| d.id == "flash:wall-right"));

    let a = lumap_render::software::render(&before);
    let b = lumap_render::software::render(&after);
    let red = |img: &image::RgbaImage| img.pixels().map(|px| u64::from(px.0[0])).sum::<u64>();
    assert!(
        red(&b) > red(&a) + 64 * 36 * 40,
        "{} -> {}",
        red(&a),
        red(&b)
    );
    assert_eq!(b.get_pixel(48, 18).0[0], 255);

    // It ends by itself, and a blackout puts it out.
    e.tick_rule_watches(12.0);
    assert!(e.rules.flashes.is_empty());
    assert!(e.test_rule("flash", 20.0));
    e.edit(|p| p.blackout = true);
    assert!(e.active_surface_flashes(20.5).is_empty());
}

#[test]
fn a_flash_aimed_at_nothing_says_so_in_the_trace() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(doer(
        "flash",
        vec![RuleAction::FlashSurface {
            surface: "hallway".into(),
            rgb: [1, 2, 3],
            duration_ms: 500,
        }],
    ));
    e.dispatch_notification(Notification::new("x", "y", ""), 1.0);
    assert!(e.rules.flashes.is_empty());
    let line = lumap_core::rules::trace::line(e.rules.engine.trace("flash"), 1.0);
    assert_eq!(
        line,
        "Fired just now, but there is no surface called \"hallway\""
    );
    // "wall" names both walls: both flash.
    let mut r = e.project.rules[0].clone();
    r.actions = vec![RuleAction::FlashSurface {
        surface: "wall".into(),
        rgb: [1, 2, 3],
        duration_ms: 500,
    }];
    assert!(e.replace_rule(r));
    e.test_rule("flash", 2.0);
    assert_eq!(e.rules.flashes.len(), 2);
}

#[test]
fn show_surface_toggles_ambient_pieces_and_atmosphere_style_and_pet_actions_work() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(doer(
        "calm",
        vec![
            RuleAction::AmbientPreset {
                preset: "calm night".into(),
            },
            RuleAction::StylePack {
                pack: lumap_core::style_pack::StylePack::Neon,
            },
        ],
    ));
    assert!(e.test_rule("calm", 1.0));
    assert!(!e.project.ambient.pieces.is_empty(), "the atmosphere is up");
    assert_eq!(
        e.project.ambient.style_pack,
        Some(lumap_core::style_pack::StylePack::Neon)
    );
    let piece = e.project.ambient.pieces[0].id.clone();
    let surface = e.project.ambient.pieces[0].surface.clone();

    e.add_rule(doer(
        "hide",
        vec![RuleAction::ShowSurface {
            surface: piece.clone(),
            visible: false,
        }],
    ));
    e.test_rule("hide", 2.0);
    assert!(!e.project.ambient.piece(&piece).unwrap().visible);

    e.add_rule(doer(
        "show",
        vec![RuleAction::AmbientPieceVisible {
            piece: piece.clone(),
            visible: true,
        }],
    ));
    e.test_rule("show", 3.0);
    assert!(e.project.ambient.piece(&piece).unwrap().visible);

    // A surface id hides the surface and every piece that takes its place.
    e.add_rule(doer(
        "hide-surface",
        vec![RuleAction::ShowSurface {
            surface: surface.clone(),
            visible: false,
        }],
    ));
    e.test_rule("hide-surface", 4.0);
    assert!(!e.project.surface(&surface).unwrap().visible);
    assert!(e
        .project
        .ambient
        .pieces
        .iter()
        .filter(|p| p.surface == surface)
        .all(|p| !p.visible));
}

#[test]
fn the_pet_acts_and_an_unknown_atmosphere_is_noted() {
    let mut e = Editor::new(demo_project(), None);
    e.edit(|p| {
        p.sources.push(lumap_core::project::Source {
            id: "mote".into(),
            kind: SourceKind::Pet(lumap_core::pet::PetConfig::default()),
        });
    });
    e.add_rule(doer(
        "wave",
        vec![RuleAction::CreatureAct {
            creature: String::new(),
            pose: "greet".into(),
        }],
    ));
    e.test_rule("wave", 1.0);
    let SourceKind::Pet(pet) = &e.project.source("mote").unwrap().kind else {
        panic!("the pet is a pet");
    };
    assert_eq!(pet.pose, lumap_core::pet::PetPose::Greet);

    e.add_rule(doer(
        "odd",
        vec![RuleAction::AmbientPreset {
            preset: "disco".into(),
        }],
    ));
    e.test_rule("odd", 2.0);
    let trace = e.rules.engine.trace("odd").unwrap();
    assert_eq!(
        trace.line(2.0),
        "Fired just now, but there is no atmosphere called \"disco\""
    );
    assert_eq!(find_atmosphere("Warm room"), Some(AmbientPreset::WarmRoom));
    assert_eq!(find_atmosphere("rainy_day"), Some(AmbientPreset::RainyDay));
    assert_eq!(find_atmosphere("RainyDay"), Some(AmbientPreset::RainyDay));
}

#[test]
fn a_rules_atmosphere_obeys_the_show_like_the_companions_changes() {
    let calm = || {
        doer(
            "calm",
            vec![RuleAction::AmbientPreset {
                preset: "calm night".into(),
            }],
        )
    };
    // A show runs live and has the room: the atmosphere is refused, for the same reason the
    // companion's AI is given, and nothing changes.
    let mut e = Editor::new(demo_project(), None);
    e.project.ambient.pieces.clear();
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.enter_show_mode();
    e.cue_go(0, 1.0);
    e.tick_ambient(1.1);
    assert!(!e.wall_can_be_borrowed());
    let why = e.ambient_change_blocked().unwrap();
    assert_eq!(
        e.ambient_listing(true).why_not.as_deref(),
        Some(why.as_str())
    );
    e.add_rule(calm());
    e.test_rule("calm", 2.0);
    let line = e.rules.engine.trace("calm").unwrap().line(2.0);
    assert!(line.ends_with(&why), "{line}");
    assert!(e.project.ambient.pieces.is_empty());
    let refused = e.bus.recent_audit();
    assert!(refused
        .iter()
        .any(|a| a.command_id == "ambient.atmosphere" && !a.accepted));

    // Live with the room quiet (only the ambient scene), it goes up, as a rule: presence is
    // not taken over by it.
    let mut quiet = Editor::new(demo_project(), None);
    quiet.project.ambient.pieces.clear();
    quiet.enter_show_mode();
    assert!(quiet.wall_can_be_borrowed());
    quiet.add_rule(calm());
    quiet.test_rule("calm", 1.0);
    assert_eq!(
        quiet.rules.engine.trace("calm").unwrap().line(1.0),
        "Fired just now"
    );
    assert_eq!(quiet.project.ambient.pieces.len(), 2, "stars and a clock");
    assert!(quiet.presence.takeover.is_none());
    assert!(quiet
        .bus
        .recent_audit()
        .iter()
        .any(|a| a.command_id == "ambient.atmosphere" && a.accepted));

    // While the person has taken the room over by hand, rules leave the scene alone.
    assert!(
        quiet.take_over("by hand"),
        "a rule with an atmosphere is automation"
    );
    quiet.test_rule("calm", 5.0);
    let line = quiet.rules.engine.trace("calm").unwrap().line(5.0);
    assert!(line.contains("Manual override"), "{line}");
}

#[test]
fn the_trace_reports_a_blocked_condition() {
    let mut e = Editor::new(demo_project(), None);
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    let mut r = listener("night", RuleTrigger::Notification { topic: "*".into() });
    r.conditions = vec![RuleCondition::SunIs { up: false }];
    e.add_rule(r);
    e.dispatch_notification(Notification::new("x", "y", ""), 5.0);
    assert!(!fired(&e, "night"));
    let line = lumap_core::rules::trace::line(e.rules.engine.trace("night"), 5.0);
    assert_eq!(line, "Blocked: After sunset false (just now)");
    e.fixed_clock_secs = Some(22.0 * 3600.0);
    assert!(!e.rule_context().sun_up);
    e.dispatch_notification(Notification::new("x", "y", ""), 6.0);
    assert!(fired(&e, "night"));
}

#[test]
fn starter_recipes_are_fitted_to_the_show_they_join() {
    let mut e = Editor::new(demo_project(), None);
    let (id, notes) = e.add_starter_rule("messages_hallway").unwrap();
    let rule = e.project.rules.iter().find(|r| r.id == id).unwrap();
    let RuleAction::FlashSurface { surface, .. } = &rule.actions[0] else {
        panic!("a flash");
    };
    assert!(e.project.surface(surface).is_some(), "{surface}");
    assert_eq!(notes.len(), 1);
    assert!(e.status.contains("hallway"), "{}", e.status);
    assert!(e.add_starter_rule("no-such-recipe").is_none());
    assert!(e
        .project
        .validate()
        .iter()
        .all(|i| !i.error || !i.message.contains("rule")));
}

#[test]
fn a_rule_changed_live_is_kept_in_the_show_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("room.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut e = Editor::open(&path).unwrap();
    e.enter_show_mode();
    assert!(e.show_mode);
    let id = e.add_rule(listener("live", RuleTrigger::WifiLost));
    assert!(e.kept.waiting());
    let mut r = e.project.rules[0].clone();
    r.name = "Edited live".into();
    assert!(e.replace_rule(r));
    assert!(e.write_kept(f64::INFINITY));
    let on_disk = Project::load(&path).unwrap();
    assert_eq!(on_disk.rules.len(), 1);
    assert_eq!(on_disk.rules[0].id, id);
    assert_eq!(on_disk.rules[0].name, "Edited live");
    assert!(!e.kept.waiting());
}

#[allow(clippy::unwrap_used)]
mod smart_home_hook_tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_core::smart_home::{InboundHookConfig, SmartHomeTarget};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    #[test]
    fn inbound_hook_checks_secret_and_dispatches_matching_rule() {
        let mut e = Editor::new(demo_project(), None);
        e.add_inbound_hook(InboundHookConfig {
            id: "doorbell".into(),
            name: "Front doorbell".into(),
            secret: "top-secret".into(),
        });
        e.add_rule(Rule {
            id: "bell_toast".into(),
            name: "Doorbell toast".into(),
            enabled: true,
            trigger: RuleTrigger::InboundHook {
                hook_id: "doorbell".into(),
            },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::WallToast {
                text: "Someone is at the door".into(),
                duration_ms: 2000,
            }],
            cooldown_seconds: 0.0,
        });

        assert!(e.dispatch_inbound_hook("missing", None, "{}", 1.0).is_err());
        assert!(e
            .dispatch_inbound_hook("doorbell", Some("wrong"), "{}", 1.0)
            .is_err());
        assert!(e
            .dispatch_inbound_hook("doorbell", None, "{}", 1.0)
            .is_err());

        let fired = e
            .dispatch_inbound_hook(
                "doorbell",
                Some("Bearer top-secret"),
                r#"{"ring":true}"#,
                2.0,
            )
            .unwrap();
        assert_eq!(fired, 1);
        assert!(e.rules.wall_toast.is_some());
        assert!(!e.rules.recent[0].title.contains("top-secret"));
    }

    #[test]
    fn call_webhook_rule_action_dispatches_async_and_records_status() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0u8; 512];
            let header_end = loop {
                let n = sock.read(&mut chunk).unwrap();
                assert!(n > 0, "unexpected EOF");
                raw.extend_from_slice(&chunk[..n]);
                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
            };
            let head_str = String::from_utf8_lossy(&raw[..header_end]).into_owned();
            let content_len: usize = head_str
                .lines()
                .find_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    k.trim()
                        .eq_ignore_ascii_case("content-length")
                        .then(|| v.trim().parse().ok())
                        .flatten()
                })
                .unwrap_or(0);
            while raw.len() < header_end + content_len {
                let n = sock.read(&mut chunk).unwrap();
                assert!(n > 0, "unexpected EOF reading body");
                raw.extend_from_slice(&chunk[..n]);
            }
            let req = String::from_utf8_lossy(&raw).into_owned();
            sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                .unwrap();
            req
        });

        let mut e = Editor::new(demo_project(), None);
        let computer = tempfile::tempdir().unwrap();
        e.use_this_computer_in(computer.path());
        e.add_typed_smart_home_target(SmartHomeTarget {
            id: "ha_main".into(),
            name: "Home Assistant".into(),
            url: format!("http://127.0.0.1:{port}"),
            bearer_token: String::new(),
            is_home_assistant: true,
        });
        assert!(e.keep_smart_home_token("ha_main", "ha-tok"));
        e.add_rule(Rule {
            id: "call_ha".into(),
            name: "Turn off lights".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::CallWebhook {
                target_id: "ha_main".into(),
                service: "light.turn_off".into(),
                payload_json: r#"{"entity_id":"light.room"}"#.into(),
            }],
            cooldown_seconds: 0.0,
        });
        assert!(e.allow_call(&e.show_calls()[0].clone()));

        let count = e.dispatch_notification(Notification::new("show", "Movie", ""), 5.0);
        assert_eq!(count, 1);

        let raw_req = server.join().unwrap();
        assert!(raw_req.starts_with("POST /api/services/light/turn_off HTTP/1.1\r\n"));
        assert!(raw_req.contains("Authorization: Bearer ha-tok\r\n"));

        let deadline = Instant::now() + Duration::from_secs(2);
        while !e.rules.webhook_status.contains_key("ha_main") {
            assert!(Instant::now() < deadline, "webhook status never arrived");
            e.poll_webhooks();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(e.rules.webhook_status["ha_main"].0);
    }

    #[test]
    fn a_new_inbound_hook_has_a_secret_and_one_without_never_fires() {
        use lumap_control::web::RemoteCommand;
        let mut e = Editor::new(demo_project(), None);
        let id = e
            .add_inbound_hook(InboundHookConfig {
                id: "doorbell".into(),
                name: "Doorbell".into(),
                secret: String::new(),
            })
            .unwrap();
        let made = e.project.smart_home.inbound_hook(&id).unwrap().clone();
        assert!(made.secret.len() >= 32, "a new hook gets a random secret");
        let knock = |secret: Option<&str>| RemoteCommand::InboundHook {
            hook_id: id.clone(),
            secret: secret.map(str::to_string),
            payload_json: "{}".into(),
        };
        assert!(e.run_remote_command(knock(None), 1.0).is_err());
        assert!(e.run_remote_command(knock(Some("anything")), 1.0).is_err());
        assert!(e.run_remote_command(knock(Some(&made.secret)), 1.0).is_ok());

        // A hook saved before this change with no secret answers nobody, and says why.
        e.project.smart_home.inbound_hooks[0].secret = String::new();
        let why = e
            .run_remote_command(knock(Some("anything")), 2.0)
            .unwrap_err();
        assert!(why.contains("no secret"), "{why}");
        assert_eq!(e.status, why, "the person at the computer sees why");
        assert!(e.run_remote_command(knock(None), 2.0).is_err());
    }
}

/// A rule that hides the demo's logo surface whenever any notification comes.
fn hide_logo() -> Rule {
    let mut r = doer(
        "hide",
        vec![RuleAction::ShowSurface {
            surface: "logo".into(),
            visible: false,
        }],
    );
    r.name = "Hide the logo".into();
    r
}

fn logo_visible(e: &Editor) -> bool {
    e.project.surface("logo").unwrap().visible
}

#[test]
fn a_rule_firing_by_itself_while_editing_is_one_named_undo_step() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(hide_logo());
    e.dirty = false;
    let steps = e.history.undo_len();

    let n = e.dispatch_notification(Notification::new("doorbell", "Door", ""), 1.0);
    assert_eq!(n, 1);
    assert!(!logo_visible(&e));
    assert_eq!(e.history.undo_len(), steps + 1, "one step for the firing");
    assert_eq!(e.history.undo_label(), Some("Automation: Hide the logo"));
    assert!(e.dirty, "the saved show changed");

    // The person's next edit is a step of its own, after the automation's.
    let master = e.project.master;
    assert!(e.set_param("/show/master", ParamValue::Number(0.3)));
    e.commit();
    assert_eq!(e.history.undo_len(), steps + 2);
    assert!(e.undo());
    assert!((e.project.master - master).abs() < 1e-9);
    assert!(
        !logo_visible(&e),
        "undoing the person's edit leaves the rule's"
    );
    assert!(e.undo());
    assert!(logo_visible(&e), "Undo takes the automation away");
    assert!(e.redo());
    assert!(!logo_visible(&e));
}

#[test]
fn a_rule_that_changes_nothing_leaves_no_step_and_no_unsaved_change() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(hide_logo());
    e.dispatch_notification(Notification::new("doorbell", "Door", ""), 1.0);
    e.dirty = false;
    let steps = e.history.undo_len();
    // Already hidden: the second firing moves nothing.
    e.dispatch_notification(Notification::new("doorbell", "Door", ""), 2.0);
    assert!(fired(&e, "hide"));
    assert_eq!(e.history.undo_len(), steps);
    assert!(!e.dirty);
}

#[test]
fn rules_firing_while_live_move_values_without_flooding_undo_or_marking_the_show_changed() {
    let mut e = Editor::new(demo_project(), None);
    let on_topic = |mut r: Rule, topic: &str| {
        r.trigger = RuleTrigger::Notification {
            topic: topic.into(),
        };
        r
    };
    e.add_rule(on_topic(hide_logo(), "night"));
    let mut show = on_topic(hide_logo(), "day");
    show.id = "show".into();
    show.actions = vec![RuleAction::ShowSurface {
        surface: "logo".into(),
        visible: true,
    }];
    e.add_rule(show);
    e.dirty = false;
    e.enter_show_mode();
    let (steps, recorded) = (e.history.undo_len(), e.history.recorded());
    for i in 0..50 {
        let topic = if i % 2 == 0 { "night" } else { "day" };
        e.dispatch_notification(Notification::new(topic, "Clock", ""), f64::from(i));
        assert_eq!(
            logo_visible(&e),
            i % 2 == 1,
            "the rule moved the live value"
        );
    }
    assert!(fired(&e, "hide") && fired(&e, "show"));
    assert_eq!(e.history.undo_len(), steps, "no step for live values");
    assert_eq!(e.history.recorded(), recorded);
    assert!(!e.dirty, "live values are not a change to the show");
}

#[test]
fn a_rules_projector_value_while_live_is_not_written_into_the_show_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    e.path = Some(dir.path().join("show.lumap.toml"));
    e.add_rule(doer(
        "dim",
        vec![RuleAction::Param {
            address: "/output/left/brightness".into(),
            value: ParamValue::Number(0.4),
        }],
    ));
    e.enter_show_mode();
    e.dispatch_notification(Notification::new("doorbell", "Door", ""), 1.0);
    assert!(fired(&e, "dim"));
    assert!(e
        .rules
        .engine
        .trace("dim")
        .unwrap()
        .line(1.0)
        .starts_with("Fired"));
    assert!(
        !e.kept.waiting(),
        "a rule's value is not kept like a person's"
    );
}

#[test]
fn a_rules_atmosphere_while_live_is_one_automation_step() {
    let mut e = Editor::new(demo_project(), None);
    e.project.ambient.pieces.clear();
    let mut calm = doer(
        "calm",
        vec![
            RuleAction::AmbientPreset {
                preset: "calm night".into(),
            },
            RuleAction::ShowSurface {
                surface: "logo".into(),
                visible: false,
            },
        ],
    );
    calm.name = "Calm evening".into();
    e.add_rule(calm);
    e.enter_show_mode();
    assert!(e.wall_can_be_borrowed());
    let steps = e.history.undo_len();
    e.dispatch_notification(Notification::new("doorbell", "Door", ""), 1.0);
    assert!(
        !e.project.ambient.pieces.is_empty(),
        "the atmosphere went up"
    );
    assert_eq!(
        e.history.undo_len(),
        steps + 1,
        "one step, however many changes"
    );
    assert_eq!(e.history.undo_label(), Some("Automation: Calm evening"));
    e.exit_show_mode();
    assert!(e.undo());
    assert!(e.project.ambient.pieces.is_empty());
    assert!(logo_visible(&e));
}

#[test]
fn a_held_rule_ending_while_editing_is_its_own_named_step() {
    let mut e = Editor::new(demo_project(), None);
    let mut r = hide_logo();
    r.set_end_policy(RuleEnd::ForMinutes { minutes: 1 });
    e.add_rule(r);
    e.dispatch_notification(Notification::new("doorbell", "Door", ""), 1.0);
    assert!(e.rules.held.is_holding("hide"));
    // An edit of the person's comes between (with none, the end folds into the firing).
    assert!(e.set_param("/show/master", ParamValue::Number(0.3)));
    e.commit();
    let steps = e.history.undo_len();
    e.tick_rule_watches(70.0);
    assert!(!e.rules.held.is_holding("hide"));
    assert!(logo_visible(&e), "the hold put the logo back");
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(
        e.history.undo_label(),
        Some("Automation ended: Hide the logo")
    );
    assert!(e.undo());
    assert!(!logo_visible(&e));
    assert!(
        !e.rules.held.is_holding("hide"),
        "Undo changes the show, not what the rules hold"
    );
}
