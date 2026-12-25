//! Light Chase played through the editor by two people: one on the keys, one on the first
//! controller. Each steers a cursor of their own, at one speed, and each scores for themselves.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_core::arcade::{
    ArcadeHud, Difficulty, GameKind, GameSound, LightChase, RoomGame, MAX_PLAYERS,
};
use lumap_core::game::{build_stage_kit, RumblePulse};
use lumap_core::project::demo_project;
use std::sync::{Arc, Mutex, MutexGuard};

/// A Light Chase the editor plays like any other, whose light and cursors the test can see.
#[derive(Debug)]
struct Watched(Arc<Mutex<LightChase>>);

impl Watched {
    fn game(&self) -> MutexGuard<'_, LightChase> {
        self.0.lock().unwrap()
    }
}

impl RoomGame for Watched {
    fn kind(&self) -> GameKind {
        GameKind::LightChase
    }
    fn step(&mut self, dt: f32, input: ArcadeInput) {
        self.game().step(dt, input);
    }
    fn restart(&mut self) {
        self.game().restart();
    }
    fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        self.game().render_rgba(width, height, out);
    }
    fn frame_size(&self) -> (u32, u32) {
        self.game().frame_size()
    }
    fn revision(&self) -> u64 {
        self.game().revision()
    }
    fn steps(&self) -> u64 {
        self.game().steps()
    }
    fn hud(&self) -> ArcadeHud {
        self.game().hud()
    }
    fn take_rumble(&mut self) -> Option<RumblePulse> {
        self.game().take_rumble()
    }
    fn take_player_rumble(&mut self, player: usize) -> Option<RumblePulse> {
        self.game().take_player_rumble(player)
    }
    fn take_sounds(&mut self) -> Vec<GameSound> {
        self.game().take_sounds()
    }
    fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.game().set_difficulty(difficulty);
    }
    fn difficulty(&self) -> Difficulty {
        self.game().difficulty()
    }
    fn home_x(&self) -> f32 {
        self.game().home_x()
    }
    fn paddle_x(&self) -> f32 {
        self.game().cursor(0)[0]
    }
}

/// One frame `at`: the keys and the first controller as the editor's frame hands them over.
fn play(e: &mut Editor, at: Instant, keys: ArcadeInput, pad: ArcadeInput) {
    let input = e.local_game_input(at, keys, pad);
    e.tick_builtin_game(at, input);
}

/// The keys that take a cursor at `from` towards `to`.
fn keys_towards(from: [f32; 2], to: [f32; 2]) -> ArcadeInput {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    ArcadeInput {
        right: dx > 0.005,
        left: dx < -0.005,
        down: dy > 0.005,
        up: dy < -0.005,
        ..ArcadeInput::default()
    }
}

/// The stick that takes a cursor at `from` towards `to` (up is positive).
fn stick_towards(from: [f32; 2], to: [f32; 2]) -> ArcadeInput {
    ArcadeInput {
        axis_x: ((to[0] - from[0]) * 20.0).clamp(-1.0, 1.0),
        axis_y: ((from[1] - to[1]) * 20.0).clamp(-1.0, 1.0),
        ..ArcadeInput::default()
    }
}

fn score(e: &Editor, player: usize) -> Option<u32> {
    e.builtin_game_hud().unwrap().scores[player]
}

