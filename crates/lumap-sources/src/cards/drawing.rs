//! What is on each card, and where, for any shape of place.

use super::sheet::{Area, Rgb, Role, Sheet, Sizes};
use super::Card;

const WHITE: Rgb = [255; 3];
const BLACK: Rgb = [0; 3];
const CELLS: Rgb = [130; 3];
const MIDDLE: Rgb = [0, 220, 255];
const CIRCLE: Rgb = [255, 200, 0];
/// The numbers beside the squares: seen, and too dim to light the wall.
const NUMBER: Rgb = [110; 3];

/// How much lighter than black, and darker than white, each square is, the easiest first.
pub(super) const STEPS: [u8; 7] = [24, 16, 12, 8, 6, 4, 2];
const BARS: [(&str, Rgb); 7] = [
    ("white", WHITE),
    ("yellow", [255, 255, 0]),
    ("cyan", [0, 255, 255]),
    ("green", [0, 255, 0]),
    ("magenta", [255, 0, 255]),
    ("red", [255, 0, 0]),
    ("blue", [0, 0, 255]),
];
const GREYS: [u8; 5] = [230, 180, 130, 80, 40];
const SKIN: [Rgb; 3] = [[244, 208, 177], [198, 134, 96], [110, 68, 45]];

/// Something to say, and what it is for.
type Saying<'a> = (Role, &'a str);

/// How a place is filled: words above and below, words beside, or everything in one column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Plain,
    Wide,
    Tall,
}

/// The measures of a place.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plan {
    width: u32,
    height: u32,
    w: f64,
    h: f64,
    /// The short side.
    short: f64,
    /// The space kept free at the edges and between things.
    edge: f64,
    /// A pixel of a 1080-line picture, in whole pixels.
    unit: u32,
    form: Form,
    sizes: Sizes,
    bent: bool,
}

impl Plan {
    /// For a place `width` by `height`; `bent` when it is then bent into a surface.
    pub(super) fn new(width: u32, height: u32, bent: bool) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let (w, h) = (f64::from(width), f64::from(height));
        let short = w.min(h);
        let least = (short / 60.0).max(7.0);
        let form = if w < h * 0.85 {
            Form::Tall
        } else if w > h * 2.2 {
            Form::Wide
        } else {
            Form::Plain
        };
        let (question, most) = match form {
            Form::Plain => (h / 12.0, short / 31.0),
            Form::Wide => (h / 7.5, h / 18.0),
            Form::Tall => ((h / 12.0).min(w / 6.2), w / 24.0),
        };
        Self {
            width,
            height,
            w,
            h,
            short,
            edge: (short * 0.03).round(),
            unit: (short / 1080.0).round().max(1.0) as u32,
            form,
            sizes: Sizes {
                question,
                most: most.max(least),
                least,
            },
            bent,
        }
    }

    /// The widths of the lines in the boxes of the card for the lens: one pixel, two and four;
    /// all twice as wide where they are bent.
    fn line_widths(&self) -> [u32; 3] {
        if self.bent {
            [2, 4, 8].map(|p| p * self.unit)
        } else {
            [1, 2 * self.unit, 4 * self.unit]
        }
    }

    /// How large a box of lines is, or `None` when the widest lines do not make a pattern in it.
    fn line_box(&self) -> Option<f64> {
        let size = match self.form {
            Form::Plain => {
                let beside = self.w * 0.5 - self.h * 0.2 - self.short * 0.06 - self.edge * 2.0;
                (beside / 3.5).min(self.h * 0.17)
            }
            Form::Tall => self.w * 0.125,
            Form::Wide => {
                let right = self.w - self.edge - self.h / 3.0 - self.short * 0.08;
                ((right - self.wide_star().0 - self.h * 0.36) / 3.5).min(self.h * 0.3)
            }
        }
        .floor();
        (size >= f64::from(self.line_widths()[2] * 6)).then_some(size)
    }

    /// The two widths of lines the card for the lens says ought to be seen, when it has them.
    pub(super) fn lines_told(&self) -> Option<(u32, u32)> {
        let [_, fine, wide] = self.line_widths();
        self.line_box().map(|_| (fine, wide))
    }

    /// The middle of the large star in a wide place.
    fn wide_star(&self) -> (f64, f64) {
        (
            (self.w * 0.47 + self.h * 0.36).round(),
            (self.h / 2.0).round(),
        )
    }

    /// The box from `top` to `bottom`, shares of the height, across the whole place.
    fn band(&self, top: f64, bottom: f64) -> Area {
        Area::new(
            self.edge,
            (self.h * top).max(self.edge),
            self.w - self.edge,
            (self.h * bottom).min(self.h - self.edge),
        )
    }
}

