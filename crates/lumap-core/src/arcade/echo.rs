//! **Echo the Room**: the surfaces flash one after another, each with its own note and its own
//! shake of the controller, and the player plays the flashes back by going to each surface and
//! pressing. Every round adds one more step; a wrong surface ends the run. Several play it as a
//! relay: each step is the next player's.
//!
//! A camera player has no button, so a pointer held on a surface for [`HOLD`] seconds presses
//! it, once, until it has been moved off.

use super::games::pointing;
use super::geom;
use super::players::{colour, seated};
use super::render::Canvas;
use super::table::{table_game, Table, GOLD, WHITE};
use super::{ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind};
use crate::game::{RumblePulse, StageKit};

/// As many places as there are notes to tell them apart by.
const MOST: usize = ArcadeSfx::ECHO.len();
/// Fewer than this is no puzzle.
const LEAST: usize = 3;
/// How long a pointer held on a surface takes to press it, in seconds.
const HOLD: f32 = 1.0;
/// The breath before a sequence is shown, in seconds.
const BREATH: f32 = 0.9;

/// Each place's colour.
const COLOURS: [[u8; 3]; MOST] = [
    [255, 150, 90],
    [94, 214, 196],
    [178, 132, 255],
    [255, 126, 168],
    [196, 226, 110],
    [130, 170, 255],
];
/// Each place's shake: the heavy motor, the light one, and how often they pulse a second.
const SHAKES: [[f32; 3]; MOST] = [
    [0.9, 0.0, 0.0],
    [0.0, 0.9, 0.0],
    [0.7, 0.7, 12.0],
    [0.9, 0.2, 6.0],
    [0.2, 0.9, 20.0],
    [0.8, 0.8, 0.0],
];

/// Where a run is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for Launch.
    Ready,
    /// The breath before the sequence: this many seconds of it are left.
    Breath(f32),
    /// The sequence is shown: `left` seconds of this step, the dark after it included.
    Showing { step: usize, left: f32 },
    /// The player's turn: `next` steps are done.
    Turn { next: usize },
    /// The wrong surface was pressed; this was the right one.
    Over { wanted: usize },
}

/// A pointer held on a surface.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Hold {
    on: Option<usize>,
    time: f32,
    /// It pressed already, or was there before the turn began: it must leave first.
    spent: bool,
}

/// A game of Echo the Room.
#[derive(Debug, Clone)]
pub struct EchoTheRoom {
    table: Table,
    order: Vec<usize>,
    phase: Phase,
    hold: Hold,
    repeated: u32,
    best: u32,
}

/// How long a step is lit, and how long the dark after it is, in seconds.
fn pace(difficulty: Difficulty, steps: usize) -> [f32; 2] {
    let [lit, dark] = match difficulty {
        Difficulty::Chill => [0.65, 0.3],
        Difficulty::Normal => [0.45, 0.2],
        Difficulty::Arcade => [0.28, 0.12],
    };
    // Longer sequences are played a little faster.
    let quick = (1.0 - 0.03 * steps as f32).max(0.6);
    [lit * quick, dark]
}

