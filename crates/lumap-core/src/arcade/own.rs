//! **Your own game**: a game written as one sentence with gaps ([`OwnGame`]), and the game that
//! plays it on the room's surfaces ([`OwnPlay`]).
//!
//! Every so often another surface lights. At that moment, and only then, whoever stands where it
//! hurts pays for it, so there is always the whole time between two lights to get away.

use super::games::pointing;
use super::players::{colour, leader, seated, tally, MAX_PLAYERS};
use super::render::{hud_scale, Canvas};
use super::table::{table_game, Table, GOLD, WHITE};
use super::{ArcadeHud, ArcadeInput, ArcadeSfx, GameKind};
use crate::game::{RumblePulse, StageKit};
use serde::{Deserialize, Serialize};

/// Fewer places than this leave nowhere to go.
const LEAST: usize = 3;
/// More than this is more than can be watched.
const MOST: usize = 12;
/// No game is longer than this, in seconds, whatever its rules say.
const LONGEST: f32 = 300.0;
/// How many points win a game to ten.
const TEN: u32 = 10;
/// How long one has to stay on a surface that is to be held, in seconds, when there is time.
const HOLD: f32 = 0.8;
/// How long somebody who paid is shown in red, in seconds.
const OUCH: f32 = 0.6;
/// The time between two lights when no song says it, in seconds.
const BAR: f32 = 2.0;
const DIM: [u8; 3] = [70, 110, 160];
const RED: [u8; 3] = [255, 36, 20];

/// One gap of the sentence: its choices, and the words for each.
macro_rules! gap {
    ($(#[$about:meta])* $name:ident { $($(#[$one:meta])* $choice:ident => $words:literal,)+ }) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$one])* $choice,)+
        }

        impl $name {
            /// Every choice, in the menu's order.
            pub const ALL: &'static [Self] = &[$(Self::$choice,)+];

            /// The words in the sentence.
            #[must_use]
            pub const fn label(self) -> &'static str {
                match self {
                    $(Self::$choice => $words,)+
                }
            }
        }
    };
}

gap!(
    /// What everybody has to do.
    Goal {
        /// Get to the lit surface.
        #[default]
        Touch => "touch",
        /// Get there and press.
        Press => "press on",
        /// Get there and stay a moment.
        Hold => "stay on",
        /// Be somewhere else when the next one lights.
        StayOff => "stay off",
        /// Visit the surfaces by their numbers.
        InOrder => "go by number to",
    }
);

gap!(
    /// When another surface lights.
    Every {
        /// Every second.
        One => "every second",
        /// Every two seconds.
        #[default]
        Two => "every 2 seconds",
        /// Every four seconds.
        Four => "every 4 seconds",
        /// On the first beat of each bar of the song.
        Song => "with the song",
    }
);

gap!(
    /// Where it hurts to be when the next surface lights.
    Hurts {
        /// Nowhere.
        #[default]
        Nothing => "nothing",
        /// On one of the red surfaces.
        Red => "a red surface",
        /// Anywhere but on a surface.
        BareWall => "the bare wall",
    }
);

gap!(
    /// What being there costs.
    Cost {
        /// A point, when one has any.
        #[default]
        Point => "a point",
        /// A life: without one left a player is out.
        Life => "a life",
    }
);

gap!(
    /// Who wins, and when it ends.
    Ends {
        /// After half a minute.
        HalfMinute => "whoever has most after 30 seconds",
        /// After a minute.
        #[default]
        Minute => "whoever has most after 60 seconds",
        /// After two minutes.
        TwoMinutes => "whoever has most after 2 minutes",
        /// As soon as somebody has ten points.
        TenPoints => "the first with 10 points",
        /// When nobody else is left.
        LastStanding => "the last one standing",
    }
);

impl Goal {
    /// What the sentence says after it.
    #[must_use]
    pub const fn object(self) -> &'static str {
        match self {
            Self::InOrder => "the surfaces.",
            _ => "the lit surface.",
        }
    }
}

impl Every {
    /// The seconds between two lights, or nothing where the song says it.
    const fn seconds(self) -> Option<f32> {
        match self {
            Self::One => Some(1.0),
            Self::Two => Some(2.0),
            Self::Four => Some(4.0),
            Self::Song => None,
        }
    }
}

impl Ends {
    const fn seconds(self) -> Option<f32> {
        match self {
            Self::HalfMinute => Some(30.0),
            Self::Minute => Some(60.0),
            Self::TwoMinutes => Some(120.0),
            Self::TenPoints | Self::LastStanding => None,
        }
    }
}

