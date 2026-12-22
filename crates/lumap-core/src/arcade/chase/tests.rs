//! Light Chase's rules: where the light runs, how the cursors move, catches, the buzz, the
//! clock, two pads racing, and the picture.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::table::{EDGE, P1, P2, POINTER_SPEED};
use super::*;
use crate::arcade::{PadAim, RoomGame};
use crate::game::{build_stage_kit, ControllerLocation, StageSurface};
use crate::project::demo_project;

/// The four corners of the upright box at `(x, y)`, `w` wide and `h` tall.
fn upright(x: f32, y: f32, w: f32, h: f32) -> [[f32; 2]; 4] {
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

/// A stage of `width` by `height` pixels holding `surfaces` (their corners).
fn kit(width: u32, height: u32, surfaces: &[[[f32; 2]; 4]]) -> StageKit {
    let mut kit = build_stage_kit(&demo_project());
    kit.projectors.clear();
    kit.canvas_width = width;
    kit.canvas_height = height;
    kit.controller_location = None;
    kit.surfaces = surfaces
        .iter()
        .enumerate()
        .map(|(i, corners)| StageSurface {
            id: format!("s{i}"),
            name: format!("s{i}"),
            output_id: "left".to_string(),
            role: "wall".to_string(),
            role_auto: false,
            bounds: geom::bounds(corners),
            corners: *corners,
            corners_flat: crate::game::flatten_corners(corners),
            masks: Vec::new(),
            aspect_ratio: 1.0,
        })
        .collect();
    kit
}

/// A 16:9 game on the three panels it lays for itself.
fn panels() -> LightChase {
    LightChase::from_stage_kit(&kit(1920, 1080, &[]))
}

/// The game with its round running and the light held still at `at`.
fn running_with_light_at(mut game: LightChase, at: [f32; 2]) -> LightChase {
    game.phase = Phase::Running;
    game.light = at;
    game.target = at;
    game.dwell = 1000.0;
    game.escape = 0.0;
    let _ = game.take_rumble();
    let _ = game.take_second_rumble();
    let _ = game.take_sfx();
    game
}

fn keys(f: impl FnOnce(&mut ArcadeInput)) -> ArcadeInput {
    let mut input = ArcadeInput::default();
    f(&mut input);
    input
}

fn inside(bounds: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= bounds[0] - 1e-5
        && p[0] <= bounds[0] + bounds[2] + 1e-5
        && p[1] >= bounds[1] - 1e-5
        && p[1] <= bounds[1] + bounds[3] + 1e-5
}

#[test]
fn the_light_runs_on_the_rooms_surfaces_or_on_three_panels_of_its_own() {
    let own = panels();
    assert_eq!(own.zones.len(), 3);
    assert!(inside(own.zones[own.zone].bounds, own.light));

    // The backdrop that covers the whole stage is no place for the light.
    let room = LightChase::from_stage_kit(&kit(
        1920,
        1080,
        &[
            upright(0.0, 0.0, 1.0, 1.0),
            upright(0.1, 0.1, 0.2, 0.2),
            upright(0.6, 0.3, 0.2, 0.3),
        ],
    ));
    assert_eq!(room.zones.len(), 2);
    assert!(inside(room.zones[room.zone].bounds, room.light));

    let text = include_str!("../../../../../examples/atelier-room-game.lumap.toml");
    let atelier = crate::project::Project::from_toml(text).unwrap();
    let game = LightChase::from_stage_kit(&build_stage_kit(&atelier));
    assert_eq!(game.zones.len(), 6, "every surface but the room itself");
}

#[test]
fn a_new_game_waits_for_launch_with_a_full_clock() {
    let game = panels();
    let hud = game.hud();
    assert_eq!(game.phase(), Phase::Ready);
    assert!(hud.waiting_launch && !hud.game_over);
    assert_eq!(hud.game, GameKind::LightChase);
    assert_eq!((hud.score, hud.wave, hud.lives), (0, 1, 0));
    assert_eq!(hud.rival_score, None, "one player until a second pad joins");
    assert_eq!(hud.seconds_left, Some(60));
    assert_eq!((game.steps(), game.revision()), (0, 0));
    assert_eq!(game.difficulty(), Difficulty::Normal);
    assert_eq!(game.frame_size(), (960, 540));
    let wide = LightChase::from_stage_kit(&kit(3840, 1080, &[]));
    assert_eq!(wide.frame_size(), (1920, 540));
}

#[test]
fn launch_starts_the_round_and_the_clock_runs_down() {
    let mut game = panels();
    game.step(0.05, keys(|i| i.launch = true));
    assert_eq!(game.phase(), Phase::Running);
    assert!(game.take_sfx().contains(&ArcadeSfx::PaddleBounce));
    assert_eq!(game.take_rumble(), Some(RumblePulse::TAP));
    assert_eq!(game.take_second_rumble(), None, "Player 2 is not in");
    for _ in 0..21 {
        game.step(0.05, ArcadeInput::default());
    }
    assert!((game.time_left - (ROUND_SECONDS - 1.05)).abs() < 1e-3);
    assert_eq!(game.hud().seconds_left, Some(59));
    // Before the round, the clock stands.
    let mut idle = panels();
    idle.step(0.05, ArcadeInput::default());
    assert_eq!(idle.time_left, ROUND_SECONDS);
}

#[test]
fn a_step_is_never_longer_than_a_twentieth_of_a_second() {
    let mut game = panels();
    game.step(0.05, keys(|i| i.launch = true));
    game.step(10.0, ArcadeInput::default());
    assert!((game.time_left - (ROUND_SECONDS - 0.05)).abs() < 1e-4);
    game.step(f32::NAN, ArcadeInput::default());
    game.step(-1.0, ArcadeInput::default());
    assert!((game.time_left - (ROUND_SECONDS - 0.05)).abs() < 1e-4);
    assert_eq!(game.steps(), 4);
}

#[test]
fn keys_the_stick_and_a_pointer_move_the_cursor() {
    let aspect = 16.0 / 9.0;
    let mut game = panels();
    let start = game.cursor(0);
    game.step(0.05, keys(|i| i.right = true));
    let moved = game.cursor(0);
    assert!((moved[0] - start[0] - CURSOR_SPEED * 0.05 / aspect).abs() < 1e-5);
    assert_eq!(moved[1], start[1]);

    // Two keys at once go no faster than one.
    game.step(
        0.05,
        keys(|i| {
            i.left = true;
            i.up = true;
        }),
    );
    let diagonal = game.cursor(0);
    let gone = geom::apart(moved, diagonal, aspect);
    assert!((gone - CURSOR_SPEED * 0.05).abs() < 1e-4, "{gone}");
    assert!(diagonal[1] < moved[1] && diagonal[0] < moved[0]);
    game.step(0.05, keys(|i| i.down = true));
    assert!(game.cursor(0)[1] > diagonal[1]);

    // The stick: up is up.
    let before = game.cursor(0);
    game.step(0.05, keys(|i| i.axis_y = 1.0));
    assert!(game.cursor(0)[1] < before[1]);
    let before = game.cursor(0);
    game.step(0.05, keys(|i| i.axis_x = -0.5));
    assert!(game.cursor(0)[0] < before[0]);

    // A pointer is followed, quickly but not in one jump.
    let before = game.cursor(0);
    let to = keys(|i| {
        i.pointer_x = Some(0.1);
        i.pointer_y = Some(0.2);
    });
    game.step(0.05, to);
    let first = game.cursor(0);
    let far = geom::apart(before, [0.1, 0.2], aspect);
    assert!(
        far > POINTER_SPEED * 0.05,
        "the test needs a long way to go"
    );
    assert!((geom::apart(before, first, aspect) - POINTER_SPEED * 0.05).abs() < 1e-4);
    for _ in 0..40 {
        game.step(0.05, to);
    }
    assert!(geom::apart(game.cursor(0), [0.1, 0.2], aspect) < 1e-5);
    // A pointer that knows only where across moves the cursor only across.
    game.step(0.05, keys(|i| i.pointer_x = Some(0.15)));
    assert!((game.cursor(0)[1] - 0.2).abs() < 1e-5);

    // The cursor stays on the picture.
    for _ in 0..200 {
        game.step(0.05, keys(|i| i.left = true));
    }
    assert_eq!(game.cursor(0)[0], EDGE);
    assert_eq!(
        game.cursor(1),
        game.cursors[1].at,
        "an absent player stays put"
    );
}

#[test]
fn a_catch_scores_and_the_light_escapes_to_the_farthest_surface() {
    let mut game = panels();
    game.cursors[0].at = [0.15, 0.8];
    let at = game.cursor(0);
    let mut game = running_with_light_at(game, at);
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.scores[..2], [1, 0]);
    assert_eq!(game.hud().score, 1);
    assert_eq!(game.hud().high_score, 1);
    assert!(game.take_sfx().contains(&ArcadeSfx::PowerUp));
    let felt = game.take_rumble().unwrap();
    assert!(felt.left >= RumblePulse::BRICK.left && felt.right >= RumblePulse::BRICK.right);
    // From the left end of the stage the right panel is the farthest.
    assert_eq!(game.zone, 2);
    assert!(inside(game.zones[2].bounds, game.light));
    assert_eq!(game.zones[2].flash, 1.0);

    // Right after a catch it cannot be caught again.
    game.dwell = 1000.0;
    game.cursors[0].at = game.light;
    game.step(0.05, ArcadeInput::default());
    assert_eq!(game.scores[0], 1, "it is escaping");
    for _ in 0..10 {
        game.cursors[0].at = game.light;
        game.step(0.05, ArcadeInput::default());
    }
    assert_eq!(game.scores[0], 2, "caught again once it has escaped");
    assert_eq!(game.best, 2);
}

