//! Drawing the Habit grid, the Day agenda and the Status tiles.

use super::agenda::{self, hhmm, Event};
use super::ctx::{Ctx, GAP, LEAST, MAIN, SECOND, SMALL};
use super::habit::{self, Dot};
use super::layout::{Area, Arrangement};
use super::{files, quiet};
use lumap_core::project::MAX_TILES;

/// Twelve weeks of dots, and the streak in words beside or under them once there is one day.
pub(crate) fn habit_grid(c: &mut Ctx<'_, '_>) {
    let today = habit::local_day(c.time);
    let days = habit::days(&c.cfg.checkins);
    let grid = habit::grid(&days, today);
    let st = habit::streaks(&days, today);
    let body = c.body();
    let weeks = habit::WEEKS as f32;
    let (dots, words, align) = match (st.total, c.arrangement()) {
        (0, _) => (body, body, 0.5),
        (_, Arrangement::Tall) => {
            let tall = (body.w / weeks * 7.0).min(body.h * 0.55);
            let (a, b) = body.split_down(tall / (body.h - GAP).max(1.0), GAP);
            let h = b.h.min(body.w * 0.9);
            (a, Area { h, ..b }, 0.5)
        }
        _ => {
            let wide = (body.h / 7.0 * weeks).min(body.w * 0.6);
            let (a, b) = body.split_across(wide / (body.w - GAP).max(1.0), GAP * 1.4);
            (a, b, 0.0)
        }
    };
    let cell = (dots.w / weeks).min(dots.h / 7.0);
    let (left, top) = dots.at(0.5, 0.5);
    let (left, top) = (left - cell * weeks * 0.5, top - cell * 3.5);
    for (wk, week) in grid.iter().enumerate() {
        for (d, dot) in week.iter().enumerate() {
            let x = left + cell * (wk as f32 + 0.5);
            let y = top + cell * (d as f32 + 0.5);
            habit_dot(c, *dot, (x, y), cell);
        }
    }
    if st.total == 0 {
        return;
    }
    let (count, under) = words.split_down(0.5, 4.0);
    let ink = c.text_ink(0.96);
    let figure = st.current.to_string();
    c.value("streak", &figure, count, MAIN * 1.1, align, ink);
    let note = c.cfg.text.trim().to_string();
    let share = if note.is_empty() { 1.0 } else { 0.55 };
    let (label, rest) = under.split_down(share, 2.0);
    let ink = c.accent_ink(0.95);
    let said = if st.current == 1 {
        "day"
    } else {
        "days in a row"
    };
    c.words("label", said, label, (SECOND, LEAST), align, ink);
    if !note.is_empty() {
        let ink = c.soft_ink(0.95);
        c.words("note", &note, rest, (SMALL, LEAST), align, ink);
    }
}

/// One day of the grid. Today fills as it is checked in, with a small bloom.
fn habit_dot(c: &mut Ctx<'_, '_>, dot: Dot, (x, y): (f32, f32), cell: f32) {
    let s = c.look.stroke;
    match dot {
        Dot::Done => {
            let ink = c.accent_ink(0.9).glow(0.3, 4.0);
            c.canvas.disc(x, y, cell * 0.36, ink);
        }
        Dot::Missed => {
            let ink = c.soft_ink(0.45);
            c.canvas.disc(x, y, cell * 0.12 + 0.6, ink);
        }
        Dot::Open => {
            let ink = c.accent_ink(0.85);
            c.canvas.ring(x, y, cell * 0.3, 2.0 * s, ink);
        }
        Dot::Future => {
            if c.look.fine {
                let ink = c.soft_ink(0.18);
                c.canvas.disc(x, y, cell * 0.07 + 0.4, ink);
            }
        }
    }
    let day = (x.to_bits(), y.to_bits());
    if let Some(k) = c.ending(("day", day), dot == Dot::Done, 1.4) {
        c.bloom((x, y), cell * 1.6, k);
    }
}

/// The agenda text: the `.ics` or text file at the widget's path, else what was typed.
fn agenda_text(c: &Ctx<'_, '_>) -> String {
    files::text_file(&c.cfg.path).unwrap_or_else(|| c.cfg.text.clone())
}

/// The hours the timeline shows: an hour either side of the events and now, at least six.
fn window(events: &[Event], now: u32) -> (u32, u32) {
    let timed = events.iter().filter(|e| !e.all_day);
    let lo = timed
        .clone()
        .map(|e| e.start)
        .chain([now])
        .min()
        .unwrap_or(now);
    let hi = timed.map(|e| e.end).chain([now]).max().unwrap_or(now);
    let mut start = lo.saturating_sub(60) / 60 * 60;
    let mut end = (hi + 60).div_ceil(60) * 60;
    end = end.min(agenda::DAY as u32);
    if end - start < 360 {
        let grow = 360 - (end - start);
        start = start.saturating_sub(grow / 2) / 60 * 60;
        end = (start + 360).min(agenda::DAY as u32);
        start = end.saturating_sub(360);
    }
    (start, end)
}

