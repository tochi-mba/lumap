//! What steers the built-in game besides the keys of the frame that steps it: input from
//! projector windows, the wall view and buttons, kept for that one step, and a hand or a light
//! the camera sees, placed where it is on the stage.

use super::Editor;
use lumap_core::arcade::ArcadeInput;
use lumap_core::game::stage_point_for_output;
use lumap_core::geom::Vec2;
use std::time::{Duration, Instant};

/// A camera later than this is too late for a game of reflexes.
const CAMERA_LATE: Duration = Duration::from_millis(400);
/// How long the phone's last word holds: it repeats it while a button is held.
const PHONE_HOLDS: Duration = Duration::from_millis(600);
/// How long a place the camera saw a hand or a light at holds.
const SEEN_HOLDS: Duration = Duration::from_secs(1);
/// A hand or a light that moves less than this much of the stage is still.
const CAMERA_STILL: f32 = 0.015;
/// A light plays once it has moved this much of the stage: a lamp in the room never does.
const LIGHT_JOINS: f32 = 0.08;
/// How long after a key, a stick or the phone a camera's pointer is left out.
const CAMERA_WAITS: Duration = Duration::from_secs(4);

/// How the phone steers up and down.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PhoneHeight {
    /// Its stick, `-1.0..=1.0`, positive up.
    pub steer: f32,
    /// Its pointer, 0 to 1 down the stage.
    pub pointer: Option<f32>,
    /// When it stops counting.
    pub until: Option<Instant>,
}

/// The light the camera sees while a game runs.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum SeenLight {
    /// None yet.
    #[default]
    None,
    /// One that has been where it was first seen ever since.
    Still([f32; 2]),
    /// One that has moved: somebody holds it.
    Held,
}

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
        more: std::array::from_fn(|p| second.more[p].or(first.more[p])),
        beat: second.beat.or(first.beat),
        held: second.held,
        quiet: first.quiet || second.quiet,
    }
}

/// Keyboard and primary pad share a seat until two people steer together.
#[derive(Debug, Default)]
pub(super) struct SharedControl {
    last: Option<(bool, Instant)>,
    keyboard_first: Option<bool>,
}

impl SharedControl {
    fn route(&mut self, now: Instant, keys: ArcadeInput, pad: ArcadeInput) -> ArcadeInput {
        let active = |i: &ArcadeInput| {
            i.left
                || i.right
                || i.up
                || i.down
                || i.launch
                || i.axis_x.abs() > 0.1
                || i.axis_y.abs() > 0.1
        };
        let (k, p) = (active(&keys), active(&pad));
        if self.keyboard_first.is_none() && (k || p) {
            if let Some((keyboard, at)) = self.last {
                let other = if keyboard { p } else { k };
                if other && now.saturating_duration_since(at) <= Duration::from_millis(180) {
                    self.keyboard_first = Some(keyboard);
                }
            }
            if k && p {
                self.keyboard_first.get_or_insert(true);
            }
            self.last = Some((k, now));
        }
        let Some(first) = self.keyboard_first else {
            return merged(keys, pad);
        };
        let (mut one, two) = if first { (keys, pad) } else { (pad, keys) };
        let axis = |positive: bool, negative: bool, stick: f32| {
            if positive || negative {
                f32::from(u8::from(positive)) - f32::from(u8::from(negative))
            } else {
                stick.clamp(-1.0, 1.0)
            }
        };
        one.player2 = Some(lumap_core::arcade::PadAim {
            axis_x: axis(two.right, two.left, two.axis_x),
            axis_y: axis(two.up, two.down, two.axis_y),
            launch: two.launch,
        });
        one.restart |= two.restart;
        one
    }
}

impl Editor {
    /// Combine local controls without letting the second player move the first player's cursor.
    pub fn local_game_input(
        &mut self,
        now: Instant,
        keys: ArcadeInput,
        pad: ArcadeInput,
    ) -> ArcadeInput {
        if self.most_in_game() < 2 {
            return merged(keys, pad);
        }
        self.game.shared_control.route(now, keys, pad)
    }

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

    /// Up and down from the phone, for a game whose cursor goes anywhere on the wall.
    /// Returns whether a built-in game took it.
    pub fn apply_phone_height(
        &mut self,
        steer_y: Option<f32>,
        pointer_y: Option<f32>,
        now: Instant,
    ) -> bool {
        if !self.builtin_game_active() || (steer_y.is_none() && pointer_y.is_none()) {
            return false;
        }
        let so_far = self.game.phone_height;
        self.game.phone_height = PhoneHeight {
            steer: steer_y.map_or(so_far.steer, |s| s.clamp(-1.0, 1.0)),
            pointer: pointer_y.map(|p| p.clamp(0.0, 1.0)).or(so_far.pointer),
            until: Some(now + PHONE_HOLDS),
        };
        true
    }