/// `card` for the place `plan` measures: what is said first, and what to do about it.
pub(super) fn card(card: Card, plan: &Plan, said: &[Saying<'_>], if_not: &[Saying<'_>]) -> Sheet {
    let mut sheet = Sheet::new(plan.width, plan.height);
    match card {
        Card::Straight => straight(&mut sheet, plan, said, if_not),
        Card::Sharp => sharp(&mut sheet, plan, said, if_not),
        Card::DarkAndBright => dark_and_bright(&mut sheet, plan, said, if_not),
        Card::Colours => colours(&mut sheet, plan, said, if_not),
    }
    sheet
}

/// The side of a cell of the grid: the largest that fills both sides of the picture without a
/// part of a cell left over, about nine to the short side.
pub(super) fn cell(width: u32, height: u32) -> u32 {
    let (mut a, mut b) = (width.max(1), height.max(1));
    let short = a.min(b);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let whole = (1..=a.min((short / 9).max(1)))
        .rev()
        .find(|c| a.is_multiple_of(*c));
    match whole {
        Some(c) if c >= short / 16 => c,
        _ => ((f64::from(short) / 9.0).round() as u32).max(1),
    }
}

/// How wide a line about `wide` pixels is in the middle of a side `len` long: odd in an odd
/// side, so that as much is left of it as right.
fn centred(len: u32, wide: u32) -> u32 {
    wide + (wide + len) % 2
}

/// Where the lines of the grid begin along a side `len` long, `line` wide each: one in the exact
/// middle and the others a cell apart from it.
pub(super) fn lines_along(len: u32, line: u32, cell: u32) -> Vec<i64> {
    let first = (i64::from(len) - i64::from(line)) / 2;
    let cell = i64::from(cell.max(1));
    let back = (first + i64::from(line)) / cell;
    (-back..=back).map(|k| first + k * cell).collect()
}

/// The grid of square cells, counted out from the middle, and the two lines that cross there.
fn cells(sheet: &mut Sheet, p: &Plan, cell: u32) {
    let (across, down) = (centred(p.width, 2 * p.unit), centred(p.height, 2 * p.unit));
    for x in lines_along(p.width, across, cell) {
        let x = x as f64;
        sheet.rect(Area::new(x, 0.0, x + f64::from(across), p.h), CELLS);
    }
    for y in lines_along(p.height, down, cell) {
        let y = y as f64;
        sheet.rect(Area::new(0.0, y, p.w, y + f64::from(down)), CELLS);
    }
    let (wide, high) = (
        f64::from(centred(p.width, 4 * p.unit)),
        f64::from(centred(p.height, 4 * p.unit)),
    );
    let (cx, cy) = (p.w / 2.0, p.h / 2.0);
    sheet.rect(
        Area::new(cx - wide / 2.0, 0.0, cx + wide / 2.0, p.h),
        MIDDLE,
    );
    sheet.rect(
        Area::new(0.0, cy - high / 2.0, p.w, cy + high / 2.0),
        MIDDLE,
    );
}