/// What is next (or now) in words, and a timeline of the day with a glowing needle at now.
pub(crate) fn day_agenda(c: &mut Ctx<'_, '_>) {
    let text = agenda_text(c);
    if text.trim().is_empty() {
        quiet::picture(c);
        return;
    }
    let day = habit::local_day(c.time);
    let events = agenda::events_for_day(&text, day, c.time.utc_offset);
    let now = ((c.time.unix + i64::from(c.time.utc_offset)).rem_euclid(86_400) / 60) as u32;
    let (current, next) = agenda::now_and_next(&events, now);
    let body = c.body();
    let (words, line) = if c.arrangement() == Arrangement::Strip {
        body.split_across(0.46, GAP * 2.0)
    } else {
        body.split_down(0.64, 6.0)
    };
    let (when, shown) = match (current, next) {
        (Some(e), _) => (format!("Now, until {}", hhmm(e.end)), Some(e)),
        (None, Some(e)) => (format!("Next, at {}", hhmm(e.start)), Some(e)),
        (None, None) => (String::new(), None),
    };
    let title = shown.map_or("Nothing more today", |e| e.title.as_str());
    let then = match (current, next) {
        (Some(_), Some(n)) => format!("Then {} {}", hhmm(n.start), n.title),
        _ => events
            .iter()
            .find(|e| e.all_day)
            .map_or_else(String::new, |e| format!("All day: {}", e.title)),
    };
    let (top, rest) = words.split_down(0.24, 2.0);
    let ink = c.accent_ink(0.95);
    c.words("when", &when, top, (SECOND, LEAST), 0.0, ink);
    let (main, under) = rest.split_down(if then.is_empty() { 1.0 } else { 0.68 }, 2.0);
    let ink = c.text_ink(0.96);
    c.words("title", title, main, (76.0, LEAST), 0.0, ink);
    if !then.is_empty() {
        let ink = c.soft_ink(0.95);
        c.words("then", &then, under, (SMALL, LEAST), 0.0, ink);
    }
    timeline(c, &events, now, line);
}

/// The day's events as bars on a line, hour marks below and a needle at now.
fn timeline(c: &mut Ctx<'_, '_>, events: &[Event], now: u32, area: Area) {
    let (start, end) = window(events, now);
    let span = (end - start).max(1) as f32;
    let (x0, w) = (area.x + 4.0, area.w - 8.0);
    let at = |m: u32| x0 + w * (m.clamp(start, end) - start) as f32 / span;
    let s = c.look.stroke;
    let label = if c.look.fine { SMALL * 0.85 } else { 0.0 };
    let tall = (area.h - label * 1.3).min(area.w * 0.4);
    let top = area.y + (area.h - label * 1.3 - tall) * 0.5;
    let thick = (tall * 0.24).max(2.0);
    let line_y = top + tall * 0.56;
    c.canvas
        .line((x0, line_y), (x0 + w, line_y), 1.4 * s, c.soft_ink(0.35));
    let mut lanes_end = [0u32; 2];
    for e in events
        .iter()
        .filter(|e| !e.all_day && e.end > start && e.start < end)
    {
        let lane = usize::from(lanes_end[0] > e.start);
        lanes_end[lane] = lanes_end[lane].max(e.end);
        let y = line_y + thick * (1.4 * lane as f32 - 0.7);
        let (a, b) = (at(e.start), at(e.end));
        let alpha = c.eased(
            ("past", e.start, lane),
            if e.end <= now { 0.35 } else { 0.85 },
        );
        let hw = ((b - a) * 0.5 - 1.0).max(1.0);
        let hh = thick * 0.5;
        c.canvas
            .rounded((a + b) * 0.5, y, hw, hh, hh.min(hw), c.accent_ink(alpha));
    }
    // As many hours as have room for their numbers.
    let step = [60u32, 120, 180, 240, 360]
        .into_iter()
        .find(|step| w * *step as f32 / span >= SMALL * 1.7)
        .unwrap_or(720);
    let mut m = start.div_ceil(step) * step;
    while m <= end {
        let x = at(m);
        let (a, b) = (line_y + thick * 1.45, line_y + thick * 1.8);
        c.canvas.line((x, a), (x, b), 1.6 * s, c.soft_ink(0.55));
        if c.look.fine {
            let y = top + tall + label * 0.7;
            // The first and the last number stay inside the widget.
            let x = x.clamp(area.x + label * 0.6, area.x + area.w - label * 0.6);
            let ink = c.soft_ink(0.95);
            let hour = format!("{:02}", m / 60 % 24);
            c.line(&hour, (x, y), label, SMALL * 2.0, 0.5, ink);
        }
        m += step;
    }
    if (start..=end).contains(&now) {
        let x = at(now);
        let ink = c.accent_ink(0.95).glow(0.45, 6.0);
        let head = line_y - thick * 1.9;
        c.canvas
            .line((x, head), (x, line_y + thick * 1.3), 3.2 * s, ink);
        c.canvas.disc(x, head, 5.0 * s, ink);
    }
}

