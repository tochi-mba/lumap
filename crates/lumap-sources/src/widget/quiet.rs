//! A widget with nothing to show yet: a quiet picture of what it is for on the wall, without a
//! word, and the sentence that says what to do about it for the inspector.
//!
//! Nobody in the room can act on "choose a folder", so no such sentence is ever drawn on a
//! wall; the person at the computer reads it beside the settings it is about.

use super::ctx::Ctx;
use super::{files, kinds};
use lumap_core::project::{WidgetConfig, WidgetKind};
use std::f32::consts::{PI, TAU};

/// Draws the quiet picture of the widget's kind: soft lines in the middle of the surface, a
/// little under half its short side, perfectly still.
pub(crate) fn picture(c: &mut Ctx<'_, '_>) {
    let body = c.body();
    let (x, y) = body.at(0.5, 0.5);
    // A tenth of the picture's side; everything below is in tenths.
    let u = body.w.min(body.h) * 0.05;
    let at = |a: f32, b: f32| (x + a * u, y + b * u);
    let wide = c.stroke(3.4);
    let ink = c.soft_ink(0.5);
    let lit = c.accent_ink(0.55);
    let g = &mut *c.canvas;
    match c.cfg.kind {
        WidgetKind::PhotoFrame => {
            g.rounded_outline(x, y, u * 5.0, u * 3.8, u * 0.7, wide, ink);
            g.ring(x - u * 2.4, y - u * 1.5, u * 0.8, wide, lit);
            for (a, b) in [
                (at(-4.0, 2.7), at(-1.2, -0.2)),
                (at(-1.2, -0.2), at(0.7, 1.7)),
                (at(0.7, 1.7), at(2.1, 0.4)),
                (at(2.1, 0.4), at(4.0, 2.4)),
            ] {
                g.line(a, b, wide, ink);
            }
        }
        WidgetKind::TodoList | WidgetKind::DayAgenda | WidgetKind::StatusTiles => {
            for (row, len) in [(-3.0, 4.6), (0.0, 3.4), (3.0, 4.0)] {
                let (bx, by) = at(-3.7, row);
                g.rounded_outline(bx, by, u, u, u * 0.3, wide, lit);
                g.line(at(-1.4, row), at(-1.4 + len, row), wide, ink);
            }
        }
        WidgetKind::MessageBoard => {
            g.rounded_outline(x, y - u * 0.6, u * 4.8, u * 3.2, u * 1.4, wide, ink);
            g.line(at(-1.8, 2.7), at(-2.6, 4.4), wide, ink);
            g.line(at(-2.6, 4.4), at(0.0, 2.7), wide, ink);
            for k in [-1.8, 0.0, 1.8] {
                g.disc(x + k * u, y - u * 0.6, u * 0.36, lit);
            }
        }
        WidgetKind::WeatherLocal => {
            let (sx, sy) = at(1.7, -1.8);
            g.arc(sx, sy, u * 1.7, wide, PI * 0.95, PI * 1.35, lit);
            for k in 0..5 {
                let a = PI * (1.0 + 0.25 * k as f32);
                let from = (sx + a.cos() * u * 2.5, sy + a.sin() * u * 2.5);
                let to = (sx + a.cos() * u * 3.3, sy + a.sin() * u * 3.3);
                g.line(from, to, wide, lit);
            }
            let (left, top) = at(-2.6, 1.8);
            g.arc(left, top, u * 1.7, wide, PI * 0.5, PI * 0.92, ink);
            let (mx, my) = at(-0.4, 0.6);
            g.arc(mx, my, u * 2.0, wide, PI * 1.08, PI * 0.75, ink);
            let (rx, ry) = at(2.4, 1.9);
            g.arc(rx, ry, u * 1.6, wide, PI * 1.4, PI * 1.1, ink);
            g.line(at(-2.6, 3.5), at(2.4, 3.5), wide, ink);
        }
        WidgetKind::QuoteOfDay => {
            for k in [-2.2, 2.2] {
                g.disc(x + k * u, y + u * 0.8, u * 1.3, ink);
                let from = (x + (k + 0.1) * u, y + u * 0.8);
                g.arc(from.0, from.1, u * 1.35, wide * 1.6, PI, PI * 0.42, ink);
                g.line(
                    (x + (k - 0.9) * u, y - u * 0.4),
                    (x + (k + 0.5) * u, y - u * 2.2),
                    wide * 1.6,
                    ink,
                );
            }
        }
        WidgetKind::KineticType | WidgetKind::AudioScope => {
            g.disc(x - u * 2.2, y + u * 2.8, u * 1.2, lit);
            g.disc(x + u * 2.4, y + u * 2.0, u * 1.2, lit);
            g.line(at(-1.1, 2.7), at(-1.1, -3.0), wide, ink);
            g.line(at(3.5, 1.9), at(3.5, -3.8), wide, ink);
            g.line(at(-1.1, -3.0), at(3.5, -3.8), wide * 2.0, ink);
        }
        _ => {
            // A clock face at rest.
            g.ring(x, y, u * 4.4, wide, ink);
            g.line((x, y), at(0.0, -2.8), wide, lit);
            g.line((x, y), at(1.9, 0.0), wide, lit);
            for k in 0..4 {
                let a = TAU * k as f32 / 4.0;
                g.disc(x + a.cos() * u * 3.6, y + a.sin() * u * 3.6, u * 0.2, ink);
            }
        }
    }
}

