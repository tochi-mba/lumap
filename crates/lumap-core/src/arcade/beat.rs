//! **Beat Catch**: notes fall down the surfaces and reach each one's catch bar on the beat of
//! the song that plays. Being under a note when it lands catches it; pressing on the beat as
//! well counts double.
//!
//! The beat comes in with the input ([`super::HeardBeat`]): the place in the song that is heard,
//! on the beats lumap found when it listened to it. The game keeps its own count of beats,
//! carries it on at the song's tempo and draws it gently onto the song's, so a late frame never
//! makes the notes jump. With no such song it keeps a steady beat of its own and ticks it.

use super::crowd::Choice;
use super::games::pointing;
use super::players::{colour, leader, seated, tally, MAX_PLAYERS};
use super::render::Canvas;
use super::table::{point_in, sides, table_game, Table, CURSOR_SPEED, GOLD, WHITE};
use super::{ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind, HeardBeat};
use crate::game::{RumblePulse, StageKit};

/// How long a round lasts, in seconds.
const ROUND_SECONDS: f32 = 60.0;
/// The most surfaces notes fall down.
const MOST: usize = 8;
/// A surface has one lane for each stretch this wide, in stage heights.
const LANE: f32 = 0.3;
/// The fewest lanes there are to move between.
const LEAST_LANES: usize = 3;
/// How far down a surface its catch bar is, and where a note comes in.
const BAR: f32 = 0.86;
const TOP: f32 = 0.04;
/// A note falls for this many beats.
const FALL: f64 = 4.0;
/// Catchers are this much quicker than the other games' cursors.
const QUICK: f32 = 2.0;
/// The least time between two notes, in seconds.
const LEAST_GAP: f32 = 0.33;
/// How quickly the count is drawn onto the song's, per second.
const PULL: f32 = 6.0;
const NOTE: [u8; 3] = [94, 214, 196];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ready,
    Running,
    Over,
}

/// A line down a surface that notes fall along: `u` across it.
#[derive(Debug, Clone, Copy)]
struct Lane {
    zone: usize,
    u: f32,
    /// Where it meets the catch bar.
    bar: [f32; 2],
}

/// A falling note.
#[derive(Debug, Clone, Copy)]
struct Note {
    lane: usize,
    /// The beat it lands on, in the game's count.
    beat: f64,
    /// The first of a bar: bigger and gold.
    strong: bool,
    /// What each player got for it: nothing yet, 1 caught, 2 caught on the beat.
    got: [u32; MAX_PLAYERS],
}

/// The numbers a difficulty plays with.
struct Pace {
    /// How near a catcher must be, in stage heights.
    reach: f32,
    /// How far off the beat a press may be, in seconds.
    window: f32,
    /// The usual beats between notes, and the chance of the other spacing.
    every: f64,
    other: f64,
    chance: f32,
    /// The tempo it keeps by itself, in beats a minute.
    bpm: f32,
}

fn pace(difficulty: Difficulty) -> Pace {
    match difficulty {
        Difficulty::Chill => Pace {
            reach: 0.12,
            window: 0.18,
            every: 2.0,
            other: 4.0,
            chance: 0.15,
            bpm: 84.0,
        },
        Difficulty::Normal => Pace {
            reach: 0.09,
            window: 0.14,
            every: 1.0,
            other: 2.0,
            chance: 0.35,
            bpm: 104.0,
        },
        Difficulty::Arcade => Pace {
            reach: 0.07,
            window: 0.1,
            every: 1.0,
            other: 0.5,
            chance: 0.3,
            bpm: 126.0,
        },
    }
}

