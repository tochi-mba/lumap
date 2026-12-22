//! Fitting words into a widget's boxes: wrapping on spaces and line breaks, shrinking the type
//! until the lines fit, and trimming what still does not with an ASCII ellipsis.
//!
//! The maths takes a `measure(text, size) -> width` so it is tested with a made-up font; the
//! widgets pass the real one (see [`measure_with`]).

use crate::status::canvas::{Canvas, Ink};
use ab_glyph::FontRef;

/// How far apart lines are, in ems.
pub const LINE_HEIGHT: f32 = 1.28;

/// Measures text in `font` with letters `track` ems further apart than usual (as
/// [`Canvas::text`] draws it).
pub fn measure_with<'a>(font: &'a FontRef<'_>, track: f32) -> impl Fn(&str, f32) -> f32 + 'a {
    move |text, size| Canvas::measure(font, text, size, track)
}

/// The largest size from `size` down to `min` at which `text` fits on one line `max_w` wide.
pub fn fit_size(
    measure: &impl Fn(&str, f32) -> f32,
    text: &str,
    max_w: f32,
    size: f32,
    min: f32,
) -> f32 {
    let min = min.min(size).max(1.0);
    let width = measure(text, size);
    if width <= max_w || width <= 0.0 {
        return size;
    }
    (size * max_w / width).clamp(min, size)
}

/// The largest size from `size` down to `min` at which every word of `text` fits on a line
/// `max_w` wide, so that wrapping it cuts no word in two (a word too wide even at `min` is).
pub fn whole_words_size(
    measure: &impl Fn(&str, f32) -> f32,
    text: &str,
    max_w: f32,
    size: f32,
    min: f32,
) -> f32 {
    // Half a pixel of slack for the rounding in scaling the size to the width.
    text.split_whitespace().fold(size, |size, word| {
        fit_size(measure, word, max_w - 0.5, size, min)
    })
}

/// One line of `text` that fits `max_w`: shrunk from `size` towards `min`, and if it is
/// still too wide there, cut short with `...`.
pub fn fit_line(
    measure: &impl Fn(&str, f32) -> f32,
    text: &str,
    max_w: f32,
    size: f32,
    min: f32,
) -> (f32, String) {
    let size = fit_size(measure, text, max_w, size, min);
    // Half a pixel of slack for the rounding in scaling the size to the width.
    if measure(text, size) <= max_w + 0.5 {
        return (size, text.to_string());
    }
    let mut kept: String = text.to_string();
    while !kept.is_empty() && measure(&format!("{kept}..."), size) > max_w {
        kept.pop();
    }
    #[cfg(test)]
    cuts::note(text);
    (size, format!("{}...", kept.trim_end()))
}

