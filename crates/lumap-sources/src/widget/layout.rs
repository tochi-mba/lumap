//! Fitting words into a widget's boxes: wrapping on spaces and line breaks, shrinking the type
//! until the lines fit, and trimming what still does not with an ASCII ellipsis.
//!
//! The maths takes a `measure(text, size) -> width` so it is tested with a made-up font; the
//! widgets pass the real one (see [`measure_with`]).

pub use crate::status::canvas::missing_letters;
use crate::status::canvas::{Canvas, Ink};
use ab_glyph::FontRef;

/// Formats the inspector warning for letters the font cannot draw, naming up to twelve
/// code points and telling the owner what to do next. Returns `None` when every letter can
/// be drawn.
#[must_use]
pub fn missing_letters_notice(missing: &[char]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let few: Vec<String> = missing
        .iter()
        .take(12)
        .map(|c| format!("U+{:04X}", *c as u32))
        .collect();
    let more = if missing.len() > 12 { " and more" } else { "" };
    Some(format!(
        "The wall cannot draw these letters: {}{more}. They are left out. Pick another font or \
         change the words.",
        few.join(", ")
    ))
}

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

/// How a widget is laid out on the shape it is shown at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrangement {
    /// Up to a fifth wider than tall (a door, a square): the picture on top, the words under it.
    Tall,
    /// Wider than that: the picture on the left, the words beside it.
    Normal,
    /// More than two and a half times as wide as tall (a shelf, a beam): picture, main figure and
    /// second words side by side.
    Strip,
}

impl Arrangement {
    /// The arrangement for a shape `w` by `h`.
    #[must_use]
    pub fn of(w: f32, h: f32) -> Self {
        let aspect = w / h.max(1e-3);
        if aspect < 1.2 {
            Self::Tall
        } else if aspect <= 2.5 {
            Self::Normal
        } else {
            Self::Strip
        }
    }
}

/// A box on a widget, in units: its left, its top, its width and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Area {
    /// The point `across` and `down` it, each a share: `(0.5, 0.5)` is its middle.
    #[must_use]
    pub fn at(&self, across: f32, down: f32) -> (f32, f32) {
        (self.x + self.w * across, self.y + self.h * down)
    }

    /// The part `share` of the way across and the rest, `gap` apart.
    #[must_use]
    pub fn split_across(&self, share: f32, gap: f32) -> (Self, Self) {
        let w = (self.w - gap).max(2.0);
        let left = w * share.clamp(0.0, 1.0);
        (
            Self { w: left, ..*self },
            Self {
                x: self.x + left + gap,
                w: w - left,
                ..*self
            },
        )
    }

    /// The part `share` of the way down and the rest, `gap` apart.
    #[must_use]
    pub fn split_down(&self, share: f32, gap: f32) -> (Self, Self) {
        let h = (self.h - gap).max(2.0);
        let top = h * share.clamp(0.0, 1.0);
        (
            Self { h: top, ..*self },
            Self {
                y: self.y + top + gap,
                h: h - top,
                ..*self
            },
        )
    }

    /// The largest square in its middle.
    #[must_use]
    pub fn square(&self) -> Self {
        let side = self.w.min(self.h);
        let (cx, cy) = self.at(0.5, 0.5);
        Self {
            x: cx - side * 0.5,
            y: cy - side * 0.5,
            w: side,
            h: side,
        }
    }

    /// `n` equal rows, `gap` apart, top to bottom.
    #[must_use]
    pub fn cells_down(&self, n: usize, gap: f32) -> Vec<Self> {
        let n = n.max(1);
        let h = ((self.h - gap * (n - 1) as f32) / n as f32).max(1.0);
        (0..n)
            .map(|i| Self {
                y: self.y + (h + gap) * i as f32,
                h,
                ..*self
            })
            .collect()
    }

    /// `n` equal cells `gap` apart, row by row, in as many columns as leave a cell nearest to
    /// `aspect` times as wide as it is tall. A last row that is not full stays to the left.
    #[must_use]
    pub fn cells(&self, n: usize, aspect: f32, gap: f32) -> Vec<Self> {
        let n = n.max(1);
        let size = |cols: usize| {
            let rows = n.div_ceil(cols);
            (
                (self.w - gap * (cols - 1) as f32) / cols as f32,
                (self.h - gap * (rows - 1) as f32) / rows as f32,
            )
        };
        let fits = |cols: usize| {
            let (w, h) = size(cols);
            (w / aspect.max(1e-3)).min(h)
        };
        let cols = (1..=n)
            .max_by(|a, b| fits(*a).total_cmp(&fits(*b)))
            .unwrap_or(1);
        let (w, h) = size(cols);
        (0..n)
            .map(|i| Self {
                x: self.x + (w + gap) * (i % cols) as f32,
                y: self.y + (h + gap) * (i / cols) as f32,
                w: w.max(1.0),
                h: h.max(1.0),
            })
            .collect()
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

    #[test]
    fn a_shape_picks_its_arrangement() {
        assert_eq!(Arrangement::of(288.0, 640.0), Arrangement::Tall);
        assert_eq!(Arrangement::of(288.0, 288.0), Arrangement::Tall);
        assert_eq!(Arrangement::of(448.0, 288.0), Arrangement::Normal);
        assert_eq!(Arrangement::of(2300.0, 288.0), Arrangement::Strip);
    }

    #[test]
    fn an_area_is_cut_into_parts_and_cells_that_stay_inside_it() {
        let a = Area {
            x: 10.0,
            y: 20.0,
            w: 210.0,
            h: 100.0,
        };
        let (l, r) = a.split_across(0.5, 10.0);
        assert_eq!((l.w, r.x, r.w), (100.0, 120.0, 100.0));
        let (t, b) = a.split_down(0.25, 20.0);
        assert_eq!((t.h, b.y, b.h), (20.0, 60.0, 60.0));
        assert_eq!(a.square().at(0.5, 0.5), a.at(0.5, 0.5));
        // Six cells: a row of six on a strip, one under another on a door.
        let row = |w: f32, h: f32| {
            let cells = Area { w, h, ..a }.cells(6, 1.4, 8.0);
            assert_eq!(cells.len(), 6);
            for c in &cells {
                assert!(c.x >= 10.0 && c.x + c.w <= 10.01 + w);
                assert!(c.y >= 20.0 && c.y + c.h <= 20.01 + h);
            }
            cells.iter().filter(|c| c.y < 21.0).count()
        };
        assert_eq!((row(2000.0, 240.0), row(242.0, 600.0)), (6, 1));
        assert_eq!(row(402.0, 242.0), 3);
    }

    #[test]
    fn missing_letters_notice_names_code_points_and_next_step() {
        assert_eq!(missing_letters_notice(&[]), None);
        assert_eq!(
            missing_letters_notice(&['\u{4f60}', '\u{597d}']).as_deref(),
            Some(
                "The wall cannot draw these letters: U+4F60, U+597D. They are left out. Pick \
                 another font or change the words."
            )
        );
        let many: Vec<char> = (0..14).filter_map(|i| char::from_u32(0x4e00 + i)).collect();
        let Some(notice) = missing_letters_notice(&many) else {
            panic!("expected a notice for missing letters");
        };
        assert!(notice.contains(" and more. They are left out."), "{notice}");
        assert!(
            notice.contains("U+4E0B") && !notice.contains("U+4E0C"),
            "{notice}"
        );
    }
}
