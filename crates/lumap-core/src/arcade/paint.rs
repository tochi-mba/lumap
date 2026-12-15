//! **Paint the Room**: each player steers a brush that floods the surface it is on with their
//! colour, spreading for as long as it stays there. After a minute whoever holds the most wall
//! wins, each surface counting for its size. With no second controller a computer painter,
//! slower the easier the game, plays Player 2.
//!
//! Every surface is cut into small cells that each belong to nobody or to one player. A cell
//! within both brushes' reach goes to the nearer one.

use super::geom;
use super::render::Canvas;
use super::table::{area, point_in, push_cursor, sides, table_game, Table, CURSOR_SPEED, P1, P2};
use super::{ArcadeHud, ArcadeInput, ArcadeSfx, Difficulty, GameKind};
use crate::game::{RumblePulse, StageKit};

/// How long a round lasts, in seconds.
const ROUND_SECONDS: f32 = 60.0;
/// More surfaces than this and the small ones hardly count.
const MOST: usize = 24;
/// About how many cells the whole room is cut into.
const CELLS: f32 = 2200.0;
/// A cell is no smaller than this, in stage heights.
const LEAST_CELL: f32 = 0.014;
/// How far a brush reaches when it arrives on a surface, in stage heights.
const BRUSH: f32 = 0.045;
/// How fast its paint spreads from there while it stays, in stage heights a second.
const SPREAD: f32 = 0.16;
/// Holding this much of a surface makes it yours (until it is taken back).
const CLAIM: f32 = 0.6;
/// The computer painter goes on to the next surface after this long, in seconds.
const PATIENCE: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ready,
    Running,
    Over,
}

/// A small piece of a surface.
#[derive(Debug, Clone)]
struct Cell {
    quad: [[f32; 2]; 4],
    centre: [f32; 2],
    size: f32,
    owner: Option<u8>,
}

/// One surface's cells, row after row.
#[derive(Debug, Clone)]
struct Wall {
    cells: Vec<Cell>,
    cols: usize,
    size: f32,
    /// Who holds most of it.
    holder: Option<u8>,
}

/// A player's brush: the surface it is on and how far its paint has spread there.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Brush {
    on: Option<usize>,
    spread: f32,
}

/// A game of Paint the Room.
#[derive(Debug, Clone)]
pub struct PaintTheRoom {
    table: Table,
    walls: Vec<Wall>,
    phase: Phase,
    time_left: f32,
    /// A second controller plays Player 2, not the computer.
    two: bool,
    brushes: [Brush; 2],
    /// Where the computer painter is going, and how long it has been at it.
    goal: [f32; 2],
    busy: f32,
    best: u32,
}

/// The room cut into cells of about one size.
fn cut(table: &Table) -> Vec<Wall> {
    let aspect = table.aspect;
    let total: f32 = table.zones.iter().map(|z| area(&z.corners, aspect)).sum();
    let edge = (total / CELLS).sqrt().max(LEAST_CELL);
    table
        .zones
        .iter()
        .map(|z| {
            let [cols, rows] =
                sides(&z.corners, aspect).map(|s| ((s / edge).round() as usize).clamp(2, 96));
            let at = |c: usize, r: usize| {
                point_in(&z.corners, c as f32 / cols as f32, r as f32 / rows as f32)
            };
            let cells: Vec<Cell> = (0..rows)
                .flat_map(|r| (0..cols).map(move |c| (c, r)))
                .map(|(c, r)| {
                    let quad = [at(c, r), at(c + 1, r), at(c + 1, r + 1), at(c, r + 1)];
                    Cell {
                        quad,
                        centre: point_in(&quad, 0.5, 0.5),
                        size: area(&quad, aspect),
                        owner: None,
                    }
                })
                .collect();
            Wall {
                size: cells.iter().map(|c| c.size).sum(),
                cells,
                cols,
                holder: None,
            }
        })
        .collect()
}

