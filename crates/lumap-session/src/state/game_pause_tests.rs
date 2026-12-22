#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::*;
use lumap_core::arcade::{GameKind, PLAYER_COLOURS};
use lumap_core::game::GAME_SOURCE_ID;
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};

const SOUTH: u16 = GamepadButtons::SOUTH;
const OPTIONS: u16 = GamepadButtons::OPTIONS;
const SHARE: u16 = GamepadButtons::SHARE;

/// The Xbox pad in Windows' place `n`.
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
            battery: Some("High"),
            ..GamepadState::default()
        },
    }
}

/// Two controllers with these buttons down.
fn two(first: u16, second: u16) -> [ControllerDevice; 2] {
    [xbox(0, first), xbox(1, second)]
}

/// A Light Chase for two in the middle of its round, with a clock of its own.
struct Table {
    e: Editor,
    now: Instant,
}

impl Table {
    fn new() -> Self {
        let mut t = Self {
            e: Editor::new(demo_project(), None),
            now: Instant::now(),
        };
        t.run(&two(0, 0), 16);
        t.e.start_room_game(GameKind::LightChase);
        // Nobody looks at the picture, and drawing it is nearly all the time a test takes.
        t.e.sources.remove(GAME_SOURCE_ID);
        t.run(&two(0, 0), 16);
        t
    }

    fn playing() -> Self {
        let mut t = Self::new();
        t.run(&two(SOUTH, SOUTH), 16);
        t.frame(&two(0, 0), launch());
        t.run(&two(0, 0), 16);
        assert!(!t.e.builtin_game_hud().unwrap().waiting_launch);
        assert!(!t.e.builtin_game_paused());
        t
    }

    fn frame(&mut self, pads: &[ControllerDevice], input: ArcadeInput) {
        self.now += Duration::from_millis(16);
        self.e.set_pads_at(pads, self.now);
        self.e.tick_builtin_game(self.now, input);
    }

    /// `ms` of frames with these controllers and no key.
    fn run(&mut self, pads: &[ControllerDevice], ms: u64) {
        for _ in 0..ms.div_ceil(16) {
            self.frame(pads, ArcadeInput::default());
        }
    }

    /// Player 2 presses `button` for a moment.
    fn tap(&mut self, button: u16) {
        self.run(&two(0, button), 100);
        self.run(&two(0, 0), 50);
    }

    fn paused(&self) -> bool {
        self.e.builtin_game_paused()
    }

    fn ticks(&self) -> u64 {
        self.e.game.ticks
    }

    fn wall(&self) -> Option<String> {
        let toast = self.e.active_wall_toast(self.now);
        toast.map(|(words, ..)| words.to_string())
    }

    fn send(&mut self, address: &str, value: f64) -> bool {
        let address = ParamAddress::parse(address).unwrap();
        let value = ParamValue::Number(value);
        self.e.handle_control(&ParamPatch { address, value }, 1.0)
    }

    /// Whether a projector shows nothing at all.
    fn is_dark(&mut self) -> bool {
        let output = self.e.project.outputs[0].id.clone();
        let scene = self.e.output_scene(&output).unwrap();
        self.e.project.blackout && scene.post.blackout && scene.draws.is_empty()
    }
}

fn launch() -> ArcadeInput {
    ArcadeInput {
        launch: true,
        ..ArcadeInput::default()
    }
}

fn restart() -> ArcadeInput {
    ArcadeInput {
        restart: true,
        ..ArcadeInput::default()
    }
}

