#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::state::Editor;
use crate::editor::ui_tests::app;
use crate::editor::wall::tests::leaning_scan;
use egui_kittest::kittest::Queryable as _;
use lumap_core::game::{ControllerLocation, LampMode};
use lumap_core::haptics::ControllerRole;
use lumap_core::project::demo_project;
use lumap_vision::reveal::{FLASH, LENGTH, MELT, PULSE};
use std::sync::Arc;

fn at(x: f64, y: f64) -> ControllerLocation {
    ControllerLocation {
        camera_pos: [x, y],
        projector: Some("left".into()),
        projector_pos: Some([x, y]),
        stage_pos: [x, y],
        surface_id: None,
        confidence: 0.95,
        by_hand: false,
    }
}

/// A reveal of a leaning wall on projector `left`, begun at `t0`, with the lamps of `app`.
pub(crate) fn with_lamps(app: &LumapApp, t0: Instant) -> Reveal {
    let lamps = app.editor.room_lamps().into_iter().map(|l| LampSeat {
        id: l.id,
        number: l.number,
        here: l.here,
        place: l.place,
    });
    let plan = Plan {
        projectors: vec![Projector {
            id: "left".into(),
            scan: Arc::new(leaning_scan("left")),
            names: Vec::new(),
        }],
        lamps: lamps.collect(),
        ..Plan::default()
    };
    Reveal::at_once(&plan, t0)
}

fn lit_app() -> LumapApp {
    let mut app = app(Editor::new(demo_project(), None));
    let scan = leaning_scan("left");
    let folder = scan.folder.display().to_string();
    app.editor.project.outputs[0].scan = Some(folder);
    app.editor.project.blackout = false;
    app.editor.scans.put(scan);
    app.editor.project.game.lightbar.lamp_mode = LampMode::Manual;
    app.editor.project.game.lightbar.rgb = [10, 20, 30];
    app
}

fn secs(t: f32) -> Duration {
    Duration::from_secs_f32(t)
}

/// Makes the controllers `lamps` the lamps of the show, each at its place.
fn give_lamps(app: &mut LumapApp, lamps: &[(&str, Option<ControllerLocation>)]) {
    let game = &mut app.editor.project.game;
    for (id, place) in lamps {
        game.set_pad_role(id, ControllerRole::RoomLamp, None);
        let lamp = game.lamps.iter_mut().find(|l| l.id == *id).unwrap();
        lamp.location.clone_from(place);
    }
}

fn sweep(app: &mut LumapApp, now: Instant) -> Vec<[u8; 3]> {
    match app.resolve_lighting(now).0 {
        Lighting::Reveal { lamps, .. } => lamps.into_values().collect(),
        other => panic!("not the reveal's light: {other:?}"),
    }
}

#[test]
fn the_lamps_light_in_the_order_the_pulse_meets_them_and_get_their_own_light_back() {
    let mut app = lit_app();
    let t0 = Instant::now();
    let places = [
        ("a-far", Some(at(0.9, 0.5))),
        ("b-near", Some(at(0.55, 0.5))),
        ("c-nowhere", None),
    ];
    give_lamps(&mut app, &places);
    app.editor.reveal = Some(with_lamps(&app, t0));
    let dark = [0, 0, 0];
    assert_eq!(sweep(&mut app, t0 + secs(0.05)), [dark; 3]);
    // When each is first lit before the finish flash, in steps of a thirtieth of a second.
    let mut first = [None; 3];
    for i in 0..180 {
        let t = i as f32 / 30.0;
        for (first, rgb) in first.iter_mut().zip(sweep(&mut app, t0 + secs(t))) {
            if first.is_none() && rgb.iter().all(|v| *v > 200) {
                *first = Some(t);
            }
        }
    }
    let [far, near, nowhere] = first;
    assert!(near.is_some() && near < far, "{first:?}");
    assert_eq!(nowhere, None, "it waits for the finish");
    let flash = sweep(&mut app, t0 + secs(FLASH + 0.02));
    assert!(flash.iter().flatten().all(|v| *v > 200), "{flash:?}");
    // On the way out it is the lamp's own light that comes up, and then only that.
    let (light, _) = app.resolve_lighting(t0 + secs(MELT.midpoint(LENGTH)));
    let Lighting::Reveal { room, left, .. } = light else {
        panic!("{light:?}");
    };
    assert_eq!(room.0, [10, 20, 30]);
    assert!(left > 0.2 && left < 0.8);
    let (after, _) = app.resolve_lighting(t0 + secs(LENGTH + 0.01));
    assert!(matches!(after, Lighting::Room(([10, 20, 30], _, _))));
}

#[test]
fn a_lamp_is_told_at_once_when_the_pulse_meets_it() {
    let mut app = lit_app();
    let t0 = Instant::now();
    give_lamps(&mut app, &[("one", Some(at(0.9, 0.5)))]);
    app.editor.reveal = Some(with_lamps(&app, t0));
    let mut urgent = Vec::new();
    for i in 0..270 {
        let t = i as f32 / 30.0;
        app.tick_reveal(t0 + secs(t));
        if app.resolve_lighting(t0 + secs(t)).1 {
            urgent.push(t);
        }
    }
    assert_eq!(urgent.len(), 2, "the pulse and the finish: {urgent:?}");
    assert!(urgent[0] > PULSE && urgent[0] < MELT);
    assert!((urgent[1] - FLASH).abs() < 0.08);
}

