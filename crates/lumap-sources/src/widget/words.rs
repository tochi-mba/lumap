//! The widgets that are mostly words: the quote of the day, the to-do list, the message board
//! and the typed weather.
//!
//! Guests read the wall, so a widget here with nothing true to say draws nothing below its
//! title: no made-up words, no instruction and no error. Those belong at the computer.

use super::draw::Ctx;
use super::{files, kinds};
use lumap_core::project::{WidgetConfig, WidgetKind};

/// The most rows a to-do list is drawn in, so each can be read across a room.
const TODO_ROWS: usize = 6;
/// The least height of a to-do row: the smallest type (9 pixels) and room between the lines.
const TODO_ROW: f32 = 15.0;

/// Today's quote, as large as it fits, by an accent bar; a `" -- "` in it starts the name of
/// who said it. With no quotes, nothing.
pub(crate) fn quote(c: &mut Ctx<'_, '_>) {
    let Some(q) = kinds::quote_for_day(&c.cfg.text, c.time.unix, c.time.utc_offset) else {
        return;
    };
    let (words, who) = match q.split_once(" -- ") {
        Some((w, who)) => (w.trim().to_string(), Some(who.trim().to_string())),
        None => (q, None),
    };
    let s = c.look.stroke;
    let bar_x = c.b.body[0] + 2.0;
    c.canvas.line(
        (bar_x, c.y(0.08)),
        (bar_x, c.y(0.92)),
        3.0 * s,
        c.accent_ink(0.85),
    );
    let x = c.b.body[0] + c.b.pad * 0.9;
    let w = c.b.body[2] - x;
    let h = c.b.body_h() * if who.is_some() { 0.78 } else { 1.0 };
    let big = (c.b.body_h() * 0.24).clamp(10.0, 48.0);
    c.block(&words, (x, c.b.body[1], w, h), (big, 9.0), c.text_ink(0.95));
    if let Some(who) = who {
        let size = (c.b.body_h() * 0.09).clamp(8.0, 16.0);
        let line = format!("- {who}");
        c.line(&line, (x, c.y(0.9)), size, w, 0.0, c.soft_ink(0.85));
    }
}

/// The words of a to-do list: its file's, else those typed. A list whose file cannot be read
/// (or has not been yet) does not show the sample every new list starts with, which nobody wrote.
fn todo_words(cfg: &WidgetConfig) -> String {
    if let Some(file) = files::todo_text(&cfg.path) {
        return file;
    }
    // The list a new one starts with, and what a show file with no `text` in it is given.
    let samples = [
        WidgetConfig::preset(WidgetKind::TodoList).text,
        WidgetConfig::default().text,
    ];
    if !cfg.path.trim().is_empty() && samples.contains(&cfg.text) {
        return String::new();
    }
    cfg.text.clone()
}

/// What of a to-do text is drawn in `room` rows: the open items first and then the done ones,
/// each in the order they were written, and when not all fit, the words for the last row that
/// say how many are left out.
fn todo_rows(text: &str, room: usize) -> (Vec<(bool, String)>, Option<String>) {
    // Line by line, because `todo_items` keeps only the first eight items of what it is given.
    let (done, mut items): (Vec<_>, Vec<_>) = text
        .lines()
        .flat_map(kinds::todo_items)
        .partition(|(done, _)| *done);
    let open = items.len();
    items.extend(done);
    if items.len() <= room {
        return (items, None);
    }
    let shown = room.saturating_sub(1);
    let more = match open.saturating_sub(shown) {
        0 => format!("+{} more done", items.len() - shown),
        left => format!("+{left} more to do"),
    };
    items.truncate(shown);
    (items, Some(more))
}

