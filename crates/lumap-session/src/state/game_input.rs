//! What steers the built-in game besides the keys of the frame that steps it: input from
//! projector windows, the wall view and buttons, kept for that one step, and a hand or a light
//! the camera sees, placed where it is on the stage.

use super::Editor;
use lumap_core::arcade::ArcadeInput;
use lumap_core::game::stage_point_for_output;
use lumap_core::geom::Vec2;

/// `first` and `second` as one frame's input: a key held in either is held, the stick pushed
/// further wins (on each axis), and the pointer and Player 2's pad are the second's when it has
/// them.
pub(super) fn merged(first: ArcadeInput, second: ArcadeInput) -> ArcadeInput {
    ArcadeInput {
        left: first.left || second.left,
        right: first.right || second.right,
        axis_x: if second.axis_x.abs() > first.axis_x.abs() {
            second.axis_x
        } else {
            first.axis_x
        },
        launch: first.launch || second.launch,
        restart: first.restart || second.restart,
        pointer_x: second.pointer_x.or(first.pointer_x),
        up: first.up || second.up,
        down: first.down || second.down,
        axis_y: if second.axis_y.abs() > first.axis_y.abs() {
            second.axis_y
        } else {
            first.axis_y
        },
        pointer_y: second.pointer_y.or(first.pointer_y),
        player2: second.player2.or(first.player2),
    }
}

impl Editor {
    /// Hands the built-in game input from somewhere other than the frame's one step: a
    /// projector window's keys, the wall view's pointer, a Launch button. It is kept and
    /// played by the next `tick_builtin_game`, so the game is stepped once a frame however
    /// many places have something to say. With no game running it is dropped.
    pub fn queue_game_input(&mut self, input: ArcadeInput) {
        if self.builtin_game_active() {
            let so_far = self.game.queued_input.unwrap_or_default();
            self.game.queued_input = Some(merged(so_far, input));
        }
    }

    /// Where along the stage, 0 to 1, a point `at` in the camera's picture (`cam_size` pixels)
    /// is: what a hand or a light spot steers the paddle to.
    ///
    /// The camera rarely looks square at the wall, and with two projectors it sees both, so
    /// how far across its picture a hand is says little about how far across the stage it is.
    /// A scan knows which projector pixel each camera pixel sees: the point is taken through
    /// every ready scan made with this camera (`vision_cam`, when known) that sees it, each
    /// projector's place on the stage gives an answer, and where projectors overlap the
    /// answers are averaged. With no scan seeing the point, its share of the camera's width is
    /// the best there is; a point that is no point at all is the middle.
    #[must_use]
    pub fn game_pointer_x(&self, at: Vec2, cam_size: (u32, u32), vision_cam: Option<&str>) -> f32 {
        if cam_size.0 == 0 || cam_size.1 == 0 || !at.is_finite() {
            return 0.5;
        }
        let (wide, tall) = (f64::from(cam_size.0), f64::from(cam_size.1));
        let mut on_stage = Vec::new();
        for scan in self.scans.ready() {
            // A scan made through another camera says nothing about what this one sees.
            let own = vision_cam
                .is_none_or(|cam| scan.stats.camera.is_empty() || cam == scan.stats.camera);
            let corr = &scan.corr;
            let in_scan = Vec2::new(
                at.x * f64::from(corr.cam_w) / wide,
                at.y * f64::from(corr.cam_h) / tall,
            );
            if let Some(lit) = corr.sample(in_scan).filter(|_| own) {
                let across = lit.x / f64::from(corr.proj_w.max(1));
                let place = stage_point_for_output(&self.project, &scan.projector, [across, 0.5]);
                on_stage.push(place[0]);
            }
        }
        if on_stage.is_empty() {
            return (at.x / wide).clamp(0.0, 1.0) as f32;
        }
        (on_stage.iter().sum::<f64>() / on_stage.len() as f64) as f32
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::scan::leaning_scan;
    use lumap_core::project::demo_project;
    use std::time::{Duration, Instant};

    #[test]
    fn inputs_of_one_frame_are_played_together() {
        let keys = ArcadeInput {
            left: true,
            axis_x: 0.2,
            pointer_x: Some(0.3),
            ..ArcadeInput::default()
        };
        let pad = ArcadeInput {
            right: true,
            axis_x: -0.7,
            launch: true,
            ..ArcadeInput::default()
        };
        let both = merged(keys, pad);
        assert!(both.left && both.right && both.launch && !both.restart);
        assert!((both.axis_x + 0.7).abs() < 1e-6, "the stick pushed further");
        assert_eq!(both.pointer_x, Some(0.3), "the only pointer there is");
        let other_way = merged(pad, keys);
        assert!((other_way.axis_x + 0.7).abs() < 1e-6);
        let restart = ArcadeInput {
            restart: true,
            pointer_x: Some(0.9),
            ..ArcadeInput::default()
        };
        let later = merged(keys, restart);
        assert!(
            later.restart && later.pointer_x == Some(0.9),
            "the later pointer"
        );
        // Up and down, the stick's other axis, the pointer's height and Player 2's pad too.
        let aim = lumap_core::arcade::PadAim {
            axis_x: 0.5,
            axis_y: -0.5,
            launch: true,
        };
        let walk = ArcadeInput {
            up: true,
            axis_y: 0.3,
            pointer_y: Some(0.2),
            ..ArcadeInput::default()
        };
        let pad2 = ArcadeInput {
            down: true,
            axis_y: -0.8,
            player2: Some(aim),
            ..ArcadeInput::default()
        };
        let both = merged(walk, pad2);
        assert!(both.up && both.down);
        assert!((both.axis_y + 0.8).abs() < 1e-6);
        assert_eq!(both.pointer_y, Some(0.2));
        assert_eq!(both.player2, Some(aim));
        assert!((merged(pad2, walk).axis_y + 0.8).abs() < 1e-6);
        assert_eq!(merged(pad2, walk).player2, Some(aim));
    }

    #[test]
    fn queued_input_waits_for_the_frames_one_step() {
        let mut e = Editor::new(demo_project(), None);
        let launch = ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        };
        // No game: nothing is kept for one that might start later.
        e.queue_game_input(launch);
        e.launch_builtin_game();
        assert!(e.game.queued_input.is_none());

        e.start_builtin_game();
        let steps = |e: &Editor| e.game.arcade.as_ref().unwrap().lock().unwrap().steps();
        assert_eq!((e.game.ticks, steps(&e)), (0, 0));
        // A projector window's key, the wall view's pointer and a button, all in one frame:
        // the game is not stepped by any of them.
        e.queue_game_input(ArcadeInput {
            right: true,
            ..ArcadeInput::default()
        });
        e.queue_game_input(ArcadeInput {
            pointer_x: Some(0.9),
            ..ArcadeInput::default()
        });
        e.launch_builtin_game();
        assert_eq!((e.game.ticks, steps(&e)), (0, 0));
        assert!(e.builtin_game_hud().unwrap().waiting_launch);
        let queued = e.game.queued_input.unwrap();
        assert!(queued.right && queued.launch && queued.pointer_x == Some(0.9));

        // The frame's step plays them all, once.
        let t0 = Instant::now();
        e.tick_builtin_game(t0 + Duration::from_millis(16), ArcadeInput::default());
        assert_eq!((e.game.ticks, steps(&e)), (1, 1));
        assert!(!e.builtin_game_hud().unwrap().waiting_launch);
        assert!(e.game.queued_input.is_none());
        assert!(e.game.last_manual_input.is_some());
        e.tick_builtin_game(t0 + Duration::from_millis(32), ArcadeInput::default());
        assert_eq!((e.game.ticks, steps(&e)), (2, 2));

        // A stopped game keeps nothing, and a new one starts its count again.
        e.launch_builtin_game();
        e.stop_builtin_game();
        assert!(e.game.queued_input.is_none());
        e.start_builtin_game();
        assert_eq!(e.game.ticks, 0);
        assert!(e.builtin_game_hud().unwrap().waiting_launch);
    }