#[test]
fn nothing_is_caught_before_the_round_starts() {
    let mut game = panels();
    game.cursors[0].at = game.light;
    game.dwell = 1000.0;
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.scores, [0; MAX_PLAYERS]);
    assert_eq!(game.phase(), Phase::Ready);
}

#[test]
fn the_pad_buzzes_harder_the_closer_it_gets() {
    assert!(buzz_pulse(1.0).right > buzz_pulse(0.5).right);
    assert!(buzz_pulse(0.5).right > buzz_pulse(0.1).right);
    assert!(buzz_pulse(0.0).right > 0.0, "felt at the edge of the range");
    assert_eq!(buzz_pulse(3.0), buzz_pulse(1.0));
    assert_eq!(buzz_pulse(-1.0), buzz_pulse(0.0));

    let mut game = running_with_light_at(panels(), [0.5, 0.4]);
    game.cursors[0].at = [0.5, 0.6];
    game.step(0.01, ArcadeInput::default());
    let close = 1.0 - 0.2 / BUZZ_RANGE;
    assert!((game.cursors[0].closeness - close).abs() < 1e-4);
    let felt = game.take_rumble().unwrap();
    assert!((felt.right - buzz_pulse(close).right).abs() < 1e-3);
    // Not every frame: it waits before buzzing again.
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.take_rumble(), None);
    // Nearer, the next buzz comes sooner and harder.
    game.cursors[0].at = [0.5, 0.48];
    for _ in 0..30 {
        game.step(0.01, ArcadeInput::default());
    }
    let nearer = game.take_rumble().unwrap();
    assert!(nearer.right > felt.right);

    // Out of range there is nothing to feel.
    let mut far = running_with_light_at(panels(), [0.5, 0.2]);
    far.cursors[0].at = [0.5, 0.99];
    for _ in 0..10 {
        far.step(0.05, ArcadeInput::default());
    }
    assert_eq!(far.take_rumble(), None);
    assert_eq!(far.cursors[0].closeness, 0.0);
}

