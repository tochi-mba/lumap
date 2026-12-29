//! **A game night**: rounds of one game or of several, with points that add up and a table
//! that stays on the wall ([`Night`]). It wraps any [`RoomGame`] and is one itself, so the
//! editor plays it as it plays a single game.
//!
//! However it is played, the result of a round stays: for [`REST`] seconds after the end no
//! press counts, so the last press of the song does not wipe it away.
//!
//! Different games score on different scales, so only the order of a round counts here, never
//! its numbers.

use super::players::{colour, draw_mark, seated, MAX_PLAYERS};
use super::render::{hud_scale, Canvas};
use super::sound::{GameSound, Pulse};
use super::table::{clear_span, dark_boxes, words_span, GOLD, LETTERS, MAX_STEP};
use super::{
    ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind, Held, OwnGame, OwnPlay, RoomGame,
};
use crate::game::{RumblePulse, StageKit};

/// How long no press counts after a round, in seconds.
pub const REST: f32 = 2.5;
/// How long the winner's colour is over the wall, in seconds.
const FLASH: f32 = 0.8;
/// How far a stick is pushed to choose the next game.
const CHOOSES: f32 = 0.6;
/// How many rounds a [`NightMode::Party`] has.
const PARTY: u32 = 5;

/// How the rounds count.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum NightMode {
    /// One game, as often as you like, and nothing adds up.
    #[default]
    Single,
    /// The same game until somebody has won it twice.
    BestOfThree,
    /// Player 1, 3, 5 and 7 against the others: the first side to win three rounds.
    Teams,
    /// Five rounds, each of another game; points for the first three of each.
    Party,
}

impl NightMode {
    /// Every way, in the picker's order.
    pub const ALL: [Self; 4] = [Self::Single, Self::BestOfThree, Self::Teams, Self::Party];

    /// What the picker calls it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Single => "One game",
            Self::BestOfThree => "Best of three",
            Self::Teams => "Teams",
            Self::Party => "Party",
        }
    }

    /// What it means, for the picker's hint.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            Self::Single => "Every round stands for itself",
            Self::BestOfThree => "The same game until somebody has won it twice",
            Self::Teams => {
                "Player 1, 3, 5 and 7 against Player 2, 4, 6 and 8: the first side to win three \
                 rounds"
            }
            Self::Party => "Five rounds, each of another game, with points for the first three",
        }
    }
}

/// What the editor's card says about the night.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightHud {
    /// The round that is played or was played last, from 1.
    pub round: u32,
    /// Everybody's points (for Teams the points of their side), each in the place of their
    /// seat.
    pub points: [Option<u32>; MAX_PLAYERS],
    /// The game that comes next, while the table is shown.
    pub next: Option<GameKind>,
    /// Somebody has won the night, or it is over.
    pub over: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// The round is played.
    Playing,
    /// It is over: this many seconds no press counts.
    Rest(f32),
    /// Its result stands until somebody presses.
    Result,
    /// The points, and the next game to choose.
    Table,
}

/// Rounds of the built-in games on one room.
#[derive(Debug)]
pub struct Night {
    mode: NightMode,
    kit: StageKit,
    /// Where the table is written, `[x, y, width, height]` of the stage ([`page`]).
    page: [f32; 4],
    /// What somebody last pressed something on.
    held: Held,
    game: Box<dyn RoomGame>,
    phase: Phase,
    rounds: u32,
    points: [u32; MAX_PLAYERS],
    /// Who has played in a round that counted.
    here: [bool; MAX_PLAYERS],
    next: GameKind,
    /// A stick or a key is held to choose: it chooses once.
    leaning: bool,
    /// The winner of the last round and how long their colour is still over the wall.
    flash: Option<(usize, f32)>,
    over: bool,
    rumble: [Option<RumblePulse>; MAX_PLAYERS],
    luck: u64,
    pulse: Pulse,
    /// What the night itself asks to be heard.
    sounds: Vec<GameSound>,
    steps: u64,
    revision: u64,
}

/// `input` with everybody's finger off the button.
fn without_presses(mut input: ArcadeInput) -> ArcadeInput {
    input.launch = false;
    for aim in input
        .player2
        .iter_mut()
        .chain(input.more.iter_mut().flatten())
    {
        aim.launch = false;
    }
    input
}

