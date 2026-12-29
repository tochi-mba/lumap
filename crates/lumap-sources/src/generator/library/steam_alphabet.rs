//! Hand-drawn single-line stroke alphabet for Written in the steam.
//!
//! Each glyph is a list of ordered strokes inside `-0.5..=0.5` (y down), so the invisible finger
//! writes letters naturally rather than revealing a solid font left to right. Supports `A-Z`
//! (lowercase maps to uppercase), `0-9`, and `+ - ! ? . , '`; unsupported characters are omitted
//! and reported back in [`skipped_notice`].

use super::super::super::canvas::Canvas;
use std::f64::consts::PI;

/// Maximum characters accepted for a message on fogged glass.
pub const MAX_TEXT_CHARS: usize = 40;
/// Minimum readable stroke width in projector pixels.
pub const MIN_STROKE_PX: f64 = 4.0;
/// Refusal message when text would fall under [`MIN_STROKE_PX`].
pub const TOO_LONG_MESSAGE: &str = "That is too long to read on this surface. Try fewer words.";
/// Stroke half-width as a share of glyph height.
pub const STROKE_HALF_RATIO: f64 = 0.055;

/// A point in either a glyph's `-0.5..=0.5` cell or the canvas's square measure.
pub type Point = (f64, f64);

/// One stroke of a planned message on a canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct WordStroke {
    /// Ordered polyline in the canvas's square measure.
    pub path: Vec<Point>,
    /// Index of the visible character this stroke belongs to.
    pub char_index: usize,
    /// Whether a water drop may run down from the lowest point of this stroke.
    pub drips: bool,
}

/// Completed word layout ready for timing and rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct WordLayout {
    /// All strokes in writing order.
    pub strokes: Vec<WordStroke>,
    /// Deduplicated characters omitted because the alphabet lacks them.
    pub skipped: Vec<char>,
    /// Half-width of a stroke in the canvas's square measure.
    pub stroke_half: f64,
    /// Height of one glyph in the canvas's square measure.
    pub glyph_height: f64,
}

fn trace(n: u32, f: impl Fn(f64) -> Point) -> Vec<Point> {
    (0..=n).map(|i| f(f64::from(i) / f64::from(n))).collect()
}

fn arc(n: u32, cx: f64, cy: f64, rx: f64, ry: f64, from: f64, to: f64) -> Vec<Point> {
    trace(n, |p| {
        let (s, c) = (from + (to - from) * p).sin_cos();
        (cx + rx * c, cy + ry * s)
    })
}

/// Hand-drawn single-line strokes for `ch` (uppercase `A-Z`, `0-9`, and basic signs), each paired
/// with whether it may shed a drop. Returns `None` for spaces and unsupported characters.
#[must_use]
pub fn glyph(ch: char) -> Option<Vec<(bool, Vec<Point>)>> {
    let up = ch.to_ascii_uppercase();
    if up.is_ascii_alphabetic() {
        return letter_glyph(up);
    }
    digit_or_sign_glyph(up)
}

fn letter_glyph(ch: char) -> Option<Vec<(bool, Vec<Point>)>> {
    if ch <= 'M' {
        letter_a_to_m(ch)
    } else {
        letter_n_to_z(ch)
    }
}