    #[test]
    fn a_hand_the_camera_sees_steers_by_where_it_is_on_the_stage() {
        let mut e = Editor::new(demo_project(), None);
        // Far to the right of the camera's picture. With no scan that is all there is to go by.
        let hand = Vec2::new(140.0, 45.0);
        assert!((e.game_pointer_x(hand, (160, 90), Some("cam")) - 0.875).abs() < 1e-6);
        assert!((e.game_pointer_x(hand, (0, 0), None) - 0.5).abs() < 1e-6);
        let nowhere = Vec2::new(f64::NAN, 45.0);
        assert!((e.game_pointer_x(nowhere, (160, 90), None) - 0.5).abs() < 1e-6);

        // The left projector's scan sees the hand near that projector's right edge, and the
        // left projector is the left half of the stage: just left of the middle.
        e.scans.put(leaning_scan("left"));
        let x = e.game_pointer_x(hand, (160, 90), Some("cam"));
        assert!((x - 0.48).abs() < 0.02, "{x}");
        assert!((e.game_pointer_x(hand, (160, 90), None) - x).abs() < 1e-6);
        // The same hand in a picture twice the size.
        let big = e.game_pointer_x(Vec2::new(280.0, 90.0), (320, 180), Some("cam"));
        assert!((big - x).abs() < 1e-6, "{big}");
        // Through another camera the scan says nothing; nor does it where it saw no light.
        assert!((e.game_pointer_x(hand, (160, 90), Some("desk")) - 0.875).abs() < 1e-6);
        let corner = e.game_pointer_x(Vec2::new(4.0, 4.0), (160, 90), Some("cam"));
        assert!((corner - 0.025).abs() < 1e-6, "{corner}");

        // Seen by two projectors, it is between where each puts it.
        e.scans.put(leaning_scan("right"));
        let both = e.game_pointer_x(hand, (160, 90), Some("cam"));
        assert!((both - (x + 0.25)).abs() < 1e-4, "{both}");
    }
}