/// Where the table is written, `[x, y, width, height]` of the stage: inside one surface when
/// one is big enough to read it on, else well inside the projector's picture, beside the
/// clutter.
pub(super) fn page(kit: &StageKit) -> [f32; 4] {
    let span = words_span(kit);
    let shape = super::picture_shape(kit);
    let dark: Vec<[f32; 4]> = dark_boxes(kit);
    let inner = |q: &[[f32; 2]; 4]| {
        let [x0, x1] = [q[0][0].max(q[3][0]), q[1][0].min(q[2][0])];
        let [y0, y1] = [q[0][1].max(q[1][1]), q[2][1].min(q[3][1])];
        let [w, h] = [x1 - x0, y1 - y0];
        [x0 + 0.05 * w, y0 + 0.06 * h, 0.9 * w, 0.88 * h]
    };
    let clear = |&[x, y, w, h]: &[f32; 4]| {
        x >= span[0]
            && x + w <= span[1]
            && w * shape >= 0.9
            && h >= 0.55
            // The last box is the band of the scores, and no game is drawn now.
            && dark[..dark.len() - 1]
                .iter()
                .all(|d| x + w < d[0] || x > d[2] || y + h < d[1] || y > d[3])
    };
    let surfaces = kit.surfaces.iter().map(|s| inner(&s.corners));
    let biggest = surfaces
        .filter(clear)
        .max_by(|a, b| (a[2] * a[3]).total_cmp(&(b[2] * b[3])));
    biggest.unwrap_or_else(|| {
        let [x0, x1] = clear_span(kit, span, 0.05, 0.93);
        let inset = 0.06 * (x1 - x0);
        [x0 + inset, 0.06, x1 - x0 - 2.0 * inset, 0.87]
    })
}

/// The place of each in a round (0 the first), by their scores: equal scores share a place.
fn places(scores: &[Option<u32>; MAX_PLAYERS]) -> [Option<usize>; MAX_PLAYERS] {
    scores.map(|mine| mine.map(|m| scores.iter().flatten().filter(|&&s| s > m).count()))
}

/// A line of the table: the player, when it is one's alone, its colour, whose it is and their
/// points.
type Row = (Option<usize>, [u8; 3], String, String);

impl Night {
    /// A night that begins with `kind` on the room in `kit`. `luck` picks the games of a party.
    #[must_use]
    pub fn new(
        kind: GameKind,
        kit: &StageKit,
        difficulty: Difficulty,
        mode: NightMode,
        luck: u64,
    ) -> Self {
        Self {
            mode,
            kit: kit.clone(),
            page: page(kit),
            held: Held::Keys,
            game: kind.build(kit, difficulty),
            phase: Phase::Playing,
            rounds: 0,
            points: [0; MAX_PLAYERS],
            here: [false; MAX_PLAYERS],
            next: kind,
            leaning: false,
            flash: None,
            over: false,
            rumble: [None; MAX_PLAYERS],
            // A generator that starts at nothing gives nothing.
            luck: luck | 1,
            pulse: Pulse::default(),
            sounds: Vec::new(),
            steps: 0,
            revision: 0,
        }
    }

    /// A night that begins with the game `rules` say.
    #[must_use]
    pub fn own(
        rules: &OwnGame,
        kit: &StageKit,
        difficulty: Difficulty,
        mode: NightMode,
        luck: u64,
    ) -> Self {
        let mut night = Self::new(GameKind::OwnGame, kit, difficulty, mode, luck);
        night.game = Box::new(OwnPlay::new(kit, rules));
        night.game.set_difficulty(difficulty);
        night
    }

    /// Everybody's points by now.
    #[must_use]
    pub fn points(&self) -> [Option<u32>; MAX_PLAYERS] {
        std::array::from_fn(|p| self.here[p].then_some(self.points[p]))
    }

