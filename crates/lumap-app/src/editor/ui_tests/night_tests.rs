//! A room that sleeps while live wakes for somebody at the computer: a click, a key lumap
//! handles itself (B is Blackout), and one it has no use for. And the night's own switches:
//! *Movement wakes the room at night*, until when it sleeps, and which camera zone is the bed.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::editor::lab::plugin;
use lumap_core::ambient::Phase;
use lumap_core::project::Piece;

/// The app live in the evening with its ambient scene up and the room asleep.
fn live_and_asleep() -> Harness<'static, LumapApp> {
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    p.ambient.pieces = vec![Piece::new("evening", &surface, &source)];
    p.ambient.enabled = true;
    p.ambient.fade_seconds = 0.0;
    p.night_mode.enabled = true;
    p.night_mode.sleep_after_minutes = 1;
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(21.0 * 3600.0);
    let mut h = harness(e);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let e = &mut h.state_mut().editor;
    assert!(e.show_mode);
    assert_eq!(e.ambient_standing().phase, Phase::On, "the scene is up");
    // A minute and more of stillness, without waiting for it.
    let now = e.sources.time();
    let _ = e.tick_night_mode(now, Some(21.0));
    assert!(e.tick_night_mode(now + 100.0, Some(21.0)).asleep);
    settle(&mut h);
    assert!(h.state().editor.night_status().asleep, "it sleeps on");
    h
}

#[test]
fn a_click_and_a_key_wake_a_sleeping_room_while_live() {
    for key in [Key::B, Key::F9] {
        let mut h = live_and_asleep();
        h.key_press(key);
        settle(&mut h);
        assert!(!h.state().editor.night_status().asleep, "{key:?}");
    }

    let mut h = live_and_asleep();
    let pos = egui::Pos2::new(700.0, 450.0);
    h.event(egui::Event::PointerMoved(pos));
    settle(&mut h);
    assert!(
        h.state().editor.night_status().asleep,
        "a mouse that is knocked wakes nobody"
    );
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(&mut h);
    assert!(!h.state().editor.night_status().asleep, "a click");
}

/// How far the room is lit after `events`, each in a frame of its own, in the app started at 3 am
/// with room presence on, so dark. The lab sends them when `by_the_lab`.
fn lit_after(events: &[egui::Event], by_the_lab: bool) -> f64 {
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    p.ambient.pieces = vec![Piece::new("night", &surface, &source)];
    p.ambient.enabled = true;
    p.ambient.presence.enabled = true;
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(3.0 * 3600.0);
    let mut h = harness(e);
    let lab = std::sync::Arc::new(std::sync::Mutex::new(plugin::Shared::default()));
    let hook = plugin::LabPlugin::new(std::sync::Arc::clone(&lab));
    h.ctx.add_plugin(hook);
    h.state_mut().editor.enter_show_mode();
    // The harness draws the projector windows inside this one, where they would take the lab's
    // events for a person's. In the app each has a window, and input, of its own.
    h.state_mut().editor.open_outputs.clear();
    h.state_mut().editor.opened_in_the_night(true);
    settle(&mut h);
    let dark = h.state().editor.presence_look().shown_level();
    assert_eq!(dark, 0.0, "it started dark");
    for event in events {
        if by_the_lab {
            lab.lock().unwrap().queue.push_back(vec![event.clone()]);
        } else {
            h.event(event.clone());
        }
        settle(&mut h);
    }
    h.state().editor.presence_look().shown_level()
}