impl EchoTheRoom {
    /// A game on the surfaces in `kit`, at [`Difficulty::Normal`].
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        Self {
            table: Table::new(kit, LEAST, MOST),
            order: Vec::new(),
            phase: Phase::Ready,
            hold: Hold::default(),
            repeated: 0,
            best: 0,
        }
    }

    fn begin_again(&mut self) {
        self.table.clear();
        self.order.clear();
        self.phase = Phase::Ready;
        self.hold = Hold::default();
        self.repeated = 0;
    }

    fn play(&mut self, dt: f32, input: &ArcadeInput) {
        self.table.steer_in_turn(input, dt);
        if !matches!(self.phase, Phase::Over { .. }) {
            self.table.seat(input);
        }
        match self.phase {
            Phase::Ready => {
                if input.somebody_pressed() {
                    self.grow();
                }
            }
            Phase::Breath(left) if left > dt => self.phase = Phase::Breath(left - dt),
            Phase::Breath(_) => self.show(0),
            Phase::Showing { step, left } => self.keep_showing(step, left - dt),
            Phase::Turn { next } => self.listen(next, dt, input),
            Phase::Over { .. } => {
                if input.somebody_pressed() {
                    self.begin_again();
                }
            }
        }
    }

    /// Whose step `next` is: the players take them one after another, and another begins each
    /// round.
    fn up(&self, next: usize) -> usize {
        let turn = (self.repeated as usize + next) % self.table.crowd().max(1);
        seated(self.table.here).nth(turn).unwrap_or(0)
    }

    /// One more step, on another surface than the last, and a breath before it is shown.
    fn grow(&mut self) {
        let n = self.table.zones.len();
        let place = match self.order.last() {
            Some(last) => (last + 1 + self.table.random_below(n - 1)) % n,
            None => self.table.random_below(n),
        };
        self.order.push(place);
        self.phase = Phase::Breath(BREATH);
    }

    fn show(&mut self, step: usize) {
        let [lit, dark] = pace(self.table.difficulty, self.order.len());
        self.sound(self.order[step]);
        self.phase = Phase::Showing {
            step,
            left: lit + dark,
        };
    }

    fn keep_showing(&mut self, step: usize, left: f32) {
        if left > 0.0 {
            self.phase = Phase::Showing { step, left };
        } else if step + 1 < self.order.len() {
            self.show(step + 1);
        } else {
            self.phase = Phase::Turn { next: 0 };
            // A hand already resting on a surface has not chosen it.
            self.hold = Hold {
                on: self.table.under(self.table.hands[self.up(0)]),
                time: 0.0,
                spent: true,
            };
        }
    }

    /// Lets a place light up, sound and shake.
    fn sound(&mut self, place: usize) {
        self.table.zones[place].flash = 1.0;
        let at = self.table.zones[place].centre();
        self.table.play_sfx(ArcadeSfx::ECHO[place].at(at));
        let [heavy, light, rate] = SHAKES[place];
        self.table
            .buzz_all(RumblePulse::with_rate(heavy, light, 240, rate));
    }

    fn listen(&mut self, next: usize, dt: f32, input: &ArcadeInput) {
        let who = self.up(next);
        let here = self.table.under(self.table.hands[who]);
        let pointing = who == 0 && (input.pointer_x.is_some() || input.pointer_y.is_some());
        if here != self.hold.on {
            self.hold = Hold {
                on: here,
                ..Hold::default()
            };
        }
        if !pointing {
            self.hold.time = 0.0;
        } else if !self.hold.spent && here.is_some() {
            self.hold.time += dt;
        }
        let held = self.hold.time >= HOLD;
        let Some(place) = here.filter(|_| input.pressed(who) || held) else {
            return;
        };
        self.hold.spent = true;
        self.hold.time = 0.0;
        let wanted = self.order[next];
        if place != wanted {
            self.phase = Phase::Over { wanted };
            self.table.play_sfx(ArcadeSfx::LifeLost);
            self.table.buzz_all(RumblePulse::LIFE_LOST);
            return;
        }
        self.sound(place);
        if next + 1 < self.order.len() {
            self.phase = Phase::Turn { next: next + 1 };
            let after = self.up(next + 1);
            if after != who {
                // The next one's hand may rest on a surface already: it has not chosen it.
                self.hold.on = self.table.under(self.table.hands[after]);
            }
            return;
        }
        self.repeated += 1;
        self.best = self.best.max(self.repeated);
        self.table.play_sfx(ArcadeSfx::PowerUp);
        self.grow();
    }

    fn score(&self) -> ArcadeHud {
        ArcadeHud {
            score: self.repeated,
            high_score: self.best,
            wave: self.order.len() as u32,
            game_over: matches!(self.phase, Phase::Over { .. }),
            waiting_launch: self.phase == Phase::Ready,
            ..ArcadeHud::of(GameKind::EchoTheRoom)
        }
    }

    /// Whether place `i` is lit now, and how brightly (0 to 1).
    fn lit(&self, i: usize) -> f32 {
        match self.phase {
            Phase::Showing { step, left } => {
                let [_, dark] = pace(self.table.difficulty, self.order.len());
                f32::from(u8::from(self.order[step] == i && left > dark))
            }
            Phase::Over { wanted } if wanted == i => 0.5 + 0.5 * (self.table.clock * 7.0).sin(),
            _ => self.table.zones[i].flash,
        }
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        let up = match self.phase {
            Phase::Turn { next } => Some(self.up(next)),
            _ => None,
        };
        let mine = up.and_then(|p| self.table.under(self.table.hands[p]));
        for (i, (zone, rgb)) in self.table.zones.iter().zip(COLOURS).enumerate() {
            let quad = zone.corners.map(|c| canvas.at(c));
            canvas.keep_to(quad);
            let lit = self.lit(i);
            if lit > 0.0 {
                canvas.quad(quad, 0.5, rgb, self.table.fill(i) * lit);
            }
            let near = mine == Some(i);
            let wide = if lit > 0.0 || near { 3.2 } else { 1.6 };
            let shine = (0.35 + 0.65 * lit).max(if near { 0.8 } else { 0.0 });
            canvas.outline(quad, (wide * unit).max(1.0), rgb, shine);
        }
        for p in seated(self.table.here) {
            // The one whose step it is has the wider ring.
            let wide = self.table.crowd() > 1 && up == Some(p);
            let radius = if wide { 0.042 } else { 0.03 };
            self.table.draw_hand(canvas, p, radius, colour(p));
        }
        if self.hold.time > 0.0 {
            // How long the hand has been held there: a ring closing in on it.
            let left = 1.0 - self.hold.time / HOLD;
            let r = self.table.round(canvas, 0.03 + 0.05 * left);
            let at = canvas.at(self.table.seen(0));
            canvas.ring(at, r, 1.5 * unit, WHITE, 0.9);
        }
        self.draw_pips(canvas);
        let over = format!("{} REPEATED - PRESS SPACE", self.repeated);
        let (top, middle) = match self.phase {
            Phase::Ready => ("ECHO THE ROOM".to_string(), Some("SPACE TO START")),
            Phase::Breath(_) | Phase::Showing { .. } => ("WATCH".to_string(), None),
            Phase::Turn { next } => {
                let whose = if self.table.crowd() > 1 {
                    format!("P{} NOW", self.up(next) + 1)
                } else {
                    "YOUR TURN".to_string()
                };
                (
                    format!("{whose}   {} OF {}", next + 1, self.order.len()),
                    None,
                )
            }
            Phase::Over { .. } => ("NOT THAT ONE".to_string(), Some(over.as_str())),
        };
        self.table.draw_words(canvas, &top, middle);
    }

    /// A dot for each step of the sequence under the words, filled once it is played back.
    fn draw_pips(&self, canvas: &mut Canvas<'_>) {
        let Phase::Turn { next } = self.phase else {
            return;
        };
        canvas.clip = None;
        let r = self.table.round(canvas, 0.007);
        let gap = 3.4 * r[0];
        // A long sequence shows the stretch around the step to play.
        let shown = self.order.len().min(16);
        let first = next.saturating_sub(shown / 2).min(self.order.len() - shown);
        let half = gap * (shown - 1) as f32 * 0.5;
        let margin = half + 2.0 * r[0];
        let w = canvas.w as f32;
        let cx = self.table.beside(margin / w) * w;
        for k in 0..shown {
            let at = [cx - half + gap * k as f32, 0.115 * canvas.h as f32];
            if first + k < next {
                canvas.disc(at, r, GOLD, 1.0);
            } else {
                canvas.ring(at, r, 0.6 * canvas.unit(), GOLD, 0.7);
            }
        }
    }
}