    /// Counts the round that has just ended.
    fn count(&mut self, hud: &ArcadeHud) {
        self.phase = Phase::Rest(REST);
        self.flash = None;
        let places = places(&hud.scores);
        let players = places.iter().flatten().count();
        if players < 2 {
            return;
        }
        let first: Vec<usize> = (0..MAX_PLAYERS).filter(|&p| places[p] == Some(0)).collect();
        if let [winner] = first[..] {
            self.flash = Some((winner, FLASH));
            self.sounds.push(ArcadeSfx::Winner.by(winner));
        }
        if self.mode == NightMode::Single {
            return;
        }
        self.rounds += 1;
        for (here, place) in self.here.iter_mut().zip(places) {
            *here |= place.is_some();
        }
        match self.mode {
            NightMode::Single => {}
            NightMode::BestOfThree => {
                if let [winner] = first[..] {
                    self.points[winner] += 1;
                    self.over = self.points[winner] >= 2;
                }
            }
            NightMode::Teams => {
                // The side whose players came in higher on the whole, however many it has.
                let mean = |side: usize| {
                    let of: Vec<usize> = (side..MAX_PLAYERS)
                        .step_by(2)
                        .filter_map(|p| places[p])
                        .collect();
                    (!of.is_empty()).then(|| of.iter().sum::<usize>() as f32 / of.len() as f32)
                };
                if let (Some(odd), Some(even)) = (mean(0), mean(1)) {
                    if (odd - even).abs() > 1e-3 {
                        let side = usize::from(even < odd);
                        for p in (side..MAX_PLAYERS).step_by(2) {
                            self.points[p] += 1;
                        }
                        self.over = self.points[side] >= 3;
                    }
                }
            }
            NightMode::Party => {
                for (points, place) in self.points.iter_mut().zip(places) {
                    *points += match place {
                        Some(place @ 0..=2) => 3 - place as u32,
                        _ => 0,
                    };
                }
                self.over = self.rounds >= PARTY;
            }
        }
        self.next = self.suggest();
    }

    /// The game that is offered next: the same one, or for a party another by luck.
    fn suggest(&mut self) -> GameKind {
        let now = self.game.kind();
        if self.mode != NightMode::Party {
            return now;
        }
        let others: Vec<GameKind> = GameKind::RACES.into_iter().filter(|&k| k != now).collect();
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 7;
        self.luck ^= self.luck << 17;
        others[(self.luck % others.len() as u64) as usize]
    }

    /// Whether the table comes after this round.
    fn has_table(&self) -> bool {
        self.mode != NightMode::Single && self.here.contains(&true)
    }

    /// Left and right choose the next game, where there is a choice.
    fn choose(&mut self, input: &ArcadeInput) {
        let held = f32::from(i8::from(input.right) - i8::from(input.left));
        let push = (1..MAX_PLAYERS)
            .filter_map(|p| input.aim(p).map(|aim| aim.axis_x))
            .chain([held, input.axis_x])
            .find(|x| x.abs() > CHOOSES);
        let Some(push) = push else {
            self.leaning = false;
            return;
        };
        if std::mem::replace(&mut self.leaning, true) || self.mode == NightMode::BestOfThree {
            return;
        }
        let games = GameKind::RACES;
        let at = games.iter().position(|&k| k == self.next).unwrap_or(0);
        let by = if push > 0.0 { 1 } else { games.len() - 1 };
        self.next = games[(at + by) % games.len()];
    }

    /// The next round, or the first of another night when this one is won.
    fn begin_next(&mut self) {
        if std::mem::take(&mut self.over) {
            self.rounds = 0;
            self.points = [0; MAX_PLAYERS];
            self.here = [false; MAX_PLAYERS];
        }
        if self.next == self.game.kind() {
            self.game.restart();
        } else {
            self.game = self.next.build(&self.kit, self.game.difficulty());
        }
        self.phase = Phase::Playing;
        self.leaning = false;
    }

    /// Who is in front now: more than one when they share it.
    fn leaders(&self) -> Vec<usize> {
        let most = seated(self.here).map(|p| self.points[p]).max();
        seated(self.here)
            .filter(|&p| Some(self.points[p]) == most)
            .collect()
    }

    /// The lines of the table.
    fn lines(&self) -> Vec<Row> {
        if self.mode == NightMode::Teams {
            let side = |side: usize| {
                let who: Vec<String> = (side..MAX_PLAYERS)
                    .step_by(2)
                    .filter(|&p| self.here[p])
                    .map(|p| format!("P{}", p + 1))
                    .collect();
                let points = self.points[side].to_string();
                (None, colour(side), who.join(" "), points)
            };
            return vec![side(0), side(1)];
        }
        let mut order: Vec<usize> = seated(self.here).collect();
        order.sort_by_key(|&p| std::cmp::Reverse(self.points[p]));
        order
            .into_iter()
            .map(|p| {
                (
                    Some(p),
                    colour(p),
                    format!("P{}", p + 1),
                    self.points[p].to_string(),
                )
            })
            .collect()
    }

