//! **Cool Wall**: surge after surge, surfaces heat up one after another from amber to red, and
//! the players have until the surge strikes to stand on one that stayed cool. Whoever is on a
//! hot surface then, or on none, loses a life. The surface a player stands on always heats, so
//! nobody can stay put; and a surge always leaves time to get from any surface to the nearest
//! cool one, however far apart the room's things are. Two to eight play until one is left
//! standing.

use super::crowd::Choice;
use super::games::pointing;
use super::geom;
use super::players::{colour, seated, tally, MAX_PLAYERS};
use super::render::Canvas;
use super::table::{table_game, Table, CURSOR_SPEED, GOLD, WHITE};
use super::{ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind};
use crate::game::{RumblePulse, StageKit};

/// Fewer places than this leave nowhere to go.
const LEAST: usize = 3;
/// More than this is more than can be watched.
const MOST: usize = 12;
/// All of a surge's hot surfaces have started to heat by this share of it.
const SHOWN_BY: f32 = 0.4;
/// The time a player is given to see where to go, in seconds.
const REACTION: f32 = 0.5;
/// How long a strike is shown before the next surge, in seconds.
const STRIKE: f32 = 1.2;
/// Each surge is this much as long as the one before, until it would be too short to play.
const QUICKER: f32 = 0.94;
/// A surface that stays cool.
const ICE: [u8; 3] = [70, 160, 230];
const AMBER: [u8; 3] = [255, 160, 30];
const RED: [u8; 3] = [255, 36, 20];

/// Where a game is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for Launch.
    Ready,
    /// Surfaces are heating.
    Heating,
    /// The surge struck; this many seconds of showing it are left.
    Struck(f32),
    /// Nobody, or only one of several, is left.
    Over,
}

/// A game of Cool Wall.
#[derive(Debug, Clone)]
pub struct CoolWall {
    table: Table,
    phase: Phase,
    lives: [u32; MAX_PLAYERS],
    scores: [u32; MAX_PLAYERS],
    best: u32,
    surge: u32,
    /// When each place starts to heat in this surge, in seconds; `None` stays cool.
    heats_at: Vec<Option<f32>>,
    /// How long the surge has run, and when it strikes.
    time: f32,
    length: f32,
    /// Seconds until each pad may throb again.
    throb_in: [f32; MAX_PLAYERS],
    /// Who the last strike caught.
    caught: [bool; MAX_PLAYERS],
    /// Surface index preferred by the crowd to heat next (never leaves zero cool surfaces).
    crowd_heat_first: Option<usize>,
}

/// A colour `t` of the way from `a` to `b`.
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| {
        let (a, b) = (f32::from(a[i]), f32::from(b[i]));
        (a + (b - a) * t.clamp(0.0, 1.0)).round() as u8
    })
}

/// What heat `h` (0 to 1) looks like: ice, amber, red.
fn heat_colour(h: f32) -> [u8; 3] {
    if h <= 0.0 {
        ICE
    } else {
        mix(AMBER, RED, h)
    }
}

