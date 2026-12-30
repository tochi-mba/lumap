//! The widgets that are mostly words: the quote of the day, the to-do list, the message board
//! and the weather, and how a to-do list and typed weather are read.

use super::ctx::{Ctx, GAP, LEAST, MAIN, SECOND, SMALL};
use super::layout::{self, Area, Arrangement};
use super::{files, kinds, quiet};

/// Today's quote, as large as it fits, by an accent bar; a `" -- "` in it starts the name of
/// who said it.
pub(crate) fn quote(c: &mut Ctx<'_, '_>) {
    let Some(q) = kinds::quote_for_day(&c.cfg.text, c.time.unix, c.time.utc_offset) else {
        quiet::picture(c);
        return;
    };
    let (words, who) = match q.split_once(" -- ") {
        Some((w, who)) => (w.trim().to_string(), Some(format!("- {}", who.trim()))),
        None => (q, None),
    };
    let (bar, area) = c.body().split_across(0.0, 20.0);
    let (wide, ink) = (c.stroke(4.0), c.accent_ink(0.9));
    let x = bar.x + 3.0;
    c.canvas.line(
        (x, bar.at(0.0, 0.08).1),
        (x, bar.at(0.0, 0.92).1),
        wide,
        ink,
    );
    let share = if who.is_some() { 0.8 } else { 1.0 };
    let (top, under) = area.split_down(share, 4.0);
    let ink = c.text_ink(0.96);
    c.words("quote", &words, top, (92.0, LEAST), 0.0, ink);
    if let Some(who) = who {
        let ink = c.soft_ink(1.0);
        c.words("who", &who, under, (SECOND, LEAST), 0.0, ink);
    }
}

/// Most to-do items drawn on the wall at once; anything beyond is counted as `"+N more"`.
pub const MAX_TODO_SHOWN: usize = 6;

/// The to-do items with a box each, ticked and struck through when done; open items come first
/// in file order, then done ones if there is room, and `"+N more"` when not all fit. The last
/// one done ends in a bloom.
pub(crate) fn todo(c: &mut Ctx<'_, '_>) {
    let file = files::todo_text(&c.cfg.path);
    let list = todo_ordered(file.as_deref().unwrap_or(&c.cfg.text), MAX_TODO_SHOWN);
    if list.items.is_empty() {
        quiet::picture(c);
        return;
    }
    let body = c.body();
    let (list_area, footer) = if list.more > 0 {
        let (top, bottom) = body.split_down(0.84, 4.0);
        (top, Some(bottom))
    } else {
        (body, None)
    };
    let shown = list.items.len();
    // A row is long: on a strip they stand side by side.
    let cells = match c.arrangement() {
        Arrangement::Strip => list_area.cells(shown.max(2), 3.6, GAP),
        _ => Area {
            // On a door the list keeps to its middle.
            y: list_area.y + (list_area.h - list_area.h.min(list_area.w * 1.7)) * 0.5,
            h: list_area.h.min(list_area.w * 1.7),
            ..list_area
        }
        .cells_down(shown.max(3), 2.0),
    };
    for (i, ((done, label), cell)) in list.items.iter().zip(cells).enumerate() {
        todo_row(c, i, (*done, label), cell);
    }
    if let Some(area) = footer {
        let ink = c.soft_ink(0.82);
        let more = format!("+{} more", list.more);
        c.words("more", &more, area, (SMALL, LEAST), 0.0, ink);
    }
    let all = list.all_done();
    if let Some(x) = c.ending("all done", all, 2.4) {
        c.bloom(body.at(0.5, 0.5), body.w.min(body.h) * 0.5, x);
    }
}