impl Wall {
    /// How much of it `player` has painted.
    fn painted(&self, player: u8) -> f32 {
        self.cells
            .iter()
            .filter(|c| c.owner == Some(player))
            .map(|c| c.size)
            .sum()
    }
}

impl PaintTheRoom {
    /// A game on the surfaces in `kit`, at [`Difficulty::Normal`].
    #[must_use]
    pub fn from_stage_kit(kit: &StageKit) -> Self {
        let table = Table::new(kit, 1, MOST);
        let walls = cut(&table);
        Self {
            table,
            walls,
            phase: Phase::Ready,
            time_left: ROUND_SECONDS,
            two: false,
            brushes: [Brush::default(); 2],
            goal: [0.5, 0.5],
            busy: PATIENCE,
            best: 0,
        }
    }

    fn begin_again(&mut self) {
        self.table.clear();
        for wall in &mut self.walls {
            wall.holder = None;
            for cell in &mut wall.cells {
                cell.owner = None;
            }
        }
        self.phase = Phase::Ready;
        self.time_left = ROUND_SECONDS;
        self.brushes = [Brush::default(); 2];
        self.busy = PATIENCE;
    }

    fn play(&mut self, dt: f32, input: &ArcadeInput) {
        self.table.steer(input, dt);
        let start = input.launch || input.player2.is_some_and(|aim| aim.launch);
        match self.phase {
            Phase::Ready => {
                self.two = input.player2.is_some();
                if start {
                    self.phase = Phase::Running;
                    self.table.play_sfx(ArcadeSfx::PaddleBounce);
                    self.table.buzz(0, RumblePulse::TAP);
                }
            }
            Phase::Running => {
                // A pad that turns up takes the computer's brush over where it is, and one that
                // is gone gives it back.
                self.two = input.player2.is_some();
                if !self.two {
                    self.computer_paints(dt);
                }
                self.paint(dt);
                self.claim();
                self.time_left -= dt;
                if self.time_left <= 0.0 {
                    self.end();
                }
            }
            Phase::Over => {
                if start {
                    self.begin_again();
                }
            }
        }
    }

    /// How fast the computer moves and how fast its paint spreads, as shares of a player's.
    fn computer_pace(&self) -> f32 {
        match self.table.difficulty {
            Difficulty::Chill => 0.35,
            Difficulty::Normal => 0.55,
            Difficulty::Arcade => 0.85,
        }
    }

    /// Moves the computer's brush towards its goal; there, it waits for its paint to spread and
    /// then picks the next: the surface with the most to gain for the way there.
    fn computer_paints(&mut self, dt: f32) {
        let at = self.table.hands[1];
        let aspect = self.table.aspect;
        self.busy += dt;
        let done = self.brushes[1].on.is_none_or(|i| {
            let wall = &self.walls[i];
            wall.painted(1) > 0.92 * wall.size
        });
        let far = geom::apart(at, self.goal, aspect);
        if self.busy >= PATIENCE || (done && far < 0.02) {
            self.busy = 0.0;
            self.goal = self.next_goal(at);
        }
        let way = [(self.goal[0] - at[0]) * aspect, at[1] - self.goal[1]];
        let far = way[0].hypot(way[1]);
        let reach = CURSOR_SPEED * self.computer_pace() * dt;
        if far <= reach {
            self.table.hands[1] = self.goal;
        } else {
            push_cursor(
                &mut self.table.hands[1],
                way.map(|v| v / far),
                reach,
                aspect,
            );
            // Still on its way: the wait starts where it arrives.
            self.busy = self.busy.min(PATIENCE * 0.5);
        }
    }

    fn next_goal(&mut self, at: [f32; 2]) -> [f32; 2] {
        let aspect = self.table.aspect;
        let worth = |i: usize| {
            let wall = &self.walls[i];
            let far = geom::apart(self.table.zones[i].centre(), at, aspect);
            (wall.size - wall.painted(1)) / (0.3 + far)
        };
        let Some(best) = (0..self.walls.len()).max_by(|&a, &b| worth(a).total_cmp(&worth(b)))
        else {
            return at;
        };
        let open: Vec<[f32; 2]> = self.walls[best]
            .cells
            .iter()
            .filter(|c| c.owner != Some(1))
            .map(|c| c.centre)
            .collect();
        let pick = self.table.random_below(open.len());
        open.get(pick).copied().unwrap_or(at)
    }