    /// What the top of the table says.
    fn title(&self) -> String {
        if !self.over {
            return match self.mode {
                NightMode::Party => format!("ROUND {} OF {PARTY}", self.rounds),
                _ => format!("ROUND {}", self.rounds),
            };
        }
        let first = self.leaders();
        match (self.mode, &first[..]) {
            (NightMode::Teams, [p, ..]) if p % 2 == 0 => "THE ODD SIDE WINS!".to_string(),
            (NightMode::Teams, _) => "THE EVEN SIDE WINS!".to_string(),
            (_, [p]) => format!("P{} WINS THE NIGHT!", p + 1),
            _ => "SHARED BY THE BEST!".to_string(),
        }
    }

    fn draw_table(&self, canvas: &mut Canvas<'_>) {
        let [x, y, w, h] = self.page;
        let [wide, tall] = [canvas.w as f32, canvas.h as f32];
        canvas.span = [x, x + w];
        canvas.held = self.held;
        let cx = (x + 0.5 * w) * wide;
        let line = |k: f32| (y + k * h) * tall;
        let most = (hud_scale(canvas.h) as f32 * h / 0.87).round().max(2.0) as i32;
        // All in letters that fit: the longest line sets their size.
        let sized = |most: i32, units: i32| {
            let fits = (w * wide / (units + 10) as f32) as i32;
            most.min(fits).max(1)
        };
        let units = |words: &str| super::hud_font::layout(words).1;
        let title = self.title();
        canvas.text(cx, line(0.0), sized(most, units(&title)), &title, GOLD);
        // The rows stand under each other: the shape, whose they are, then the points, which
        // end at one place.
        let rows = self.lines();
        let every = (0.58 / rows.len().max(1) as f32).min(0.13);
        let (longest, places) = columns(&rows);
        // Eight fit: the letters are as small as the rows are near.
        let near = (every * h * tall / 9.0) as i32;
        let scale = sized(most.min(near), longest);
        let s = scale as f32;
        let left = cx - 0.5 * longest as f32 * s;
        for (k, ((player, rgb, who, points), at)) in rows.iter().zip(places).enumerate() {
            let top = line(0.14 + every * k as f32);
            if let Some(player) = player {
                let at = [left + 3.5 * s, top + 3.5 * s];
                draw_mark(canvas, *player, at, [2.6 * s; 2]);
            }
            for (words, middle) in [(who, at[0]), (points, at[1])] {
                canvas.text(left + middle * s, top, scale, words, *rgb);
            }
        }
        let next = format!("NEXT: {}", self.next.title());
        canvas.text(cx, line(0.78), sized(most, units(&next)), &next, LETTERS);
        let how = if self.mode == NightMode::BestOfThree {
            "SPACE TO START"
        } else {
            "LEFT RIGHT TO CHOOSE - SPACE TO START"
        };
        let how = self.held.words(how);
        let small = sized((most - 2).max(1), units(&how));
        canvas.text(cx, line(0.91), small, &how, GOLD);
    }
}

/// A player's shape before their row, with the gap after it, in cells.
const MARK: i32 = 12;
/// Between the longest name and the longest points, in cells.
const APART: i32 = 10;

/// How many cells the longest row of the table takes, and where in it the middle of each
/// row's name and of its points is: the names begin at one place and the points end at one.
fn columns(rows: &[Row]) -> (i32, Vec<[f32; 2]>) {
    let units = |words: &str| super::hud_font::layout(words).1;
    let most = |of: fn(&Row) -> &String| rows.iter().map(|r| units(of(r))).max().unwrap_or(0);
    let longest = MARK + most(|r| &r.2) + APART + most(|r| &r.3);
    let at = rows.iter().map(|(_, _, who, points)| {
        [
            MARK as f32 + 0.5 * units(who) as f32,
            longest as f32 - 0.5 * units(points) as f32,
        ]
    });
    (longest, at.collect())
}

impl RoomGame for Night {
    fn kind(&self) -> GameKind {
        self.game.kind()
    }

