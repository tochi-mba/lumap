//! A room that sleeps while live wakes for somebody at the computer: a click, a key lumap
//! handles itself (B is Blackout), and one it has no use for. And the night's own switches:
//! *Movement wakes the room at night*, until when it sleeps, and which camera zone is the bed.

#![allow(clippy::unwrap_used)]

use super::*;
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
