//! The picture of [`super::Join`]: who is in, as large as the room lets it be, what to press,
//! and the code for phones. It takes any shape of wall: a stage as wide as two projectors, a
//! tall door, a shelf. Everything is measured in pixels of the picture, inside one page that
//! keeps clear of the clutter and of the edge between two projectors.
//!
//! Nothing in it is told by colour alone: a player has a shape, a number and a name too.

use super::join::{Join, JoinCode, Joiner, TOGETHER};
use super::night::page;
use super::players::{colour, draw_mark};
use super::render::{hud_scale, Canvas};
use super::table::{GOLD, LETTERS};
use super::{Held, RoomGame};
use crate::game::StageKit;

/// A line of letters with the gap under it, in cells.
const LINE: f32 = 10.0;
/// The light squares of the code: enough for a phone, far from white.
const CODE_LIGHT: [u8; 3] = [168, 174, 182];
/// The light border a phone needs round the code, in modules.
const CODE_EDGE: usize = 3;
/// A code whose modules are smaller than this many pixels is not drawn: no phone reads it from
/// where people stand.
const CODE_LEAST: f32 = 3.0;
/// The letters of what is only said beside the rest.
const QUIET: [u8; 3] = [150, 158, 170];
/// How long somebody's shape takes to settle, in seconds.
const POP: f32 = 0.35;

/// Where the picture is laid out.
#[derive(Debug, Clone, Copy)]
pub(super) struct Board {
    /// `[x, y, width, height]` of the stage.
    page: [f32; 4],
}

/// `[x, y, width, height]` in pixels.
type Area = [f32; 4];

impl Board {
    pub(super) fn of(kit: &StageKit) -> Self {
        Self { page: page(kit) }
    }

    /// The page in the pixels of a picture `w` by `h`.
    fn on(self, w: u32, h: u32) -> Area {
        let [x, y, wide, tall] = self.page;
        let [w, h] = [w as f32, h as f32];
        [x * w, y * h, wide * w, tall * h]
    }
}

/// How the page is shared out.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Parts {
    title: Area,
    /// Everybody's shapes.
    crowd: Area,
    /// What to press.
    hint: Area,
    /// The code, with the words under it.
    code: Option<Area>,
}

/// Shares `page` out: the code beside the rest on a wide page, under it on a tall one.
fn share_out(page: Area, code: bool) -> Parts {
    let [x, y, w, h] = page;
    let wide = w > 1.3 * h;
    let (main, code) = if !code {
        (page, None)
    } else if wide {
        let side = (0.62 * h).min(0.32 * w);
        let gap = 0.05 * w;
        (
            [x, y, w - side - gap, h],
            Some([x + w - side, y + 0.12 * h, side, 0.88 * h]),
        )
    } else {
        let side = (0.86 * w).min(0.38 * h);
        let tall = (side * 1.16).min(0.44 * h);
        (
            [x, y, w, h - tall - 0.03 * h],
            Some([x + 0.5 * (w - side), y + h - tall, side, tall]),
        )
    };
    let [x, y, w, h] = main;
    let band = |from: f32, to: f32| [x, y + from * h, w, (to - from) * h];
    Parts {
        title: band(0.0, 0.17),
        crowd: band(0.21, 0.74),
        hint: band(0.79, 1.0),
        code,
    }
}

fn units(words: &str) -> i32 {
    super::hud_font::layout(words).1
}

