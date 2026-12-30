//! **Light Chase**: a light runs from one mapped surface to the next, resting on each for a
//! moment, and the players chase it with a cursor each. Touch it and it is caught: a point, a
//! thump in the hand, and it escapes to the surface farthest from whoever caught it. The pad
//! buzzes harder the closer its cursor gets, so the light can be found by feel. In a scanned
//! room it also runs along the real edges and hides behind the clutter (see `hide`). Up to eight
//! race for it, each with a pad; the round lasts a minute.
//!
//! Places are normalised stage coordinates and distances are in stage heights (see `geom`),
//! as in Room Breaker. Everything that looks random comes from a seeded generator, so a game
//! given the same steps plays the same way.

mod hide;
mod render;

use super::crowd::Choice;
use super::geom;
use super::players::{leader, seated, tally, MAX_PLAYERS};
use super::room::{ledges, Dark};
use super::table::{
    dark_boxes, frame_of, home_of, point_in, pointer_speed, push_cursor, starts, steer_cursor,
    CURSOR_SPEED, MAX_STEP, OWN_PANELS,
};
use super::types::SurfaceZone;
use super::{
    picture_shape, ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind, GameSound, Held,
};
use crate::game::{RumblePulse, StageKit};

/// How long a round lasts, in seconds.
pub const ROUND_SECONDS: f32 = 60.0;
/// How far from the light a pad starts to buzz, in stage heights.
pub const BUZZ_RANGE: f32 = 0.45;
/// The time between two buzzes right at the edge of the range; closer, they come faster.
const BUZZ_EVERY: f32 = 0.3;
/// How long the light cannot be caught after a catch, in seconds.
const ESCAPE_TIME: f32 = 0.4;
/// Two cursors whose distances from the light differ by less than this both catch it, in stage
/// heights.
const AS_NEAR: f32 = 0.002;
/// The light's radius, in stage heights.
pub(super) const LIGHT_RADIUS: f32 = 0.022;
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
    /// True while the player is in the game (Player 1 always is).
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
    /// What somebody last pressed something on.
    pub(super) held: Held,
    /// Where nothing is lit, `[left, top, right, bottom]`.
    pub(super) unlit: Vec<[f32; 4]>,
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
    /// Where it goes after that, the last first.
    way: Vec<hide::Stop>,
    /// How long it rests when it gets to `target`.
    rest: f32,
    /// What it can hide behind.
    dark: Dark,
    /// The ledges it can run along.
    ledges: Vec<[[f32; 2]; 2]>,
    /// Whether the room was scanned.
    scanned: bool,
    /// Seconds it still rests where it is.
    pub(super) dwell: f32,
    /// Seconds it still cannot be caught.
    pub(super) escape: f32,
    /// Where it was, newest first.
    pub(super) trail: Vec<[f32; 2]>,
    pub(super) cursors: [Cursor; MAX_PLAYERS],
    pub(super) scores: [u32; MAX_PLAYERS],
    pub(super) best: u32,
    pub(super) round: u32,
    pub(super) time_left: f32,
    pub(super) phase: Phase,
    rng: u64,
    pub(super) clock: f32,
    pending_rumble: [Option<RumblePulse>; MAX_PLAYERS],
    pending_sfx: Vec<GameSound>,
    steps: u64,
    revision: u64,
    difficulty: Difficulty,
    pub(super) pace: Pace,
    pub(super) crowd_speed_scale: f32,
    pub(super) crowd_speed_timer: f32,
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
            zones = super::room::good_places(kit)
                .into_iter()
                .map(SurfaceZone::upright)
                .collect();
        }
        if zones.is_empty() {
            zones = OWN_PANELS
                .iter()
                .map(|&b| SurfaceZone::upright(b))
                .collect();
        }
        let pace = Pace::of(Difficulty::Normal);
        let mut game = Self {
            kit: kit.clone(),
            held: Held::Keys,
            unlit: dark_boxes(kit),
            aspect: picture_shape(kit),
            zones,
            light: [0.5, 0.5],
            target: [0.5, 0.5],
            zone: 0,
            way: Vec::new(),
            rest: 0.0,
            dark: Dark::of(kit),
            ledges: ledges(kit, picture_shape(kit)),
            scanned: !kit.room_features.is_empty(),
            dwell: 0.0,
            escape: 0.0,
            trail: Vec::new(),
            cursors: [Cursor {
                at: [0.5, 0.8],
                joined: false,
                buzz_in: 0.0,
                closeness: 0.0,
            }; MAX_PLAYERS],
            scores: [0; MAX_PLAYERS],
            best: 0,
            round: 0,
            time_left: ROUND_SECONDS,
            phase: Phase::Ready,
            rng: SEED,
            clock: 0.0,
            pending_rumble: [None; MAX_PLAYERS],
            pending_sfx: Vec::new(),
            steps: 0,
            revision: 0,
            difficulty: Difficulty::Normal,
            pace,
            crowd_speed_scale: 1.0,
            crowd_speed_timer: 0.0,
        };
        game.cursors[0].joined = true;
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
    /// first surface, waiting for Launch. Whoever joined stays in.
    pub fn restart(&mut self) {
        self.revision += 1;
        self.round += 1;
        self.scores = [0; MAX_PLAYERS];
        self.time_left = ROUND_SECONDS;
        self.phase = Phase::Ready;
        self.escape = 0.0;
        self.pending_rumble = [None; MAX_PLAYERS];
        self.pending_sfx.clear();
        self.trail.clear();
        self.way.clear();
        let starts = starts(self.home_x());
        for (cursor, at) in self.cursors.iter_mut().zip(starts) {
            cursor.at = at;
            cursor.buzz_in = 0.0;
            cursor.closeness = 0.0;
        }
        self.zone = self.random_below(self.zones.len());
        self.light = self.spot_in(self.zone);
        self.target = self.light;
        self.dwell = self.pace.dwell;
        self.crowd_speed_scale = 1.0;
        self.crowd_speed_timer = 0.0;
    }

    /// Where the player is along the picture, 0 to 1: where the controller was found in the
    /// room, or the middle. Player 1's cursor starts there and the score is written there.
    #[must_use]
    pub fn home_x(&self) -> f32 {
        home_of(&self.kit)
    }

    /// The size in pixels to draw the game at: 540 tall and as wide as the picture's shape.
    #[must_use]
    pub fn frame_size(&self) -> (u32, u32) {
        frame_of(self.aspect)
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

    /// Where the cursor of player `n` (0 is Player 1) is.
    #[must_use]
    pub fn cursor(&self, n: usize) -> [f32; 2] {
        self.cursors[n.min(MAX_PLAYERS - 1)].at
    }

    /// Who is in the game.
    pub(super) fn here(&self) -> [bool; MAX_PLAYERS] {
        self.cursors.map(|c| c.joined)
    }

    /// The player who won the round that is over (0 is Player 1), or `None`: a tie, a
    /// one-player round, or a round not over.
    #[must_use]
    pub fn winner(&self) -> Option<usize> {
        leader(&self.scores, self.here()).filter(|_| self.phase == Phase::Over)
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

    /// Takes the rumble queued for `player` (0 is Player 1).
    pub fn take_player_rumble(&mut self, player: usize) -> Option<RumblePulse> {
        self.pending_rumble.get_mut(player)?.take()
    }

    /// Takes the queued sound effects.
    pub fn take_sounds(&mut self) -> Vec<GameSound> {
        std::mem::take(&mut self.pending_sfx)
    }

    /// The score, the clock and what to tell the players.
    #[must_use]
    pub fn hud(&self) -> ArcadeHud {
        ArcadeHud {
            score: self.scores[0],
            high_score: self.best,
            wave: self.round,
            game_over: self.phase == Phase::Over,
            waiting_launch: self.phase == Phase::Ready,
            rival_score: self.cursors[1].joined.then_some(self.scores[1]),
            scores: tally(&self.scores, self.here()),
            seconds_left: Some(self.time_left.max(0.0).ceil() as u32),
            ..ArcadeHud::of(GameKind::LightChase)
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
        self.held = input.held;
        for z in &mut self.zones {
            z.flash = (z.flash - dt * 3.0).max(0.0);
        }
        if self.crowd_speed_timer > 0.0 {
            self.crowd_speed_timer = (self.crowd_speed_timer - dt).max(0.0);
            if self.crowd_speed_timer == 0.0 {
                self.crowd_speed_scale = 1.0;
            }
        }
        if input.restart {
            self.restart();
            return;
        }
        if self.phase != Phase::Over {
            for p in 0..MAX_PLAYERS {
                let before = std::mem::replace(&mut self.cursors[p].joined, input.plays(p));
                if self.cursors[p].joined && !before {
                    self.queue_sfx(ArcadeSfx::PowerUp.by(p));
                }
            }
        }
        let start = input.somebody_pressed();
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
                    for p in seated(self.here()) {
                        self.queue_rumble(p, RumblePulse::TAP);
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

    /// Moves the cursors: Player 1 by keys, then the stick, then a pointer; the others by their
    /// sticks.
    fn steer(&mut self, dt: f32, input: ArcadeInput) {
        let pointing = pointer_speed(&input);
        steer_cursor(&mut self.cursors[0].at, &input, dt, self.aspect, pointing);
        for p in 1..MAX_PLAYERS {
            if let Some(aim) = input.aim(p) {
                push_cursor(
                    &mut self.cursors[p].at,
                    [aim.axis_x, aim.axis_y],
                    CURSOR_SPEED * dt,
                    self.aspect,
                );
            }
        }
    }

    /// Carries the light towards where it runs, or lets it rest there; rested, it picks the
    /// next place, on another surface when there is one.
    fn run_light(&mut self, dt: f32) {
        if self.dwell > 0.0 {
            self.dwell -= dt;
            if self.dwell <= 0.0 {
                self.dwell = 0.0;
                if self.next_stop() {
                    return;
                }
                let from = self.zone;
                self.zone = if self.zones.len() > 1 {
                    (self.zone + 1 + self.random_below(self.zones.len() - 1)) % self.zones.len()
                } else {
                    0
                };
                self.set_out(from);
            }
            return;
        }
        let far = geom::apart(self.light, self.target, self.aspect);
        let reach = self.pace.light_speed * self.crowd_speed_scale * dt;
        if far <= reach {
            self.light = self.target;
            self.dwell = self.rest;
            if self.dwell <= 0.0 && !self.next_stop() {
                self.dwell = self.pace.dwell;
            }
        } else {
            let k = reach / far;
            self.light[0] += (self.target[0] - self.light[0]) * k;
            self.light[1] += (self.target[1] - self.light[1]) * k;
        }
        self.trail.insert(0, self.light);
        self.trail.truncate(8);
    }

    /// Gives the light to the nearest joined cursor within reach of it, if any: to both, when
    /// two are as near.
    fn try_catch(&mut self) {
        if self.escape > 0.0 || self.hidden() {
            return;
        }
        let far: Vec<(usize, f32)> = seated(self.here())
            .map(|p| (p, geom::apart(self.cursors[p].at, self.light, self.aspect)))
            .filter(|&(_, d)| d <= self.pace.catch_radius)
            .collect();
        let Some(&(nearest, least)) = far.iter().min_by(|a, b| a.1.total_cmp(&b.1)) else {
            return;
        };
        for (p, _) in far.into_iter().filter(|&(_, d)| d - least < AS_NEAR) {
            self.scores[p] += 1;
            self.best = self.best.max(self.scores[p]);
            self.queue_rumble(p, RumblePulse::BRICK);
            self.queue_sfx(ArcadeSfx::PowerUp.by(p).at(self.light));
        }
        self.escape = ESCAPE_TIME;
        if let Some(z) = self.zones.get_mut(self.zone) {
            z.flash = 1.0;
        }
        // It escapes to the surface farthest from whoever caught it.
        let from = self.cursors[nearest].at;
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
        self.way.clear();
        self.trail.clear();
        self.zones[self.zone].flash = 1.0;
    }

    /// Each joined pad buzzes when its cursor is near the light: harder and more often the
    /// nearer it is.
    fn buzz(&mut self, dt: f32) {
        let hidden = self.hidden();
        for p in seated(self.here()) {
            let far = geom::apart(self.cursors[p].at, self.light, self.aspect);
            let close = if hidden {
                0.0
            } else {
                (1.0 - far / BUZZ_RANGE).clamp(0.0, 1.0)
            };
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
                for p in seated(self.here()) {
                    self.queue_rumble(p, RumblePulse::DOOR_BREACH);
                }
            }
        }
    }

    /// A place well inside surface `zone`, picked by the generator, and not behind clutter when
    /// a few tries find one.
    fn spot_in(&mut self, zone: usize) -> [f32; 2] {
        let mut spot = self.any_spot_in(zone);
        for _ in 0..8 {
            if !self.dark.covers(spot) {
                break;
            }
            spot = self.any_spot_in(zone);
        }
        spot
    }

    fn any_spot_in(&mut self, zone: usize) -> [f32; 2] {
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

    fn queue_sfx(&mut self, sfx: impl Into<GameSound>) {
        if self.pending_sfx.len() < 32 {
            self.pending_sfx.push(sfx.into());
        }
    }

    fn queue_rumble(&mut self, player: usize, pulse: RumblePulse) {
        let slot = &mut self.pending_rumble[player];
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
    fn would_do(&self) -> ArcadeInput {
        let mut input = super::games::pointing(if self.hidden() {
            self.target
        } else {
            self.light
        });
        input.launch = self.phase != Phase::Running;
        input
    }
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
    fn take_player_rumble(&mut self, player: usize) -> Option<RumblePulse> {
        LightChase::take_player_rumble(self, player)
    }
    fn take_sounds(&mut self) -> Vec<GameSound> {
        LightChase::take_sounds(self)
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
    fn crowd_choice(&self) -> Option<[Choice; 2]> {
        if self.phase != Phase::Running {
            return None;
        }
        Some([
            Choice::new("speed:fast", "Fast light").with_rgb([250, 204, 21]),
            Choice::new("speed:slow", "Slow light").with_rgb([94, 214, 196]),
        ])
    }
    fn apply_crowd_choice(&mut self, choice: &Choice) {
        if self.phase != Phase::Running {
            return;
        }
        match choice.id.as_str() {
            "speed:fast" => {
                self.crowd_speed_scale = 1.3;
                self.crowd_speed_timer = 10.0;
            }
            "speed:slow" => {
                self.crowd_speed_scale = 0.75;
                self.crowd_speed_timer = 10.0;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
