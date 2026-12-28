//! **Mote Fetch**: a calm one. The player aims and throws a ball of light in a lob that comes
//! down through the aim; it bounces on the room's real ledges, where a scan found them, and on
//! the tops of its surfaces, and Mote runs along
//! those ledges, hopping from one to the next, and brings it back. The score is fetches in a
//! row: a ball that leaves the stage starts the count again. The longer the row, the more the
//! aim sways. Several, each with a pad, take turns at throwing, for one
//! score.
//!
//! A camera player has no button, so a pointer held still for [`HOLD`] seconds throws.

use super::games::pointing;
use super::geom;
use super::players::{colour, seated};
use super::render::Canvas;
use super::table::{in_sight, table_game, Table, EDGE, GOLD, WHITE};
use super::{room, ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind};
use crate::game::{RumblePulse, StageKit};

/// The most surfaces whose tops are ledges.
const MOST: usize = 16;
/// A top that climbs more than this for its length is a slope a ball does not stay on.
const STEEP: f32 = 0.35;
/// How fast things fall, in stage heights a second, every second.
const GRAVITY: f32 = 1.6;
/// How far above the aim a throw turns to come down, in stage heights.
const OVER: f32 = 0.1;
/// Where the ball is thrown from, down the picture.
const HAND_Y: f32 = 0.97;
/// What a bounce keeps of the speed along the ledge and away from it.
const ALONG: f32 = 0.45;
const AWAY: f32 = 0.35;
/// A ball bouncing off slower than this rolls, and how quickly a rolling one slows down.
const ROLLS: f32 = 0.14;
const DRAG: f32 = 0.5;
/// How fast Mote runs and hops, in stage heights a second.
const RUN: f32 = 0.8;
const HOP: f32 = 1.3;
/// How long the lost ball is mourned before the next throw, in seconds.
const LOST: f32 = 1.4;
/// How long a pointer held still takes to throw, in seconds, and how far it may stray.
const HOLD: f32 = 1.2;
const STILL: f32 = 0.03;
const BALL: f32 = 0.013;
const FUR: [u8; 3] = [94, 214, 196];
const LEDGE: [u8; 3] = [70, 130, 150];

/// The top of a surface, its left end first.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ledge([[f32; 2]; 2]);

impl Ledge {
    /// How high it is at `x` (held to its ends).
    fn at(&self, x: f32) -> [f32; 2] {
        let [a, b] = self.0;
        let x = x.clamp(a[0], b[0]);
        let t = (x - a[0]) / (b[0] - a[0]).max(1e-6);
        [x, a[1] + (b[1] - a[1]) * t]
    }

    fn holds(&self, x: f32) -> bool {
        (self.0[0][0]..=self.0[1][0]).contains(&x)
    }
}

/// The ball: its place on the stage and its speed in stage heights a second.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ball {
    at: [f32; 2],
    speed: [f32; 2],
    /// The ledge it rolls along.
    on: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for the throw.
    Aim,
    /// The ball is in the air or rolling.
    Flying,
    /// Mote is on its way to the ball.
    Fetch,
    /// Mote has the ball and brings it back.
    Bring,
    /// The ball is gone; this many seconds until the next.
    Lost(f32),
}

/// A hop from one ledge to another.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hop {
    from: [f32; 2],
    to: [f32; 2],
    ledge: usize,
    time: f32,
    length: f32,
}

/// Mote: on ledge `ledge`, its feet at `at`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mote {
    ledge: usize,
    at: [f32; 2],
    hop: Option<Hop>,
    /// 1 looking right, -1 left.
    facing: f32,
    running: bool,
}

/// A game of Mote Fetch.
#[derive(Debug, Clone)]
pub struct MoteFetch {
    table: Table,
    ledges: Vec<Ledge>,
    phase: Phase,
    mote: Mote,
    ball: Ball,
    /// Where the ball is brought back to.
    home: (usize, f32),
    /// How many balls were thrown, the next thrower's turn with it.
    throws: u32,
    streak: u32,
    best: u32,
    /// Where a pointer rests, and for how long it has.
    rest: [f32; 2],
    rested: f32,
    /// It moved since the last throw: one left where it was does not throw again.
    moved: bool,
}