/// `words` on as few lines as fit in `cells` across, broken between words.
fn broken(words: &str, cells: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        match lines.last_mut() {
            Some(line) if units(&format!("{line} {word}")) <= cells => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// The largest letters, up to `most`, in which `words` fit into `wide` by `tall` pixels, and
/// the lines they are broken into there.
fn fitted(words: &str, wide: f32, tall: f32, most: i32) -> (i32, Vec<String>) {
    let mut scale = most.max(1);
    loop {
        let cells = (wide / scale as f32) as i32;
        let lines = broken(words, cells);
        let height = (lines.len() as f32 * LINE - 3.0) * scale as f32;
        if scale == 1 || (height <= tall && lines.iter().all(|l| units(l) <= cells)) {
            return (scale, lines);
        }
        scale -= 1;
    }
}

/// Writes `words` as large as they fit in `area`, in its middle both ways.
fn write(canvas: &mut Canvas<'_>, area: Area, words: &str, most: i32, rgb: [u8; 3]) {
    let [x, y, w, h] = area;
    let (scale, lines) = fitted(words, w, h, most);
    let s = scale as f32;
    let tall = (lines.len() as f32 * LINE - 3.0) * s;
    let top = y + 0.5 * (h - tall).max(0.0);
    for (n, line) in lines.iter().enumerate() {
        let at = top + n as f32 * LINE * s;
        canvas.text(x + 0.5 * w, at, scale, line, rgb);
    }
}

/// How `n` places are laid out in `area`: how many beside each other, and how large one is (it
/// is taller than wide: a shape with two lines under it).
fn grid(n: usize, area: Area) -> (usize, f32) {
    let [_, _, w, h] = area;
    let size = |across: usize| {
        let rows = n.div_ceil(across);
        (w / across as f32 / 1.12).min(h / rows as f32 / 1.42)
    };
    let mut best = (1, size(1));
    for across in 2..=n {
        if size(across) > best.1 + 0.01 {
            best = (across, size(across));
        }
    }
    best
}

impl Join {
    /// What the top says.
    fn title(&self) -> String {
        if self.together > 0.0 {
            return "EVERYBODY IS IN!".to_string();
        }
        self.kind().title().to_uppercase()
    }

    /// What is to be done next, and its colour.
    fn hint(&self) -> (String, [u8; 3]) {
        if let Some(note) = &self.who.note {
            return (note.to_uppercase(), GOLD);
        }
        if let Some(left) = self.starts_in() {
            return (format!("STARTS IN {left}"), GOLD);
        }
        let players = &self.who.players;
        if players.is_empty() {
            let words = match self.who.waiting {
                0 => "OR SPACE ON THE KEYBOARD".to_string(),
                1 => "1 CONTROLLER IS ON".to_string(),
                n => format!("{n} CONTROLLERS ARE ON"),
            };
            return (words, QUIET);
        }
        let how = if players.iter().any(|j| j.held == Held::Pad) {
            "HOLD CROSS OR A TO START"
        } else if players.iter().any(|j| j.held == Held::Phone) {
            "PRESS LAUNCH TO START"
        } else {
            "PRESS SPACE TO START"
        };
        let all = if players.len() > 1 { "ALL " } else { "" };
        (format!("{all}{how}"), GOLD)
    }

    pub(super) fn draw(&self, width: u32, height: u32, out: &mut [u8]) {
        let Some(mut canvas) = Canvas::over_black(out, width, height) else {
            return;
        };
        let page = self.board.on(canvas.w, canvas.h);
        // The page is inside the picture: words that fit it are not moved.
        canvas.span = [
            page[0] / canvas.w as f32,
            (page[0] + page[2]) / canvas.w as f32,
        ];
        let code = self.who.code.as_deref();
        // A code nobody could scan takes no room from the rest.
        let drawn = code.filter(|c| {
            share_out(page, true)
                .code
                .is_some_and(|area| module(c, area) >= CODE_LEAST)
        });
        let parts = share_out(page, drawn.is_some());
        let most = hud_scale(canvas.h) * 2;
        if self.who.players.is_empty() {
            self.draw_invitation(&mut canvas, parts.crowd, most);
        } else {
            self.draw_crowd(&mut canvas, parts.crowd);
        }
        write(&mut canvas, parts.title, &self.title(), most, LETTERS);
        let (hint, rgb) = self.hint();
        write(&mut canvas, parts.hint, &hint, most, rgb);
        if let (Some(code), Some(area)) = (drawn, parts.code) {
            draw_code(&mut canvas, code, area);
        }
        let level = self.level();
        if level < 1.0 {
            for px in out.chunks_exact_mut(4) {
                for c in &mut px[..3] {
                    *c = (f32::from(*c) * level) as u8;
                }
            }
        }
    }

    /// Nobody is in: what to do, as large as it goes.
    fn draw_invitation(&self, canvas: &mut Canvas<'_>, area: Area, most: i32) {
        let words = if self.who.waiting > 0 {
            "PRESS ANY BUTTON TO JOIN"
        } else if self.who.code.is_some() {
            "SWITCH ON A CONTROLLER OR SCAN THE CODE"
        } else {
            "SWITCH ON A CONTROLLER"
        };
        write(canvas, area, words, most * 2, GOLD);
    }

    /// Everybody who is in, then an empty ring for each controller that is only switched on.
    fn draw_crowd(&self, canvas: &mut Canvas<'_>, area: Area) {
        let players = &self.who.players;
        let free = self.most().saturating_sub(players.len());
        let rings = self.who.waiting.min(free);
        let n = players.len() + rings;
        let (across, size) = grid(n, area);
        let rows = n.div_ceil(across);
        let [x, y, w, h] = area;
        let cell = [w / across as f32, h / rows as f32];
        let middle = |k: usize| {
            let row = k / across;
            // The last row is in the middle too.
            let in_row = (n - row * across).min(across) as f32;
            let along = (k % across) as f32 + 0.5 - 0.5 * in_row;
            [
                x + 0.5 * w + along * cell[0],
                y + (row as f32 + 0.5) * cell[1] - 0.28 * size,
            ]
        };
        if self.together > 0.0 {
            // Light that fades once, never a flash, and under everything: no letter turns white.
            let most = if self.who.calm { 0.25 } else { 0.5 };
            let gain = most * self.together / TOGETHER;
            for (k, joiner) in players.iter().enumerate() {
                if let Some(place) = Self::place(joiner) {
                    canvas.glow(middle(k), [0.75 * size; 2], colour(place), gain);
                }
            }
        }
        for (k, joiner) in players.iter().enumerate() {
            self.draw_joiner(canvas, joiner, middle(k), size);
        }
        let breath = if self.who.calm {
            0.5
        } else {
            0.5 + 0.2 * (self.clock * 2.0).sin()
        };
        for k in players.len()..n {
            let [cx, cy] = middle(k);
            let r = 0.24 * size;
            let half = (0.02 * size).max(1.0);
            canvas.ring([cx, cy], [r; 2], half, QUIET, breath);
            let words = [cx - 0.5 * size, cy + 0.44 * size, size, 0.5 * size];
            write(canvas, words, "PRESS A BUTTON", (size / 40.0) as i32, QUIET);
        }
    }

    /// One who is in: their shape with a ring that fills while they hold Cross, their number
    /// and their name. `at` is the middle of the shape.
    fn draw_joiner(&self, canvas: &mut Canvas<'_>, joiner: &Joiner, at: [f32; 2], size: f32) {
        let Some(place) = Self::place(joiner) else {
            return;
        };
        let rgb = colour(place);
        let half = (0.022 * size).max(1.0);
        let ring = 0.36 * size;
        let since = self.since[place].unwrap_or(0.0);
        if joiner.here {
            // It comes in a little large and settles.
            let grown = if self.who.calm {
                1.0
            } else {
                1.0 + 0.35 * (1.0 - since / POP).clamp(0.0, 1.0)
            };
            draw_mark(canvas, place, at, [0.2 * size * grown; 2]);
            let ready = self.ready(joiner);
            canvas.ring(at, [ring; 2], half * 0.6, rgb, 0.4);
            draw_arc(canvas, at, ring, half * 1.6, ready, rgb);
        } else {
            canvas.ring(at, [0.2 * size; 2], half, rgb, 0.55);
        }
        let below = at[1] + 0.44 * size;
        let line = |from: f32, tall: f32| [at[0] - 0.52 * size, below + from, 1.04 * size, tall];
        let number = format!("P{}", joiner.seat);
        let large = (size / 30.0) as i32;
        write(canvas, line(0.0, 0.26 * size), &number, large, rgb);
        let name = if joiner.here {
            Self::name(joiner)
        } else {
            "AWAY".to_string()
        };
        let small = (size / 42.0) as i32;
        // One line: a name of two words is made smaller, not broken.
        let (scale, _) = fitted(&name.replace(' ', "-"), 1.04 * size, 0.2 * size, small);
        let top = below + 0.3 * size;
        canvas.text(at[0], top, scale, &name, LETTERS);
    }
}

/// `share` of a circle, from its top round to the right.
fn draw_arc(canvas: &mut Canvas<'_>, at: [f32; 2], r: f32, half: f32, share: f32, rgb: [u8; 3]) {
    const PIECES: usize = 40;
    let to = (share.clamp(0.0, 1.0) * PIECES as f32).round() as usize;
    let spot = |n: usize| {
        let turn = std::f32::consts::TAU * n as f32 / PIECES as f32;
        [at[0] + r * turn.sin(), at[1] - r * turn.cos()]
    };
    for n in 0..to {
        canvas.line(spot(n), spot(n + 1), half, rgb, 1.0);
    }
}

/// How many pixels a module of `code` has in `area`, whole ones: a module's edges are sharp.
fn module(code: &JoinCode, area: Area) -> f32 {
    let modules = (code.side + 2 * CODE_EDGE) as f32;
    (area[2].min(0.87 * area[3]) / modules).floor()
}

/// The code in the top of `area`, with what it is for under it.
fn draw_code(canvas: &mut Canvas<'_>, code: &JoinCode, area: Area) {
    let [x, y, w, h] = area;
    let m = module(code, area);
    let side = m * (code.side + 2 * CODE_EDGE) as f32;
    let [left, top] = [(x + 0.5 * (w - side)).round(), y.round()];
    let square = |x0: f32, y0: f32, wide: f32, tall: f32| {
        [
            [x0, y0],
            [x0 + wide, y0],
            [x0 + wide, y0 + tall],
            [x0, y0 + tall],
        ]
    };
    canvas.quad(square(left, top, side, side), 0.5, CODE_LIGHT, 1.0);
    let from = CODE_EDGE as f32 * m;
    for (row, line) in code.dark.chunks(code.side.max(1)).enumerate() {
        let mut col = 0;
        while col < line.len() {
            // Dark modules beside each other are one shape: no light line between them.
            let run = line[col..].iter().take_while(|dark| **dark).count();
            if run > 0 {
                let at = [left + from + col as f32 * m, top + from + row as f32 * m];
                canvas.quad(square(at[0], at[1], run as f32 * m, m), 0.5, [0; 3], 1.0);
            }
            col += run.max(1);
        }
    }
    let words = [x, top + side + 0.02 * h, w, h - side - 0.02 * h];
    let most = hud_scale(canvas.h);
    write(canvas, words, "SCAN TO PLAY", most, QUIET);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_broken_and_made_smaller_until_they_fit() {
        let words = "PRESS ANY BUTTON TO JOIN";
        let (wide, one) = fitted(words, 2000.0, 100.0, 10);
        assert_eq!((wide, one.len()), (10, 1));
        // A door: several lines, larger than one line there would be.
        let (door, lines) = fitted(words, 240.0, 260.0, 10);
        assert!(lines.len() > 2 && door >= 4, "{door} {lines:?}");
        assert!(lines.iter().all(|l| units(l) * door <= 240));
        assert_eq!(lines.join(" "), words);
        assert_eq!(fitted(words, 10.0, 5.0, 10).0, 1, "never nothing");
        assert!(fitted("", 100.0, 100.0, 4).1.is_empty());
    }

    #[test]
    fn a_wide_page_has_rows_and_a_tall_one_columns() {
        assert_eq!(grid(4, [0.0, 0.0, 1600.0, 300.0]).0, 4);
        assert_eq!(grid(4, [0.0, 0.0, 200.0, 900.0]).0, 1);
        assert_eq!(grid(8, [0.0, 0.0, 700.0, 500.0]).0, 4);
        assert_eq!(grid(1, [0.0, 0.0, 700.0, 500.0]).0, 1);
    }

    #[test]
    fn the_parts_of_a_page_do_not_meet() {
        for page in [
            [0.0, 0.0, 900.0, 500.0],
            [10.0, 10.0, 240.0, 500.0],
            [0.0, 0.0, 2000.0, 500.0],
        ] {
            for code in [false, true] {
                let parts = share_out(page, code);
                let all = [Some(parts.title), Some(parts.crowd), Some(parts.hint)];
                let all: Vec<Area> = all.into_iter().chain([parts.code]).flatten().collect();
                assert_eq!(all.len(), if code { 4 } else { 3 });
                for (n, a) in all.iter().enumerate() {
                    assert!(a[0] >= page[0] - 0.1 && a[1] >= page[1] - 0.1);
                    assert!(a[0] + a[2] <= page[0] + page[2] + 0.1);
                    assert!(a[1] + a[3] <= page[1] + page[3] + 0.1);
                    for b in &all[..n] {
                        let apart = a[0] + a[2] <= b[0]
                            || b[0] + b[2] <= a[0]
                            || a[1] + a[3] <= b[1]
                            || b[1] + b[3] <= a[1];
                        assert!(apart, "{a:?} {b:?}");
                    }
                }
            }
        }
    }
}
