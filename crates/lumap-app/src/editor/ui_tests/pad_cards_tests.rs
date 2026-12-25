//! Several controllers, some played with and some standing in the room as lamps: what each
//! card shows and what one click on it does, driven with fake pads.

use super::*;
use crate::editor::canvas::CanvasView;
use crate::editor::panels::steps::arcade_banner::{
    play_without_label, waiting_hint, waiting_pill, RESUME,
};
use crate::editor::panels::steps::locate_ui::{LOCATE_ALL, LOCATE_LAMP};
use crate::editor::panels::steps::pad_card::{
    away_words, give_away_label, identify_label, lamp_label, locate_label, more_label, place_label,
    play_label, LOW_LAMP, NOT_PLACED, NO_LIGHT, PRESSED,
};
use crate::editor::panels::steps::pad_more::{buzz_label, follow_label, name_label};
use crate::editor::panels::steps::pads_ui::{
    AWAY, CAN_BE_LAMPS, NOBODY_PLAYS, SHOW_RUNS, STAND_THEM, STOP_PLACING, WHICH_IS_WHICH,
};
use egui_kittest::kittest::NodeT;
use lumap_core::arcade::{most_players, GameKind};
use lumap_core::game::ControllerLocation;
use lumap_core::haptics::ControllerRole;
use lumap_session::state::lamp_placing::Stands;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadButtons, GamepadSource, GamepadState,
};

/// The `PlayStation` controller number `n`, with a light bar lumap can reach.
pub(super) fn sony(n: u8) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([n, 0, 0, 0, 0, 1]),
        slot: n,
        rumble_slot: Some(16 + n),
        light: Some(n),
        state: GamepadState {
            connected: true,
            source: GamepadSource::SonyHid,
            battery: Some("High"),
            ..GamepadState::default()
        },
    }
}

/// The Xbox controller in the place `n` of Windows' four.
pub(super) fn xbox(n: u8) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Slot(n),
        slot: n,
        rumble_slot: Some(n),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            ..GamepadState::default()
        },
    }
}

pub(super) fn place(x: f64) -> ControllerLocation {
    ControllerLocation {
        camera_pos: [x, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([x, 0.5]),
        stage_pos: [x * 0.5, 0.5],
        surface_id: None,
        confidence: 1.0,
        by_hand: false,
    }
}

/// The app on its Interactive page with `pads` connected.
fn with(pads: &[ControllerDevice]) -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    show(&mut h, pads);
    h
}

fn show(h: &mut Harness<'static, LumapApp>, pads: &[ControllerDevice]) {
    h.state_mut().editor.set_pads(pads);
    settle(h);
}

fn role(h: &Harness<'static, LumapApp>, n: u8) -> ControllerRole {
    let pads = &h.state().editor.game.pads;
    pads.find(&sony(n).id()).unwrap().role
}