/// One item: its box, its tick as far as it is drawn, and its words.
fn todo_row(c: &mut Ctx<'_, '_>, i: usize, (done, label): (bool, &str), cell: Area) {
    let size = (cell.h * 0.52).clamp(LEAST, 46.0);
    let half = size * 0.36;
    let (bx, y) = (cell.x + half + 1.0, cell.at(0.0, 0.5).1);
    let ticked = c.eased(("tick", i, label), if done { 1.0 } else { 0.0 });
    let box_ink = if done {
        c.soft_ink(0.6)
    } else {
        c.accent_ink(0.9)
    };
    let wide = c.stroke(size * 0.06);
    c.canvas
        .rounded_outline(bx, y, half, half, half * 0.2, wide, box_ink);
    let tick = c.accent_ink(0.95);
    let from = (bx - half * 0.55, y);
    let mid = (bx - half * 0.1, y + half * 0.5);
    let end = (bx + half * 0.65, y - half * 0.6);
    let along = |a: (f32, f32), b: (f32, f32), k: f32| {
        let k = k.clamp(0.0, 1.0);
        (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
    };
    if ticked > 0.0 {
        let to = along(from, mid, ticked * 3.0);
        c.canvas.line(from, to, wide * 1.3, tick);
    }
    if ticked > 1.0 / 3.0 {
        let to = along(mid, end, (ticked - 1.0 / 3.0) * 1.5);
        c.canvas.line(mid, to, wide * 1.3, tick);
    }
    let x = bx + half + size * 0.45;
    let words = Area {
        x,
        w: (cell.x + cell.w - x).max(8.0),
        ..cell
    };
    let ink = if done {
        c.soft_ink(0.6)
    } else {
        c.text_ink(0.94)
    };
    let Some(fit) = c.block(label, words, (size, LEAST), 0.0, ink) else {
        return;
    };
    let (Some(font), true) = (c.font, ticked > 0.0 && c.look.fine) else {
        return;
    };
    let step = fit.size * layout::LINE_HEIGHT;
    let top = y - step * fit.lines.len() as f32 * 0.5;
    let ink = c.soft_ink(0.6);
    for (k, line) in fit.lines.iter().enumerate() {
        let drawn = layout::measure_with(font, 0.01)(line, fit.size) * ticked;
        let y = top + step * (k as f32 + 0.5);
        c.canvas.line((x, y), (x + drawn, y), wide * 0.8, ink);
    }
}

/// A note sent from the phone remote (or typed), as large as it fits.
pub(crate) fn message(c: &mut Ctx<'_, '_>) {
    let text = c.cfg.text.trim().to_string();
    if text.is_empty() {
        quiet::picture(c);
        return;
    }
    let area = c.body();
    let align = if c.arrangement() == Arrangement::Normal {
        0.0
    } else {
        0.5
    };
    let ink = c.text_ink(0.96);
    c.words("note", &text, area, (MAIN, LEAST), align, ink);
}

/// The weather: the temperature large, the sky beside or under it, and the hourly temperatures
/// as bars.
pub(crate) fn draw_weather(c: &mut Ctx<'_, '_>) {
    let wx = weather(&c.cfg.text);
    if wx.temp.is_none() && wx.sky.is_empty() {
        quiet::picture(c);
        return;
    }
    let body = c.body();
    let shape = c.arrangement();
    let (top, bars) = match (wx.hourly.is_empty(), shape) {
        (true, _) => (body, body),
        (_, Arrangement::Strip) => body.split_across(0.6, GAP * 2.0),
        _ => body.split_down(0.56, 8.0),
    };
    let (temp, sky, align) = match (&wx.temp, shape) {
        (None, _) => (top, top, 0.0),
        (Some(_), Arrangement::Tall) => {
            let (a, b) = top.split_down(0.6, 2.0);
            (a, b, 0.5)
        }
        _ => {
            let (a, b) = top.split_across(0.48, GAP);
            (a, b, 0.0)
        }
    };
    if let Some(degrees) = &wx.temp {
        let ink = c.text_ink(0.96);
        c.value("degrees", degrees, temp, MAIN * 1.1, align, ink);
    }
    let ink = c.soft_ink(1.0);
    c.words("sky", &wx.sky, sky, (SECOND * 1.3, LEAST), align, ink);
    if !wx.hourly.is_empty() {
        hours(c, &wx.hourly, bars);
    }
}

/// The hourly temperatures as bars, each with its number under it.
fn hours(c: &mut Ctx<'_, '_>, hourly: &[f32], area: Area) {
    let lo = hourly.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = hourly.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (hi - lo).max(1e-3);
    let label = if c.look.fine { SMALL } else { 0.0 };
    let floor = area.y + area.h - label * 1.3;
    let tall = (floor - area.y).max(4.0);
    let slot = area.w / hourly.len() as f32;
    for (i, v) in hourly.iter().enumerate() {
        let x = area.x + slot * (i as f32 + 0.5);
        let share = c.eased(("hour", i), 0.25 + 0.75 * (v - lo) / span);
        let (hw, hh) = ((slot * 0.24).clamp(1.5, 26.0), tall * share * 0.5);
        let ink = c.accent_ink(0.85);
        c.canvas
            .rounded(x, floor - hh, hw, hh, hw.min(hh).min(5.0), ink);
        if c.look.fine {
            let at = (x, area.y + area.h - label * 0.5);
            let ink = c.soft_ink(0.95);
            c.line(&format!("{v:.0}"), at, label, slot * 0.94, 0.5, ink);
        }
    }
}

/// Ordered slice of a to-do list for the wall: open items first in file order, then done
/// ones if room remains, plus how many items did not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoList {
    /// Items to display: `(done, label)`.
    pub items: Vec<(bool, String)>,
    /// Number of parsed items that did not fit within `limit`.
    pub more: usize,
    /// Total number of open (unticked) items in the full list.
    pub open_count: usize,
    /// Total number of parsed items in the full list.
    pub total: usize,
}