/// What the person at the computer can do for a widget that has nothing to show on the wall, or
/// `None` for one that shows something. For the inspector; the wall shows a quiet picture.
#[must_use]
pub fn advice(cfg: &WidgetConfig) -> Option<String> {
    let no_text = cfg.text.trim().is_empty();
    let no_path = cfg.path.trim().is_empty();
    let said = match cfg.kind {
        WidgetKind::PhotoFrame if no_path => "Choose a folder of photos to show.",
        WidgetKind::PhotoFrame if files::photo_paths(&cfg.path).is_empty() => {
            "There are no photos in this folder yet."
        }
        WidgetKind::TodoList if no_path && super::words::todo_ordered(&cfg.text, 1).total == 0 => {
            "Type what there is to do, one thing on each line, or choose a text file."
        }
        WidgetKind::TodoList
            if !no_path
                && files::todo_text(&cfg.path)
                    .is_some_and(|t| super::words::todo_ordered(&t, 1).total == 0) =>
        {
            "This file is empty."
        }
        WidgetKind::DayAgenda if no_text && no_path => {
            "Type the day, one line for each event, like 09:00-10:00 Breakfast, or choose a \
             calendar file."
        }
        WidgetKind::DayAgenda
            if !no_path && files::text_file(&cfg.path).is_some_and(|t| t.trim().is_empty()) =>
        {
            "This file is empty."
        }
        WidgetKind::MessageBoard if no_text => "Type a note, or send one from the phone remote.",
        WidgetKind::QuoteOfDay if no_text => "Type a quote on each line. Each day shows one.",
        WidgetKind::StatusTiles if no_text => "Type a line for each badge, like Desk lamp: On.",
        WidgetKind::KineticType if no_text && no_path => {
            "Choose a lyrics file, or type the lyrics with the time before each line."
        }
        WidgetKind::KineticType
            if !no_path && files::text_file(&cfg.path).is_some_and(|t| t.trim().is_empty()) =>
        {
            "This file is empty."
        }
        WidgetKind::Countdown if kinds::countdown(&cfg.target_date, 0, 0).is_none() => {
            "This is not a date. Write it as year, month and day, like 2027-06-19, or write New \
             Year."
        }
        WidgetKind::HabitGrid if cfg.checkins.is_empty() => {
            "Check in today to start the count. Until then only the dots are shown."
        }
        // While it fetches, the wall itself says what the weather waits for (and the inspector's
        // weather panel why a fetch failed); only a missing place is said here.
        WidgetKind::WeatherLocal if cfg.allow_internet && cfg.place.trim().is_empty() => {
            "Type the place the weather is for."
        }
        WidgetKind::WeatherLocal if cfg.allow_internet => return None,
        WidgetKind::WeatherLocal if no_text => {
            "No weather yet. Tick Allow internet fetch, or type today's weather below."
        }
        _ => return None,
    };
    Some(said.to_string())
}