#[test]
fn time_up_ends_the_round_and_launch_plays_another() {
    let mut game = running_with_light_at(panels(), [0.5, 0.2]);
    game.scores[0] = 4;
    game.time_left = 0.03;
    game.step(0.05, ArcadeInput::default());
    assert_eq!(game.phase(), Phase::Over);
    let hud = game.hud();
    assert!(hud.game_over && !hud.waiting_launch);
    assert_eq!(hud.seconds_left, Some(0));
    assert!(game.take_sfx().contains(&ArcadeSfx::WaveClear));
    assert_eq!(game.take_rumble(), Some(RumblePulse::DOOR_BREACH));
    assert_eq!(game.winner(), None, "no race with one player");
    assert_eq!(game.result_line(), "TIME! 4 CAUGHT - PRESS SPACE");
    // Over, nothing moves.
    let light = game.light;
    game.step(0.05, keys(|i| i.right = true));
    assert_eq!(game.light, light);
    assert_eq!(game.phase(), Phase::Over);

    game.step(0.05, keys(|i| i.launch = true));
    assert_eq!(game.phase(), Phase::Ready);
    assert_eq!(game.scores, [0; MAX_PLAYERS]);
    assert_eq!(game.hud().wave, 2, "the second round");
    assert_eq!(
        game.best, 0,
        "the best is of what was caught, not set by hand"
    );
}

