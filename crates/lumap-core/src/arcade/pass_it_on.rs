//! **Pass it on**: one controller goes from hand to hand round a ring of people while it ticks,
//! faster and faster. Whoever holds it at the bang is out, and the last one left wins. No
//! camera and no light bar is needed: whoever is handed the controller presses to take it, and
//! that is how the game knows who has it.
//!
//! Nothing flashes. The ticking is heard and felt, never seen; what moves on the wall is a dot
//! that goes round; and the bang is one slow swell of the holder's colour.

use super::players::{colour, draw_mark, MAX_PLAYERS};
use super::render::Canvas;
use super::table::{area, sides, table_game, Table, GOLD, LETTERS};
use super::{ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind};
use crate::game::{RumblePulse, StageKit};
use std::f32::consts::TAU;

/// The fewest it can go round.
const FEWEST: usize = 2;
/// How many it goes round until somebody chooses.
const USUAL: usize = 3;
/// How far a stick is pushed to change how many play.
const CHOOSES: f32 = 0.6;
/// How long somebody has it before it can be passed on, in seconds: one press twice does not
/// skip a player, and the colours on the wall change slower than twice a second.
const GRIP: f32 = 0.6;
/// Seconds between two ticks at the start of a round...
const SLOW_TICK: f32 = 1.0;
/// ...and right before the bang.
const QUICK_TICK: f32 = 0.28;
/// How often the dot goes round in a second at the start of a round...
const SLOW_TURN: f32 = 0.2;
/// ...and right before the bang.
const QUICK_TURN: f32 = 0.7;
/// How long the bang and who is out are shown, in seconds: time to hand the controller on.
const SHOWN: f32 = 2.0;
/// How long the bang's light takes to rise, in seconds.
const SWELL: f32 = 0.25;
/// How strong it gets, 0 to 1.
const BANG_LIGHT: f32 = 0.45;

/// Where a game is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for Launch, while how many play is chosen.
    Ready,
    /// It ticks.
    Ticking,
    /// It went off; this many seconds of showing it are left.
    Bang(f32),
    /// One is left.
    Over,
}

/// A game of Pass it on.
#[derive(Debug, Clone)]
pub struct PassItOn {
    table: Table,
    /// The place the ring is drawn on: the biggest.
    ring: usize,
    phase: Phase,
    /// How many it goes round, out or not.
    count: usize,
    still_in: [bool; MAX_PLAYERS],
    /// Who has the controller, or had it when it went off.
    holder: usize,
    /// How long they have had it, in seconds.
    held: f32,
    /// How long this round has run, and when it goes off.
    time: f32,
    length: f32,
    /// Seconds until the next tick.
    tick_in: f32,
    /// How far round the dot is, 0 to 1.
    turn: f32,
    bangs: u32,
    /// A stick or a key is held to choose: it chooses once.
    leaning: bool,
}

