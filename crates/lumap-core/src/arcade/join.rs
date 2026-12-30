//! **Who plays?** The picture a game opens with ([`Join`]): everybody who has pressed a button
//! sees their colour, their shape and their number on the wall, and the game starts when they
//! all hold Cross, when somebody at the computer presses Start now, or by itself for one who is
//! alone. It wraps any [`RoomGame`] and is one itself, as a game night is, so the editor plays
//! it as it plays the game; once the game has started it only passes everything on.
//!
//! Who is in is not decided here: the editor knows the controllers, the phones and the keys, and
//! tells it once a step ([`RoomGame::meet`]).

use super::join_draw::Board;
use super::players::{colour, colour_name, most_players, MAX_PLAYERS};
use super::sound::GameSound;
use super::table::MAX_STEP;
use super::{ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind, Held, PadAim, RoomGame};
use crate::game::{RumblePulse, StageKit};
use std::sync::Arc;

/// How long everybody holds Cross (A) for the game to start, in seconds.
pub const JOIN_HOLD: f32 = 0.8;
/// How long after their press somebody who is alone starts by themselves, in seconds.
pub const STARTS_ALONE: f32 = 2.0;
/// How long the press of a phone or a key counts as held: those have a button that is pressed,
/// not one that is held.
const PRESS_COUNTS: f32 = 4.0;
/// How long the wall makes something of it that everybody is in, in seconds.
pub(super) const TOGETHER: f32 = 1.6;
/// Nobody has come for this long: the picture dims, so that a wall left alone is no lamp.
const DIMS: f32 = 60.0;

/// Somebody who is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joiner {
    /// Their seat, from 1: their colour, their shape and their number.
    pub seat: u8,
    /// What they are called: their controller's name, when it has one. Empty for the name of
    /// their colour.
    pub name: String,
    /// What they play with.
    pub held: Held,
    /// Their Cross (A) is held down now.
    pub holding: bool,
    /// They pressed Launch since the last step.
    pub pressed: bool,
    /// False while their controller or their phone is out of reach.
    pub here: bool,
}

/// The code phones scan to play: a square of modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinCode {
    /// How many modules a side has.
    pub side: usize,
    /// Which of them are dark, a row after another.
    pub dark: Vec<bool>,
}

/// Who is in, and what else the wall is to say while it asks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JoinList {
    /// Those who are in, in the order of their seats.
    pub players: Vec<Joiner>,
    /// How many controllers are switched on whose players have pressed nothing yet.
    pub waiting: usize,
    /// The code for phones, while the phone remote runs.
    pub code: Option<Arc<JoinCode>>,
    /// Something somebody needs to know now, such as why their controller does nothing.
    pub note: Option<String>,
    /// Less movement was asked for.
    pub calm: bool,
}

/// How the joining stands, for the editor's card and the phones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoinHud {
    /// How many are in.
    pub players: u8,
    /// How many controllers are on whose players have pressed nothing yet.
    pub waiting: u8,
    /// Whole seconds until it starts by itself, for one who is alone.
    pub starts_in: Option<u8>,
}

impl JoinHud {
    /// It in a line: `3 are in, 1 more controller is on`.
    #[must_use]
    pub fn words(&self) -> String {
        if let Some(left) = self.starts_in {
            return format!("Starts in {left}");
        }
        let who = match self.players {
            0 => "Nobody is in yet".to_string(),
            1 => "1 is in".to_string(),
            n => format!("{n} are in"),
        };
        match self.waiting {
            0 => who,
            1 => format!("{who}, 1 more controller is on"),
            n => format!("{who}, {n} more controllers are on"),
        }
    }
}

/// A built-in game that first asks who plays.
#[derive(Debug)]
pub struct Join {
    game: Box<dyn RoomGame>,
    /// Still asking.
    asks: bool,
    begin: bool,
    pub(super) board: Board,
    pub(super) who: JoinList,
    /// How long each has held Cross, in seconds.
    held_for: [f32; MAX_PLAYERS],
    /// How much longer a press of each counts, in seconds.
    counts: [f32; MAX_PLAYERS],
    /// For how long each has been in, in seconds; nothing for a place nobody has.
    pub(super) since: [Option<f32>; MAX_PLAYERS],
    /// Until the one who is alone starts, in seconds.
    alone: Option<f32>,
    /// How much is left of the moment everybody is in, in seconds.
    pub(super) together: f32,
    /// That moment was had with this many.
    told: usize,
    /// How long nobody has been in, in seconds.
    empty: f32,
    pub(super) clock: f32,
    rumble: [Option<RumblePulse>; MAX_PLAYERS],
    sounds: Vec<GameSound>,
    steps: u64,
    revision: u64,
}