/// A game of Beat Catch.
#[derive(Debug, Clone)]
pub struct BeatCatch {
    table: Table,
    lanes: Vec<Lane>,
    phase: Phase,
    time_left: f32,
    /// Beats counted so far, fractions and all, and how many go to a minute.
    count: f64,
    bpm: f32,
    /// The count follows a song.
    song: bool,
    notes: Vec<Note>,
    /// The beat the next note lands on, and its lane.
    next: f64,
    lane: usize,
    scores: [u32; MAX_PLAYERS],
    streaks: [u32; MAX_PLAYERS],
    best: u32,
    /// Optional crowd tempo nudge (`Some(true)` = faster notes, `Some(false)` = slower).
    crowd_fast: Option<bool>,
}

/// The lanes down the table's surfaces: more on a wide one, and at least [`LEAST_LANES`].
fn lay_lanes(table: &Table) -> Vec<Lane> {
    let wide = |i: usize| sides(&table.zones[i].corners, table.aspect)[0];
    let mut each: Vec<usize> = (0..table.zones.len())
        .map(|i| ((wide(i) / LANE).round() as usize).clamp(1, 4))
        .collect();
    while each.iter().sum::<usize>() < LEAST_LANES {
        let Some(widest) = (0..each.len())
            .max_by(|&a, &b| (wide(a) / each[a] as f32).total_cmp(&(wide(b) / each[b] as f32)))
        else {
            break;
        };
        each[widest] += 1;
    }
    each.iter()
        .enumerate()
        .flat_map(|(zone, &n)| (0..n).map(move |k| (zone, (k as f32 + 0.5) / n as f32)))
        .map(|(zone, u)| Lane {
            zone,
            u,
            bar: point_in(&table.zones[zone].corners, u, BAR),
        })
        .collect()
}