/// The to-do items with a box each, ticked and struck through when done; what is still to do
/// comes first. With no items, nothing.
pub(crate) fn todo(c: &mut Ctx<'_, '_>) {
    let room = ((c.b.body_h() / TODO_ROW).floor() as usize).clamp(2, TODO_ROWS);
    let (items, more) = todo_rows(&todo_words(c.cfg), room);
    if items.is_empty() {
        return;
    }
    let rows = (items.len() + usize::from(more.is_some())).clamp(room.min(3), room);
    let row_h = c.b.body_h() / rows as f32;
    let size = (row_h * 0.5).clamp(9.0, 26.0);
    let s = c.look.stroke;
    for (i, (done, label)) in items.iter().enumerate() {
        let y = c.b.body[1] + row_h * (i as f32 + 0.5);
        let half = size * 0.36;
        let bx = c.b.body[0] + half + 1.0;
        let box_ink = if *done {
            c.soft_ink(0.6)
        } else {
            c.accent_ink(0.85)
        };
        c.canvas
            .rounded_outline(bx, y, half, half, 2.0, 1.5 * s, box_ink);
        if *done {
            let tick = c.accent_ink(0.9);
            let mid = (bx - half * 0.1, y + half * 0.5);
            c.canvas.line((bx - half * 0.55, y), mid, 1.8 * s, tick);
            c.canvas
                .line(mid, (bx + half * 0.65, y - half * 0.6), 1.8 * s, tick);
        }
        let x = bx + half + size * 0.5;
        let w = (c.b.body[2] - x).max(8.0);
        let ink = if *done {
            c.soft_ink(0.55)
        } else {
            c.text_ink(0.92)
        };
        let drawn = c.line(label, (x, y), size, w, 0.0, ink);
        if *done && c.look.fine && drawn > 0.0 {
            c.canvas
                .line((x, y), (x + drawn, y), 1.2 * s, c.soft_ink(0.5));
        }
    }
    if let Some(more) = more {
        // Under the words, not the boxes.
        let x = c.b.body[0] + size * 1.22 + 1.0;
        let y = c.b.body[1] + row_h * (items.len() as f32 + 0.5);
        let w = (c.b.body[2] - x).max(8.0);
        c.line(&more, (x, y), size, w, 0.0, c.soft_ink(0.8));
    }
}

/// A note sent from the phone remote (or typed), as large as it fits. With no note, nothing.
pub(crate) fn message(c: &mut Ctx<'_, '_>) {
    let note = c.cfg.text.trim();
    if note.is_empty() {
        return;
    }
    let big = (c.b.body_h() * 0.30).clamp(10.0, 56.0);
    let area = (c.b.body[0], c.b.body[1], c.b.body_w(), c.b.body_h());
    c.block(note, area, (big, 9.0), c.text_ink(0.95));
}

