//! Drawing the Habit grid, the Day agenda and the Status tiles.

use super::agenda::{self, hhmm, Event};
use super::draw::{Area, Ctx};
use super::habit::{self, Dot};
use super::{files, Boxes};
use lumap_core::project::MAX_TILES;

/// Twelve weeks of dots on the left, the streak in words on the right; on a tall shape the
/// dots go right across and the words below them.
pub(crate) fn habit_grid(c: &mut Ctx<'_, '_>) {
    let today = habit::local_day(c.time);
    let days = habit::days(&c.cfg.checkins);
    let grid = habit::grid(&days, today);
    let st = habit::streaks(&days, today);
    let weeks = habit::WEEKS as f32;
    let (cell, top, words) = if c.tall() {
        let cell = (c.b.body_w() / weeks).min(c.b.body_h() * 0.5 / 7.0);
        let (top, words) = c.stacked(cell * 7.0);
        (cell, top, words)
    } else {
        let cell = (c.b.body_w() * 0.6 / weeks).min(c.b.body_h() / 7.0);
        let top = c.b.body[1] + (c.b.body_h() - cell * 7.0) * 0.5;
        let x = c.b.body[0] + cell * weeks + c.b.pad * 0.8;
        let words = Area {
            x,
            top: c.b.body[1],
            w: (c.b.body[2] - x).max(8.0),
            h: c.b.body_h(),
        };
        (cell, top, words)
    };
    let s = c.look.stroke;
    for (wk, week) in grid.iter().enumerate() {
        for (d, dot) in week.iter().enumerate() {
            let x = c.b.body[0] + cell * (wk as f32 + 0.5);
            let y = top + cell * (d as f32 + 0.5);
            match dot {
                Dot::Done => c
                    .canvas
                    .disc(x, y, cell * 0.34, c.accent_ink(0.9).glow(0.3, 4.0)),
                Dot::Missed => c.canvas.disc(x, y, cell * 0.11 + 0.6, c.soft_ink(0.4)),
                Dot::Open => c.canvas.ring(x, y, cell * 0.3, 1.4 * s, c.accent_ink(0.8)),
                Dot::Future => {
                    if c.look.fine {
                        c.canvas.disc(x, y, cell * 0.06 + 0.4, c.soft_ink(0.18));
                    }
                }
            }
        }
    }
    let (x, w) = (words.x, words.w);
    let big = (words.h * 0.34).clamp(14.0, 72.0);
    c.line(
        &st.current.to_string(),
        (x, words.y(0.2)),
        big,
        w,
        0.0,
        c.text_ink(0.95),
    );
    let small = (words.h * 0.09).clamp(8.0, 16.0);
    let label = if st.current == 1 {
        "DAY STREAK"
    } else {
        "DAYS IN A ROW"
    };
    c.line(label, (x, words.y(0.45)), small, w, 0.0, c.accent_ink(0.9));
    let best = format!("Best {}  -  {} in all", st.best, st.total);
    c.line(&best, (x, words.y(0.58)), small, w, 0.0, c.soft_ink(0.85));
    let note = if st.today {
        c.cfg.text.clone()
    } else {
        "Not checked in today".to_string()
    };
    let h = words.h * 0.32;
    c.block(
        &note,
        (x, words.y(0.68), w, h),
        (small, 8.0),
        c.soft_ink(0.8),
    );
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

/// What is next (or now) in words above a timeline of the day with a glowing needle at now.
pub(crate) fn day_agenda(c: &mut Ctx<'_, '_>) {
    let text = agenda_text(c);
    let day = habit::local_day(c.time);
    let events = agenda::events_for_day(&text, day, c.time.utc_offset);
    let now = ((c.time.unix + i64::from(c.time.utc_offset)).rem_euclid(86_400) / 60) as u32;
    let (current, next) = agenda::now_and_next(&events, now);
    let (x, w) = (c.b.body[0], c.b.body_w());
    let small = (c.b.body_h() * 0.08).clamp(8.0, 15.0);
    let big = (c.b.body_h() * 0.17).clamp(10.0, 34.0);
    let (label, shown) = match (current, next) {
        (Some(e), _) => ("NOW", Some(e)),
        (None, Some(e)) => ("NEXT UP", Some(e)),
        (None, None) => ("TODAY", None),
    };
    c.line(label, (x, c.y(0.05)), small, w, 0.0, c.accent_ink(0.9));
    let headline = shown.map_or_else(
        || "Nothing more today".to_string(),
        |e| format!("{}  {}", hhmm(e.start), e.title),
    );
    c.line(&headline, (x, c.y(0.22)), big, w, 0.0, c.text_ink(0.95));
    if let (Some(_), Some(n)) = (current, next) {
        let then = format!("Then {}  {}", hhmm(n.start), n.title);
        c.line(&then, (x, c.y(0.38)), small, w, 0.0, c.soft_ink(0.85));
    } else if let Some(all) = events.iter().find(|e| e.all_day) {
        let all = format!("All day: {}", all.title);
        c.line(&all, (x, c.y(0.38)), small, w, 0.0, c.soft_ink(0.85));
    }
    timeline(c, &events, now);
}

/// The day's events as bars on a line, hour marks below and a needle at now.
fn timeline(c: &mut Ctx<'_, '_>, events: &[Event], now: u32) {
    let (start, end) = window(events, now);
    let span = (end - start).max(1) as f32;
    let (x0, w) = (c.b.body[0], c.b.body_w());
    let at = |m: u32| x0 + w * (m.clamp(start, end) - start) as f32 / span;
    let s = c.look.stroke;
    let line_y = c.y(0.64);
    let thick = (c.b.body_h() * 0.045).max(2.0);
    c.canvas
        .line((x0, line_y), (x0 + w, line_y), s, c.soft_ink(0.3));
    let mut lanes_end = [0u32; 2];
    for e in events
        .iter()
        .filter(|e| !e.all_day && e.end > start && e.start < end)
    {
        let lane = usize::from(lanes_end[0] > e.start);
        lanes_end[lane] = lanes_end[lane].max(e.end);
        let y = line_y - thick * 1.6 + thick * 3.2 * lane as f32;
        let (a, b) = (at(e.start), at(e.end));
        let alpha = if e.end <= now { 0.35 } else { 0.85 };
        let hw = ((b - a) * 0.5 - 1.0).max(1.0);
        c.canvas.rounded(
            (a + b) * 0.5,
            y,
            hw,
            thick * 0.5,
            thick * 0.5,
            c.accent_ink(alpha),
        );
    }
    let step = if span > 720.0 {
        180
    } else if span > 420.0 {
        120
    } else {
        60
    };
    let label = (c.b.body_h() * 0.075).clamp(8.0, 13.0);
    let mut m = start.div_ceil(step) * step;
    while m <= end {
        let x = at(m);
        c.canvas.line(
            (x, line_y + thick * 2.6),
            (x, line_y + thick * 3.4),
            s,
            c.soft_ink(0.5),
        );
        if c.look.fine {
            let text = format!("{:02}", m / 60 % 24);
            let room = w * step as f32 / span;
            let ink = c.soft_ink(0.75);
            c.line(&text, (x, c.y(0.93)), label, room * 0.8, 0.5, ink);
        }
        m += step;
    }
    if (start..=end).contains(&now) {
        let x = at(now);
        let ink = c.accent_ink(0.95).glow(0.45, 6.0);
        c.canvas.line(
            (x, line_y - thick * 3.2),
            (x, line_y + thick * 2.2),
            2.0 * s,
            ink,
        );
        c.canvas.disc(x, line_y - thick * 3.2, 2.5 * s, ink);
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

/// The cells of a tile grid in `b`'s body: `(cx, cy, half width, half height)`.
fn cells(b: &Boxes, cols: usize, rows: usize) -> Vec<(f32, f32, f32, f32)> {
    let gap = b.pad * 0.35;
    let cw = (b.body_w() - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = (b.body_h() - gap * (rows as f32 - 1.0)) / rows as f32;
    (0..rows * cols)
        .map(|i| {
            let (col, row) = (i % cols, i / cols);
            (
                b.body[0] + (cw + gap) * col as f32 + cw * 0.5,
                b.body[1] + (ch + gap) * row as f32 + ch * 0.5,
                cw * 0.5,
                ch * 0.5,
            )
        })
        .collect()
}

/// Six badges, three by two or two by three (always the second on a tall shape, where three
/// side by side leave no room for their words): a hairline outline each, a dot that lights
/// when the value wants attention, the label small and the value large.
pub(crate) fn status_tiles(c: &mut Ctx<'_, '_>) {
    let (cols, rows) = if c.cfg.mode_name() == "2x3" || c.tall() {
        (2, 3)
    } else {
        (3, 2)
    };
    let s = c.look.stroke;
    for (i, (cx, cy, hw, hh)) in cells(&c.b, cols, rows)
        .into_iter()
        .enumerate()
        .take(MAX_TILES)
    {
        let line = c.cfg.tile(i).unwrap_or("").to_string();
        let (label, value) = split_tile(&line);
        let loud = needs_eyes(value);
        let edge = c.accent_ink(if line.is_empty() { 0.12 } else { 0.32 });
        c.canvas.rounded_outline(cx, cy, hw, hh, 6.0, 1.2 * s, edge);
        if line.is_empty() {
            continue;
        }
        let inner = (hw * 2.0 - 16.0).max(8.0);
        let left = cx - hw + 8.0;
        let dot = (hh * 0.09).clamp(2.0, 5.0);
        let dot_ink = if loud {
            c.accent_ink(0.95).glow(0.5, 6.0)
        } else {
            c.soft_ink(0.45)
        };
        c.canvas.disc(left + dot, cy - hh * 0.5, dot, dot_ink);
        let small = (hh * 0.26).clamp(8.0, 15.0);
        let lx = left + dot * 2.0 + 4.0;
        let ink = c.soft_ink(0.85);
        c.line(
            label,
            (lx, cy - hh * 0.5),
            small,
            inner - dot * 2.0 - 4.0,
            0.0,
            ink,
        );
        let big = (hh * 0.5).clamp(9.0, 30.0);
        let ink = if loud {
            c.accent_ink(0.95)
        } else {
            c.text_ink(0.92)
        };
        c.line(value, (left, cy + hh * 0.25), big, inner, 0.0, ink);
    }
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
        let b = Boxes::of(448, 288);
        let grid = cells(&b, 3, 2);
        assert_eq!(grid.len(), 6);
        assert!(grid
            .iter()
            .all(|(cx, _, hw, _)| cx - hw >= b.body[0] - 1e-3 && cx + hw <= b.body[2] + 1e-3));
    }
}
