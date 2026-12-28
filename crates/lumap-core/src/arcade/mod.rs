//! The built-in room games, each played on the mapped surfaces behind one [`RoomGame`] trait
//! and picked by [`GameKind`]: **Room Breaker** (this module), **Light Chase** (`chase`),
//! **Echo the Room** (`echo`), **Cool Wall** (`cool`), **Paint the Room** (`paint`), **Beat
//! Catch** (`beat`), **Pass it on** (`pass_it_on`) and **Mote Fetch** (`mote`). Those after Light
//! Chase share `table`: which surfaces they are played on, the cursors, the sound and rumble
//! queues.
//!
//! Room Breaker:
//! Turns calibrated room surfaces from a [`StageKit`] into playable game geometry:
//! architectural surfaces become neon brick banks, `"portal"` surfaces become linked warp
//! portals, and `"door"` surfaces become an unlockable Boss Vault Door. Renders directly into a
//! pure `#000000` black RGBA buffer so unmapped projector pixels never glow on the wall.
//!
//! Places are normalised stage coordinates, but the stage is as wide as its projectors make
//! it, so speeds and sizes are kept in stage heights (see `geom`): the ball is round and as
//! fast across the wall as up it on a 16:9 stage and a 32:9 one alike. Balls fly in steps of
//! at most a 120th of a second whatever the frame's length, so a long frame cannot carry one
//! through a brick.

mod beat;
mod chase;
mod cool;
pub mod crowd;
mod demo;
mod echo;
mod games;
mod geom;
mod hud_font;
mod join;
mod join_draw;
pub mod lobby;
pub mod lobby_seat;
mod mote;
mod night;
mod own;
mod paint;
mod pass_it_on;
mod players;
mod render;
mod room;
mod sound;
mod table;
mod tuning;
mod types;
mod words;

use crate::game::{RumblePulse, StageKit};
pub use beat::BeatCatch;
pub use chase::LightChase;
pub use cool::CoolWall;
pub use demo::Demo;
pub use echo::EchoTheRoom;
pub use games::{GameKind, RoomGame};
pub use join::{Join, JoinCode, JoinHud, JoinList, Joiner, JOIN_HOLD, STARTS_ALONE};
pub use mote::MoteFetch;
pub use night::{Night, NightHud, NightMode};
pub use own::{Cost, Ends, Every, Goal, Hurts, OwnGame, OwnPlay};
pub use paint::PaintTheRoom;
pub use pass_it_on::PassItOn;
pub use players::{
    colour_name, mark_rgba, most_players, player_rgb, shape_name, MAX_PLAYERS, PLAYER_COLOURS,
};
pub use room::Dark;
pub use sound::GameSound;
pub use table::room_for;
pub use tuning::Difficulty;
use tuning::Tuning;
pub use types::{ArcadeHud, ArcadeInput, ArcadeSfx, HeardBeat, Held, PadAim};
use types::{Ball, Brick, Particle, PowerCapsule, PowerKind, SurfaceZone};

/// Base ball speed in stage heights per second (Normal; see [`Difficulty`]).
const BASE_BALL_SPEED: f32 = 0.62;
/// Maximum ball speed after portal boosts.
const MAX_BALL_SPEED: f32 = 1.15;
/// Ball radius in stage heights (the same in normalised stage `y`).
const BALL_RADIUS: f32 = 0.0196;
/// Paddle vertical centre in normalised stage coordinates.
const PADDLE_Y: f32 = 0.91;
/// Paddle half-height in normalised stage coordinates.
const PADDLE_HALF_H: f32 = 0.012;
/// A ball bounces this often on the room's ledges before the paddle has to have it again.
const LEDGE_HITS: u8 = 3;
/// Default paddle width, as a share of the stage's width.
const BASE_PADDLE_W: f32 = 0.16;
/// Widened paddle width during a `WidePaddle` power-up.
const WIDE_PADDLE_W: f32 = 0.25;
/// How fast a full stick moves the paddle, in stage widths a second.
const STICK_SPEED: f32 = 1.05;
/// How quickly an eased stick brings the paddle up to speed, per second.
const STICK_EASE: f32 = 10.0;
/// Maximum simultaneous balls in multiball.
const MAX_BALLS: usize = 4;
/// Radius of a falling power capsule, in stage heights.
const CAPSULE_RADIUS: f32 = 0.02;
/// The longest stretch of time one call to [`RoomBreaker::step`] plays, in seconds.
const MAX_STEP: f32 = 0.05;
/// How many times a second the balls are moved and tested, at least.
const PHYSICS_HZ: f32 = 120.0;
/// How often a flying ball drops a point of its trail, in seconds of play.
const TRAIL_EVERY: f32 = 1.0 / 60.0;
/// How near the top of the stage a ball gets before it turns back.
const CEILING: f32 = 0.04;
/// Bricks stay this far above the paddle.
const PADDLE_CLEARANCE: f32 = 0.12;
/// The bank the game lays for itself when the room offers none a brick fits in.
const OWN_BANK: [f32; 4] = [0.16, 0.14, 0.68, 0.30];
/// How sure the controller's place must be before the game is laid out around it.
const SURE_OF_PLAYER: f64 = 0.3;
/// Height of the picture the game asks to be drawn at, in pixels.
const FRAME_HEIGHT: u32 = 540;