impl TodoList {
    /// True when the list has at least one item and every item is done.
    #[must_use]
    pub const fn all_done(&self) -> bool {
        self.total > 0 && self.open_count == 0
    }
}

fn parse_todo_line(line: &str) -> Option<(bool, String)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let done = line
        .strip_prefix("[x]")
        .or_else(|| line.strip_prefix("[X]"));
    let open = ["[ ]", "- ", "* "]
        .iter()
        .find_map(|mark| line.strip_prefix(mark));
    let item = match (done, open) {
        (Some(rest), _) => (true, rest.trim().to_string()),
        (None, Some(rest)) => (false, rest.trim().to_string()),
        (None, None) => (false, line.to_string()),
    };
    (!item.1.is_empty()).then_some(item)
}

/// Parses a to-do text with open items first in file order, then done items in file order,
/// returning at most `limit` items and the count that did not fit.
#[must_use]
pub fn todo_ordered(text: &str, limit: usize) -> TodoList {
    let mut open = Vec::new();
    let mut done = Vec::new();
    for item in text.lines().filter_map(parse_todo_line) {
        if item.0 {
            done.push(item);
        } else {
            open.push(item);
        }
    }
    let open_count = open.len();
    let total = open_count + done.len();
    let items: Vec<(bool, String)> = open.into_iter().chain(done).take(limit).collect();
    let more = total.saturating_sub(items.len());
    TodoList {
        items,
        more,
        open_count,
        total,
    }
}

/// The items of a to-do text: one per line, `[x]` marking one done and `[ ]`, `-` or `*`
/// an open one. Open items come first in file order, then done ones; at most eight.
#[must_use]
pub fn todo_items(text: &str) -> Vec<(bool, String)> {
    todo_ordered(text, 8).items
}

/// The weather as typed: `14 C Clear sky` on the first line, hourly temperatures after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Weather {
    /// The temperature with its unit, when the first line starts with one.
    pub temp: Option<String>,
    /// The rest of the first line.
    pub sky: String,
    /// The hourly temperatures (at most twelve).
    pub hourly: Vec<f32>,
}

/// A temperature token: a number, maybe signed or decimal, maybe ending in `C` or `F`.
fn temperature(token: &str) -> Option<(String, Option<char>)> {
    let unit = token
        .chars()
        .last()
        .filter(|c| matches!(c.to_ascii_uppercase(), 'C' | 'F'))
        .map(|c| c.to_ascii_uppercase());
    let number = if unit.is_some() {
        &token[..token.len() - 1]
    } else {
        token
    };
    number.parse::<f32>().ok().filter(|v| v.is_finite())?;
    Some((number.to_string(), unit))
}