impl Join {
    /// `game`, which is played on the room in `kit`, with the question before it.
    #[must_use]
    pub fn new(game: Box<dyn RoomGame>, kit: &StageKit) -> Self {
        Self {
            game,
            asks: true,
            begin: false,
            board: Board::of(kit),
            who: JoinList::default(),
            held_for: [0.0; MAX_PLAYERS],
            counts: [0.0; MAX_PLAYERS],
            since: [None; MAX_PLAYERS],
            alone: None,
            together: 0.0,
            told: 0,
            empty: 0.0,
            clock: 0.0,
            rumble: [None; MAX_PLAYERS],
            sounds: Vec::new(),
            steps: 0,
            revision: 0,
        }
    }

    /// How many can play the game that comes.
    pub(super) fn most(&self) -> usize {
        usize::from(most_players(self.game.kind()))
    }

    /// The place of `joiner` from 0, when the game has one for them.
    pub(super) fn place(joiner: &Joiner) -> Option<usize> {
        let place = usize::from(joiner.seat).checked_sub(1)?;
        (place < MAX_PLAYERS).then_some(place)
    }

    /// What `joiner` is called on the wall.
    pub(super) fn name(joiner: &Joiner) -> String {
        let name: String = joiner.name.trim().chars().take(12).collect();
        // The wall has no letters for a name it would leave a gap in.
        let written = |c: char| c == ' ' || super::hud_font::glyph(c) != [0; 7];
        if name.is_empty() || !name.chars().all(written) {
            return colour_name(joiner.seat).to_uppercase();
        }
        name.to_uppercase()
    }

    /// How far `joiner` is from having held long enough, 0 to 1.
    pub(super) fn ready(&self, joiner: &Joiner) -> f32 {
        Self::place(joiner).map_or(0.0, |p| {
            if self.counts[p] > 0.0 {
                1.0
            } else {
                (self.held_for[p] / JOIN_HOLD).clamp(0.0, 1.0)
            }
        })
    }

    /// Whole seconds until the one who is alone starts.
    pub(super) fn starts_in(&self) -> Option<u8> {
        self.alone.map(|left| left.ceil().clamp(1.0, 9.0) as u8)
    }

    /// How bright the picture is: less once nobody has come for a while.
    pub(super) fn level(&self) -> f32 {
        1.0 - 0.6 * ((self.empty - DIMS) / 5.0).clamp(0.0, 1.0)
    }

    fn sound(&mut self, sound: impl Into<GameSound>) {
        // Nobody may be taking them.
        if self.sounds.len() < 32 {
            self.sounds.push(sound.into());
        }
    }

    /// Who came and who went since the last step. True when somebody came.
    fn welcome(&mut self, time: f32) -> bool {
        let mut came = false;
        let mut in_now = [false; MAX_PLAYERS];
        let places: Vec<usize> = self.who.players.iter().filter_map(Self::place).collect();
        for p in places {
            in_now[p] = true;
            if let Some(since) = &mut self.since[p] {
                *since += time;
            } else {
                self.since[p] = Some(0.0);
                came = true;
                self.rumble[p] = Some(RumblePulse::TAP);
                self.sound(ArcadeSfx::PowerUp.by(p));
            }
        }
        for (p, here) in in_now.into_iter().enumerate() {
            if !here {
                self.since[p] = None;
                self.held_for[p] = 0.0;
                self.counts[p] = 0.0;
            }
        }
        came
    }

    /// Counts who holds Cross; the press somebody came in with is not one to start with.
    fn hear_presses(&mut self, time: f32) {
        for joiner in &self.who.players {
            let Some(p) = Self::place(joiner) else {
                continue;
            };
            let fresh = self.since[p].is_none_or(|since| since <= 0.0);
            self.held_for[p] = if joiner.holding && joiner.here && !fresh {
                self.held_for[p] + time
            } else {
                0.0
            };
            let pressed = joiner.pressed && joiner.held != Held::Pad && !fresh;
            self.counts[p] = if !joiner.here {
                0.0
            } else if pressed {
                PRESS_COUNTS
            } else {
                (self.counts[p] - time).max(0.0)
            };
        }
    }

    /// The one who is alone, with no other controller switched on, starts by themselves.
    fn count_down(&mut self, time: f32) {
        let here = self.who.players.iter().filter(|j| j.here).count();
        // Nobody else fits into a game for one, so nobody else is waited for.
        let others = self.who.waiting > 0 && self.most() > 1;
        if here != 1 || self.who.players.len() != 1 || others {
            self.alone = None;
            return;
        }
        let before = self.starts_in();
        self.alone = Some(self.alone.map_or(STARTS_ALONE, |left| left - time));
        if self.starts_in() != before {
            self.sound(ArcadeSfx::Tick);
        }
    }

    /// Whether everybody who is here has said go.
    fn all_say_go(&self) -> bool {
        let mut here = self.who.players.iter().filter(|j| j.here).peekable();
        here.peek().is_some() && here.all(|j| self.ready(j) >= 1.0)
    }

    /// The last one has come: the wall, the room and every hand know it.
    fn celebrate(&mut self, came: bool) {
        let players = self.who.players.len();
        if players < self.told {
            self.told = 0;
        }
        let all = players >= 2 && (self.who.waiting == 0 || players >= self.most());
        if came && all && players > self.told {
            self.told = players;
            self.together = TOGETHER;
            self.sound(ArcadeSfx::WaveClear);
            for (p, since) in self.since.iter().enumerate() {
                if since.is_some() {
                    self.rumble[p] = Some(RumblePulse::BRICK);
                }
            }
        }
    }