#[test]
fn a_dark_start_is_lit_by_the_pointer_or_a_key_and_not_by_the_lab() {
    let at = |x: f32| egui::Event::PointerMoved(egui::Pos2::new(x, 450.0));
    let key = egui::Event::Key {
        key: Key::F9,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    // Where the pointer rests is no movement: a window may open under it.
    assert_eq!(lit_after(&[at(700.0)], false), 0.0);
    assert!(lit_after(&[at(700.0), at(720.0)], false) > 0.0, "it moved");
    assert!(lit_after(std::slice::from_ref(&key), false) > 0.0, "a key");
    assert_eq!(
        lit_after(&[at(700.0), at(720.0), key], true),
        0.0,
        "the lab"
    );
}

#[test]
fn the_card_says_until_when_and_has_the_movement_switch() {
    let _settings = settings_guard();
    let mut h = live_and_asleep();
    h.state_mut().editor.exit_show_mode();
    workspace(&mut h, "Ambient");
    let e = &mut h.state_mut().editor;
    let now = e.sources.time();
    let _ = e.tick_night_mode(now, Some(21.0));
    let _ = e.tick_night_mode(now + 1.0, Some(21.0));
    assert!(e.tick_night_mode(now + 200.0, Some(21.0)).asleep);
    settle(&mut h);
    h.get_by_label("Asleep until 7:00");

    click(&mut h, "Wind-down schedule");
    assert!(!h.state().editor.project.night_mode.movement_wakes);
    click(&mut h, "Movement wakes the room at night");
    assert!(h.state().editor.project.night_mode.movement_wakes);
    assert!(h.state_mut().editor.undo(), "one step back");
    assert!(!h.state().editor.project.night_mode.movement_wakes);
}

#[test]
fn the_card_wakes_the_room_by_hand_and_names_a_light_somebody_asked_for() {
    let _settings = settings_guard();
    let mut h = live_and_asleep();
    let e = &mut h.state_mut().editor;
    e.exit_show_mode();
    let (_, _) = e.add_night_standup_path_light_preset(None);
    workspace(&mut h, "Ambient");
    let says = "Your automation \"Night stand-up path light\" still gives a dim light when \
                somebody stands up.";
    click(&mut h, "Wind-down schedule");
    h.get_by_label(says);
    for rule in &mut h.state_mut().editor.project.rules {
        rule.enabled = false;
    }
    settle(&mut h);
    assert!(h.query_by_label(says).is_none(), "off, it lights nothing");

    let e = &mut h.state_mut().editor;
    let now = e.sources.time();
    let _ = e.tick_night_mode(now, Some(21.0));
    let _ = e.tick_night_mode(now + 1.0, Some(21.0));
    assert!(e.tick_night_mode(now + 200.0, Some(21.0)).asleep);
    settle(&mut h);
    click(&mut h, "Wake room");
    assert!(!h.state().editor.night_status().asleep);
}

#[test]
fn a_show_opened_in_the_night_by_hand_or_for_a_live_show_sleeps_on() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("room.lumap.toml");
    demo_project().save(&show).unwrap();
    let key = lumap_session::consents::show_key(&show);
    let day = lumap_sources::timepiece::FIXED_DATE_UNIX.div_euclid(86_400) * 86_400;
    for live in [false, true] {
        let until = day + 7 * 3600;
        let kept = format!("[shows.{key:?}]\nasleep_until = {until}\n");
        std::fs::write(dir.path().join("room-night.toml"), kept).unwrap();
        let cameras = std::sync::Arc::new(lumap_sources::live_input::camera::FakeCamera::solid(
            "Test camera",
            64,
            36,
            [0; 4],
        ));
        let mut e = Editor::open_in(&show, cameras, Some(dir.path().to_path_buf())).unwrap();
        e.fixed_clock_secs = Some(3.0 * 3600.0);
        let launch = Launch {
            project: None,
            new_show: false,
            open_show: false,
            check_updates: false,
            osc_port: Some(0),
            show: live,
            restart_on_stall: None,
            remote_port: None,
            lab: None,
            resumed: None,
            start_up: false,
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let app = LumapApp::new(e, &launch, monitors(), format);
        assert_eq!(app.editor.show_mode, live);
        assert!(app.editor.night_status().asleep, "live {live}");
        assert!(app.editor.status.contains("Asleep until 7:00"));
    }
}