impl CoolWall {
    /// A game on the surfaces in `kit`, at [`Difficulty::Normal`].
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        let mut table = Table::new(kit, LEAST, MOST);
        // The lives.
        table.digits = 1;
        let places = table.zones.len();
        let mut game = Self {
            table,
            phase: Phase::Ready,
            lives: [0; MAX_PLAYERS],
            scores: [0; MAX_PLAYERS],
            best: 0,
            surge: 0,
            heats_at: vec![None; places],
            time: 0.0,
            length: 1.0,
            throb_in: [0.0; MAX_PLAYERS],
            caught: [false; MAX_PLAYERS],
            crowd_heat_first: None,
        };
        game.begin_again();
        game
    }

    fn begin_again(&mut self) {
        self.table.clear();
        self.phase = Phase::Ready;
        self.lives = [self.table.difficulty.tuning().lives; MAX_PLAYERS];
        self.scores = [0; MAX_PLAYERS];
        self.surge = 0;
        self.heats_at.fill(None);
        self.time = 0.0;
        self.throb_in = [0.0; MAX_PLAYERS];
        self.caught = [false; MAX_PLAYERS];
        self.crowd_heat_first = None;
    }

    /// Whether player `p` is in the game with a life left.
    fn stands(&self, p: usize) -> bool {
        self.lives[p] > 0 && self.table.here[p]
    }

    /// Everybody who is in the game with a life left, in order.
    fn standing(&self) -> impl Iterator<Item = usize> {
        let lives = self.lives;
        seated(self.table.here).filter(move |&p| lives[p] > 0)
    }

    fn play(&mut self, dt: f32, input: &ArcadeInput) {
        self.table.steer(input, dt);
        let start = input.somebody_pressed();
        if self.phase != Phase::Over {
            // A pad that is gone (its battery, out of reach) does not end the others' game.
            self.table.leave(input);
        }
        match self.phase {
            Phase::Ready => {
                // A pad joins before a game, not in the middle of one.
                self.table.seat(input);
                if start {
                    self.table.play_sfx(ArcadeSfx::PaddleBounce);
                    self.begin_surge();
                }
            }
            Phase::Heating => {
                self.time += dt;
                self.throb(dt);
                if self.time >= self.length {
                    self.strike();
                }
            }
            Phase::Struck(left) if left > dt => self.phase = Phase::Struck(left - dt),
            Phase::Struck(_) => self.after_strike(),
            Phase::Over => {
                if start {
                    self.begin_again();
                }
            }
        }
    }

    /// Picks what heats next and for how long.
    fn begin_surge(&mut self) {
        self.surge += 1;
        self.caught = [false; MAX_PLAYERS];
        let n = self.table.zones.len();
        let [base, shortest, extra] = match self.table.difficulty {
            Difficulty::Chill => [4.6, 2.6, 0.0],
            Difficulty::Normal => [3.6, 1.8, 0.0],
            Difficulty::Arcade => [2.8, 1.2, 1.0],
        };
        // Where somebody stands heats first; the rest in a shuffled order.
        let mut order: Vec<usize> = Vec::with_capacity(n);
        for p in self.standing() {
            if let Some(at) = self.table.under(self.table.hands[p]) {
                if !order.contains(&at) {
                    order.push(at);
                }
            }
        }
        if order.len() == n {
            // Somebody is on every one of them: which stays cool is drawn.
            order.clear();
        }
        let stood_on = order.len();
        order.extend(
            (0..n)
                .filter(|i| !order[..stood_on].contains(i))
                .collect::<Vec<_>>(),
        );
        let crowd_pinned = self
            .crowd_heat_first
            .take()
            .filter(|&pref| pref < n)
            .and_then(|pref| {
                order[stood_on..]
                    .iter()
                    .position(|&idx| idx == pref)
                    .map(|rel| {
                        order.swap(stood_on, stood_on + rel);
                        1usize
                    })
            })
            .unwrap_or(0);
        for i in (stood_on + crowd_pinned + 1..n).rev() {
            let j = stood_on
                + crowd_pinned
                + self.table.random_below(i - (stood_on + crowd_pinned) + 1);
            order.swap(i, j);
        }
        let hot = (1 + self.surge as usize / 2 + extra as usize).clamp(stood_on.max(1), n - 1);
        order.truncate(hot);
        self.heats_at.fill(None);
        for &i in &order {
            self.heats_at[i] = Some(0.0);
        }
        self.length = (base * QUICKER.powi(self.surge as i32 - 1))
            .max(shortest)
            .max(self.least_time());
        for (k, &i) in order.iter().enumerate() {
            self.heats_at[i] = Some(self.length * SHOWN_BY * k as f32 / hot as f32);
        }
        self.time = 0.0;
        self.phase = Phase::Heating;
    }

    /// The shortest surge that still leaves time, once every hot surface shows, to go from any
    /// surface or any player to the nearest cool one.
    fn least_time(&self) -> f32 {
        let centres: Vec<[f32; 2]> = self
            .table
            .zones
            .iter()
            .map(super::types::SurfaceZone::centre)
            .collect();
        let to_cool = |from: [f32; 2]| {
            (0..centres.len())
                .filter(|&i| self.heats_at[i].is_none())
                .map(|i| geom::apart(from, centres[i], self.table.aspect))
                .fold(f32::MAX, f32::min)
        };
        let hands = self.standing().map(|p| self.table.hands[p]);
        let farthest = centres
            .iter()
            .copied()
            .chain(hands)
            .map(to_cool)
            .fold(0.0, f32::max);
        (farthest / CURSOR_SPEED + REACTION) / (1.0 - SHOWN_BY)
    }

    /// How hot place `i` is, 0 to 1.
    fn heat(&self, i: usize) -> f32 {
        match self.heats_at[i] {
            Some(from) if self.phase == Phase::Heating => {
                ((self.time - from) / (self.length - from).max(1e-3)).clamp(0.0, 1.0)
            }
            Some(_) if self.phase != Phase::Ready => 1.0,
            _ => 0.0,
        }
    }

    /// A pad throbs while its cursor stands on something hot, harder and faster the hotter.
    fn throb(&mut self, dt: f32) {
        for p in seated(self.table.here) {
            self.throb_in[p] -= dt;
            let heat = self
                .table
                .under(self.table.hands[p])
                .map_or(0.0, |i| self.heat(i));
            if heat > 0.25 && self.throb_in[p] <= 0.0 && self.stands(p) {
                self.throb_in[p] = 0.45 - 0.3 * heat;
                self.table
                    .buzz(p, RumblePulse::new(0.9 * heat, 0.4 * heat, 120));
            }
        }
    }

    fn strike(&mut self) {
        self.phase = Phase::Struck(STRIKE);
        for p in self.standing() {
            let cool = self
                .table
                .under(self.table.hands[p])
                .is_some_and(|i| self.heats_at[i].is_none());
            if cool {
                self.scores[p] += 1;
                self.best = self.best.max(self.scores[p]);
                self.table.buzz(p, RumblePulse::TAP);
                let hand = self.table.hands[p];
                self.table.play_sfx(ArcadeSfx::PowerUp.by(p).at(hand));
            } else {
                self.lives[p] -= 1;
                self.caught[p] = true;
                self.table.buzz(p, RumblePulse::LIFE_LOST);
                let hand = self.table.hands[p];
                self.table.play_sfx(ArcadeSfx::LifeLost.by(p).at(hand));
            }
        }
    }

    /// The next surge, or the end: nobody left, or one of several.
    fn after_strike(&mut self) {
        let needed = self.table.crowd().min(2);
        if self.standing().count() >= needed {
            self.begin_surge();
            return;
        }
        self.phase = Phase::Over;
        self.table.play_sfx(ArcadeSfx::WaveClear);
        if let Some(p) = self.winner() {
            self.table.buzz(p, RumblePulse::DOOR_BREACH);
        }
    }

    /// The one left standing of several, once it is over.
    fn winner(&self) -> Option<usize> {
        if self.table.crowd() < 2 || self.phase != Phase::Over {
            return None;
        }
        self.standing().next()
    }

    /// The colour for player `p`'s light bar: how hot it is where they stand.
    fn glow(&self, p: usize) -> Option<[u8; 3]> {
        if !matches!(self.phase, Phase::Heating | Phase::Struck(_)) || !self.stands(p) {
            return None;
        }
        let place = self.table.under(self.table.hands[p])?;
        // In steps, so a pad is not sent a new colour every frame.
        Some(heat_colour((self.heat(place) * 12.0).round() / 12.0))
    }

    fn score(&self) -> ArcadeHud {
        ArcadeHud {
            score: self.scores[0],
            high_score: self.best,
            wave: self.surge,
            lives: self.lives[0],
            game_over: self.phase == Phase::Over,
            waiting_launch: self.phase == Phase::Ready,
            rival_score: self.table.here[1].then_some(self.scores[1]),
            scores: tally(&self.lives, self.table.here),
            ..ArcadeHud::of(GameKind::CoolWall)
        }
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        let struck = match self.phase {
            Phase::Struck(left) => left / STRIKE,
            _ => 0.0,
        };
        for (i, zone) in self.table.zones.iter().enumerate() {
            let quad = zone.corners.map(|c| canvas.at(c));
            canvas.keep_to(quad);
            let heat = self.heat(i);
            let rgb = heat_colour(heat);
            if heat > 0.0 {
                // It beats as it gets close, and flares when the surge strikes.
                let beat = 0.85 + 0.15 * (self.table.clock * (4.0 + 10.0 * heat)).sin();
                let light = self.table.fill(i) * (0.25 + 0.75 * heat) * beat;
                canvas.quad(quad, 0.5, mix(rgb, WHITE, 0.6 * struck), light);
            }
            canvas.outline(quad, (2.2 * unit).max(1.0), rgb, 0.85);
        }
        for p in seated(self.table.here) {
            if self.stands(p) || self.caught[p] {
                let hurt = self.caught[p] && struck > 0.0;
                let rgb = if hurt { RED } else { colour(p) };
                self.table.draw_hand(canvas, p, 0.03, rgb);
            }
        }
        if self.phase == Phase::Heating {
            self.draw_fuse(canvas);
        }
        let crowd = self.table.crowd();
        let over = match self.winner() {
            Some(p) => format!("P{} STANDS - PRESS SPACE", p + 1),
            None if crowd == 2 => "BOTH MELTED - PRESS SPACE".to_string(),
            None if crowd > 2 => "ALL MELTED - PRESS SPACE".to_string(),
            None => format!("{} SURVIVED - PRESS SPACE", self.scores[0]),
        };
        let middle = match self.phase {
            Phase::Ready => Some("SPACE TO START"),
            Phase::Over => Some(over.as_str()),
            _ => None,
        };
        if crowd > 1 {
            let lives = |p: usize| format!("P{} {}", p + 1, self.lives[p]);
            self.table
                .draw_everybody(canvas, lives, Some("LIVES".to_string()));
            self.table.draw_middle(canvas, middle);
        } else {
            let top = format!("SURVIVED {}   LIVES {}", self.scores[0], self.lives[0]);
            self.table.draw_words(canvas, &top, middle);
        }
    }

    /// A line under the words that burns down to the strike.
    fn draw_fuse(&self, canvas: &mut Canvas<'_>) {
        canvas.clip = None;
        let left = (1.0 - self.time / self.length).clamp(0.0, 1.0);
        let (cx, half) = self.table.bar(left);
        let (a, b) = (canvas.at([cx - half, 0.115]), canvas.at([cx + half, 0.115]));
        canvas.line(a, b, 1.6 * canvas.unit(), mix(RED, GOLD, left), 0.9);
    }
    /// Offers two surfaces for the crowd to vote on which heats next.
    fn crowd_choices(&self) -> Option<[Choice; 2]> {
        let n = self.table.zones.len();
        if !matches!(self.phase, Phase::Heating | Phase::Struck(_)) || n < 2 {
            return None;
        }
        let a = (self.surge as usize) % n;
        let b = (a + 1 + (self.surge as usize / n) % (n - 1)) % n;
        Some([
            Choice::new(format!("heat:{a}"), format!("Heat {}", a + 1)).with_rgb(AMBER),
            Choice::new(format!("heat:{b}"), format!("Heat {}", b + 1)).with_rgb(ICE),
        ])
    }

    /// Accepts the crowd's winning surface preference while keeping rules intact.
    fn apply_crowd_choice(&mut self, choice: &Choice) {
        if !matches!(self.phase, Phase::Heating | Phase::Struck(_)) {
            return;
        }
        let Some(idx) = choice
            .id
            .strip_prefix("heat:")
            .and_then(|s| s.parse::<usize>().ok())
        else {
            return;
        };
        if idx < self.table.zones.len() {
            self.crowd_heat_first = Some(idx);
        }
    }
}