fn letter_a_to_m(ch: char) -> Option<Vec<(bool, Vec<Point>)>> {
    let s = |pts: Vec<Point>| (false, pts);
    let d = |pts: Vec<Point>| (true, pts);
    let strokes = match ch {
        'A' => vec![
            s(vec![(-0.36, 0.45), (0.0, -0.45), (0.36, 0.45)]),
            s(vec![(-0.22, 0.12), (0.22, 0.12)]),
        ],
        'B' => vec![
            s(vec![(-0.30, -0.45), (-0.30, 0.45)]),
            d(arc(10, -0.02, -0.23, 0.28, 0.22, -0.5 * PI, 0.5 * PI)),
            s(arc(10, 0.0, 0.22, 0.30, 0.23, -0.5 * PI, 0.5 * PI)),
        ],
        'C' => vec![d(arc(18, 0.04, 0.0, 0.36, 0.45, -0.22 * PI, -1.78 * PI))],
        'D' => vec![
            s(vec![(-0.30, -0.45), (-0.30, 0.45)]),
            d(arc(16, -0.10, 0.0, 0.42, 0.45, -0.5 * PI, 0.5 * PI)),
        ],
        'E' => vec![
            s(vec![
                (0.30, -0.45),
                (-0.30, -0.45),
                (-0.30, 0.45),
                (0.32, 0.45),
            ]),
            s(vec![(-0.30, 0.0), (0.20, 0.0)]),
        ],
        'F' => vec![
            s(vec![(0.30, -0.45), (-0.30, -0.45), (-0.30, 0.45)]),
            s(vec![(-0.30, -0.02), (0.20, -0.02)]),
        ],
        'G' => vec![
            d(arc(20, 0.02, 0.0, 0.36, 0.45, -0.20 * PI, -1.95 * PI)),
            s(vec![(0.06, 0.05), (0.38, 0.05), (0.38, 0.42)]),
        ],
        'H' => vec![
            s(vec![(-0.32, -0.45), (-0.32, 0.45)]),
            s(vec![(0.32, -0.45), (0.32, 0.45)]),
            s(vec![(-0.32, 0.0), (0.32, 0.0)]),
        ],
        'I' => vec![
            s(vec![(-0.20, -0.45), (0.20, -0.45)]),
            d(vec![(0.0, -0.45), (0.0, 0.45)]),
            s(vec![(-0.20, 0.45), (0.20, 0.45)]),
        ],
        'J' => vec![
            s(vec![(-0.18, -0.45), (0.26, -0.45)]),
            d({
                let mut p = vec![(0.18, -0.45), (0.18, 0.16)];
                p.extend(arc(10, -0.06, 0.16, 0.24, 0.29, 0.0, PI));
                p
            }),
        ],
        'K' => vec![
            s(vec![(-0.32, -0.45), (-0.32, 0.45)]),
            s(vec![(0.30, -0.45), (-0.30, 0.05), (0.32, 0.45)]),
        ],
        'L' => vec![d(vec![(-0.28, -0.45), (-0.28, 0.45), (0.30, 0.45)])],
        'M' => vec![d(vec![
            (-0.38, 0.45),
            (-0.38, -0.45),
            (0.0, 0.10),
            (0.38, -0.45),
            (0.38, 0.45),
        ])],
        _ => return None,
    };
    Some(strokes)
}

fn letter_n_to_z(ch: char) -> Option<Vec<(bool, Vec<Point>)>> {
    let s = |pts: Vec<Point>| (false, pts);
    let d = |pts: Vec<Point>| (true, pts);
    let strokes = match ch {
        'N' => vec![d(vec![
            (-0.32, 0.45),
            (-0.32, -0.45),
            (0.32, 0.45),
            (0.32, -0.45),
        ])],
        'O' => vec![d(arc(24, 0.0, 0.0, 0.36, 0.45, -0.5 * PI, 1.5 * PI))],
        'P' => vec![
            s(vec![(-0.30, 0.45), (-0.30, -0.45)]),
            s(arc(12, -0.02, -0.20, 0.30, 0.25, -0.5 * PI, 0.5 * PI)),
        ],
        'Q' => vec![
            d(arc(24, 0.0, -0.02, 0.36, 0.43, -0.5 * PI, 1.5 * PI)),
            s(vec![(0.08, 0.16), (0.38, 0.46)]),
        ],
        'R' => vec![
            s(vec![(-0.30, 0.45), (-0.30, -0.45)]),
            s(arc(12, -0.02, -0.21, 0.30, 0.24, -0.5 * PI, 0.5 * PI)),
            s(vec![(-0.02, 0.02), (0.32, 0.45)]),
        ],
        'S' => vec![d({
            let mut p = arc(12, 0.0, -0.23, 0.28, 0.22, -0.15 * PI, -1.5 * PI);
            p.extend(arc(12, 0.0, 0.22, 0.30, 0.23, -0.5 * PI, 0.85 * PI));
            p
        })],
        'T' => vec![
            s(vec![(-0.36, -0.45), (0.36, -0.45)]),
            d(vec![(0.0, -0.45), (0.0, 0.45)]),
        ],
        'U' => vec![d({
            let mut p = vec![(-0.32, -0.45)];
            p.extend(arc(14, 0.0, 0.12, 0.32, 0.33, PI, 0.0));
            p.push((0.32, -0.45));
            p
        })],
        'V' => vec![d(vec![(-0.34, -0.45), (0.0, 0.45), (0.34, -0.45)])],
        'W' => vec![d(vec![
            (-0.42, -0.45),
            (-0.22, 0.45),
            (0.0, -0.08),
            (0.22, 0.45),
            (0.42, -0.45),
        ])],
        'X' => vec![
            s(vec![(-0.32, -0.45), (0.32, 0.45)]),
            s(vec![(0.32, -0.45), (-0.32, 0.45)]),
        ],
        'Y' => vec![
            s(vec![(-0.34, -0.45), (0.0, 0.0), (0.34, -0.45)]),
            d(vec![(0.0, 0.0), (0.0, 0.45)]),
        ],
        'Z' => vec![d(vec![
            (-0.32, -0.45),
            (0.32, -0.45),
            (-0.32, 0.45),
            (0.32, 0.45),
        ])],
        _ => return None,
    };
    Some(strokes)
}

