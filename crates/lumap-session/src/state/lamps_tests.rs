#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::*;
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadButtons, GamepadSource,
};
use std::time::Duration;

const ROOM: Light = ([200, 100, 50], 0, 0);

/// The `PlayStation` pad number `n` (its light bar on handle `n`).
fn sony(n: u8) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([n, 0, 0, 0, 0, 1]),
        slot: n,
        rumble_slot: Some(16 + n),
        light: Some(n),
        state: GamepadState {
            connected: true,
            source: GamepadSource::SonyHid,
            ..GamepadState::default()
        },
    }
}

/// The Xbox pad in the place `n` of Windows' four.
fn xbox(n: u8) -> ControllerDevice {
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

fn id(n: u8) -> String {
    sony(n).id()
}

/// An editor with the pads `0..pads` here, those in `lamps` standing in the room.
fn room(pads: u8, lamps: &[u8]) -> (Editor, Vec<ControllerDevice>) {
    let mut e = Editor::new(demo_project(), None);
    let here: Vec<ControllerDevice> = (0..pads).map(sony).collect();
    e.set_pads(&here);
    for n in lamps {
        assert!(e.bind_pad_role(&id(*n), ControllerRole::RoomLamp));
    }
    e.set_pads(&here);
    e.game.active_lightbar = ROOM.0;
    (e, here)
}

/// What each light bar is told now, by its link.
fn lights(e: &mut Editor, lighting: &Lighting) -> BTreeMap<u8, Light> {
    e.game.pads.forget_lights();
    let told = e.pad_lights(lighting, true, Instant::now());
    told.into_iter().collect()
}

fn place(x: f64) -> ControllerLocation {
    ControllerLocation {
        camera_pos: [x, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([x, 0.5]),
        stage_pos: [x, 0.5],
        surface_id: None,
        confidence: 1.0,
        by_hand: false,
    }
}

#[test]
fn one_controller_and_no_roles_lights_the_room_as_it_always_did() {
    let (mut e, _) = room(1, &[]);
    assert_eq!(lights(&mut e, &Lighting::Room(ROOM))[&0], ROOM);
    let lamps = e.room_lamps();
    assert_eq!(lamps.len(), 1);
    assert_eq!(lamps[0].name, "Pad 1");
    assert_eq!(lamps[0].rgb, ROOM.0);
    assert_eq!(e.lamps_to_locate(), [id(0)]);
    e.place_lamp(&id(0), place(0.3));
    assert!(e.project.game.controller_location.is_some());
    assert!(
        e.project.game.lamps.is_empty(),
        "the show file stays as it was"
    );
}

#[test]
fn eight_controllers_light_up_as_what_they_are() {
    let (mut e, _) = room(8, &[2, 3, 6]);
    e.project.game.lamp_mut(&id(3)).rgb = Some([0, 0, 200]);
    e.project.game.lamp_mut(&id(6)).brightness = 50;
    let told = lights(&mut e, &Lighting::Room(ROOM));
    assert_eq!(told.len(), 8, "every light bar is told something");
    assert_eq!(told[&2], ROOM);
    assert_eq!(told[&3], ([0, 0, 200], 0, 0), "a colour of its own");
    assert_eq!(told[&6].0, [100, 50, 25], "half as bright");
    // The players' are the colours of their seats, all different, and dimmer than a lamp.
    let players: Vec<[u8; 3]> = [0, 1, 4, 5, 7].iter().map(|n| told[n].0).collect();
    for (i, a) in players.iter().enumerate() {
        assert!(a.iter().max().unwrap() < &100);
        assert!(players[..i].iter().all(|b| a != b), "{players:?}");
    }
    let names: Vec<String> = e.room_lamps().into_iter().map(|l| l.name).collect();
    assert_eq!(names, ["Pad 3", "Pad 4", "Pad 7"]);
}

#[test]
fn only_the_lamp_being_located_is_lit_and_the_colours_come_back() {
    let (mut e, _) = room(4, &[1, 2]);
    let white: Light = ([255, 255, 255], 0, 0);
    let before = lights(&mut e, &Lighting::Room(ROOM));
    let told = lights(&mut e, &Lighting::Only(id(2), white));
    assert_eq!(told[&2], white);
    for other in [0, 1, 3] {
        assert_eq!(told[&other], DARK);
    }
    assert!(lights(&mut e, &Lighting::Dark).values().all(|l| *l == DARK));
    assert_eq!(lights(&mut e, &Lighting::Room(ROOM)), before);
}

#[test]
fn a_light_bar_is_told_once_and_again_when_its_controller_comes_back() {
    let (mut e, here) = room(2, &[1]);
    let now = Instant::now();
    e.game.pads.forget_lights();
    assert_eq!(e.pad_lights(&Lighting::Room(ROOM), true, now).len(), 2);
    assert!(e.pad_lights(&Lighting::Room(ROOM), true, now).is_empty());
    // Unplugged and back, on another handle.
    e.set_pads(&here[..1]);
    let mut back = here[1];
    back.light = Some(9);
    e.set_pads(&[here[0], back]);
    let told = e.pad_lights(&Lighting::Room(ROOM), true, now);
    assert_eq!(told, [(9, ROOM)]);
}

#[test]
fn a_lamp_that_dies_is_missed_by_name_and_is_a_lamp_again_when_it_is_back() {
    let (mut e, mut here) = room(3, &[2]);
    assert!(e.rename_pad(&id(2), "Shelf"));
    e.place_lamp(&id(2), place(0.8));
    here[2].state.battery = Some("Dying");
    e.set_pads(&here);
    e.set_pads(&here[..2]);
    assert!(e.status.contains("Shelf went out"), "{}", e.status);
    assert!(e.status.contains("its place is kept"), "{}", e.status);
    let lamp = &e.room_lamps()[0];
    assert!(!lamp.here);
    assert_eq!(lamp.name, "Shelf");
    assert_eq!(lamp.place.as_ref().unwrap().stage_pos[0], 0.8);
    assert_eq!(e.pads_away(), [(id(2), ControllerRole::RoomLamp)]);
    assert!(e.lamps_to_locate().is_empty());
    // Players did not take its part meanwhile.
    assert!(e.game.pads.pads.iter().all(|p| p.role.player().is_some()));
    // Back, in another order.
    here[2].state.battery = Some("High");
    e.set_pads(&[here[2], here[1], here[0]]);
    assert_eq!(e.status, "Shelf is back as a lamp.");
    assert_eq!(e.game.pads.pads[0].role, ControllerRole::RoomLamp);
    assert_eq!(
        e.game.pads.find(&id(0)).unwrap().role,
        ControllerRole::Player1
    );
}

#[test]
fn a_lamp_is_never_a_player_whatever_is_pressed_on_it() {
    let (mut e, mut here) = room(2, &[0, 1]);
    here[0].state.left_x = 1.0;
    here[0].state.buttons = GamepadButtons(GamepadButtons::SOUTH);
    let player = e.set_pads(&here);
    assert!(!player.connected, "all lamps: nobody plays");
    assert!(!e.game.gamepad_state.connected);
    assert_eq!(
        e.remote_pad().buttons,
        GamepadButtons(0),
        "and no rule fires"
    );
    // Rumble for the player goes nowhere rather than to a lamp on a shelf.
    assert!(e
        .rumble_slots(&super::super::pads::PadTarget::Player)
        .is_empty());
}

#[test]
fn an_arc_taps_the_lamp_it_struck_and_no_other() {
    let (mut e, _) = room(4, &[1, 2, 3]);
    e.project.game.lamp_mut(&id(3)).rumble = false;
    e.feel_strikes(0b110, RumblePulse::TAP);
    let buzz = |e: &Editor, n: u8| e.game.pads.live.get(&id(n)).unwrap().rumble;
    assert!(buzz(&e, 1).is_none());
    assert!(buzz(&e, 2).is_some());
    assert!(buzz(&e, 3).is_none(), "it was told not to buzz");
    assert!(e.game.pending_rumble.is_none());
    // Blackout and vibration off hold for every lamp.
    e.game.pads.live.hush();
    e.project.blackout = true;
    e.feel_strikes(0b111, RumblePulse::TAP);
    e.trigger_room_rumble(RumblePulse::TAP);
    e.project.blackout = false;
    e.project.game.vibration = false;
    e.trigger_room_rumble(RumblePulse::TAP);
    assert!((0..4).all(|n| buzz(&e, n).is_none()));
}

#[test]
fn each_lamp_keeps_its_own_place_and_undo_takes_back_one_at_a_time() {
    let (mut e, _) = room(3, &[1, 2]);
    e.place_lamp(&id(1), place(0.2));
    e.place_lamp(&id(2), place(0.7));
    let at = |e: &Editor, n: u8| e.project.game.place_of(&id(n)).map(|p| p.stage_pos[0]);
    assert_eq!((at(&e, 1), at(&e, 2)), (Some(0.2), Some(0.7)));
    e.undo();
    assert_eq!((at(&e, 1), at(&e, 2)), (Some(0.2), None));
    e.redo();
    // Picked up to play with, then put back: it is where it was.
    assert!(e.play_with_pad(&id(2)));
    assert_eq!(e.room_lamps().len(), 1);
    assert!(e.bind_pad_role(&id(2), ControllerRole::RoomLamp));
    assert_eq!(at(&e, 2), Some(0.7));
    assert!(e.status.contains("where it stood before"), "{}", e.status);
    assert!(e.forget_pad(&id(2)));
    assert!(e.project.game.lamp(&id(2)).is_none());
    e.undo();
    assert_eq!(at(&e, 2), Some(0.7));
}

#[test]
fn the_first_lamp_takes_the_place_the_one_controller_had() {
    let (mut e, _) = room(1, &[]);
    e.place_lamp(&id(0), place(0.4));
    assert!(e.bind_pad_role(&id(0), ControllerRole::RoomLamp));
    assert!(e.project.game.controller_location.is_none());
    assert_eq!(e.project.game.place_of(&id(0)).unwrap().stage_pos[0], 0.4);
}

#[test]
fn xbox_pads_known_only_by_their_place_are_asked_about_and_can_be_swapped() {
    let mut e = Editor::new(demo_project(), None);
    let both = [xbox(0), xbox(1)];
    let (a, b) = (both[0].id(), both[1].id());
    e.set_pads(&both);
    assert!(e.bind_pad_role(&a, ControllerRole::RoomLamp));
    assert!(e.rename_pad(&a, "Shelf"));
    e.set_pads(&both);
    e.place_lamp(&a, place(0.1));
    assert!(!e.pad_in_doubt(&a), "it was chosen a moment ago");
    // Switched off and on: Windows may have given them each other's places.
    e.set_pads(&[]);
    e.set_pads(&both);
    assert!(e.pad_in_doubt(&a));
    assert!(!e.pad_in_doubt(&b), "the show has no part for it");
    assert!(
        !e.pad_in_doubt(&id(0)),
        "nor does it doubt one with an address"
    );
    assert!(e.swap_pads(&a, &b));
    e.set_pads(&both);
    assert!(!e.pad_in_doubt(&a) && !e.pad_in_doubt(&b));
    assert_eq!(e.pad_name(&b), "Shelf");
    assert!(e.project.game.is_lamp(&b) && !e.project.game.is_lamp(&a));
    assert_eq!(e.project.game.place_of(&b).unwrap().stage_pos[0], 0.1);
    // Or it is still the same one.
    e.set_pads(&[]);
    e.set_pads(&both);
    e.vouch_for_pad(&b);
    assert!(!e.pad_in_doubt(&b));
}

#[test]
fn parts_hold_still_while_a_show_runs() {
    let (mut e, _) = room(2, &[1]);
    e.show_mode = true;
    assert!(!e.bind_pad_role(&id(0), ControllerRole::RoomLamp));
    assert!(e.status.contains("while the show runs"), "{}", e.status);
    assert!(!e.play_with_pad(&id(1)));
    assert!(!e.forget_pad(&id(1)));
    assert!(e.project.game.is_lamp(&id(1)));
}

#[test]
fn a_lamps_own_flat_battery_dims_it_alone() {
    let (mut e, mut here) = room(3, &[1, 2]);
    here[1].state.battery = Some("Dying");
    e.power.dims_low_pads = true;
    e.power.dim_factor = 0.4;
    e.set_pads(&here);
    let told = lights(&mut e, &Lighting::Room(ROOM));
    assert!(told[&1].0[0] < ROOM.0[0], "{told:?}");
    assert_eq!(told[&2], ROOM);
}

#[test]
fn a_light_bar_nobody_claims_is_the_only_unlit_lamps_and_else_lights_the_room() {
    let (mut e, mut here) = room(2, &[1]);
    here[1].light = None;
    e.set_pads(&here);
    e.game.pads.spare_light = Some(7);
    assert_eq!(e.light_link(&id(1)), Some(7));
    assert_eq!(lights(&mut e, &Lighting::Room(ROOM))[&7], ROOM);
    // Two lamps could both be meant: neither is taken for it, and it goes dark for a scan.
    let (mut e, mut here) = room(3, &[1, 2]);
    here[1].light = None;
    here[2].light = None;
    e.set_pads(&here);
    e.game.pads.spare_light = Some(7);
    assert_eq!(e.light_link(&id(1)), None);
    assert_eq!(lights(&mut e, &Lighting::Dark)[&7], DARK);
}

#[test]
fn a_pad_is_asked_for_by_its_name_its_id_or_its_number_as_a_lamp() {
    let (mut e, _) = room(4, &[2, 3]);
    assert!(e.rename_pad(&id(3), "Shelf"));
    assert_eq!(e.find_pad("shelf"), Some(id(3)));
    assert_eq!(e.find_pad(&id(1)), Some(id(1)));
    assert_eq!(e.find_pad("2"), Some(id(3)), "the second lamp");
    assert_eq!(e.find_pad("9"), None);
}

#[test]
fn seats_past_four_have_colours_of_their_own() {
    let all: Vec<[u8; 3]> = (1..=12).map(seat_rgb).collect();
    for (i, a) in all.iter().enumerate() {
        assert!(a.iter().any(|c| *c > 30), "seat {} is lit", i + 1);
        assert!(all[..i].iter().all(|b| a != b), "{all:?}");
    }
}

#[test]
fn a_moved_lamp_says_so_until_it_is_placed_again() {
    let (mut e, _) = room(2, &[1]);
    let start = Instant::now();
    let mut lying = sony(1);
    lying.state.motion = true;
    lying.state.accel = [0.0, 1.0, 0.0];
    e.place_lamp(&id(1), place(0.5));
    // It is watched once it has lain still, and has to lie another way up for a while: one
    // reading can be a jolt.
    let hold = |e: &mut Editor, pad: ControllerDevice, from: u64| {
        for ms in (from..from + 5000).step_by(20) {
            e.set_pads_at(&[sony(0), pad], start + Duration::from_millis(ms));
        }
    };
    hold(&mut e, lying, 0);
    assert!(!e.lamp_moved(&id(1)));
    let mut tipped = lying;
    tipped.state.accel = [1.0, 0.0, 0.0];
    hold(&mut e, tipped, 5000);
    assert!(e.lamp_moved(&id(1)));
    e.place_lamp(&id(1), place(0.6));
    assert!(!e.lamp_moved(&id(1)));
    // Undo brings back the place it was moved from, so it was moved from it again.
    assert!(e.undo());
    assert!(e.lamp_moved(&id(1)));
}

#[test]
fn another_show_finds_the_controllers_by_their_names_with_parts_of_its_own() {
    let (mut old, here) = room(2, &[1]);
    assert!(old.rename_pad(&id(1), "Shelf"));
    old.game.sticks.rests.insert(id(0), [0.1, 0.0, 0.0, 0.0]);
    let mut new = Editor::new(demo_project(), None);
    new.adopt_services(&mut old);
    new.set_pads(&here);
    assert_eq!(new.pad_name(&id(1)), "Shelf");
    assert!(new.game.sticks.rests.contains_key(&id(0)));
    assert!(!new.project.game.has_lamps());
    assert_eq!(new.game.pads.pads[1].role, ControllerRole::Player2);
}

#[test]
fn what_the_game_tells_its_player_shows_in_their_hands_beside_the_lamps() {
    let (mut e, _) = room(3, &[2]);
    let red: Light = ([255, 0, 0], 10, 10);
    e.game.lamp_owner = "Game";
    e.game.active_lightbar = red.0;
    let told = lights(&mut e, &Lighting::Room(red));
    assert_eq!(told[&0], red, "Player 1 is hit");
    assert_eq!(told[&2], red, "and the room with them");
    assert_eq!(told[&1], (seat_rgb(2), 0, 0), "not Player 2");
    // The room's own light is for the lamps alone.
    e.game.lamp_owner = "Manual";
    let told = lights(&mut e, &Lighting::Room(ROOM));
    assert_eq!(told[&0], (seat_rgb(1), 0, 0));
}

#[test]
fn a_player_who_drops_out_has_a_card_and_a_seat_to_come_back_to() {
    let (mut e, here) = room(3, &[]);
    let t = Instant::now();
    e.set_pads_at(&[here[0], here[2]], t);
    assert_eq!(e.pads_away(), [(id(1), ControllerRole::Player2)]);
    assert!(!e.has_chosen_part(&id(1)));
    assert_eq!(
        e.status,
        "Pad 2 went away. Switch it on and it is back where it was."
    );
    e.set_pads_at(&here, t + Duration::from_secs(2));
    assert_eq!(e.status, "Pad 2 is back as Player 2.");
    assert!(e.pads_away().is_empty());

    // It goes again, and its owner with it.
    e.set_pads_at(&[here[0], here[2]], t + Duration::from_secs(3));
    e.give_seat_away(&id(1));
    assert_eq!(e.status, "The seat of Pad 2 is free.");
    assert!(e.pads_away().is_empty());
    // Not waited for either when nobody says so.
    e.set_pads_at(&here, t + Duration::from_secs(4));
    e.set_pads_at(&[here[0], here[2]], t + Duration::from_secs(5));
    assert_eq!(e.pads_away().len(), 1);
    e.set_pads_at(&[here[0], here[2]], t + Duration::from_secs(40));
    assert!(e.pads_away().is_empty());
}

#[test]
fn a_lamp_known_only_by_its_place_keeps_its_name_while_it_is_out() {
    let mut e = Editor::new(demo_project(), None);
    let here = [xbox(0), xbox(1)];
    e.set_pads(&here);
    assert!(e.bind_pad_role(&here[1].id(), ControllerRole::RoomLamp));
    e.set_pads(&here[..1]);
    assert_eq!(e.pad_name(&here[1].id()), "Pad 2");
    assert!(e.status.contains("Pad 2"), "{}", e.status);
    // Another one switched on meanwhile is not taken for it.
    e.set_pads(&[xbox(0), xbox(2)]);
    assert_eq!(e.pad_name(&xbox(2).id()), "Pad 3");
}

#[test]
fn a_controller_whose_address_is_read_late_does_not_go_and_come_back() {
    let mut e = Editor::new(demo_project(), None);
    e.set_pads(&[xbox(0), xbox(1)]);
    assert!(e.rename_pad(&xbox(0).id(), "Red"));
    e.status.clear();
    let mut known = sony(7);
    known.rumble_slot = Some(0);
    e.set_pads(&[xbox(1), known]);
    assert_eq!(e.status, "", "nobody went away");
    assert!(e.pads_away().is_empty());
    let role = e.game.pads.find(&known.id()).unwrap().role;
    assert_eq!(role, ControllerRole::Player1, "its seat is its own");
    assert_eq!(e.pad_name(&known.id()), "Red");
}

#[test]
fn a_lamp_chosen_before_its_address_was_read_stays_a_lamp() {
    // DS4Windows runs with its UDP server off, and somebody switches it on.
    let mut e = Editor::new(demo_project(), None);
    let both = [xbox(0), xbox(1)];
    e.set_pads(&both);
    assert!(e.bind_pad_role(&both[1].id(), ControllerRole::RoomLamp));
    assert!(e.place_lamp(&both[1].id(), place(0.4)));
    e.set_pads(&both);
    let mut known = sony(7);
    known.rumble_slot = Some(1);
    let now = [xbox(0), known];
    e.set_pads(&now);
    let lamp = e.game.pads.find(&known.id()).unwrap();
    assert_eq!(lamp.role, ControllerRole::RoomLamp);
    assert_eq!(lamp.label, "Pad 2");
    assert_eq!(e.project.game.place_of(&known.id()), Some(&place(0.4)));
    assert!(e.pads_away().is_empty());
    // Undo brings back the state before it was placed, under the old name.
    e.undo();
    e.set_pads(&now);
    let lamp = e.game.pads.find(&known.id()).unwrap();
    assert_eq!(lamp.role, ControllerRole::RoomLamp);

    // A part chosen on another day says nothing about the one in that place today.
    let mut e = Editor::new(demo_project(), None);
    e.project
        .game
        .set_pad_role("slot:1", ControllerRole::RoomLamp, None);
    e.set_pads(&both);
    e.set_pads(&now);
    let role = e.game.pads.find(&known.id()).unwrap().role;
    assert_eq!(role, ControllerRole::Player2);
}

#[test]
fn forgotten_lamp_keeps_later_lamp_numbers_through_go_undo_redo_and_mid_fade() {
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};

    let (mut e, _here) = room(3, &[0, 1, 2]);
    let (a, b, c) = (id(0), id(1), id(2));
    // Initial colours so Undo clearly distinguishes A, B, and C.
    e.project.game.lamp_mut(&a).rgb = Some([10, 10, 10]);
    e.project.game.lamp_mut(&b).rgb = Some([20, 20, 20]);
    e.project.game.lamp_mut(&c).rgb = Some([30, 30, 30]);
    e.commit();
    // Cue 0 lights A red, B green, C blue with a 1s fade.
    e.edit(|p| {
        let mut cue = lumap_core::cues::Cue {
            id: "c1".into(),
            name: "Tri".into(),
            fade_seconds: 1.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: BTreeMap::new(),
        };
        cue.values.insert(
            "/game/lamp/1/rgb".into(),
            ParamValue::Text("#ff0000".into()),
        );
        cue.values.insert(
            "/game/lamp/2/rgb".into(),
            ParamValue::Text("#00ff00".into()),
        );
        cue.values.insert(
            "/game/lamp/3/rgb".into(),
            ParamValue::Text("#0000ff".into()),
        );
        p.cues.push(cue);
    });
    // Forget A, GO cue, finish fade: B stays green, C stays blue.
    assert!(e.forget_pad(&a));
    assert!(e.cue_go(0, 10.0));
    e.tick_cues(11.0);
    assert_eq!(
        e.project.game.lamp(&b).and_then(|l| l.rgb),
        Some([0, 255, 0])
    );
    assert_eq!(
        e.project.game.lamp(&c).and_then(|l| l.rgb),
        Some([0, 0, 255])
    );
    // Undo brings A back at #1 with its own colour (never B's green), B and C keep theirs.
    assert!(e.undo());
    assert_eq!(e.project.game.lamp_number(&a), Some(1));
    assert_eq!(e.project.game.lamp_number(&b), Some(2));
    assert_eq!(e.project.game.lamp_number(&c), Some(3));
    assert_eq!(
        e.project.game.lamp(&a).and_then(|l| l.rgb),
        Some([10, 10, 10])
    );
    assert_eq!(
        e.project.game.lamp(&b).and_then(|l| l.rgb),
        Some([0, 255, 0])
    );
    assert_eq!(
        e.project.game.lamp(&c).and_then(|l| l.rgb),
        Some([0, 0, 255])
    );
    assert_eq!(e.project.cues[0].values.len(), 3);
    // Redo removes A again while B and C keep their colours.
    assert!(e.redo());
    assert_eq!(e.project.game.lamp(&a), None);
    assert_eq!(
        e.project.game.lamp(&b).and_then(|l| l.rgb),
        Some([0, 255, 0])
    );
    assert_eq!(
        e.project.game.lamp(&c).and_then(|l| l.rgb),
        Some([0, 0, 255])
    );

    // Mid-fade forget: start fade on A/B/C, forget A at t=20.4, finish at t=21.0.
    assert!(e.undo());
    assert!(e.cue_go(0, 20.0));
    e.tick_cues(20.4);
    assert!(e.forget_pad(&a));
    e.tick_cues(21.0);
    assert_eq!(
        e.project.game.lamp(&b).and_then(|l| l.rgb),
        Some([0, 255, 0])
    );
    assert_eq!(
        e.project.game.lamp(&c).and_then(|l| l.rgb),
        Some([0, 0, 255])
    );

    // Wall-button / held-rule param target on /game/lamp/3/rgb still drives C.
    let patch = ParamPatch {
        address: ParamAddress::parse("/game/lamp/3/rgb").unwrap(),
        value: ParamValue::Text("#ffff00".into()),
    };
    assert!(e.handle_control(&patch, 22.0));
    assert_eq!(
        e.project.game.lamp(&c).and_then(|l| l.rgb),
        Some([255, 255, 0])
    );
}
