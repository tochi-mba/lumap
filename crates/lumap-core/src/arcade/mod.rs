//! Built-in projection-mapped arcade game: **Room Breaker**.
//!
//! Turns calibrated room surfaces from a [`StageKit`] into playable game geometry:
//! architectural surfaces become neon brick banks, `"portal"` surfaces become linked warp
//! portals, and `"door"` surfaces become an unlockable Boss Vault Door. Renders directly into a
//! pure `#000000` black RGBA buffer so unmapped projector pixels never glow on the wall.

mod render;

use crate::game::{RumblePulse, StageKit};

/// Base ball speed in normalised stage units per second.
const BASE_BALL_SPEED: f32 = 0.62;
/// Maximum ball speed after portal boosts.
const MAX_BALL_SPEED: f32 = 1.15;
/// Ball collision radius in normalised stage width units.
const BALL_RADIUS: f32 = 0.011;
/// Paddle vertical centre in normalised stage coordinates.
const PADDLE_Y: f32 = 0.91;
/// Paddle half-height in normalised stage coordinates.
const PADDLE_HALF_H: f32 = 0.012;
/// Default paddle width.
const BASE_PADDLE_W: f32 = 0.16;
/// Widened paddle width during a `WidePaddle` power-up.
const WIDE_PADDLE_W: f32 = 0.25;
/// Maximum simultaneous balls in multiball.
const MAX_BALLS: usize = 4;

/// Semantic arcade sound events emitted by [`RoomBreaker::step`] and drained via
/// [`RoomBreaker::take_sfx`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArcadeSfx {
    /// Ball bounced cleanly off the paddle (or cracked a multi-hit brick).
    PaddleBounce,
    /// Brick shattered.
    BrickBreak,
    /// Ball warped through a linked room portal.
    PortalWarp,
    /// Final brick cleared while a Boss Vault Door is present.
    DoorUnlock,
    /// Ball entered an unlocked Boss Vault Door.
    DoorBreach,
    /// Wave cleared.
    WaveClear,
    /// Ball fell below the bottom edge.
    LifeLost,
    /// Player caught a falling power capsule.
    PowerUp,
}

impl ArcadeSfx {
    /// All sound effect variants in stable order.
    pub const ALL: [Self; 8] = [
        Self::PaddleBounce,
        Self::BrickBreak,
        Self::PortalWarp,
        Self::DoorUnlock,
        Self::DoorBreach,
        Self::WaveClear,
        Self::LifeLost,
        Self::PowerUp,
    ];
}

/// Per-frame player controls passed to [`RoomBreaker::step`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ArcadeInput {
    /// Move paddle left (`A`, `ArrowLeft`, or D-pad Left).
    pub left: bool,
    /// Move paddle right (`D`, `ArrowRight`, or D-pad Right).
    pub right: bool,
    /// Analog left-stick steering in `-1.0..=1.0` (`DS4Windows` / `XInput`).
    pub axis_x: f32,
    /// Launch ball from paddle (`Space` or Cross / A).
    pub launch: bool,
    /// Restart after game over (`R` or Options / Start).
    pub restart: bool,
    /// Optional normalised pointer X (`0..=1`) from DS4 touchpad or camera tracking.
    pub pointer_x: Option<f32>,
}

/// Read-only HUD snapshot for the editor UI card and tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArcadeHud {
    /// Current score.
    pub score: u32,
    /// Best score seen in this session.
    pub high_score: u32,
    /// Current wave (1-based).
    pub wave: u32,
    /// Remaining lives.
    pub lives: u32,
    /// Current hit streak multiplier.
    pub combo: u32,
    /// Alive bricks remaining in this wave.
    pub bricks_left: usize,
    /// True once all bricks are cleared and a Boss Door is ready to breach.
    pub door_unlocked: bool,
    /// True when all lives are lost.
    pub game_over: bool,
    /// True while a ball sits on the paddle waiting for Launch.
    pub waiting_launch: bool,
}

#[derive(Debug, Clone)]
pub(super) struct SurfaceZone {
    pub bounds: [f32; 4],
    pub corners: [[f32; 2]; 4],
    pub flash: f32,
}