fn says(h: &Harness<'static, LumapApp>, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

#[test]
fn four_controllers_become_two_players_and_two_lamps_in_three_clicks() {
    let _settings = settings_guard();
    let four: Vec<_> = (0..4).map(sony).collect();
    let mut h = with(&four);
    assert!(says(&h, "4 controllers: 4 to play with"));
    assert!(says(&h, CAN_BE_LAMPS));
    assert!(h.query_by_label(LOCATE_ALL).is_none());

    click(&mut h, &lamp_label("Pad 2"));
    show(&mut h, &four);
    assert_eq!(role(&h, 1), ControllerRole::RoomLamp);
    assert!(h.query_by_label(LOCATE_LAMP).is_some());
    click(&mut h, &lamp_label("Pad 4"));
    show(&mut h, &four);
    assert!(says(&h, "4 controllers: 2 to play with, 2 lamps"));
    assert!(says(&h, STAND_THEM));
    assert!(says(&h, "0 of 2 lamps located"));
    assert!(!says(&h, CAN_BE_LAMPS));
    // The two that are left play, and kept the seats they had.
    assert_eq!(role(&h, 0), ControllerRole::Player1);
    assert!(role(&h, 2).player().is_some());

    click(&mut h, LOCATE_ALL);
    assert!(
        h.state().editor.game.beacon_view.is_some(),
        "it looks for them, or says why it cannot"
    );
}

#[test]
fn one_controller_alone_has_none_of_the_lamps_words() {
    let _settings = settings_guard();
    let mut h = with(&[sony(0)]);
    assert!(h.query_by_label("Pad 1").is_some());
    assert!(h.query_by_label(&lamp_label("Pad 1")).is_none());
    assert!(!says(&h, CAN_BE_LAMPS) && !says(&h, STAND_THEM));
    assert!(says(&h, "Controller connected"));
    // It can still be made one, with the rest of what is seldom wanted.
    click(&mut h, &more_label("Pad 1", false));
    assert!(h.query_by_label(&lamp_label("Pad 1")).is_some());
}

#[test]
fn eight_controllers_fit_a_narrow_panel_each_with_names_of_its_own() {
    let _settings = settings_guard();
    let eight: Vec<_> = (0..8).map(sony).collect();
    for (wide, high) in [(900.0, 640.0), (1400.0, 900.0)] {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(wide, high))
            .build_ui_state(
                |ui, app: &mut LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        workspace(&mut h, "Interactive");
        show(&mut h, &eight);
        for n in [5, 6, 7] {
            let id = sony(n).id();
            let e = &mut h.state_mut().editor;
            assert!(e.bind_pad_role(&id, ControllerRole::RoomLamp));
        }
        h.state_mut()
            .editor
            .rename_pad(&sony(7).id(), "The one on the top shelf");
        show(&mut h, &eight);
        assert!(says(&h, "8 controllers: 5 to play with, 3 lamps"));
        for n in 1..=8u8 {
            let name = if n == 8 {
                "The one on the top shelf".to_string()
            } else {
                format!("Pad {n}")
            };
            let lamp = n > 5;
            let part = if lamp {
                [play_label(&name), locate_label(&name)]
            } else {
                [lamp_label(&name), identify_label(&name)]
            };
            for label in part.iter().chain([&more_label(&name, false)]) {
                // `get_by_label` fails on two of the same name.
                let r = h.get_by_label(label).rect();
                assert!(
                    r.min.x >= 0.0 && r.max.x <= wide,
                    "{label} at {wide}: {r:?}"
                );
                assert!(
                    r.height() < 30.0 && r.width() > 24.0,
                    "{label} is wrapped at {wide}: {r:?}"
                );
            }
            let title = h.get_by_label(&name).rect();
            assert!(title.height() < 30.0, "{name} is wrapped: {title:?}");
        }
        let line = |label: &str| h.get_by_label(label).rect().center().y;
        let (first, last) = (lamp_label("Pad 1"), more_label("Pad 1", false));
        let apart = (line(&first) - line(&last)).abs();
        assert!(apart < 2.0, "a player's buttons share a line at {wide}");
        // Nothing sticks out of the panel: the numbers beside the sliders end before the canvas.
        let canvas = h.get_all_by_label("Stage view").next().unwrap();
        let edge = canvas.rect().min.x;
        for number in h.get_all_by_role(Role::SpinButton) {
            let r = number.rect();
            assert!(
                r.min.x >= edge || r.max.x <= edge,
                "{r:?} at {wide}: {edge}"
            );
        }
    }
}

#[test]
fn the_cards_stay_in_order_whatever_the_controllers_do() {
    let _settings = settings_guard();
    let mut h = with(&[sony(0), sony(1), sony(2)]);
    let tops = |h: &Harness<'static, LumapApp>| {
        ["Pad 1", "Pad 2", "Pad 3"].map(|n| h.get_by_label(n).rect().min.y)
    };
    let sorted = |y: [f32; 3]| y[0] < y[1] && y[1] < y[2];
    assert!(sorted(tops(&h)));
    // Switched on again in another order, one of them as a lamp.
    show(&mut h, &[]);
    click(&mut h, "Interactive");
    show(&mut h, &[sony(2), sony(0), sony(1)]);
    assert!(sorted(tops(&h)));
}

#[test]
fn a_press_lights_up_the_card_of_the_controller_in_your_hand() {
    let _settings = settings_guard();
    let mut five: Vec<_> = (0..5).map(sony).collect();
    let mut h = with(&five);
    assert!(h.query_by_label(PRESSED).is_none());
    five[3].state.buttons = GamepadButtons(GamepadButtons::SOUTH);
    show(&mut h, &five);
    let pressed = h.get_by_label(PRESSED).rect();
    let name = h.get_by_label("Pad 4").rect();
    assert!(
        (pressed.center().y - name.center().y).abs() < 30.0,
        "on Pad 4's own card: {pressed:?} {name:?}"
    );
}

