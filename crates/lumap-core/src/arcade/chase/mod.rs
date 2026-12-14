//! **Light Chase**: a light runs from one mapped surface to the next, resting on each for a
//! moment, and the players chase it with a cursor each. Touch it and it is caught: a point, a
//! thump in the hand, and it escapes to the surface farthest from whoever caught it. The pad
//! buzzes harder the closer its cursor gets, so the light can be found by feel. A second pad in
//! the Player 2 seat joins and the two race; the round lasts a minute.
//!
//! Places are normalised stage coordinates and distances are in stage heights (see `geom`),
//! as in Room Breaker. Everything that looks random comes from a seeded generator, so a game
//! given the same steps plays the same way.

mod render;

use super::geom;
use super::types::SurfaceZone;
use super::{
    picture_shape, ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind, FRAME_HEIGHT,
    SURE_OF_PLAYER,
};
use crate::game::{RumblePulse, StageKit};

/// How long a round lasts, in seconds.
pub const ROUND_SECONDS: f32 = 60.0;
/// The longest stretch of time one step plays.
const MAX_STEP: f32 = 0.05;
/// How fast keys or a full stick move a cursor, in stage heights a second.
const CURSOR_SPEED: f32 = 0.75;
/// How fast a cursor follows a pointer, at most, in stage heights a second.
const POINTER_SPEED: f32 = 2.4;
/// How far from the light a pad starts to buzz, in stage heights.
pub const BUZZ_RANGE: f32 = 0.45;
/// The time between two buzzes right at the edge of the range; closer, they come faster.
const BUZZ_EVERY: f32 = 0.3;
/// How long the light cannot be caught after a catch, in seconds.
const ESCAPE_TIME: f32 = 0.4;
/// How far a cursor stays from the picture's edges.
const EDGE: f32 = 0.01;
/// The light's radius, in stage heights.
pub(super) const LIGHT_RADIUS: f32 = 0.022;
/// The surfaces the game lays for itself when the room offers none: three panels across.
const OWN_PANELS: [[f32; 4]; 3] = [
    [0.08, 0.18, 0.24, 0.46],
    [0.38, 0.12, 0.24, 0.46],
    [0.68, 0.18, 0.24, 0.46],
];
/// Where the generator starts.
const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// Where a round is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for Launch to start the clock.
    Ready,
    /// The clock runs and the light can be caught.
    Running,
    /// Time is up.
    Over,
}

/// The numbers a difficulty plays with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pace {
    /// How fast the light runs, in stage heights a second.
    pub light_speed: f32,
    /// How near a cursor must get to catch it, in stage heights.
    pub catch_radius: f32,
    /// How long it rests on a surface, in seconds.
    pub dwell: f32,
}

impl Pace {
    fn of(difficulty: Difficulty) -> Self {
        match difficulty {
            Difficulty::Chill => Self {
                light_speed: 0.16,
                catch_radius: 0.085,
                dwell: 0.9,
            },
            Difficulty::Normal => Self {
                light_speed: 0.28,
                catch_radius: 0.065,
                dwell: 0.5,
            },
            Difficulty::Arcade => Self {
                light_speed: 0.42,
                catch_radius: 0.05,
                dwell: 0.25,
            },
        }
    }
}

/// One player's cursor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cursor {
    /// Where it is.
    pub at: [f32; 2],
    /// True once the player is in the game (Player 1 always is).
    pub joined: bool,
    /// Seconds until it may buzz again.
    pub buzz_in: f32,
    /// How close it is to the light, 0 (out of range) to 1 (on it).
    pub closeness: f32,
}

/// A game of Light Chase.
#[derive(Debug, Clone)]
pub struct LightChase {
    pub(super) kit: StageKit,
    /// The picture's width over its height, on the wall.
    pub(super) aspect: f32,
    /// The surfaces the light runs on.
    pub(super) zones: Vec<SurfaceZone>,
    /// Where the light is.
    pub(super) light: [f32; 2],
    /// Where it is running to.
    pub(super) target: [f32; 2],
    /// The surface it runs to or rests on.
    pub(super) zone: usize,
    /// Seconds it still rests where it is.
    pub(super) dwell: f32,
    /// Seconds it still cannot be caught.
    pub(super) escape: f32,
    /// Where it was, newest first.
    pub(super) trail: Vec<[f32; 2]>,
    pub(super) cursors: [Cursor; 2],
    pub(super) scores: [u32; 2],
    pub(super) best: u32,
    pub(super) round: u32,
    pub(super) time_left: f32,
    pub(super) phase: Phase,
    rng: u64,
    pub(super) clock: f32,
    pending_rumble: [Option<RumblePulse>; 2],
    pending_sfx: Vec<ArcadeSfx>,
    steps: u64,
    revision: u64,
    difficulty: Difficulty,
    pub(super) pace: Pace,
}

