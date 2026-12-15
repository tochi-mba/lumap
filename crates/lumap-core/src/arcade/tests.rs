#![allow(clippy::unwrap_used)]

use super::*;
use crate::game::build_stage_kit;
use crate::project::{demo_project, Project};

#[test]
fn builds_atelier_room_with_portals_door_and_brick_banks() {
    let text = include_str!("../../../../examples/atelier-room-game.lumap.toml");
    let p = Project::from_toml(text).unwrap();
    let kit = build_stage_kit(&p);
    let game = RoomBreaker::from_stage_kit(&kit);
    assert_eq!(game.portals.len(), 2, "farA_portal and farB_portal");
    assert_eq!(game.doors.len(), 1, "status_door");
    assert_eq!(game.banks.len(), 3, "pulse_wall, orbit_strip, notices_wall");
    assert!(!game.bricks.is_empty());
    assert!(game.hud().waiting_launch);
    assert!(!game.hud().door_unlocked);
}

#[test]
fn fallback_bank_is_created_when_only_full_frame_surface_exists() {
    let kit = build_stage_kit(&demo_project());
    let game = RoomBreaker::from_stage_kit(&kit);
    assert!(!game.bricks.is_empty());
}

#[test]
fn analog_axis_steers_paddle_smoothly() {
    let mut game = RoomBreaker::from_stage_kit(&build_stage_kit(&demo_project()));
    let start_x = game.paddle_x;
    game.step(
        0.05,
        ArcadeInput {
            axis_x: 1.0,
            ..ArcadeInput::default()
        },
    );
    assert!(game.paddle_x > start_x);
}

#[test]
fn launch_move_break_brick_and_render_over_pure_black() {
    let kit = build_stage_kit(&demo_project());
    let mut game = RoomBreaker::from_stage_kit(&kit);
    let initial_bricks = game.hud().bricks_left;

    game.step(
        0.05,
        ArcadeInput {
            right: true,
            launch: true,
            ..ArcadeInput::default()
        },
    );
    assert!(!game.hud().waiting_launch);

    // Down onto the top-left brick from just above it: no other brick is in reach.
    let target = geom::bounds(&game.bricks[0].quad);
    game.balls[0].x = target[0] + target[2] * 0.5;
    game.balls[0].y = target[1] - BALL_RADIUS * 0.5;
    game.balls[0].vx = 0.0;
    game.balls[0].vy = 0.5;
    game.step(0.02, ArcadeInput::default());
    assert!(game.hud().score >= 50);
    assert_eq!(game.hud().bricks_left, initial_bricks - 1);
    assert_eq!(game.take_rumble(), Some(RumblePulse::BRICK));
    assert_eq!(game.take_rumble(), None);
    // It bounced: on its way back up, above the brick.
    assert!(game.balls[0].vy < 0.0 && game.balls[0].y < target[1]);

    let mut buf = vec![99u8; 320 * 180 * 4];
    game.render_rgba(320, 180, &mut buf);
    assert_eq!(
        &buf[0..4],
        &[0, 0, 0, 255],
        "unlit pixel must be pure black"
    );
    assert!(buf.chunks_exact(4).any(|px| px[0] > 200));
}

#[test]
fn portal_warps_ball_and_door_advances_wave_when_unlocked() {
    let text = include_str!("../../../../examples/atelier-room-game.lumap.toml");
    let p = Project::from_toml(text).unwrap();
    let mut game = RoomBreaker::from_stage_kit(&build_stage_kit(&p));
    game.balls[0].stuck = false;
    let p0 = game.portals[0].bounds;
    let p1 = game.portals[1].bounds;
    game.balls[0].x = p0[0] + p0[2] * 0.5;
    game.balls[0].y = p0[1] + p0[3] * 0.5;
    game.balls[0].vx = 0.1;
    game.balls[0].vy = 0.1;
    game.step(0.01, ArcadeInput::default());
    assert!(
        (game.balls[0].x - (p1[0] + p1[2] * 0.5)).abs() < 0.05,
        "ball should warp to second portal"
    );
    assert!(game.hud().score >= 100);

    for b in &mut game.bricks {
        b.alive = false;
    }
    assert!(game.hud().door_unlocked);
    let door = game.doors[0].bounds;
    game.balls[0].x = door[0] + door[2] * 0.5;
    game.balls[0].y = door[1] + door[3] * 0.5;
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.hud().wave, 2);
    assert!(game.hud().score >= 600);
}

#[test]
fn losing_all_lives_triggers_game_over_and_restart_resets() {
    let mut game = RoomBreaker::from_stage_kit(&build_stage_kit(&demo_project()));
    game.lives = 1;
    game.balls[0].stuck = false;
    game.balls[0].y = 1.05;
    game.step(0.02, ArcadeInput::default());
    assert!(game.hud().game_over);
    // Nothing moves while the game is over.
    game.step(0.02, ArcadeInput::default());
    assert!(game.hud().game_over);

    game.step(
        0.02,
        ArcadeInput {
            restart: true,
            ..ArcadeInput::default()
        },
    );
    assert!(!game.hud().game_over);
    assert_eq!(game.hud().lives, 3);
    assert_eq!(game.hud().score, 0);
    assert!(game.take_sfx().is_empty());

    // So does the button that launches: it is the one the wall names for a controller.
    game.game_over = true;
    let launch = ArcadeInput {
        launch: true,
        ..ArcadeInput::default()
    };
    game.step(0.02, launch);
    assert!(!game.hud().game_over && game.hud().waiting_launch);
}