fn digit_or_sign_glyph(ch: char) -> Option<Vec<(bool, Vec<Point>)>> {
    let s = |pts: Vec<Point>| (false, pts);
    let d = |pts: Vec<Point>| (true, pts);
    let strokes = match ch {
        '0' => vec![d(arc(22, 0.0, 0.0, 0.30, 0.45, -0.5 * PI, 1.5 * PI))],
        '1' => vec![
            s(vec![(-0.14, -0.28), (0.02, -0.45)]),
            d(vec![(0.02, -0.45), (0.02, 0.45)]),
            s(vec![(-0.18, 0.45), (0.20, 0.45)]),
        ],
        '2' => vec![d({
            let mut p = arc(12, 0.0, -0.20, 0.28, 0.25, -0.88 * PI, 0.12 * PI);
            p.push((-0.30, 0.45));
            p.push((0.30, 0.45));
            p
        })],
        '3' => vec![d({
            let mut p = arc(10, -0.02, -0.23, 0.28, 0.22, -0.82 * PI, 0.5 * PI);
            p.extend(arc(10, -0.02, 0.22, 0.30, 0.23, -0.5 * PI, 0.85 * PI));
            p
        })],
        '4' => vec![
            s(vec![(0.18, -0.45), (-0.32, 0.16), (0.34, 0.16)]),
            d(vec![(0.18, -0.45), (0.18, 0.45)]),
        ],
        '5' => vec![d({
            let mut p = vec![(0.28, -0.45), (-0.26, -0.45), (-0.28, -0.04)];
            p.extend(arc(12, 0.0, 0.20, 0.30, 0.25, -0.78 * PI, 0.85 * PI));
            p
        })],
        '6' => vec![d({
            let mut p = arc(10, 0.04, 0.0, 0.30, 0.45, -0.28 * PI, -PI);
            p.extend(arc(16, 0.0, 0.18, 0.28, 0.27, PI, 3.0 * PI));
            p
        })],
        '7' => vec![d(vec![(-0.30, -0.45), (0.30, -0.45), (-0.12, 0.45)])],
        '8' => vec![d({
            let mut p = arc(14, 0.0, -0.23, 0.25, 0.22, 0.5 * PI, -1.5 * PI);
            p.extend(arc(16, 0.0, 0.22, 0.29, 0.23, -0.5 * PI, 1.5 * PI));
            p
        })],
        '9' => vec![d({
            let mut p = arc(16, 0.0, -0.18, 0.28, 0.27, 0.0, -2.0 * PI);
            p.extend(arc(10, -0.02, 0.02, 0.30, 0.43, 0.0, 0.78 * PI));
            p
        })],
        '+' => vec![
            s(vec![(-0.28, 0.0), (0.28, 0.0)]),
            s(vec![(0.0, -0.28), (0.0, 0.28)]),
        ],
        '-' => vec![s(vec![(-0.26, 0.0), (0.26, 0.0)])],
        '!' => vec![
            s(vec![(0.0, -0.45), (0.0, 0.18)]),
            s(vec![(0.0, 0.36), (0.0, 0.44)]),
        ],
        '?' => vec![
            s({
                let mut p = arc(12, 0.0, -0.22, 0.24, 0.23, -0.88 * PI, 0.25 * PI);
                p.push((0.0, 0.18));
                p
            }),
            s(vec![(0.0, 0.36), (0.0, 0.44)]),
        ],
        '.' => vec![s(vec![(0.0, 0.34), (0.0, 0.43)])],
        ',' => vec![s(vec![(0.02, 0.30), (-0.06, 0.48)])],
        '\'' => vec![s(vec![(0.02, -0.45), (-0.04, -0.22)])],
        _ => return None,
    };
    Some(strokes)
}

