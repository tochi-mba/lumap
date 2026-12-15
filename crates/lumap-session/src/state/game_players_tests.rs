#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::super::lamps::{self, Lighting};
use super::*;
use lumap_core::arcade::{ArcadeInput, GameKind, PLAYER_COLOURS};
use lumap_core::game::GAME_SOURCE_ID;
use lumap_core::haptics::ControllerRole;
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};

const SOUTH: u16 = GamepadButtons::SOUTH;

fn pad(key: ControllerKey, n: u8, buttons: u16) -> ControllerDevice {
    ControllerDevice {
        key,
        slot: n,
        rumble_slot: Some(n),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            buttons: GamepadButtons(buttons),
            battery: Some("High"),
            ..GamepadState::default()
        },
    }
}

/// The Xbox pad in Windows' place `n`.
fn xbox(n: u8, buttons: u16) -> ControllerDevice {
    pad(ControllerKey::Slot(n), n, buttons)
}

/// A game being played, with a clock of its own.
struct Table {
    e: Editor,
    now: Instant,
}

impl Table {
    /// `kind` in the middle of a round, played by the pads `here`: each has pressed something.
    fn playing(kind: GameKind, here: &[ControllerDevice]) -> Self {
        let mut t = Self {
            e: Editor::new(demo_project(), None),
            now: Instant::now(),
        };
        t.frame(here, false);
        t.e.start_room_game(kind);
        // Nobody looks at the picture, and drawing it is nearly all the time a test takes.
        t.e.sources.remove(GAME_SOURCE_ID);
        t.frame(here, false);
        let pressed: Vec<_> = here
            .iter()
            .map(|d| {
                let mut d = *d;
                d.state.buttons = GamepadButtons(SOUTH);
                d
            })
            .collect();
        t.frame(&pressed, false);
        t.frame(here, true);
        t.frame(here, false);
        assert!(!t.e.builtin_game_hud().unwrap().waiting_launch);
        t
    }

    fn frame(&mut self, here: &[ControllerDevice], launch: bool) {
        self.now += Duration::from_millis(16);
        self.e.set_pads_at(here, self.now);
        let input = ArcadeInput {
            launch,
            ..ArcadeInput::default()
        };
        self.e.tick_builtin_game(self.now, input);
    }

    /// `ms` of frames with the pads `here`.
    fn run(&mut self, here: &[ControllerDevice], ms: u64) {
        for _ in 0..ms.div_ceil(16) {
            self.frame(here, false);
        }
    }

    fn waits(&self) -> bool {
        assert_eq!(
            self.e.waiting_for_players().is_some(),
            self.e.builtin_game_paused()
        );
        self.e.builtin_game_paused()
    }
}

#[test]
fn a_lost_controller_holds_the_game_and_it_goes_on_when_it_is_back() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two[..1], 200);
    assert!(!t.waits(), "a hiccup of the radio is not an absence");
    t.run(&two, 100);
    t.run(&two[..1], 600);
    assert!(t.waits());
    let away = t.e.waiting_for_players().unwrap().clone();
    assert_eq!((away.name.as_str(), away.place), ("Pad 2", 2));
    // The wall says so, in that player's colour, for as long as it lasts.
    t.run(&two[..1], 4000);
    let (words, rgb, strength) = t.e.active_wall_toast(t.now).unwrap();
    assert_eq!(
        words,
        "Pad 2 went away. The game waits: hold Cross (A) to play on without it."
    );
    assert_eq!(rgb, PLAYER_COLOURS[1]);
    assert!(strength > 0.9);
    let clock = t.e.builtin_game_hud().unwrap().seconds_left;

    t.run(&two, 1000);
    assert!(t.waits(), "time to take it in both hands");
    assert!(t.e.waiting_for_players().unwrap().is_back());
    t.run(&two, 2200);
    assert!(!t.waits());
    assert!(t.e.status.contains("Pad 2 is back"), "{}", t.e.status);
    assert!(t.e.active_wall_toast(t.now).is_none());
    let left = t.e.builtin_game_hud().unwrap().seconds_left;
    assert!(
        clock.unwrap() - left.unwrap() <= 1,
        "no time was lost: {clock:?} {left:?}"
    );
    let seats = &t.e.game.pads;
    assert_eq!(seats.pads[1].role, ControllerRole::Player2);
}

#[test]
fn a_player_who_goes_and_comes_back_is_told_of_once_and_by_the_game() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two, 100);
    t.e.status.clear();
    t.run(&two[..1], 200);
    t.run(&two, 200);
    assert_eq!(t.e.status, "", "a hiccup of the radio is no news");
    t.run(&two[..1], 600);
    assert_eq!(t.e.status, "Pad 2 went away. The game waits.");
    t.run(&two, 200);
    assert_eq!(
        t.e.status,
        t.e.waiting_for_players().unwrap().words(),
        "not a second notice that says the same"
    );

    // Held still by hand, the game says nothing, so the pads do.
    t.run(&two, 4000);
    t.e.pause_builtin_game(true);
    t.run(&two[..1], 600);
    assert!(t.e.status.contains("Switch it on"), "{}", t.e.status);
}

