//! Room Breaker's difficulties: Chill is slow, wide and forgiving, Normal plays as it always
//! did, and the landing line tells the truth.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::tuning::landing_x;
use super::*;
use crate::game::build_stage_kit;
use crate::project::demo_project;

/// The demo room's game at `d`, with no bricks so nothing but the walls and the paddle is in
/// a ball's way.
fn bare(d: Difficulty) -> RoomBreaker {
    let mut game =
        RoomBreaker::from_stage_kit(&build_stage_kit(&demo_project())).with_difficulty(d);
    game.bricks.clear();
    game.portals.clear();
    game.doors.clear();
    game
}

fn speed(b: &Ball) -> f32 {
    b.vx.hypot(b.vy)
}

#[test]
fn a_new_game_is_normal_and_a_difficulty_sets_its_numbers() {
    let kit = build_stage_kit(&demo_project());
    let normal = RoomBreaker::from_stage_kit(&kit);
    assert_eq!(normal.difficulty(), Difficulty::Normal);
    assert_eq!(normal.paddle_w, BASE_PADDLE_W);
    assert_eq!(normal.lives, 3);
    assert_eq!(normal.balls[0].vy, -BASE_BALL_SPEED);

    let chill = RoomBreaker::from_stage_kit(&kit).with_difficulty(Difficulty::Chill);
    assert_eq!(chill.difficulty(), Difficulty::Chill);
    assert_eq!(chill.paddle_w, WIDE_PADDLE_W);
    assert_eq!(chill.hud().lives, 5);
    assert!(chill.balls[0].vy.abs() < 0.4);
    assert!(chill.hud().waiting_launch);

    let arcade = RoomBreaker::from_stage_kit(&kit).with_difficulty(Difficulty::Arcade);
    assert!(arcade.paddle_w < BASE_PADDLE_W);
    assert!(arcade.balls[0].vy.abs() > BASE_BALL_SPEED);

    // Changing it starts again at wave 1; the same one changes nothing.
    let mut game = RoomBreaker::from_stage_kit(&kit);
    game.score = 900;
    game.set_difficulty(Difficulty::Normal);
    assert_eq!(game.score, 900);
    game.set_difficulty(Difficulty::Chill);
    assert_eq!(game.score, 0);
    assert_eq!(game.lives, 5);
    game.restart();
    assert_eq!(game.lives, 5, "a restart keeps the difficulty's lives");
}

#[test]
fn chill_never_flies_faster_than_its_cap() {
    let cap = Difficulty::Chill.tuning().max_speed;
    assert!(cap < MAX_BALL_SPEED);
    // A late wave launches at the cap, not past it.
    let mut game = bare(Difficulty::Chill);
    game.wave = 40;
    game.step(
        0.01,
        ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        },
    );
    assert!(
        speed(&game.balls[0]) <= cap + 1e-4,
        "{}",
        speed(&game.balls[0])
    );

    // Whatever sends a ball off too fast (a door's second ball, a copied multiball), it flies
    // no faster than the cap from its next step on, and keeps to it across many bounces.
    let mut game = bare(Difficulty::Chill);
    game.balls[0].stuck = false;
    game.balls[0].x = 0.5;
    game.balls[0].y = 0.5;
    game.balls[0].vx = 1.4;
    game.balls[0].vy = -1.1;
    for _ in 0..600 {
        game.step(1.0 / 60.0, ArcadeInput::default());
        for b in game.balls.iter().filter(|b| !b.stuck) {
            assert!(speed(b) <= cap + 1e-4, "{}", speed(b));
        }
        if game.balls.iter().all(|b| b.stuck) {
            break;
        }
    }

    // Normal keeps its own numbers: no cap on a ball sent off fast.
    let mut normal = bare(Difficulty::Normal);
    normal.balls[0].stuck = false;
    normal.balls[0].x = 0.5;
    normal.balls[0].y = 0.5;
    normal.balls[0].vx = 1.4;
    normal.balls[0].vy = -1.1;
    normal.step(1.0 / 120.0, ArcadeInput::default());
    assert!(speed(&normal.balls[0]) > MAX_BALL_SPEED);
}

