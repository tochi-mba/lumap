#![allow(clippy::unwrap_used)]
use super::*;
use lumap_core::haptics::ControllerRole;
use lumap_sources::live_input::gamepad::GamepadButtons;

fn at(ms: u64, start: Instant) -> Instant {
    start + Duration::from_millis(ms)
}

/// A controller lying on a shelf: one g straight down, not turning.
fn lying() -> GamepadState {
    GamepadState {
        connected: true,
        motion: true,
        accel: [0.0, 1.0, 0.0],
        ..GamepadState::default()
    }
}

fn pad(id: &str, state: GamepadState) -> PadView {
    PadView {
        id: id.into(),
        label: id.into(),
        via: "",
        role: ControllerRole::RoomLamp,
        auto: false,
        state,
        rumble_slot: None,
        light: None,
    }
}

#[test]
fn a_press_lights_the_card_and_something_leaning_on_a_button_does_not() {
    let t = Instant::now();
    let mut live = PadLive::new(&lying(), t);
    assert!(!live.is_pressed(t));
    let held = GamepadState {
        buttons: GamepadButtons(GamepadButtons::SOUTH),
        ..lying()
    };
    live.feel(&held, at(100, t));
    assert!(live.is_pressed(at(600, t)));
    live.feel(&lying(), at(700, t));
    assert!(!live.is_pressed(at(2000, t)), "let go a while ago");
    // A book on the trigger: lit at first, then taken for what it is.
    let leaning = GamepadState { lt: 255, ..lying() };
    for s in 3..20 {
        live.feel(&leaning, at(s * 1000, t));
    }
    assert!(!live.is_pressed(at(20_000, t)));
    assert!(live.trigger(at(4000, t)) > 0.9);
    assert!(
        live.trigger(at(20_000, t)) < 0.1,
        "it does not hold an effect on"
    );
    // A finger beside it still shows.
    let both = GamepadState {
        buttons: GamepadButtons(GamepadButtons::EAST),
        ..leaning
    };
    live.feel(&both, at(21_000, t));
    assert!(live.is_pressed(at(21_000, t)));
}

#[test]
fn a_lamp_that_falls_or_is_carried_off_was_moved_and_one_that_buzzes_was_not() {
    // It lies still for four seconds before anything happens, and lies tipped for a second: a
    // single reading used to decide, so a jolt of the shelf counted as a move.
    let t = Instant::now();
    let mut live = PadLive::new(&lying(), t);
    let mut ms = 0;
    let mut feel = |live: &mut PadLive, state: &GamepadState, for_ms: u64| {
        let until = ms + for_ms;
        while ms < until {
            ms += 10;
            live.feel(state, at(ms, t));
        }
        at(ms, t)
    };
    let now = feel(&mut live, &lying(), 4000);
    assert!(!live.moved);
    // Its own buzz shakes it.
    live.buzz(RumblePulse::MAX);
    assert!(live.take_buzz(now).is_some() && live.take_buzz(now).is_none());
    let shaking = GamepadState {
        gyro: [200.0, 0.0, 0.0],
        ..lying()
    };
    feel(&mut live, &shaking, 480);
    assert!(!live.moved);
    feel(&mut live, &lying(), 1000);
    // It falls on its side.
    let fallen = GamepadState {
        accel: [1.0, 0.0, 0.0],
        ..lying()
    };
    feel(&mut live, &fallen, 2000);
    assert!(live.moved);
    live.settle();
    feel(&mut live, &fallen, 4000);
    assert!(!live.moved, "located again, lying on its side");
    // Picked up and carried, for longer than a knock.
    let swung = GamepadState {
        gyro: [200.0, 0.0, 0.0],
        ..fallen
    };
    feel(&mut live, &swung, 100);
    feel(&mut live, &fallen, 1000);
    assert!(!live.moved, "a knock on the shelf");
    feel(&mut live, &swung, 1000);
    assert!(live.moved);
    // One with no motion sensors says nothing, and nor does nonsense.
    let mut plain = PadLive::new(&GamepadState::default(), t);
    plain.feel(&GamepadState::default(), t);
    let broken = GamepadState {
        accel: [f32::NAN; 3],
        gyro: [f32::NAN; 3],
        ..lying()
    };
    plain.feel(&broken, t);
    assert!(!plain.moved);
}

#[test]
fn a_light_bar_is_told_when_it_changes_and_again_when_it_comes_back() {
    let t = Instant::now();
    let mut live = PadLive::new(&lying(), t);
    let bar = &mut live.teller;
    let (red, dark) = (([255, 0, 0], 0, 0), ([0, 0, 0], 0, 0));
    assert!(bar.tell(0, red, false, t));
    assert!(!bar.tell(0, red, true, at(10, t)), "it shows that already");
    assert!(!bar.tell(0, dark, false, at(20, t)), "too soon");
    assert!(bar.tell(0, dark, true, at(20, t)), "a scan cannot wait");
    assert!(bar.tell(0, red, false, at(90, t)));
    assert!(!bar.tell(0, red, false, at(6_000, t)));
    assert!(bar.tell(3, red, false, at(6_010, t)), "another link");
    assert_eq!(bar.told(), Some(red));
    // Switched off and on: its bar is whatever the controller chose.
    live.here = false;
    live.feel(&lying(), at(7_000, t));
    assert_eq!(live.teller.told(), None);
    assert!(live.teller.tell(3, red, false, at(7_001, t)));
}

#[test]
fn a_pad_the_show_has_a_part_for_is_remembered_while_it_is_away() {
    let t = Instant::now();
    let mut memory = PadMemory::default();
    let dying = GamepadState {
        battery: Some("Low"),
        ..lying()
    };
    let both = [pad("lamp", dying), pad("guest", lying())];
    let (came, went) = memory.follow(&both, |_| false, t);
    assert_eq!((came.len(), went.len()), (2, 0));
    memory.get_mut("lamp").unwrap().buzz(RumblePulse::TAP);
    let (came, went) = memory.follow(&[], |id| id == "lamp", at(1000, t));
    assert_eq!((came.len(), went.len()), (0, 2));
    assert!(memory.get("guest").is_none());
    let lamp = memory.get("lamp").unwrap();
    assert!(lamp.low && !lamp.here && lamp.rumble.is_none());
    assert_eq!(lamp.seen, t);
    assert_eq!(memory.here().count(), 0);
    let (came, _) = memory.follow(&both[..1], |_| true, at(2000, t));
    assert_eq!(came, ["lamp"]);
    memory.get_mut("lamp").unwrap().buzz(RumblePulse::TAP);
    memory.hush();
    assert!(memory.get("lamp").unwrap().rumble.is_none());
    let lamp = memory.get_mut("lamp").unwrap();
    assert!(lamp.teller.tell(0, ([1; 3], 0, 0), false, t));
    memory.forget_lights();
    assert_eq!(memory.get("lamp").unwrap().teller.told(), None);
}