    /// Spreads both brushes' paint over the surfaces they are on.
    fn paint(&mut self, dt: f32) {
        let hands = self.table.hands;
        let aspect = self.table.aspect;
        for (p, hand) in hands.into_iter().enumerate() {
            let rate = if p == 1 && !self.two {
                SPREAD * self.computer_pace()
            } else {
                SPREAD
            };
            let on = self.table.under(hand);
            let brush = &mut self.brushes[p];
            if brush.on == on {
                brush.spread += rate * dt;
            } else {
                *brush = Brush { on, spread: 0.0 };
            }
        }
        for (i, wall) in self.walls.iter_mut().enumerate() {
            let here = [0, 1].map(|p| self.brushes[p].on == Some(i));
            if here == [false, false] {
                continue;
            }
            for cell in &mut wall.cells {
                let far = [0, 1].map(|p| {
                    let d = geom::apart(cell.centre, hands[p], aspect);
                    (here[p] && d <= BRUSH + self.brushes[p].spread).then_some(d)
                });
                cell.owner = match far {
                    [Some(a), Some(b)] => Some(u8::from(b < a)),
                    [Some(_), None] => Some(0),
                    [None, Some(_)] => Some(1),
                    [None, None] => cell.owner,
                };
            }
        }
    }

    /// Says so when a surface comes to be mostly one player's.
    fn claim(&mut self) {
        for i in 0..self.walls.len() {
            let wall = &self.walls[i];
            let holder = [0_u8, 1]
                .into_iter()
                .find(|&p| wall.painted(p) > CLAIM * wall.size);
            if holder == self.walls[i].holder {
                continue;
            }
            self.walls[i].holder = holder;
            if let Some(p) = holder {
                self.table.zones[i].flash = 1.0;
                if p == 0 || self.two {
                    self.table.play_sfx(ArcadeSfx::PowerUp);
                    self.table.buzz(usize::from(p), RumblePulse::TAP);
                }
            }
        }
    }

    /// How much of the room each player holds, 0 to 1.
    fn shares(&self) -> [f32; 2] {
        let total: f32 = self.walls.iter().map(|w| w.size).sum();
        [0_u8, 1].map(|p| {
            let held: f32 = self.walls.iter().map(|w| w.painted(p)).sum();
            (held / total.max(1e-6)).clamp(0.0, 1.0)
        })
    }

    /// Both shares in whole per cent.
    fn per_cent(&self) -> [u32; 2] {
        self.shares().map(|s| (s * 100.0).round() as u32)
    }

    /// Who won the round that is over: the bigger share in whole per cent, or nobody.
    fn winner(&self) -> Option<usize> {
        let [a, b] = self.per_cent();
        (self.phase == Phase::Over && a != b).then_some(usize::from(b > a))
    }

    fn end(&mut self) {
        self.time_left = 0.0;
        self.phase = Phase::Over;
        self.best = self.best.max(self.per_cent()[0]);
        self.table.play_sfx(ArcadeSfx::WaveClear);
        match self.winner() {
            Some(1) if !self.two => self.table.buzz(0, RumblePulse::LIFE_LOST),
            Some(p) => self.table.buzz(p, RumblePulse::DOOR_BREACH),
            None => {}
        }
    }