#[test]
fn a_blackout_stops_the_round_and_nothing_in_the_game_goes_on_or_ends_it() {
    let mut t = Table::playing();
    t.run(&two(0, 0), 500);
    let clock = t.e.builtin_game_hud().unwrap().seconds_left;
    let ticks = t.ticks();
    assert!(t.send("/show/blackout", 1.0));
    assert!(t.is_dark());
    t.run(&two(0, 0), 5000);
    assert_eq!(t.ticks(), ticks, "not one step in the dark");
    assert_eq!(t.e.builtin_game_hud().unwrap().seconds_left, clock);

    // Everything that lets a game go on, starts it again or pauses it.
    t.e.pause_builtin_game(false);
    assert!(t.e.status.contains("end the blackout first"));
    t.run(&two(0, 0), 50);
    assert!(!t.send("/game/resume", 1.0));
    t.send("/game/pause", 1.0);
    t.e.launch_builtin_game();
    t.frame(&two(0, 0), launch());
    t.frame(&two(0, 0), restart());
    t.tap(OPTIONS);
    t.run(&two(OPTIONS, SHARE), 4000);
    t.run(&two(0, 0), 50);
    assert!(
        t.e.builtin_game_active(),
        "Share held in the dark ends nothing"
    );
    assert_eq!(t.ticks(), ticks);
    t.e.restart_builtin_game();
    t.run(&two(0, 0), 200);
    assert_eq!(t.ticks(), ticks, "started again, it waits for the light");
    assert!(t.is_dark());
    assert_eq!(t.wall(), None, "and says nothing on the wall");

    // A game that starts in the dark waits as well.
    t.e.start_room_game(GameKind::RoomBreaker);
    t.run(&two(0, 0), 200);
    assert_eq!(t.ticks(), 0);
    assert!(t.is_dark());
}

#[test]
fn the_blackout_goes_on_and_off_at_once_while_a_game_plays_is_paused_or_starts_again() {
    let mut t = Table::playing();
    for what in ["plays", "is paused", "starts again"] {
        match what {
            "is paused" => {
                // The blackout before it left the round paused: on, and paused again.
                t.tap(OPTIONS);
                assert!(!t.paused());
                t.tap(OPTIONS);
                assert!(t.paused());
            }
            "starts again" => t.e.restart_builtin_game(),
            _ => {}
        }
        assert!(!t.e.project.blackout, "{what}: never by itself");
        assert!(t.e.toggle_blackout(1.0), "{what}");
        assert!(t.is_dark(), "{what}: before the game had a frame");
        t.run(&two(0, 0), 100);
        assert!(t.is_dark(), "{what}");
        assert!(t.e.toggle_blackout(2.0), "{what}");
        assert!(!t.e.project.blackout, "{what}");
        t.run(&two(0, 0), 100);
        assert!(!t.e.project.blackout, "{what}");
    }
}

#[test]
fn after_a_blackout_a_round_waits_for_somebody_and_one_not_begun_does_not() {
    let mut t = Table::playing();
    let ticks = t.ticks();
    t.e.toggle_blackout(1.0);
    t.run(&two(0, 0), 500);
    t.e.toggle_blackout(2.0);
    t.run(&two(0, 0), 500);
    assert!(t.paused());
    assert_eq!(t.ticks(), ticks);
    assert!(t.wall().unwrap().starts_with("Paused by the blackout."));
    t.tap(OPTIONS);
    assert!(!t.paused());
    assert!(t.ticks() > ticks);
    assert_eq!(t.wall(), None);

    let mut t = Table::new();
    let ticks = t.ticks();
    t.e.toggle_blackout(1.0);
    // A tap in the dark is not played when the light is back.
    t.e.launch_builtin_game();
    t.run(&two(0, 0), 200);
    assert_eq!(t.ticks(), ticks);
    t.e.toggle_blackout(2.0);
    t.run(&two(0, 0), 200);
    assert!(!t.paused(), "nothing was being played");
    assert!(t.ticks() > ticks);
    assert!(t.e.builtin_game_hud().unwrap().waiting_launch);
}

#[test]
fn a_game_paused_before_the_blackout_is_still_that_players_pause_after_it() {
    let mut t = Table::playing();
    t.tap(OPTIONS);
    let words = t.wall().unwrap();
    t.e.toggle_blackout(1.0);
    t.run(&two(0, 0), 200);
    assert_eq!(t.wall(), None);
    t.e.toggle_blackout(2.0);
    t.run(&two(0, 0), 200);
    assert!(t.paused());
    assert_eq!(t.wall().unwrap(), words);
}

#[test]
fn a_controller_lost_in_the_dark_is_waited_for_once_the_game_goes_on() {
    let mut t = Table::playing();
    t.run(&two(0, 0)[..1], 600);
    assert!(t.e.waiting_for_players().is_some());
    t.e.toggle_blackout(1.0);
    t.run(&two(0, 0), 5000);
    assert!(t.paused(), "back in the dark, it does not go on there");
    assert!(t.e.waiting_for_players().is_none());
    t.e.toggle_blackout(2.0);
    t.run(&two(0, 0)[..1], 600);
    assert!(t.paused());
    t.run(&[xbox(0, OPTIONS)], 100);
    t.run(&[xbox(0, 0)], 600);
    assert!(t.e.waiting_for_players().is_some());

    // The wait is nobody's pause: Options makes it one, and does not play on without them.
    t.run(&[xbox(0, OPTIONS)], 100);
    t.run(&[xbox(0, 0)], 100);
    assert!(t.paused());
    assert!(t.e.waiting_for_players().is_none());
    assert!(t.wall().unwrap().starts_with("Paused - P1"));
}

