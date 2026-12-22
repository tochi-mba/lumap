#![allow(clippy::unwrap_used)]
use super::*;
use crate::state::player_seats::PhoneGamePacket;
use lumap_core::arcade::{ArcadeInput, GameKind};
use lumap_core::game::GAME_SOURCE_ID;
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};

const OPTIONS: u16 = GamepadButtons::OPTIONS;
const SOUTH: u16 = GamepadButtons::SOUTH;

fn xbox(n: u8, buttons: u16) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Slot(n),
        slot: n,
        rumble_slot: Some(n),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            buttons: GamepadButtons(buttons),
            ..GamepadState::default()
        },
    }
}

/// A round of Light Chase that has begun, with the frame's own path from the controllers to
/// the game and a clock of its own.
struct Round {
    e: Editor,
    now: Instant,
}

impl Round {
    fn begun(pads: &[ControllerDevice]) -> Self {
        let mut r = Self {
            e: Editor::new(demo_project(), None),
            now: Instant::now(),
        };
        r.e.set_pads_at(pads, r.now);
        r.e.start_room_game(GameKind::LightChase);
        // Nobody looks at the picture, and drawing it is nearly all the time a test takes.
        r.e.sources.remove(GAME_SOURCE_ID);
        r.frame(pads);
        r.keys(
            pads,
            ArcadeInput {
                launch: true,
                ..ArcadeInput::default()
            },
        );
        r.run(pads, 2000);
        assert!(!r.e.builtin_game_hud().unwrap().waiting_launch);
        r
    }

    fn frame(&mut self, pads: &[ControllerDevice]) {
        self.keys(pads, ArcadeInput::default());
    }

    /// One frame, as `LumapApp` runs it, with `keys` pressed.
    fn keys(&mut self, pads: &[ControllerDevice], keys: ArcadeInput) {
        self.now += Duration::from_millis(20);
        let first = self.e.set_pads_at(pads, self.now);
        let mut controller = ArcadeInput::default();
        self.e.apply_gamepad(first, &mut controller);
        let input = self.e.local_game_input(self.now, keys, controller);
        self.e.tick_builtin_game(self.now, input);
    }

    fn run(&mut self, pads: &[ControllerDevice], ms: u64) {
        for _ in 0..ms.div_ceil(20) {
            self.frame(pads);
        }
    }

    fn ticks(&self) -> u64 {
        self.e.game.ticks
    }

    fn seconds_left(&self) -> u32 {
        self.e.builtin_game_hud().unwrap().seconds_left.unwrap()
    }

    fn wall(&self) -> Option<String> {
        let toast = self.e.active_wall_toast(self.now);
        toast.map(|(words, ..)| words.to_string())
    }

    fn blackout(&mut self, on: bool) {
        assert_ne!(self.e.project.blackout, on);
        assert!(self.e.toggle_blackout(0.0));
    }
}

#[test]
fn the_game_stands_still_in_a_blackout_and_goes_on_a_moment_after_the_light() {
    for live in [false, true] {
        let mut r = Round::begun(&[]);
        r.e.show_mode = live;
        r.blackout(true);
        let (ticks, clock) = (r.ticks(), r.seconds_left());
        r.run(&[], 10_000);
        assert_eq!((r.ticks(), r.seconds_left()), (ticks, clock), "in the dark");
        assert_eq!(r.wall(), None, "and nothing lights the wall");
        assert!(!r.e.builtin_game_paused(), "nobody has to end it");

        r.blackout(false);
        r.run(&[], 2500);
        assert_eq!(r.ticks(), ticks, "time to look");
        assert!(r.wall().unwrap().starts_with("The light is back."));
        r.run(&[], 1000);
        assert!(r.ticks() > ticks);
        assert_eq!(r.wall(), None);
    }
}