/// Where a ball can lie: on the real ledges `scanned` in the room, and on the tops of the
/// table's surfaces that are not one of those; when nowhere, on the tops of the boxes round the
/// surfaces.
fn find_ledges(table: &Table, scanned: Vec<[[f32; 2]; 2]>) -> Vec<Ledge> {
    let top = |corners: &[[f32; 2]; 4]| {
        // Whichever way round the corners go, the top is the side whose middle is highest.
        let (a, b) = (0..4)
            .map(|i| (corners[i], corners[(i + 1) % 4]))
            .min_by(|p, q| (p.0[1] + p.1[1]).total_cmp(&(q.0[1] + q.1[1])))?;
        let (a, b) = if a[0] <= b[0] { (a, b) } else { (b, a) };
        let (long, climb) = ((b[0] - a[0]) * table.aspect, (b[1] - a[1]).abs());
        (long > 0.03 && climb <= STEEP * long).then_some(Ledge([a, b]))
    };
    let tops = table.zones.iter().filter_map(|z| top(&z.corners));
    let tops: Vec<Ledge> = tops
        .filter(|t| !scanned.iter().any(|s| room::same_board(s, &t.0)))
        .collect();
    let ledges: Vec<Ledge> = scanned.into_iter().map(Ledge).chain(tops).collect();
    if !ledges.is_empty() {
        return ledges;
    }
    let boxed = |[x, y, w, _]: [f32; 4]| Ledge([[x, y], [x + w.max(0.03), y]]);
    table.zones.iter().map(|z| boxed(z.bounds)).collect()
}

