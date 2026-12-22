#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::*;
use crate::state::lamps::{Lighting, RoomLamp, DARK};
use lumap_core::haptics::ControllerRole;
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};

/// The `PlayStation` controller number `n`, lying level, with a gyro unless `plain`.
fn sony(n: u8, plain: bool) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([n, 0, 0, 0, 0, 1]),
        slot: n,
        rumble_slot: Some(16 + n),
        light: Some(n),
        state: GamepadState {
            connected: true,
            source: GamepadSource::SonyHid,
            motion: !plain,
            accel: [0.0, 1.0, 0.0],
            ..GamepadState::default()
        },
    }
}

fn id(n: u8) -> String {
    sony(n, false).id()
}

/// An editor and the controllers its hub reads, a hundred times a second.
struct Room {
    e: Editor,
    pads: Vec<ControllerDevice>,
    now: Instant,
}

impl Room {
    /// The controllers `0..pads` are here, and those in `lamps` stand in the room.
    fn with(pads: u8, lamps: &[u8]) -> Self {
        let mut e = Editor::new(demo_project(), None);
        e.project.game.vibration = true;
        let mut room = Self {
            e,
            pads: (0..pads).map(|n| sony(n, false)).collect(),
            now: Instant::now(),
        };
        room.wait(0.02);
        for n in lamps {
            assert!(room.e.bind_pad_role(&id(*n), ControllerRole::RoomLamp));
        }
        room.wait(0.02);
        room
    }

    fn wait(&mut self, secs: f64) {
        for _ in 0..(secs * 100.0).round() as u32 {
            self.now += Duration::from_millis(10);
            self.e.set_pads_at(&self.pads, self.now);
        }
    }

    /// Turns the controller `n` to the right by `across` of the picture's width (30 degrees).
    fn turn(&mut self, n: usize, across: f32) {
        self.pads[n].state.gyro = [0.0, -30.0 * across / 0.25, 0.0];
        self.wait(0.25);
        self.pads[n].state.gyro = [0.0; 3];
    }

    fn trigger(&mut self, n: usize, pulled: bool) {
        self.pads[n].state.rt = if pulled { 255 } else { 0 };
        self.wait(0.05);
    }

    fn lamp(&self, n: u8) -> RoomLamp {
        let mut lamps = self.e.room_lamps().into_iter();
        lamps.find(|l| l.id == id(n)).unwrap()
    }

    fn place(&self, n: u8) -> Option<ControllerLocation> {
        self.e.project.game.place_of(&id(n)).cloned()
    }

    /// The ring of the lamp being placed.
    fn ring(&self) -> PlacingRing {
        let rings = self.e.placing_rings(self.now);
        rings.into_iter().find(|r| !r.locked).unwrap()
    }
}

fn across(place: &ControllerLocation) -> f64 {
    place.projector_pos.unwrap()[0]
}