    /// Adds what the phone steers to `input`, where nothing nearer does.
    pub(super) fn phone_steers(&mut self, now: Instant, input: &mut ArcadeInput) {
        if self.game.phone_input_until.is_none_or(|until| now > until) {
            self.game.phone_steer = 0.0;
            self.game.phone_pointer_x = None;
            self.game.phone_input_until = None;
        } else {
            if input.axis_x.abs() < f32::EPSILON {
                input.axis_x = self.game.phone_steer;
            }
            if input.pointer_x.is_none() {
                input.pointer_x = self.game.phone_pointer_x;
            }
        }
        let height = self.game.phone_height;
        if height.until.is_none_or(|until| now > until) {
            self.game.phone_height = PhoneHeight::default();
            return;
        }
        if input.axis_y.abs() < f32::EPSILON {
            input.axis_y = height.steer;
        }
        if input.pointer_y.is_none() {
            input.pointer_y = height.pointer;
        }
    }

    /// Whether the camera steers the game that runs: the player chose it, and a built-in game
    /// is on.
    #[must_use]
    pub fn camera_plays_game(&self) -> bool {
        self.game.camera_plays && self.builtin_game_active()
    }

    /// Whether a game of one's own is to be told where the hands are that the camera sees: Game
    /// Mode is on with its box ticked, and the messages have somewhere to go. A built-in game
    /// hears nothing of them this way.
    #[must_use]
    pub fn game_hears_hands(&self) -> bool {
        let game = &self.project.game;
        game.enabled
            && game.stream_vision
            && game.osc_port != 0
            && !self.builtin_game_active()
            && self.game_messages_may_go()
    }

    /// The camera saw a hand or a light at `at` on the stage (across and down, 0 to 1) at
    /// `when`: the running game's pointer until it is a second old.
    pub fn camera_points(&mut self, at: [f32; 2], when: Instant) {
        let game = &mut self.game;
        let near =
            |old: Option<f32>, new: f32| old.is_some_and(|o| (o - new).abs() <= CAMERA_STILL);
        if !(near(game.pointer_x, at[0]) && near(game.pointer_y, at[1])) {
            (game.pointer_x, game.pointer_y) = (Some(at[0]), Some(at[1]));
        }
        game.camera_pointed = Some(when);
    }

    /// The camera saw a light at `at` at `when`: it points as a hand does ([`Self::camera_points`])
    /// from when it first moves, so a lamp that only stands in the room plays nothing.
    pub fn camera_sees_light(&mut self, at: [f32; 2], when: Instant) {
        let lamp = &mut self.game.camera_lamp;
        match *lamp {
            SeenLight::None => *lamp = SeenLight::Still(at),
            SeenLight::Still(from) if (at[0] - from[0]).hypot(at[1] - from[1]) > LIGHT_JOINS => {
                *lamp = SeenLight::Held;
            }
            SeenLight::Still(_) | SeenLight::Held => {}
        }
        if *lamp == SeenLight::Held {
            self.camera_points(at, when);
        }
    }

    /// What the player is to know before the camera plays: its picture is late.
    #[must_use]
    pub fn camera_play_warning(&self) -> Option<String> {
        let late = self.game.camera_lag.filter(|l| *l > CAMERA_LATE)?;
        Some(format!(
            "Your camera's picture is {:.1} s late. That is fine for Echo the Room and Mote Fetch, \
             and too late for the quick games.",
            late.as_secs_f32()
        ))
    }

    /// Lets the hand or the light the camera follows point, once nobody has touched a key, a
    /// stick, the canvas or the phone for a while. One it no longer sees points nowhere.
    pub(super) fn camera_steers(&mut self, now: Instant, input: &mut ArcadeInput) {
        let pointed = input.pointer_x.is_some() || input.pointer_y.is_some();
        if input.left
            || input.right
            || input.up
            || input.down
            || input.axis_x.abs() > 0.05
            || input.axis_y.abs() > 0.05
            || input.launch
            || input.restart
            || pointed
        {
            self.game.last_manual_input = Some(now);
        }
        if self
            .game
            .camera_pointed
            .is_none_or(|at| now.saturating_duration_since(at) > SEEN_HOLDS)
        {
            (self.game.pointer_x, self.game.pointer_y) = (None, None);
        }
        let quiet = self
            .game
            .last_manual_input
            .is_none_or(|t| now.saturating_duration_since(t) >= CAMERA_WAITS);
        if !pointed && quiet {
            input.pointer_x = self.game.pointer_x;
            input.pointer_y = self.game.pointer_y;
        }
    }