/// The rules of a game somebody made, kept in the show as `[[game.own]]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnGame {
    /// What it is called.
    pub name: String,
    /// What everybody has to do.
    pub goal: Goal,
    /// The role of the surfaces it is played on; empty for all of them.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub role: String,
    /// When another one lights.
    pub every: Every,
    /// Where it hurts to be.
    pub hurts: Hurts,
    /// What that costs.
    pub cost: Cost,
    /// Who wins, and when.
    pub ends: Ends,
}

impl OwnGame {
    /// Six games to begin with.
    #[must_use]
    pub fn starting_points() -> [Self; 6] {
        let game = |name: &str, goal, every, hurts, cost, ends| Self {
            name: name.to_string(),
            goal,
            role: String::new(),
            every,
            hurts,
            cost,
            ends,
        };
        [
            game(
                "Whack",
                Goal::Press,
                Every::Two,
                Hurts::Red,
                Cost::Point,
                Ends::Minute,
            ),
            game(
                "The floor is lava",
                Goal::Touch,
                Every::Four,
                Hurts::BareWall,
                Cost::Life,
                Ends::LastStanding,
            ),
            game(
                "Treasure order",
                Goal::InOrder,
                Every::Four,
                Hurts::Red,
                Cost::Point,
                Ends::TenPoints,
            ),
            game(
                "Hold the light",
                Goal::Hold,
                Every::Four,
                Hurts::Nothing,
                Cost::Point,
                Ends::TenPoints,
            ),
            game(
                "Keep away",
                Goal::StayOff,
                Every::Two,
                Hurts::Red,
                Cost::Life,
                Ends::LastStanding,
            ),
            game(
                "On the beat",
                Goal::Press,
                Every::Song,
                Hurts::Nothing,
                Cost::Point,
                Ends::Minute,
            ),
        ]
    }

    /// The whole game in words.
    #[must_use]
    pub fn sentence(&self) -> String {
        let role = if self.role.is_empty() {
            String::new()
        } else {
            format!(" It is always a {}.", self.role)
        };
        let lit = if self.goal == Goal::InOrder {
            String::new()
        } else {
            format!(" A new one lights {}.", self.every.label())
        };
        let cost = if self.hurts == Hurts::Nothing && self.goal != Goal::StayOff {
            String::new()
        } else {
            format!(" It costs {}.", self.cost.label())
        };
        format!(
            "Everyone must {} {}{lit}{role} What hurts: {}.{cost} The winner is {}.",
            self.goal.label(),
            self.goal.object(),
            self.hurts.label(),
            self.ends.label(),
        )
    }

    /// Why nobody could ever win it, if so.
    #[must_use]
    pub fn problem(&self) -> Option<&'static str> {
        if self.goal == Goal::StayOff && self.ends == Ends::TenPoints {
            return Some(
                "Everyone ties by standing still: end by last standing, or choose another goal.",
            );
        }
        if self.ends != Ends::LastStanding {
            return None;
        }
        if self.cost != Cost::Life {
            return Some("Nobody can go out: let it cost a life, or end it another way.");
        }
        (self.hurts == Hurts::Nothing && self.goal != Goal::StayOff)
            .then_some("Nothing can hurt anybody, so nobody goes out: choose what costs a life.")
    }
}

/// Where a game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ready,
    Running,
    Over,
}

/// A game of somebody's own, played.
#[derive(Debug, Clone)]
pub struct OwnPlay {
    table: Table,
    rules: OwnGame,
    phase: Phase,
    scores: [u32; MAX_PLAYERS],
    lives: [u32; MAX_PLAYERS],
    best: u32,
    /// How often another surface has lit.
    lights: u32,
    /// The surface that is lit (none when they are visited by number).
    lit: Option<usize>,
    red: Vec<bool>,
    /// Who has had the lit one.
    got: [bool; MAX_PLAYERS],
    /// How long each has been on it.
    held: [f32; MAX_PLAYERS],
    /// How many surfaces each has visited by number.
    visited: [usize; MAX_PLAYERS],
    /// Seconds each is still shown in red.
    ouch: [f32; MAX_PLAYERS],
    /// How long the game has run.
    time: f32,
    /// Seconds until the next light, and how long that was at first.
    until: f32,
    length: f32,
    /// The beat of the bar that was heard last.
    in_bar: u8,
}