impl BeatCatch {
    /// A game on the surfaces in `kit`, at [`Difficulty::Normal`].
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        let mut table = Table::new(kit, 1, MOST);
        // A quick song has more than 99 points in a round.
        table.digits = 3;
        let lanes = lay_lanes(&table);
        let mut game = Self {
            table,
            lanes,
            phase: Phase::Ready,
            time_left: ROUND_SECONDS,
            count: 0.0,
            bpm: 0.0,
            song: false,
            notes: Vec::new(),
            next: 0.0,
            lane: 0,
            scores: [0; MAX_PLAYERS],
            streaks: [0; MAX_PLAYERS],
            best: 0,
            crowd_fast: None,
        };
        game.begin_again();
        game
    }

    fn begin_again(&mut self) {
        self.table.clear();
        self.phase = Phase::Ready;
        self.time_left = ROUND_SECONDS;
        self.count = 0.0;
        self.bpm = pace(self.table.difficulty).bpm;
        self.song = false;
        self.notes.clear();
        self.next = 0.0;
        self.scores = [0; MAX_PLAYERS];
        self.streaks = [0; MAX_PLAYERS];
        self.crowd_fast = None;
        self.place_catchers();
    }

    fn play(&mut self, dt: f32, input: &ArcadeInput) {
        self.table.steer(input, dt * QUICK);
        self.keep_time(dt, input.beat);
        self.place_catchers();
        if self.phase != Phase::Over {
            // Somebody new comes in at once; one who is gone stands in nobody's way.
            self.table.seat(input);
        }
        match self.phase {
            Phase::Ready => {
                if input.somebody_pressed() {
                    self.phase = Phase::Running;
                    // The first notes come in at the top.
                    self.next = self.count.ceil() + FALL;
                    self.lane = self.nearest_lane(self.table.hands[0][0]);
                    self.table.buzz(0, RumblePulse::TAP);
                }
            }
            Phase::Running => {
                self.send_notes();
                for p in seated(self.table.here) {
                    self.catch(p, input.pressed(p));
                }
                let late = f64::from(pace(self.table.difficulty).window * self.bpm / 60.0);
                let count = self.count;
                for p in 0..MAX_PLAYERS {
                    if self
                        .notes
                        .iter()
                        .any(|n| count - n.beat > late && n.got[p] == 0)
                    {
                        self.streaks[p] = 0;
                    }
                }
                self.notes.retain(|n| count - n.beat <= late);
                self.time_left -= dt;
                if self.time_left <= 0.0 {
                    self.end();
                }
            }
            Phase::Over => {
                if input.somebody_pressed() {
                    self.begin_again();
                }
            }
        }
    }

    /// Counts on by `dt` seconds and draws the count onto the song's.
    fn keep_time(&mut self, dt: f32, beat: Option<HeardBeat>) {
        let before = self.count.floor();
        let beat = beat.filter(|b| b.bpm.is_finite() && b.bpm > 0.0 && b.since.is_finite());
        self.song = beat.is_some();
        if let Some(b) = beat {
            self.bpm = b.bpm.clamp(30.0, 300.0);
        }
        self.count += f64::from(dt * self.bpm / 60.0);
        if let Some(b) = beat {
            // Where the song is in its bar.
            let place = f64::from(b.in_bar) + f64::from(b.since.max(0.0) * self.bpm / 60.0);
            let mut off = (place - self.count).rem_euclid(4.0);
            if off > 2.0 {
                off -= 4.0;
            }
            // Whole beats off (the song was moved, or another began) only change which beat is
            // called which: what is falling falls on, and never jumps.
            let whole = off.round();
            self.count += whole;
            self.next += whole;
            for n in &mut self.notes {
                n.beat += whole;
            }
            let pull = if self.phase == Phase::Running {
                f64::from((PULL * dt).min(1.0))
            } else {
                1.0
            };
            self.count += (off - whole) * pull;
        } else if self.phase == Phase::Running && self.count.floor() > before {
            self.table.play_sfx(ArcadeSfx::Tick);
        }
    }

    /// The lanes other than `from` a catcher can get to from it in `beats`.
    fn open_lanes(&self, from: usize, beats: f64) -> Vec<usize> {
        let x = self.lanes[from].bar[0];
        let secs = beats as f32 * 60.0 / self.bpm;
        let way = 0.7 * CURSOR_SPEED * QUICK * secs + pace(self.table.difficulty).reach;
        (0..self.lanes.len())
            .filter(|&i| i != from)
            .filter(|&i| (self.lanes[i].bar[0] - x).abs() * self.table.aspect <= way)
            .collect()
    }

    /// Lets the notes that are due come in at the top, each where a catcher can get to from the
    /// one before.
    fn send_notes(&mut self) {
        let Pace {
            every,
            other,
            chance,
            ..
        } = pace(self.table.difficulty);
        while self.next <= self.count + FALL {
            self.notes.push(Note {
                lane: self.lane,
                beat: self.next,
                strong: self.next.rem_euclid(4.0) < 0.25,
                got: [0; MAX_PLAYERS],
            });
            let mut gap = if self.table.random() < chance {
                other
            } else {
                every
            };
            match self.crowd_fast {
                Some(true) => gap = (gap * 0.5).max(0.5),
                Some(false) => gap = (gap * 2.0).min(4.0),
                None => {}
            }
            // A very fast song has notes on every other beat.
            while gap as f32 * 60.0 / self.bpm < LEAST_GAP {
                gap *= 2.0;
            }
            let mut open = self.open_lanes(self.lane, gap);
            if open.is_empty() && self.table.random() < 0.6 {
                // The others are far away: a longer rest now and then, to get there.
                while open.is_empty() && gap < 8.0 {
                    gap += 1.0;
                    open = self.open_lanes(self.lane, gap);
                }
            }
            // Now and then the same lane twice.
            let pick = self.table.random_below(open.len() * 5 + 1);
            self.lane = open.get(pick / 5).copied().unwrap_or(self.lane);
            self.next += gap;
        }
    }

    /// Whether player `p`'s catcher is under lane `lane`.
    fn under(&self, p: usize, lane: usize) -> bool {
        let off = (self.lanes[lane].bar[0] - self.table.hands[p][0]).abs() * self.table.aspect;
        off <= pace(self.table.difficulty).reach
    }

    /// Gives player `p` the notes that land on their catcher, and double for pressing in time.
    fn catch(&mut self, p: usize, pressed: bool) {
        let window = f64::from(pace(self.table.difficulty).window);
        let a_beat = f64::from(60.0 / self.bpm);
        for i in 0..self.notes.len() {
            let Note {
                lane, beat, got, ..
            } = self.notes[i];
            let late = (self.count - beat) * a_beat;
            let on_beat = pressed && late.abs() <= window;
            // A press just after still doubles what landed by itself.
            let now = if on_beat && got[p] < 2 {
                2
            } else if got[p] == 0 && (0.0..=window).contains(&late) {
                1
            } else {
                continue;
            };
            if !self.under(p, lane) {
                continue;
            }
            if got[p] == 0 {
                self.streaks[p] += 1;
            }
            self.notes[i].got[p] = now;
            self.scores[p] += now - got[p];
            self.best = self.best.max(self.scores[p]);
            self.table.zones[self.lanes[lane].zone].flash = 1.0;
            let bar = self.lanes[lane].bar;
            if now == 2 {
                self.table.play_sfx(ArcadeSfx::PowerUp.by(p).at(bar));
                self.table.buzz(p, RumblePulse::BRICK);
            } else {
                self.table.play_sfx(ArcadeSfx::PaddleBounce.by(p).at(bar));
                self.table.buzz(p, RumblePulse::new(0.3, 0.6, 70));
            }
        }
    }

    /// Puts each catcher at the height of a bar: of the soonest note it is under, else of the
    /// nearest lane.
    fn place_catchers(&mut self) {
        for p in 0..MAX_PLAYERS {
            let at = self.table.hands[p];
            let soon = self
                .notes
                .iter()
                .filter(|n| n.got[p] == 0 && self.under(p, n.lane))
                .min_by(|a, b| a.beat.total_cmp(&b.beat))
                .map(|n| n.lane);
            let lane = soon.unwrap_or_else(|| self.nearest_lane(at[0]));
            self.table.hands[p][1] = self.lanes[lane].bar[1];
        }
    }

    /// The lane nearest to `x` across the picture.
    fn nearest_lane(&self, x: f32) -> usize {
        let far = |i: usize| (self.lanes[i].bar[0] - x).abs();
        (0..self.lanes.len())
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
            .unwrap_or(0)
    }

    fn end(&mut self) {
        self.time_left = 0.0;
        self.phase = Phase::Over;
        self.notes.clear();
        self.table.play_sfx(ArcadeSfx::WaveClear);
        match self.winner() {
            Some(p) => self.table.buzz(p, RumblePulse::DOOR_BREACH),
            None => self.table.buzz_all(RumblePulse::DOOR_BREACH),
        }
    }

    /// Who won a round of several that is over, if anybody did.
    fn winner(&self) -> Option<usize> {
        leader(&self.scores, self.table.here).filter(|_| self.phase == Phase::Over)
    }

    fn score(&self) -> ArcadeHud {
        ArcadeHud {
            score: self.scores[0],
            high_score: self.best,
            wave: 1,
            combo: self.streaks[0],
            game_over: self.phase == Phase::Over,
            waiting_launch: self.phase == Phase::Ready,
            rival_score: self.table.here[1].then_some(self.scores[1]),
            scores: tally(&self.scores, self.table.here),
            seconds_left: Some(self.time_left.max(0.0).ceil() as u32),
            ..ArcadeHud::of(GameKind::BeatCatch)
        }
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        // The bars brighten on the beat.
        let beat = (1.0 - self.count.rem_euclid(1.0) as f32).powi(2);
        for zone in &self.table.zones {
            let quad = zone.corners.map(|c| canvas.at(c));
            canvas.keep_to(quad);
            let side = (1.4 + 2.0 * zone.flash) * unit;
            canvas.outline(quad, side.max(1.0), [70, 90, 120], 0.8);
            let [a, b] = [0.0, 1.0].map(|u| canvas.at(point_in(&zone.corners, u, BAR)));
            canvas.line(a, b, (1.0 + 1.8 * beat) * unit, GOLD, 0.45 + 0.5 * beat);
        }
        for n in &self.notes {
            let lane = self.lanes[n.lane];
            let corners = self.table.zones[lane.zone].corners;
            let fallen = 1.0 - ((n.beat - self.count) / FALL) as f32;
            let v = TOP + (BAR - TOP) * fallen;
            if v < 0.0 || n.got.contains(&2) || (n.got[0] > 0 && self.table.crowd() < 2) {
                continue;
            }
            canvas.keep_to(corners.map(|c| canvas.at(c)));
            let at = canvas.at(point_in(&corners, lane.u, v));
            let (size, rgb) = if n.strong {
                (0.024, GOLD)
            } else {
                (0.018, NOTE)
            };
            let r = self.table.round(canvas, size);
            canvas.glow(at, r.map(|v| v * 2.4), rgb, 0.5);
            canvas.disc(at, r, rgb, 1.0);
            canvas.disc(at, r.map(|v| v * 0.4), WHITE, 0.9);
        }
        canvas.clip = None;
        let half = pace(self.table.difficulty).reach / self.table.aspect;
        for p in seated(self.table.here) {
            let [x, y] = self.table.hands[p];
            // Each a little lower than the one before, so all can be seen on one bar.
            let y = y + 0.012 * p as f32;
            let (a, b) = (canvas.at([x - half, y]), canvas.at([x + half, y]));
            canvas.line(a, b, 3.2 * unit, colour(p), 0.95);
        }
        self.draw_score(canvas);
    }

    fn draw_score(&self, canvas: &mut Canvas<'_>) {
        let secs = self.time_left.max(0.0).ceil() as u32;
        let clock = format!("{}:{:02}", secs / 60, secs % 60);
        let a = self.scores[0];
        let race = self.table.crowd() > 1;
        let over = match self.winner() {
            Some(p) => format!("P{} WINS - PRESS SPACE", p + 1),
            None if race => "TIE - PRESS SPACE".to_string(),
            None => format!("{a} POINTS - PRESS SPACE"),
        };
        let middle = match self.phase {
            Phase::Ready => Some("SPACE TO START"),
            Phase::Over => Some(over.as_str()),
            Phase::Running => None,
        };
        let top = match self.phase {
            Phase::Ready if self.song => format!("ON THE SONG   {:.0} BPM", self.bpm),
            Phase::Ready => format!("NO SONG: OWN BEAT   {:.0} BPM", self.bpm),
            _ if race => {
                let says = |p: usize| format!("P{} {}", p + 1, self.scores[p]);
                self.table.draw_everybody(canvas, says, Some(clock));
                self.table.draw_middle(canvas, middle);
                return;
            }
            _ => format!("SCORE {a}   STREAK {}   {clock}", self.streaks[0]),
        };
        self.table.draw_words(canvas, &top, middle);
    }
    /// Offers Fast vs Slow note density choices while the round is running.
    fn crowd_choices(&self) -> Option<[Choice; 2]> {
        if self.phase != Phase::Running {
            return None;
        }
        Some([
            Choice::new("pace:fast", "Fast notes").with_rgb(GOLD),
            Choice::new("pace:slow", "Slow notes").with_rgb(NOTE),
        ])
    }

    /// Applies the crowd's fast/slow note pace within safe reachability bounds.
    fn apply_crowd_choice(&mut self, choice: &Choice) {
        if self.phase != Phase::Running {
            return;
        }
        match choice.id.as_str() {
            "pace:fast" => self.crowd_fast = Some(true),
            "pace:slow" => self.crowd_fast = Some(false),
            _ => {}
        }
    }
}