fn straight(sheet: &mut Sheet, p: &Plan, said: &[Saying<'_>], if_not: &[Saying<'_>]) {
    let unit = f64::from(p.unit);
    let (cx, cy) = (p.w / 2.0, p.h / 2.0);
    let cell = cell(p.width, p.height);
    cells(sheet, p, cell);
    // One large circle, and one in each corner that keeps clear of it.
    let large = p.short * 0.46;
    let tries: &[f64] = if p.form == Form::Plain {
        &[2.0, 1.5, 1.0, 0.5]
    } else {
        &[1.0, 0.5]
    };
    let small = tries
        .iter()
        .map(|cells| cells * f64::from(cell))
        .find(|r| (cx - r).hypot(cy - r) > large + r + 4.0 * unit)
        .unwrap_or(f64::from(cell) / 4.0);
    sheet.ring((cx, cy), large, 4.0 * unit, CIRCLE);
    for x in [small + 2.0 * unit, p.w - small - 2.0 * unit] {
        for y in [small + 2.0 * unit, p.h - small - 2.0 * unit] {
            let radius = (small - 2.0 * unit).max(1.0);
            sheet.ring((x, y), radius, 3.0 * unit, CIRCLE);
        }
    }
    let whole = Area::new(0.0, 0.0, p.w, p.h);
    sheet.frame(whole, 3.0 * unit, WHITE);
    // The words leave the middle of the picture to be seen.
    let gap = p.short * 0.03 + 2.0 * unit;
    let margin = p.short * 0.08;
    let clear = large + p.short * 0.06;
    let (above, below, sits) = match p.form {
        Form::Wide => (
            Area::new(margin, margin, cx - clear, p.h - margin),
            Area::new(cx + clear, margin, p.w - margin, p.h - margin),
            (0.5, 0.5),
        ),
        Form::Tall => (
            Area::new(margin, margin, p.w - margin, cy - clear),
            Area::new(margin, cy + clear, p.w - margin, p.h - margin),
            (0.5, 0.5),
        ),
        Form::Plain => (
            Area::new(
                cx - large * 0.8,
                cy - large * 0.585,
                cx + large * 0.8,
                cy - gap,
            ),
            Area::new(
                cx - large * 0.8,
                cy + gap,
                cx + large * 0.8,
                cy + large * 0.655,
            ),
            (0.6, 0.3),
        ),
    };
    let (name, rest): (Vec<Saying<'_>>, Vec<Saying<'_>>) = said
        .iter()
        .chain(if_not)
        .copied()
        .partition(|s| s.0 <= Role::Where);
    on_black(sheet, p, &name, above, sits.0);
    on_black(sheet, p, &rest, below, sits.1);
}