#[derive(Debug, Clone)]
pub(super) struct Brick {
    pub rect: [f32; 4],
    pub color: [u8; 3],
    pub hp: u8,
    pub alive: bool,
    pub bank_index: usize,
}

#[derive(Debug, Clone)]
pub(super) struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub stuck: bool,
    pub warp_cooldown: f32,
    pub trail: [(f32, f32); 6],
    pub trail_len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PowerKind {
    Wide,
    Multi,
    Slow,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PowerCapsule {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub kind: PowerKind,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [u8; 3],
}

/// Playable room-aware breakout + portal + boss-door game state.
#[derive(Debug, Clone)]
pub struct RoomBreaker {
    pub(super) kit: StageKit,
    pub(super) banks: Vec<SurfaceZone>,
    pub(super) portals: Vec<SurfaceZone>,
    pub(super) doors: Vec<SurfaceZone>,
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
    pub(super) pending_sfx: Vec<ArcadeSfx>,
}

impl RoomBreaker {
    /// Builds a new game directly from the calibrated surfaces in `kit`.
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
            let b = [0.16, 0.14, 0.68, 0.30];
            banks.push(SurfaceZone {
                bounds: b,
                corners: [
                    [b[0], b[1]],
                    [b[0] + b[2], b[1]],
                    [b[0] + b[2], b[1] + b[3]],
                    [b[0], b[1] + b[3]],
                ],
                flash: 0.0,
            });
        }

        let mut game = Self {
            kit: kit.clone(),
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
        };
        game.populate_bricks();
        game.reset_ball();
        game
    }

    /// Resets score, wave, lives, bricks, and ball while keeping the calibrated room layout.
    pub fn restart(&mut self) {
        self.score = 0;
        self.wave = 1;
        self.lives = 3;
        self.combo = 0;
        self.bricks_broken_total = 0;
        self.wide_timer = 0.0;
        self.paddle_w = BASE_PADDLE_W;
        self.paddle_x = 0.5;
        self.game_over = false;
        self.pending_rumble = None;
        self.pending_sfx.clear();
        self.capsules.clear();
        self.particles.clear();
        self.populate_bricks();
        self.reset_ball();
    }

    /// Takes and clears any queued haptic pulse emitted during simulation steps.
    pub fn take_rumble(&mut self) -> Option<RumblePulse> {
        self.pending_rumble.take()
    }

    /// Takes and clears any queued [`ArcadeSfx`] events emitted during simulation steps.
    pub fn take_sfx(&mut self) -> Vec<ArcadeSfx> {
        std::mem::take(&mut self.pending_sfx)
    }

    fn queue_sfx(&mut self, sfx: ArcadeSfx) {
        if self.pending_sfx.len() < 32 {
            self.pending_sfx.push(sfx);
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
        }
    }

    /// Advances the simulation by `dt` seconds.
    pub fn step(&mut self, dt: f32, input: ArcadeInput) {
        let dt = dt.clamp(0.0, 0.05);
        self.clock += dt;
        self.decay_effects(dt);

        if self.game_over {
            if input.restart {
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
        self.step_balls(dt);
        self.step_capsules(dt);

        if self.bricks.iter().all(|b| !b.alive) && self.doors.is_empty() {
            self.advance_wave(false);
        }
    }

    fn populate_bricks(&mut self) {
        self.bricks.clear();
        let palette = [
            [232, 111, 44],
            [56, 189, 248],
            [250, 204, 21],
            [74, 222, 128],
            [244, 114, 182],
        ];
        for (bank_idx, bank) in self.banks.iter().enumerate() {
            let [bx, by, bw, bh] = bank.bounds;
            let cols = ((bw * 22.0).round() as usize).clamp(2, 7);
            let rows = ((bh * 18.0).round() as usize).clamp(2, 5);
            let pad_x = (bw * 0.06).max(0.004);
            let pad_y = (bh * 0.08).max(0.004);
            let inner_w = (bw - 2.0 * pad_x).max(0.02);
            let inner_h = (bh - 2.0 * pad_y).max(0.02);
            let gap = 0.004;
            let cell_w =
                ((inner_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(0.01);
            let cell_h =
                ((inner_h - gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(0.01);
            for r in 0..rows {
                for c in 0..cols {
                    let x = bx + pad_x + c as f32 * (cell_w + gap);
                    let y = by + pad_y + r as f32 * (cell_h + gap);
                    if y + cell_h > PADDLE_Y - 0.12 {
                        continue;
                    }
                    let hp = if self.wave >= 2 && r == 0 { 2 } else { 1 };
                    let color = palette[(bank_idx + r) % palette.len()];
                    self.bricks.push(Brick {
                        rect: [x, y, cell_w, cell_h],
                        color,
                        hp,
                        alive: true,
                        bank_index: bank_idx,
                    });
                }
            }
        }
    }

    fn reset_ball(&mut self) {
        self.balls.clear();
        self.balls.push(Ball {
            x: self.paddle_x,
            y: PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS - 0.004,
            vx: 0.24,
            vy: -BASE_BALL_SPEED,
            stuck: true,
            warp_cooldown: 0.0,
            trail: [(self.paddle_x, PADDLE_Y); 6],
            trail_len: 0,
        });
    }

    fn decay_effects(&mut self, dt: f32) {
        if self.wide_timer > 0.0 {
            self.wide_timer = (self.wide_timer - dt).max(0.0);
            if self.wide_timer == 0.0 {
                self.paddle_w = BASE_PADDLE_W;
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
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    fn update_paddle(&mut self, dt: f32, input: ArcadeInput) {
        let half = self.paddle_w * 0.5;
        let dir = (i32::from(input.right) - i32::from(input.left)) as f32;
        if dir != 0.0 {
            self.paddle_x += dir * 0.95 * dt;
        } else if input.axis_x.abs() > 0.01 {
            self.paddle_x += input.axis_x.clamp(-1.0, 1.0) * 1.05 * dt;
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

    fn launch_stuck_balls(&mut self) {
        let speed =
            (BASE_BALL_SPEED + 0.04 * (self.wave.saturating_sub(1) as f32)).min(MAX_BALL_SPEED);
        for b in &mut self.balls {
            if b.stuck {
                b.stuck = false;
                let angle = ((self.paddle_x - 0.5) * 1.1).clamp(-0.65, 0.65);
                b.vx = speed * angle.sin() + if angle.abs() < 0.05 { 0.18 } else { 0.0 };
                b.vy = -(speed * angle.cos()).abs().max(0.35);
            }
        }
    }

    fn step_balls(&mut self, dt: f32) {
        let mut advance_via_door = false;
        let bricks_left = self.bricks.iter().filter(|b| b.alive).count();
        let half_pad = self.paddle_w * 0.5;

        for idx in 0..self.balls.len() {
            if self.balls[idx].stuck {
                continue;
            }
            self.balls[idx].warp_cooldown = (self.balls[idx].warp_cooldown - dt).max(0.0);
            let (ox, oy) = (self.balls[idx].x, self.balls[idx].y);
            let tlen = self.balls[idx].trail_len.min(5);
            for t in (1..=tlen).rev() {
                self.balls[idx].trail[t] = self.balls[idx].trail[t - 1];
            }
            self.balls[idx].trail[0] = (ox, oy);
            self.balls[idx].trail_len = (tlen + 1).min(6);

            self.balls[idx].x += self.balls[idx].vx * dt;
            self.balls[idx].y += self.balls[idx].vy * dt;

            if self.balls[idx].x < BALL_RADIUS {
                self.balls[idx].x = BALL_RADIUS;
                self.balls[idx].vx = self.balls[idx].vx.abs();
            } else if self.balls[idx].x > 1.0 - BALL_RADIUS {
                self.balls[idx].x = 1.0 - BALL_RADIUS;
                self.balls[idx].vx = -self.balls[idx].vx.abs();
            }
            if self.balls[idx].y < BALL_RADIUS + 0.04 {
                self.balls[idx].y = BALL_RADIUS + 0.04;
                self.balls[idx].vy = self.balls[idx].vy.abs();
            }

            let bx = self.balls[idx].x;
            let by = self.balls[idx].y;
            if self.balls[idx].vy > 0.0
                && by + BALL_RADIUS >= PADDLE_Y - PADDLE_HALF_H
                && by - BALL_RADIUS <= PADDLE_Y + PADDLE_HALF_H
                && (bx - self.paddle_x).abs() <= half_pad + BALL_RADIUS
            {
                let offset = ((bx - self.paddle_x) / half_pad).clamp(-1.0, 1.0);
                let speed = (self.balls[idx].vx.hypot(self.balls[idx].vy)).max(BASE_BALL_SPEED);
                let angle = offset * 1.12;
                self.balls[idx].vx = speed * angle.sin();
                self.balls[idx].vy = -(speed * angle.cos()).abs().max(0.28);
                self.balls[idx].y = PADDLE_Y - PADDLE_HALF_H - BALL_RADIUS - 0.002;
                self.combo = 0;
                self.spawn_sparks(bx, PADDLE_Y - PADDLE_HALF_H, [232, 111, 44], 6);
                self.queue_rumble(RumblePulse::TAP);
                self.queue_sfx(ArcadeSfx::PaddleBounce);
            }

            self.collide_ball_bricks(idx);
            self.collide_ball_portals(idx);

            let (dx, dy) = (self.balls[idx].x, self.balls[idx].y);
            if let Some(di) = self
                .doors
                .iter()
                .position(|d| rect_circle_hit(dx, dy, BALL_RADIUS, d.bounds))
            {
                let door_bounds = self.doors[di].bounds;
                self.doors[di].flash = 1.0;
                if bricks_left == 0 {
                    advance_via_door = true;
                    self.spawn_sparks(dx, dy, [250, 204, 21], 18);
                    self.queue_rumble(RumblePulse::DOOR_BREACH);
                    self.queue_sfx(ArcadeSfx::DoorBreach);
                } else {
                    reflect_rect(&mut self.balls[idx], door_bounds);
                    self.spawn_sparks(dx, dy, [148, 163, 184], 5);
                    self.queue_rumble(RumblePulse::LOCKED_DOOR);
                }
            }
        }

        self.balls.retain(|b| b.y <= 1.0 + BALL_RADIUS * 2.0);
        if advance_via_door {
            self.advance_wave(true);
            return;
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
        }
    }

    fn collide_ball_portals(&mut self, idx: usize) {
        if self.balls[idx].warp_cooldown > 0.0 {
            return;
        }
        let (px, py) = (self.balls[idx].x, self.balls[idx].y);
        let Some(pi) = self
            .portals
            .iter()
            .position(|p| point_in_rect(px, py, p.bounds))
        else {
            return;
        };
        let next = (pi + 1) % self.portals.len();
        let dest = self.portals[next].bounds;
        self.portals[pi].flash = 1.0;
        self.portals[next].flash = 1.0;
        self.balls[idx].warp_cooldown = 0.5;
        if self.portals.len() >= 2 {
            self.balls[idx].x = dest[0] + dest[2] * 0.5;
            self.balls[idx].y = dest[1] + dest[3] * 0.5;
        } else {
            self.balls[idx].vy = -self.balls[idx].vy;
        }
        self.balls[idx].vx = (self.balls[idx].vx * 1.08).clamp(-MAX_BALL_SPEED, MAX_BALL_SPEED);
        self.balls[idx].vy = (self.balls[idx].vy * 1.08).clamp(-MAX_BALL_SPEED, MAX_BALL_SPEED);
        self.add_score(100);
        let (nx, ny) = (self.balls[idx].x, self.balls[idx].y);
        self.spawn_sparks(px, py, [56, 189, 248], 10);
        self.spawn_sparks(nx, ny, [244, 114, 182], 12);
        self.queue_rumble(RumblePulse::PORTAL);
        self.queue_sfx(ArcadeSfx::PortalWarp);
    }

    fn collide_ball_bricks(&mut self, ball_idx: usize) {
        let (bx, by) = (self.balls[ball_idx].x, self.balls[ball_idx].y);
        let hit = self
            .bricks
            .iter()
            .position(|b| b.alive && rect_circle_hit(bx, by, BALL_RADIUS, b.rect));
        let Some(bi) = hit else {
            return;
        };
        let rect = self.bricks[bi].rect;
        let color = self.bricks[bi].color;
        let bank_idx = self.bricks[bi].bank_index;
        reflect_rect(&mut self.balls[ball_idx], rect);

        self.bricks[bi].hp = self.bricks[bi].hp.saturating_sub(1);
        if self.bricks[bi].hp == 0 {
            self.bricks[bi].alive = false;
            self.bricks_broken_total += 1;
            self.combo += 1;
            self.add_score(50 * self.combo.min(5));
            self.queue_rumble(RumblePulse::BRICK);
            self.queue_sfx(ArcadeSfx::BrickBreak);
            if self.bricks.iter().all(|b| !b.alive) && !self.doors.is_empty() {
                self.queue_sfx(ArcadeSfx::DoorUnlock);
            }
            if let Some(bank) = self.banks.get_mut(bank_idx) {
                bank.flash = 1.0;
            }
            self.spawn_sparks(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5, color, 10);
            if self.bricks_broken_total.is_multiple_of(5) {
                let kind = match (self.bricks_broken_total / 5) % 3 {
                    0 => PowerKind::Wide,
                    1 => PowerKind::Multi,
                    _ => PowerKind::Slow,
                };
                self.capsules.push(PowerCapsule {
                    x: rect[0] + rect[2] * 0.5,
                    y: rect[1] + rect[3] * 0.5,
                    vy: 0.32,
                    kind,
                });
            }
        } else {
            self.add_score(20);
            self.queue_rumble(RumblePulse::TAP);
            self.queue_sfx(ArcadeSfx::PaddleBounce);
            self.spawn_sparks(bx, by, [255, 255, 255], 4);
        }
    }

    fn step_capsules(&mut self, dt: f32) {
        let half_pad = self.paddle_w * 0.5;
        let mut caught = Vec::new();
        for c in &mut self.capsules {
            c.y += c.vy * dt;
            if (c.y - PADDLE_Y).abs() <= PADDLE_HALF_H + 0.018
                && (c.x - self.paddle_x).abs() <= half_pad + 0.018
            {
                caught.push(*c);
            }
        }
        self.capsules.retain(|c| {
            c.y <= 1.03
                && !((c.y - PADDLE_Y).abs() <= PADDLE_HALF_H + 0.018
                    && (c.x - self.paddle_x).abs() <= half_pad + 0.018)
        });
        for c in caught {
            self.add_score(75);
            self.queue_sfx(ArcadeSfx::PowerUp);
            match c.kind {
                PowerKind::Wide => {
                    self.paddle_w = WIDE_PADDLE_W;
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

fn point_in_rect(x: f32, y: f32, r: [f32; 4]) -> bool {
    x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
}

fn rect_circle_hit(cx: f32, cy: f32, radius: f32, r: [f32; 4]) -> bool {
    let nx = cx.clamp(r[0], r[0] + r[2]);
    let ny = cy.clamp(r[1], r[1] + r[3]);
    let dx = cx - nx;
    let dy = cy - ny;
    dx * dx + dy * dy <= radius * radius
}

fn reflect_rect(ball: &mut Ball, r: [f32; 4]) {
    let cx = r[0] + r[2] * 0.5;
    let cy = r[1] + r[3] * 0.5;
    let dx = (ball.x - cx) / (r[2] * 0.5).max(0.001);
    let dy = (ball.y - cy) / (r[3] * 0.5).max(0.001);
    if dx.abs() > dy.abs() {
        ball.vx = if dx >= 0.0 {
            ball.vx.abs()
        } else {
            -ball.vx.abs()
        };
    } else {
        ball.vy = if dy >= 0.0 {
            ball.vy.abs()
        } else {
            -ball.vy.abs()
        };
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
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

        let target = game.bricks[0].rect;
        game.balls[0].x = target[0] + target[2] * 0.5;
        game.balls[0].y = target[1] + target[3] + BALL_RADIUS * 0.5;
        game.balls[0].vx = 0.0;
        game.balls[0].vy = -0.5;
        game.step(0.02, ArcadeInput::default());
        assert!(game.hud().score >= 50);
        assert_eq!(game.hud().bricks_left, initial_bricks - 1);
        assert_eq!(game.take_rumble(), Some(RumblePulse::BRICK));
        assert_eq!(game.take_rumble(), None);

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
        let target = game.bricks[0].rect;
        game.balls[0].x = target[0] + target[2] * 0.5;
        game.balls[0].y = target[1] + target[3] + BALL_RADIUS * 0.5;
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
}