#[test]
fn a_flat_battery_is_named_as_the_reason() {
    let mut two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    two[1].state.battery = Some("Dying");
    t.run(&two, 50);
    t.run(&two[..1], 600);
    let words = t.e.waiting_for_players().unwrap().words();
    assert_eq!(words, "The battery of Pad 2 ran out. The game waits.");
}

#[test]
fn an_xbox_player_who_drops_out_is_still_player_one_minutes_later() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two[1..], 40_000);
    assert!(t.waits());
    let left = &t.e.game.pads.pads[0];
    assert_eq!(left.role, ControllerRole::Player2, "nobody moved up");
    assert_eq!(
        t.e.pads_away(),
        [(two[0].id(), ControllerRole::Player1)],
        "and its card says it is waited for"
    );
    t.run(&two, 3300);
    assert!(!t.waits());
    assert_eq!(t.e.game.pads.pads[0].role, ControllerRole::Player1);
}

#[test]
fn cross_held_by_the_other_player_plays_on_without_the_one_who_left() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    // Pressing away as the game stops does not count as a decision.
    let holding = [xbox(0, SOUTH)];
    t.run(&holding, 2500);
    assert!(t.waits());
    t.run(&two[..1], 100);
    t.run(&holding, 600);
    assert!(t.waits(), "a tap is not enough");
    t.run(&holding, 600);
    assert!(!t.waits());
    assert!(t.e.status.contains("without Pad 2"), "{}", t.e.status);
    t.run(&two[..1], 2000);
    assert!(!t.waits(), "and it is not waited for again");
    assert!(t.e.pads_away().is_empty());
}

#[test]
fn playing_on_without_player_one_moves_the_other_up_and_says_so() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two[1..], 600);
    assert!(t.waits());
    t.e.play_on_without();
    assert!(!t.waits());
    t.run(&two[1..], 50);
    assert_eq!(t.e.game.pads.pads[0].role, ControllerRole::Player1);
    assert!(
        t.e.status.contains("Pad 2 is Player 1 now"),
        "{}",
        t.e.status
    );
}

#[test]
fn a_lone_player_takes_the_keyboard_when_the_battery_dies() {
    let one = [xbox(0, 0)];
    let mut t = Table::playing(GameKind::LightChase, &one);
    t.run(&[], 600);
    assert!(t.waits());
    let (words, ..) = t.e.active_wall_toast(t.now).unwrap();
    assert_eq!(
        words, "Pad 1 went away. The game waits.",
        "nobody else is here"
    );
    t.frame(&[], true);
    assert!(!t.waits());
    t.run(&[], 2000);
    assert!(!t.waits());
}

#[test]
fn resume_game_means_without_them_and_a_show_waits_only_so_long() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two[..1], 600);
    t.e.pause_builtin_game(false);
    t.run(&two[..1], 1000);
    assert!(!t.waits());

    let mut t = Table::playing(GameKind::LightChase, &two);
    t.e.show_mode = true;
    t.run(&two[..1], 3000);
    assert!(t.waits());
    t.run(&two[..1], 3000);
    assert!(!t.waits());
}

#[test]
fn a_game_paused_by_hand_while_it_waits_stays_paused() {
    // Somebody opens the map tools meanwhile.
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two[..1], 600);
    t.e.pause_builtin_game(true);
    assert!(t.e.waiting_for_players().is_none());
    assert!(t.e.active_wall_toast(t.now).is_none());
    t.run(&two, 5000);
    assert!(t.e.builtin_game_paused(), "it does not go on by itself");
    // Resumed while somebody is away, it waits for them again.
    t.run(&two[..1], 100);
    t.e.pause_builtin_game(false);
    t.run(&two[..1], 600);
    assert!(t.waits());
}

#[test]
fn both_players_lost_at_once_are_both_waited_for() {
    // DS4Windows was closed and opened again.
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&[], 5000);
    assert!(t.waits());
    let words = |t: &Table| t.e.waiting_for_players().unwrap().words();
    assert_eq!(words(&t), "Pad 1 and Pad 2 went away. The game waits.");
    let back = [xbox(1, 0)];
    t.run(&back, 5000);
    assert!(t.waits(), "one of them is still missing");
    assert_eq!(words(&t), "Pad 1 went away. The game waits.");
    t.run(&two, 1000);
    assert_eq!(words(&t), "Pad 1 is back. The game goes on in a moment.");
    t.run(&two, 2500);
    assert!(!t.waits(), "both were waited for in one go");
    let seats: Vec<_> = t.e.game.pads.pads.iter().map(|p| p.role).collect();
    assert_eq!(seats, [ControllerRole::Player1, ControllerRole::Player2]);
}