#[test]
fn nothing_ends_the_wait_while_it_is_dark() {
    let pads = [xbox(0, 0)];
    let mut r = Round::begun(&pads);
    // Paused by somebody first: the light coming back does not end their pause.
    r.e.pause_builtin_game(true);
    r.blackout(true);
    let ticks = r.ticks();
    r.run(&pads, 100);
    r.e.pause_builtin_game(false);
    r.run(&pads, 100);
    assert_eq!(r.ticks(), ticks, "Resume in the dark plays nothing");
    r.e.restart_builtin_game();
    r.e.launch_builtin_game();
    r.run(&pads, 100);
    assert_eq!(r.ticks(), ticks);
    assert!(
        r.e.builtin_game_hud().unwrap().waiting_launch,
        "and a Launch pressed in the dark is not kept for later"
    );
    r.e.pause_builtin_game(true);
    r.blackout(false);
    r.run(&pads, 6000);
    assert_eq!(r.ticks(), ticks, "their pause is theirs to end");
}

#[test]
fn options_on_any_players_controller_pauses_and_goes_on_and_the_wall_says_who() {
    let none = [xbox(0, 0), xbox(1, 0)];
    for n in 0..2u8 {
        let mut r = Round::begun(&none);
        let mut pressed = none;
        pressed[usize::from(n)] = xbox(n, OPTIONS);
        r.run(&pressed, 100);
        assert!(r.e.builtin_game_paused(), "at the press");
        r.run(&none, 300);
        assert!(r.e.builtin_game_paused(), "letting go changes nothing");
        assert_eq!(
            r.wall().unwrap(),
            format!(
                "Pad {} paused the game. Press Options (Start) to go on, or hold it to start again.",
                n + 1
            )
        );
        let ticks = r.ticks();
        r.run(&pressed, 100);
        r.run(&none, 100);
        assert!(!r.e.builtin_game_paused(), "pressed again");
        assert!(r.ticks() > ticks);
        assert_eq!(r.wall(), None);
    }
}

#[test]
fn starting_again_takes_a_hold_and_no_key_does_it() {
    let none = [xbox(0, 0)];
    let held = [xbox(0, OPTIONS)];
    let begun = |r: &Round| !r.e.builtin_game_hud().unwrap().waiting_launch;
    let mut r = Round::begun(&none);
    r.keys(
        &none,
        ArcadeInput {
            restart: true,
            ..ArcadeInput::default()
        },
    );
    r.e.queue_game_input(ArcadeInput {
        restart: true,
        ..ArcadeInput::default()
    });
    r.run(&none, 100);
    assert!(
        begun(&r),
        "R clears no round, here or on a projector window"
    );
    r.run(&held, 1200);
    assert!(begun(&r) && r.e.builtin_game_paused(), "not held long yet");
    r.run(&held, 600);
    assert!(!begun(&r) && !r.e.builtin_game_paused(), "started again");
    // The same hold does nothing more, nor does its end.
    r.keys(
        &held,
        ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        },
    );
    r.run(&held, 4000);
    r.run(&none, 100);
    assert!(begun(&r) && !r.e.builtin_game_paused());
}

#[test]
fn a_press_that_started_the_game_does_not_pause_it() {
    let held = [xbox(0, OPTIONS)];
    let mut r = Round {
        e: Editor::new(demo_project(), None),
        now: Instant::now(),
    };
    r.frame(&held);
    r.e.start_room_game(GameKind::LightChase);
    r.run(&held, 3000);
    r.run(&[xbox(0, 0)], 100);
    assert!(!r.e.builtin_game_paused());
}

fn phone(r: &mut Round, pkt: PhoneGamePacket) {
    let now = r.now;
    r.e.apply_phone_seat_input("sam", false, pkt, now, 1.0)
        .unwrap();
}

#[test]
fn a_quiet_phone_is_counted_down_on_the_wall_and_resume_plays_on_without_it() {
    let mut r = Round::begun(&[]);
    phone(&mut r, PhoneGamePacket::default());
    r.run(&[], 5000);
    assert!(r.e.builtin_game_paused());
    let away = r.e.waiting_for_phones().unwrap().clone();
    assert_eq!((away.name().as_str(), away.seconds), ("Phone 1", 15));
    assert_eq!(
        r.wall().unwrap(),
        "Phone 1 went away. The game goes on without it in 15 seconds."
    );
    r.e.pause_builtin_game(false);
    let ticks = r.ticks();
    r.run(&[], 1000);
    assert!(!r.e.builtin_game_paused(), "not paused again for it");
    assert!(r.ticks() > ticks);
    assert!(r.e.phone_seat_map().is_empty());
    assert_eq!(r.wall(), None);
}