impl MoteFetch {
    /// A game on the surfaces in `kit`, at [`Difficulty::Normal`].
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        let mut table = Table::new(kit, 1, MOST);
        let mut scanned = room::ledges(kit, table.aspect);
        // A ball thrown over a ledge this high would leave the picture.
        scanned.retain(|l| l.iter().all(|end| (0.1..0.94).contains(&end[1])));
        if kit.surfaces.is_empty() && !scanned.is_empty() {
            // Nothing is mapped, but the room has ledges: no made-up panels then.
            table.zones.clear();
            table.notice = Some("on the ledges the room scan found".to_string());
        }
        let ledges = find_ledges(&table, scanned);
        // Mote waits on the ledge nearest to the player.
        let player = [table.home, 1.0];
        let far = |l: &Ledge| geom::apart(l.at(player[0]), player, table.aspect);
        let ledge = (0..ledges.len())
            .min_by(|&a, &b| far(&ledges[a]).total_cmp(&far(&ledges[b])))
            .unwrap_or(0);
        let at = ledges[ledge].at(player[0]);
        let mut game = Self {
            table,
            ledges,
            phase: Phase::Aim,
            mote: Mote {
                ledge,
                at,
                hop: None,
                facing: 1.0,
                running: false,
            },
            ball: Ball {
                at: player,
                speed: [0.0; 2],
                on: None,
            },
            home: (ledge, at[0]),
            throws: 0,
            streak: 0,
            best: 0,
            rest: [0.5; 2],
            rested: 0.0,
            moved: false,
        };
        game.begin_again();
        game
    }

    fn begin_again(&mut self) {
        self.table.clear();
        // The aims start up among the surfaces, not at the player's feet.
        for hand in &mut self.table.hands {
            hand[1] = 0.4;
        }
        let (ledge, x) = self.home;
        self.mote = Mote {
            ledge,
            at: self.ledges[ledge].at(x),
            hop: None,
            facing: 1.0,
            running: false,
        };
        self.phase = Phase::Aim;
        self.throws = 0;
        self.streak = 0;
        self.rested = 0.0;
        self.moved = false;
        self.take_ball();
    }

    /// Puts the ball back in the player's hand.
    fn take_ball(&mut self) {
        self.ball = Ball {
            at: [self.table.home, HAND_Y],
            speed: [0.0; 2],
            on: None,
        };
    }

    /// Whose throw it is: everybody who plays, one after another.
    fn thrower(&self) -> usize {
        let turn = self.throws as usize % self.table.crowd().max(1);
        seated(self.table.here).nth(turn).unwrap_or(0)
    }

    fn play(&mut self, dt: f32, input: &ArcadeInput) {
        self.table.steer_in_turn(input, dt);
        self.table.seat(input);
        self.mote.running = false;
        match self.phase {
            Phase::Aim => {
                let who = self.thrower();
                let pressed = input.pressed(who);
                // Mote looks where the throw will go.
                self.mote.facing = (self.aim()[0] - self.mote.at[0]).signum();
                if pressed || self.held_still(dt, who, input) {
                    self.throw();
                }
            }
            Phase::Flying => {
                // It runs along under the ball while it flies.
                let x = self.ball.at[0];
                self.run_to(self.mote.ledge, x, dt);
                self.fly(dt);
            }
            Phase::Fetch => {
                let (ledge, x) = (self.ball.on.unwrap_or(self.home.0), self.ball.at[0]);
                if self.run_to(ledge, x, dt) {
                    self.phase = Phase::Bring;
                    self.table.play_sfx(ArcadeSfx::BrickBreak.at(self.ball.at));
                }
            }
            Phase::Bring => {
                let (ledge, x) = self.home;
                if self.run_to(ledge, x, dt) {
                    self.fetched();
                }
            }
            Phase::Lost(left) if left > dt => {
                self.phase = Phase::Lost(left - dt);
                let (ledge, x) = self.home;
                self.run_to(ledge, x, dt);
            }
            Phase::Lost(_) => {
                self.phase = Phase::Aim;
                self.take_ball();
            }
        }
    }

    /// Whether a pointer has rested long enough to throw.
    fn held_still(&mut self, dt: f32, who: usize, input: &ArcadeInput) -> bool {
        let at = self.table.hands[who];
        let pointing = who == 0 && (input.pointer_x.is_some() || input.pointer_y.is_some());
        if !pointing || geom::apart(at, self.rest, self.table.aspect) > STILL {
            self.rest = at;
            self.rested = 0.0;
            self.moved |= pointing;
            return false;
        }
        if !self.moved {
            return false;
        }
        self.rested += dt;
        self.rested >= HOLD
    }

    /// Where the throw would come down: the thrower's cursor, swaying more the longer the row.
    fn aim(&self) -> [f32; 2] {
        let [each, most] = match self.table.difficulty {
            Difficulty::Chill => [0.0, 0.0],
            Difficulty::Normal => [0.004, 0.05],
            Difficulty::Arcade => [0.008, 0.09],
        };
        let sway = (each * self.streak as f32).min(most);
        let t = self.table.clock;
        let at = self.table.hands[self.thrower()];
        [
            (at[0] + sway * (1.7 * t).sin() / self.table.aspect).clamp(EDGE, 1.0 - EDGE),
            (at[1] + 0.6 * sway * (2.3 * t).sin()).clamp(EDGE, 0.9),
        ]
    }

    /// How fast the ball leaves the hand to come down through `aim`, and how long it takes.
    fn lob(&self, aim: [f32; 2]) -> ([f32; 2], f32) {
        let up = (2.0 * GRAVITY * (HAND_Y - aim[1] + OVER)).sqrt();
        let time = up / GRAVITY + (2.0 * OVER / GRAVITY).sqrt();
        let across = (aim[0] - self.table.home) * self.table.aspect / time;
        ([across, -up], time)
    }

    fn throw(&mut self) {
        self.take_ball();
        self.ball.speed = self.lob(self.aim()).0;
        self.phase = Phase::Flying;
        self.rested = 0.0;
        self.moved = false;
        let who = self.thrower();
        self.table
            .play_sfx(ArcadeSfx::PortalWarp.by(who).at(self.ball.at));
        self.table.buzz(who, RumblePulse::TAP);
        self.throws += 1;
    }

    /// Moves the ball: through the air, on and off ledges, along them until it lies still.
    fn fly(&mut self, dt: f32) {
        let aspect = self.table.aspect;
        if let Some(on) = self.ball.on {
            let slower = DRAG * dt;
            let v = self.ball.speed[0];
            let x = self.ball.at[0] + v * dt / aspect;
            if self.ledges[on].holds(x) {
                self.ball.at = self.ledges[on].at(x);
                self.ball.speed[0] = v.signum() * (v.abs() - slower).max(0.0);
                if self.ball.speed[0] == 0.0 {
                    self.phase = Phase::Fetch;
                }
                return;
            }
            // Over the edge.
            self.ball.on = None;
            self.ball.at[0] = x;
        }
        let from = self.ball.at;
        let [vx, vy] = self.ball.speed;
        let to = [
            from[0] + vx * dt / aspect,
            from[1] + vy * dt + 0.5 * GRAVITY * dt * dt,
        ];
        self.ball.speed[1] += GRAVITY * dt;
        self.ball.at = to;
        if let Some((i, at)) = self.lands(from, to) {
            self.ball.at = at;
            self.table.zones_flash(&self.ledges[i]);
            let away = AWAY * self.ball.speed[1];
            self.ball.speed[0] *= ALONG;
            if away < ROLLS {
                self.ball.on = Some(i);
                self.ball.speed[1] = 0.0;
            } else {
                self.ball.speed[1] = -away;
                // Clear of the ledge, so the next fall lands on it again.
                self.ball.at[1] -= 1e-4;
                self.table
                    .play_sfx(ArcadeSfx::PaddleBounce.at(self.ball.at));
            }
            return;
        }
        if !(0.0..=1.0).contains(&to[0]) || to[1] > 1.02 {
            self.phase = Phase::Lost(LOST);
            self.streak = 0;
            self.table.play_sfx(ArcadeSfx::LifeLost);
            self.table.buzz_all(RumblePulse::LIFE_LOST);
        }
    }

    /// The first ledge a ball falling from `from` to `to` meets, and where.
    fn lands(&self, from: [f32; 2], to: [f32; 2]) -> Option<(usize, [f32; 2])> {
        if to[1] <= from[1] {
            return None;
        }
        let meets = |l: &Ledge| {
            // How far above the ledge's line it is at each end of the step.
            let [a, b] = l.0;
            let climb = (b[1] - a[1]) / (b[0] - a[0]).max(1e-6);
            let above = |p: [f32; 2]| a[1] + climb * (p[0] - a[0]) - p[1];
            let (before, after) = (above(from), above(to));
            if before < 0.0 || after >= 0.0 {
                return None;
            }
            let t = before / (before - after);
            let x = from[0] + (to[0] - from[0]) * t;
            l.holds(x).then(|| (t, l.at(x)))
        };
        self.ledges
            .iter()
            .enumerate()
            .filter_map(|(i, l)| meets(l).map(|(t, at)| (t, i, at)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i, at)| (i, at))
    }

    /// Takes Mote towards `x` on ledge `ledge`: along its own to where the other is nearest,
    /// over in a hop, and along that. Returns whether it is there.
    fn run_to(&mut self, ledge: usize, x: f32, dt: f32) -> bool {
        let aspect = self.table.aspect;
        if let Some(mut hop) = self.mote.hop {
            hop.time += dt;
            if hop.time < hop.length {
                let t = hop.time / hop.length;
                let rise = 0.06 + 0.15 * geom::apart(hop.from, hop.to, aspect);
                self.mote.at = [
                    hop.from[0] + (hop.to[0] - hop.from[0]) * t,
                    hop.from[1] + (hop.to[1] - hop.from[1]) * t - rise * 4.0 * t * (1.0 - t),
                ];
                self.mote.hop = Some(hop);
            } else {
                self.mote.at = hop.to;
                self.mote.ledge = hop.ledge;
                self.mote.hop = None;
            }
            return false;
        }
        let here = self.ledges[self.mote.ledge];
        let there = self.ledges[ledge];
        let goal = if ledge == self.mote.ledge {
            here.at(x)
        } else {
            let [a, b] = there.0;
            here.at((a[0] + b[0]) * 0.5)
        };
        let far = geom::apart(self.mote.at, goal, aspect);
        let reach = RUN * dt;
        if far > reach {
            self.mote.facing = (goal[0] - self.mote.at[0]).signum();
            let x = self.mote.at[0] + (goal[0] - self.mote.at[0]) * reach / far;
            self.mote.at = here.at(x);
            self.mote.running = true;
            return false;
        }
        self.mote.at = goal;
        if ledge == self.mote.ledge {
            return true;
        }
        let to = there.at(goal[0]);
        self.mote.facing = if to[0] < goal[0] { -1.0 } else { 1.0 };
        self.mote.hop = Some(Hop {
            from: goal,
            to,
            ledge,
            time: 0.0,
            length: 0.25 + geom::apart(goal, to, aspect) / HOP,
        });
        false
    }

    /// The ball is back: one more in the row.
    fn fetched(&mut self) {
        self.streak += 1;
        self.best = self.best.max(self.streak);
        self.phase = Phase::Aim;
        self.take_ball();
        self.table.play_sfx(if self.streak.is_multiple_of(5) {
            ArcadeSfx::WaveClear
        } else {
            ArcadeSfx::PowerUp
        });
        self.table.buzz_all(RumblePulse::BRICK);
    }

    fn score(&self) -> ArcadeHud {
        ArcadeHud {
            score: self.streak,
            high_score: self.best,
            wave: self.throws,
            waiting_launch: self.phase == Phase::Aim,
            ..ArcadeHud::of(GameKind::MoteFetch)
        }
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        for zone in &self.table.zones {
            let quad = zone.corners.map(|c| canvas.at(c));
            canvas.outline(quad, unit.max(1.0), LEDGE, 0.3 + 0.4 * zone.flash);
        }
        for ledge in &self.ledges {
            let [a, b] = ledge.0.map(|p| canvas.at(p));
            canvas.line(a, b, 2.2 * unit, LEDGE, 0.95);
        }
        if self.phase == Phase::Aim {
            self.draw_aim(canvas);
        }
        self.draw_mote(canvas);
        let carried = matches!(self.phase, Phase::Bring);
        if !matches!(self.phase, Phase::Lost(_)) {
            let lifted = if carried {
                // In its mouth.
                [
                    self.mote.at[0] + 0.03 * self.mote.facing / self.table.aspect,
                    self.mote.at[1] - 0.022,
                ]
            } else {
                [self.ball.at[0], self.ball.at[1] - BALL]
            };
            let at = canvas.at(lifted);
            let r = self.table.round(canvas, BALL);
            canvas.glow(at, r.map(|v| v * 3.0), GOLD, 0.6);
            canvas.disc(at, r, GOLD, 1.0);
        }
        let mut top = format!("FETCHED {}   BEST {}", self.streak, self.best);
        if self.table.crowd() > 1 && self.phase == Phase::Aim {
            top = format!("P{} THROWS   {top}", self.thrower() + 1);
        }
        let middle = match self.phase {
            Phase::Aim if self.throws == 0 => Some("SPACE TO THROW"),
            Phase::Lost(_) => Some("LOST IT"),
            _ => None,
        };
        self.table.draw_words(canvas, &top, middle);
    }

    /// The way the ball will fly, in dots, and the aim at the end of it.
    fn draw_aim(&self, canvas: &mut Canvas<'_>) {
        let aim = self.aim();
        let rgb = colour(self.thrower());
        let ([vx, vy], time) = self.lob(aim);
        let dot = self.table.round(canvas, 0.004);
        for k in 1..24_u8 {
            let t = time * f32::from(k) / 24.0;
            let at = canvas.at([
                self.table.home + vx * t / self.table.aspect,
                HAND_Y + vy * t + 0.5 * GRAVITY * t * t,
            ]);
            canvas.disc(at, dot, rgb, 0.8);
        }
        let at = canvas.at(in_sight(&self.table.dark, aim, self.table.aspect));
        let ring = self.table.round(canvas, 0.026);
        canvas.ring(at, ring, 1.8 * canvas.unit(), rgb, 0.95);
        if self.rested > 0.0 {
            // How long the pointer has rested: a ring closing in on the aim.
            let left = 1.0 - self.rested / HOLD;
            let r = self.table.round(canvas, 0.026 + 0.05 * left);
            canvas.ring(at, r, 1.5 * canvas.unit(), WHITE, 0.9);
        }
    }

    /// Mote: a round glowing body with ears, eyes, a tail and feet that run.
    fn draw_mote(&self, canvas: &mut Canvas<'_>) {
        let m = self.mote;
        let sad = matches!(self.phase, Phase::Lost(_));
        let stride = if m.running {
            (self.table.clock * 22.0).sin()
        } else {
            0.0
        };
        let bob = if m.running {
            0.003 * stride.abs()
        } else {
            0.0015 * (self.table.clock * 2.5).sin()
        };
        // A point `x` ahead of Mote and `y` above its feet, in stage heights.
        let spot = |x: f32, y: f32| {
            [
                m.at[0] + x * m.facing / self.table.aspect,
                m.at[1] - y - bob,
            ]
        };
        let unit = canvas.unit();
        let body = self.table.round(canvas, 0.024);
        let middle = canvas.at(spot(0.0, 0.028));
        canvas.glow(middle, body.map(|v| v * 2.2), FUR, 0.35);
        for (side, swing) in [(-0.011, stride), (0.011, -stride)] {
            let (a, b) = (spot(side, 0.012), spot(side + 0.008 * swing, 0.002));
            let (a, b) = (canvas.at(a), canvas.at(b));
            canvas.line(a, b, 2.4 * unit, FUR, 1.0);
        }
        let wag = 0.008 * (self.table.clock * if sad { 1.0 } else { 9.0 }).sin();
        let (a, b) = (spot(-0.02, 0.026), spot(-0.038, 0.04 + wag));
        let (a, b) = (canvas.at(a), canvas.at(b));
        canvas.line(a, b, 2.6 * unit, FUR, 1.0);
        let ears = if sad { 0.044 } else { 0.064 };
        for x in [-0.006, 0.014] {
            let (a, b) = (spot(x, 0.042), spot(x - 0.004, ears));
            let (a, b) = (canvas.at(a), canvas.at(b));
            canvas.line(a, b, 2.8 * unit, FUR, 1.0);
        }
        canvas.disc(middle, body, FUR, 1.0);
        let eye = self.table.round(canvas, 0.0055);
        let pupil = self.table.round(canvas, 0.003);
        for x in [0.004, 0.016] {
            let at = canvas.at(spot(x, 0.034));
            canvas.disc(at, eye, WHITE, 1.0);
            let at = canvas.at(spot(x + 0.0015, if sad { 0.032 } else { 0.034 }));
            canvas.disc(at, pupil, [0, 0, 0], 1.0);
        }
    }
}