/// `text` broken into lines no wider than `max_w` at `size`: at its own line breaks, then
/// between words, and inside a word only when the word alone is too wide.
pub fn wrap_lines(
    measure: &impl Fn(&str, f32) -> f32,
    text: &str,
    size: f32,
    max_w: f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if measure(&candidate, size) <= max_w {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // A word too long for any line is cut where it runs out of room.
            let mut piece = String::new();
            for c in word.chars() {
                piece.push(c);
                if measure(&piece, size) > max_w && piece.chars().count() > 1 {
                    piece.pop();
                    #[cfg(test)]
                    cuts::note(word);
                    lines.push(std::mem::take(&mut piece));
                    piece.push(c);
                }
            }
            line = piece;
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// Words laid out to fill a box.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    /// The type size, in pixels.
    pub size: f32,
    /// The lines, top to bottom.
    pub lines: Vec<String>,
}

/// The largest size from `max_size` down to `min_size` at which `text`, wrapped, fits a box
/// `max_w` by `max_h`. At the smallest size the lines that still do not fit are dropped and
/// the last one kept ends in `...`.
pub fn fit_text(
    measure: &impl Fn(&str, f32) -> f32,
    text: &str,
    (max_w, max_h): (f32, f32),
    (max_size, min_size): (f32, f32),
) -> Fitted {
    let min_size = min_size.min(max_size).max(1.0);
    let mut size = max_size.max(min_size);
    loop {
        let lines = wrap_lines(measure, text, size, max_w);
        let tall = lines.len() as f32 * size * LINE_HEIGHT;
        if tall <= max_h || size <= min_size {
            let room = ((max_h / (size * LINE_HEIGHT)).floor() as usize).max(1);
            return Fitted {
                size,
                lines: trim_to(measure, lines, room, size, max_w),
            };
        }
        size = (size * 0.9).max(min_size);
    }
}

/// Keeps the first `room` lines, ending the last kept one in `...` when any were dropped.
fn trim_to(
    measure: &impl Fn(&str, f32) -> f32,
    mut lines: Vec<String>,
    room: usize,
    size: f32,
    max_w: f32,
) -> Vec<String> {
    if lines.len() <= room {
        return lines;
    }
    lines.truncate(room);
    if let Some(last) = lines.last_mut() {
        while !last.is_empty() && measure(&format!("{last}..."), size) > max_w {
            last.pop();
        }
        let kept = last.trim_end().to_string();
        *last = format!("{kept}...");
        #[cfg(test)]
        cuts::note(last);
    }
    lines
}

/// Draws `fitted` from `top`, each line's start, middle or end at `x` as `align` is 0, 0.5 or 1.
pub fn draw_lines(
    canvas: &mut Canvas,
    font: &FontRef<'_>,
    fitted: &Fitted,
    (x, top): (f32, f32),
    align: f32,
    ink: Ink,
) {
    let step = fitted.size * LINE_HEIGHT;
    for (i, line) in fitted.lines.iter().enumerate() {
        let y = top + step * (i as f32 + 0.5);
        canvas.text(font, line, (x, y), fitted.size, align, 0.01, ink);
    }
}

/// What was cut on this thread, short with an ellipsis or a word in two, so a test can say that
/// nothing was.
#[cfg(test)]
pub(crate) mod cuts {
    use std::cell::RefCell;

    thread_local! {
        static CUT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn note(text: &str) {
        CUT.with(|cut| cut.borrow_mut().push(text.to_string()));
    }

    /// The words cut since this was last asked.
    pub(crate) fn take() -> Vec<String> {
        CUT.with(|cut| std::mem::take(&mut *cut.borrow_mut()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character half an em wide.
    fn mono(text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * size * 0.5
    }

    #[test]
    fn lines_wrap_between_words_and_keep_their_own_breaks() {
        // Six characters of 10 px type fit 30 px.
        let lines = wrap_lines(&mono, "one two three\nfour", 10.0, 30.0);
        assert_eq!(lines, vec!["one", "two", "three", "four"]);
        let lines = wrap_lines(&mono, "one two three", 10.0, 50.0);
        assert_eq!(lines, vec!["one two", "three"]);
        // A word too long for a line is cut.
        let lines = wrap_lines(&mono, "abcdefghijkl", 10.0, 30.0);
        assert_eq!(lines, vec!["abcdef", "ghijkl"]);
        assert!(wrap_lines(&mono, "   \n", 10.0, 30.0).is_empty());
    }

    #[test]
    fn a_single_line_shrinks_to_fit_but_not_below_the_floor() {
        assert!((fit_size(&mono, "abcd", 100.0, 20.0, 8.0) - 20.0).abs() < 1e-4);
        // Forty pixels wide at 20 px; 20 px of room halves it.
        assert!((fit_size(&mono, "abcd", 20.0, 20.0, 8.0) - 10.0).abs() < 1e-4);
        assert!((fit_size(&mono, "abcd", 4.0, 20.0, 8.0) - 8.0).abs() < 1e-4);
        // What still does not fit at the floor is cut short: 40 px at 10 px type is 8 letters.
        let (size, line) = fit_line(&mono, "abcdefghijklmnop", 40.0, 20.0, 10.0);
        assert!((size - 10.0).abs() < 1e-4);
        assert_eq!(line, "abcde...");
        let (size, line) = fit_line(&mono, "abcd", 20.0, 20.0, 8.0);
        assert!((size - 10.0).abs() < 1e-4);
        assert_eq!(line, "abcd");
    }

    #[test]
    fn type_shrinks_until_no_word_is_cut_in_two() {
        // "beautiful" is 180 px wide at 40 px: it needs 22.1 px to fit 100 (less the slack).
        let text = "one beautiful day";
        let size = whole_words_size(&mono, text, 100.0, 40.0, 10.0);
        assert!((22.0..22.2).contains(&size), "{size}");
        let lines = wrap_lines(&mono, text, size, 100.0);
        assert!(lines.iter().any(|l| l == "beautiful"), "{lines:?}");
        assert!(wrap_lines(&mono, text, 40.0, 100.0)
            .iter()
            .all(|l| l != "beautiful"));
        // Room enough: as large as asked. A word that never fits: the floor.
        assert!((whole_words_size(&mono, text, 400.0, 40.0, 10.0) - 40.0).abs() < 1e-4);
        assert!((whole_words_size(&mono, text, 20.0, 40.0, 10.0) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn words_fill_their_box_and_what_will_not_fit_ends_in_an_ellipsis() {
        let fitted = fit_text(&mono, "short", (200.0, 100.0), (40.0, 10.0));
        assert!((fitted.size - 40.0).abs() < 1e-4);
        assert_eq!(fitted.lines, vec!["short"]);
        // Long text shrinks until every line fits the height.
        let long = "the quick brown fox jumps over the lazy dog again and again";
        let fitted = fit_text(&mono, long, (200.0, 100.0), (40.0, 10.0));
        assert!(fitted.size < 40.0 && fitted.size >= 10.0);
        assert!(fitted.lines.len() as f32 * fitted.size * LINE_HEIGHT <= 100.0 + 1e-3);
        assert!(fitted
            .lines
            .iter()
            .all(|l| mono(l, fitted.size) <= 200.0 + 1e-3));
        // Too much text even at the floor: cut short with an ellipsis.
        let fitted = fit_text(&mono, &long.repeat(6), (100.0, 30.0), (20.0, 10.0));
        assert!((fitted.size - 10.0).abs() < 1e-4);
        assert_eq!(fitted.lines.len(), 2);
        assert!(fitted.lines[1].ends_with("..."), "{:?}", fitted.lines);
        assert!(fitted.lines.iter().all(|l| mono(l, 10.0) <= 100.0 + 1e-3));
    }
}