#[test]
fn a_lamp_is_picked_up_to_play_with_and_put_back_where_it_was() {
    let _settings = settings_guard();
    let pads = [sony(0), sony(1)];
    let lamp = sony(1).id();
    let mut h = with(&pads);
    click(&mut h, &lamp_label("Pad 2"));
    h.state_mut().editor.place_lamp(&lamp, place(0.4));
    show(&mut h, &pads);
    assert!(says(&h, "Found by the camera, in projector left's light"));
    assert!(!says(&h, NOT_PLACED));

    click(&mut h, &play_label("Pad 2"));
    show(&mut h, &pads);
    assert_eq!(role(&h, 1), ControllerRole::Player2);
    click(&mut h, &lamp_label("Pad 2"));
    show(&mut h, &pads);
    assert_eq!(role(&h, 1), ControllerRole::RoomLamp);
    assert!(
        says(&h, "Found by the camera, in projector left's light"),
        "its place was kept"
    );
    assert!(h.state().editor.status.contains("where it stood before"));
}

#[test]
fn a_lamp_that_goes_is_missed_by_name_and_can_be_forgotten() {
    let _settings = settings_guard();
    let mut pads = [sony(0), sony(1)];
    let lamp = sony(1).id();
    let mut h = with(&pads);
    h.state_mut().editor.rename_pad(&lamp, "Shelf");
    settle(&mut h);
    click(&mut h, &lamp_label("Shelf"));
    h.state_mut().editor.place_lamp(&lamp, place(0.4));
    pads[1].state.battery = Some("Dying");
    show(&mut h, &pads);
    assert!(says(&h, LOW_LAMP), "warned about before it dies");
    assert!(h.query_by_label("Shelf: Battery low").is_some());
    click(&mut h, &more_label("Shelf", false));
    assert!(says(&h, "Battery: nearly flat"));
    assert!(
        !says(&h, "Battery: high"),
        "only on the card that was opened"
    );

    show(&mut h, &pads[..1]);
    assert!(says(&h, AWAY));
    assert!(says(&h, &away_words(ControllerRole::RoomLamp, true, true)));
    assert!(says(&h, "Battery flat"));
    click(&mut h, "Forget Shelf");
    assert!(!h.state().editor.project.game.is_lamp(&lamp));
    assert!(!says(&h, AWAY));
    h.state_mut().editor.undo();
    settle(&mut h);
    assert!(says(&h, AWAY), "undo brings it back");
}

#[test]
fn every_controller_a_lamp_says_who_can_still_play() {
    let _settings = settings_guard();
    let pads = [sony(0), sony(1)];
    let mut h = with(&pads);
    click(&mut h, &lamp_label("Pad 1"));
    show(&mut h, &pads);
    assert!(!says(&h, NOBODY_PLAYS));
    click(&mut h, &lamp_label("Pad 2"));
    show(&mut h, &pads);
    assert!(says(&h, NOBODY_PLAYS));
    assert!(says(&h, "2 controllers: 2 lamps"));
}

#[test]
fn xbox_controllers_that_may_have_changed_places_are_asked_about_on_the_card() {
    let _settings = settings_guard();
    let pads = [xbox(0), xbox(1)];
    let mut h = with(&pads);
    click(&mut h, &lamp_label("Pad 1"));
    show(&mut h, &pads);
    assert!(!says(&h, "Is this still Pad 1?"), "chosen a moment ago");
    show(&mut h, &[]);
    show(&mut h, &pads);
    assert!(says(&h, "Is this still Pad 1?"));
    assert!(says(&h, WHICH_IS_WHICH));
    click(&mut h, "Swap Pad 1 with Pad 2");
    show(&mut h, &pads);
    assert!(!says(&h, "Is this still"));
    assert!(h.state().editor.project.game.is_lamp(&pads[1].id()));
    assert!(!h.state().editor.project.game.is_lamp(&pads[0].id()));

    show(&mut h, &[]);
    show(&mut h, &pads);
    click(&mut h, "Yes, this is Pad 1");
    assert!(!says(&h, "Is this still"));
    assert!(h.state().editor.project.game.is_lamp(&pads[1].id()));
}