/// Whether a badge's value asks to be looked at.
#[must_use]
pub fn needs_eyes(value: &str) -> bool {
    const LOUD: [&str; 16] = [
        "open", "on", "unlocked", "alert", "alarm", "error", "offline", "wet", "leak", "low",
        "ringing", "motion", "detected", "warning", "fault", "down",
    ];
    let v = value.to_ascii_lowercase();
    v.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| LOUD.contains(&word))
}

/// A badge line as `(label, value)`: `Label: value`, or the whole line as the value.
#[must_use]
pub fn split_tile(line: &str) -> (&str, &str) {
    match line.split_once(':') {
        Some((l, v)) => (l.trim(), v.trim()),
        None => ("", line.trim()),
    }
}

/// Up to six badges, as many as say something: three by two or two by three as asked for on a
/// usual shape, in a row on a strip and one under another on a door. A hairline outline each,
/// a dot that lights when the value wants attention, the label small and the value large.
pub(crate) fn status_tiles(c: &mut Ctx<'_, '_>) {
    let tiles: Vec<(usize, String)> = (0..MAX_TILES)
        .filter_map(|i| Some((i, c.cfg.tile(i)?.trim().to_string())))
        .filter(|(_, line)| !line.is_empty())
        .collect();
    if tiles.is_empty() {
        quiet::picture(c);
        return;
    }
    let aspect = match (c.arrangement(), c.cfg.mode_name()) {
        (Arrangement::Normal, "2x3") => 2.6,
        _ => 1.5,
    };
    let cells = c.body().cells(tiles.len(), aspect, 9.0);
    for ((i, line), cell) in tiles.iter().zip(cells) {
        tile(c, *i, line, cell);
    }
}

/// One badge.
fn tile(c: &mut Ctx<'_, '_>, i: usize, line: &str, cell: Area) {
    let (label, value) = split_tile(line);
    let loud = needs_eyes(value);
    let wants = c.eased(("loud", i), if loud { 1.0 } else { 0.0 });
    let (cx, cy) = cell.at(0.5, 0.5);
    let (hw, hh) = (cell.w * 0.5, cell.h * 0.5);
    let edge = c.accent_ink(0.32 + 0.3 * wants);
    let wide = c.stroke(1.8);
    c.canvas.rounded_outline(cx, cy, hw, hh, 9.0, wide, edge);
    let pad = (cell.h * 0.1).clamp(6.0, 14.0);
    let inner = Area {
        x: cell.x + pad,
        y: cell.y + pad * 0.6,
        w: (cell.w - pad * 2.0).max(8.0),
        h: (cell.h - pad * 1.2).max(8.0),
    };
    let ink = if loud {
        c.accent_ink(1.0)
    } else {
        c.text_ink(0.96)
    };
    if label.is_empty() {
        c.words(("value", i), value, inner, (SECOND * 1.4, LEAST), 0.0, ink);
        return;
    }
    let (top, under) = inner.split_down(0.42, 0.0);
    c.words(("value", i), value, under, (SECOND * 1.6, LEAST), 0.0, ink);
    let r = 4.5;
    let dot = (top.x + r, top.at(0.0, 0.5).1);
    let ink = c.soft_ink(0.5 * (1.0 - wants));
    c.canvas.disc(dot.0, dot.1, r, ink);
    let ink = c.accent_ink(0.95 * wants).glow(0.5, 7.0);
    c.canvas.disc(dot.0, dot.1, r, ink);
    let name = Area {
        x: top.x + r * 2.0 + 6.0,
        w: (top.w - r * 2.0 - 6.0).max(8.0),
        ..top
    };
    let ink = c.soft_ink(0.95);
    c.block(label, name, (SMALL, LEAST), 0.0, ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_split_and_say_when_they_need_eyes() {
        assert_eq!(split_tile("Front door: Open"), ("Front door", "Open"));
        assert_eq!(split_tile(" Online "), ("", "Online"));
        assert!(needs_eyes("Open") && needs_eyes("Leak detected") && needs_eyes("ON"));
        assert!(!needs_eyes("Locked") && !needs_eyes("Online") && !needs_eyes("21 C"));
        assert!(!needs_eyes("Opening soon"), "whole words only");
    }

    #[test]
    fn the_timeline_spans_the_events_and_now_with_at_least_six_hours() {
        let e = agenda::typed_events("09:00-12:00 Studio\n18:30-20:00 Show");
        assert_eq!(window(&e, 600), (480, 1260));
        // Nothing on: six hours round now.
        assert_eq!(window(&[], 720), (540, 900));
        let (s, e2) = window(&[], 1430);
        assert_eq!((s, e2), (1080, 1440), "kept inside the day");
        let (s, e3) = window(&[], 5);
        assert_eq!((s, e3), (0, 360));
    }
}