    /// [`Self::game_pointer_at`], across only.
    #[must_use]
    pub fn game_pointer_x(&self, at: Vec2, cam_size: (u32, u32), vision_cam: Option<&str>) -> f32 {
        self.game_pointer_at(at, cam_size, vision_cam)[0]
    }

    /// Where on the stage, across and down from 0 to 1, a point `at` in the camera's picture (`cam_size` pixels)
    /// is: what a hand or a light spot steers the paddle or the cursor to.
    ///
    /// The camera rarely looks square at the wall, and with two projectors it sees both, so
    /// how far across its picture a hand is says little about how far across the stage it is.
    /// A scan knows which projector pixel each camera pixel sees: the point is taken through
    /// every ready scan that holds a map of this camera's (`vision_cam`, when known) that sees it, each
    /// projector's place on the stage gives an answer, and where projectors overlap the
    /// answers are averaged. With no scan seeing the point, its share of the camera's picture
    /// is the best there is; a point that is no point at all is the middle.
    #[must_use]
    pub fn game_pointer_at(
        &self,
        at: Vec2,
        cam_size: (u32, u32),
        vision_cam: Option<&str>,
    ) -> [f32; 2] {
        if cam_size.0 == 0 || cam_size.1 == 0 || !at.is_finite() {
            return [0.5, 0.5];
        }
        let (wide, tall) = (f64::from(cam_size.0), f64::from(cam_size.1));
        let mut on_stage = Vec::new();
        for scan in self.scans.ready() {
            // A scan that holds no map of this camera's says nothing about what it sees.
            let eye = scan.eye(vision_cam.unwrap_or_default());
            if let Some(lit) = eye.and_then(|e| e.see(at, cam_size)) {
                let place = stage_point_for_output(&self.project, &scan.projector, [lit.x, lit.y]);
                on_stage.push(place);
            }
        }
        if on_stage.is_empty() {
            return [at.x / wide, at.y / tall].map(|v| v.clamp(0.0, 1.0) as f32);
        }
        let mean =
            |i: usize| (on_stage.iter().map(|p| p[i]).sum::<f64>() / on_stage.len() as f64) as f32;
        [mean(0), mean(1)]
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::scan::leaning_scan;
    use lumap_core::project::demo_project;

    #[test]
    fn a_game_of_ones_own_hears_hands_while_they_can_be_sent_to_it() {
        let mut e = Editor::new(demo_project(), None);
        assert!(!e.game_hears_hands(), "Game Mode is off");
        e.project.game.enabled = true;
        assert!(e.game_hears_hands());
        e.project.game.osc_port = 0;
        assert!(!e.game_hears_hands(), "nowhere to send them");
        e.project.game.osc_port = 9001;
        e.project.game.osc_host = "192.0.2.7".into();
        assert!(!e.game_hears_hands(), "nobody said yes to that computer");
        e.project.game.osc_host = lumap_core::game::DEFAULT_OSC_HOST.into();
        e.project.game.stream_vision = false;
        assert!(!e.game_hears_hands(), "the box is not ticked");
        e.project.game.stream_vision = true;
        e.launch_builtin_game();
        assert!(!e.game_hears_hands(), "a built-in game plays");
    }

    #[test]
    fn two_controls_split_only_when_used_together() {
        let mut split = SharedControl::default();
        let now = Instant::now();
        let keys = ArcadeInput {
            left: true,
            ..Default::default()
        };
        let pad = ArcadeInput {
            right: true,
            ..Default::default()
        };
        assert!(split
            .route(now, keys, ArcadeInput::default())
            .player2
            .is_none());
        let both = split.route(now + Duration::from_millis(80), keys, pad);
        assert!(both.left && !both.right);
        assert!(both.player2.is_some_and(|p| p.axis_x > 0.99));
    }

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

    #[test]
    fn the_phone_and_the_camera_point_up_and_down_too() {
        let mut e = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        assert!(!e.apply_phone_height(Some(1.0), None, t0), "no game runs");
        e.start_room_game(lumap_core::arcade::GameKind::EchoTheRoom);
        assert!(!e.apply_phone_height(None, None, t0));
        assert!(e.apply_phone_height(Some(4.0), Some(-1.0), t0));
        let mut input = ArcadeInput::default();
        e.phone_steers(t0, &mut input);
        assert_eq!((input.axis_y, input.pointer_y), (1.0, Some(0.0)));
        // A key in hand wins, and the phone's word ends by itself.
        let mut held = ArcadeInput {
            axis_y: -0.5,
            pointer_y: Some(0.4),
            ..ArcadeInput::default()
        };
        e.phone_steers(t0, &mut held);
        assert_eq!((held.axis_y, held.pointer_y), (-0.5, Some(0.4)));
        let mut later = ArcadeInput::default();
        e.phone_steers(t0 + Duration::from_secs(1), &mut later);
        assert_eq!((later.axis_y, later.pointer_y), (0.0, None));

        // The camera points only once the hands have been still for a while.
        e.camera_points([0.2, 0.7], t0 + Duration::from_millis(4500));
        let mut up = ArcadeInput {
            up: true,
            ..ArcadeInput::default()
        };
        e.camera_steers(t0, &mut up);
        assert_eq!(up.pointer_y, None);
        let mut soon = ArcadeInput::default();
        e.camera_steers(t0 + Duration::from_secs(1), &mut soon);
        assert_eq!(soon.pointer_y, None);
        let mut seen = ArcadeInput::default();
        e.camera_steers(t0 + Duration::from_secs(5), &mut seen);
        assert_eq!((seen.pointer_x, seen.pointer_y), (Some(0.2), Some(0.7)));
        // A light that trembles is still; one seen more than a second ago is forgotten.
        e.camera_points([0.21, 0.7], t0 + Duration::from_secs(5));
        assert_eq!(e.game.pointer_x, Some(0.2));
        let mut gone = ArcadeInput::default();
        e.camera_steers(t0 + Duration::from_millis(6100), &mut gone);
        assert_eq!((gone.pointer_x, gone.pointer_y), (None, None));
        assert_eq!(e.game.pointer_x, None);
    }

    #[test]
    fn a_light_plays_once_it_moves_and_a_lamp_never_does() {
        let mut e = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        for _ in 0..5 {
            e.camera_sees_light([0.5, 0.5], t0);
        }
        assert_eq!(e.game.pointer_x, None, "a lamp");
        e.camera_sees_light([0.6, 0.5], t0);
        assert_eq!(e.game.pointer_x, Some(0.6), "a torch");
        e.camera_sees_light([0.5, 0.5], t0);
        assert_eq!(e.game.pointer_x, Some(0.5));
        e.start_builtin_game();
        e.camera_sees_light([0.5, 0.5], t0);
        assert_eq!(e.game.pointer_x, None, "a new game asks again");
    }

    #[test]
    fn a_late_camera_is_said_before_it_plays() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.camera_play_warning(), None);
        e.game.camera_lag = Some(Duration::from_millis(250));
        assert_eq!(e.camera_play_warning(), None);
        e.game.camera_lag = Some(Duration::from_millis(1400));
        assert!(e.camera_play_warning().unwrap().contains("1.4 s late"));
    }

    #[test]
    fn a_camera_point_is_placed_down_the_stage_as_well() {
        let e = Editor::new(demo_project(), None);
        let at = e.game_pointer_at(Vec2::new(40.0, 67.5), (160, 90), None);
        assert!((at[0] - 0.25).abs() < 1e-6 && (at[1] - 0.75).abs() < 1e-6);
        assert_eq!(
            e.game_pointer_at(Vec2::new(1.0, 1.0), (0, 0), None),
            [0.5, 0.5]
        );
    }

    #[test]
    fn light_chase_splits_keyboard_and_one_pad_and_resets_on_restart() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(lumap_core::arcade::GameKind::LightChase);
        let t0 = Instant::now();
        let keys = ArcadeInput {
            right: true,
            launch: true,
            ..Default::default()
        };
        let pad = ArcadeInput {
            axis_x: -0.9,
            launch: true,
            ..Default::default()
        };
        let routed = e.local_game_input(t0, keys, pad);
        assert!(routed.right);
        assert!(routed.player2.is_some());
        assert!((routed.player2.unwrap().axis_x - (-0.9)).abs() < 1e-6);

        // Step the game cleanly with routed input + restart_builtin_game clears the lock.
        e.tick_builtin_game(t0 + Duration::from_millis(16), routed);
        assert!(e.builtin_game_hud().is_some());
        e.restart_builtin_game();
        // After restart, pad pressing alone owns seat 1 until another second player joins.
        let pad_only = e.local_game_input(
            t0 + Duration::from_millis(500),
            ArcadeInput::default(),
            ArcadeInput {
                axis_x: 0.8,
                ..Default::default()
            },
        );
        assert!((pad_only.axis_x - 0.8).abs() < 1e-6);
        assert!(pad_only.player2.is_none());
    }
}

#[cfg(test)]
#[path = "game_input_race_tests.rs"]
mod race_tests;