/// Reads the weather a user typed (see [`Weather`]).
#[must_use]
pub fn weather(text: &str) -> Weather {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or_default();
    let tokens: Vec<&str> = first.split_whitespace().collect();
    let (temp, rest) = match tokens.first().and_then(|t| temperature(t)) {
        Some((number, Some(unit))) => (Some(format!("{number} {unit}")), &tokens[1..]),
        Some((number, None)) => match tokens.get(1).map(|t| t.to_ascii_uppercase()) {
            Some(u) if u == "C" || u == "F" => (Some(format!("{number} {u}")), &tokens[2..]),
            _ => (Some(number), &tokens[1..]),
        },
        // The mark for a temperature that is not known.
        None if tokens.first() == Some(&"--") => (Some("--".to_string()), &tokens[1..]),
        None => (None, &tokens[..]),
    };
    let hourly = lines
        .flat_map(|l| l.split_whitespace())
        .filter_map(|t| temperature(t).and_then(|(n, _)| n.parse::<f32>().ok()))
        .take(12)
        .collect();
    Weather {
        temp,
        sky: rest.join(" "),
        hourly,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::widget::{render_widget_frame, WidgetTime};
    use lumap_core::project::{WidgetConfig, WidgetKind};

    #[test]
    fn forty_todos_with_six_ticked_show_open_first_in_file_order() {
        let mut lines = Vec::new();
        for i in 1..=6 {
            lines.push(format!("[x] Done {i}"));
        }
        for i in 1..=34 {
            lines.push(format!("[ ] Open {i}"));
        }
        let text = lines.join("\n");
        let list = todo_ordered(&text, MAX_TODO_SHOWN);
        assert_eq!(list.total, 40);
        assert_eq!(list.open_count, 34);
        assert_eq!(list.items.len(), 6);
        assert_eq!(list.more, 34);
        assert!(!list.all_done());
        let expected: Vec<(bool, String)> = (1..=6).map(|i| (false, format!("Open {i}"))).collect();
        assert_eq!(list.items, expected);
        let expected_eight: Vec<(bool, String)> =
            (1..=8).map(|i| (false, format!("Open {i}"))).collect();
        assert_eq!(todo_items(&text), expected_eight);
    }

    #[test]
    fn open_todos_come_first_then_done_with_exact_more_count() {
        let mut lines = vec![
            "[x] Done A".to_string(),
            "[ ] Open 1".to_string(),
            "[x] Done B".to_string(),
            "- Open 2".to_string(),
            "* Open 3".to_string(),
            "Open 4".to_string(),
        ];
        for i in 1..=12 {
            lines.push(format!("[x] Done extra {i}"));
        }
        let list = todo_ordered(&lines.join("\n"), MAX_TODO_SHOWN);
        assert_eq!(list.total, 18);
        assert_eq!(list.open_count, 4);
        assert_eq!(list.more, 12);
        assert!(!list.all_done());
        assert_eq!(
            list.items,
            vec![
                (false, "Open 1".into()),
                (false, "Open 2".into()),
                (false, "Open 3".into()),
                (false, "Open 4".into()),
                (true, "Done A".into()),
                (true, "Done B".into()),
            ]
        );
    }

    #[test]
    fn all_done_is_true_only_when_no_open_items_remain() {
        let list = todo_ordered("[x] First\n[X] Second\n[ ]  \n\n", MAX_TODO_SHOWN);
        assert!(list.all_done());
        assert_eq!(list.more, 0);
        assert_eq!(list.total, 2);

        let empty = todo_ordered("  \n[ ]\n[x]\n", MAX_TODO_SHOWN);
        assert!(!empty.all_done());
        assert!(empty.items.is_empty());
        assert_eq!(empty.more, 0);
    }

    #[test]
    fn empty_quote_note_and_todo_invent_no_words_on_the_wall() {
        let font = crate::banner::font();
        let time = WidgetTime::sample();
        for kind in [
            WidgetKind::QuoteOfDay,
            WidgetKind::MessageBoard,
            WidgetKind::TodoList,
        ] {
            for text in ["", "   \n\t  "] {
                let mut cfg = WidgetConfig::preset(kind);
                cfg.text = text.into();
                cfg.path.clear();
                let with_font = render_widget_frame(&cfg, 320, 200, &time, None, font.as_ref());
                let without_font = render_widget_frame(&cfg, 320, 200, &time, None, None);
                assert_eq!(
                    with_font.rgba, without_font.rgba,
                    "{kind:?} with {text:?} drew text instead of its quiet picture"
                );
            }
        }
        assert_eq!(kinds::quote_for_day("", time.unix, time.utc_offset), None);
        assert_eq!(
            kinds::quote_for_day("  \n ", time.unix, time.utc_offset),
            None
        );
    }

    #[test]
    fn forty_todos_draw_a_footer_for_hidden_items() {
        let font = crate::banner::font();
        if font.is_none() {
            return;
        }
        let time = WidgetTime::sample();
        let mut six = WidgetConfig::preset(WidgetKind::TodoList);
        six.text = (1..=6)
            .map(|i| format!("[ ] Open {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut forty = WidgetConfig::preset(WidgetKind::TodoList);
        forty.text = (1..=6)
            .map(|i| format!("[x] Done {i}"))
            .chain((1..=34).map(|i| format!("[ ] Open {i}")))
            .collect::<Vec<_>>()
            .join("\n");
        let f_six = render_widget_frame(&six, 448, 288, &time, None, font.as_ref());
        let f_forty = render_widget_frame(&forty, 448, 288, &time, None, font.as_ref());
        assert_ne!(f_six.rgba, f_forty.rgba);
        // The footer band near the bottom contains lit pixels for "+34 more".
        let mut footer_lit = 0usize;
        for y in 230..280 {
            for x in 0..448 {
                if f_forty.pixel(x, y)[3] > 20 {
                    footer_lit += 1;
                }
            }
        }
        assert!(
            footer_lit > 20,
            "expected +34 more footer pixels, got {footer_lit}"
        );
    }

    #[test]
    fn empty_weather_widget_draws_no_digits_or_words_on_the_wall() {
        let font = crate::banner::font();
        let time = WidgetTime::sample();
        for text in ["", "   \n\t  "] {
            let mut cfg = WidgetConfig::preset(WidgetKind::WeatherLocal);
            cfg.text = text.into();
            cfg.allow_internet = false;
            let with_font = render_widget_frame(&cfg, 320, 200, &time, None, font.as_ref());
            let without_font = render_widget_frame(&cfg, 320, 200, &time, None, None);
            assert_eq!(
                with_font.rgba, without_font.rgba,
                "WeatherLocal with {text:?} drew digits or words instead of its quiet picture"
            );
            let parsed = weather(text);
            assert_eq!(parsed.temp, None);
            assert!(parsed.sky.is_empty());
            assert!(parsed.hourly.is_empty());
        }
    }
}