#[test]
fn a_lamp_with_no_light_is_placed_by_a_click_on_the_wall() {
    let _settings = settings_guard();
    let pads = [sony(0), xbox(1)];
    let lamp = xbox(1).id();
    let mut h = with(&pads);
    click(&mut h, &lamp_label("Pad 2"));
    show(&mut h, &pads);
    assert!(says(&h, NO_LIGHT));
    assert!(h.query_by_label(&locate_label("Pad 2")).is_none());
    // Started from another view of the room: the click needs a projector's picture.
    h.state_mut().canvas.view = CanvasView::Stage;
    click(&mut h, &place_label("Pad 2"));
    assert!(h.query_by_label(STOP_PLACING).is_some());
    assert_eq!(h.state().canvas.view, CanvasView::Projector);
    let wall = h.state().canvas.last_rect.unwrap();
    click_at(&mut h, wall.lerp_inside(egui::vec2(0.25, 0.5)));
    assert!(h.query_by_label(STOP_PLACING).is_none());
    let at = h.state().editor.project.game.place_of(&lamp).cloned();
    let [x, y] = at.unwrap().projector_pos.unwrap();
    assert!((x - 0.25).abs() < 0.02 && (y - 0.5).abs() < 0.02, "{x} {y}");
    assert!(h.state().editor.status.contains("placed by hand"));
    assert!(!says(&h, NO_LIGHT));
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.game.place_of(&lamp).is_none());
}

#[test]
fn escape_stops_placing_and_moves_nothing() {
    let _settings = settings_guard();
    let pads = [sony(0), xbox(1)];
    let mut h = with(&pads);
    click(&mut h, &lamp_label("Pad 2"));
    show(&mut h, &pads);
    // A game that runs is not what Escape ends first.
    h.state_mut().editor.start_room_game(GameKind::RoomBreaker);
    settle(&mut h);
    click(&mut h, &place_label("Pad 2"));
    assert!(h.query_by_label(STOP_PLACING).is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label(STOP_PLACING).is_none());
    assert!(h.state().editor.builtin_game_active());
    assert!(h
        .state()
        .editor
        .project
        .game
        .place_of(&xbox(1).id())
        .is_none());
}

#[test]
fn a_moved_lamp_says_so_on_its_card() {
    let _settings = settings_guard();
    let mut pads = [sony(0), sony(1)];
    pads[1].state.motion = true;
    pads[1].state.accel = [0.0, 1.0, 0.0];
    let lamp = sony(1).id();
    let mut h = with(&pads);
    click(&mut h, &lamp_label("Pad 2"));
    h.state_mut().editor.place_lamp(&lamp, place(0.4));
    // It lies still, and later on its side, for a few seconds each: one reading can be a jolt
    // of the shelf, so one no longer decides.
    let start = std::time::Instant::now();
    let hold = |h: &mut Harness<'static, LumapApp>, pads: &[ControllerDevice], from: u64| {
        for ms in (from..from + 5000).step_by(20) {
            let at = start + std::time::Duration::from_millis(ms);
            h.state_mut().editor.set_pads_at(pads, at);
        }
        settle(h);
    };
    hold(&mut h, &pads, 0);
    assert!(!says(&h, Stands::Moved.words()));
    pads[1].state.accel = [1.0, 0.0, 0.0];
    hold(&mut h, &pads, 5000);
    assert!(says(&h, Stands::Moved.words()));
    assert!(h.query_by_label(&locate_label("Pad 2")).is_some());
    assert!(h.query_by_label(&place_label("Pad 2")).is_some());
}

#[test]
fn parts_are_locked_while_a_show_runs_and_the_card_says_why() {
    let _settings = settings_guard();
    let pads = [sony(0), sony(1)];
    let mut h = with(&pads);
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    if let Some(button) = h.query_by_label(&lamp_label("Pad 1")) {
        assert!(button.accesskit_node().is_disabled());
        assert!(says(&h, SHOW_RUNS));
    }
    assert!(!h
        .state_mut()
        .editor
        .bind_pad_role(&sony(0).id(), ControllerRole::RoomLamp));
}