#[test]
fn restart_starts_the_round_again_at_any_time() {
    let mut game = running_with_light_at(panels(), [0.5, 0.2]);
    game.scores[0] = 3;
    game.step(0.05, keys(|i| i.restart = true));
    assert_eq!(game.phase(), Phase::Ready);
    assert_eq!(game.scores, [0; MAX_PLAYERS]);
    assert_eq!(game.time_left, ROUND_SECONDS);
    assert_eq!(game.cursor(0), [0.5, 0.8], "home again");
    let revision = game.revision();
    RoomGame::restart(&mut game);
    assert!(game.revision() > revision);
}

#[test]
fn two_pads_race_for_the_light() {
    let mut game = panels();
    let p2 = |axis_x: f32, launch: bool| {
        keys(|i| {
            i.player2 = Some(PadAim {
                axis_x,
                axis_y: 0.0,
                launch,
            });
        })
    };
    let start = game.cursor(1);
    game.step(0.05, p2(1.0, false));
    assert!(game.cursors[1].joined);
    assert!(
        game.take_sfx().contains(&ArcadeSfx::PowerUp),
        "a sound says P2 is in"
    );
    assert_eq!(game.hud().rival_score, Some(0));
    assert!(game.cursor(1)[0] > start[0]);
    game.step(0.05, p2(0.0, true));
    assert_eq!(game.phase(), Phase::Running, "Player 2 can start it too");
    assert_eq!(game.take_rumble(), Some(RumblePulse::TAP));
    assert_eq!(game.take_player_rumble(1), Some(RumblePulse::TAP));
    let says: Vec<String> = game.score_line().into_iter().map(|(_, s)| s).collect();
    assert_eq!(says, ["P1 0", "P2 0", "1:00"]);

    // Player 2 gets there first.
    let at = game.cursor(1);
    let mut game = running_with_light_at(game, at);
    game.step(0.01, p2(0.0, false));
    assert_eq!(game.scores[..2], [0, 1]);
    assert!(game.take_player_rumble(1).unwrap().right >= RumblePulse::BRICK.right);
    assert_eq!(game.hud().rival_score, Some(1));

    // The nearer of two cursors on the light takes it.
    let mut both = running_with_light_at(game.clone(), [0.4, 0.4]);
    both.escape = 0.0;
    both.cursors[0].at = [0.41, 0.4];
    both.cursors[1].at = [0.4, 0.4];
    both.step(0.001, p2(0.0, false));
    assert_eq!(both.scores[..2], [0, 2], "Player 2 sat right on it");

    // Who won.
    for (scores, says, winner) in [
        ([1, 2], "P2 WINS - PRESS SPACE", Some(1)),
        ([3, 1], "P1 WINS - PRESS SPACE", Some(0)),
        ([2, 2], "TIE - PRESS SPACE", None),
    ] {
        let mut end = running_with_light_at(game.clone(), [0.5, 0.2]);
        end.cursors[0].at = [0.1, 0.95];
        end.cursors[1].at = [0.9, 0.95];
        end.scores[..2].copy_from_slice(&scores);
        end.time_left = 0.01;
        end.step(0.05, p2(0.0, false));
        assert_eq!(end.winner(), winner);
        assert_eq!(end.result_line(), says);
        let felt = (end.take_rumble(), end.take_player_rumble(1));
        match winner {
            Some(0) => assert_eq!(felt, (Some(RumblePulse::DOOR_BREACH), None)),
            Some(_) => assert_eq!(felt, (None, Some(RumblePulse::DOOR_BREACH))),
            None => assert_eq!(
                felt,
                (
                    Some(RumblePulse::DOOR_BREACH),
                    Some(RumblePulse::DOOR_BREACH)
                )
            ),
        }
    }
    assert_eq!(game.winner(), None, "not over yet");

    // A restart keeps Player 2 in.
    game.restart();
    assert!(game.cursors[1].joined);
}