impl EchoTheRoom {
    /// The surface that is next, pressed once the hand is on it.
    fn next_move(&self) -> ArcadeInput {
        let hand = self.table.hands[0];
        let Phase::Turn { next } = self.phase else {
            let mut input = pointing(hand);
            input.launch = matches!(self.phase, Phase::Ready | Phase::Over { .. });
            return input;
        };
        let wanted = self.order[next];
        let centre = self.table.zones[wanted].centre();
        let mut input = pointing(centre);
        let there = geom::apart(hand, centre, self.table.aspect) < 0.03;
        input.launch = there && self.table.under(hand) == Some(wanted);
        input
    }
}

table_game!(
    EchoTheRoom,
    GameKind::EchoTheRoom;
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

    const DT: f32 = 0.05;

    fn game() -> EchoTheRoom {
        EchoTheRoom::from_stage_kit(&room(&[
            [0.05, 0.2, 0.2, 0.3],
            [0.4, 0.2, 0.2, 0.3],
            [0.75, 0.2, 0.2, 0.3],
        ]))
    }

    fn press() -> ArcadeInput {
        ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        }
    }

    /// Plays on, hands off, until it is the player's turn.
    fn to_turn(game: &mut EchoTheRoom) {
        if game.phase == Phase::Ready {
            game.step(DT, press());
        }
        for _ in 0..2000 {
            if matches!(game.phase, Phase::Turn { .. }) {
                return;
            }
            game.step(DT, ArcadeInput::default());
        }
        panic!("the sequence never ended: {:?}", game.phase);
    }

    fn press_on(game: &mut EchoTheRoom, place: usize) {
        game.table.hands[0] = game.table.zones[place].centre();
        game.step(DT, press());
    }

    #[test]
    fn the_sequence_is_shown_one_surface_at_a_time_with_its_own_note() {
        let mut g = game();
        assert!(g.hud().waiting_launch);
        g.step(DT, press());
        g.order = vec![2, 0, 1];
        let mut heard = Vec::new();
        for _ in 0..200 {
            g.step(DT, ArcadeInput::default());
            heard.extend(g.take_sfx());
            if matches!(g.phase, Phase::Showing { .. }) {
                let lit = (0..3).filter(|&i| g.lit(i) > 0.0).count();
                assert!(lit <= 1, "one at a time");
            }
            if matches!(g.phase, Phase::Turn { .. }) {
                break;
            }
        }
        let e = ArcadeSfx::ECHO;
        assert_eq!(heard, [e[2], e[0], e[1]]);
        assert!(g.take_rumble().is_some() && g.take_second_rumble().is_none());
    }

    #[test]
    fn repeating_it_adds_a_step_on_another_surface() {
        let mut g = game();
        for round in 1..=8_u32 {
            to_turn(&mut g);
            assert_eq!(g.order.len() as u32, round);
            assert!(g.order.windows(2).all(|w| w[0] != w[1]), "{:?}", g.order);
            for place in g.order.clone() {
                press_on(&mut g, place);
            }
            assert_eq!(g.hud().score, round);
            assert!(!g.hud().game_over);
        }
        assert_eq!(g.hud().wave, 9);
        assert_eq!(g.hud().high_score, 8);
    }

    #[test]
    fn several_play_it_as_a_relay() {
        let mut g = game();
        let pad = |launch| {
            Some(PadAim {
                launch,
                ..PadAim::default()
            })
        };
        let mut input = ArcadeInput {
            player2: pad(false),
            ..ArcadeInput::default()
        };
        input.more[0] = pad(false);
        let mut start = input;
        start.more[0] = pad(true);
        g.step(DT, start);
        while !matches!(g.phase, Phase::Turn { .. }) {
            g.step(DT, input);
        }
        g.order = vec![2, 0, 1, 0];
        let mut buf = vec![0u8; 320 * 180 * 4];
        for (k, place) in g.order.clone().into_iter().enumerate() {
            let who = k % 3;
            assert_eq!(g.up(k), who);
            let centre = g.table.zones[place].centre();
            // Somebody whose step it is not presses on a wrong surface: that is nothing.
            let other = (who + 1) % 3;
            g.table.hands[other] = g.table.zones[(place + 1) % 3].centre();
            for (p, press) in [(other, false), (who, true)] {
                let mut now = input;
                match p {
                    0 => now.launch = true,
                    1 => now.player2 = pad(true),
                    _ => now.more[0] = pad(true),
                }
                g.table.hands[who] = centre;
                g.step(DT, now);
                assert!(press || g.phase == Phase::Turn { next: k });
            }
            g.render_rgba(320, 180, &mut buf);
        }
        assert_eq!(g.hud().score, 1);
        assert!(!g.hud().game_over);
        assert_eq!(g.up(0), 1, "the next one begins the next round");
        assert!((0..3).all(|p| g.take_player_rumble(p).is_some()));
    }

    #[test]
    fn a_wrong_surface_ends_the_run_and_shows_the_right_one() {
        let mut g = game();
        to_turn(&mut g);
        let wanted = g.order[0];
        // Pressing on the bare wall is nothing.
        g.table.hands[0] = [0.5, 0.95];
        g.step(DT, press());
        assert!(!g.hud().game_over);
        press_on(&mut g, (wanted + 1) % 3);
        assert_eq!(g.phase, Phase::Over { wanted });
        assert!(g.take_sfx().contains(&ArcadeSfx::LifeLost));
        assert!(g.hud().game_over);
        g.step(DT, press());
        assert!(g.hud().waiting_launch && g.hud().score == 0);
    }

    #[test]
    fn a_hand_held_on_a_surface_presses_it_once() {
        let mut g = game();
        to_turn(&mut g);
        g.order = vec![0, 1, 0];
        let centre = g.table.zones[0].centre();
        let first = ArcadeInput {
            pointer_x: Some(centre[0]),
            pointer_y: Some(centre[1]),
            ..ArcadeInput::default()
        };
        // It was there before the turn: it has to be moved off first.
        g.table.hands[0] = centre;
        g.hold = Hold {
            on: Some(0),
            time: 0.0,
            spent: true,
        };
        for _ in 0..40 {
            g.step(DT, first);
        }
        assert_eq!(g.phase, Phase::Turn { next: 0 });
        g.table.hands[0] = [0.5, 0.95];
        g.step(DT, ArcadeInput::default());
        g.table.hands[0] = centre;
        for _ in 0..50 {
            g.step(DT, first);
        }
        assert_eq!(g.phase, Phase::Turn { next: 1 }, "once, however long");
        // A cursor left there by a stick never presses by itself.
        g.table.hands[0] = g.table.zones[2].centre();
        for _ in 0..50 {
            g.step(DT, ArcadeInput::default());
        }
        assert_eq!(g.phase, Phase::Turn { next: 1 });
    }

    #[test]
    fn it_plays_and_draws_in_every_room_at_every_difficulty() {
        for kit in rooms() {
            for difficulty in Difficulty::ALL {
                let mut g = EchoTheRoom::from_stage_kit(&kit);
                g.set_difficulty(difficulty);
                assert!((LEAST..=MOST).contains(&g.table.zones.len()));
                let mut buf = vec![0u8; 320 * 180 * 4];
                for round in 1..=3 {
                    to_turn(&mut g);
                    g.hold.time = 0.4;
                    g.render_rgba(320, 180, &mut buf);
                    assert!(buf.chunks_exact(4).any(|p| p[0] > 150));
                    for place in g.order.clone() {
                        press_on(&mut g, place);
                        g.render_rgba(320, 180, &mut buf);
                    }
                    assert_eq!(g.hud().score, round);
                }
                to_turn(&mut g);
                let wrong = (g.order[0] + 1) % g.table.zones.len();
                press_on(&mut g, wrong);
                g.render_rgba(320, 180, &mut buf);
                assert!(g.hud().game_over);
                g.step(
                    DT,
                    ArcadeInput {
                        restart: true,
                        ..ArcadeInput::default()
                    },
                );
                assert!(g.hud().waiting_launch);
            }
        }
    }
}