    fn step(&mut self, dt: f32, input: ArcadeInput) {
        self.held = input.held;
        self.steps += 1;
        self.revision += 1;
        if input.restart {
            // The round again: nothing is counted twice.
            self.restart();
            return;
        }
        let quiet = without_presses(input);
        let time = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        self.flash = self
            .flash
            .map(|(p, left)| (p, left - time))
            .filter(|(_, left)| *left > 0.0);
        match self.phase {
            Phase::Playing => {
                let waited = self.game.hud().waiting_launch;
                self.game.step(dt, input);
                let hud = self.game.hud();
                // Nobody may be taking them: no more than a game keeps itself.
                if self.sounds.len() < 32 {
                    if waited && !hud.waiting_launch && GameKind::RACES.contains(&hud.game) {
                        self.sounds.push(ArcadeSfx::Start.into());
                    }
                    let beat = self.pulse.step(time, &hud);
                    self.sounds.extend(beat.filter(|_| !input.quiet));
                }
                if hud.game_over {
                    self.count(&hud);
                }
            }
            Phase::Rest(left) => {
                self.game.step(dt, quiet);
                self.phase = if left > time {
                    Phase::Rest(left - time)
                } else if self.has_table() {
                    // A stick still held from the round chooses nothing.
                    self.leaning = true;
                    Phase::Table
                } else {
                    Phase::Result
                };
            }
            Phase::Result => {
                self.game.step(dt, input);
                if !self.game.hud().game_over {
                    self.phase = Phase::Playing;
                }
            }
            Phase::Table => {
                self.choose(&input);
                if input.somebody_pressed() {
                    self.begin_next();
                    for p in 0..MAX_PLAYERS {
                        if input.plays(p) {
                            self.rumble[p] = Some(RumblePulse::TAP);
                        }
                    }
                }
            }
        }
    }

    fn restart(&mut self) {
        self.revision += 1;
        if self.phase == Phase::Table {
            // The table is not to be lost by a wrong key: it goes on from there.
            self.begin_next();
        } else {
            self.game.restart();
            self.phase = Phase::Playing;
        }
        self.flash = None;
    }

    fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        if self.phase == Phase::Table {
            if let Some(mut canvas) = Canvas::over_black(out, width, height) {
                self.draw_table(&mut canvas);
            }
            return;
        }
        self.game.render_rgba(width, height, out);
        if let Some((winner, left)) = self.flash {
            // Soft eased winner glow around the frame edge (never floods the whole wall).
            let rgb = colour(winner);
            let t = (left / FLASH).clamp(0.0, 1.0);
            let ease = t * t * (3.0 - 2.0 * t);
            let gain = 0.35 * ease;
            let rim_x = (width as f32 * 0.08).max(4.0);
            let rim_y = (height as f32 * 0.08).max(4.0);
            for y in 0..height {
                let dy = y.min(height.saturating_sub(1).saturating_sub(y)) as f32 / rim_y;
                for x in 0..width {
                    let dx = x.min(width.saturating_sub(1).saturating_sub(x)) as f32 / rim_x;
                    let edge = (1.0 - dx.min(dy)).clamp(0.0, 1.0);
                    if edge <= 0.0 {
                        continue;
                    }
                    let w = gain * edge * edge;
                    let i = ((y * width + x) * 4) as usize;
                    if let Some(px) = out.get_mut(i..i + 3) {
                        for (c, add) in px.iter_mut().zip(rgb) {
                            *c = (f32::from(*c) + w * f32::from(add)).min(255.0) as u8;
                        }
                    }
                }
            }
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
        let night = (self.mode != NightMode::Single).then(|| NightHud {
            round: if self.phase == Phase::Playing {
                self.rounds + 1
            } else {
                self.rounds.max(1)
            },
            points: self.points(),
            next: (self.phase == Phase::Table).then_some(self.next),
            over: self.over,
        });
        ArcadeHud {
            night,
            ..self.game.hud()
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
        let mut all = self.game.take_sounds();
        all.append(&mut self.sounds);
        all
    }

    fn set_difficulty(&mut self, difficulty: Difficulty) {
        if difficulty == self.game.difficulty() {
            return;
        }
        self.revision += 1;
        self.game.set_difficulty(difficulty);
        if self.phase != Phase::Table {
            self.phase = Phase::Playing;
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
    fn would_do(&self) -> ArcadeInput {
        let mut input = self.game.would_do();
        input.launch |= self.phase == Phase::Table;
        input
    }
    fn light(&self, player: usize) -> Option<[u8; 3]> {
        self.game.light(player)
    }
    fn notice(&self) -> Option<String> {
        self.game.notice()
    }
    fn crowd_choice(&self) -> Option<[super::crowd::Choice; 2]> {
        (self.phase == Phase::Playing)
            .then(|| self.game.crowd_choice())
            .flatten()
    }
    fn apply_crowd_choice(&mut self, choice: &super::crowd::Choice) {
        if self.phase == Phase::Playing {
            self.game.apply_crowd_choice(choice);
        }
    }
}

#[cfg(test)]
#[path = "night_tests.rs"]
mod tests;