#[test]
fn options_pauses_for_everybody_says_who_and_goes_on_when_pressed_again() {
    let mut t = Table::playing();
    t.run(&two(0, 0), 200);
    let ticks = t.ticks();
    t.tap(OPTIONS);
    assert!(t.paused());
    assert_eq!(t.ticks(), ticks, "in the frame it was pressed");
    t.run(&two(0, 0), 3000);
    let (words, rgb, strength) = t.e.active_wall_toast(t.now).unwrap();
    assert_eq!(
        words,
        "Paused - P2 pressed pause. Press again to go on, hold it to start again. \
         Hold Share (Back) to end the game."
    );
    assert_eq!(rgb, PLAYER_COLOURS[1]);
    assert!(strength > 0.9, "for as long as it lasts");

    // Anybody goes on, not only who paused.
    t.run(&two(OPTIONS, 0), 100);
    assert!(t.paused(), "a press may still become a hold");
    t.run(&two(0, 0), 50);
    assert!(!t.paused());
    assert!(t.ticks() > ticks);
    assert_eq!(t.wall(), None);
}

#[test]
fn only_a_hold_on_a_paused_game_starts_again_and_the_r_key_does_not() {
    let mut t = Table::playing();
    let begun = |t: &Table| !t.e.builtin_game_hud().unwrap().waiting_launch;
    t.frame(&two(0, 0), restart());
    assert!(begun(&t), "R in the middle of a round");
    // The press that pauses is not the hold, however long it is.
    t.run(&two(0, OPTIONS), 4000);
    assert!(t.paused() && begun(&t));
    t.run(&two(0, 0), 50);
    assert!(t.paused(), "and letting go of it does not go on");

    t.run(&two(0, OPTIONS), 1300);
    assert!(t.paused() && begun(&t), "not yet");
    t.run(&two(0, OPTIONS), 400);
    assert!(!t.paused() && !begun(&t), "it waits for Launch again");
    t.run(&two(0, OPTIONS), 3000);
    t.run(&two(0, 0), 50);
    assert!(!t.paused(), "the same hold does nothing more");
}

#[test]
fn share_held_on_a_paused_game_ends_it() {
    let mut t = Table::playing();
    t.run(&two(0, SHARE), 3000);
    assert!(t.e.builtin_game_active(), "not while it plays");
    t.run(&two(0, 0), 50);
    t.tap(OPTIONS);
    t.tap(SHARE);
    assert!(t.paused(), "nor for a tap");
    t.run(&two(0, SHARE), 1700);
    assert!(!t.e.builtin_game_active());
    assert_eq!(t.wall(), None);
}

#[test]
fn osc_pauses_and_resumes_and_a_button_let_go_does_nothing() {
    let mut t = Table::playing();
    assert!(t.send("/game/pause", 0.0));
    assert!(!t.paused());
    assert!(t.send("/game/pause", 1.0));
    assert!(t.paused());
    t.run(&two(0, 0), 50);
    assert!(t.wall().unwrap().starts_with("Paused by remote control."));
    assert!(t.send("/game/resume", 0.0));
    assert!(t.paused());
    assert!(t.send("/game/resume", 1.0));
    t.run(&two(0, 0), 50);
    assert!(!t.paused());
    assert!(!t.e.dirty, "playing is no edit");
    t.e.stop_builtin_game();
    assert!(!t.send("/game/pause", 1.0), "no game, nothing to pause");
}

#[test]
fn a_notice_on_the_wall_is_not_covered_by_the_words_about_the_pause() {
    let mut t = Table::playing();
    t.tap(OPTIONS);
    let until = t.now + Duration::from_millis(500);
    t.e.rules.wall_toast = Some(("Dinner".into(), [1, 2, 3], t.now, until));
    t.run(&two(0, 0), 300);
    assert_eq!(t.wall().unwrap(), "Dinner");
    t.run(&two(0, 0), 400);
    assert!(t.wall().unwrap().starts_with("Paused - P2"));
}