    fn score(&self) -> ArcadeHud {
        let [mine, theirs] = self.per_cent();
        ArcadeHud {
            score: mine,
            high_score: self.best,
            wave: 1,
            game_over: self.phase == Phase::Over,
            waiting_launch: self.phase == Phase::Ready,
            rival_score: Some(theirs),
            against_computer: !self.two,
            seconds_left: Some(self.time_left.max(0.0).ceil() as u32),
            ..ArcadeHud::of(GameKind::PaintTheRoom)
        }
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        let unit = canvas.unit();
        canvas.clip = None;
        for (i, wall) in self.walls.iter().enumerate() {
            let light = 0.75 * self.table.fill(i);
            for row in wall.cells.chunks(wall.cols) {
                // Neighbours of one colour are drawn as one strip.
                let mut c = 0;
                while c < row.len() {
                    let owner = row[c].owner;
                    let mut end = c + 1;
                    while end < row.len() && row[end].owner == owner {
                        end += 1;
                    }
                    if let Some(p) = owner {
                        let (first, last) = (&row[c].quad, &row[end - 1].quad);
                        let strip = [first[0], last[1], last[2], first[3]].map(|p| canvas.at(p));
                        let rgb = if p == 0 { P1 } else { P2 };
                        canvas.quad(strip, 0.5, rgb, light);
                    }
                    c = end;
                }
            }
        }
        for (zone, wall) in self.table.zones.iter().zip(&self.walls) {
            let quad = zone.corners.map(|c| canvas.at(c));
            canvas.keep_to(quad);
            let rgb = match wall.holder {
                Some(0) => P1,
                Some(_) => P2,
                None => [90, 110, 130],
            };
            let wide = (1.6 + 2.0 * zone.flash) * unit;
            canvas.outline(quad, wide.max(1.0), rgb, 0.9);
        }
        for (p, rgb) in [P1, P2].into_iter().enumerate() {
            self.table.draw_hand(canvas, p, BRUSH, rgb);
        }
        let [mine, theirs] = self.per_cent();
        let secs = self.time_left.max(0.0).ceil() as u32;
        let rival = if self.two { "P2" } else { "PAINTER" };
        let top = format!(
            "P1 {mine}%   {rival} {theirs}%   {}:{:02}",
            secs / 60,
            secs % 60
        );
        let over = match self.winner() {
            Some(0) => "P1 WINS - PRESS R".to_string(),
            Some(_) => format!("{rival} WINS - PRESS R"),
            None => "TIE - PRESS R".to_string(),
        };
        let middle = match self.phase {
            Phase::Ready => Some("SPACE TO START"),
            Phase::Over => Some(over.as_str()),
            Phase::Running => None,
        };
        self.table.draw_words(canvas, &top, middle);
    }
}