impl BeatCatch {
    /// Under the note that lands next, pressing as it does.
    fn next_move(&self) -> ArcadeInput {
        let hand = self.table.hands[0];
        let coming = self.notes.iter().filter(|n| n.got[0] == 0);
        let Some(note) = coming.min_by(|a, b| a.beat.total_cmp(&b.beat)) else {
            let mut input = pointing(hand);
            input.launch = matches!(self.phase, Phase::Ready | Phase::Over);
            return input;
        };
        let mut input = pointing(self.lanes[note.lane].bar);
        input.launch = (self.count - note.beat).abs() < 0.08;
        input
    }
}

table_game!(
    BeatCatch,
    GameKind::BeatCatch;
    fn would_do(&self) -> ArcadeInput {
        self.next_move()
    }
    fn crowd_choice(&self) -> Option<[Choice; 2]> {
        self.crowd_choices()
    }
    fn apply_crowd_choice(&mut self, choice: &Choice) {
        self.apply_crowd_choice(choice);
    }
);

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::table::tests::{room, rooms};
    use super::*;
    use crate::arcade::{PadAim, RoomGame};

    const DT: f32 = 1.0 / 60.0;

    fn game() -> BeatCatch {
        BeatCatch::from_stage_kit(&room(&[
            [0.05, 0.1, 0.15, 0.7],
            [0.4, 0.2, 0.15, 0.7],
            [0.8, 0.1, 0.15, 0.6],
        ]))
    }

    /// A song of `bpm` that has played `into` seconds, its first bar at 0.
    fn song(bpm: f64, into: f64) -> HeardBeat {
        let beats = into * bpm / 60.0;
        HeardBeat {
            since: ((beats - beats.floor()) * 60.0 / bpm) as f32,
            bpm: bpm as f32,
            in_bar: (beats.floor() as i64).rem_euclid(4) as u8,
        }
    }

    /// Plays `seconds`, the catcher taken straight to the soonest note, pressing at the moment
    /// the note lands when `press` says so. `beat` gives the song at a time.
    fn follow(
        g: &mut BeatCatch,
        seconds: f32,
        press: bool,
        beat: impl Fn(f64) -> Option<HeardBeat>,
    ) {
        for k in 0..(seconds / DT) as u32 {
            let soon = g
                .notes
                .iter()
                .filter(|n| n.got[0] == 0)
                .min_by(|a, b| a.beat.total_cmp(&b.beat))
                .copied();
            if let Some(n) = soon {
                g.table.hands[0][0] = g.lanes[n.lane].bar[0];
            }
            let input = ArcadeInput {
                launch: g.phase == Phase::Ready
                    || (press && soon.is_some_and(|n| (n.beat - g.count).abs() < 0.04)),
                beat: beat(f64::from(k) * f64::from(DT)),
                ..ArcadeInput::default()
            };
            g.step(DT, input);
        }
    }

    #[test]
    fn notes_land_on_the_songs_beats() {
        let mut g = game();
        // Started off the beat: the count finds the song's at once.
        let at = |t: f64| Some(song(100.0, t + 7.3));
        follow(&mut g, 12.0, false, at);
        assert!(g.song && g.bpm == 100.0);
        assert!(!g.take_sfx().contains(&ArcadeSfx::Tick), "the song beats");
        let played = 12.0 - f64::from(DT) + 7.3;
        let beats = played * 100.0 / 60.0;
        let off = (beats - g.count).rem_euclid(4.0);
        assert!(!(0.05..=3.95).contains(&off), "{off} beats off the bar");
        assert!(g.notes.iter().all(|n| n.beat.fract() == 0.0));
        assert!(g
            .notes
            .iter()
            .all(|n| n.strong == (n.beat.rem_euclid(4.0) == 0.0)));
        assert!(g.scores[0] > 6, "{}", g.scores[0]);
    }

    #[test]
    fn a_song_that_jumps_never_makes_the_notes_jump() {
        let mut g = game();
        follow(&mut g, 6.0, false, |t| Some(song(120.0, t)));
        let before: Vec<f64> = g.notes.iter().map(|n| n.beat - g.count).collect();
        // Moved on by a little more than two beats and a half.
        g.step(
            DT,
            ArcadeInput {
                beat: Some(song(120.0, 6.0 + 1.3)),
                ..ArcadeInput::default()
            },
        );
        let after: Vec<f64> = g.notes.iter().map(|n| n.beat - g.count).collect();
        for (b, a) in before.iter().zip(&after) {
            assert!((b - a).abs() < 0.15, "{b} then {a}");
        }
    }

    #[test]
    fn with_no_song_it_ticks_its_own_beat() {
        let mut g = game();
        follow(&mut g, 10.0, false, |_| None);
        assert!(!g.song);
        let ticks = g
            .take_sfx()
            .iter()
            .filter(|s| **s == ArcadeSfx::Tick)
            .count();
        assert!((10..=18).contains(&ticks), "{ticks} ticks at 104 a minute");
        // A tempo that is none is no song.
        g.step(
            DT,
            ArcadeInput {
                beat: Some(HeardBeat {
                    since: 0.1,
                    bpm: f32::NAN,
                    in_bar: 2,
                }),
                ..ArcadeInput::default()
            },
        );
        assert!(!g.song && g.bpm == 104.0);
        // Before the round the count is put where the song is at once.
        g.restart();
        g.step(
            DT,
            ArcadeInput {
                beat: Some(HeardBeat {
                    since: 0.25,
                    bpm: 60.0,
                    in_bar: 2,
                }),
                ..ArcadeInput::default()
            },
        );
        assert!((g.count.rem_euclid(4.0) - 2.25).abs() < 1e-6);
    }

    #[test]
    fn being_there_catches_and_pressing_on_the_beat_doubles() {
        let (mut quiet, mut sharp) = (game(), game());
        follow(&mut quiet, 20.0, false, |_| None);
        follow(&mut sharp, 20.0, true, |_| None);
        assert!(quiet.scores[0] > 10);
        assert!(quiet.streaks[0] > 10 && sharp.streaks[0] > 10);
        assert!(
            sharp.scores[0] * 10 >= quiet.scores[0] * 17,
            "{:?} {:?}",
            sharp.scores,
            quiet.scores
        );
        assert!(sharp.take_sfx().contains(&ArcadeSfx::PowerUp));

        // Away from every lane nothing is caught, and the streak ends.
        let best = quiet.best;
        for _ in 0..300 {
            quiet.table.hands[0][0] = 0.3;
            quiet.step(DT, ArcadeInput::default());
        }
        assert_eq!((quiet.streaks[0], quiet.best), (0, best));
        assert_eq!(quiet.hud().combo, 0);
    }

    #[test]
    fn somebody_in_a_later_seat_comes_in_and_goes_without_ending_the_round() {
        let mut g = game();
        g.step(
            DT,
            ArcadeInput {
                launch: true,
                ..ArcadeInput::default()
            },
        );
        let mut input = ArcadeInput::default();
        input.more[2] = Some(PadAim::default());
        for _ in 0..(20.0 / DT) as u32 {
            if let Some(n) = g.notes.first() {
                g.table.hands[4][0] = g.lanes[n.lane].bar[0];
            }
            g.step(DT, input);
        }
        let caught = g.hud().scores[4].unwrap();
        assert!(caught > 5, "{caught}");
        assert_eq!(g.hud().rival_score, None, "nobody sits in seat 2");
        g.step(DT, ArcadeInput::default());
        assert_eq!(g.hud().scores, [None; MAX_PLAYERS]);
        assert!(!g.hud().game_over);
    }

    #[test]
    fn two_pads_each_catch_for_themselves() {
        let mut g = game();
        let both = |launch| ArcadeInput {
            launch,
            player2: Some(PadAim::default()),
            ..ArcadeInput::default()
        };
        g.step(DT, both(true));
        for _ in 0..(61.0 / DT) as u32 {
            if let Some(n) = g.notes.first() {
                g.table.hands[1][0] = g.lanes[n.lane].bar[0];
            }
            g.table.hands[0][0] = 0.3;
            g.step(DT, both(false));
        }
        assert!(g.hud().game_over);
        assert_eq!(g.winner(), Some(1));
        assert!(g.hud().rival_score.unwrap() > 20 && g.hud().score == 0);
        assert!(g.take_second_rumble().is_some());
        g.step(DT, both(true));
        assert!(g.hud().waiting_launch);
    }

    #[test]
    fn every_note_can_be_reached_from_the_one_before() {
        for difficulty in Difficulty::ALL {
            let mut g = game();
            g.set_difficulty(difficulty);
            g.phase = Phase::Running;
            let mut last: Option<Note> = None;
            let mut lanes = std::collections::BTreeSet::new();
            for _ in 0..4000 {
                g.step(DT, ArcadeInput::default());
                for &n in &g.notes {
                    lanes.insert(n.lane);
                    if let Some(l) = last.filter(|l| n.beat > l.beat) {
                        let secs = (n.beat - l.beat) as f32 * 60.0 / g.bpm;
                        let far = (g.lanes[n.lane].bar[0] - g.lanes[l.lane].bar[0]).abs()
                            * g.table.aspect;
                        let can = CURSOR_SPEED * QUICK * secs + pace(difficulty).reach;
                        assert!(far <= can, "{far} in {secs} s");
                    }
                    if last.is_none_or(|l| n.beat > l.beat) {
                        last = Some(n);
                    }
                }
                if g.phase == Phase::Over {
                    break;
                }
            }
            assert_eq!(lanes.len(), 3, "no lane is left out at {difficulty:?}");
        }
    }

    #[test]
    fn it_plays_and_draws_in_every_room() {
        let mut buf = vec![0u8; 320 * 180 * 4];
        for kit in rooms() {
            let mut g = BeatCatch::from_stage_kit(&kit);
            assert!((LEAST_LANES..=MOST * 4).contains(&g.lanes.len()));
            g.render_rgba(320, 180, &mut buf);
            // A song too fast for a note on every beat.
            follow(&mut g, 8.0, true, |t| Some(song(250.0, t)));
            assert!(g.scores[0] > 0);
            for pair in g.notes.windows(2) {
                assert!((pair[1].beat - pair[0].beat) * 60.0 / 250.0 >= f64::from(LEAST_GAP));
            }
            g.render_rgba(320, 180, &mut buf);
            assert!(buf.chunks_exact(4).any(|p| p[1] > 150));
            follow(&mut g, 60.0, false, |_| None);
            assert!(g.hud().game_over);
            g.render_rgba(320, 180, &mut buf);
        }
    }

    #[test]
    fn crowd_fast_and_slow_choices_apply_safely_without_breaking_spacing() {
        let mut g = game();
        assert_eq!(g.crowd_choice(), None);
        g.step(
            DT,
            ArcadeInput {
                launch: true,
                ..ArcadeInput::default()
            },
        );
        let choices = g.crowd_choice().unwrap();
        assert_eq!(choices[0].id, "pace:fast");
        assert_eq!(choices[1].id, "pace:slow");
        g.apply_crowd_choice(&choices[0]);
        assert_eq!(g.crowd_fast, Some(true));
        follow(&mut g, 4.0, false, |_| None);
        assert!(g.notes.windows(2).all(|p| {
            (p[1].beat - p[0].beat) * 60.0 / f64::from(g.bpm) >= f64::from(LEAST_GAP) - 1e-4
        }));
        g.apply_crowd_choice(&choices[1]);
        assert_eq!(g.crowd_fast, Some(false));
    }
}