/// The weather a user typed: the temperature large, the sky beside it, and the hourly
/// temperatures as bars. A fetched forecast comes in the same words, and always starts with a
/// temperature (or `--` when it could not be had): until one has come, nothing.
pub(crate) fn weather(c: &mut Ctx<'_, '_>) {
    let wx = kinds::weather(&c.cfg.text);
    if c.cfg.allow_internet && wx.temp.is_none() {
        return;
    }
    let top_share = if wx.hourly.is_empty() { 1.0 } else { 0.55 };
    let top_h = c.b.body_h() * top_share;
    let mid = c.b.body[1] + top_h * 0.5;
    let mut x = c.b.body[0];
    if let Some(temp) = wx.temp.as_ref() {
        let big = (top_h * 0.62).clamp(14.0, 72.0);
        let ink = c.text_ink(0.95);
        let drawn = c.line(temp, (x, mid), big, c.b.body_w() * 0.5, 0.0, ink);
        x += drawn + c.b.pad;
    }
    if !wx.sky.is_empty() {
        let w = (c.b.body[2] - x).max(8.0);
        let size = (top_h * 0.24).clamp(9.0, 24.0);
        let sky = wx.sky.clone();
        c.block(
            &sky,
            (x, c.b.body[1], w, top_h),
            (size, 8.0),
            c.soft_ink(0.9),
        );
    }
    if wx.hourly.is_empty() {
        return;
    }
    let n = wx.hourly.len();
    let lo = wx.hourly.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = wx.hourly.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (hi - lo).max(1e-3);
    let bars_top = c.y(0.62);
    let label = (c.b.body_h() * 0.08).clamp(8.0, 14.0);
    let floor = c.b.body[3] - if c.look.fine { label * 1.4 } else { 0.0 };
    let tall = (floor - bars_top).max(4.0);
    let slot = c.b.body_w() / n as f32;
    for (i, v) in wx.hourly.iter().enumerate() {
        let bx = c.b.body[0] + slot * (i as f32 + 0.5);
        let bh = tall * (0.25 + 0.75 * (v - lo) / span);
        let hw = (slot * 0.22).max(1.5);
        c.canvas.rounded(
            bx,
            floor - bh * 0.5,
            hw,
            bh * 0.5,
            hw.min(4.0),
            c.accent_ink(0.82),
        );
        if c.look.fine {
            let text = format!("{v:.0}");
            let ink = c.soft_ink(0.8);
            c.line(
                &text,
                (bx, c.b.body[3] - label * 0.5),
                label,
                slot * 0.9,
                0.5,
                ink,
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::age::LocalTime;
    use super::super::forecasts::Forecasts;
    use super::super::weather::{Fetcher, WeatherFeed};
    use super::super::{render_widget_frame, Boxes, WidgetSource, WidgetTime, WIDGET_SIZE};
    use super::*;
    use crate::{AudioPulse, Frame, FrameSource};
    use lumap_core::project::WidgetStyle;
    use std::sync::Arc;
    use std::time::Duration;

    fn widget(kind: WidgetKind, text: &str) -> WidgetConfig {
        WidgetConfig {
            text: text.into(),
            style: WidgetStyle::Minimal,
            ..WidgetConfig::preset(kind)
        }
    }

    fn draw(cfg: &WidgetConfig, (w, h): (u32, u32)) -> Frame {
        let font = crate::banner::font();
        assert!(font.is_some(), "the font is built in");
        render_widget_frame(cfg, w, h, &WidgetTime::sample(), None, font.as_ref())
    }

    fn light(f: &Frame, x: u32, y: u32) -> u8 {
        f.rgba[((y * f.width + x) * 4 + 3) as usize]
    }

    /// Pixels with any light below the title.
    fn body_lit(f: &Frame) -> usize {
        let top = Boxes::of(f.width, f.height).body[1] as u32;
        (top..f.height)
            .flat_map(|y| (0..f.width).map(move |x| (x, y)))
            .filter(|&(x, y)| light(f, x, y) > 0)
            .count()
    }

    /// Forty things, the first six of them done.
    fn forty() -> String {
        (1..=40)
            .map(|i| format!("[{}] Task {i}", if i <= 6 { 'x' } else { ' ' }))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn labels(items: &[(bool, String)]) -> Vec<&str> {
        items.iter().map(|(_, label)| label.as_str()).collect()
    }

    #[test]
    fn a_long_list_shows_what_is_still_to_do_and_counts_the_rest() {
        let (items, more) = todo_rows(&forty(), 6);
        assert_eq!(
            labels(&items),
            ["Task 7", "Task 8", "Task 9", "Task 10", "Task 11"]
        );
        assert!(items.iter().all(|(done, _)| !done));
        // 34 open, five of them shown.
        assert_eq!(more.as_deref(), Some("+29 more to do"));
        // One more open item changes the count and nothing else, so on the wall a different
        // picture is the count drawn; a longer name for an item left out changes nothing.
        let long = draw(&widget(WidgetKind::TodoList, &forty()), WIDGET_SIZE);
        let more = format!("{}\nTask 41", forty());
        let more = draw(&widget(WidgetKind::TodoList, &more), WIDGET_SIZE);
        assert!(long != more, "the count is drawn");
        let renamed = forty().replace("Task 40", "Another name for it");
        let renamed = draw(&widget(WidgetKind::TodoList, &renamed), WIDGET_SIZE);
        assert!(long == renamed, "what is left out is only counted");
    }

    #[test]
    fn a_short_list_keeps_its_order_with_the_done_ones_last() {
        let (items, more) = todo_rows("[x] a\n[ ] b\n\n[X] c\n- d", 6);
        assert_eq!(labels(&items), ["b", "d", "a", "c"]);
        assert_eq!(more, None);
        // Exactly full: nothing is left out. One more, and only done ones are.
        let full = "[x] a\n[x] b\nc\nd\ne\nf";
        assert_eq!(todo_rows(full, 6).1, None);
        let (items, more) = todo_rows(&format!("[x] z\n{full}"), 6);
        assert_eq!(labels(&items), ["c", "d", "e", "f", "z"]);
        assert_eq!(more.as_deref(), Some("+2 more done"));
        // One too many and all open: two make way for the count. All done; and nothing at all.
        let (items, more) = todo_rows("a\nb\nc\nd\ne\nf\ng", 6);
        assert_eq!(labels(&items), ["a", "b", "c", "d", "e"]);
        assert_eq!(more.as_deref(), Some("+2 more to do"));
        let (items, more) = todo_rows(&"[x] a\n".repeat(9), 6);
        assert_eq!(items.len(), 5);
        assert_eq!(more.as_deref(), Some("+4 more done"));
        assert_eq!(todo_rows("[x]\n[ ]\n", 6), (Vec::new(), None));
        // The wall draws the same: where a line stands in the text does not hide it.
        let done_first = draw(&widget(WidgetKind::TodoList, "[x] a\n[ ] b"), WIDGET_SIZE);
        let open_first = draw(&widget(WidgetKind::TodoList, "[ ] b\n[x] a"), WIDGET_SIZE);
        assert!(done_first == open_first, "the same picture");
    }

    #[test]
    fn a_widget_with_no_words_of_its_own_leaves_the_wall_dark() {
        for kind in [
            WidgetKind::QuoteOfDay,
            WidgetKind::TodoList,
            WidgetKind::MessageBoard,
            WidgetKind::WeatherLocal,
        ] {
            for empty in ["", " \n \n"] {
                let f = draw(&widget(kind, empty), WIDGET_SIZE);
                assert_eq!(body_lit(&f), 0, "{kind:?} made something up");
            }
            // Real words are drawn, so the dark above is the emptiness and not the test.
            assert!(body_lit(&draw(&widget(kind, "Rain"), WIDGET_SIZE)) > 50);
        }
    }

    #[test]
    fn a_list_from_a_file_is_the_files_or_nothing() {
        let dir = std::env::temp_dir().join(format!("lumap-todo-words-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("empty.txt"), "").unwrap();
        std::fs::write(dir.join("milk.txt"), "Buy milk").unwrap();
        let sample = WidgetConfig::preset(WidgetKind::TodoList).text;
        let listed = |file: &str, typed: &str| {
            let mut cfg = widget(WidgetKind::TodoList, typed);
            cfg.path = dir.join(file).to_string_lossy().to_string();
            // Drawn before the file is read too: the sample must not flash up meanwhile. A
            // file never asked for before is only asked for here, so this is never too late.
            let before = draw(&cfg, WIDGET_SIZE);
            assert!(super::super::wait_for_files(Duration::from_secs(20)));
            (before, draw(&cfg, WIDGET_SIZE))
        };
        let (before, read) = listed("milk.txt", &sample);
        assert_eq!(body_lit(&before), 0);
        let milk = draw(&widget(WidgetKind::TodoList, "Buy milk"), WIDGET_SIZE);
        assert!(read == milk, "the file's words");
        // An empty file is an empty list, whatever is typed.
        assert_eq!(body_lit(&listed("empty.txt", "Buy bread").1), 0);
        // No such file: never the sample, but what somebody typed still stands in for it.
        assert_eq!(body_lit(&listed("gone.txt", &sample).1), 0);
        let unset = WidgetConfig::default().text;
        assert_eq!(body_lit(&listed("gone.txt", &unset).1), 0);
        let bread = draw(&widget(WidgetKind::TodoList, "Buy bread"), WIDGET_SIZE);
        assert!(
            listed("gone.txt", "Buy bread").1 == bread,
            "the typed words"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_weather_widget_draws_nothing_until_a_reading_arrives() {
        struct Never;
        impl Fetcher for Never {
            fn get(&self, _url: &str) -> Result<String, String> {
                Err("not asked".into())
            }
        }
        // Through the widget itself: allowed the internet, no place typed yet. The sample
        // temperature in its settings is not drawn either.
        let mut cfg = WidgetConfig::preset(WidgetKind::WeatherLocal);
        cfg.style = WidgetStyle::Minimal;
        cfg.allow_internet = true;
        let mut src = WidgetSource::with_weather(cfg.clone(), WeatherFeed::new(Arc::new(Never)));
        assert_eq!(body_lit(&src.frame(1.0).unwrap()), 0);
        // A place, and its first forecast still on the way.
        let now = LocalTime {
            unix: 1_812_358_800,
            offset: 0,
        };
        cfg.text = Forecasts::new().shown("Lagos", now).text;
        assert_eq!(body_lit(&draw(&cfg, WIDGET_SIZE)), 0);
        // One that came, and the mark for one that could not be had, are drawn.
        for came in ["28 C Light rain in Lagos\n28 29", "-- Weather in Lagos"] {
            cfg.text = came.into();
            assert!(body_lit(&draw(&cfg, WIDGET_SIZE)) > 50, "{came}");
        }
    }

    #[test]
    fn the_words_keep_inside_the_widget_at_every_shape() {
        // Tall, square, the usual, about four to one, and very wide; the boxes each has room for.
        for (size, boxes) in [
            ((144, 288), 5),
            ((288, 288), 5),
            (WIDGET_SIZE, 5),
            ((448, 112), 4),
            ((1152, 288), 5),
        ] {
            for kind in [
                WidgetKind::QuoteOfDay,
                WidgetKind::TodoList,
                WidgetKind::MessageBoard,
            ] {
                let f = draw(&widget(kind, &forty()), size);
                assert!(body_lit(&f) > 50, "{kind:?} {size:?}");
                for y in 0..f.height {
                    for x in 0..f.width {
                        let edge = x < 4 || y < 4 || x >= f.width - 4 || y >= f.height - 4;
                        assert!(
                            !edge || light(&f, x, y) < 8,
                            "{kind:?} {size:?} lit ({x}, {y})"
                        );
                    }
                }
            }
            // Without a font only the boxes are drawn: down the middle of a box its top and its
            // bottom, two marks each, with whole dark pixels between them and between boxes, so
            // any light at all counts and no brightness is guessed at.
            let cfg = widget(WidgetKind::TodoList, &forty());
            let f = render_widget_frame(&cfg, size.0, size.1, &WidgetTime::sample(), None, None);
            let left = Boxes::of(size.0, size.1).body[0] as u32;
            let marks = (left..left + 24)
                .map(|x| {
                    let lit = |y: u32| light(&f, x, y) > 0;
                    (1..f.height).filter(|&y| lit(y) && !lit(y - 1)).count()
                })
                .max();
            assert_eq!(marks, Some(boxes * 2), "{size:?}");
        }
    }

    #[test]
    fn the_words_stand_still_at_every_speed_and_with_any_music() {
        // Light that never rises cannot flash: stricter than three rises of a tenth a second.
        for kind in [
            WidgetKind::QuoteOfDay,
            WidgetKind::TodoList,
            WidgetKind::MessageBoard,
            WidgetKind::WeatherLocal,
        ] {
            for speed in [10.0, -10.0] {
                let mut src = WidgetSource::with_clock(
                    WidgetConfig::preset(kind),
                    Box::new(crate::timepiece::FixedClock(10.0 * 3600.0)),
                );
                let first = src.frame(100.0).unwrap();
                for i in 1..=60 {
                    let on = if i % 2 == 0 { 1.0 } else { 0.0 };
                    src.set_audio_pulse(AudioPulse {
                        env: on,
                        bass: on,
                        beat_phase: on,
                        beat_hit: on,
                    });
                    let next = src.frame(100.0 + speed * f64::from(i) / 60.0).unwrap();
                    assert!(*next == *first, "{kind:?} at speed {speed}, frame {i}");
                }
            }
        }
    }
}