/// Cleans `raw` to supported characters (capped at [`MAX_TEXT_CHARS`]), returning `(cleaned,
/// skipped)` with deduplicated unsupported characters in order of appearance.
#[must_use]
pub fn clean_text(raw: &str) -> (String, Vec<char>) {
    let mut kept = String::new();
    let mut skipped = Vec::new();
    let mut prev_space = true;
    for ch in raw.chars().take(MAX_TEXT_CHARS) {
        if ch.is_whitespace() {
            if !prev_space {
                kept.push(' ');
                prev_space = true;
            }
        } else if glyph(ch).is_some() {
            kept.push(ch);
            prev_space = false;
        } else if !skipped.contains(&ch) {
            skipped.push(ch);
        }
    }
    let cleaned = kept.trim_end().to_owned();
    (cleaned, skipped)
}

/// Plain-English notice naming omitted unsupported characters, or `None` if all were supported.
#[must_use]
pub fn skipped_notice(skipped: &[char]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let listed: Vec<String> = skipped.iter().map(char::to_string).collect();
    Some(format!("Left out: {}.", listed.join(", ")))
}

/// Advance width of a character in glyph-height units.
fn advance(ch: char) -> f64 {
    match ch {
        ' ' => 0.56,
        '.' | ',' | '\'' | '!' => 0.42,
        'I' | 'i' => 0.62,
        'M' | 'm' | 'W' | 'w' => 1.02,
        _ => 0.88,
    }
}

fn line_width(line: &str) -> f64 {
    line.chars().map(advance).sum()
}