/// How wide the game's picture is on the wall for its height. It is the stage's shape, the
/// picture being laid over the whole stage; but a game given one surface to itself is the
/// whole of that surface (the kit then holds it alone, corner to corner), and has its shape.
fn picture_shape(kit: &StageKit) -> f32 {
    const WHOLE: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let stage = kit.canvas_width.max(1) as f32 / kit.canvas_height.max(1) as f32;
    let own = match kit.surfaces.as_slice() {
        [only] => Some(only)
            .filter(|s| (0..4).all(|i| geom::apart(s.corners[i], WHOLE[i], 1.0) < 1e-6))
            .map(|s| s.aspect_ratio)
            .filter(|shape| shape.is_finite() && *shape > 0.0),
        _ => None,
    };
    own.unwrap_or(stage).clamp(0.25, 8.0)
}

/// Playable room-aware breakout + portal + boss-door game state.
#[derive(Debug, Clone)]
pub struct RoomBreaker {
    pub(super) kit: StageKit,
    /// What somebody last pressed something on.
    pub(super) held: Held,
    /// The picture's width over its height, on the wall.
    pub(super) aspect: f32,
    pub(super) banks: Vec<SurfaceZone>,
    pub(super) portals: Vec<SurfaceZone>,
    pub(super) doors: Vec<SurfaceZone>,
    /// The room's real ledges above the paddle: a falling ball bounces on them.
    pub(super) ledges: Vec<[[f32; 2]; 2]>,
    pub(super) bricks: Vec<Brick>,
    pub(super) balls: Vec<Ball>,
    pub(super) capsules: Vec<PowerCapsule>,
    pub(super) particles: Vec<Particle>,
    pub(super) paddle_x: f32,
    pub(super) paddle_w: f32,
    pub(super) wide_timer: f32,
    pub(super) score: u32,
    pub(super) high_score: u32,
    pub(super) wave: u32,
    pub(super) lives: u32,
    pub(super) combo: u32,
    pub(super) bricks_broken_total: u32,
    pub(super) clock: f32,
    pub(super) game_over: bool,
    pub(super) pending_rumble: Option<RumblePulse>,
    pub(super) pending_sfx: Vec<GameSound>,
    /// How many times [`Self::step`] has run.
    pub(super) steps: u64,
    /// How many times the game may have changed what it shows: its steps and its restarts.
    pub(super) revision: u64,
    /// How hard it plays.
    pub(super) difficulty: Difficulty,
    /// The numbers [`Self::difficulty`] plays with.
    pub(super) tuning: Tuning,
    /// The paddle's speed from an eased stick, in stage widths a second.
    pub(super) stick_vel: f32,
}

impl RoomBreaker {
    /// Builds a new game directly from the calibrated surfaces in `kit`, at
    /// [`Difficulty::Normal`] (the editor hands it the show's own with
    /// [`Self::with_difficulty`]).
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        let mut banks = Vec::new();
        let mut portals = Vec::new();
        let mut doors = Vec::new();

        for s in &kit.surfaces {
            if s.bounds[2] >= 0.92 && s.bounds[3] >= 0.92 {
                continue;
            }
            let zone = SurfaceZone {
                bounds: s.bounds,
                corners: s.corners,
                flash: 0.0,
            };
            match s.role.as_str() {
                "portal" => portals.push(zone),
                "door" => doors.push(zone),
                _ => banks.push(zone),
            }
        }