#[test]
fn emits_distinct_arcade_sfx_for_bricks_portals_door_and_life_lost() {
    let text = include_str!("../../../../examples/atelier-room-game.lumap.toml");
    let p = Project::from_toml(text).unwrap();
    let mut game = RoomBreaker::from_stage_kit(&build_stage_kit(&p));
    game.balls[0].stuck = false;

    // Brick break + DoorUnlock on final brick.
    for i in 1..game.bricks.len() {
        game.bricks[i].alive = false;
    }
    game.bricks[0].hp = 1;
    let [cx, cy] = game.bricks[0].centre();
    game.balls[0].x = cx;
    game.balls[0].y = cy;
    game.balls[0].vx = 0.0;
    game.balls[0].vy = -0.5;
    game.step(0.02, ArcadeInput::default());
    let sfx = game.take_sfx();
    assert!(sfx.contains(&ArcadeSfx::BrickBreak), "{sfx:?}");
    assert!(sfx.contains(&ArcadeSfx::DoorUnlock), "{sfx:?}");
    assert!(game.take_sfx().is_empty());

    // Portal warp.
    let p0 = game.portals[0].bounds;
    game.balls[0].x = p0[0] + p0[2] * 0.5;
    game.balls[0].y = p0[1] + p0[3] * 0.5;
    game.step(0.01, ArcadeInput::default());
    assert!(game.take_sfx().contains(&ArcadeSfx::PortalWarp));

    // Door breach + wave clear.
    let door = game.doors[0].bounds;
    game.balls[0].x = door[0] + door[2] * 0.5;
    game.balls[0].y = door[1] + door[3] * 0.5;
    game.step(0.01, ArcadeInput::default());
    let breach_sfx = game.take_sfx();
    assert!(
        breach_sfx.contains(&ArcadeSfx::DoorBreach),
        "{breach_sfx:?}"
    );
    assert!(breach_sfx.contains(&ArcadeSfx::WaveClear), "{breach_sfx:?}");

    // Life lost, then restart clears pending events.
    game.balls.drain(1..);
    game.balls[0].stuck = false;
    game.balls[0].y = 1.05;
    game.step(0.02, ArcadeInput::default());
    assert!(game.take_sfx().contains(&ArcadeSfx::LifeLost));
    game.balls[0].stuck = false;
    game.balls[0].y = 1.05;
    game.step(0.02, ArcadeInput::default());
    game.restart();
    assert!(game.take_sfx().is_empty());
}

#[test]
fn a_falling_ball_bounces_on_the_rooms_real_ledges() {
    use super::room::tests::feature;
    let mut kit = build_stage_kit(&demo_project());
    kit.surfaces.clear();
    kit.room_features = vec![
        feature("ledge", [0.3, 0.6, 0.4, 0.01]),
        feature("ledge", [0.1, 0.88, 0.8, 0.01]),
    ];
    let mut game = RoomBreaker::from_stage_kit(&kit);
    assert_eq!(game.ledges.len(), 1, "none down by the paddle");
    let drop_from = |game: &mut RoomBreaker, y: f32, vy: f32| {
        game.balls.truncate(1);
        let b = &mut game.balls[0];
        (b.stuck, b.x, b.y, b.vx, b.vy) = (false, 0.5, y, 0.0, vy);
        for _ in 0..20 {
            game.step(0.01, ArcadeInput::default());
        }
        (game.balls[0].y, game.balls[0].vy)
    };
    let (y, vy) = drop_from(&mut game, 0.55, 0.5);
    assert!(vy < 0.0 && y < 0.6, "back up: {y} {vy}");
    // From below it goes through.
    let (y, _) = drop_from(&mut game, 0.65, -0.5);
    assert!(y < 0.6, "{y}");
    // Three times, then it falls through to the paddle.
    game.balls[0].ledge_hits = LEDGE_HITS;
    let (y, vy) = drop_from(&mut game, 0.55, 0.5);
    assert!(y > 0.6 && vy > 0.0, "{y} {vy}");
    let mut buf = vec![0u8; 320 * 180 * 4];
    game.render_rgba(320, 180, &mut buf);
}

#[test]
fn two_scanned_corners_are_portals_when_no_surface_is_one() {
    use super::room::tests::feature;
    let corner = |x: f32, y: f32| feature("corner", [x, y, 0.004, 0.3]);
    let mut kit = build_stage_kit(&demo_project());
    kit.surfaces.clear();
    kit.room_features = vec![corner(0.05, 0.4), corner(0.1, 0.4), corner(0.95, 0.4)];
    let mut game = RoomBreaker::from_stage_kit(&kit);
    assert_eq!(game.portals.len(), 2);
    let (left, right) = (game.portals[0].centre(), game.portals[1].centre());
    assert!(left[0] < 0.1 && right[0] > 0.9, "the farthest pair");

    let b = &mut game.balls[0];
    (b.stuck, b.x, b.y, b.vx, b.vy) = (false, left[0], left[1], 0.0, 0.1);
    game.step(0.01, ArcadeInput::default());
    assert!(game.balls[0].x > 0.9, "in at one and out at the other");

    // One corner, or two side by side, is no pair.
    kit.room_features.pop();
    assert!(RoomBreaker::from_stage_kit(&kit).portals.is_empty());
    kit.room_features.pop();
    assert!(RoomBreaker::from_stage_kit(&kit).portals.is_empty());
}