impl PassItOn {
    /// A game on the surfaces in `kit`, at [`Difficulty::Normal`].
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        let table = Table::new(kit, 1, 12);
        let size = |i: usize| area(&table.zones[i].corners, table.aspect);
        let ring = (0..table.zones.len()).max_by(|&a, &b| size(a).total_cmp(&size(b)));
        let ring = ring.unwrap_or(0);
        let mut game = Self {
            table,
            ring,
            phase: Phase::Ready,
            count: USUAL,
            still_in: [false; MAX_PLAYERS],
            holder: 0,
            held: 0.0,
            time: 0.0,
            length: 1.0,
            tick_in: 0.0,
            turn: 0.0,
            bangs: 0,
            leaning: true,
        };
        game.begin_again();
        game
    }

    fn begin_again(&mut self) {
        self.table.clear();
        self.phase = Phase::Ready;
        self.holder = 0;
        self.turn = 0.0;
        self.bangs = 0;
        // A stick still held from the game before chooses nothing.
        self.leaning = true;
        self.gather(self.count);
    }

    /// `count` people stand in the ring.
    fn gather(&mut self, count: usize) {
        self.count = count;
        self.still_in = std::array::from_fn(|p| p < count);
    }

    /// How many are still in.
    fn left(&self) -> usize {
        self.still_in.iter().filter(|&&on| on).count()
    }

    /// Who is next round the ring after the holder.
    fn next(&self) -> usize {
        (1..=MAX_PLAYERS)
            .map(|k| (self.holder + k) % MAX_PLAYERS)
            .find(|&p| self.still_in[p])
            .unwrap_or(self.holder)
    }

    /// How near the bang is, 0 to 1.
    fn near(&self) -> f32 {
        (self.time / self.length).clamp(0.0, 1.0)
    }

    fn play(&mut self, dt: f32, input: &ArcadeInput) {
        let pressed = input.somebody_pressed();
        match self.phase {
            Phase::Ready => {
                self.choose(input);
                // How long they took to start decides the draw, so no two evenings are alike.
                self.table.random();
                if pressed {
                    self.table.play_sfx(ArcadeSfx::Start);
                    self.begin_round();
                }
            }
            Phase::Ticking => {
                self.time += dt;
                self.held += dt;
                self.tick(dt);
                if self.time >= self.length {
                    self.go_off();
                } else if pressed && self.held >= GRIP {
                    self.pass();
                }
            }
            Phase::Bang(left) if left > dt => self.phase = Phase::Bang(left - dt),
            Phase::Bang(_) => self.after_bang(),
            Phase::Over => {
                if pressed {
                    self.begin_again();
                }
            }
        }
    }

    /// Left and right change how many play, one at a push.
    fn choose(&mut self, input: &ArcadeInput) {
        let keys = f32::from(i8::from(input.right) - i8::from(input.left));
        let push = if keys == 0.0 { input.axis_x } else { keys };
        if push.abs() <= CHOOSES {
            self.leaning = false;
            return;
        }
        if std::mem::replace(&mut self.leaning, true) {
            return;
        }
        let count = if push > 0.0 {
            self.count + 1
        } else {
            self.count - 1
        };
        self.gather(count.clamp(FEWEST, MAX_PLAYERS));
        self.table.play_sfx(ArcadeSfx::Tick);
    }

    /// Winds it up for whoever holds it now. Nobody is told when it goes off.
    fn begin_round(&mut self) {
        let [least, most] = match self.table.difficulty {
            Difficulty::Chill => [14.0, 26.0],
            Difficulty::Normal => [10.0, 20.0],
            Difficulty::Arcade => [6.0, 14.0],
        };
        self.length = least + (most - least) * self.table.random();
        self.time = 0.0;
        self.held = 0.0;
        self.tick_in = 0.0;
        self.phase = Phase::Ticking;
    }

    /// It ticks in the speakers and in the hand, and the dot goes on round.
    fn tick(&mut self, dt: f32) {
        let near = self.near();
        let turning = SLOW_TURN + (QUICK_TURN - SLOW_TURN) * near;
        self.turn = (self.turn + turning * dt).fract();
        self.tick_in -= dt;
        if self.tick_in > 0.0 {
            return;
        }
        self.tick_in = SLOW_TICK + (QUICK_TICK - SLOW_TICK) * near;
        self.table.play_sfx(ArcadeSfx::Tick);
        let strong = 0.3 + 0.4 * near;
        self.table
            .buzz(0, RumblePulse::new(0.5 * strong, strong, 70));
    }

    fn pass(&mut self) {
        self.holder = self.next();
        self.held = 0.0;
        self.table.buzz(0, RumblePulse::TAP);
        self.table.play_sfx(ArcadeSfx::PaddleBounce.by(self.holder));
    }

    fn go_off(&mut self) {
        self.bangs += 1;
        self.still_in[self.holder] = false;
        self.phase = Phase::Bang(SHOWN);
        self.table.buzz(0, RumblePulse::LIFE_LOST);
        let at = self.table.zones[self.ring].centre();
        self.table
            .play_sfx(ArcadeSfx::LifeLost.by(self.holder).at(at));
    }

    /// The next one round has it for another round, or has won.
    fn after_bang(&mut self) {
        self.holder = self.next();
        if self.left() > 1 {
            self.begin_round();
            return;
        }
        self.phase = Phase::Over;
        self.table.buzz(0, RumblePulse::DOOR_BREACH);
        self.table.play_sfx(ArcadeSfx::Winner.by(self.holder));
    }

    fn score(&self) -> ArcadeHud {
        ArcadeHud {
            wave: self.bangs,
            lives: self.left() as u32,
            game_over: self.phase == Phase::Over,
            waiting_launch: self.phase == Phase::Ready,
            ..ArcadeHud::of(GameKind::PassItOn)
        }
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        canvas.held = self.table.held;
        if self.phase != Phase::Ready {
            // Every surface says whose it is, faintly.
            for zone in &self.table.zones {
                let quad = zone.corners.map(|c| canvas.at(c));
                canvas.keep_to(quad);
                let half = (2.2 * canvas.unit()).max(1.0);
                canvas.outline(quad, half, colour(self.holder), 0.5);
            }
        }
        self.draw_ring(canvas);
        let whose = |does: &str| (colour(self.holder), format!("P{} {does}", self.holder + 1));
        let left = (LETTERS, format!("{} LEFT", self.left()));
        let top = match self.phase {
            Phase::Ready => {
                let many = format!("{} PLAYERS - LEFT RIGHT TO CHANGE", self.count);
                vec![(LETTERS, many)]
            }
            Phase::Ticking => vec![whose("HAS IT"), left],
            Phase::Bang(_) => vec![whose("IS OUT"), left],
            Phase::Over => vec![whose("WINS")],
        };
        self.table.draw_parts(canvas, &top);
        let won = format!("P{} WINS - PRESS R", self.holder + 1);
        let middle = match self.phase {
            Phase::Ready => Some("SPACE TO START"),
            Phase::Over => Some(won.as_str()),
            _ => None,
        };
        self.table.draw_middle(canvas, middle);
    }

    /// The ring of people, each by their own shape, with the holder's biggest and the dot
    /// going round inside; and the bang in the middle of it.
    fn draw_ring(&self, canvas: &mut Canvas<'_>) {
        canvas.clip = None;
        let zone = &self.table.zones[self.ring];
        let [wide, tall] = sides(&zone.corners, self.table.aspect);
        let radius = (0.36 * wide.min(tall)).clamp(0.06, 0.2);
        let middle = canvas.at(zone.centre());
        let ring = self.table.round(canvas, radius);
        let round = |turn: f32, k: f32| {
            let (sin, cos) = (TAU * (turn - 0.25)).sin_cos();
            [middle[0] + k * ring[0] * cos, middle[1] + k * ring[1] * sin]
        };
        let shown = if let Phase::Bang(left) = self.phase {
            let rise = ((SHOWN - left) / SWELL).min(1.0);
            let fall = (left / (SHOWN - SWELL)).min(1.0);
            let gain = BANG_LIGHT * rise * fall;
            canvas.glow(middle, ring, colour(self.holder), gain);
            left / SHOWN
        } else {
            1.0
        };
        canvas.ring(middle, ring, 1.2 * canvas.unit(), LETTERS, 0.3);
        for p in 0..self.count {
            let at = round(p as f32 / self.count as f32, 1.0);
            let has_it = p == self.holder && self.phase != Phase::Ready;
            // Whoever is out shrinks away while the bang is shown.
            let size = match (has_it, self.still_in[p]) {
                (true, _) => 0.026 * shown,
                (false, true) => 0.013,
                (false, false) => continue,
            };
            if has_it {
                let halo = self.table.round(canvas, 2.2 * size);
                canvas.glow(at, halo, colour(p), 0.4);
            }
            draw_mark(canvas, p, at, self.table.round(canvas, size));
        }
        if self.phase == Phase::Ticking {
            let dot = self.table.round(canvas, 0.008);
            canvas.disc(round(self.turn, 0.72), dot, GOLD, 0.9);
        }
    }

    /// The colour for the controller's light bar, when it has one: whose it is.
    fn glow(&self) -> Option<[u8; 3]> {
        (self.phase != Phase::Ready).then(|| colour(self.holder))
    }
}