        if banks.is_empty() {
            banks.push(SurfaceZone::upright(OWN_BANK));
        }

        if portals.is_empty() {
            // A scanned room has its own: two corners clear of the surfaces.
            let taken: Vec<[f32; 4]> = banks.iter().chain(&doors).map(|z| z.bounds).collect();
            let floor = PADDLE_Y - PADDLE_CLEARANCE;
            let corners = room::corner_pair(kit, picture_shape(kit), &taken, floor);
            portals.extend(corners.into_iter().map(SurfaceZone::upright));
        }

        let mut game = Self {
            kit: kit.clone(),
            held: Held::Keys,
            aspect: picture_shape(kit),
            ledges: Vec::new(),
            banks,
            portals,
            doors,
            bricks: Vec::new(),
            balls: Vec::new(),
            capsules: Vec::new(),
            particles: Vec::new(),
            paddle_x: 0.5,
            paddle_w: BASE_PADDLE_W,
            wide_timer: 0.0,
            score: 0,
            high_score: 0,
            wave: 1,
            lives: 3,
            combo: 0,
            bricks_broken_total: 0,
            clock: 0.0,
            game_over: false,
            pending_rumble: None,
            pending_sfx: Vec::new(),
            steps: 0,
            revision: 0,
            difficulty: Difficulty::Normal,
            tuning: Difficulty::Normal.tuning(),
            stick_vel: 0.0,
        };
        game.ledges = room::ledges(kit, game.aspect);
        game.ledges
            .retain(|l| l.iter().all(|end| end[1] < PADDLE_Y - PADDLE_CLEARANCE));
        game.paddle_x = game.home_x();
        game.populate_bricks();
        game.reset_ball();
        game
    }

    /// The same game at `difficulty`, started again at wave 1.
    #[must_use]
    pub fn with_difficulty(mut self, difficulty: Difficulty) -> Self {
        self.set_difficulty(difficulty);
        self
    }

    /// Plays at `difficulty` from now on: a change starts the game again at wave 1 (its lives,
    /// paddle and ball are the difficulty's). The same difficulty changes nothing.
    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        if difficulty == self.difficulty {
            return;
        }
        self.difficulty = difficulty;
        self.tuning = difficulty.tuning();
        self.restart();
    }

    /// How hard it plays.
    #[must_use]
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    /// Resets score, wave, lives, bricks, and ball while keeping the calibrated room layout.
    pub fn restart(&mut self) {
        self.revision += 1;
        self.score = 0;
        self.wave = 1;
        self.lives = self.tuning.lives;
        self.combo = 0;
        self.bricks_broken_total = 0;
        self.wide_timer = 0.0;
        self.stick_vel = 0.0;
        self.paddle_w = self.tuning.paddle_w;
        self.paddle_x = self.home_x();
        self.game_over = false;
        self.pending_rumble = None;
        self.pending_sfx.clear();
        self.capsules.clear();
        self.particles.clear();
        self.populate_bricks();
        self.reset_ball();
    }

    /// Where the player is along the stage, 0 to 1: where the controller was found in the
    /// room, or the middle when it was not (or not surely). The paddle starts there and the
    /// score is written there, in front of whoever is playing.
    #[must_use]
    pub fn home_x(&self) -> f32 {
        let half = self.paddle_w * 0.5 + 0.01;
        self.kit
            .controller_location
            .as_ref()
            .filter(|at| at.confidence >= SURE_OF_PLAYER && at.stage_pos[0].is_finite())
            .map_or(0.5, |at| at.stage_pos[0] as f32)
            .clamp(half, 1.0 - half)
    }

    /// The size in pixels to draw the game at: 540 tall and as wide as the stage is, so a
    /// pixel is square on the wall and round things are round.
    #[must_use]
    pub fn frame_size(&self) -> (u32, u32) {
        let width = (FRAME_HEIGHT as f32 * self.aspect).round() as u32;
        (
            width.clamp(FRAME_HEIGHT / 2, FRAME_HEIGHT * 4) & !1,
            FRAME_HEIGHT,
        )
    }

    /// Where the paddle's middle is across the picture, 0 to 1.
    #[must_use]
    pub fn paddle_x(&self) -> f32 {
        self.paddle_x
    }

    /// How many times [`Self::step`] has run.
    #[must_use]
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// A number that changes whenever what [`Self::render_rgba`] draws may have: with every
    /// step and every restart. While it stays, a picture drawn before is still the picture.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Takes and clears any queued haptic pulse emitted during simulation steps.
    pub fn take_rumble(&mut self) -> Option<RumblePulse> {
        self.pending_rumble.take()
    }

    /// Takes and clears any queued [`GameSound`]s emitted during simulation steps.
    pub fn take_sounds(&mut self) -> Vec<GameSound> {
        std::mem::take(&mut self.pending_sfx)
    }

    fn queue_sfx(&mut self, sfx: impl Into<GameSound>) {
        if self.pending_sfx.len() < 32 {
            self.pending_sfx.push(sfx.into());
        }
    }

    fn queue_rumble(&mut self, pulse: RumblePulse) {
        self.pending_rumble = Some(match self.pending_rumble {
            Some(prev) => prev.merge(pulse),
            None => pulse,
        });
    }

    /// Current HUD summary.
    #[must_use]
    pub fn hud(&self) -> ArcadeHud {
        let bricks_left = self.bricks.iter().filter(|b| b.alive).count();
        ArcadeHud {
            score: self.score,
            high_score: self.high_score,
            wave: self.wave,
            lives: self.lives,
            combo: self.combo,
            bricks_left,
            door_unlocked: bricks_left == 0 && !self.doors.is_empty(),
            game_over: self.game_over,
            waiting_launch: self.balls.iter().any(|b| b.stuck),
            ..ArcadeHud::of(GameKind::RoomBreaker)
        }
    }

    /// Advances the simulation by `dt` seconds (at most a 20th of one). Call it once a frame:
    /// the balls are moved in as many equal steps as keep each under a 120th of a second.
    pub fn step(&mut self, dt: f32, input: ArcadeInput) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        self.steps += 1;
        self.revision += 1;
        self.clock += dt;
        self.held = input.held;
        self.decay_effects(dt);

        if self.game_over {
            if input.restart || input.launch {
                self.restart();
            }
            return;
        }
        if input.restart {
            self.restart();
            return;
        }

        self.update_paddle(dt, input);
        if input.launch {
            self.launch_stuck_balls();
        }
        let pieces = (dt * PHYSICS_HZ - 1e-3).ceil().max(1.0);
        let piece = dt / pieces;
        for _ in 0..pieces as u32 {
            self.step_capsules(piece);
            if !self.step_balls(piece) {
                break;
            }
        }

        // A wave is cleared by breaking its bricks: one that never had any is not a wave won.
        let cleared = !self.bricks.is_empty() && self.bricks.iter().all(|b| !b.alive);
        if cleared && self.doors.is_empty() {
            self.advance_wave(false);
        }
    }

    /// Lays this wave's bricks in every bank, following each bank's own perspective. When no
    /// bank can hold one (every surface sits down by the paddle) the game lays a bank of its
    /// own above them, so a wave always has bricks to clear.
    fn populate_bricks(&mut self) {
        self.bricks.clear();
        for bank in 0..self.banks.len() {
            self.lay_bank(bank);
        }
        if self.bricks.is_empty() {
            self.banks.push(SurfaceZone::upright(OWN_BANK));
            self.lay_bank(self.banks.len() - 1);
        }
    }

    fn lay_bank(&mut self, bank_idx: usize) {
        const PALETTE: [[u8; 3]; 5] = [
            [232, 111, 44],
            [56, 189, 248],
            [250, 204, 21],
            [74, 222, 128],
            [244, 114, 182],
        ];
        let bank = &self.banks[bank_idx];
        let cols = ((bank.bounds[2] * 22.0).round() as usize).clamp(2, 7);
        let rows = ((bank.bounds[3] * 18.0).round() as usize).clamp(2, 5);
        for (cell, quad) in geom::grid_in_quad(&bank.corners, cols, rows)
            .into_iter()
            .enumerate()
        {
            let row = cell / cols;
            let around = geom::bounds(&quad);
            if around[1] + around[3] > PADDLE_Y - PADDLE_CLEARANCE {
                continue;
            }
            self.bricks.push(Brick {
                quad,
                color: PALETTE[(bank_idx + row) % PALETTE.len()],
                hp: if self.wave >= 2 && row == 0 { 2 } else { 1 },
                alive: true,
                bank_index: bank_idx,
            });
        }
    }

    fn reset_ball(&mut self) {
        self.balls.clear();
        self.balls.push(Ball {
            x: self.paddle_x,
            y: PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS - 0.004,
            vx: 0.24,
            vy: -self.tuning.base_speed,
            stuck: true,
            warp_cooldown: 0.0,
            trail: [(self.paddle_x, PADDLE_Y); 6],
            trail_len: 0,
            trail_clock: 0.0,
            ledge_hits: 0,
        });
    }

    fn decay_effects(&mut self, dt: f32) {
        if self.wide_timer > 0.0 {
            self.wide_timer = (self.wide_timer - dt).max(0.0);
            if self.wide_timer == 0.0 {
                self.paddle_w = self.tuning.paddle_w;
            }
        }
        for z in self
            .banks
            .iter_mut()
            .chain(self.portals.iter_mut())
            .chain(self.doors.iter_mut())
        {
            z.flash = (z.flash - dt * 3.0).max(0.0);
        }
        for p in &mut self.particles {
            p.x += p.vx * dt / self.aspect;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    fn update_paddle(&mut self, dt: f32, input: ArcadeInput) {
        let half = self.paddle_w * 0.5;
        let dir = (i32::from(input.right) - i32::from(input.left)) as f32;
        let stick = dir == 0.0 && input.axis_x.abs() > 0.01;
        if !stick {
            self.stick_vel = 0.0;
        }
        if dir != 0.0 {
            self.paddle_x += dir * 0.95 * dt;
        } else if stick && self.tuning.eased_stick {
            self.paddle_x += self.eased_stick(dt, input.axis_x) * dt;
        } else if stick {
            self.paddle_x += input.axis_x.clamp(-1.0, 1.0) * STICK_SPEED * dt;
        } else if let Some(px) = input.pointer_x {
            let target = px.clamp(half, 1.0 - half);
            let delta = target - self.paddle_x;
            let max_step = 2.4 * dt;
            self.paddle_x += delta.clamp(-max_step, max_step);
        }
        self.paddle_x = self.paddle_x.clamp(half + 0.01, 1.0 - half - 0.01);
        for b in &mut self.balls {
            if b.stuck {
                b.x = self.paddle_x;
                b.y = PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS - 0.004;
            }
        }
    }

    /// The paddle's speed this step from a stick held at `axis`: eased towards the speed it
    /// asks for, which grows with the square of how far it is pushed (fine control near the
    /// middle, full speed at the edge).
    fn eased_stick(&mut self, dt: f32, axis: f32) -> f32 {
        let a = axis.clamp(-1.0, 1.0);
        let want = a * a.abs() * STICK_SPEED;
        self.stick_vel += (want - self.stick_vel) * (dt * STICK_EASE).min(1.0);
        self.stick_vel
    }

    fn launch_stuck_balls(&mut self) {
        let t = self.tuning;
        let speed =
            (t.base_speed + t.per_wave * (self.wave.saturating_sub(1) as f32)).min(t.max_speed);
        for b in &mut self.balls {
            if b.stuck {
                b.stuck = false;
                let angle = ((self.paddle_x - 0.5) * 1.1).clamp(-0.65, 0.65);
                b.vx = speed * angle.sin() + if angle.abs() < 0.05 { 0.18 } else { 0.0 };
                b.vy = -(speed * angle.cos()).abs().max(0.35);
            }
        }
    }

    /// Moves every flying ball `piece` seconds on and lets it hit what it reaches. False when
    /// that ended the play of this frame: the wave changed, or the last ball was lost.
    fn step_balls(&mut self, piece: f32) -> bool {
        let mut breached = false;
        for idx in 0..self.balls.len() {
            if self.balls[idx].stuck {
                continue;
            }
            self.fly(idx, piece);
            self.bounce_off_paddle(idx);
            self.bounce_off_ledges(idx);
            self.collide_ball_bricks(idx);
            self.collide_ball_portals(idx);
            breached |= self.collide_ball_door(idx);
        }

        self.balls.retain(|b| b.y <= 1.0 + BALL_RADIUS * 2.0);
        if breached {
            self.advance_wave(true);
            return false;
        }
        if self.balls.is_empty() {
            self.lives = self.lives.saturating_sub(1);
            self.combo = 0;
            self.queue_rumble(RumblePulse::LIFE_LOST);
            self.queue_sfx(ArcadeSfx::LifeLost);
            if self.lives == 0 {
                self.game_over = true;
            } else {
                self.reset_ball();
            }
            return false;
        }
        true
    }

    /// Carries ball `idx` along its way for `piece` seconds, off the side walls and the
    /// ceiling, dropping a point of its trail every `TRAIL_EVERY` seconds of flight however
    /// long the frames are.
    fn fly(&mut self, idx: usize, piece: f32) {
        let reach = BALL_RADIUS / self.aspect;
        let aspect = self.aspect;
        let b = &mut self.balls[idx];
        b.warp_cooldown = (b.warp_cooldown - piece).max(0.0);
        b.trail_clock += piece;
        if b.trail_clock >= TRAIL_EVERY {
            b.trail_clock -= TRAIL_EVERY;
            let kept = b.trail_len.min(5);
            b.trail.copy_within(0..kept, 1);
            b.trail[0] = (b.x, b.y);
            b.trail_len = kept + 1;
        }

        if self.tuning.hard_cap {
            let speed = b.vx.hypot(b.vy);
            if speed > self.tuning.max_speed {
                let k = self.tuning.max_speed / speed;
                b.vx *= k;
                b.vy *= k;
            }
        }
        b.x += b.vx * piece / aspect;
        b.y += b.vy * piece;

        if b.x < reach {
            b.x = reach;
            b.vx = b.vx.abs();
        } else if b.x > 1.0 - reach {
            b.x = 1.0 - reach;
            b.vx = -b.vx.abs();
        }
        if b.y < BALL_RADIUS + CEILING {
            b.y = BALL_RADIUS + CEILING;
            b.vy = b.vy.abs();
        }
    }

    fn bounce_off_paddle(&mut self, idx: usize) {
        let half_pad = self.paddle_w * 0.5;
        let reach = BALL_RADIUS / self.aspect;
        let (bx, by) = (self.balls[idx].x, self.balls[idx].y);
        let touching = self.balls[idx].vy > 0.0
            && by + BALL_RADIUS >= PADDLE_Y - PADDLE_HALF_H
            && by - BALL_RADIUS <= PADDLE_Y + PADDLE_HALF_H
            && (bx - self.paddle_x).abs() <= half_pad + reach;
        if !touching {
            return;
        }
        let offset = ((bx - self.paddle_x) / half_pad).clamp(-1.0, 1.0);
        let b = &mut self.balls[idx];
        let speed = b.vx.hypot(b.vy).max(self.tuning.base_speed);
        let angle = offset * 1.12;
        b.vx = speed * angle.sin();
        b.vy = -(speed * angle.cos()).abs().max(0.28);
        b.y = PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS - 0.002;
        b.ledge_hits = 0;
        self.combo = 0;
        self.spawn_sparks(bx, PADDLE_Y - PADDLE_HALF_H, [232, 111, 44], 6);
        self.queue_rumble(RumblePulse::TAP);
        self.queue_sfx(ArcadeSfx::PaddleBounce.at([bx, PADDLE_Y]));
    }

    /// Lets ball `idx` bounce on the room's real ledges. Only a falling ball meets one, so what
    /// is above it can always be reached from below; and after [`LEDGE_HITS`] bounces it falls
    /// through until the paddle has had it, so it is never stuck up there.
    fn bounce_off_ledges(&mut self, idx: usize) {
        let b = &self.balls[idx];
        if b.vy <= 0.0 || b.ledge_hits >= LEDGE_HITS {
            return;
        }
        let reach = BALL_RADIUS / self.aspect;
        let under = |l: &[[f32; 2]; 2]| {
            let [left, right] = *l;
            let along = (b.x - left[0]) / (right[0] - left[0]).max(1e-6);
            let top = left[1] + (right[1] - left[1]) * along.clamp(0.0, 1.0);
            // Its middle is still above the ledge and its edge is at it.
            b.x >= left[0] - reach
                && b.x <= right[0] + reach
                && b.y < top
                && b.y + BALL_RADIUS >= top
        };
        if !self.ledges.iter().any(under) {
            return;
        }
        let at = [b.x, b.y + BALL_RADIUS];
        let b = &mut self.balls[idx];
        b.vy = -b.vy;
        b.ledge_hits += 1;
        self.spawn_sparks(at[0], at[1], [94, 214, 196], 5);
        self.queue_sfx(ArcadeSfx::PaddleBounce.at(at));
    }

    /// Turns ball `idx` back from what it has run into and sets it down just clear of it.
    fn bounce(&mut self, idx: usize, contact: geom::Contact) {
        let [nx, ny] = contact.normal;
        let b = &mut self.balls[idx];
        let into = b.vx * nx + b.vy * ny;
        if into < 0.0 {
            b.vx -= 2.0 * into * nx;
            b.vy -= 2.0 * into * ny;
        }
        let out = contact.depth + 1e-4;
        b.x += nx * out / self.aspect;
        b.y += ny * out;
    }

    /// The radius of a portal's round mouth, in stage heights: as big as fits its surface.
    pub(super) fn mouth(&self, portal: &SurfaceZone) -> f32 {
        0.45 * (portal.bounds[2] * self.aspect).min(portal.bounds[3])
    }

    fn collide_ball_portals(&mut self, idx: usize) {
        if self.balls[idx].warp_cooldown > 0.0 {
            return;
        }
        let at = [self.balls[idx].x, self.balls[idx].y];
        let Some(pi) = self
            .portals
            .iter()
            .position(|p| geom::apart(at, p.centre(), self.aspect) <= self.mouth(p))
        else {
            return;
        };
        let next = (pi + 1) % self.portals.len();
        let dest = self.portals[next].centre();
        self.portals[pi].flash = 1.0;
        self.portals[next].flash = 1.0;
        let b = &mut self.balls[idx];
        b.warp_cooldown = 0.5;
        if next == pi {
            b.vy = -b.vy;
        } else {
            b.x = dest[0];
            b.y = dest[1];
        }
        // A little faster out than in, never past the fastest a ball may fly.
        let speed = b.vx.hypot(b.vy).max(1e-6);
        let top = self.tuning.max_speed;
        let boost = (speed * self.tuning.portal_boost).min(top.max(speed)) / speed;
        b.vx *= boost;
        b.vy *= boost;
        let (nx, ny) = (b.x, b.y);
        self.add_score(100);
        self.spawn_sparks(at[0], at[1], [56, 189, 248], 10);
        self.spawn_sparks(nx, ny, [244, 114, 182], 12);
        self.queue_rumble(RumblePulse::PORTAL);
        self.queue_sfx(ArcadeSfx::PortalWarp.at([nx, ny]));
    }

    /// Lets ball `idx` meet a door. True when the door was unlocked and the ball went through.
    fn collide_ball_door(&mut self, idx: usize) -> bool {
        let at = [self.balls[idx].x, self.balls[idx].y];
        let Some((di, contact)) = self.doors.iter().enumerate().find_map(|(i, door)| {
            geom::circle_quad(at, BALL_RADIUS, &door.corners, self.aspect).map(|c| (i, c))
        }) else {
            return false;
        };
        self.doors[di].flash = 1.0;
        if self.bricks.iter().any(|b| b.alive) {
            self.bounce(idx, contact);
            self.spawn_sparks(at[0], at[1], [148, 163, 184], 5);
            self.queue_rumble(RumblePulse::LOCKED_DOOR);
            return false;
        }
        self.spawn_sparks(at[0], at[1], [250, 204, 21], 18);
        self.queue_rumble(RumblePulse::DOOR_BREACH);
        self.queue_sfx(ArcadeSfx::DoorBreach.at(at));
        true
    }

    fn collide_ball_bricks(&mut self, ball_idx: usize) {
        let at = [self.balls[ball_idx].x, self.balls[ball_idx].y];
        let hit = self.bricks.iter().enumerate().find_map(|(i, b)| {
            if !b.alive {
                return None;
            }
            geom::circle_quad(at, BALL_RADIUS, &b.quad, self.aspect).map(|c| (i, c))
        });
        let Some((bi, contact)) = hit else {
            return;
        };
        let [cx, cy] = self.bricks[bi].centre();
        let color = self.bricks[bi].color;
        let bank_idx = self.bricks[bi].bank_index;
        self.bounce(ball_idx, contact);

        self.bricks[bi].hp = self.bricks[bi].hp.saturating_sub(1);
        if self.bricks[bi].hp == 0 {
            self.bricks[bi].alive = false;
            self.bricks_broken_total += 1;
            self.combo += 1;
            self.add_score(50 * self.combo.min(5));
            self.queue_rumble(RumblePulse::BRICK);
            self.queue_sfx(ArcadeSfx::BrickBreak.at([cx, cy]));
            if self.bricks.iter().all(|b| !b.alive) && !self.doors.is_empty() {
                self.queue_sfx(ArcadeSfx::DoorUnlock);
            }
            if let Some(bank) = self.banks.get_mut(bank_idx) {
                bank.flash = 1.0;
            }
            self.spawn_sparks(cx, cy, color, 10);
            if self.bricks_broken_total.is_multiple_of(5) {
                let kind = match (self.bricks_broken_total / 5) % 3 {
                    0 => PowerKind::Wide,
                    1 => PowerKind::Multi,
                    _ => PowerKind::Slow,
                };
                self.capsules.push(PowerCapsule {
                    x: cx,
                    y: cy,
                    vy: 0.32,
                    kind,
                });
            }
        } else {
            self.add_score(20);
            self.queue_rumble(RumblePulse::TAP);
            self.queue_sfx(ArcadeSfx::PaddleBounce.at(at));
            self.spawn_sparks(at[0], at[1], [255, 255, 255], 4);
        }
    }

    fn step_capsules(&mut self, dt: f32) {
        let half_pad = self.paddle_w * 0.5;
        let reach = CAPSULE_RADIUS / self.aspect;
        let paddle_x = self.paddle_x;
        let on_paddle = |c: &PowerCapsule| {
            (c.y - PADDLE_Y).abs() <= PADDLE_HALF_H + CAPSULE_RADIUS
                && (c.x - paddle_x).abs() <= half_pad + reach
        };
        let mut caught = Vec::new();
        for c in &mut self.capsules {
            c.y += c.vy * dt;
            if on_paddle(c) {
                caught.push(*c);
            }
        }
        self.capsules.retain(|c| c.y <= 1.03 && !on_paddle(c));
        for c in caught {
            self.add_score(75);
            self.queue_sfx(ArcadeSfx::PowerUp.at([c.x, c.y]));
            match c.kind {
                PowerKind::Wide => {
                    self.paddle_w = self.tuning.wide_w;
                    self.wide_timer = 10.0;
                }
                PowerKind::Multi => {
                    if let Some(first) = self.balls.first().cloned() {
                        if self.balls.len() < MAX_BALLS {
                            self.balls.push(Ball {
                                vx: -first.vx,
                                vy: -first.vy.abs().max(0.35),
                                stuck: false,
                                ..first
                            });
                        }
                    }
                }
                PowerKind::Slow => {
                    for b in &mut self.balls {
                        b.vx *= 0.78;
                        b.vy *= 0.78;
                    }
                }
            }
        }
    }

    fn advance_wave(&mut self, via_door: bool) {
        self.add_score(if via_door { 500 } else { 300 });
        self.queue_sfx(ArcadeSfx::WaveClear);
        self.wave += 1;
        self.populate_bricks();
        if via_door && self.balls.len() < 2 {
            if let Some(first) = self.balls.first().cloned() {
                self.balls.push(Ball {
                    vx: -first.vx,
                    vy: -first.vy.abs().max(0.4),
                    stuck: false,
                    ..first
                });
            }
        }
    }

    fn add_score(&mut self, pts: u32) {
        self.score = self.score.saturating_add(pts);
        self.high_score = self.high_score.max(self.score);
    }

    fn spawn_sparks(&mut self, x: f32, y: f32, color: [u8; 3], count: usize) {
        for i in 0..count {
            let angle = (i as f32 / count.max(1) as f32) * std::f32::consts::TAU + self.clock;
            let spd = 0.16 + ((i % 3) as f32) * 0.09;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * spd,
                vy: angle.sin() * spd,
                life: 0.35,
                max_life: 0.35,
                color,
            });
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_difficulty;
#[cfg(test)]
mod tests_room;