#[test]
fn player_one_plays_by_steering_alone() {
    // Started with the mouse, steered with the stick: no button was ever pressed.
    let at_rest = [xbox(0, 0)];
    let mut t = Table::playing(GameKind::LightChase, &[]);
    t.run(&at_rest, 200);
    let mut steering = at_rest;
    steering[0].state.left_x = -0.9;
    t.run(&steering, 100);
    t.run(&at_rest, 100);
    t.run(&[], 600);
    assert!(t.waits());
}

#[test]
fn nobody_is_waited_for_who_did_not_play() {
    // A pad on the shelf, switched on and never touched, goes flat.
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two[..1]);
    t.run(&two, 500);
    t.run(&two[..1], 1500);
    assert!(!t.waits());
    // Room Breaker is for one: the second pad was never in it.
    let mut t = Table::playing(GameKind::RoomBreaker, &two);
    t.run(&two[..1], 1500);
    assert!(!t.waits());
    // One that was made a lamp in the middle left by choice.
    let mut t = Table::playing(GameKind::LightChase, &two);
    assert!(t.e.bind_pad_role(&two[1].id(), ControllerRole::RoomLamp));
    t.run(&two, 100);
    t.run(&two[..1], 1500);
    assert!(!t.waits());
}

#[test]
fn a_controller_with_a_bad_link_does_not_stop_the_game_for_ever() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    for _ in 0..2 {
        t.run(&two[..1], 500);
        assert!(t.waits());
        t.run(&two, 3100);
        assert!(!t.waits());
    }
    t.run(&two[..1], 1000);
    assert!(!t.waits(), "the third time within a minute");
    let (words, ..) = t.e.active_wall_toast(t.now).unwrap();
    assert_eq!(
        words,
        "Pad 2 keeps losing its link. The game goes on without it."
    );
    assert!(t.e.pads_away().is_empty());
}

#[test]
fn a_spare_controller_takes_the_place_of_the_one_that_left() {
    let three = [xbox(0, 0), xbox(1, 0), xbox(2, 0)];
    let mut t = Table::playing(GameKind::LightChase, &three);
    t.run(&[three[0], three[2]], 600);
    assert!(t.waits(), "Pad 2 played");
    let taking = [three[0], xbox(2, SOUTH)];
    t.run(&taking, 1200);
    assert!(!t.waits());
    assert!(t.e.game.players.plays(&three[2].id()));
    assert!(!t.e.game.players.plays(&three[1].id()));
    let players = t.e.game.pads.players(2);
    let second = players.iter().find(|(place, _)| *place == 2).unwrap();
    assert_eq!(
        second.1.label, "Pad 3",
        "in a game for two it has the place"
    );
    assert_eq!(t.e.place_in_game(&three[0].id()), Some(1));
}

#[test]
fn a_crowd_keeps_its_places_whatever_becomes_of_one_of_them() {
    let five: Vec<_> = [0, 1, 2, 3]
        .map(|n| xbox(n, 0))
        .into_iter()
        .chain([pad(ControllerKey::Mac([5, 0, 0, 0, 0, 1]), 4, 0)])
        .collect();
    let mut e = Editor::new(demo_project(), None);
    let places = |e: &Editor, most: u8| -> Vec<(u8, String)> {
        let players = e.game.pads.players(most);
        players.iter().map(|(n, p)| (*n, p.label.clone())).collect()
    };
    let are = |want: &[(u8, &str)]| -> Vec<(u8, String)> {
        want.iter().map(|(n, p)| (*n, (*p).to_string())).collect()
    };
    e.set_pads(&five);
    let all = [1, 2, 3, 4, 5].map(|n| (n, format!("Pad {n}")));
    assert_eq!(places(&e, 8), all);
    assert_eq!(places(&e, 3), all[..3]);
    // Pad 2 goes away: nobody else is Player 2 for that, however few places there are.
    let without = [five[0], five[2], five[3], five[4]];
    e.set_pads(&without);
    let left = are(&[(1, "Pad 1"), (3, "Pad 3"), (4, "Pad 4"), (5, "Pad 5")]);
    assert_eq!(places(&e, 8), left);
    assert_eq!(places(&e, 3), left[..2]);
    // Once nobody waits for it, a place left over goes to the next one who has none.
    e.give_seat_away(&five[1].id());
    e.set_pads(&without);
    assert_eq!(places(&e, 8), left, "the others stay who they are");
    let three = are(&[(1, "Pad 1"), (2, "Pad 4"), (3, "Pad 3")]);
    assert_eq!(places(&e, 3), three);
}