#[test]
fn a_name_and_a_lamps_own_settings_are_behind_more() {
    let _settings = settings_guard();
    let pads = [sony(0), sony(1)];
    let lamp = sony(1).id();
    let mut h = with(&pads);
    click(&mut h, &lamp_label("Pad 2"));
    show(&mut h, &pads);
    click(&mut h, &more_label("Pad 2", false));
    click(&mut h, &buzz_label("Pad 2"));
    click(&mut h, &follow_label("Pad 2"));
    let kept = h.state().editor.project.game.lamp(&lamp).cloned().unwrap();
    assert!(!kept.rumble);
    assert!(kept.rgb.is_some(), "a colour of its own");

    let called = name_label("Pad 2");
    let field = h.get_by_role_and_label(Role::TextInput, &called);
    field.focus();
    field.type_text("Shelf");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    show(&mut h, &pads);
    assert!(h.query_by_label("Shelf").is_some());
    assert_eq!(h.state().settings.pads.given_name(&lamp), Some("Shelf"));
}

#[test]
fn the_game_waits_for_a_player_whose_controller_went_away_and_says_what_to_do() {
    let _settings = settings_guard();
    let mut two = [sony(0), sony(1)];
    let mut h = with(&two);
    h.state_mut().editor.start_room_game(GameKind::LightChase);
    settle(&mut h);
    h.state_mut().editor.launch_builtin_game();
    two[1].state.buttons = GamepadButtons(GamepadButtons::EAST);
    show(&mut h, &two);
    show(&mut h, &two[..1]);
    std::thread::sleep(std::time::Duration::from_millis(450));
    settle(&mut h);
    assert!(h.state().editor.builtin_game_paused());
    assert!(says(&h, &waiting_pill("Pad 2")));
    assert!(says(&h, &waiting_hint("Pad 2", 2)));
    assert!(
        h.query_by_label(RESUME).is_none(),
        "one button says what it does"
    );
    // Its card waits with it.
    assert!(says(&h, AWAY));
    assert!(says(&h, &away_words(ControllerRole::Player2, false, false)));
    click(&mut h, &play_without_label("Pad 2"));
    assert!(!h.state().editor.builtin_game_paused());
    show(&mut h, &two[..1]);
    assert!(!says(&h, AWAY), "it is not waited for any more");
}

#[test]
fn more_players_than_the_game_takes_are_told_who_plays() {
    let _settings = settings_guard();
    let most = GameKind::ALL.into_iter().map(most_players).max().unwrap();
    let crowd: Vec<_> = (0..=most).map(sony).collect();
    let mut h = with(&crowd[..usize::from(most)]);
    let others = "the others take over when a place is free";
    assert!(!says(&h, others), "all of them can play");
    show(&mut h, &crowd);
    assert!(says(
        &h,
        &format!("A built-in game takes up to {most}: Pad 1")
    ));
    assert!(says(&h, &format!(" and Pad {most} play, and {others}")));
    h.state_mut().editor.start_room_game(GameKind::RoomBreaker);
    settle(&mut h);
    assert!(says(&h, "Pad 1 plays Room Breaker. The others take over"));

    // Pad 1's owner goes home: the seat is given away and the next one plays.
    show(&mut h, &crowd[1..]);
    click(&mut h, &give_away_label("Pad 1"));
    show(&mut h, &crowd[1..]);
    assert!(says(&h, "Pad 2 plays Room Breaker."));
}

#[test]
fn the_light_bridge_names_the_lamps_it_reaches() {
    use crate::editor::panels::steps::lamp_ui::linked_lamps;
    let _settings = settings_guard();
    let four: Vec<_> = (0..4).map(sony).collect();
    let mut h = with(&four);
    assert_eq!(linked_lamps(&h.state().editor), None, "no lamp is chosen");
    for n in [1, 2, 3] {
        let e = &mut h.state_mut().editor;
        assert!(e.bind_pad_role(&sony(n).id(), ControllerRole::RoomLamp));
        if n != 3 {
            assert!(e.place_lamp(&sony(n).id(), place(0.2 * f64::from(n))));
        }
    }
    show(&mut h, &four);
    let words = linked_lamps(&h.state().editor).unwrap();
    assert!(words.starts_with("Linked to Pad 2 and Pad 3:"), "{words}");
    assert!(words.contains("Not linked: Pad 4."), "{words}");
    // One that is switched off is not linked, wherever it stood.
    show(&mut h, &four[..2]);
    let words = linked_lamps(&h.state().editor).unwrap();
    assert!(words.starts_with("Linked to Pad 2:"), "{words}");
    assert!(words.contains("Not linked: Pad 3 and Pad 4."), "{words}");
}
