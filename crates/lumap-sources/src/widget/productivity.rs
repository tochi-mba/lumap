//! Drawing the Habit grid, the Day agenda and the Status tiles.

use super::agenda::{self, hhmm, Event};
use super::ctx::{faded, Ctx, GAP, LEAST, MAIN, SECOND, SMALL};
use super::habit::{self, Dot};
use super::layout::{self, Area, Arrangement};
use super::motion::{ease_out, mark_of};
use super::{files, quiet};
use crate::status::canvas::Ink;
use lumap_core::project::MAX_TILES;
use std::hash::Hash;

/// Seconds a changed line, value or alert shape takes to fade smoothly on the wall.
const WALL_FADE: f64 = 1.0;

/// Draws `text` on one line, shrunk from `sizes.0` down to `sizes.1` and trimmed with `...`,
/// centred vertically in `area`. Respects `area.h` and never wraps past one line.
fn draw_line(c: &mut Ctx<'_, '_>, text: &str, area: Area, sizes: (f32, f32), align: f32, ink: Ink) {
    let Some(font) = c.font else { return };
    let measure = layout::measure_with(font, 0.01);
    let min_size = sizes.1.min(sizes.0).max(1.0);
    let max_size = sizes.0.min(area.h / 1.05).max(min_size);
    let (size, fitted) = layout::fit_line(&measure, text, area.w, max_size, min_size);
    let (x, y) = area.at(align, 0.5);
    c.canvas.text(&fitted, (x, y), size, align, 0.01, ink);
}

/// Single-line words that fade smoothly over [`WALL_FADE`] seconds when changed, without a jump.
fn line_fade(
    c: &mut Ctx<'_, '_>,
    key: impl Hash,
    text: &str,
    area: Area,
    sizes: (f32, f32),
    align: f32,
    ink: Ink,
) {
    let mut into = 1.0;
    if let Some((before, x)) = c.motion.swapped(mark_of(&(0, key)), text, WALL_FADE) {
        into = ease_out(x);
        draw_line(c, &before, area, sizes, align, faded(ink, 1.0 - into));
    }
    draw_line(c, text, area, sizes, align, faded(ink, into));
}

/// `target`, reached smoothly over [`WALL_FADE`] seconds each time it changes.
fn eased_fade(c: &mut Ctx<'_, '_>, key: impl Hash, target: f32) -> f32 {
    c.motion.eased(mark_of(&(2, key)), target, WALL_FADE)
}

/// Draws a steady diamond outline centred at `(cx, cy)` (the alert shape: no flash, no fill).
fn alert_diamond(c: &mut Ctx<'_, '_>, (cx, cy): (f32, f32), r: f32, width: f32, ink: Ink) {
    let top = (cx, cy - r);
    let right = (cx + r, cy);
    let bottom = (cx, cy + r);
    let left = (cx - r, cy);
    c.canvas.line(top, right, width, ink);
    c.canvas.line(right, bottom, width, ink);
    c.canvas.line(bottom, left, width, ink);
    c.canvas.line(left, top, width, ink);
}

/// Draws the badge state shape at `center`: a quiet ring when calm, or a steady diamond outline
/// when the value needs eyes. Never flashes and never draws a filled panel.
fn tile_mark(c: &mut Ctx<'_, '_>, center: (f32, f32), r: f32, wants: f32) {
    let wide = c.stroke(1.8);
    if wants < 1.0 {
        let calm = c.soft_ink(0.55 * (1.0 - wants));
        c.canvas.ring(center.0, center.1, r * 0.8, wide, calm);
    }
    if wants > 0.0 {
        let alert = c.accent_ink(0.95 * wants).glow(0.35, 6.0);
        alert_diamond(c, center, r * 1.15, wide * 1.15, alert);
    }
}