#[test]
fn reduce_motion_suppresses_urgent_flashes_and_strikes() {
    let mut app = lit_app();
    app.settings.reduce_motion = true;
    let t0 = Instant::now();
    give_lamps(&mut app, &[("one", Some(at(0.9, 0.5)))]);
    app.editor.reveal = Some(with_lamps(&app, t0));
    for i in 0..270 {
        let t = i as f32 / 30.0;
        app.tick_reveal(t0 + secs(t));
        assert!(
            !app.resolve_lighting(t0 + secs(t)).1,
            "calm mode must not send urgent flash/strike bursts at {t}s"
        );
    }
}

#[test]
fn closing_in_the_middle_leaves_the_lamps_lit_and_no_window_behind() {
    let mut app = lit_app();
    let t0 = Instant::now();
    app.editor.project.game.controller_location = Some(at(0.6, 0.5));
    app.live.beacon_dark_hold = true;
    app.panels.scan_sheet = true;
    app.start_reveal(t0);
    assert!(app.editor.reveal.is_some());
    assert_eq!(app.editor.open_outputs, ["left".to_string()]);
    app.leave_lights_on();
    assert!(app.editor.reveal.is_none());
    assert!(app.editor.open_outputs.is_empty());
    let (light, _) = app.resolve_lighting(t0 + secs(1.0));
    assert!(matches!(light, Lighting::Room(([10, 20, 30], _, _))));
}

#[test]
fn blackout_and_going_live_end_it() {
    let mut app = lit_app();
    app.start_reveal(Instant::now());
    app.editor.project.blackout = true;
    app.tick_scan(Instant::now());
    assert!(app.editor.reveal.is_none());
    app.start_reveal(Instant::now());
    assert!(app.editor.reveal.is_none(), "nothing plays in a blackout");
    app.editor.project.blackout = false;
    app.start_reveal(Instant::now());
    assert!(app.editor.reveal.is_some());
    app.editor.enter_show_mode();
    assert!(app.editor.reveal.is_none(), "at once, not a frame later");
    assert!(app.editor.open_outputs.contains(&"left".to_string()));
}

fn window(app: LumapApp) -> egui_kittest::Harness<'static, LumapApp> {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    h.run_steps(3);
    h
}

#[test]
fn any_key_skips_it_and_does_nothing_else() {
    let mut h = window(lit_app());
    h.state_mut().start_reveal(Instant::now());
    h.run_steps(1);
    assert!(h.state().editor.reveal.is_some());
    let undone = h.state().editor.project.clone();
    h.key_press(egui::Key::Space);
    h.run_steps(1);
    assert!(h.state().editor.reveal.is_none());
    assert_eq!(h.state().editor.project, undone);
}

#[test]
fn a_click_anywhere_skips_it() {
    let mut h = window(lit_app());
    let long_ago = Instant::now().checked_sub(Duration::from_secs(1));
    h.state_mut()
        .start_reveal(long_ago.unwrap_or_else(Instant::now));
    h.run_steps(1);
    assert!(h.state().editor.reveal.is_some());
    if long_ago.is_none() {
        return; // This computer started less than a second ago.
    }
    let any = h.get_all_by_role(egui::accesskit::Role::Button).next();
    any.unwrap().hover();
    h.run_steps(1);
    assert!(h.state().editor.reveal.is_some(), "pointing is not a click");
    let any = h.get_all_by_role(egui::accesskit::Role::Button).next();
    any.unwrap().click();
    h.run_steps(2);
    assert!(h.state().editor.reveal.is_none());
}

/// What `skips` says of `events`, and the events it leaves.
fn skipped(events: Vec<egui::Event>, typing: bool, clicks: bool) -> (bool, Vec<egui::Event>) {
    let mut input = egui::InputState::default();
    input.events = events;
    let skip = skips(&mut input, typing, clicks);
    (skip, input.events)
}

fn key(key: egui::Key, modifiers: egui::Modifiers, repeat: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers,
    }
}

#[test]
fn keys_with_something_of_their_own_to_do_still_do_it() {
    let none = egui::Modifiers::NONE;
    let space = key(egui::Key::Space, none, false);
    let typed = egui::Event::Text(" ".into());
    assert_eq!(
        skipped(vec![space.clone(), typed.clone()], false, false),
        (true, Vec::new())
    );
    // Somebody typing a name keeps every letter.
    let both = vec![space, typed];
    assert_eq!(skipped(both.clone(), true, false), (true, both));
    for passes in [
        key(egui::Key::B, none, false),
        key(egui::Key::F10, none, false),
        key(egui::Key::S, egui::Modifiers::COMMAND, false),
    ] {
        let one = vec![passes];
        assert_eq!(skipped(one.clone(), false, false), (true, one));
    }
    // F is a letter, and a key held down from before is no new press.
    assert_eq!(
        skipped(vec![key(egui::Key::F, none, false)], false, false),
        (true, Vec::new())
    );
    assert_eq!(
        skipped(vec![key(egui::Key::Enter, none, true)], false, false),
        (false, Vec::new())
    );
    let press = egui::Event::PointerButton {
        pos: egui::Pos2::ZERO,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: none,
    };
    // On the wall's own window a press is a skip; in lumap's the click is (`any_click`).
    assert!(skipped(vec![press.clone()], false, true).0);
    assert!(!skipped(vec![press], false, false).0);
}