impl CoolWall {
    /// To the nearest surface that stays cool.
    fn next_move(&self) -> ArcadeInput {
        let hand = self.table.hands[0];
        let cool = (0..self.table.zones.len()).filter(|&i| self.heats_at[i].is_none());
        let far = |i: usize| geom::apart(self.table.zones[i].centre(), hand, self.table.aspect);
        let nearest = cool.min_by(|&a, &b| far(a).total_cmp(&far(b)));
        let mut input = pointing(nearest.map_or(hand, |i| self.table.zones[i].centre()));
        input.launch = matches!(self.phase, Phase::Ready | Phase::Over);
        input
    }
}

table_game!(
    CoolWall,
    GameKind::CoolWall;
    fn would_do(&self) -> ArcadeInput {
        self.next_move()
    }
    fn light(&self, player: usize) -> Option<[u8; 3]> {
        self.glow(player)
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

    const DT: f32 = 0.05;

    fn game() -> CoolWall {
        CoolWall::from_stage_kit(&room(&[
            [0.05, 0.2, 0.15, 0.3],
            [0.3, 0.2, 0.15, 0.3],
            [0.55, 0.2, 0.15, 0.3],
            [0.8, 0.2, 0.15, 0.3],
        ]))
    }

    fn press(two: bool) -> ArcadeInput {
        ArcadeInput {
            launch: true,
            player2: two.then(PadAim::default),
            ..ArcadeInput::default()
        }
    }

    fn cool(g: &CoolWall) -> usize {
        g.heats_at.iter().position(Option::is_none).unwrap()
    }

    fn hot(g: &CoolWall) -> usize {
        g.heats_at.iter().position(Option::is_some).unwrap()
    }

    /// Plays this surge out with the players put on places `at`, and the showing of it.
    fn surge(g: &mut CoolWall, at: [Option<usize>; 2]) {
        for (p, place) in at.into_iter().enumerate() {
            g.table.hands[p] = place.map_or([0.5, 0.95], |i| g.table.zones[i].centre());
        }
        let both = ArcadeInput {
            player2: g.table.here[1].then(PadAim::default),
            ..ArcadeInput::default()
        };
        while g.phase == Phase::Heating {
            g.step(DT, both);
        }
        while matches!(g.phase, Phase::Struck(_)) {
            g.step(DT, both);
        }
    }

    #[test]
    fn standing_on_a_cool_surface_survives_and_a_hot_one_costs_a_life() {
        let mut g = game();
        assert!(g.hud().waiting_launch && g.light(0).is_none());
        g.step(DT, press(false));
        assert_eq!(g.hud().lives, 3);
        let safe = cool(&g);
        surge(&mut g, [Some(safe), None]);
        assert_eq!((g.hud().score, g.hud().lives), (1, 3));
        let bad = hot(&g);
        surge(&mut g, [Some(bad), None]);
        assert_eq!((g.hud().score, g.hud().lives), (1, 2));
        surge(&mut g, [None, None]);
        assert_eq!(g.hud().lives, 1, "the bare wall is no refuge");
        surge(&mut g, [None, None]);
        assert!(g.hud().game_over);
        assert_eq!(g.hud().rival_score, None);
        g.step(DT, press(false));
        assert!(g.hud().waiting_launch);
        assert_eq!((g.hud().lives, g.hud().high_score), (3, 1));
    }

    #[test]
    fn the_surface_under_a_player_always_heats_and_one_always_stays_cool() {
        let mut g = game();
        g.step(DT, press(true));
        for _ in 0..30 {
            g.lives = [9; MAX_PLAYERS];
            let safe = cool(&g);
            surge(&mut g, [Some(safe), Some(safe)]);
            assert!(g.heats_at[safe].is_some(), "they have to move");
            assert!(g.heats_at.iter().any(Option::is_none));
        }
        assert_eq!(g.scores[..2], [30, 30]);
        assert!(g.heats_at.iter().flatten().count() == 3, "late surges");
    }

    #[test]
    fn there_is_always_time_to_reach_a_cool_surface() {
        // Far ends of two wide stages, one surface at each end and one between.
        let mut kit = room(&[
            [0.0, 0.1, 0.05, 0.2],
            [0.02, 0.7, 0.05, 0.2],
            [0.95, 0.4, 0.05, 0.2],
        ]);
        kit.canvas_width = 3840;
        let mut g = CoolWall::from_stage_kit(&kit);
        g.set_difficulty(Difficulty::Arcade);
        g.step(DT, press(false));
        for _ in 0..40 {
            g.lives = [9; MAX_PLAYERS];
            let shown = g.heats_at.iter().flatten().fold(0.0_f32, |a, &b| a.max(b));
            let goal = cool(&g);
            let target = g.table.zones[goal].centre();
            // Wait until everything hot shows, then walk straight there.
            while g.phase == Phase::Heating {
                let at = g.table.hands[0];
                let d = [(target[0] - at[0]) * g.table.aspect, at[1] - target[1]];
                let far = d[0].hypot(d[1]);
                let push = if g.time < shown || far < 0.02 {
                    [0.0, 0.0]
                } else {
                    d.map(|v| v / far)
                };
                g.step(
                    DT,
                    ArcadeInput {
                        axis_x: push[0],
                        axis_y: push[1],
                        ..ArcadeInput::default()
                    },
                );
            }
            assert!(!g.caught[0], "surge {} could not be survived", g.surge);
            while matches!(g.phase, Phase::Struck(_)) {
                g.step(DT, ArcadeInput::default());
            }
        }
    }

    #[test]
    fn of_two_pads_the_last_one_standing_wins() {
        let mut g = game();
        g.step(DT, press(true));
        while !g.hud().game_over {
            let (safe, bad) = (cool(&g), hot(&g));
            surge(&mut g, [Some(bad), Some(safe)]);
        }
        assert_eq!(g.winner(), Some(1));
        assert_eq!(g.hud().rival_score, Some(3));
        assert!(g.take_second_rumble().is_some());

        g.restart();
        g.step(DT, press(true));
        while !g.hud().game_over {
            surge(&mut g, [None, None]);
        }
        assert_eq!(g.winner(), None, "both at once is nobody's");
        // Played alone, nobody is beaten.
        g.restart();
        g.step(DT, press(false));
        assert_eq!(g.hud().rival_score, None);
    }

    #[test]
    fn of_eight_the_last_one_standing_wins_and_one_place_is_always_cool() {
        let mut g = game();
        let everybody = |launch| ArcadeInput {
            launch,
            player2: Some(PadAim::default()),
            more: [Some(PadAim::default()); MAX_PLAYERS - 2],
            ..ArcadeInput::default()
        };
        // Somebody on each of the four places when the first surge comes.
        for p in 0..MAX_PLAYERS {
            g.table.hands[p] = g.table.zones[p % 4].centre();
        }
        g.step(DT, everybody(true));
        assert!(g.heats_at.iter().any(Option::is_none));
        assert_eq!(g.hud().scores, [Some(3); MAX_PLAYERS]);
        let mut buf = vec![0u8; 960 * 540 * 4];
        for _ in 0..3 {
            assert!(!g.hud().game_over);
            let (safe, bad) = (cool(&g), hot(&g));
            for p in 0..MAX_PLAYERS {
                let at = if p == 5 { safe } else { bad };
                g.table.hands[p] = g.table.zones[at].centre();
            }
            let surge = g.surge;
            while g.surge == surge && !g.hud().game_over {
                g.step(DT, everybody(false));
            }
            g.render_rgba(960, 540, &mut buf);
        }
        assert!(g.hud().game_over);
        assert_eq!(g.winner(), Some(5));
        assert!(g.take_player_rumble(5).is_some() && g.take_player_rumble(8).is_none());
        // Two who are left play on when the rest are out.
        g.restart();
        g.step(DT, everybody(true));
        g.lives = [0; MAX_PLAYERS];
        g.lives[2..4].fill(3);
        g.phase = Phase::Struck(0.0);
        g.step(DT, everybody(false));
        assert_eq!(g.phase, Phase::Heating);
    }

    #[test]
    fn a_pad_that_goes_away_leaves_the_game_to_the_other() {
        let mut g = game();
        g.step(DT, press(true));
        assert!(g.table.here[1]);
        g.step(DT, ArcadeInput::default());
        assert_eq!(g.hud().rival_score, None);
        let safe = cool(&g);
        surge(&mut g, [Some(safe), None]);
        surge(&mut g, [None, None]);
        assert!(!g.hud().game_over, "only its own lives count now");
    }

    #[test]
    fn the_light_bar_and_the_rumble_tell_how_hot_it_is() {
        let mut g = game();
        g.step(DT, press(false));
        let (safe, bad) = (cool(&g), hot(&g));
        g.table.hands[0] = g.table.zones[safe].centre();
        assert_eq!(g.light(0), Some(ICE));
        assert_eq!(g.light(1), None, "nobody plays there");
        g.table.hands[0] = g.table.zones[bad].centre();
        let _ = g.take_rumble();
        let mut redder = 0;
        while g.phase == Phase::Heating {
            g.step(DT, ArcadeInput::default());
            let [r, green, _] = g.light(0).unwrap();
            assert!(g.time < 0.3 || r == 255);
            redder = redder.max(255 - green);
        }
        assert!(redder > 180);
        assert!(g.take_rumble().is_some());
        assert_eq!(mix([0, 0, 0], [10, 20, 30], 0.5), [5, 10, 15]);
    }

    #[test]
    fn it_plays_and_draws_in_every_room_at_every_difficulty() {
        let mut buf = vec![0u8; 320 * 180 * 4];
        for kit in rooms() {
            for difficulty in Difficulty::ALL {
                let mut g = CoolWall::from_stage_kit(&kit);
                g.set_difficulty(difficulty);
                assert!((LEAST..=MOST).contains(&g.table.zones.len()));
                g.render_rgba(320, 180, &mut buf);
                g.step(DT, press(difficulty == Difficulty::Arcade));
                for _ in 0..3000 {
                    g.step(DT, ArcadeInput::default());
                    if g.steps().is_multiple_of(25) {
                        g.render_rgba(320, 180, &mut buf);
                        assert!(buf.chunks_exact(4).any(|p| p[0] > 100));
                    }
                    if g.hud().game_over {
                        break;
                    }
                }
                assert!(g.hud().game_over, "standing still loses");
                g.render_rgba(320, 180, &mut buf);
            }
        }
    }

    #[test]
    fn crowd_choice_heats_preferred_surface_without_ever_removing_last_cool_one() {
        let mut g = game();
        assert_eq!(g.crowd_choice(), None);
        g.step(DT, press(false));
        let choices = g.crowd_choice().unwrap();
        let target_idx: usize = choices[1]
            .id
            .strip_prefix("heat:")
            .unwrap()
            .parse()
            .unwrap();
        g.apply_crowd_choice(&choices[1]);
        // Stand Player 1 on a different surface so target_idx is not already stood on.
        let other = (target_idx + 1) % g.table.zones.len();
        g.table.hands[0] = g.table.zones[other].centre();
        g.begin_surge();
        assert!(g.heats_at[target_idx].is_some(), "crowd choice heated");
        assert!(g.heats_at[other].is_some(), "stood-on surface still heats");
        assert!(
            g.heats_at.iter().any(Option::is_none),
            "at least one cool surface always remains"
        );
    }
}
