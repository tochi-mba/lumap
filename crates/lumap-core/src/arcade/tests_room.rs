//! Room Breaker on rooms of every shape: low surfaces, leaning ones, wide stages, long frames.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::game::{build_stage_kit, ControllerLocation, StageSurface};
use crate::project::{demo_project, Project};

/// The four corners of the upright box at `(x, y)`, `w` wide and `h` tall.
fn upright(x: f32, y: f32, w: f32, h: f32) -> [[f32; 2]; 4] {
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

/// A stage of `width` by `height` pixels with one surface for each role and corners given.
fn kit(width: u32, height: u32, surfaces: &[(&str, [[f32; 2]; 4])]) -> StageKit {
    let mut kit = build_stage_kit(&demo_project());
    kit.projectors.clear();
    kit.canvas_width = width;
    kit.canvas_height = height;
    kit.surfaces = surfaces
        .iter()
        .map(|(role, corners)| StageSurface {
            id: (*role).to_string(),
            name: (*role).to_string(),
            output_id: "left".to_string(),
            role: (*role).to_string(),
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

/// A game on a `width` by `height` stage with nothing on it but the paddle and a flying ball.
fn empty_game(width: u32, height: u32) -> RoomBreaker {
    let mut game = RoomBreaker::from_stage_kit(&kit(width, height, &[]));
    game.bricks.clear();
    game.balls[0].stuck = false;
    game
}

fn atelier() -> RoomBreaker {
    let text = include_str!("../../../../examples/atelier-room-game.lumap.toml");
    RoomBreaker::from_stage_kit(&build_stage_kit(&Project::from_toml(text).unwrap()))
}

/// A brick 0.2 of the stage wide and 0.006 tall with its top at `y`.
fn thin_brick(y: f32) -> Brick {
    Brick {
        quad: upright(0.4, y, 0.2, 0.006),
        color: [255, 0, 0],
        hp: 1,
        alive: true,
        bank_index: 0,
    }
}

fn place(game: &mut RoomBreaker, at: (f32, f32), speed: (f32, f32)) {
    let ball = &mut game.balls[0];
    (ball.x, ball.y, ball.vx, ball.vy) = (at.0, at.1, speed.0, speed.1);
}

fn render(game: &RoomBreaker, w: u32, h: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    game.render_rgba(w, h, &mut buf);
    buf
}

/// Whether two pictures are the same, without printing megabytes of them when they are not.
fn same(a: &[u8], b: &[u8]) -> bool {
    a == b
}

/// How far inside the convex `quad` (corners clockwise on the wall) the point `p` is:
/// negative when it is outside.
fn inside(quad: &[[f32; 2]; 4], p: [f32; 2]) -> f32 {
    (0..4)
        .map(|i| {
            let (a, b) = (quad[i], quad[(i + 1) % 4]);
            let edge = [b[0] - a[0], b[1] - a[1]];
            (edge[0] * (p[1] - a[1]) - edge[1] * (p[0] - a[0])) / edge[0].hypot(edge[1])
        })
        .fold(f32::MAX, f32::min)
}

#[test]
fn a_room_with_every_surface_down_by_the_paddle_has_bricks_and_does_not_run_away() {
    // The one surface lies in the bottom fifth of the stage, where no brick may be laid.
    let low = kit(1920, 1080, &[("wall", upright(0.2, 0.82, 0.4, 0.15))]);
    let mut game = RoomBreaker::from_stage_kit(&low);
    assert_eq!(game.banks.len(), 2, "the room's surface and the game's own");
    let laid = game.hud().bricks_left;
    assert!(laid > 0);
    assert!(game.bricks.iter().all(|b| b.bank_index == 1));
    for _ in 0..600 {
        game.step(1.0 / 60.0, ArcadeInput::default());
    }
    assert_eq!((game.hud().wave, game.hud().score), (1, 0));
    assert_eq!(game.hud().bricks_left, laid);

    // A wave with no bricks at all is not a wave won.
    let mut bare = game.clone();
    bare.bricks.clear();
    bare.step(1.0 / 60.0, ArcadeInput::default());
    assert_eq!((bare.hud().wave, bare.hud().score), (1, 0));

    // One whose bricks are all broken is, once.
    for b in &mut game.bricks {
        b.alive = false;
    }
    game.step(1.0 / 60.0, ArcadeInput::default());
    assert_eq!((game.hud().wave, game.hud().score), (2, 300));
    assert_eq!(game.hud().bricks_left, laid);
    game.step(1.0 / 60.0, ArcadeInput::default());
    assert_eq!((game.hud().wave, game.hud().score), (2, 300));

    // Starting again lays the same room, not a third bank.
    game.restart();
    assert_eq!(game.banks.len(), 2);
    assert_eq!(game.hud().bricks_left, laid);
}

#[test]
fn a_long_frame_does_not_carry_a_fast_ball_through_a_thin_brick() {
    // In a twentieth of a second the fastest ball flies nearly three of its own radii: moved
    // in one go it would start on one side of this brick and end on the other, touching
    // neither time.
    const { assert!(MAX_BALL_SPEED * MAX_STEP > 0.006 + 2.0 * BALL_RADIUS) };
    for start in [0.001_f32, 0.004, 0.008, 0.012] {
        let mut game = empty_game(1920, 1080);
        game.bricks.push(thin_brick(0.5));
        game.bricks.push(thin_brick(0.1));
        place(
            &mut game,
            (0.5, 0.506 + BALL_RADIUS + start),
            (0.0, -MAX_BALL_SPEED),
        );
        game.step(MAX_STEP, ArcadeInput::default());
        assert!(
            !game.bricks[0].alive && game.bricks[1].alive,
            "from {start} under the brick"
        );
        assert!(game.balls[0].vy > 0.0, "the ball turned back");
        assert!(game.balls[0].y > 0.506, "and stayed on its own side");
    }

    // The same sideways on a stage twice as wide, where a wall is half as thick in stage
    // coordinates.
    let mut game = empty_game(3840, 1080);
    game.bricks.push(Brick {
        quad: upright(0.5, 0.3, 0.002, 0.4),
        ..thin_brick(0.1)
    });
    game.bricks.push(thin_brick(0.1));
    let start = 0.5 - (BALL_RADIUS + 0.004) / game.aspect;
    place(&mut game, (start, 0.5), (MAX_BALL_SPEED, 0.0));
    game.step(MAX_STEP, ArcadeInput::default());
    assert!(!game.bricks[0].alive && game.bricks[1].alive);
    assert!(game.balls[0].vx < 0.0 && game.balls[0].x < 0.5);
}

/// The width and height of the box round every pure white pixel of a picture `w` wide.
fn white_box(buf: &[u8], w: u32) -> (u32, u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (i, px) in buf.chunks_exact(4).enumerate() {
        if px == [255, 255, 255, 255] {
            let (x, y) = (i as u32 % w, i as u32 / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    assert!(x1 >= x0, "no white pixel");
    (x1 - x0 + 1, y1 - y0 + 1)
}

#[test]
fn a_ball_is_round_and_as_fast_across_the_wall_as_up_it_at_16_to_9_and_32_to_9() {
    let mut balls = Vec::new();
    for (width, height) in [(1920_u32, 1080_u32), (3840, 1080)] {
        let mut game = empty_game(width, height);
        let aspect = game.aspect;
        // A square on the wall, a tenth of the stage's height a side, in its middle.
        let square = [[-0.05, -0.05], [0.05, -0.05], [0.05, 0.05], [-0.05, 0.05]]
            .map(|[x, y]: [f32; 2]| [0.5 + x / aspect, 0.5 + y]);
        // The ball meets it as deep from the side as from above, and misses both alike.
        for gap in [0.002_f32, 0.005, 0.015] {
            let reach = 0.05 + gap;
            let side = geom::circle_quad([0.5 - reach / aspect, 0.5], BALL_RADIUS, &square, aspect)
                .unwrap();
            let above =
                geom::circle_quad([0.5, 0.5 - reach], BALL_RADIUS, &square, aspect).unwrap();
            assert!(
                (side.depth - above.depth).abs() < 1e-4,
                "{side:?} {above:?}"
            );
            assert!((side.depth - (BALL_RADIUS - gap)).abs() < 1e-4, "{side:?}");
            assert!(side.normal[0] < -0.99 && above.normal[1] < -0.99);
        }
        let clear = 0.05 + BALL_RADIUS + 0.002;
        let from_side = [0.5 - clear / aspect, 0.5];
        assert!(geom::circle_quad(from_side, BALL_RADIUS, &square, aspect).is_none());
        assert!(geom::circle_quad([0.5, 0.5 - clear], BALL_RADIUS, &square, aspect).is_none());

        // A twentieth of a second at half a stage height a second is a fortieth of a stage
        // height, whichever way the ball flies.
        place(&mut game, (0.5, 0.5), (0.5, 0.0));
        game.step(0.05, ArcadeInput::default());
        let across = (game.balls[0].x - 0.5) * aspect;
        place(&mut game, (0.5, 0.5), (0.0, 0.5));
        game.step(0.05, ArcadeInput::default());
        let down = game.balls[0].y - 0.5;
        assert!(
            (across - 0.025).abs() < 1e-4 && (down - 0.025).abs() < 1e-4,
            "{across} {down}"
        );

        // Drawn at the game's own size it is as wide as it is tall.
        place(&mut game, (0.5, 0.5), (0.0, 0.0));
        game.balls[0].trail_len = 0;
        let (w, h) = game.frame_size();
        let (wide, tall) = white_box(&render(&game, w, h), w);
        assert!(
            wide.abs_diff(tall) <= 1 && wide >= 16,
            "{wide} by {tall} on {w}x{h}"
        );
        balls.push((wide, tall));
    }
    assert_eq!(balls[0], balls[1], "the same ball on both stages");
}

#[test]
fn a_portal_is_a_round_mouth_the_same_size_on_any_stage() {
    for (width, height) in [(1920_u32, 1080_u32), (3840, 1080)] {
        let aspect = width as f32 / height as f32;
        // Two portals, each a square a fifth of the stage's height a side on the wall.
        let square = |cx: f32| upright(cx - 0.1 / aspect, 0.4, 0.2 / aspect, 0.2);
        let room = kit(
            width,
            height,
            &[("portal", square(0.25)), ("portal", square(0.75))],
        );
        let game = RoomBreaker::from_stage_kit(&room);
        assert!((game.mouth(&game.portals[0]) - 0.09).abs() < 1e-4);
        // How far from the first portal's middle a ball is, across and down in stage heights,
        // and whether the portal takes it. The last is inside the portal's box but not its
        // mouth.
        for (dx, dy, taken) in [
            (0.08, 0.0, true),
            (0.0, 0.08, true),
            (0.06, 0.06, true),
            (0.1, 0.0, false),
            (0.0, 0.1, false),
            (0.07, 0.07, false),
        ] {
            let mut game = game.clone();
            game.bricks.clear();
            game.balls[0].stuck = false;
            place(&mut game, (0.25 + dx / aspect, 0.5 + dy), (0.0, 0.0));
            game.step(0.01, ArcadeInput::default());
            assert_eq!(
                game.balls[0].x > 0.5,
                taken,
                "{dx} {dy} on {width}x{height}"
            );
        }
    }
}

#[test]
fn a_lone_portal_sends_the_ball_back_the_way_it_came() {
    let room = kit(1920, 1080, &[("portal", upright(0.4, 0.4, 0.2, 0.2))]);
    let mut game = RoomBreaker::from_stage_kit(&room);
    game.bricks.clear();
    game.balls[0].stuck = false;
    place(&mut game, (0.5, 0.5), (0.0, -0.5));
    game.step(0.01, ArcadeInput::default());
    assert!(game.balls[0].vy > 0.5, "turned round, and a little faster");
    assert!((game.balls[0].x - 0.5).abs() < 1e-6);
    assert_eq!(game.take_rumble(), Some(RumblePulse::PORTAL));
}

#[test]
fn every_brick_lies_inside_its_banks_leaning_quad() {
    let text = include_str!("../../../../examples/atelier-room-game.lumap.toml");
    let leaning = [[0.20, 0.10], [0.62, 0.22], [0.55, 0.60], [0.26, 0.40]];
    for room in [
        build_stage_kit(&Project::from_toml(text).unwrap()),
        build_stage_kit(&demo_project()),
        kit(1920, 1080, &[("wall", leaning)]),
    ] {
        let game = RoomBreaker::from_stage_kit(&room);
        assert!(!game.bricks.is_empty());
        for (n, brick) in game.bricks.iter().enumerate() {
            let bank = &game.banks[brick.bank_index].corners;
            for corner in brick.quad {
                assert!(
                    inside(bank, corner) > 1e-4,
                    "{corner:?} of a brick is outside {bank:?}"
                );
            }
            assert!(inside(&brick.quad, brick.centre()) > 0.0);
            // And clear of every other brick of its bank.
            for other in &game.bricks[n + 1..] {
                if other.bank_index == brick.bank_index {
                    assert!(inside(&other.quad, brick.centre()) < 0.0);
                }
            }
        }
    }
    // The leaning quad's own box reaches well outside it: bricks laid in the box would too.
    let game = RoomBreaker::from_stage_kit(&kit(1920, 1080, &[("wall", leaning)]));
    assert_eq!(game.bricks.len(), 35);
    assert!(inside(&leaning, [0.60, 0.12]) < 0.0 && inside(&leaning, [0.22, 0.58]) < 0.0);
}

#[test]
fn a_trail_is_dropped_by_time_flown_not_by_frames_drawn() {
    // The same 0.09 seconds of flight in ten short frames and in two long ones.
    let mut lengths = Vec::new();
    for (frames, dt) in [(10, 0.009_f32), (2, 0.045)] {
        let mut game = empty_game(1920, 1080);
        place(&mut game, (0.5, 0.8), (0.0, -0.3));
        for _ in 0..frames {
            game.step(dt, ArcadeInput::default());
        }
        let ball = &game.balls[0];
        // The newest point is no more than a sixtieth of a second and one step behind.
        let behind = ball.trail[0].1 - ball.y;
        let step = 0.3 / PHYSICS_HZ + 1e-4;
        assert!(
            behind > 0.0 && behind < 0.3 * TRAIL_EVERY + step,
            "{behind}"
        );
        // Points lie a sixtieth of a second's flight apart, give or take one step.
        for pair in ball.trail[..ball.trail_len].windows(2) {
            let gap = pair[1].1 - pair[0].1;
            assert!((gap - 0.3 * TRAIL_EVERY).abs() <= step, "{gap}");
        }
        lengths.push(ball.trail_len);
    }
    assert_eq!(lengths, [5, 5]);

    // It never grows past six points, and a ball resting on the paddle leaves none.
    let mut game = empty_game(1920, 1080);
    place(&mut game, (0.5, 0.8), (0.0, -0.3));
    let mut resting = RoomBreaker::from_stage_kit(&kit(1920, 1080, &[]));
    for _ in 0..12 {
        game.step(0.02, ArcadeInput::default());
        resting.step(0.02, ArcadeInput::default());
    }
    assert_eq!(game.balls[0].trail_len, 6);
    assert_eq!(resting.balls[0].trail_len, 0);
}

#[test]
fn the_picture_is_asked_for_in_the_stages_own_shape() {
    let size = |w, h| RoomBreaker::from_stage_kit(&kit(w, h, &[])).frame_size();
    assert_eq!(size(1920, 1080), (960, 540));
    assert_eq!(size(3840, 1080), (1920, 540));
    assert_eq!(size(1024, 768), (720, 540));
    assert_eq!(size(1080, 1080), (540, 540));
    assert_eq!(size(1366, 768), (960, 540));
    // Always an even width, and never too narrow or too wide to draw.
    assert_eq!(size(1250, 1000), (674, 540));
    assert_eq!(size(100, 1000), (270, 540));
    assert_eq!(size(30000, 1000), (2160, 540));
    assert_eq!(size(0, 0), (540, 540));
    let demo = RoomBreaker::from_stage_kit(&build_stage_kit(&demo_project()));
    assert_eq!(
        demo.frame_size(),
        (1920, 540),
        "two projectors side by side"
    );
}

#[test]
fn a_game_given_one_surface_to_itself_has_that_surfaces_shape() {
    // The whole picture goes onto the one surface, whatever the shape of the stage it is on.
    let whole = upright(0.0, 0.0, 1.0, 1.0);
    let mut alone = kit(3840, 1080, &[("bank", whole)]);
    alone.surfaces[0].aspect_ratio = 4.0 / 3.0;
    let game = RoomBreaker::from_stage_kit(&alone);
    assert_eq!(game.frame_size(), (720, 540));
    assert!((game.aspect - 4.0 / 3.0).abs() < 1e-6);
    // It is too large to be a bank of its own bricks, so the game lays its own.
    assert!(!game.bricks.is_empty());

    // A surface whose shape is not known leaves the stage's.
    for broken in [0.0, -2.0, f32::NAN, f32::INFINITY] {
        alone.surfaces[0].aspect_ratio = broken;
        assert_eq!(
            RoomBreaker::from_stage_kit(&alone).frame_size(),
            (1920, 540)
        );
    }
    // A surface that is only part of the stage, or one of several, is laid on the stage.
    alone.surfaces[0].aspect_ratio = 4.0 / 3.0;
    let part = kit(3840, 1080, &[("bank", upright(0.0, 0.0, 0.5, 1.0))]);
    assert_eq!(RoomBreaker::from_stage_kit(&part).frame_size(), (1920, 540));
    let two = kit(3840, 1080, &[("bank", whole), ("portal", whole)]);
    assert_eq!(RoomBreaker::from_stage_kit(&two).frame_size(), (1920, 540));

    // The demo's leaning wall played alone: about as wide for its height as the wall is.
    let mut project = demo_project();
    project.game.surface_id = Some("wall-left".into());
    let kit = build_stage_kit(&project);
    let on_wall = RoomBreaker::from_stage_kit(&kit);
    assert!((on_wall.aspect - kit.surfaces[0].aspect_ratio).abs() < 1e-6);
    assert!(
        on_wall.aspect > 1.5 && on_wall.aspect < 2.2,
        "{}",
        on_wall.aspect
    );
}

#[test]
fn a_step_is_counted_and_a_broken_length_of_time_plays_none() {
    let mut game = empty_game(1920, 1080);
    assert_eq!(game.steps(), 0);
    let before = (game.balls[0].x, game.balls[0].y);
    game.step(f32::NAN, ArcadeInput::default());
    game.step(-1.0, ArcadeInput::default());
    assert_eq!(game.steps(), 2);
    assert_eq!((game.balls[0].x, game.balls[0].y), before);
    assert_eq!(game.clock, 0.0);
    // A frame longer than a twentieth of a second plays a twentieth.
    game.step(5.0, ArcadeInput::default());
    assert!((game.clock - MAX_STEP).abs() < 1e-6);
    assert_eq!(game.steps(), 3);
    // What is drawn may change with a step and with a new game, and with nothing else.
    assert_eq!(game.revision(), 3);
    game.restart();
    assert_eq!((game.steps(), game.revision()), (3, 4));
    let _ = (game.hud(), game.frame_size(), game.home_x());
    assert_eq!(game.revision(), 4);
}

#[test]
fn the_game_is_laid_out_in_front_of_where_the_controller_was_found() {
    let found = |x: f64, confidence: f64| {
        let mut room = kit(1920, 1080, &[]);
        room.controller_location = Some(ControllerLocation {
            camera_pos: [0.5, 0.5],
            projector: None,
            projector_pos: None,
            stage_pos: [x, 0.8],
            surface_id: None,
            confidence,
            by_hand: false,
        });
        RoomBreaker::from_stage_kit(&room)
    };
    let mut left = found(0.25, 0.9);
    assert!((left.home_x() - 0.25).abs() < 1e-6);
    assert!((left.paddle_x - 0.25).abs() < 1e-6 && (left.balls[0].x - 0.25).abs() < 1e-6);
    // Steered away, a new game starts back in front of the player.
    for _ in 0..20 {
        let right = ArcadeInput {
            right: true,
            ..ArcadeInput::default()
        };
        left.step(0.05, right);
    }
    assert!(left.paddle_x > 0.6);
    left.restart();
    assert!((left.paddle_x - 0.25).abs() < 1e-6 && (left.balls[0].x - 0.25).abs() < 1e-6);

    // An unsure or broken find is no find, and one off the stage is brought onto it.
    assert!((found(0.25, 0.1).home_x() - 0.5).abs() < 1e-6);
    assert!((found(f64::NAN, 0.9).home_x() - 0.5).abs() < 1e-6);
    assert!((found(-3.0, 0.9).home_x() - 0.09).abs() < 1e-6);
    assert!((found(3.0, 0.9).home_x() - 0.91).abs() < 1e-6);
    let nobody = RoomBreaker::from_stage_kit(&kit(1920, 1080, &[]));
    assert!((nobody.home_x() - 0.5).abs() < 1e-6);

    // The score is written in front of the player too: where across the top of the picture
    // its letters lie, 0 to 1.
    let score_middle = |game: &RoomBreaker| {
        let (w, h) = game.frame_size();
        let buf = render(game, w, h);
        let top = (w * h / 8) as usize;
        let xs: Vec<u32> = buf
            .chunks_exact(4)
            .take(top)
            .enumerate()
            .filter(|(_, px)| *px == [236, 240, 245, 255])
            .map(|(i, _)| i as u32 % w)
            .collect();
        assert!(!xs.is_empty(), "no score drawn");
        xs.iter().sum::<u32>() as f32 / xs.len() as f32 / w as f32
    };
    let (at_left, at_right) = (
        score_middle(&found(0.25, 0.9)),
        score_middle(&found(0.75, 0.9)),
    );
    assert!(at_left < 0.45 && at_right > 0.55, "{at_left} {at_right}");
    assert!((score_middle(&nobody) - 0.5).abs() < 0.05);
}

fn drop_capsule(game: &mut RoomBreaker, kind: PowerKind, x: f32) {
    game.capsules.push(PowerCapsule {
        x,
        y: PADDLE_Y - 0.03,
        vy: 0.32,
        kind,
    });
}

#[test]
fn what_the_paddle_catches_widens_it_adds_a_ball_or_slows_the_balls() {
    let mut game = empty_game(1920, 1080);
    place(&mut game, (0.5, 0.3), (0.3, -0.4));

    drop_capsule(&mut game, PowerKind::Wide, 0.5);
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.paddle_w, WIDE_PADDLE_W);
    assert_eq!(game.hud().score, 75);
    assert_eq!(game.take_sfx(), vec![ArcadeSfx::PowerUp]);
    assert!(game.capsules.is_empty());

    // Another ball, flying the other way across, up to four of them.
    drop_capsule(&mut game, PowerKind::Multi, 0.5);
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.balls.len(), 2);
    assert!((game.balls[1].vx + game.balls[0].vx).abs() < 1e-6 && game.balls[1].vy < 0.0);
    for _ in 0..4 {
        drop_capsule(&mut game, PowerKind::Multi, 0.5);
        game.step(0.01, ArcadeInput::default());
    }
    assert_eq!(game.balls.len(), MAX_BALLS);

    let before: Vec<f32> = game.balls.iter().map(|b| b.vx.hypot(b.vy)).collect();
    drop_capsule(&mut game, PowerKind::Slow, 0.5);
    game.step(0.01, ArcadeInput::default());
    for (ball, was) in game.balls.iter().zip(before) {
        assert!((ball.vx.hypot(ball.vy) - 0.78 * was).abs() < 1e-5);
    }
    assert_eq!(game.hud().score, 75 * 7);

    // One that falls beside the paddle is gone and worth nothing.
    drop_capsule(&mut game, PowerKind::Wide, 0.05);
    for _ in 0..10 {
        game.step(0.05, ArcadeInput::default());
    }
    assert!(game.capsules.is_empty());
    assert_eq!(game.hud().score, 75 * 7);

    // The wide paddle runs out.
    game.wide_timer = 0.02;
    game.step(0.05, ArcadeInput::default());
    assert_eq!(game.paddle_w, BASE_PADDLE_W);
}

#[test]
fn an_armoured_brick_takes_two_hits_and_every_fifth_brick_drops_a_capsule() {
    let room = kit(1920, 1080, &[("wall", upright(0.3, 0.2, 0.4, 0.2))]);
    let mut game = RoomBreaker::from_stage_kit(&room);
    game.wave = 2;
    game.populate_bricks();
    assert_eq!(game.bricks.len(), 28, "seven columns in four rows");
    assert!(game.bricks[..7].iter().all(|b| b.hp == 2), "the top row");
    assert!(game.bricks[7..].iter().all(|b| b.hp == 1));
    game.bricks_broken_total = 4;
    game.balls[0].stuck = false;
    // Down onto the top-left brick from just above it.
    let hit = |game: &mut RoomBreaker| {
        let top = geom::bounds(&game.bricks[0].quad);
        place(
            game,
            (top[0] + top[2] * 0.5, top[1] - BALL_RADIUS * 0.5),
            (0.0, 0.5),
        );
        game.step(1.0 / 120.0, ArcadeInput::default());
    };
    hit(&mut game);
    assert!(game.bricks[0].alive && game.bricks[0].hp == 1);
    assert_eq!(game.hud().score, 20);
    assert_eq!(game.take_sfx(), vec![ArcadeSfx::PaddleBounce]);
    assert_eq!(game.take_rumble(), Some(RumblePulse::TAP));
    assert!(game.capsules.is_empty());

    hit(&mut game);
    assert!(!game.bricks[0].alive);
    assert_eq!(game.hud().score, 70);
    assert_eq!(game.take_sfx(), vec![ArcadeSfx::BrickBreak]);
    assert_eq!(game.capsules.len(), 1, "the fifth brick broken");
    assert_eq!(game.capsules[0].kind, PowerKind::Multi);
}

#[test]
fn the_walls_the_ceiling_and_the_paddle_turn_a_ball_back() {
    let mut game = empty_game(3840, 1080);
    let reach = BALL_RADIUS / game.aspect;
    // The ball is round at the side walls too: it turns a radius from them on the wall, which
    // is less of the stage's width the wider the stage.
    assert!(reach < BALL_RADIUS / 3.0);
    let fly = |game: &mut RoomBreaker, at: (f32, f32), speed: (f32, f32)| {
        place(game, at, speed);
        game.step(0.02, ArcadeInput::default());
        let ball = &game.balls[0];
        (ball.x, ball.y, ball.vx, ball.vy)
    };
    let (x, _, vx, _) = fly(&mut game, (reach + 0.001, 0.5), (-0.6, 0.0));
    assert!(vx > 0.0 && x >= reach, "off the left wall");
    let (x, _, vx, _) = fly(&mut game, (1.0 - reach - 0.001, 0.5), (0.6, 0.0));
    assert!(vx < 0.0 && x <= 1.0 - reach, "off the right wall");
    let (_, y, _, vy) = fly(&mut game, (0.5, BALL_RADIUS + CEILING + 0.002), (0.0, -0.6));
    assert!(vy > 0.0 && y >= BALL_RADIUS + CEILING, "off the ceiling");
    assert!(game.take_sfx().is_empty() && game.take_rumble().is_none());

    // Off the paddle it goes up again, and to the side it landed on.
    let above = PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS - 0.002;
    let (_, y, vx, vy) = fly(&mut game, (0.55, above), (0.0, 0.6));
    assert!(vy < 0.0 && vx > 0.0 && y < above, "{vx} {vy} {y}");
    assert_eq!(game.take_sfx(), vec![ArcadeSfx::PaddleBounce]);
    assert_eq!(game.take_rumble(), Some(RumblePulse::TAP));
    let (_, _, vx, vy) = fly(&mut game, (0.45, above), (0.0, 0.6));
    assert!(vy < 0.0 && vx < 0.0);
    // Beside the paddle it falls on.
    let (_, _, _, vy) = fly(&mut game, (0.7, above), (0.0, 0.6));
    assert!(vy > 0.0);
}

#[test]
fn a_pointer_draws_the_paddle_no_faster_than_it_may_go_and_keys_win() {
    let mut game = RoomBreaker::from_stage_kit(&kit(1920, 1080, &[]));
    let point = |x: f32, left: bool| ArcadeInput {
        left,
        pointer_x: Some(x),
        ..ArcadeInput::default()
    };
    game.step(0.05, point(0.9, false));
    assert!((game.paddle_x - 0.62).abs() < 1e-5);
    game.step(0.05, point(0.63, false));
    assert!((game.paddle_x - 0.63).abs() < 1e-5);
    // The ball waiting on the paddle goes with it.
    assert!((game.balls[0].x - 0.63).abs() < 1e-5);
    game.step(0.05, point(0.9, true));
    assert!(game.paddle_x < 0.63);
}

#[test]
fn a_locked_door_turns_the_ball_away_and_an_open_one_takes_it() {
    let room = kit(
        1920,
        1080,
        &[
            ("door", upright(0.4, 0.3, 0.2, 0.3)),
            ("wall", upright(0.1, 0.1, 0.2, 0.1)),
        ],
    );
    let mut game = RoomBreaker::from_stage_kit(&room);
    assert_eq!((game.doors.len(), game.banks.len()), (1, 1));
    game.balls[0].stuck = false;
    // Up at the door's lower edge.
    let under = (0.5, 0.6 + BALL_RADIUS + 0.002);
    place(&mut game, under, (0.0, -0.6));
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.hud().wave, 1);
    assert!(!game.hud().door_unlocked);
    assert!(game.balls[0].vy > 0.0 && game.balls[0].y > 0.6 + BALL_RADIUS);
    assert_eq!(game.take_rumble(), Some(RumblePulse::LOCKED_DOOR));
    assert!(game.doors[0].flash > 0.9);

    for b in &mut game.bricks {
        b.alive = false;
    }
    assert!(game.hud().door_unlocked);
    place(&mut game, under, (0.0, -0.6));
    game.step(0.01, ArcadeInput::default());
    assert_eq!(game.hud().wave, 2);
    assert_eq!(game.balls.len(), 2, "a second ball for the new wave");
    assert_eq!(game.take_rumble(), Some(RumblePulse::DOOR_BREACH));
    assert!(game.hud().bricks_left > 0, "and its bricks");
}

#[test]
fn the_picture_has_soft_edges_a_glow_and_a_score_sized_to_it() {
    let mut game = empty_game(1920, 1080);
    place(&mut game, (0.5, 0.5), (0.0, 0.0));
    let (w, h) = game.frame_size();
    let big = render(&game, w, h);
    let px = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [big[i], big[i + 1], big[i + 2]]
    };
    assert_eq!(px(480, 270), [255, 255, 255], "the ball's middle");
    // Its rim is neither on nor off, and light falls away round it into black.
    let rim = px(490, 270);
    assert!((60..=240).contains(&rim[2]), "{rim:?}");
    let near = px(500, 270);
    assert!((1..=80).contains(&near[0]) && near[0] > near[2], "{near:?}");
    assert_eq!(px(560, 270), [0, 0, 0]);
    assert_eq!(px(0, 0), [0, 0, 0], "unlit stays black");
    assert!(big.chunks_exact(4).all(|p| p[3] == 255));

    // The score is 30 pixels tall on this picture and 10 on one a third the height.
    let score_rows = |buf: &[u8], w: u32| {
        let rows: std::collections::BTreeSet<u32> = buf
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, p)| *p == [236, 240, 245, 255])
            .map(|(i, _)| i as u32 / w)
            .collect();
        rows.len()
    };
    let small = render(&game, 320, 180);
    // The HUD font's strokes are round-ended, so its rows are a little over 7 cells tall.
    assert_eq!((score_rows(&big, w), score_rows(&small, 320)), (33, 12));

    // Too small to hold the score, too short a buffer, no size at all: nothing breaks.
    let tiny = render(&game, 48, 27);
    assert!(tiny.chunks_exact(4).all(|p| p[3] == 255));
    let mut short = vec![7u8; 16];
    game.render_rgba(960, 540, &mut short);
    assert!(short.iter().all(|&b| b == 7));
    let mut one = [9u8; 4];
    game.render_rgba(0, 0, &mut one);
    assert_eq!(one[3], 255);
}

#[test]
fn every_state_of_the_room_is_drawn_and_looks_different() {
    let mut game = atelier();
    let (w, h) = game.frame_size();
    assert_eq!((w, h), (960, 540));
    let waiting = render(&game, w, h);

    // Playing: an armoured brick, a capsule of each kind, sparks, a wide paddle, a ball with
    // a trail, and a portal and a bank just hit.
    game.bricks[0].hp = 2;
    for (n, kind) in [PowerKind::Wide, PowerKind::Multi, PowerKind::Slow]
        .into_iter()
        .enumerate()
    {
        game.capsules.push(PowerCapsule {
            x: 0.3 + 0.1 * n as f32,
            y: 0.6,
            vy: 0.0,
            kind,
        });
    }
    game.spawn_sparks(0.7, 0.2, [255, 0, 0], 8);
    game.wide_timer = 1.0;
    game.portals[0].flash = 1.0;
    game.banks[0].flash = 1.0;
    let ball = &mut game.balls[0];
    ball.stuck = false;
    (ball.x, ball.y) = (0.75, 0.6);
    ball.trail[0] = (0.74, 0.62);
    ball.trail[1] = (0.73, 0.64);
    ball.trail_len = 2;
    let playing = render(&game, w, h);

    for b in &mut game.bricks {
        b.alive = false;
    }
    let open = render(&game, w, h);
    game.game_over = true;
    let over = render(&game, w, h);

    let pictures = [&waiting, &playing, &open, &over];
    for (i, a) in pictures.iter().enumerate() {
        assert_eq!(&a[0..4], &[0, 0, 0, 255], "unlit stays black");
        assert!(a.chunks_exact(4).all(|p| p[3] == 255));
        for b in &pictures[i + 1..] {
            assert!(!same(a, b), "two states drawn alike");
        }
    }
    // The open door and its message are gold where the locked one was grey.
    let gold = |buf: &[u8]| {
        buf.chunks_exact(4)
            .filter(|p| p[0] > 240 && p[1] > 190 && p[2] < 150)
            .count()
    };
    assert!(gold(&open) > gold(&playing) + 200);
}

#[test]
fn a_surfaces_own_art_is_drawn_inside_its_quad_and_nowhere_else() {
    // A bank, a portal and a door, all leaning, each just hit.
    let bank = [[0.10, 0.12], [0.42, 0.20], [0.38, 0.52], [0.14, 0.40]];
    let portal = [[0.50, 0.15], [0.66, 0.22], [0.64, 0.50], [0.52, 0.42]];
    let door = [[0.72, 0.14], [0.92, 0.20], [0.88, 0.58], [0.74, 0.50]];
    let room = kit(
        1920,
        1080,
        &[("wall", bank), ("portal", portal), ("door", door)],
    );
    let mut game = RoomBreaker::from_stage_kit(&room);
    game.banks[0].flash = 1.0;
    game.portals[0].flash = 1.0;
    let (w, h) = game.frame_size();
    let quads = [bank, portal, door].map(|q| q.map(|[x, y]| [x * w as f32, y * h as f32]));
    // With the door locked behind its bricks, then open with them all broken.
    for open in [false, true] {
        for b in &mut game.bricks {
            b.alive = !open;
        }
        let buf = render(&game, w, h);
        let mut lit = [0_usize; 3];
        // Between the score and the paddle's message nothing but the surfaces is lit.
        for y in 70..400 {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                if buf[i..i + 3] == [0, 0, 0] {
                    continue;
                }
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let depths = quads.map(|q| inside(&q, p));
                assert!(
                    depths.iter().any(|&d| d > -1.0),
                    "lit at {x},{y}, outside every surface by {depths:?}"
                );
                for (n, d) in depths.into_iter().enumerate() {
                    lit[n] += usize::from(d > 0.0);
                }
            }
        }
        assert!(lit.iter().all(|&n| n > 50), "{lit:?} with open {open}");
    }
}

#[test]
fn a_surface_folded_over_itself_is_drawn_as_it_lies() {
    // A bow-tie has no inside to keep its art to.
    let bow = [[0.2, 0.2], [0.6, 0.5], [0.6, 0.2], [0.2, 0.5]];
    let game = RoomBreaker::from_stage_kit(&kit(1920, 1080, &[("wall", bow)]));
    let (w, h) = game.frame_size();
    let buf = render(&game, w, h);
    // Its two long sides cross in the middle of the bow, where their line is lit.
    let i = ((189 * w + 384) * 4) as usize;
    assert!(
        buf[i..i + 3].iter().any(|&c| c > 60),
        "{:?}",
        &buf[i..i + 4]
    );
}

#[test]
fn a_game_waiting_for_its_first_ball_holds_still() {
    let mut game = RoomBreaker::from_stage_kit(&build_stage_kit(&demo_project()));
    let (w, h) = game.frame_size();
    let before = render(&game, w, h);
    for _ in 0..30 {
        game.step(1.0 / 60.0, ArcadeInput::default());
    }
    assert!(same(&before, &render(&game, w, h)), "the picture moved");
    assert_eq!(game.steps(), 30);
}