/// Splits `text` into balanced wrapped lines that maximize readable glyph height while keeping
/// short phrases on a single line when one line already reads large and clear.
fn wrap_lines(text: &str, max_w: f64, max_h: f64) -> (Vec<String>, f64) {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return (Vec::new(), 0.0);
    }
    let single_h = max_h.min(max_w / line_width(text).max(1e-6)).min(0.46);
    if single_h >= 0.16 {
        return (vec![text.to_owned()], single_h);
    }
    let max_lines = words.len().min(6);
    let mut best_lines = vec![text.to_owned()];
    let mut best_h = 0.0_f64;
    for target in 1..=max_lines {
        let total = line_width(text);
        let goal = total / target as f64;
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        for w in &words {
            if cur.is_empty() {
                cur.push_str(w);
            } else {
                let try_len = line_width(&cur) + advance(' ') + line_width(w);
                if lines.len() + 1 < target && try_len > goal * 1.15 {
                    lines.push(std::mem::take(&mut cur));
                    cur.push_str(w);
                } else {
                    cur.push(' ');
                    cur.push_str(w);
                }
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        let widest = lines.iter().map(|l| line_width(l)).fold(0.0_f64, f64::max);
        let tall_units = (lines.len() as f64 * 1.32 - 0.32).max(1.0);
        let h = (max_h / tall_units).min(max_w / widest.max(1e-6)).min(0.46);
        if h > best_h {
            best_h = h;
            best_lines = lines;
        }
    }
    (best_lines, best_h)
}

/// Lays out `raw` onto `canvas` in writing order.
///
/// Returns `Ok(None)` when `raw` is empty/whitespace (caller draws the default heart, smile, and
/// flower). Refuses with [`TOO_LONG_MESSAGE`] if a stroke would be thinner than [`MIN_STROKE_PX`].
///
/// # Errors
/// Returns [`TOO_LONG_MESSAGE`] when the wrapped text cannot keep strokes at least
/// [`MIN_STROKE_PX`] wide on `canvas`.
pub(super) fn layout_words(raw: &str, canvas: &Canvas) -> Result<Option<WordLayout>, &'static str> {
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let (cleaned, skipped) = clean_text(raw);
    if cleaned.is_empty() {
        return Ok(Some(WordLayout {
            strokes: Vec::new(),
            skipped,
            stroke_half: 0.0,
            glyph_height: 0.0,
        }));
    }
    let (max_w, max_h) = (canvas.ax * 0.86, canvas.ay * 0.78);
    let (lines, glyph_h) = wrap_lines(&cleaned, max_w, max_h);
    let stroke_half = glyph_h * STROKE_HALF_RATIO;
    if stroke_half * 2.0 < canvas.px * MIN_STROKE_PX {
        return Err(TOO_LONG_MESSAGE);
    }
    let line_step = glyph_h * 1.32;
    let total_h = (lines.len().saturating_sub(1) as f64) * line_step;
    let mut strokes = Vec::new();
    let mut char_idx = 0usize;
    for (row, line) in lines.iter().enumerate() {
        let mut x = -0.5 * line_width(line) * glyph_h;
        let y = -0.5 * total_h + row as f64 * line_step;
        for ch in line.chars() {
            let adv = advance(ch) * glyph_h;
            if let Some(parts) = glyph(ch) {
                let cx = x + 0.5 * adv;
                for (drips, pts) in parts {
                    strokes.push(WordStroke {
                        path: pts
                            .iter()
                            .map(|p| (cx + p.0 * glyph_h, y + p.1 * glyph_h))
                            .collect(),
                        char_index: char_idx,
                        drips,
                    });
                }
                char_idx += 1;
            }
            x += adv;
        }
    }
    Ok(Some(WordLayout {
        strokes,
        skipped,
        stroke_half,
        glyph_height: glyph_h,
    }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn alphabet_covers_all_letters_digits_and_reports_skipped() {
        for ch in ('A'..='Z').chain('a'..='z').chain('0'..='9') {
            let parts = glyph(ch).unwrap_or_else(|| panic!("missing glyph for {ch}"));
            assert!(!parts.is_empty(), "{ch}");
            for (_, pts) in parts {
                assert!(pts.len() >= 2, "{ch}");
                assert!(
                    pts.iter().all(|p| p.0.abs() <= 0.52 && p.1.abs() <= 0.52),
                    "{ch}: {pts:?}"
                );
            }
        }
        let (cleaned, skipped) = clean_text("Sam + Alex @ éé");
        assert_eq!(cleaned, "Sam + Alex");
        assert_eq!(skipped, vec!['@', 'é']);
        assert_eq!(skipped_notice(&skipped).as_deref(), Some("Left out: @, é."));
        assert_eq!(skipped_notice(&[]), None);
    }

    #[test]
    fn layout_places_sam_plus_alex_in_writing_order_and_refuses_too_long() {
        let proj = Canvas::new(1920, 1080);
        let layout = layout_words("Sam + Alex", &proj).unwrap().unwrap();
        assert!(layout.skipped.is_empty());
        assert!(layout.stroke_half * 2.0 >= proj.px * MIN_STROKE_PX);
        // Visible chars are S, a, m, +, A, l, e, x (8 characters), strictly non-decreasing.
        assert!(layout
            .strokes
            .windows(2)
            .all(|w| w[0].char_index <= w[1].char_index));
        assert_eq!(layout.strokes.last().unwrap().char_index, 7);
        // Left-to-right writing order across the single line.
        let x_of = |idx: usize| {
            layout
                .strokes
                .iter()
                .find(|s| s.char_index == idx)
                .unwrap()
                .path[0]
                .0
        };
        assert!(x_of(0) < x_of(3) && x_of(3) < x_of(7));

        // Empty text returns None (caller draws heart, smile, flower).
        assert!(layout_words("   ", &proj).unwrap().is_none());

        // Very tiny surface refuses readable strokes with the exact sentence.
        let tiny = Canvas::new(120, 40);
        assert_eq!(
            layout_words("Sam + Alex forever and ever", &tiny),
            Err(TOO_LONG_MESSAGE)
        );
    }
}