#[test]
fn eight_race_and_two_who_are_as_near_both_have_it() {
    let mut game = panels();
    let mut all = keys(|i| {
        i.player2 = Some(PadAim::default());
        i.more = [Some(PadAim::default()); MAX_PLAYERS - 2];
    });
    game.step(0.05, all);
    assert!(game.cursors.iter().all(|c| c.joined));
    for (i, a) in game.cursors.iter().enumerate() {
        assert!(game.cursors[..i].iter().all(|b| a.at != b.at), "apart");
    }
    let mut game = running_with_light_at(game, [0.5, 0.2]);
    game.cursors[4].at = [0.49, 0.2];
    game.cursors[6].at = [0.51, 0.2];
    game.step(0.001, all);
    assert_eq!(game.scores, [0, 0, 0, 0, 1, 0, 1, 0]);
    assert_eq!(game.hud().scores[6], Some(1));
    assert!(game.take_player_rumble(4).is_some() && game.take_player_rumble(6).is_some());
    // One whose controller is gone is in nobody's way, and the line has no score of theirs.
    all.more[2] = None;
    game.step(0.001, all);
    assert!(!game.cursors[4].joined);
    let says: Vec<String> = game.score_line().into_iter().map(|(_, s)| s).collect();
    assert_eq!(says.len(), 8);
    assert_eq!(says[5], "P7 1");
    let mut buf = vec![0u8; 480 * 270 * 4];
    game.render_rgba(480, 270, &mut buf);
    game.time_left = 0.01;
    game.cursors[6].at = [0.02, 0.98];
    game.step(0.05, all);
    assert_eq!(game.result_line(), "P7 WINS - PRESS SPACE");
}

#[test]
fn the_light_runs_from_surface_to_surface() {
    let mut game = panels();
    let mut seen = vec![game.zone];
    for _ in 0..600 {
        game.step(0.05, ArcadeInput::default());
        assert!((0.0..=1.0).contains(&game.light[0]) && (0.0..=1.0).contains(&game.light[1]));
        if !seen.contains(&game.zone) {
            seen.push(game.zone);
        }
    }
    assert!(seen.len() >= 2, "{seen:?}");
    assert!(game.trail.len() <= 8);

    // With one surface it runs from place to place on it.
    let mut one = LightChase::from_stage_kit(&kit(1920, 1080, &[upright(0.2, 0.2, 0.5, 0.5)]));
    let first = one.target;
    one.step(0.05, ArcadeInput::default());
    for _ in 0..60 {
        one.step(0.05, ArcadeInput::default());
        assert_eq!(one.zone, 0);
        assert!(inside(one.zones[0].bounds, one.light));
    }
    assert_ne!(one.target, first, "it moved on");
}

#[test]
fn the_same_steps_play_the_same_game() {
    let play = || {
        let mut game = panels();
        for i in 0..300 {
            game.step(
                0.03,
                keys(|input| {
                    input.launch = i == 3;
                    input.right = i % 7 < 3;
                    input.up = i % 11 < 4;
                }),
            );
        }
        (game.light, game.zone, game.cursor(0), game.scores)
    };
    assert_eq!(play(), play());
}

#[test]
fn harder_difficulties_run_faster_and_need_a_closer_touch() {
    let mut game = panels();
    let normal = game.pace;
    let round = game.round;
    game.set_difficulty(Difficulty::Normal);
    assert_eq!(game.round, round, "the same difficulty changes nothing");
    game.set_difficulty(Difficulty::Arcade);
    assert_eq!(game.round, round + 1, "a change starts again");
    assert!(game.pace.light_speed > normal.light_speed);
    assert!(game.pace.catch_radius < normal.catch_radius);
    let chill = panels().with_difficulty(Difficulty::Chill);
    assert_eq!(chill.difficulty(), Difficulty::Chill);
    assert!(chill.pace.light_speed < normal.light_speed);
    assert!(chill.pace.dwell > normal.dwell);
}

#[test]
fn player_one_starts_in_front_of_a_located_controller() {
    let mut room = kit(1920, 1080, &[]);
    room.controller_location = Some(ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: None,
        projector_pos: None,
        stage_pos: [0.97, 0.8],
        surface_id: None,
        confidence: 0.9,
        by_hand: false,
    });
    let game = LightChase::from_stage_kit(&room);
    assert!((game.home_x() - 0.9).abs() < 1e-6);
    assert!((game.cursor(0)[0] - 0.9).abs() < 1e-6);
    assert!(
        (game.cursor(1)[0] - 0.7).abs() < 1e-6,
        "Player 2 beside, not on top"
    );
    assert!((RoomGame::paddle_x(&game) - 0.9).abs() < 1e-6);
    // A guess is not a place.
    room.controller_location.as_mut().unwrap().confidence = 0.1;
    assert!((LightChase::from_stage_kit(&room).home_x() - 0.5).abs() < 1e-6);
}