impl OwnPlay {
    /// The game `rules` say, on the surfaces in `kit`.
    #[must_use]
    pub fn new(kit: &StageKit, rules: &OwnGame) -> Self {
        let mut chosen = kit.clone();
        chosen.surfaces.retain(|s| s.role == rules.role);
        let missing = !rules.role.is_empty() && chosen.surfaces.is_empty();
        let kit = if rules.role.is_empty() || missing {
            kit
        } else {
            &chosen
        };
        let mut table = Table::new(kit, LEAST, MOST);
        // Lives, or the points of up to five minutes.
        table.digits = if rules.cost == Cost::Life { 1 } else { 3 };
        if missing {
            table.notice = Some(format!(
                "no surface is a {}, so it is played on all of them",
                rules.role
            ));
        }
        let places = table.zones.len();
        let mut game = Self {
            table,
            rules: rules.clone(),
            phase: Phase::Ready,
            scores: [0; MAX_PLAYERS],
            lives: [0; MAX_PLAYERS],
            best: 0,
            lights: 0,
            lit: None,
            red: vec![false; places],
            got: [false; MAX_PLAYERS],
            held: [0.0; MAX_PLAYERS],
            visited: [0; MAX_PLAYERS],
            ouch: [0.0; MAX_PLAYERS],
            time: 0.0,
            until: BAR,
            length: BAR,
            in_bar: 0,
        };
        game.begin_again();
        game
    }

    fn begin_again(&mut self) {
        self.table.clear();
        self.phase = Phase::Ready;
        self.scores = [0; MAX_PLAYERS];
        self.lives = [self.table.difficulty.tuning().lives; MAX_PLAYERS];
        self.lights = 0;
        self.lit = None;
        self.red.fill(false);
        self.visited = [0; MAX_PLAYERS];
        self.ouch = [0.0; MAX_PLAYERS];
        self.time = 0.0;
    }

    /// Everybody who plays and is not out, in order.
    fn standing(&self) -> Vec<usize> {
        seated(self.table.here)
            .filter(|&p| self.lives[p] > 0)
            .collect()
    }

    fn play(&mut self, dt: f32, input: &ArcadeInput) {
        self.table.steer(input, dt);
        for left in &mut self.ouch {
            *left = (*left - dt).max(0.0);
        }
        match self.phase {
            Phase::Ready => {
                // A pad joins before a game, not in the middle of one.
                self.table.seat(input);
                if input.somebody_pressed() {
                    self.phase = Phase::Running;
                    self.light_another(input);
                }
            }
            Phase::Running => {
                self.table.leave(input);
                self.time += dt;
                self.until -= dt;
                // The press that started it is no try at anything.
                self.earn(dt, input);
                if self.is_due(input) {
                    self.pay();
                    self.light_another(input);
                }
                if self.is_won() {
                    self.finish();
                }
            }
            Phase::Over => {
                if input.somebody_pressed() {
                    self.begin_again();
                }
            }
        }
    }

    /// Whether another surface is to light now.
    fn is_due(&mut self, input: &ArcadeInput) -> bool {
        if let (Every::Song, Some(beat)) = (self.rules.every, input.beat) {
            let bar = beat.in_bar == 0 && self.in_bar != 0;
            self.in_bar = beat.in_bar;
            // On the bar, but never right after the last one; and without one, by the clock.
            return (bar && self.until < 0.5 * self.length) || self.until <= -0.5 * self.length;
        }
        self.until <= 0.0
    }

    /// Lights another surface, and paints others red when those hurt.
    fn light_another(&mut self, input: &ArcadeInput) {
        let places = self.table.zones.len();
        self.lights += 1;
        self.got = [false; MAX_PLAYERS];
        self.held = [0.0; MAX_PLAYERS];
        let bar = input
            .beat
            .filter(|b| b.bpm > 1.0)
            .map_or(BAR, |b| (240.0 / b.bpm).clamp(1.0, 6.0));
        self.length = self.rules.every.seconds().unwrap_or(bar);
        self.until = self.length;
        let next = match self.lit {
            Some(now) => (now + 1 + self.table.random_below(places - 1)) % places,
            None => self.table.random_below(places),
        };
        self.lit = (self.rules.goal != Goal::InOrder).then_some(next);
        self.red.fill(false);
        if self.rules.hurts == Hurts::Red {
            // One in four, and always some that are neither lit nor red.
            for _ in 0..places.div_ceil(4) {
                let at = self.table.random_below(places);
                if Some(at) != self.lit {
                    self.red[at] = true;
                }
            }
        }
        self.table.play_sfx(ArcadeSfx::Tick);
    }