/// Words with the grid cleared away behind them.
fn on_black(sheet: &mut Sheet, p: &Plan, said: &[Saying<'_>], area: Area, down: f64) {
    let block = sheet.fit(said, area, p.sizes);
    if block.is_empty() {
        return;
    }
    let pad = p.short * 0.02;
    let top = area.y0 + (area.h() - block.height) * down;
    let x = f64::midpoint(area.x0, area.x1);
    let half = block.width / 2.0 + pad;
    let clear = Area::new(x - half, top - pad, x + half, top + block.height + pad);
    sheet.rect(clear, BLACK);
    sheet.say(&block, (x, top), 0.5);
}

/// A box of upright or level lines, each `wide` pixels with as much black between, and how wide
/// they are under it.
fn line_box(sheet: &mut Sheet, p: &Plan, (x, y): (f64, f64), size: f64, wide: u32, upright: bool) {
    let line = f64::from(wide);
    let pairs = (size / (2.0 * line)).floor();
    let long = pairs * 2.0 * line - line;
    for i in 0..pairs as u32 {
        let at = f64::from(i) * 2.0 * line;
        let area = if upright {
            Area::new(x + at, y, x + at + line, y + long)
        } else {
            Area::new(x, y + at, x + long, y + at + line)
        };
        sheet.rect(area, WHITE);
    }
    let cap = p.sizes.least.max(p.short / 36.0);
    let under = (x + size / 2.0, y + size + p.short * 0.015);
    sheet.line(&wide.to_string(), under, cap, 0.5, WHITE);
}

/// The three boxes of lines in a row from `x`, one way round.
fn line_row(sheet: &mut Sheet, p: &Plan, (x, y): (f64, f64), upright: bool) {
    let Some(size) = p.line_box() else { return };
    let (x, y) = (x.round(), y.round());
    for (i, wide) in (0u32..).zip(p.line_widths()) {
        let at = (x + f64::from(i) * size * 1.25).round();
        line_box(sheet, p, (at, y), size, wide, upright);
    }
}

fn sharp(sheet: &mut Sheet, p: &Plan, said: &[Saying<'_>], if_not: &[Saying<'_>]) {
    let corner = match p.form {
        Form::Plain => p.h / 8.0,
        Form::Tall => p.w / 7.0,
        Form::Wide => p.h / 6.0,
    }
    .round();
    let from_side = p.edge + corner;
    for x in [from_side, p.w - from_side] {
        for y in [from_side, p.h - from_side] {
            sheet.star((x, y), corner, 36.0);
        }
    }
    let past = p.edge * 2.0 + corner * 2.0;
    let row = p.line_box().map_or(0.0, |size| size * 3.5);
    let middle = (p.w / 2.0).round();
    match p.form {
        Form::Plain => {
            let words = Area::new(
                past + p.short * 0.02,
                p.edge,
                p.w - past - p.short * 0.02,
                p.h * 0.325,
            );
            sheet.words(said, words, p.sizes, (0.5, 0.0));
            let (radius, cy) = ((p.h * 0.2).round(), (p.h * 0.535).round());
            sheet.star((middle, cy), radius, 72.0);
            let beside = radius + p.short * 0.06;
            let y = cy - row / 3.5 * 0.6;
            line_row(sheet, p, (p.w / 2.0 - beside - row, y), true);
            line_row(sheet, p, (p.w / 2.0 + beside, y), false);
            let below = Area {
                y0: p.h * 0.77,
                y1: p.h - p.edge,
                ..words
            };
            sheet.words(if_not, below, p.sizes, (0.5, 0.6));
        }
        Form::Tall => {
            let top = p.h * 0.42;
            sheet.words(
                said,
                Area::new(p.w * 0.05, past, p.w * 0.95, top - p.edge),
                p.sizes,
                (0.5, 0.4),
            );
            let radius = (p.w * 0.2).round();
            sheet.star((middle, (top + radius).round()), radius, 72.0);
            let y = top + 2.0 * radius + p.short * 0.06;
            line_row(sheet, p, (p.w * 0.05, y), true);
            line_row(sheet, p, (p.w * 0.95 - row, y), false);
            let words = Area::new(
                p.w * 0.05,
                y + row / 3.5 + p.short * 0.1,
                p.w * 0.95,
                p.h - past,
            );
            sheet.words(if_not, words, p.sizes, (0.5, 0.4));
        }
        Form::Wide => {
            let all: Vec<Saying<'_>> = said.iter().chain(if_not).copied().collect();
            let words = Area::new(past + p.short * 0.05, p.h * 0.06, p.w * 0.47, p.h * 0.94);
            sheet.words(&all, words, p.sizes, (0.0, 0.5));
            let (x, y) = p.wide_star();
            sheet.star((x, y), (p.h * 0.3).round(), 72.0);
            let size = row / 3.5;
            line_row(sheet, p, (x + p.h * 0.36, y - size * 1.35), true);
            line_row(sheet, p, (x + p.h * 0.36, y + size * 0.12), false);
        }
    }
}

/// Seven squares on black or on white, the easiest to see first, numbered so that they can be
/// counted from across the room.
fn squares(sheet: &mut Sheet, p: &Plan, area: Area, on_white: bool) {
    let area = Area::new(
        area.x0.round(),
        area.y0.round(),
        area.x1.round(),
        area.y1.round(),
    );
    if on_white {
        sheet.rect(area, WHITE);
    } else {
        // Where the black ends, told by a line so dim that it hides nothing.
        sheet.frame(area, f64::from(p.unit), [60; 3]);
    }
    let cap = p.sizes.least.max(p.short / 40.0);
    let mut best = (0.0, 1u32, 7u32);
    for rows in [1u32, 2] {
        let columns = 7u32.div_ceil(rows);
        let wide = area.w() / (f64::from(columns) + 0.35) * 0.78;
        let side = wide.min(area.h() / f64::from(rows) - cap * 3.1);
        if side > best.0 {
            best = (side, rows, columns);
        }
    }
    let (side, rows, columns) = best;
    let side = side.floor();
    if side < 2.0 {
        return;
    }
    let (wide, high) = (
        area.w() / (f64::from(columns) + 0.35),
        area.h() / f64::from(rows),
    );
    for (i, step) in (0u32..).zip(STEPS) {
        let (row, column) = (i / columns, i % columns);
        let in_row = columns.min(7 - row * columns);
        let cx = f64::midpoint(area.x0, area.x1)
            + (f64::from(column) - f64::from(in_row - 1) / 2.0) * wide;
        let x = (cx - side / 2.0).round();
        let y = (area.y0 + high * f64::from(row) + (high - side - cap * 1.9) / 2.0).round();
        let level = if on_white { 255 - step } else { step };
        sheet.rect(Area::new(x, y, x + side, y + side), [level; 3]);
        let under = (x + side / 2.0, y + side + cap * 0.7);
        sheet.line(&(i + 1).to_string(), under, cap, 0.5, NUMBER);
    }
}

/// From black to white, every one of the 256 steps as wide as the next to a pixel.
fn ramp(sheet: &mut Sheet, area: Area) {
    let (from, to) = (area.x0.round() as u32, area.x1.round() as u32);
    let wide = to.saturating_sub(from).max(1);
    for x in from..to {
        let level = ((x - from) * 256 / wide) as u8;
        let column = Area {
            x0: f64::from(x),
            x1: f64::from(x + 1),
            ..area
        };
        sheet.rect(column, [level; 3]);
    }
}

fn dark_and_bright(sheet: &mut Sheet, p: &Plan, said: &[Saying<'_>], if_not: &[Saying<'_>]) {
    let bare = said.is_empty();
    match p.form {
        Form::Wide => {
            let all: Vec<Saying<'_>> = said.iter().chain(if_not).copied().collect();
            let words = Area::new(p.edge * 1.5, p.edge, p.w * 0.4, p.h - p.edge);
            sheet.words(&all, words, p.sizes, (0.0, 0.5));
            let left = if bare { p.edge } else { p.w * 0.42 };
            let half = f64::midpoint(left, p.w);
            let (top, bottom) = (p.edge, p.h * 0.8);
            let dark = Area::new(left, top, half - p.edge, bottom);
            squares(sheet, p, dark, false);
            squares(sheet, p, Area::new(half, top, p.w - p.edge, bottom), true);
            let strip = Area::new(left, p.h * 0.86, p.w - p.edge, p.h - p.edge);
            ramp(sheet, strip);
        }
        Form::Tall => {
            sheet.words(said, p.band(0.015, 0.3), p.sizes, (0.5, 0.3));
            squares(sheet, p, p.band(0.31, 0.52), false);
            squares(sheet, p, p.band(0.535, 0.745), true);
            ramp(sheet, p.band(0.76, 0.79));
            sheet.words(if_not, p.band(0.81, 1.0), p.sizes, (0.5, 0.3));
        }
        Form::Plain => {
            sheet.words(said, p.band(0.04, 0.31), p.sizes, (0.5, 0.3));
            let (top, bottom, strip) = if bare {
                (0.0, 0.8, (0.86, 1.0))
            } else {
                (0.33, 0.7, (0.73, 0.79))
            };
            let both = p.band(top, bottom);
            let middle = p.w / 2.0;
            let dark = Area {
                x1: middle - p.edge / 2.0,
                ..both
            };
            let bright = Area {
                x0: middle + p.edge / 2.0,
                ..both
            };
            squares(sheet, p, dark, false);
            squares(sheet, p, bright, true);
            ramp(sheet, p.band(strip.0, strip.1));
            sheet.words(if_not, p.band(0.81, 1.0), p.sizes, (0.5, 0.5));
        }
    }
}

/// Where the parts begin and end when `from..to` is cut into `parts`.
fn cut(from: f64, to: f64, parts: u32) -> Vec<(f64, f64)> {
    let at = |i: u32| (from + (to - from) * f64::from(i) / f64::from(parts)).round();
    (0..parts).map(|i| (at(i), at(i + 1))).collect()
}

/// Words on a colour: black on a light one, white on a dark one.
fn ink_on([r, g, b]: Rgb) -> Rgb {
    let light = 0.3 * f64::from(r) + 0.59 * f64::from(g) + 0.11 * f64::from(b);
    if light > 90.0 {
        BLACK
    } else {
        WHITE
    }
}

/// The largest capitals up to `cap` at which `word` is no wider than `room`.
fn shrunk(sheet: &Sheet, word: &str, cap: f64, room: f64) -> f64 {
    let wide = sheet.width(word, cap);
    if wide > room {
        cap * room / wide
    } else {
        cap
    }
}

/// The greys and the skin side by side: what shows a tint soonest.
fn greys_and_skin(sheet: &mut Sheet, area: Area, cap: f64) {
    let split = area.x0 + area.w() * 0.62;
    let gap = area.w() * 0.008;
    let greys = cut(area.x0, split - gap, 5);
    for (&(x0, x1), level) in greys.iter().zip(GREYS) {
        sheet.rect(Area { x0, x1, ..area }, [level; 3]);
    }
    let skin = cut(split + gap, area.x1, 3);
    for (&(x0, x1), colour) in skin.iter().zip(SKIN) {
        sheet.rect(Area { x0, x1, ..area }, colour);
    }
    let middle = f64::midpoint(area.y0, area.y1);
    for (name, (x0, x1)) in [("grey", greys[2]), ("skin", skin[1])] {
        let cap = shrunk(sheet, name, cap, (x1 - x0) * 0.9);
        let at = (f64::midpoint(x0, x1), middle - cap / 2.0);
        sheet.line(name, at, cap, 0.5, BLACK);
    }
}

fn colours(sheet: &mut Sheet, p: &Plan, said: &[Saying<'_>], if_not: &[Saying<'_>]) {
    let bare = said.is_empty();
    let cap = p.sizes.least.max(p.short / 34.0);
    if p.form == Form::Tall {
        sheet.words(said, p.band(0.015, 0.3), p.sizes, (0.5, 0.3));
        let bars = p.band(0.31, 0.68);
        for ((y0, y1), (name, colour)) in cut(bars.y0, bars.y1, 7).into_iter().zip(BARS) {
            sheet.rect(Area { y0, y1, ..bars }, colour);
            let at = (p.w / 2.0, f64::midpoint(y0, y1) - cap / 2.0);
            sheet.line(name, at, cap, 0.5, ink_on(colour));
        }
        greys_and_skin(sheet, p.band(0.7, 0.78), cap);
        sheet.words(if_not, p.band(0.8, 1.0), p.sizes, (0.5, 0.3));
        return;
    }
    let (bars, row) = if bare {
        (p.band(0.0, 0.7), p.band(0.74, 1.0))
    } else if p.form == Form::Wide {
        let all: Vec<Saying<'_>> = said.iter().chain(if_not).copied().collect();
        let words = Area::new(p.edge * 1.5, p.edge, p.w * 0.4, p.h - p.edge);
        sheet.words(&all, words, p.sizes, (0.0, 0.5));
        let right = |top, bottom| Area {
            x0: p.w * 0.42,
            ..p.band(top, bottom)
        };
        (right(0.0, 0.7), right(0.74, 1.0))
    } else {
        sheet.words(said, p.band(0.04, 0.31), p.sizes, (0.5, 0.3));
        sheet.words(if_not, p.band(0.81, 1.0), p.sizes, (0.5, 0.5));
        (p.band(0.33, 0.65), p.band(0.68, 0.79))
    };
    let cap = shrunk(sheet, "magenta", cap, bars.w() / 7.0 * 0.9);
    for ((x0, x1), (name, colour)) in cut(bars.x0, bars.x1, 7).into_iter().zip(BARS) {
        sheet.rect(Area { x0, x1, ..bars }, colour);
        let at = (f64::midpoint(x0, x1), bars.y1 - cap * 2.0);
        sheet.line(name, at, cap, 0.5, ink_on(colour));
    }
    greys_and_skin(sheet, row, cap);
}