#[test]
fn the_landing_line_is_where_the_ball_crosses_the_paddle_row() {
    let row = PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS;
    // Straight down-and-right, then one that bounces off the right wall on the way.
    for (x, vx) in [(0.3_f32, 0.3_f32), (0.85, 0.6), (0.2, -0.5)] {
        let mut game = bare(Difficulty::Chill);
        // Keep the paddle out of the way so the ball is not sent back before the row.
        let b = &mut game.balls[0];
        b.stuck = false;
        b.x = x;
        b.y = 0.5;
        b.vx = vx;
        b.vy = 0.35;
        let predicted = landing_x(x, 0.5, vx, 0.35, game.aspect).unwrap();
        assert!((BALL_RADIUS / game.aspect..=1.0).contains(&predicted));
        let mut crossed = None;
        for _ in 0..400 {
            game.step(1.0 / 120.0, ArcadeInput::default());
            let Some(b) = game.balls.first() else { break };
            if b.y >= row - 1e-4 || b.vy < 0.0 {
                crossed = Some(b.x);
                break;
            }
        }
        let crossed = crossed.unwrap();
        assert!(
            (crossed - predicted).abs() < 0.012,
            "from {x} at {vx}: predicted {predicted}, crossed {crossed}"
        );
    }
    // Nothing while the ball climbs or once it is past the row.
    assert_eq!(landing_x(0.5, 0.5, 0.2, -0.3, 1.78), None);
    assert_eq!(landing_x(0.5, 0.95, 0.2, 0.3, 1.78), None);
    assert_eq!(landing_x(f32::NAN, 0.5, 0.2, 0.3, 1.78), None);
    // A broken picture shape is read as square.
    assert!(landing_x(0.5, 0.5, 0.0, 0.3, f32::NAN).is_some_and(|x| (x - 0.5).abs() < 1e-6));
}

#[test]
fn chill_draws_the_landing_line_and_normal_does_not() {
    let draw = |d: Difficulty| {
        let mut game = bare(d);
        let b = &mut game.balls[0];
        b.stuck = false;
        b.x = 0.3;
        b.y = 0.4;
        b.vx = 0.2;
        b.vy = 0.35;
        b.trail_len = 0;
        game.particles.clear();
        let (w, h) = game.frame_size();
        let mut buf = vec![0u8; (w * h * 4) as usize];
        game.render_rgba(w, h, &mut buf);
        buf
    };
    // The same scene drawn at both: the paddles differ in width, so compare a band of rows
    // between the ball and the paddle, where only the landing line can be.
    let chill = draw(Difficulty::Chill);
    let normal = draw(Difficulty::Normal);
    let game = bare(Difficulty::Chill);
    let (w, h) = game.frame_size();
    let lit = |buf: &[u8]| {
        let (y0, y1) = ((0.55 * h as f32) as u32, (0.8 * h as f32) as u32);
        (y0..y1)
            .flat_map(|y| (0..w).map(move |x| ((y * w + x) * 4) as usize))
            .filter(|&i| buf[i] > 20 || buf[i + 1] > 20 || buf[i + 2] > 20)
            .count()
    };
    assert!(
        lit(&chill) > lit(&normal) + 20,
        "{} vs {}",
        lit(&chill),
        lit(&normal)
    );
}

#[test]
fn an_eased_stick_gathers_speed_and_stops_when_let_go() {
    let mut chill = bare(Difficulty::Chill);
    let mut normal = bare(Difficulty::Normal);
    let full = ArcadeInput {
        axis_x: 1.0,
        ..ArcadeInput::default()
    };
    let (c0, n0) = (chill.paddle_x, normal.paddle_x);
    chill.step(0.02, full);
    normal.step(0.02, full);
    // The first step of a full push moves a Chill paddle less than Normal's jump...
    assert!(chill.paddle_x > c0);
    assert!(chill.paddle_x - c0 < normal.paddle_x - n0);
    // ...then it gathers speed.
    let first = chill.paddle_x - c0;
    let before = chill.paddle_x;
    chill.step(0.02, full);
    let second = chill.paddle_x - before;
    assert!(second > first, "{first} then {second}");
    assert!(chill.stick_vel > 0.0);
    // A light push is fine control: far slower than a full one.
    let mut light = bare(Difficulty::Chill);
    let l0 = light.paddle_x;
    for _ in 0..20 {
        light.step(
            0.02,
            ArcadeInput {
                axis_x: 0.2,
                ..ArcadeInput::default()
            },
        );
    }
    assert!(light.paddle_x - l0 < 0.05, "{}", light.paddle_x - l0);
    // Let go and it stops where it is.
    let held = chill.paddle_x;
    chill.step(0.02, ArcadeInput::default());
    assert_eq!(chill.paddle_x, held);
    assert_eq!(chill.stick_vel, 0.0);
}

#[test]
fn difficulty_names_and_numbers() {
    for d in Difficulty::ALL {
        assert_eq!(Difficulty::parse(d.name()), Some(d));
        assert_eq!(Difficulty::parse(&d.index().to_string()), Some(d));
        assert_eq!(Difficulty::from_number(f64::from(d.index())), Some(d));
        assert!(!d.label().is_empty());
    }
    assert_eq!(Difficulty::parse(" ARCADE "), Some(Difficulty::Arcade));
    assert_eq!(Difficulty::parse("hard"), None);
    assert_eq!(Difficulty::from_number(7.0), Some(Difficulty::Arcade));
    assert_eq!(Difficulty::from_number(-1.0), Some(Difficulty::Chill));
    assert_eq!(Difficulty::from_number(f64::NAN), None);
    assert!(Difficulty::default().is_default());
    assert!(!Difficulty::Normal.is_default());
}