#[test]
fn a_link_that_breaks_again_and_again_while_it_is_waited_for_is_given_up() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two[..1], 600);
    for _ in 0..2 {
        assert!(t.waits());
        t.run(&two, 500);
        t.run(&two[..1], 500);
    }
    assert!(!t.waits(), "lost three times within a minute");
    let (words, ..) = t.e.active_wall_toast(t.now).unwrap();
    assert!(words.starts_with("Pad 2 keeps losing its link"), "{words}");
}

#[test]
fn a_game_that_ends_takes_its_words_off_the_wall() {
    let two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::LightChase, &two);
    t.run(&two[..1], 600);
    assert!(t.e.active_wall_toast(t.now).is_some());
    t.e.stop_builtin_game();
    assert!(t.e.waiting_for_players().is_none());
    assert!(t.e.active_wall_toast(t.now).is_none());
}

#[test]
fn a_game_for_two_takes_the_first_two_whatever_their_seats() {
    let three = [xbox(0, 0), xbox(1, 0), xbox(2, 0)];
    let mut e = Editor::new(demo_project(), None);
    assert!(e.bind_pad_role(&three[1].id(), ControllerRole::Player(5)));
    e.set_pads(&three);
    let names = |e: &Editor, most: u8| -> Vec<String> {
        let players = e.game.pads.players(most);
        players.iter().map(|(_, p)| p.label.clone()).collect()
    };
    assert_eq!(names(&e, 2), ["Pad 1", "Pad 3"], "seats 1 and 2");
    assert_eq!(names(&e, 1), ["Pad 1"]);
    e.set_pads(&three[..2]);
    // Pad 3's seat is kept for a while; then the next one in line has the place.
    assert_eq!(names(&e, 2), ["Pad 1"]);
    e.set_pads_at(&three[..2], Instant::now() + Duration::from_mins(1));
    assert_eq!(names(&e, 2), ["Pad 1", "Pad 2"]);
}

#[test]
fn the_wall_and_the_controller_show_a_player_the_same_colour() {
    for seat in 1..=4u8 {
        let wall = player_rgb(seat);
        let bar = lamps::seat_rgb(seat);
        let hue = |[r, g, b]: [u8; 3]| {
            let most = f32::from(r.max(g).max(b));
            [r, g, b].map(|c| f32::from(c) / most)
        };
        for (a, b) in hue(wall).iter().zip(hue(bar)) {
            assert!((a - b).abs() < 0.03, "seat {seat}: {wall:?} {bar:?}");
        }
    }
}

#[test]
fn what_is_held_is_let_go_of_when_nobody_reads_the_controllers() {
    let mut e = Editor::new(demo_project(), None);
    let mut held = xbox(0, SOUTH);
    held.state.left_x = 1.0;
    held.state.rt = 255;
    let mut other = held;
    other.key = ControllerKey::Slot(1);
    e.set_pads(&[held, other]);
    e.let_go_of_pads();
    for state in [e.game.gamepad_state, e.game.pads.pads[1].state] {
        assert!(state.connected, "they are still here");
        assert_eq!((state.left_x, state.rt, state.buttons.0), (0.0, 0, 0));
    }
    assert_eq!(e.lamp_trigger("", Instant::now()), 0.0);
}

#[test]
fn each_player_reads_the_heat_on_their_own_controller() {
    let mut two = [xbox(0, 0), xbox(1, 0)];
    let mut t = Table::playing(GameKind::CoolWall, &two);
    t.e.project.game.lightbar.reactive = true;
    t.e.project.game.lightbar.brightness = 100;
    let hot = t.e.game.arcade.clone().unwrap();
    let mut told = Vec::new();
    for k in 0..1500 {
        // Player 2 stands still, then walks to and fro along the wall, over hot surfaces and
        // cool ones.
        two[1].state.left_x = [0.0, -1.0, 1.0, 1.0, -1.0][k / 100 % 5];
        t.frame(&two, false);
        let second = hot.lock().unwrap().light(1);
        let room = t.e.eval_lamp(0.0);
        t.e.pad_lights(&Lighting::Room(room), true, t.now);
        let shows = t.e.game.pads.live.get(&two[1].id()).unwrap().light;
        if let Some(rgb) = second {
            assert_eq!(shows, Some((rgb, 0, 0)));
            told.push(rgb);
        }
    }
    told.dedup();
    assert!(told.len() > 1, "it changes with the heat: {told:?}");
    t.e.stop_builtin_game();
    t.e.set_pads_at(&two, t.now);
    t.e.pad_lights(&Lighting::Room(([0; 3], 0, 0)), true, t.now);
    let shows = t.e.game.pads.live.get(&two[1].id()).unwrap().light;
    let seat = lamps::seat_rgb(2);
    assert_eq!(shows, Some((seat, 0, 0)), "its own colour again");
}