#[test]
fn light_chase_with_keys_against_one_pad_gives_each_a_score_of_their_own() {
    let mut e = Editor::new(demo_project(), None);
    e.start_room_game(GameKind::LightChase);
    let kit = build_stage_kit(&e.project);
    let chase = Arc::new(Mutex::new(
        LightChase::from_stage_kit(&kit).with_difficulty(e.project.game.difficulty),
    ));
    let watched: Box<dyn RoomGame> = Box::new(Watched(Arc::clone(&chase)));
    e.game.arcade = Some(Arc::new(Mutex::new(watched)));
    let seen = |n: usize| chase.lock().unwrap().cursor(n);
    let light = || chase.lock().unwrap().light();

    let frame = Duration::from_millis(16);
    let t0 = Instant::now();
    // The same steps play the same game: the first frame comes one frame after the last.
    e.game.last_tick = Some(t0);
    let mut at = t0 + frame;
    let press = ArcadeInput {
        launch: true,
        ..ArcadeInput::default()
    };
    // Both press at once: two players, the keys Player 1, and the round starts.
    play(&mut e, at, press, press);
    assert!(!e.builtin_game_hud().unwrap().waiting_launch);
    assert_eq!((score(&e, 0), score(&e, 1)), (Some(0), Some(0)));
    assert_eq!(e.builtin_game_hud().unwrap().rival_score, Some(0));

    // Every way of steering moves at one speed: the keys, the pad's stick, and a pointer
    // pressed far away (it does not jump there in a game of two).
    let before = [seen(0), seen(1)];
    at += frame;
    let up = ArcadeInput {
        up: true,
        ..ArcadeInput::default()
    };
    let stick_up = ArcadeInput {
        axis_y: 1.0,
        ..ArcadeInput::default()
    };
    play(&mut e, at, up, stick_up);
    let by_keys = before[0][1] - seen(0)[1];
    let by_stick = before[1][1] - seen(1)[1];
    assert!(
        by_keys > 0.0 && (by_keys - by_stick).abs() < 1e-5,
        "{by_keys} {by_stick}"
    );
    assert_eq!(seen(0)[0], before[0][0], "the keys moved only Player 1, up");
    assert_eq!(
        seen(1)[0],
        before[1][0],
        "the stick moved only Player 2, up"
    );
    let from = seen(0);
    at += frame;
    let point = ArcadeInput {
        pointer_x: Some(from[0]),
        pointer_y: Some(0.05),
        launch: true,
        ..ArcadeInput::default()
    };
    play(&mut e, at, point, ArcadeInput::default());
    let by_pointer = from[1] - seen(0)[1];
    assert!(
        (by_pointer - by_keys).abs() < 1e-5,
        "{by_pointer} {by_keys}"
    );
    assert!(seen(0)[1] > 0.5, "no jump to where it points");

    // Player 1 chases the light on the keys while the pad rests: only Player 1 moves, and
    // Player 1 scores. (A cursor at rest that the light runs into may catch it too: that is
    // the game, so only the chaser's score is counted on.)
    let p2_still = seen(1);
    for _ in 0..1200 {
        at += frame;
        play(
            &mut e,
            at,
            keys_towards(seen(0), light()),
            ArcadeInput::default(),
        );
        if score(&e, 0) >= Some(1) {
            break;
        }
    }
    assert!(score(&e, 0) >= Some(1), "the keys caught the light");
    assert_eq!(seen(1), p2_still, "the keys never moved Player 2");
    let p2_before = score(&e, 1);

    // Then Player 2 chases it with the pad while the keys rest.
    let p1_still = seen(0);
    for _ in 0..1200 {
        at += frame;
        play(
            &mut e,
            at,
            ArcadeInput::default(),
            stick_towards(seen(1), light()),
        );
        if score(&e, 1) > p2_before {
            break;
        }
    }
    assert!(score(&e, 1) > p2_before, "the pad caught the light");
    assert_eq!(seen(0), p1_still, "the pad never moved Player 1");

    // Each has a score of their own, and nobody else has one.
    let hud = e.builtin_game_hud().unwrap();
    assert!(hud.scores[0] >= Some(1) && hud.scores[1] >= Some(1));
    assert_eq!(hud.score, hud.scores[0].unwrap());
    assert_eq!(hud.rival_score, hud.scores[1]);
    assert!(hud.scores[2..MAX_PLAYERS].iter().all(Option::is_none));
    assert!(!hud.game_over, "all inside one round");
}
