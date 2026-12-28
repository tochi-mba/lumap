#![allow(clippy::unwrap_used)]
use super::*;
use crate::state::player_seats::PhoneGamePacket;
use lumap_core::arcade::JoinHud;
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};

const SOUTH: u16 = GamepadButtons::SOUTH;
const EAST: u16 = GamepadButtons::EAST;

/// A room of friends in front of a wall that asks who plays, with a clock of its own.
struct Room {
    e: Editor,
    now: Instant,
}

fn id(n: u8) -> String {
    ControllerKey::Mac([n, 0, 0, 0, 0, 1]).id()
}

/// The controller number `n` with `buttons` down.
fn pad(n: u8, buttons: u16) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([n, 0, 0, 0, 0, 1]),
        slot: n,
        rumble_slot: Some(n),
        light: Some(n),
        state: GamepadState {
            connected: true,
            source: GamepadSource::SonyHid,
            buttons: GamepadButtons(buttons),
            ..GamepadState::default()
        },
    }
}

impl Room {
    fn new(kind: GameKind, here: &[ControllerDevice]) -> Self {
        let mut r = Self {
            e: Editor::new(demo_project(), None),
            now: Instant::now(),
        };
        r.frame(here);
        r.e.open_room_game(kind);
        r.frame(here);
        r
    }

    /// One frame as the app has it: the controllers, the keys, then the game's step.
    fn frame_with(&mut self, here: &[ControllerDevice], keys: ArcadeInput) {
        self.now += Duration::from_millis(16);
        let first = self.e.set_pads_at(here, self.now);
        let mut pad = ArcadeInput::default();
        self.e.apply_gamepad(first, &mut pad);
        let input = self.e.local_game_input(self.now, keys, pad);
        self.e.tick_builtin_game(self.now, input);
    }

    fn frame(&mut self, here: &[ControllerDevice]) {
        self.frame_with(here, ArcadeInput::default());
    }

    fn run(&mut self, here: &[ControllerDevice], ms: u64) {
        for _ in 0..ms.div_ceil(16) {
            self.frame(here);
        }
    }

    /// Everybody in `who` presses `button` once, the others in `here` stay as they are.
    fn press(&mut self, here: &[ControllerDevice], who: &[u8], button: u16) {
        let down: Vec<_> = here
            .iter()
            .map(|d| {
                if who.contains(&d.slot) {
                    pad(d.slot, button)
                } else {
                    *d
                }
            })
            .collect();
        self.run(&down, 64);
        self.run(here, 64);
    }

    fn joining(&self) -> Option<JoinHud> {
        self.e.builtin_game_hud().unwrap().joining
    }

    /// The seats of those who are in, with what they are called.
    fn seats(&self) -> Vec<(u8, String)> {
        let list = &self.e.game.players.asking.last;
        let each = list.players.iter();
        each.map(|j| (j.seat, j.name.clone())).collect()
    }

    fn phone(&mut self, name: &str, launch: bool) {
        let packet = PhoneGamePacket {
            launch,
            heartbeat: !launch,
            ..PhoneGamePacket::default()
        };
        let taken = self
            .e
            .apply_phone_seat_input(name, false, packet, self.now, 1.0);
        assert!(taken.is_ok());
    }
}

fn space() -> ArcadeInput {
    ArcadeInput {
        launch: true,
        ..ArcadeInput::default()
    }
}

#[test]
fn three_of_four_controllers_join_and_the_game_starts_with_three() {
    let four = [pad(1, 0), pad(2, 0), pad(3, 0), pad(4, 0)];
    let mut r = Room::new(GameKind::LightChase, &four);
    r.run(&four, 3000);
    let hud = r.joining().unwrap();
    assert_eq!((hud.players, hud.waiting), (0, 4));

    r.press(&four, &[1], SOUTH);
    r.press(&four, &[2], GamepadButtons::DPAD_UP);
    r.press(&four, &[4], SOUTH);
    r.run(&four, 3000);
    let hud = r.joining().unwrap();
    assert_eq!(
        (hud.players, hud.waiting),
        (3, 1),
        "the fourth is waited for"
    );
    let seats: Vec<u8> = r.seats().into_iter().map(|(seat, _)| seat).collect();
    assert_eq!(seats, [1, 2, 4]);

    let held = [pad(1, SOUTH), pad(2, SOUTH), pad(3, 0), pad(4, SOUTH)];
    r.run(&held, 1200);
    let hud = r.e.builtin_game_hud().unwrap();
    assert!(hud.joining.is_none() && !hud.waiting_launch);
    assert_eq!(hud.scores.iter().flatten().count(), 3, "{:?}", hud.scores);
    assert!(hud.scores[2].is_none(), "nobody is Player 3");
    assert!(r.e.status.contains("with 3 players"), "{}", r.e.status);

    // The fourth comes in the middle of the round.
    r.press(&four, &[3], SOUTH);
    assert!(r.e.builtin_game_hud().unwrap().scores[2].is_some());
}