#[test]
fn cross_held_plays_on_without_a_quiet_phone_and_options_sends_nobody_away() {
    let none = [xbox(0, 0)];
    let mut r = Round::begun(&none);
    phone(&mut r, PhoneGamePacket::default());
    r.run(&none, 4000);
    assert!(r
        .wall()
        .unwrap()
        .ends_with("Hold Cross (A) to play on now."));
    r.run(&[xbox(0, OPTIONS)], 100);
    r.run(&none, 100);
    assert!(r.e.waiting_for_phones().is_some());
    r.run(&[xbox(0, SOUTH)], 500);
    r.run(&none, 100);
    assert!(r.e.waiting_for_phones().is_some(), "a tap is not enough");
    r.run(&[xbox(0, SOUTH)], 1200);
    assert!(!r.e.builtin_game_paused());
    assert!(r.e.phone_seat_map().is_empty());
}

#[test]
fn a_phone_put_down_in_a_blackout_keeps_its_seat_and_its_launch_is_not_kept() {
    let mut r = Round::begun(&[]);
    phone(&mut r, PhoneGamePacket::default());
    r.run(&[], 100);
    r.blackout(true);
    r.run(&[], 30_000);
    assert_eq!(r.e.phone_seat_map().get("sam"), Some(&1));
    r.e.restart_builtin_game();
    phone(
        &mut r,
        PhoneGamePacket {
            launch: true,
            seq: Some(9),
            ..PhoneGamePacket::default()
        },
    );
    r.run(&[], 100);
    r.blackout(false);
    r.run(&[], 1000);
    assert!(!r.e.builtin_game_paused());
    assert!(r.e.builtin_game_hud().unwrap().waiting_launch);
}

#[test]
fn a_notice_on_the_wall_is_not_wiped_by_a_pause() {
    let mut r = Round::begun(&[]);
    let until = r.now + Duration::from_secs(2);
    r.e.rules.wall_toast = Some(("Dinner".into(), [9, 9, 9], r.now, until));
    r.e.pause_builtin_game(true);
    r.run(&[], 1000);
    assert_eq!(r.wall().unwrap(), "Dinner");
    r.run(&[], 1500);
    assert_eq!(r.wall().unwrap(), "The game is paused.");
    r.e.stop_builtin_game();
    assert_eq!(r.wall(), None, "gone with the game");
}

#[test]
fn osc_pauses_the_game_and_says_why_it_cannot() {
    let say = |e: &mut Editor, value: ParamValue| {
        let address = ParamAddress::parse(PAUSE).unwrap();
        e.handle_control(&ParamPatch { address, value }, 0.0)
    };
    let mut e = Editor::new(demo_project(), None);
    assert!(!say(&mut e, ParamValue::Number(1.0)));
    assert!(e.status.contains("No built-in game"), "{}", e.status);
    e.start_builtin_game();
    assert!(say(&mut e, ParamValue::Number(1.0)));
    assert!(e.builtin_game_paused());
    assert!(!say(&mut e, ParamValue::Text("maybe".into())));
    assert!(e.builtin_game_paused());
    assert!(say(&mut e, ParamValue::Number(0.0)));
    assert!(!e.builtin_game_paused());
    assert!(!e.dirty, "nothing of the show changed");
}

#[test]
fn a_blackout_puts_a_running_game_out_on_every_projector() {
    let mut e = Editor::new(demo_project(), None);
    e.start_builtin_game();
    let ids: Vec<String> = e.project.outputs.iter().map(|o| o.id.clone()).collect();
    assert!(!ids.is_empty());
    for held in [false, true] {
        e.set_wall_held(held);
        for id in &ids {
            assert!(!e.output_scene(id).unwrap().draws.is_empty(), "{id}: lit");
        }
        assert!(e.toggle_blackout(0.0));
        for id in &ids {
            let scene = e.output_scene(id).unwrap();
            assert!(scene.draws.is_empty() && scene.post.blackout, "{id}: dark");
        }
        assert!(e.toggle_blackout(0.0));
    }
}