table_game!(PaintTheRoom, GameKind::PaintTheRoom);

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::table::tests::{room, rooms};
    use super::*;
    use crate::arcade::{PadAim, RoomGame};

    const DT: f32 = 0.05;

    /// A big surface on the left and one a ninth of its size on the right.
    fn game() -> PaintTheRoom {
        PaintTheRoom::from_stage_kit(&room(&[[0.1, 0.2, 0.3, 0.6], [0.7, 0.3, 0.1, 0.2]]))
    }

    fn press(two: bool) -> ArcadeInput {
        ArcadeInput {
            launch: true,
            player2: two.then(PadAim::default),
            ..ArcadeInput::default()
        }
    }

    /// Plays `seconds` with both brushes held at `at`.
    fn hold(g: &mut PaintTheRoom, at: [[f32; 2]; 2], seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            g.table.hands = at;
            g.step(
                DT,
                ArcadeInput {
                    player2: Some(PadAim::default()),
                    ..ArcadeInput::default()
                },
            );
        }
    }

    #[test]
    fn paint_spreads_while_the_brush_stays_and_only_on_its_surface() {
        let mut g = game();
        g.step(DT, press(true));
        let off = [0.55, 0.95];
        let big = g.table.zones[0].centre();
        hold(&mut g, [big, off], 0.5);
        let early = g.shares()[0];
        assert!(early > 0.0 && early < 0.3, "{early}");
        hold(&mut g, [big, off], 4.0);
        assert!(g.shares()[0] > 0.85, "the whole of it: {:?}", g.shares());
        assert_eq!(g.walls[1].painted(0), 0.0);
        assert_eq!(g.walls[0].holder, Some(0));
        assert!(g.take_sfx().contains(&ArcadeSfx::PowerUp));
        assert_eq!(g.shares()[1], 0.0);
    }

    #[test]
    fn a_surface_counts_for_its_size_and_can_be_taken_back() {
        let mut g = game();
        g.step(DT, press(true));
        let at = [g.table.zones[0].centre(), g.table.zones[1].centre()];
        hold(&mut g, at, 5.0);
        let [a, b] = g.per_cent();
        assert_eq!((a, b), (90, 10));
        // Player 2 comes over: the nearer brush holds each piece.
        let sides = [[0.12, 0.5], [0.38, 0.5]];
        hold(&mut g, sides, 5.0);
        let [a, b] = g.shares();
        assert!(
            (a - 0.45).abs() < 0.06 && (b - 0.55).abs() < 0.06,
            "{a} {b}"
        );
        assert_eq!(g.walls[0].holder, None, "nobody's any more");
    }

    #[test]
    fn after_a_minute_the_most_wall_wins() {
        let mut g = game();
        assert_eq!(g.hud().seconds_left, Some(60));
        g.step(DT, press(true));
        let at = [g.table.zones[1].centre(), g.table.zones[0].centre()];
        hold(&mut g, at, 61.0);
        let hud = g.hud();
        assert!(hud.game_over && hud.seconds_left == Some(0));
        assert_eq!(g.winner(), Some(1));
        assert_eq!((hud.score, hud.rival_score), (10, Some(90)));
        assert!(!hud.against_computer);
        g.step(DT, press(false));
        assert!(g.hud().waiting_launch);
        assert_eq!((g.per_cent(), g.hud().high_score), ([0, 0], 10));
        assert_eq!(g.winner(), None);
    }

    #[test]
    fn alone_a_computer_painter_plays_and_is_faster_the_harder_the_game() {
        let mut shares = Vec::new();
        for difficulty in Difficulty::ALL {
            let mut g = game();
            g.set_difficulty(difficulty);
            g.step(DT, press(false));
            for _ in 0..120 {
                g.step(DT, ArcadeInput::default());
            }
            assert!(g.hud().against_computer);
            shares.push(g.shares()[1]);
        }
        assert!(shares[0] > 0.05, "even the slow one paints: {shares:?}");
        assert!(shares[0] < shares[2], "{shares:?}");
        // A pad that turns up takes its brush over.
        let mut g = game();
        g.step(DT, press(false));
        g.step(
            DT,
            ArcadeInput {
                player2: Some(PadAim::default()),
                ..ArcadeInput::default()
            },
        );
        assert!(!g.hud().against_computer);
        // Gone, the computer has the brush again.
        g.step(DT, ArcadeInput::default());
        assert!(g.hud().against_computer);
    }

    #[test]
    fn it_plays_and_draws_in_every_room() {
        let mut buf = vec![0u8; 320 * 180 * 4];
        for kit in rooms() {
            let mut g = PaintTheRoom::from_stage_kit(&kit);
            let cells: usize = g.walls.iter().map(|w| w.cells.len()).sum();
            assert!((4..4000).contains(&cells), "{cells}");
            g.render_rgba(320, 180, &mut buf);
            g.step(DT, press(false));
            while !g.hud().game_over {
                // The player follows round the surfaces.
                let i = (g.steps() / 60) as usize % g.walls.len();
                g.table.hands[0] = g.table.zones[i].centre();
                g.step(DT, ArcadeInput::default());
                if g.steps().is_multiple_of(200) {
                    g.render_rgba(320, 180, &mut buf);
                    assert!(buf.chunks_exact(4).any(|p| p[0] > 100));
                }
            }
            let [a, b] = g.shares();
            assert!(a + b > 0.1 && a + b < 1.001, "{a} {b}");
            g.render_rgba(320, 180, &mut buf);
        }
    }
}