    /// Points for whoever does now what is to be done.
    fn earn(&mut self, dt: f32, input: &ArcadeInput) {
        let first = !self.got.contains(&true);
        let crowd = self.table.crowd() > 1;
        for p in self.standing() {
            let place = self.table.under(self.table.hands[p]);
            if self.rules.goal == Goal::InOrder {
                if place == Some(self.visited[p] % self.table.zones.len()) {
                    self.visited[p] += 1;
                    self.give(p, 1, place);
                }
                continue;
            }
            if self.got[p] || place.is_none() || place != self.lit {
                self.held[p] = 0.0;
                continue;
            }
            self.held[p] += dt;
            let done = match self.rules.goal {
                Goal::Touch => true,
                Goal::Press => input.pressed(p),
                Goal::Hold => self.held[p] >= HOLD.min(0.4 * self.length),
                Goal::StayOff | Goal::InOrder => false,
            };
            if done {
                self.got[p] = true;
                // Being there before the others is worth one more.
                self.give(p, if first && crowd { 2 } else { 1 }, place);
            }
        }
    }

    fn give(&mut self, p: usize, points: u32, place: Option<usize>) {
        self.scores[p] += points;
        self.best = self.best.max(self.scores[p]);
        if let Some(zone) = place.and_then(|i| self.table.zones.get_mut(i)) {
            zone.flash = 0.45;
        }
        self.table.buzz(p, RumblePulse::BRICK);
        let at = self.table.hands[p];
        self.table.play_sfx(ArcadeSfx::PowerUp.by(p).at(at));
    }

    /// Whoever is where it hurts pays; whoever had to stay off and did has a point.
    fn pay(&mut self) {
        for p in self.standing() {
            let place = self.table.under(self.table.hands[p]);
            let off = self.rules.goal == Goal::StayOff;
            let hurt = (off && place.is_some() && place == self.lit)
                || place.is_some_and(|i| self.red[i])
                || (self.rules.hurts == Hurts::BareWall && place.is_none());
            if !hurt {
                if off {
                    self.scores[p] += 1;
                    self.best = self.best.max(self.scores[p]);
                }
                continue;
            }
            match self.rules.cost {
                Cost::Point => self.scores[p] = self.scores[p].saturating_sub(1),
                Cost::Life => self.lives[p] -= 1,
            }
            self.ouch[p] = OUCH;
            self.table.buzz(p, RumblePulse::LIFE_LOST);
            let at = self.table.hands[p];
            self.table.play_sfx(ArcadeSfx::LifeLost.by(p).at(at));
        }
    }

    fn is_won(&self) -> bool {
        let left = self.standing().len();
        let enough = match self.rules.ends {
            Ends::TenPoints => self.scores.iter().any(|&s| s >= TEN),
            Ends::LastStanding => left < self.table.crowd().min(2),
            _ => false,
        };
        let long = self.rules.ends.seconds().unwrap_or(LONGEST);
        enough || left == 0 || self.time >= long
    }

    fn finish(&mut self) {
        self.phase = Phase::Over;
        self.lit = None;
        self.red.fill(false);
        self.table.play_sfx(ArcadeSfx::WaveClear);
        if let Some(p) = self.winner() {
            self.table.buzz(p, RumblePulse::DOOR_BREACH);
        }
    }

    /// What counts at the end: the lives where the last one standing wins, else the points.
    fn counts(&self) -> &[u32; MAX_PLAYERS] {
        if self.rules.ends == Ends::LastStanding {
            &self.lives
        } else {
            &self.scores
        }
    }

    /// Who has won, once it is over and several played.
    fn winner(&self) -> Option<usize> {
        leader(self.counts(), self.table.here).filter(|_| self.phase == Phase::Over)
    }

    fn score(&self) -> ArcadeHud {
        let left = |all: f32| (all - self.time).max(0.0).ceil() as u32;
        ArcadeHud {
            score: self.scores[0],
            high_score: self.best,
            wave: self.lights,
            lives: self.lives[0],
            game_over: self.phase == Phase::Over,
            waiting_launch: self.phase == Phase::Ready,
            rival_score: self.table.here[1].then_some(self.counts()[1]),
            scores: tally(self.counts(), self.table.here),
            seconds_left: self.rules.ends.seconds().map(left),
            ..ArcadeHud::of(GameKind::OwnGame)
        }
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        self.draw_places(canvas);
        for p in seated(self.table.here) {
            if self.lives[p] == 0 && self.ouch[p] <= 0.0 {
                continue;
            }
            let rgb = if self.ouch[p] > 0.0 { RED } else { colour(p) };
            self.table.draw_hand(canvas, p, 0.03, rgb);
            if self.rules.goal == Goal::InOrder && self.phase == Phase::Running {
                // The number they have to find, under their ring.
                let next = self.visited[p] % self.table.zones.len() + 1;
                let [x, y] = self.table.seen(p);
                let at = canvas.at([x, y + 0.04]);
                let scale = (hud_scale(canvas.h) - 1).max(1);
                canvas.text(at[0], at[1], scale, &next.to_string(), rgb);
            }
        }
        self.draw_hud(canvas);
    }