#[test]
fn one_controller_alone_starts_by_itself_two_seconds_after_its_press() {
    let one = [pad(1, 0)];
    for kind in [GameKind::RoomBreaker, GameKind::LightChase] {
        let mut r = Room::new(kind, &one);
        r.run(&one, 4000);
        assert!(r.joining().is_some(), "one that lies there starts nothing");
        r.press(&one, &[1], SOUTH);
        r.run(&one, 1500);
        assert_eq!(r.joining().unwrap().starts_in, Some(1));
        r.run(&one, 800);
        let hud = r.e.builtin_game_hud().unwrap();
        assert!(hud.joining.is_none() && !hud.waiting_launch, "{kind:?}");
    }
}

#[test]
fn the_first_one_in_is_player_one_and_circle_leaves_again() {
    let two = [pad(1, 0), pad(2, 0)];
    let mut r = Room::new(GameKind::CoolWall, &two);
    r.press(&two, &[2], SOUTH);
    assert_eq!(r.e.place_in_game(&id(2)), Some(1));
    assert_eq!(r.joining().unwrap().players, 1);
    r.press(&two, &[1], SOUTH);
    assert_eq!(r.e.place_in_game(&id(1)), Some(2));
    assert_eq!(r.joining().unwrap().players, 2);

    // Player 1 goes home: the other one is Player 1 now, alone, and starts by itself.
    r.press(&two, &[2], EAST);
    assert_eq!(r.joining().unwrap().players, 1);
    assert_eq!(r.e.place_in_game(&id(1)), Some(1));
    r.run(&two, 2200);
    assert!(r.joining().is_none());
    assert_eq!(r.e.builtin_game_hud().unwrap().rival_score, None);
}

#[test]
fn a_controller_out_of_reach_is_hollow_then_gone_and_the_game_does_not_wait() {
    let two = [pad(1, 0), pad(2, 0)];
    let mut r = Room::new(GameKind::LightChase, &two);
    r.press(&two, &[1, 2], SOUTH);
    r.run(&two[..1], 1000);
    let there = |r: &Room| -> Vec<bool> {
        let list = &r.e.game.players.asking.last;
        list.players.iter().map(|j| j.here).collect()
    };
    assert_eq!(there(&r), [true, false]);
    assert!(!r.e.builtin_game_paused());
    // Back in time, it has its place again.
    r.run(&two, 200);
    assert_eq!(there(&r), [true, true]);
    r.run(&two[..1], 2000);
    r.run(&[pad(1, SOUTH)], 1200);
    assert!(r.joining().is_none(), "the one who is here has said go");
    r.run(&two[..1], 1500);
    assert!(!r.e.builtin_game_paused(), "{}", r.e.status);

    let mut r = Room::new(GameKind::LightChase, &two);
    r.press(&two, &[1, 2], SOUTH);
    r.run(&two[..1], 5600);
    assert_eq!(r.seats().len(), 1);
}

#[test]
fn a_lamp_says_why_it_does_not_join() {
    let two = [pad(1, 0), pad(2, 0)];
    let mut r = Room::new(GameKind::LightChase, &two);
    assert!(r.e.bind_pad_role(&id(2), ControllerRole::RoomLamp));
    r.run(&two, 100);
    assert_eq!(r.joining().unwrap().waiting, 1, "a lamp is not waited for");
    r.press(&two, &[2], SOUTH);
    assert_eq!(r.joining().unwrap().players, 0);
    let note = r.e.game.players.asking.last.note.clone().unwrap();
    assert!(note.contains("is a lamp here"), "{note}");
    r.run(&two, 3200);
    assert_eq!(r.e.game.players.asking.last.note, None);
}

#[test]
fn a_phone_and_a_controller_never_have_one_colour() {
    let one = [pad(1, 0)];
    let mut r = Room::new(GameKind::LightChase, &one);
    r.phone("ana", false);
    r.run(&one, 50);
    assert_eq!(r.seats(), [(1, "Phone 1".to_string())]);
    // The controller's light has the first colour: the phone makes room for it.
    r.press(&one, &[1], SOUTH);
    let seats: Vec<u8> = r.seats().into_iter().map(|(seat, _)| seat).collect();
    assert_eq!(seats, [1, 2]);
    assert_eq!(r.e.phone_seat_map().get("ana"), Some(&2));
    r.phone("ben", false);
    assert_eq!(r.e.phone_seat_map().get("ben"), Some(&3));
    r.run(&one, 50);

    // Each says go in their own way; the phones are in the game while they do nothing.
    r.phone("ana", true);
    r.phone("ben", true);
    r.run(&[pad(1, SOUTH)], 1200);
    let hud = r.e.builtin_game_hud().unwrap();
    assert!(hud.joining.is_none());
    r.run(&one, 500);
    let hud = r.e.builtin_game_hud().unwrap();
    assert_eq!(hud.scores.iter().flatten().count(), 3, "{:?}", hud.scores);
}