fn found(x: f64) -> ControllerLocation {
    ControllerLocation {
        camera_pos: [x, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([x, 0.5]),
        stage_pos: [x, 0.5],
        surface_id: None,
        confidence: 0.9,
        by_hand: false,
    }
}

#[test]
fn a_lamp_with_no_place_follows_where_it_points_while_its_trigger_is_held() {
    let mut room = Room::with(2, &[1]);
    assert_eq!(room.lamp(1).stands, Stands::NotPlaced);
    assert_eq!(room.lamp(1).at, None);
    let steps = room.e.history.undo_len();
    room.trigger(1, true);
    room.turn(1, 0.2);
    let lamp = room.lamp(1);
    assert_eq!(lamp.stands, Stands::Following);
    let at = lamp.at.unwrap();
    assert!((across(&at) - 0.7).abs() < 0.03, "{at:?}");
    assert_eq!(at.projector.as_deref(), Some("left"));
    // Letting go ends it, and the show was never changed.
    room.trigger(1, false);
    assert_eq!(room.lamp(1).stands, Stands::NotPlaced);
    assert_eq!(room.lamp(1).at, None);
    assert_eq!(room.place(1), None);
    assert_eq!(room.e.history.undo_len(), steps);
}

#[test]
fn something_leaning_on_the_trigger_of_a_lamp_on_a_shelf_steers_nothing() {
    let mut room = Room::with(2, &[1]);
    room.trigger(1, true);
    room.wait(LAID_DOWN + 1.0);
    assert_eq!(room.lamp(1).stands, Stands::NotPlaced);
}

#[test]
fn a_place_the_camera_found_wins_over_pointing_and_over_a_place_by_hand() {
    let mut room = Room::with(2, &[1]);
    assert!(room.e.place_lamp(&id(1), found(0.3)));
    room.trigger(1, true);
    room.turn(1, 0.2);
    let lamp = room.lamp(1);
    assert_eq!((lamp.stands, lamp.at), (Stands::Found, Some(found(0.3))));
    // Placed by hand, then found: it is found, and says so.
    let by_hand = room.e.place_on("left", Vec2::new(0.8, 0.5));
    room.e.place_lamp(&id(1), by_hand);
    assert_eq!(room.lamp(1).stands, Stands::ByHand);
    room.e.place_lamp(&id(1), found(0.35));
    let lamp = room.lamp(1);
    assert_eq!((lamp.stands, lamp.at), (Stands::Found, Some(found(0.35))));
}

#[test]
fn pointing_at_the_spot_and_pulling_the_trigger_places_a_lamp() {
    let mut room = Room::with(2, &[1]);
    // The trigger is still held from steering: that pull is not the one.
    room.trigger(1, true);
    assert!(room.e.start_placing(&id(1)));
    room.wait(0.2);
    assert!(room.e.game.pads.placing.is_some());
    assert_eq!(room.ring().pos, [0.5, 0.5], "it starts in the middle");
    assert_eq!(room.ring().rgb, player_rgb(1));
    let hint = room.e.placing_hint().unwrap();
    assert!(hint.contains("pull the trigger") && hint.contains("recentre"));
    room.trigger(1, false);
    // The ring follows with the trigger let go, and nothing is painted or grabbed.
    room.turn(1, 0.2);
    assert!((room.ring().pos[0] - 0.7).abs() < 0.03);
    assert_eq!(room.lamp(1).stands, Stands::Following);
    let steps = room.e.history.undo_len();
    room.trigger(1, true);
    assert!(room.e.game.pads.placing.is_none());
    let place = room.place(1).unwrap();
    assert!(place.by_hand && (across(&place) - 0.7).abs() < 0.03);
    assert_eq!(room.lamp(1).stands, Stands::ByHand);
    assert!(
        room.e.status.contains("placed by hand"),
        "{}",
        room.e.status
    );
    let painting = |room: &Room| {
        let views = room.e.controller_pointers();
        views.iter().any(|v| v.trigger_down)
    };
    assert!(!painting(&room), "the pull that placed it paints nothing");
    let live = room.e.game.pads.live.get(&id(1)).unwrap();
    assert!(live.rumble.is_some(), "a tap in the hand");
    assert!(live.is_in_hand());
    let rings = room.e.placing_rings(room.now);
    assert!(rings.len() == 1 && rings[0].locked, "{rings:?}");
    room.trigger(1, false);
    room.wait(2.0);
    assert!(room.e.placing_rings(room.now).is_empty());
    room.trigger(1, true);
    assert!(painting(&room), "the next pull is the show's again");
    // One step, there and back.
    assert_eq!(room.e.history.undo_len(), steps + 1);
    room.trigger(1, false);
    assert!(room.e.undo());
    assert_eq!(room.place(1), None);
    assert!(room.e.redo());
    assert_eq!(room.place(1), Some(place));
    assert!(room.e.unplace_lamp(&id(1)));
    assert_eq!(room.lamp(1).stands, Stands::NotPlaced);
    assert!(room.e.undo());
    assert_eq!(room.lamp(1).stands, Stands::ByHand);
}

#[test]
fn a_show_that_starts_ends_placing_and_shows_no_ring() {
    let mut room = Room::with(2, &[1]);
    assert!(room.e.start_placing(&id(1)));
    room.wait(0.05);
    room.e.enter_show_mode();
    assert!(room.e.game.pads.placing.is_none());
    assert!(room.e.status.contains("Placing the lamp has stopped"));
    room.trigger(1, true);
    assert_eq!(room.place(1), None);
    assert!(room.e.placing_rings(room.now).is_empty());
    assert!(!room.e.start_placing(&id(1)));
    assert_eq!(room.e.status, OFF_IN_A_SHOW);
    // However it came to be live, no ring is drawn.
    room.e.game.pads.placing = Some(Placing {
        id: id(1),
        ..Placing::default()
    });
    assert!(room.e.placing_rings(room.now).is_empty());
    // One with no place may still be steered.
    room.wait(0.02);
    assert_eq!(room.lamp(1).stands, Stands::Following);
}

#[test]
fn two_of_a_kind_take_turns_and_only_the_one_whose_turn_it_is_counts() {
    let mut room = Room::with(3, &[1, 2]);
    assert!(room.e.start_placing_all());
    room.wait(0.05);
    assert!(room.e.placing_hint().unwrap().starts_with("Lamp 1 of 2."));
    let lights = |room: &mut Room| {
        room.e.game.pads.forget_lights();
        let lighting = Lighting::Room(([9, 9, 9], 0, 0));
        let told = room.e.pad_lights(&lighting, true, room.now);
        [0, 1, 2].map(|link| told.iter().find(|(l, _)| *l == link).unwrap().1)
    };
    assert_eq!(lights(&mut room), [DARK, (player_rgb(1), 0, 0), DARK]);
    // The other lamp's trigger does nothing.
    room.trigger(2, true);
    room.trigger(2, false);
    assert_eq!((room.place(1), room.place(2)), (None, None));
    room.turn(1, -0.2);
    room.trigger(1, true);
    assert!(room.place(1).is_some());
    assert!(room.e.status.contains("Next: "), "{}", room.e.status);
    assert!(room.e.placing_hint().unwrap().starts_with("Lamp 2 of 2."));
    assert_eq!(lights(&mut room), [DARK, DARK, (player_rgb(2), 0, 0)]);
    assert_eq!(room.ring().rgb, player_rgb(2));
    room.turn(2, 0.2);
    room.trigger(2, true);
    let (one, two) = (room.place(1).unwrap(), room.place(2).unwrap());
    assert!(
        across(&one) < 0.35 && across(&two) > 0.65,
        "{one:?} {two:?}"
    );
    assert!(room.e.game.pads.placing.is_none());
    // Each is its own step.
    room.e.undo();
    assert!(room.place(1).is_some() && room.place(2).is_none());
}

#[test]
fn a_controller_that_sleeps_keeps_its_place_and_its_turn() {
    let mut room = Room::with(2, &[1]);
    let by_hand = room.e.place_on("left", Vec2::new(0.8, 0.5));
    room.e.place_lamp(&id(1), by_hand.clone());
    room.wait(5.0);
    let lamp = room.pads.pop().unwrap();
    room.wait(1.0);
    let away = room.lamp(1);
    assert!(!away.here && away.stands == Stands::ByHand);
    assert_eq!(away.at, Some(by_hand.clone()));
    room.pads.push(lamp);
    room.wait(6.0);
    assert_eq!(room.lamp(1).stands, Stands::ByHand);
    // It goes in the middle of its turn, and comes back with its trigger under a thumb.
    assert!(room.e.start_placing(&id(1)));
    room.wait(0.1);
    room.pads.pop();
    room.wait(1.0);
    let hint = room.e.placing_hint().unwrap();
    assert!(hint.contains("is not connected"), "{hint}");
    let mut held = lamp;
    held.state.rt = 255;
    room.pads.push(held);
    room.wait(0.5);
    assert_eq!(room.place(1), Some(by_hand));
    assert!(
        room.e.game.pads.placing.is_some(),
        "that pull places nothing"
    );
}

#[test]
fn one_that_cannot_point_is_dragged_there() {
    let mut room = Room::with(2, &[1]);
    room.pads[1] = sony(1, true);
    room.wait(0.02);
    assert!(room.e.start_placing(&id(1)));
    room.trigger(1, true);
    room.trigger(1, false);
    room.trigger(1, true);
    assert_eq!(room.place(1), None, "its trigger points at nothing");
    let hint = room.e.placing_hint().unwrap();
    assert!(hint.contains("sends no motion") && hint.contains("Drag the ring"));
    assert_eq!(room.ring().pos, [0.5, 0.5]);
    room.e.placing_on("right");
    room.e.drag_placing(Vec2::new(0.25, 0.4));
    let ring = room.ring();
    assert_eq!((ring.projector.as_str(), ring.pos), ("right", [0.25, 0.4]));
    let place = room.e.place_on("right", Vec2::new(0.25, 0.4));
    room.e.put_lamp(place, false, room.now);
    let lamp = room.lamp(1);
    assert_eq!(lamp.stands, Stands::ByHand);
    assert_eq!(lamp.at.unwrap().projector.as_deref(), Some("right"));
}

#[test]
fn with_none_connected_a_place_can_be_given_and_one_switched_on_takes_its_turn() {
    let mut room = Room::with(0, &[]);
    assert!(room.e.start_placing_all());
    let hint = room.e.placing_hint().unwrap();
    assert!(hint.starts_with("No controller is connected."), "{hint}");
    let place = room.e.place_on("left", Vec2::new(0.4, 0.4));
    room.e.put_lamp(place.clone(), false, room.now);
    assert_eq!(room.e.project.game.controller_location, Some(place));
    // Switched on in the middle: now it points.
    assert!(room.e.start_placing_all());
    room.pads.push(sony(0, false));
    room.wait(0.1);
    assert!(room.e.placing_points());
    room.turn(0, 0.2);
    room.trigger(0, true);
    let place = room.e.project.game.controller_location.clone().unwrap();
    assert!((across(&place) - 0.7).abs() < 0.03, "{place:?}");
}

#[test]
fn a_moved_lamp_is_not_drawn_where_it_was_put_except_in_a_show() {
    let mut room = Room::with(2, &[1]);
    let by_hand = room.e.place_on("left", Vec2::new(0.8, 0.5));
    let moved = |room: &mut Room| {
        room.e.game.pads.live.get_mut(&id(1)).unwrap().moved = true;
        room.lamp(1)
    };
    room.e.place_lamp(&id(1), by_hand.clone());
    let lamp = moved(&mut room);
    assert_eq!((lamp.stands, lamp.at), (Stands::Moved, None));
    room.e.show_mode = true;
    assert_eq!(room.lamp(1).at, Some(by_hand));
    room.e.show_mode = false;
    // One the camera found stays where it was seen, and says it was moved.
    room.e.place_lamp(&id(1), found(0.3));
    assert_eq!(room.lamp(1).stands, Stands::Found);
    let lamp = moved(&mut room);
    assert_eq!((lamp.stands, lamp.at), (Stands::Moved, Some(found(0.3))));
}

#[test]
fn a_colour_of_its_own_is_the_colour_of_its_ring_unless_it_is_too_dark_to_see() {
    let mut room = Room::with(2, &[1]);
    room.e.project.game.lamp_mut(&id(1)).rgb = Some([10, 200, 30]);
    assert_eq!(room.e.placing_rgb(&id(1)), [10, 200, 30]);
    room.e.project.game.lamp_mut(&id(1)).rgb = Some([0, 0, 0]);
    assert_eq!(room.e.placing_rgb(&id(1)), player_rgb(1));
}