/// The letters of the widget's title and words that lumap's font does not have, each once. They
/// are left out on the wall; the inspector says which.
#[must_use]
pub fn letters_left_out(cfg: &WidgetConfig) -> Vec<char> {
    let mut words = format!("{}\n{}", cfg.title, cfg.text);
    let read = match cfg.kind {
        WidgetKind::TodoList => files::todo_text(&cfg.path),
        WidgetKind::DayAgenda | WidgetKind::KineticType => files::text_file(&cfg.path),
        _ => None,
    };
    if let Some(read) = read {
        words = format!("{}\n{read}", cfg.title);
    }
    crate::banner::font()
        .map(|font| crate::status::canvas::missing_letters(&font, &words))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_widget_with_nothing_to_show_says_so_beside_its_settings() {
        for kind in [
            WidgetKind::PhotoFrame,
            WidgetKind::TodoList,
            WidgetKind::DayAgenda,
            WidgetKind::MessageBoard,
            WidgetKind::StatusTiles,
            WidgetKind::KineticType,
            WidgetKind::HabitGrid,
            WidgetKind::WeatherLocal,
        ] {
            let said = advice(&WidgetConfig::preset(kind)).unwrap_or_default();
            assert!(said.ends_with('.'), "{kind:?}: {said}");
        }
        for kind in [
            WidgetKind::TimerPomodoro,
            WidgetKind::Countdown,
            WidgetKind::QuoteOfDay,
            WidgetKind::MoonSun,
        ] {
            assert_eq!(advice(&WidgetConfig::preset(kind)), None, "{kind:?}");
        }
        let mut late = WidgetConfig::preset(WidgetKind::Countdown);
        late.target_date = "next week".into();
        assert!(advice(&late).is_some_and(|s| s.contains("not a date")));
    }

    #[test]
    fn empty_words_widgets_give_exact_inspector_truth() {
        let mut wx = WidgetConfig::preset(WidgetKind::WeatherLocal);
        wx.text.clear();
        wx.allow_internet = false;
        assert_eq!(
            advice(&wx).as_deref(),
            Some("No weather yet. Tick Allow internet fetch, or type today's weather below.")
        );

        let mut quote = WidgetConfig::preset(WidgetKind::QuoteOfDay);
        quote.text = "  \n\t ".into();
        assert_eq!(
            advice(&quote).as_deref(),
            Some("Type a quote on each line. Each day shows one.")
        );

        let mut note = WidgetConfig::preset(WidgetKind::MessageBoard);
        note.text = "  \n ".into();
        assert_eq!(
            advice(&note).as_deref(),
            Some("Type a note, or send one from the phone remote.")
        );

        let mut todo = WidgetConfig::preset(WidgetKind::TodoList);
        todo.text = "[ ]\n[x]\n  ".into();
        assert_eq!(
            advice(&todo).as_deref(),
            Some("Type what there is to do, one thing on each line, or choose a text file.")
        );
    }

    #[test]
    fn letters_the_font_lacks_are_named_once() {
        let mut cfg = WidgetConfig::preset(WidgetKind::MessageBoard);
        cfg.text = "Hi \u{4f60}\u{597d}, \u{4f60}!".into();
        assert_eq!(letters_left_out(&cfg), vec!['\u{4f60}', '\u{597d}']);
        cfg.text = "Hi!".into();
        assert!(letters_left_out(&cfg).is_empty());
    }
}