table_game!(
    PassItOn,
    GameKind::PassItOn;
    fn light(&self, player: usize) -> Option<[u8; 3]> {
        self.glow().filter(|_| player == 0)
    }
);

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::table::tests::{room, rooms};
    use super::*;
    use crate::arcade::{GameSound, RoomGame};

    const DT: f32 = 0.05;

    fn game() -> PassItOn {
        PassItOn::from_stage_kit(&room(&[[0.05, 0.2, 0.1, 0.2], [0.3, 0.2, 0.4, 0.6]]))
    }

    fn press() -> ArcadeInput {
        ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        }
    }

    fn wait(g: &mut PassItOn, steps: usize) {
        for _ in 0..steps {
            g.step(DT, ArcadeInput::default());
        }
    }

    /// Nobody passes it on until it has gone off once more, and that has been shown: what was
    /// heard meanwhile.
    fn hold_on(g: &mut PassItOn) -> Vec<GameSound> {
        let bangs = g.hud().wave;
        let mut heard = Vec::new();
        while g.hud().wave == bangs || matches!(g.phase, Phase::Bang(_)) {
            g.step(DT, ArcadeInput::default());
            heard.extend(g.take_sounds());
        }
        heard
    }

    #[test]
    fn a_press_takes_it_and_the_light_bar_is_the_new_holders() {
        let mut g = game();
        assert!(g.hud().waiting_launch);
        assert_eq!(g.light(0), None);
        g.step(DT, press());
        assert_eq!(g.light(0), Some(colour(0)));
        assert_eq!(g.light(1), None, "there is one controller");
        g.step(DT, press());
        assert_eq!(g.light(0), Some(colour(0)), "a second press skips nobody");
        for next in [1, 2, 0] {
            wait(&mut g, 14);
            g.step(DT, press());
            assert_eq!(g.light(0), Some(colour(next)));
        }
    }

    #[test]
    fn whoever_holds_it_at_the_bang_is_out_and_the_last_one_wins() {
        let mut g = game();
        g.step(DT, press());
        assert_eq!(g.hud().lives, 3);
        let _ = hold_on(&mut g);
        assert_eq!(g.still_in[..3], [false, true, true]);
        assert_eq!((g.hud().lives, g.holder), (2, 1));
        // Round the ring past the one who is out.
        for next in [2, 1] {
            wait(&mut g, 14);
            g.step(DT, press());
            assert_eq!(g.holder, next);
        }
        let heard = hold_on(&mut g);
        assert!(g.hud().game_over);
        assert_eq!((g.hud().lives, g.hud().wave, g.holder), (1, 2, 2));
        assert!(heard.contains(&ArcadeSfx::Winner.by(2)), "{heard:?}");
        assert!(heard
            .iter()
            .any(|s| s.sfx == ArcadeSfx::LifeLost && s.player == Some(1)));
        g.step(DT, press());
        assert!(g.hud().waiting_launch);
        assert_eq!(g.hud().lives, 3, "as many again");
    }

    #[test]
    fn left_and_right_set_how_many_play_one_at_a_push() {
        let mut g = game();
        let push = |axis_x| ArcadeInput {
            axis_x,
            ..ArcadeInput::default()
        };
        g.step(DT, push(1.0));
        assert_eq!(g.hud().lives, 3, "held since before the game");
        g.step(DT, push(0.0));
        g.step(DT, push(1.0));
        g.step(DT, push(1.0));
        assert_eq!(g.hud().lives, 4, "one push is one more");
        for (axis_x, end) in [(1.0, 8), (-1.0, 2)] {
            for _ in 0..9 {
                g.step(DT, push(0.0));
                g.step(DT, push(axis_x));
            }
            assert_eq!(g.hud().lives, end);
        }
        g.step(DT, push(0.0));
        g.step(
            DT,
            ArcadeInput {
                right: true,
                ..ArcadeInput::default()
            },
        );
        assert_eq!(g.hud().lives, 3, "keys do it too");
        g.restart();
        assert_eq!(g.hud().lives, 3, "and it is kept");
    }

    #[test]
    fn it_ticks_faster_in_the_ear_and_in_the_hand_until_the_bang() {
        let mut g = game();
        g.step(DT, press());
        let _ = g.take_sounds();
        let mut ticks = Vec::new();
        while g.hud().wave == 0 {
            g.step(DT, ArcadeInput::default());
            let felt = g.take_rumble().is_some();
            if g.take_sfx().contains(&ArcadeSfx::Tick) {
                assert!(felt, "every tick is felt");
                ticks.push(g.steps());
            }
        }
        let gaps: Vec<u64> = ticks.windows(2).map(|t| t[1] - t[0]).collect();
        assert!(gaps[0] >= 18, "{gaps:?}");
        assert!(*gaps.last().unwrap() <= 8, "{gaps:?}");
        assert!(gaps.windows(2).all(|g| g[1] <= g[0] + 1), "{gaps:?}");
    }

    #[test]
    fn no_two_rounds_are_as_long_and_harder_ones_are_shorter() {
        for (difficulty, least, most) in [
            (Difficulty::Chill, 14.0, 26.0),
            (Difficulty::Normal, 10.0, 20.0),
            (Difficulty::Arcade, 6.0, 14.0),
        ] {
            let mut g = game();
            g.set_difficulty(difficulty);
            g.step(DT, press());
            let first = g.length;
            let from = g.steps();
            while g.hud().wave == 0 {
                g.step(DT, ArcadeInput::default());
            }
            let took = (g.steps() - from) as f32 * DT;
            assert!(
                (least - 0.1..most + 0.1).contains(&took),
                "{difficulty:?}: {took}"
            );
            while matches!(g.phase, Phase::Bang(_)) {
                g.step(DT, ArcadeInput::default());
            }
            assert_ne!(g.length, first);
        }
    }

    #[test]
    fn the_bang_is_a_slow_swell_and_never_a_flash() {
        let mut g = game();
        g.set_difficulty(Difficulty::Arcade);
        g.step(DT, press());
        let (w, h) = (320_usize, 180_usize);
        let mut buf = vec![0u8; w * h * 4];
        let (mut before, mut brightest) = (0, 0);
        while !g.hud().game_over {
            g.render_rgba(w as u32, h as u32, &mut buf);
            // The middle of the ring, where the bang is brightest.
            let i = ((h / 2) * w + w / 2) * 4;
            let now: i32 = buf[i..i + 3].iter().map(|&c| i32::from(c)).sum();
            assert!((now - before).abs() <= 60, "{before} to {now} in a step");
            brightest = brightest.max(now);
            before = now;
            g.step(DT, ArcadeInput::default());
        }
        assert!((120..=300).contains(&brightest), "{brightest}");
    }

    #[test]
    fn it_plays_and_draws_in_every_room_at_every_difficulty() {
        let mut buf = vec![0u8; 320 * 180 * 4];
        for kit in rooms() {
            for difficulty in Difficulty::ALL {
                let mut g = PassItOn::from_stage_kit(&kit);
                g.set_difficulty(difficulty);
                g.render_rgba(320, 180, &mut buf);
                assert!(buf.chunks_exact(4).any(|p| p[0] > 100));
                g.step(DT, press());
                for _ in 0..1500 {
                    g.step(DT, ArcadeInput::default());
                    if g.steps().is_multiple_of(50) {
                        g.render_rgba(320, 180, &mut buf);
                        assert!(buf.chunks_exact(4).any(|p| p[0] > 50));
                    }
                }
                assert!(g.hud().game_over, "one is left in the end");
                g.render_rgba(320, 180, &mut buf);
            }
        }
    }
}