#[test]
fn the_generator_stays_in_range() {
    let mut game = panels();
    for _ in 0..2000 {
        let r = game.random();
        assert!((0.0..1.0).contains(&r));
    }
    assert_eq!(game.random_below(0), 0);
    assert!((0..1000).all(|_| game.random_below(3) < 3));
    assert_eq!(
        point_in(&upright(0.0, 0.0, 1.0, 1.0), 0.25, 0.75),
        [0.25, 0.75]
    );
}

#[test]
fn it_draws_over_black_with_each_players_colour() {
    let mut game = panels();
    game.cursors[1].joined = true;
    let mut game = running_with_light_at(game, [0.5, 0.3]);
    game.cursors[0].at = [0.25, 0.8];
    game.cursors[1].at = [0.75, 0.8];
    let (w, h) = (480u32, 270u32);
    let mut buf = vec![9u8; (w * h * 4) as usize];
    game.render_rgba(w, h, &mut buf);
    let px = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2]]
    };
    assert_eq!(&buf[0..4], &[0, 0, 0, 255], "unlit is pure black");
    assert_eq!(px(120, 216), P1);
    assert_eq!(px(360, 216), P2);
    let light = px(240, 81);
    assert!(
        light.iter().all(|&c| c > 200),
        "the light is bright: {light:?}"
    );

    // Ready and over, the middle says what to do.
    let ready = panels();
    let mut tell = vec![0u8; (w * h * 4) as usize];
    ready.render_rgba(w, h, &mut tell);
    assert!(tell.chunks_exact(4).any(|p| p[0] == 250 && p[1] == 204));
    let mut over = running_with_light_at(panels(), [0.5, 0.3]);
    over.time_left = 0.0;
    over.step(0.01, ArcadeInput::default());
    over.render_rgba(w, h, &mut tell);
    assert!(tell.chunks_exact(4).any(|p| p[..3] == P1));

    // A caught light lights its surface up.
    let mut caught = running_with_light_at(panels(), [0.5, 0.3]);
    caught.zones[0].flash = 1.0;
    caught.render_rgba(w, h, &mut tell);

    // Too small a buffer is left alone.
    let mut small = vec![9u8; 16];
    game.render_rgba(w, h, &mut small);
    assert!(small.iter().all(|&b| b == 9));
}

#[test]
fn the_scores_of_eight_are_on_one_projector() {
    let mut room = kit(3840, 1080, &[]);
    room.projectors = vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]];
    let mut game = LightChase::from_stage_kit(&room);
    game.step(
        0.02,
        ArcadeInput {
            player2: Some(PadAim::default()),
            more: [Some(PadAim::default()); 6],
            ..ArcadeInput::default()
        },
    );
    assert_eq!(game.score_line().len(), 9, "eight scores and the clock");
    let (w, h) = game.frame_size();
    let mut buf = vec![0u8; (w * h * 4) as usize];
    game.render_rgba(w, h, &mut buf);
    let lit = |x: u32, y: u32| {
        buf[((y * w + x) * 4) as usize..][..3]
            .iter()
            .any(|&c| c > 60)
    };
    let top = h / 32;
    let columns: Vec<u32> = (0..w)
        .filter(|&x| lit(x, top + 4) || lit(x, top + 8))
        .collect();
    let (first, last) = (columns[0], *columns.last().unwrap());
    assert!(first > 4 && last < w / 2 - 4, "{first} to {last} of {w}");
}

#[test]
fn crowd_choice_adjusts_light_speed_only_while_running_and_decays() {
    let mut game = panels();
    assert_eq!(game.crowd_choice(), None);
    game.step(
        0.02,
        ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        },
    );
    let choices = game.crowd_choice().unwrap();
    assert_eq!(choices[0].id, "speed:fast");
    assert_eq!(choices[1].id, "speed:slow");
    game.apply_crowd_choice(&choices[0]);
    assert!((game.crowd_speed_scale - 1.3).abs() < 1e-6);
    game.apply_crowd_choice(&choices[1]);
    assert!((game.crowd_speed_scale - 0.75).abs() < 1e-6);
    for _ in 0..220 {
        game.step(0.05, ArcadeInput::default());
    }
    assert!((game.crowd_speed_scale - 1.0).abs() < 1e-6);
}