#[test]
fn a_quiet_phone_holds_nobody_up_while_the_wall_asks() {
    let one = [pad(1, 0)];
    let mut r = Room::new(GameKind::LightChase, &one);
    r.press(&one, &[1], SOUTH);
    r.phone("ana", false);
    r.run(&one, 4000);
    assert!(!r.e.builtin_game_paused());
    assert!(!r.e.game.players.asking.last.players[1].here);
    r.run(&[pad(1, SOUTH)], 1200);
    assert!(r.joining().is_none());
    assert!(r.e.phone_seat_map().is_empty(), "and none is waited for");
    r.run(&one, 500);
    assert!(!r.e.builtin_game_paused());
}

#[test]
fn the_keyboard_joins_too_beside_a_controller_or_alone() {
    let mut r = Room::new(GameKind::LightChase, &[]);
    r.frame_with(&[], space());
    r.run(&[], 100);
    assert_eq!(r.seats(), [(1, "Keys".to_string())]);
    r.run(&[], 2200);
    assert!(r.joining().is_none());

    let one = [pad(1, 0)];
    let mut r = Room::new(GameKind::LightChase, &one);
    r.frame_with(&one, space());
    r.press(&one, &[1], SOUTH);
    let seats: Vec<u8> = r.seats().into_iter().map(|(seat, _)| seat).collect();
    assert_eq!(seats, [1, 2], "the controller has the colour its light has");
    r.frame_with(&one, space());
    r.run(&[pad(1, SOUTH)], 1200);
    assert!(r.joining().is_none());
    // The keys steer Player 2 from the first moment, and still after a restart.
    let right = ArcadeInput {
        right: true,
        ..ArcadeInput::default()
    };
    for _ in 0..2 {
        let now = r.now;
        let input = r.e.local_game_input(now, right, ArcadeInput::default());
        let input = r.e.play_input(now, input);
        assert!(!input.right);
        assert!(input.player2.is_some_and(|aim| aim.axis_x > 0.9));
        r.e.restart_builtin_game();
    }
}

#[test]
fn start_now_and_a_click_on_the_canvas_start_it_without_a_controller() {
    let two = [pad(1, 0), pad(2, 0)];
    let mut r = Room::new(GameKind::PaintTheRoom, &two);
    assert!(r.e.room_game_asks());
    r.e.launch_builtin_game();
    r.frame(&two);
    assert!(!r.e.room_game_asks());
    assert!(!r.e.builtin_game_hud().unwrap().waiting_launch);
    assert!(!r.e.start_game_now(), "it has started");
}

#[test]
fn whichever_controller_presses_first_plays_a_game_for_one() {
    let two = [pad(1, 0), pad(2, 0)];
    let mut r = Room::new(GameKind::RoomBreaker, &two);
    r.press(&two, &[2], SOUTH);
    assert_eq!(r.e.place_in_game(&id(2)), Some(1));
    r.run(&two, 2300);
    assert!(r.joining().is_none());
}

#[test]
fn games_are_opened_by_name_with_the_question_and_own_games_too() {
    let mut e = Editor::new(demo_project(), None);
    assert!(!e.open_room_game_named("pong"));
    assert!(e.open_room_game_named("cool wall"));
    assert!(e.room_game_asks() && e.builtin_game_kind() == Some(GameKind::CoolWall));
    let [whack, ..] = lumap_core::arcade::OwnGame::starting_points();
    let name = whack.name.clone();
    e.add_own_game(whack);
    assert!(e.open_room_game_named(&name));
    assert!(
        e.room_game_asks() && e.status.starts_with(&name),
        "{}",
        e.status
    );
    assert!(e
        .build_remote_game_state()
        .unwrap()
        .line
        .contains("Nobody is in"));
}

#[test]
fn a_running_show_has_its_wall_back_when_nobody_comes() {
    let one = [pad(1, 0)];
    let mut r = Room::new(GameKind::LightChase, &one);
    r.run(&one, 100);
    r.now += Duration::from_mins(3);
    r.run(&one, 100);
    assert!(r.e.builtin_game_active(), "at home the wall goes on asking");
    r.e.show_mode = true;
    r.run(&one, 100);
    r.now += Duration::from_secs(60);
    r.press(&one, &[1], EAST);
    r.press(&one, &[1], EAST);
    r.now += Duration::from_secs(100);
    r.run(&one, 100);
    assert!(r.e.builtin_game_active(), "somebody was here a moment ago");
    r.now += Duration::from_secs(30);
    r.run(&one, 100);
    assert!(!r.e.builtin_game_active(), "{}", r.e.status);
}