/// Twelve weeks of dots, and the streak in words beside or under them once there is one day.
pub(crate) fn habit_grid(c: &mut Ctx<'_, '_>) {
    let today = habit::local_day(c.time);
    let days = habit::days(&c.cfg.checkins);
    let grid = habit::grid(&days, today);
    let st = habit::streaks(&days, today);
    let body = c.body();
    let weeks = habit::WEEKS as f32;
    let note = c.cfg.text.trim().to_string();
    let has_words = st.total > 0 || !note.is_empty();
    let (dots, words, align) = match (has_words, c.arrangement()) {
        (false, _) => (body, body, 0.5),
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
        if !note.is_empty() {
            let ink = c.soft_ink(0.95);
            line_fade(c, "note", &note, words, (SECOND, LEAST), align, ink);
        }
        return;
    }
    let (count, under) = words.split_down(0.5, 4.0);
    let ink = c.text_ink(0.96);
    let figure = st.current.to_string();
    c.value("streak", &figure, count, MAIN * 1.1, align, ink);
    let share = if note.is_empty() { 1.0 } else { 0.55 };
    let (label, rest) = under.split_down(share, 2.0);
    let ink = c.accent_ink(0.95);
    let said = if st.current == 1 {
        "day"
    } else {
        "days in a row"
    };
    line_fade(c, "label", said, label, (SECOND, LEAST), align, ink);
    if !note.is_empty() {
        let ink = c.soft_ink(0.95);
        line_fade(c, "note", &note, rest, (SMALL, LEAST), align, ink);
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
    line_fade(c, "when", &when, top, (SECOND, LEAST), 0.0, ink);
    let (main, under) = rest.split_down(if then.is_empty() { 1.0 } else { 0.68 }, 2.0);
    let ink = c.text_ink(0.96);
    line_fade(c, "title", title, main, (76.0, LEAST), 0.0, ink);
    if !then.is_empty() {
        let ink = c.soft_ink(0.95);
        line_fade(c, "then", &then, under, (SMALL, LEAST), 0.0, ink);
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
        let alpha = eased_fade(
            c,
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
/// usual shape, in a row on a strip and one under another on a door. A hairline outline each (no
/// filled panel), a quiet ring when calm or a steady diamond outline when the value wants
/// attention, the label small and the value large.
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
    let wants = eased_fade(c, ("loud", i), if loud { 1.0 } else { 0.0 });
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
    let r = 5.0;
    let marker_w = r * 2.0 + 8.0;
    if label.is_empty() {
        let mark_at = (inner.x + r, inner.at(0.0, 0.5).1);
        tile_mark(c, mark_at, r, wants);
        let value_area = Area {
            x: inner.x + marker_w,
            w: (inner.w - marker_w).max(8.0),
            ..inner
        };
        line_fade(
            c,
            ("value", i),
            value,
            value_area,
            (SECOND * 1.4, LEAST),
            0.0,
            ink,
        );
        return;
    }
    let (top, under) = inner.split_down(0.42, 0.0);
    line_fade(
        c,
        ("value", i),
        value,
        under,
        (SECOND * 1.6, LEAST),
        0.0,
        ink,
    );
    let mark_at = (top.x + r, top.at(0.0, 0.5).1);
    tile_mark(c, mark_at, r, wants);
    let name = Area {
        x: top.x + marker_w,
        w: (top.w - marker_w).max(8.0),
        ..top
    };
    let ink = c.soft_ink(0.95);
    line_fade(c, ("label", i), label, name, (SMALL, LEAST), 0.0, ink);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::motion::Motion;
    use super::super::stage::Stage;
    use super::super::{
        compose, peak_of, render_widget_frame, Around, WidgetLive, WidgetSource, WidgetTime,
    };
    use super::*;
    use crate::timepiece::FixedClock;
    use crate::FrameSource;
    use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind};
    use std::sync::Arc;

    fn held(cfg: WidgetConfig) -> WidgetSource {
        WidgetSource::with_clock(cfg, Box::new(FixedClock(36_000.0)))
    }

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

    #[test]
    fn empty_status_tiles_habit_and_agenda_invent_no_words() {
        let font = crate::banner::font();
        let time = WidgetTime::sample();
        let tile_preset = WidgetConfig::preset(WidgetKind::StatusTiles);
        assert!(
            tile_preset.text.is_empty(),
            "new StatusTiles preset must not contain example door state"
        );
        for kind in [
            WidgetKind::StatusTiles,
            WidgetKind::DayAgenda,
            WidgetKind::HabitGrid,
        ] {
            let cfg = WidgetConfig::preset(kind);
            let with_font = render_widget_frame(&cfg, 448, 288, &time, None, font.as_ref());
            let shapes_only = render_widget_frame(&cfg, 448, 288, &time, None, None);
            assert_eq!(
                with_font.rgba, shapes_only.rgba,
                "{kind:?} invented text when empty"
            );
        }
    }

    #[test]
    fn alert_tile_draws_a_distinct_shape_without_flashing_or_filled_panel() {
        let time = WidgetTime::sample();
        for (calm_text, alert_text) in [("Door: Locked", "Door: Open"), ("Locked", "Open")] {
            let mut calm = WidgetConfig::preset(WidgetKind::StatusTiles);
            calm.text = calm_text.into();
            let mut alert = WidgetConfig::preset(WidgetKind::StatusTiles);
            alert.text = alert_text.into();
            // Render without a font so only geometry/shapes are compared.
            let calm_frame = render_widget_frame(&calm, 448, 288, &time, None, None);
            let alert_frame = render_widget_frame(&alert, 448, 288, &time, None, None);
            assert_ne!(
                calm_frame.rgba, alert_frame.rgba,
                "alert tile ({alert_text}) must differ in shape from calm ({calm_text})"
            );
        }
        // Alert tile stays completely steady (no blinking or flashing) and has no filled panel.
        let mut alert = WidgetConfig::preset(WidgetKind::StatusTiles);
        alert.text = "Door: Open".into();
        let no_font_frame = render_widget_frame(&alert, 448, 288, &time, None, None);
        let mid_alpha = no_font_frame.rgba[((144 * 448 + 224) * 4 + 3) as usize];
        assert_eq!(
            mid_alpha, 0,
            "interior of alert tile must stay dark (no filled panel)"
        );
        let mut src = held(alert);
        let first = src.frame(1.0).unwrap();
        for t in [1.3, 1.6, 2.0, 3.5, 5.0] {
            let next = src.frame(t).unwrap();
            assert!(
                Arc::ptr_eq(&first, &next),
                "alert tile must not flash or redraw at t={t}"
            );
        }
    }

    #[test]
    fn status_tiles_and_agenda_fade_over_one_second_and_then_rest() {
        let mut tiles = WidgetConfig::preset(WidgetKind::StatusTiles);
        tiles.text = "Door: Locked".into();
        let mut src = held(tiles.clone());
        let before = src.frame(1.0).unwrap();
        assert!(Arc::ptr_eq(&before, &src.frame(1.8).unwrap()));

        tiles.text = "Door: Open".into();
        src.configure(&SourceKind::Widget(tiles));
        let start = src.frame(2.0).unwrap();
        let mid = src.frame(2.5).unwrap();
        let late = src.frame(2.7).unwrap();
        let settled = src.frame(3.2).unwrap();
        assert!(!Arc::ptr_eq(&start, &mid), "fading halfway through 1 s");
        assert!(
            !Arc::ptr_eq(&late, &settled),
            "still fading at 0.7 s (past old 0.4 s fade)"
        );
        assert!(
            Arc::ptr_eq(&settled, &src.frame(5.0).unwrap()),
            "rests cleanly once the 1 s fade completes"
        );

        let mut agenda_cfg = WidgetConfig::preset(WidgetKind::DayAgenda);
        agenda_cfg.text = "11:00-13:00 Studio".into();
        let mut agenda_src = held(agenda_cfg.clone());
        let _ = agenda_src.frame(1.0).unwrap();
        agenda_cfg.text = "11:00-13:00 Rehearsal".into();
        agenda_src.configure(&SourceKind::Widget(agenda_cfg));
        let a_start = agenda_src.frame(2.0).unwrap();
        let a_late = agenda_src.frame(2.7).unwrap();
        let a_settled = agenda_src.frame(3.2).unwrap();
        assert!(!Arc::ptr_eq(&a_start, &a_late));
        assert!(!Arc::ptr_eq(&a_late, &a_settled));
        assert!(Arc::ptr_eq(&a_settled, &agenda_src.frame(5.0).unwrap()));
    }

    #[test]
    fn habit_agenda_and_tiles_stay_at_most_three_lines_above_the_size_floor() {
        let font = crate::banner::font();
        let time = WidgetTime::sample();
        let live = WidgetLive::default();
        let around = Around {
            time: &time,
            light: None,
            font: font.as_ref(),
            live: &live,
        };
        let long = "An extraordinarily long description that must stay on a single line ".repeat(4);
        let floor = 288_f32 * 0.06 - 0.05;

        let mut habit_cfg = WidgetConfig::preset(WidgetKind::HabitGrid);
        habit_cfg.checkins = vec!["2026-06-08".into(), "2026-06-09".into()];
        habit_cfg.text = long.clone();
        let habit_scene = compose(&habit_cfg, (448, 288), &around, &mut Motion::default());
        let habit_items = habit_scene.text_sizes();
        let non_digit_lines = habit_items
            .iter()
            .filter(|(s, _)| !(s.len() == 1 && s.chars().all(|c| c.is_ascii_digit())))
            .count();
        assert!(
            non_digit_lines <= 2,
            "habit non-digit lines: {habit_items:?}"
        );
        for (text, size) in &habit_items {
            assert!(
                *size >= floor,
                "habit drew {text:?} at {size:.2}px < {floor:.2}px"
            );
        }

        let mut agenda_cfg = WidgetConfig::preset(WidgetKind::DayAgenda);
        agenda_cfg.text = format!("20:00-22:00 {long}\n22:00-23:00 {long}");
        let agenda_scene = compose(&agenda_cfg, (448, 288), &around, &mut Motion::default());
        let agenda_items = agenda_scene.text_sizes();
        let prose_lines = agenda_items
            .iter()
            .filter(|(s, _)| !(s.len() == 2 && s.chars().all(|c| c.is_ascii_digit())))
            .count();
        assert!(prose_lines <= 3, "agenda prose lines: {agenda_items:?}");
        for (text, size) in &agenda_items {
            assert!(
                *size >= floor,
                "agenda drew {text:?} at {size:.2}px < {floor:.2}px"
            );
        }

        let mut tiles_cfg = WidgetConfig::preset(WidgetKind::StatusTiles);
        tiles_cfg.text = format!("{long}: {long}");
        let tiles_scene = compose(&tiles_cfg, (448, 288), &around, &mut Motion::default());
        let tiles_items = tiles_scene.text_sizes();
        assert!(tiles_items.len() <= 2, "tile lines: {tiles_items:?}");
        for (text, size) in &tiles_items {
            assert!(
                *size >= floor,
                "tile drew {text:?} at {size:.2}px < {floor:.2}px"
            );
        }
    }

    #[test]
    fn idle_productivity_widgets_reuse_cached_frame_with_zero_tile_repaints() {
        let font = crate::banner::font();
        let time = WidgetTime::sample();
        let live = WidgetLive::default();
        let around = Around {
            time: &time,
            light: None,
            font: font.as_ref(),
            live: &live,
        };
        let mut habit_cfg = WidgetConfig::preset(WidgetKind::HabitGrid);
        habit_cfg.checkins = vec!["2026-06-09".into()];
        let mut agenda_cfg = WidgetConfig::preset(WidgetKind::DayAgenda);
        agenda_cfg.text = "20:00-22:00 Studio".into();
        let mut tiles_cfg = WidgetConfig::preset(WidgetKind::StatusTiles);
        tiles_cfg.text = "Door: Open\nLamp: Off".into();

        for cfg in [habit_cfg, agenda_cfg, tiles_cfg] {
            let mut stage = Stage::default();
            let mut motion = Motion::default();
            let s1 = compose(&cfg, (448, 288), &around, &mut motion);
            let f1 = stage.paint(s1, (448, 288), font.as_ref(), peak_of(&cfg), (0, 0));
            assert!(stage.painted() > 0);
            let s2 = compose(&cfg, (448, 288), &around, &mut motion);
            let f2 = stage.paint(s2, (448, 288), font.as_ref(), peak_of(&cfg), (0, 0));
            assert_eq!(stage.painted(), 0, "{:?} repainted while idle", cfg.kind);
            assert!(
                Arc::ptr_eq(&f1, &f2),
                "{:?} did not reuse Arc frame",
                cfg.kind
            );
        }
    }
}