    /// The game itself, with those who are in and the round running: nobody has to find a
    /// second button. Only Mote Fetch waits for its player, whose first press is an aimed throw.
    fn start(&mut self, dt: f32, held: Held) {
        self.asks = false;
        self.together = 0.0;
        let mut input = ArcadeInput {
            launch: self.game.kind() != GameKind::MoteFetch,
            held,
            ..ArcadeInput::default()
        };
        let here: Vec<usize> = self
            .who
            .players
            .iter()
            .filter(|j| j.here)
            .filter_map(Self::place)
            .collect();
        for &p in &here {
            match p {
                0 => {}
                1 => input.player2 = Some(PadAim::default()),
                _ => input.more[p - 2] = Some(PadAim::default()),
            }
        }
        // With only one there is always a Player 1, whichever seat they have.
        input.first_out = here.len() > 1 && !here.contains(&0);
        self.game.step(dt, input);
    }
}

impl RoomGame for Join {
    fn kind(&self) -> GameKind {
        self.game.kind()
    }

    fn step(&mut self, dt: f32, input: ArcadeInput) {
        self.steps += 1;
        self.revision += 1;
        if !self.asks {
            self.game.step(dt, input);
            return;
        }
        let time = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        self.clock += time;
        self.together = (self.together - time).max(0.0);
        self.empty = if self.who.players.is_empty() && self.who.note.is_none() {
            self.empty + time
        } else {
            0.0
        };
        let came = self.welcome(time);
        self.hear_presses(time);
        self.count_down(time);
        self.celebrate(came);
        let alone = self.alone.is_some_and(|left| left <= 0.0);
        if std::mem::take(&mut self.begin) || alone || self.all_say_go() {
            self.start(dt, input.held);
        }
    }

    fn restart(&mut self) {
        self.revision += 1;
        if self.asks {
            // Nobody has to join twice: only what was held is forgotten.
            self.held_for = [0.0; MAX_PLAYERS];
            self.counts = [0.0; MAX_PLAYERS];
            self.alone = None;
        } else {
            self.game.restart();
        }
    }

    fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        if self.asks {
            self.draw(width, height, out);
        } else {
            self.game.render_rgba(width, height, out);
        }
    }

    fn frame_size(&self) -> (u32, u32) {
        self.game.frame_size()
    }
    fn revision(&self) -> u64 {
        self.revision
    }
    fn steps(&self) -> u64 {
        self.steps
    }

    fn hud(&self) -> ArcadeHud {
        let hud = self.game.hud();
        if !self.asks {
            return hud;
        }
        ArcadeHud {
            waiting_launch: true,
            joining: Some(JoinHud {
                players: self.who.players.len().min(MAX_PLAYERS) as u8,
                waiting: self.who.waiting.min(99) as u8,
                starts_in: self.starts_in(),
            }),
            ..hud
        }
    }

    fn take_rumble(&mut self) -> Option<RumblePulse> {
        self.rumble[0].take().or_else(|| self.game.take_rumble())
    }
    fn take_player_rumble(&mut self, player: usize) -> Option<RumblePulse> {
        let own = self.rumble.get_mut(player)?.take();
        own.or_else(|| self.game.take_player_rumble(player))
    }
    fn take_sounds(&mut self) -> Vec<GameSound> {
        let mut all = std::mem::take(&mut self.sounds);
        all.append(&mut self.game.take_sounds());
        all
    }

    fn set_difficulty(&mut self, difficulty: Difficulty) {
        if difficulty != self.game.difficulty() {
            self.revision += 1;
            self.game.set_difficulty(difficulty);
        }
    }
    fn difficulty(&self) -> Difficulty {
        self.game.difficulty()
    }
    fn home_x(&self) -> f32 {
        self.game.home_x()
    }
    fn paddle_x(&self) -> f32 {
        self.game.paddle_x()
    }
    fn light(&self, player: usize) -> Option<[u8; 3]> {
        if self.asks {
            // The light in their hand comes on fully with them.
            let here = self.since.get(player).copied().flatten();
            return here.map(|_| colour(player));
        }
        self.game.light(player)
    }
    fn notice(&self) -> Option<String> {
        self.game.notice()
    }
    fn crowd_choice(&self) -> Option<[super::crowd::Choice; 2]> {
        (!self.asks).then(|| self.game.crowd_choice()).flatten()
    }
    fn apply_crowd_choice(&mut self, choice: &super::crowd::Choice) {
        if !self.asks {
            self.game.apply_crowd_choice(choice);
        }
    }

    fn meet(&mut self, who: &JoinList) {
        if self.asks {
            self.who.clone_from(who);
        }
    }
    fn begin_now(&mut self) {
        self.begin = self.asks;
    }
}

#[cfg(test)]
#[path = "join_tests.rs"]
mod tests;