impl Table {
    /// Lights up the surface whose top `ledge` is.
    fn zones_flash(&mut self, ledge: &Ledge) {
        let mid = ledge.at((ledge.0[0][0] + ledge.0[1][0]) * 0.5);
        if let Some(i) = self.under(mid) {
            self.zones[i].flash = 1.0;
        }
    }
}

impl MoteFetch {
    /// A throw onto each ledge in turn.
    fn next_move(&self) -> ArcadeInput {
        let ledge = &self.ledges[self.throws as usize % self.ledges.len()];
        let [a, b] = ledge.0;
        let goal = [(a[0] + b[0]) * 0.5, ((a[1] + b[1]) * 0.5).min(0.9)];
        let mut input = pointing(goal);
        let near = geom::apart(self.table.hands[0], goal, self.table.aspect) < 0.02;
        input.launch = self.phase == Phase::Aim && near;
        input
    }
}

table_game!(
    MoteFetch,
    GameKind::MoteFetch;
    fn would_do(&self) -> ArcadeInput {
        self.next_move()
    }
);

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::table::tests::{room, rooms};
    use super::*;
    use crate::arcade::{PadAim, RoomGame};

    const DT: f32 = 1.0 / 60.0;

    /// A wide shelf low in the middle and two higher ones either side.
    fn game() -> MoteFetch {
        MoteFetch::from_stage_kit(&room(&[
            [0.05, 0.3, 0.25, 0.1],
            [0.35, 0.7, 0.3, 0.1],
            [0.7, 0.3, 0.25, 0.1],
        ]))
    }

    fn press() -> ArcadeInput {
        ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        }
    }

    /// Throws at `at` and plays until the next throw waits.
    fn throw_at(g: &mut MoteFetch, at: [f32; 2], input: ArcadeInput) {
        let who = g.thrower();
        g.table.hands[who] = at;
        g.step(DT, input);
        assert_eq!(g.phase, Phase::Flying);
        let idle = ArcadeInput {
            launch: false,
            player2: input.player2.map(|_| PadAim::default()),
            ..ArcadeInput::default()
        };
        for _ in 0..60 * 40 {
            g.step(DT, idle);
            if g.phase == Phase::Aim {
                return;
            }
        }
        panic!("never came back: {:?} {:?} {:?}", g.phase, g.ball, g.mote);
    }

    #[test]
    fn a_ball_on_a_ledge_is_fetched_and_one_off_the_stage_ends_the_row() {
        let mut g = game();
        g.set_difficulty(Difficulty::Chill);
        assert!(g.hud().waiting_launch);
        assert_eq!(g.home, (1, 0.5), "by the player");
        for (n, at) in [[0.15, 0.3], [0.5, 0.7], [0.85, 0.3]]
            .into_iter()
            .enumerate()
        {
            throw_at(&mut g, at, press());
            assert_eq!(g.hud().score, n as u32 + 1);
            assert_eq!((g.mote.ledge, g.mote.at), (1, [0.5, 0.7]), "back home");
        }
        assert!(g.take_sfx().contains(&ArcadeSfx::PowerUp));
        assert!(g.take_rumble().is_some());
        // Between the shelves there is nothing to land on.
        throw_at(&mut g, [0.325, 0.5], press());
        assert_eq!((g.hud().score, g.hud().high_score), (0, 3));
        assert!(!g.hud().game_over, "it just goes on");
        assert!(g.take_sfx().contains(&ArcadeSfx::LifeLost));
        g.restart();
        assert_eq!((g.hud().wave, g.hud().high_score), (0, 3));
    }

    #[test]
    fn the_lob_comes_down_through_the_aim() {
        let g = game();
        for aim in [[0.1, 0.2], [0.9, 0.85], [0.5, 0.02]] {
            let ([vx, vy], t) = g.lob(aim);
            let x = g.table.home + vx * t / g.table.aspect;
            let y = HAND_Y + vy * t + 0.5 * GRAVITY * t * t;
            assert!((x - aim[0]).abs() < 1e-4 && (y - aim[1]).abs() < 1e-4);
            assert!(vy + GRAVITY * t > 0.0, "on its way down");
        }
    }

    #[test]
    fn a_ball_passes_a_ledge_from_below_and_rolls_off_its_end() {
        let mut g = game();
        g.ball = Ball {
            at: [0.5, 0.75],
            speed: [0.0, -1.0],
            on: None,
        };
        g.phase = Phase::Flying;
        g.fly(0.05);
        g.fly(0.05);
        assert!(g.ball.at[1] < 0.7, "through it from beneath");
        g.ball = Ball {
            at: [0.64, 0.7],
            speed: [0.6, 0.0],
            on: Some(1),
        };
        for _ in 0..300 {
            g.fly(DT);
        }
        assert!(matches!(g.phase, Phase::Lost(_)));
    }

    #[test]
    fn the_aim_sways_more_the_longer_the_row_but_not_at_chill() {
        let reach = |difficulty: Difficulty, streak: u32| {
            let mut g = game();
            g.set_difficulty(difficulty);
            g.streak = streak;
            let mut far = 0.0_f32;
            for k in 0..200_u8 {
                g.table.clock = f32::from(k) * 0.1;
                far = far.max(geom::apart(g.aim(), g.table.hands[0], g.table.aspect));
            }
            far
        };
        assert_eq!(reach(Difficulty::Chill, 50), 0.0);
        assert!(reach(Difficulty::Normal, 1) < reach(Difficulty::Normal, 8));
        assert!(reach(Difficulty::Normal, 500) < 0.07, "it stays playable");
        assert!(reach(Difficulty::Normal, 8) < reach(Difficulty::Arcade, 8));
    }

    #[test]
    fn a_pointer_held_still_throws() {
        let mut g = game();
        let point = ArcadeInput {
            pointer_x: Some(0.2),
            pointer_y: Some(0.3),
            ..ArcadeInput::default()
        };
        let mut steps = 0;
        while g.phase == Phase::Aim {
            g.step(DT, point);
            steps += 1;
            assert!(steps < 300);
        }
        assert!(steps as f32 * DT > HOLD);
        // Left where it is, it does not throw again.
        for _ in 0..60 * 30 {
            g.step(DT, point);
        }
        assert_eq!((g.phase, g.hud().wave), (Phase::Aim, 1));
        // With no pointer nothing is thrown by waiting.
        let mut g = game();
        for _ in 0..300 {
            g.step(DT, ArcadeInput::default());
        }
        assert_eq!(g.phase, Phase::Aim);
    }

    #[test]
    fn two_pads_take_turns() {
        let mut g = game();
        g.set_difficulty(Difficulty::Chill);
        let both = |launch, theirs| ArcadeInput {
            launch,
            player2: Some(PadAim {
                launch: theirs,
                ..PadAim::default()
            }),
            ..ArcadeInput::default()
        };
        g.step(DT, both(false, true));
        assert_eq!(g.phase, Phase::Aim, "Player 1 throws first");
        throw_at(&mut g, [0.5, 0.7], both(true, false));
        assert_eq!(g.thrower(), 1);
        g.step(DT, both(true, false));
        assert_eq!(g.phase, Phase::Aim, "now it is Player 2's");
        throw_at(&mut g, [0.15, 0.3], both(false, true));
        assert_eq!((g.thrower(), g.hud().score), (0, 2));
        assert!(g.take_second_rumble().is_some());
    }

    #[test]
    fn a_group_throws_in_the_order_of_its_seats_and_a_leaver_is_passed_over() {
        let mut g = game();
        g.set_difficulty(Difficulty::Chill);
        let mut input = ArcadeInput::default();
        input.more[1] = Some(PadAim::default());
        input.more[4] = Some(PadAim::default());
        let mut order = Vec::new();
        for _ in 0..4 {
            g.step(DT, input);
            assert_eq!(g.phase, Phase::Aim);
            let who = g.thrower();
            order.push(who);
            let mut press = input;
            if who == 0 {
                press.launch = true;
            } else {
                press.more[who - 2] = Some(PadAim {
                    launch: true,
                    ..PadAim::default()
                });
            }
            g.table.hands[who] = [0.5, 0.7];
            g.step(DT, press);
            for _ in 0..60 * 40 {
                if g.phase == Phase::Aim {
                    break;
                }
                g.step(DT, input);
            }
        }
        assert_eq!(order, [0, 3, 6, 0]);
        // Player 4 goes: the turn is somebody's who is here.
        input.more[1] = None;
        g.step(DT, input);
        assert!([0, 6].contains(&g.thrower()));
    }

    #[test]
    fn it_runs_along_the_rooms_real_ledges() {
        use super::super::room::tests::feature;
        // No surface at all, one shelf: Mote lives on the shelf.
        let mut kit = room(&[]);
        kit.surfaces.clear();
        kit.room_features = vec![feature("ledge", [0.2, 0.6, 0.6, 0.01])];
        let mut g = MoteFetch::from_stage_kit(&kit);
        assert_eq!(g.ledges, [Ledge([[0.2, 0.6], [0.8, 0.6]])]);
        assert!(g.notice().unwrap().contains("ledges"));
        throw_at(
            &mut g,
            [0.5, 0.55],
            ArcadeInput {
                launch: true,
                ..ArcadeInput::default()
            },
        );
        assert_eq!(g.hud().score, 1);
        let mut buf = vec![0u8; 320 * 180 * 4];
        g.render_rgba(320, 180, &mut buf);
        // A surface that stands on the shelf keeps its own top; one whose top is the shelf does
        // not make a second ledge of it.
        let mut kit = room(&[[0.3, 0.3, 0.2, 0.3], [0.2, 0.61, 0.6, 0.2]]);
        kit.room_features = vec![feature("ledge", [0.2, 0.6, 0.6, 0.01])];
        assert_eq!(MoteFetch::from_stage_kit(&kit).ledges.len(), 2);
    }

    #[test]
    fn steep_tops_are_no_ledges_unless_there_is_nothing_else() {
        let mut kit = room(&[[0.1, 0.3, 0.2, 0.2], [0.6, 0.3, 0.2, 0.2]]);
        let lean = [[0.1, 0.5], [0.3, 0.1], [0.4, 0.5], [0.2, 0.9]];
        kit.surfaces[0].corners = lean;
        assert_eq!(MoteFetch::from_stage_kit(&kit).ledges.len(), 1);
        kit.surfaces[1].corners = lean;
        let g = MoteFetch::from_stage_kit(&kit);
        assert_eq!(g.ledges.len(), 2);
        assert!(g.ledges.iter().all(|l| l.0[0][1] == l.0[1][1]));
    }

    #[test]
    fn it_plays_and_draws_in_every_room() {
        let mut buf = vec![0u8; 320 * 180 * 4];
        for kit in rooms() {
            let mut g = MoteFetch::from_stage_kit(&kit);
            assert!(!g.ledges.is_empty() && g.ledges.len() <= MOST);
            for i in 0..g.ledges.len() {
                let [a, b] = g.ledges[i].0;
                let middle = g.ledges[i].at((a[0] + b[0]) * 0.5);
                throw_at(&mut g, middle, press());
                g.render_rgba(320, 180, &mut buf);
            }
            assert_eq!(g.hud().wave as usize, g.ledges.len());
            // Each moment of a throw can be drawn.
            g.rested = 0.5;
            g.step(DT, press());
            for _ in 0..600 {
                g.step(DT, ArcadeInput::default());
                if g.steps().is_multiple_of(20) {
                    g.render_rgba(320, 180, &mut buf);
                    assert!(buf.chunks_exact(4).any(|p| p[1] > 150));
                }
            }
        }
    }
}