    fn draw_places(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        let danger = self.rules.goal == Goal::StayOff;
        for (i, zone) in self.table.zones.iter().enumerate() {
            let quad = zone.corners.map(|c| canvas.at(c));
            canvas.keep_to(quad);
            let lit = self.lit == Some(i);
            let bad = self.red[i] || (lit && danger);
            let rgb = if bad {
                RED
            } else if lit {
                GOLD
            } else {
                DIM
            };
            if lit || bad {
                canvas.quad(quad, 0.5, rgb, self.table.fill(i));
            }
            if bad {
                // Crossed out, for whoever does not see that it is red.
                canvas.line(quad[0], quad[2], 1.4 * unit, rgb, 0.9);
                canvas.line(quad[1], quad[3], 1.4 * unit, rgb, 0.9);
            }
            if zone.flash > 0.0 {
                canvas.quad(quad, 0.5, WHITE, 0.3 * zone.flash);
            }
            canvas.outline(quad, (2.0 * unit).max(1.0), rgb, 0.85);
            if self.rules.goal == Goal::InOrder {
                let scale = hud_scale(canvas.h);
                let [x, y] = canvas.at(zone.centre());
                let number = (i + 1).to_string();
                canvas.text(x, y - 3.5 * scale as f32, scale, &number, WHITE);
            }
        }
        canvas.clip = None;
    }

    /// The scores along the top, how long until the next light, and what to do.
    fn draw_hud(&self, canvas: &mut Canvas<'_>) {
        let clock = self.score().seconds_left;
        let clock = clock.map(|s| format!("{}:{:02}", s / 60, s % 60));
        if self.phase == Phase::Running {
            let left = (self.until / self.length).clamp(0.0, 1.0);
            let (cx, half) = self.table.bar(left);
            let (a, b) = (canvas.at([cx - half, 0.115]), canvas.at([cx + half, 0.115]));
            canvas.line(a, b, 1.6 * canvas.unit(), GOLD, 0.9);
        }
        let crowd = self.table.crowd();
        let over = match self.winner() {
            Some(p) => format!("P{} WINS - PRESS SPACE", p + 1),
            None if crowd > 1 => "TIE - PRESS SPACE".to_string(),
            None => format!("{} POINTS - PRESS SPACE", self.scores[0]),
        };
        let middle = match self.phase {
            Phase::Ready => Some("SPACE TO START"),
            Phase::Over => Some(over.as_str()),
            Phase::Running => None,
        };
        let lives = self.rules.cost == Cost::Life;
        if crowd > 1 {
            let says = |p: usize| format!("P{} {}", p + 1, self.counts()[p]);
            self.table.draw_everybody(canvas, says, clock);
            self.table.draw_middle(canvas, middle);
            return;
        }
        let mut top = format!("POINTS {}", self.scores[0]);
        if lives {
            top = format!("{top}   LIVES {}", self.lives[0]);
        }
        if let Some(clock) = clock {
            top = format!("{top}   {clock}");
        }
        self.table.draw_words(canvas, &top, middle);
    }
}

impl OwnPlay {
    /// Where the rules send somebody, whatever they are.
    fn next_move(&self) -> ArcadeInput {
        let zones = &self.table.zones;
        let hand = self.table.hands[0];
        let place = match self.rules.goal {
            Goal::InOrder => Some(self.visited[0] % zones.len()),
            Goal::StayOff => (0..zones.len()).find(|&i| Some(i) != self.lit && !self.red[i]),
            _ => self.lit,
        };
        let there = place.is_some_and(|i| self.table.under(hand) == Some(i));
        let mut input = pointing(place.map_or(hand, |i| zones[i].centre()));
        input.launch = self.phase != Phase::Running || (self.rules.goal == Goal::Press && there);
        input
    }
}

table_game!(
    OwnPlay,
    GameKind::OwnGame;
    fn would_do(&self) -> ArcadeInput {
        self.next_move()
    }
);

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