/// The point at `u` across and `v` down the quad `corners`.
fn point_in(corners: &[[f32; 2]; 4], u: f32, v: f32) -> [f32; 2] {
    let lerp =
        |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let top = lerp(corners[0], corners[1], u);
    let bottom = lerp(corners[3], corners[2], u);
    lerp(top, bottom, v)
}

impl LightChase {
    /// A game on the surfaces in `kit` (a surface covering the whole stage is left out: it is
    /// the backdrop, not a place), at [`Difficulty::Normal`].
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        let mut zones: Vec<SurfaceZone> = kit
            .surfaces
            .iter()
            .filter(|s| !(s.bounds[2] >= 0.92 && s.bounds[3] >= 0.92))
            .map(|s| SurfaceZone {
                bounds: s.bounds,
                corners: s.corners,
                flash: 0.0,
            })
            .collect();
        if zones.is_empty() {
            zones = OWN_PANELS
                .iter()
                .map(|&b| SurfaceZone::upright(b))
                .collect();
        }
        let pace = Pace::of(Difficulty::Normal);
        let mut game = Self {
            kit: kit.clone(),
            aspect: picture_shape(kit),
            zones,
            light: [0.5, 0.5],
            target: [0.5, 0.5],
            zone: 0,
            dwell: 0.0,
            escape: 0.0,
            trail: Vec::new(),
            cursors: [Cursor {
                at: [0.5, 0.8],
                joined: true,
                buzz_in: 0.0,
                closeness: 0.0,
            }; 2],
            scores: [0, 0],
            best: 0,
            round: 0,
            time_left: ROUND_SECONDS,
            phase: Phase::Ready,
            rng: SEED,
            clock: 0.0,
            pending_rumble: [None, None],
            pending_sfx: Vec::new(),
            steps: 0,
            revision: 0,
            difficulty: Difficulty::Normal,
            pace,
        };
        game.cursors[1].joined = false;
        game.restart();
        game.revision = 0;
        game
    }

    /// The same game at `difficulty`, started again.
    #[must_use]
    pub fn with_difficulty(mut self, difficulty: Difficulty) -> Self {
        self.set_difficulty(difficulty);
        self
    }

    /// Plays at `difficulty` from now on: a change starts the round again. The same
    /// difficulty changes nothing.
    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        if difficulty == self.difficulty {
            return;
        }
        self.difficulty = difficulty;
        self.pace = Pace::of(difficulty);
        self.restart();
    }

    /// How hard it plays.
    #[must_use]
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    /// A new round: scores to nothing, the clock full, the cursors home and the light on its
    /// first surface, waiting for Launch. A second player who joined stays in.
    pub fn restart(&mut self) {
        self.revision += 1;
        self.round += 1;
        self.scores = [0, 0];
        self.time_left = ROUND_SECONDS;
        self.phase = Phase::Ready;
        self.escape = 0.0;
        self.pending_rumble = [None, None];
        self.pending_sfx.clear();
        self.trail.clear();
        let home = self.home_x();
        let rival = if home <= 0.5 { home + 0.2 } else { home - 0.2 };
        for (cursor, x) in self.cursors.iter_mut().zip([home, rival]) {
            cursor.at = [x, 0.8];
            cursor.buzz_in = 0.0;
            cursor.closeness = 0.0;
        }
        self.zone = self.random_below(self.zones.len());
        self.light = self.spot_in(self.zone);
        self.target = self.light;
        self.dwell = self.pace.dwell;
    }

    /// Where the player is along the picture, 0 to 1: where the controller was found in the
    /// room, or the middle. Player 1's cursor starts there and the score is written there.
    #[must_use]
    pub fn home_x(&self) -> f32 {
        self.kit
            .controller_location
            .as_ref()
            .filter(|at| at.confidence >= SURE_OF_PLAYER && at.stage_pos[0].is_finite())
            .map_or(0.5, |at| at.stage_pos[0] as f32)
            .clamp(0.1, 0.9)
    }

    /// The size in pixels to draw the game at: 540 tall and as wide as the picture's shape.
    #[must_use]
    pub fn frame_size(&self) -> (u32, u32) {
        let width = (FRAME_HEIGHT as f32 * self.aspect).round() as u32;
        (
            width.clamp(FRAME_HEIGHT / 2, FRAME_HEIGHT * 4) & !1,
            FRAME_HEIGHT,
        )
    }

    /// Where the round is.
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Where the light is.
    #[must_use]
    pub fn light(&self) -> [f32; 2] {
        self.light
    }

    /// Where player `n` (0 or 1)'s cursor is.
    #[must_use]
    pub fn cursor(&self, n: usize) -> [f32; 2] {
        self.cursors[n.min(1)].at
    }

    /// The player who won the round that is over (0 or 1), or `None`: a tie, a one-player
    /// round, or a round not over.
    #[must_use]
    pub fn winner(&self) -> Option<usize> {
        if self.phase != Phase::Over || !self.cursors[1].joined {
            return None;
        }
        match self.scores[0].cmp(&self.scores[1]) {
            std::cmp::Ordering::Greater => Some(0),
            std::cmp::Ordering::Less => Some(1),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// How many times [`Self::step`] has run.
    #[must_use]
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// A number that changes whenever what is drawn may have.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Takes the rumble queued for Player 1.
    pub fn take_rumble(&mut self) -> Option<RumblePulse> {
        self.pending_rumble[0].take()
    }

    /// Takes the rumble queued for Player 2.
    pub fn take_second_rumble(&mut self) -> Option<RumblePulse> {
        self.pending_rumble[1].take()
    }

    /// Takes the queued sound effects.
    pub fn take_sfx(&mut self) -> Vec<ArcadeSfx> {
        std::mem::take(&mut self.pending_sfx)
    }

    /// The score, the clock and what to tell the players.
    #[must_use]
    pub fn hud(&self) -> ArcadeHud {
        ArcadeHud {
            score: self.scores[0],
            high_score: self.best,
            wave: self.round,
            lives: 0,
            combo: 0,
            bricks_left: 0,
            door_unlocked: false,
            game_over: self.phase == Phase::Over,
            waiting_launch: self.phase == Phase::Ready,
            game: GameKind::LightChase,
            rival_score: self.cursors[1].joined.then_some(self.scores[1]),
            seconds_left: Some(self.time_left.max(0.0).ceil() as u32),
        }
    }

    /// Plays `dt` seconds (at most a 20th of one) with this frame's input.
    pub fn step(&mut self, dt: f32, input: ArcadeInput) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        self.steps += 1;
        self.revision += 1;
        self.clock += dt;
        for z in &mut self.zones {
            z.flash = (z.flash - dt * 3.0).max(0.0);
        }
        if input.restart {
            self.restart();
            return;
        }
        if input.player2.is_some() && !self.cursors[1].joined {
            self.cursors[1].joined = true;
            self.queue_sfx(ArcadeSfx::PowerUp);
        }
        let start = input.launch || input.player2.is_some_and(|aim| aim.launch);
        match self.phase {
            Phase::Over => {
                if start {
                    self.restart();
                }
            }
            Phase::Ready => {
                self.steer(dt, input);
                self.run_light(dt);
                if start {
                    self.phase = Phase::Running;
                    self.queue_sfx(ArcadeSfx::PaddleBounce);
                    for p in 0..2 {
                        if self.cursors[p].joined {
                            self.queue_rumble(p, RumblePulse::TAP);
                        }
                    }
                }
            }
            Phase::Running => {
                self.steer(dt, input);
                self.run_light(dt);
                self.escape = (self.escape - dt).max(0.0);
                self.try_catch();
                self.buzz(dt);
                self.time_left -= dt;
                if self.time_left <= 0.0 {
                    self.end_round();
                }
            }
        }
    }

    /// Moves the cursors: Player 1 by keys, then the stick, then a pointer; Player 2 by its
    /// stick.
    fn steer(&mut self, dt: f32, input: ArcadeInput) {
        let aspect = self.aspect;
        let reach = CURSOR_SPEED * dt;
        let keys = [
            f32::from(u8::from(input.right)) - f32::from(u8::from(input.left)),
            f32::from(u8::from(input.down)) - f32::from(u8::from(input.up)),
        ];
        let p1 = &mut self.cursors[0].at;
        if keys != [0.0, 0.0] {
            let len = keys[0].hypot(keys[1]);
            p1[0] += keys[0] / len * reach / aspect;
            p1[1] += keys[1] / len * reach;
        } else if input.axis_x.abs() > 0.01 || input.axis_y.abs() > 0.01 {
            p1[0] += input.axis_x.clamp(-1.0, 1.0) * reach / aspect;
            p1[1] -= input.axis_y.clamp(-1.0, 1.0) * reach;
        } else if input.pointer_x.is_some() || input.pointer_y.is_some() {
            let want = [
                input.pointer_x.unwrap_or(p1[0]),
                input.pointer_y.unwrap_or(p1[1]),
            ];
            let far = geom::apart(*p1, want, aspect);
            let k = if far > POINTER_SPEED * dt {
                POINTER_SPEED * dt / far
            } else {
                1.0
            };
            p1[0] += (want[0] - p1[0]) * k;
            p1[1] += (want[1] - p1[1]) * k;
        }
        if let Some(aim) = input.player2 {
            let p2 = &mut self.cursors[1].at;
            p2[0] += aim.axis_x.clamp(-1.0, 1.0) * reach / aspect;
            p2[1] -= aim.axis_y.clamp(-1.0, 1.0) * reach;
        }
        for c in &mut self.cursors {
            c.at = [
                c.at[0].clamp(EDGE, 1.0 - EDGE),
                c.at[1].clamp(EDGE, 1.0 - EDGE),
            ];
        }
    }

    /// Carries the light towards where it runs, or lets it rest there; rested, it picks the
    /// next place, on another surface when there is one.
    fn run_light(&mut self, dt: f32) {
        if self.dwell > 0.0 {
            self.dwell -= dt;
            if self.dwell <= 0.0 {
                self.dwell = 0.0;
                self.zone = if self.zones.len() > 1 {
                    (self.zone + 1 + self.random_below(self.zones.len() - 1)) % self.zones.len()
                } else {
                    0
                };
                self.target = self.spot_in(self.zone);
            }
            return;
        }
        let far = geom::apart(self.light, self.target, self.aspect);
        let reach = self.pace.light_speed * dt;
        if far <= reach {
            self.light = self.target;
            self.dwell = self.pace.dwell;
        } else {
            let k = reach / far;
            self.light[0] += (self.target[0] - self.light[0]) * k;
            self.light[1] += (self.target[1] - self.light[1]) * k;
        }
        self.trail.insert(0, self.light);
        self.trail.truncate(8);
    }

    /// Gives the light to the nearest joined cursor within reach of it, if any.
    fn try_catch(&mut self) {
        if self.escape > 0.0 {
            return;
        }
        let catcher = (0..2)
            .filter(|&p| self.cursors[p].joined)
            .map(|p| (p, geom::apart(self.cursors[p].at, self.light, self.aspect)))
            .filter(|&(_, d)| d <= self.pace.catch_radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(p, _)| p);
        let Some(p) = catcher else {
            return;
        };
        self.scores[p] += 1;
        self.best = self.best.max(self.scores[p]);
        self.escape = ESCAPE_TIME;
        self.queue_sfx(ArcadeSfx::PowerUp);
        self.queue_rumble(p, RumblePulse::BRICK);
        if let Some(z) = self.zones.get_mut(self.zone) {
            z.flash = 1.0;
        }
        // It escapes to the surface farthest from whoever caught it.
        let from = self.cursors[p].at;
        let aspect = self.aspect;
        self.zone = (0..self.zones.len())
            .max_by(|&a, &b| {
                let da = geom::apart(self.zones[a].centre(), from, aspect);
                let db = geom::apart(self.zones[b].centre(), from, aspect);
                da.total_cmp(&db)
            })
            .unwrap_or(0);
        self.light = self.spot_in(self.zone);
        self.target = self.light;
        self.dwell = self.pace.dwell;
        self.trail.clear();
        self.zones[self.zone].flash = 1.0;
    }

    /// Each joined pad buzzes when its cursor is near the light: harder and more often the
    /// nearer it is.
    fn buzz(&mut self, dt: f32) {
        for p in 0..2 {
            if !self.cursors[p].joined {
                continue;
            }
            let far = geom::apart(self.cursors[p].at, self.light, self.aspect);
            let close = (1.0 - far / BUZZ_RANGE).clamp(0.0, 1.0);
            self.cursors[p].closeness = close;
            self.cursors[p].buzz_in -= dt;
            if close > 0.0 && self.cursors[p].buzz_in <= 0.0 {
                self.cursors[p].buzz_in = BUZZ_EVERY * (1.0 - 0.6 * close);
                self.queue_rumble(p, buzz_pulse(close));
            }
        }
    }

    fn end_round(&mut self) {
        self.time_left = 0.0;
        self.phase = Phase::Over;
        self.queue_sfx(ArcadeSfx::WaveClear);
        match self.winner() {
            Some(p) => self.queue_rumble(p, RumblePulse::DOOR_BREACH),
            None => {
                for p in 0..2 {
                    if self.cursors[p].joined {
                        self.queue_rumble(p, RumblePulse::DOOR_BREACH);
                    }
                }
            }
        }
    }

    /// A place well inside surface `zone`, picked by the generator.
    fn spot_in(&mut self, zone: usize) -> [f32; 2] {
        let u = 0.2 + 0.6 * self.random();
        let v = 0.2 + 0.6 * self.random();
        self.zones
            .get(zone)
            .map_or([0.5, 0.5], |z| point_in(&z.corners, u, v))
    }

    /// The next number from the generator, `0..1`.
    fn random(&mut self) -> f32 {
        // xorshift64*: small, fast and the same everywhere.
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        let out = self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (out >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A whole number in `0..n` from the generator (`0` when `n` is nothing).
    fn random_below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        ((self.random() * n as f32) as usize).min(n - 1)
    }

    fn queue_sfx(&mut self, sfx: ArcadeSfx) {
        if self.pending_sfx.len() < 32 {
            self.pending_sfx.push(sfx);
        }
    }

    fn queue_rumble(&mut self, player: usize, pulse: RumblePulse) {
        let slot = &mut self.pending_rumble[player.min(1)];
        *slot = Some(match *slot {
            Some(prev) => prev.merge(pulse),
            None => pulse,
        });
    }
}

/// The buzz a pad feels at `close` (0 at the edge of the range, 1 on the light): stronger the
/// closer.
#[must_use]
pub fn buzz_pulse(close: f32) -> RumblePulse {
    let close = close.clamp(0.0, 1.0);
    let strength = 0.12 + 0.88 * close * close;
    RumblePulse::new(strength * 0.7, strength, 150)
}

impl super::RoomGame for LightChase {
    fn kind(&self) -> GameKind {
        GameKind::LightChase
    }
    fn step(&mut self, dt: f32, input: ArcadeInput) {
        LightChase::step(self, dt, input);
    }
    fn restart(&mut self) {
        LightChase::restart(self);
    }
    fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        LightChase::render_rgba(self, width, height, out);
    }
    fn frame_size(&self) -> (u32, u32) {
        LightChase::frame_size(self)
    }
    fn revision(&self) -> u64 {
        LightChase::revision(self)
    }
    fn steps(&self) -> u64 {
        LightChase::steps(self)
    }
    fn hud(&self) -> ArcadeHud {
        LightChase::hud(self)
    }
    fn take_rumble(&mut self) -> Option<RumblePulse> {
        LightChase::take_rumble(self)
    }
    fn take_second_rumble(&mut self) -> Option<RumblePulse> {
        LightChase::take_second_rumble(self)
    }
    fn take_sfx(&mut self) -> Vec<ArcadeSfx> {
        LightChase::take_sfx(self)
    }
    fn set_difficulty(&mut self, difficulty: Difficulty) {
        LightChase::set_difficulty(self, difficulty);
    }
    fn difficulty(&self) -> Difficulty {
        LightChase::difficulty(self)
    }
    fn home_x(&self) -> f32 {
        LightChase::home_x(self)
    }
    fn paddle_x(&self) -> f32 {
        self.cursors[0].at[0]
    }
}

#[cfg(test)]
mod tests;
