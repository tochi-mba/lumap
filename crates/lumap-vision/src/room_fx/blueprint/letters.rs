//! The blueprint's own handwriting: the few capitals and the digits its notes need, as pen
//! strokes on a grid four wide and six high, each written a little differently every time.

use crate::image::Rgba;
use crate::room_fx::wonder_kit::{hash01, hot_line, Hot};

/// How far one letter is from the next, on the grid.
const STEP: f32 = 5.6;

/// The strokes of `c`, each a run of points on the grid; none for a space or a letter that is
/// not known.
fn strokes(c: char) -> &'static [&'static [(u8, u8)]] {
    match c {
        '0' => &[&[
            (1, 0),
            (3, 0),
            (4, 2),
            (4, 4),
            (3, 6),
            (1, 6),
            (0, 4),
            (0, 2),
            (1, 0),
        ]],
        '1' => &[&[(1, 1), (2, 0), (2, 6)], &[(1, 6), (3, 6)]],
        '2' => &[&[(0, 1), (1, 0), (3, 0), (4, 2), (0, 6), (4, 6)]],
        '3' => &[&[(0, 0), (4, 0), (2, 2), (4, 4), (3, 6), (0, 5)]],
        '4' => &[&[(3, 6), (3, 0), (0, 4), (4, 4)]],
        '5' => &[&[(4, 0), (0, 0), (0, 2), (3, 2), (4, 4), (3, 6), (0, 6)]],
        '6' => &[&[
            (3, 0),
            (0, 3),
            (0, 5),
            (1, 6),
            (3, 6),
            (4, 4),
            (3, 3),
            (0, 4),
        ]],
        '7' => &[&[(0, 0), (4, 0), (1, 6)]],
        '8' => &[&[
            (2, 3),
            (0, 1),
            (2, 0),
            (4, 1),
            (0, 5),
            (2, 6),
            (4, 5),
            (2, 3),
        ]],
        '9' => &[&[(4, 2), (1, 3), (0, 1), (2, 0), (4, 1), (4, 3), (2, 6)]],
        'A' => &[&[(0, 6), (2, 0), (4, 6)], &[(1, 4), (3, 4)]],
        'C' => &[&[(4, 1), (2, 0), (0, 2), (0, 4), (2, 6), (4, 5)]],
        'D' => &[&[(0, 0), (0, 6), (3, 5), (4, 3), (3, 1), (0, 0)]],
        'E' => &[&[(4, 0), (0, 0), (0, 6), (4, 6)], &[(0, 3), (3, 3)]],
        'F' => &[&[(4, 0), (0, 0), (0, 6)], &[(0, 3), (3, 3)]],
        'G' => &[&[
            (4, 1),
            (2, 0),
            (0, 2),
            (0, 4),
            (2, 6),
            (4, 5),
            (4, 3),
            (2, 3),
        ]],
        'H' => &[&[(0, 0), (0, 6)], &[(4, 0), (4, 6)], &[(0, 3), (4, 3)]],
        'L' => &[&[(0, 0), (0, 6), (4, 6)]],
        'M' => &[&[(0, 6), (0, 0), (2, 3), (4, 0), (4, 6)]],
        'N' => &[&[(0, 6), (0, 0), (4, 6), (4, 0)]],
        'O' => &[&[(2, 0), (0, 2), (0, 4), (2, 6), (4, 4), (4, 2), (2, 0)]],
        'P' => &[&[(0, 6), (0, 0), (3, 0), (4, 1), (3, 3), (0, 3)]],
        'R' => &[&[(0, 6), (0, 0), (3, 0), (4, 1), (3, 3), (0, 3), (4, 6)]],
        'S' => &[&[
            (4, 1),
            (2, 0),
            (0, 1),
            (1, 3),
            (3, 3),
            (4, 5),
            (2, 6),
            (0, 5),
        ]],
        'X' => &[&[(0, 0), (4, 6)], &[(4, 0), (0, 6)]],
        _ => &[],
    }
}

/// How wide `text` is when its letters are `size` high.
pub(super) fn width(text: &str, size: f32) -> f32 {
    (text.chars().count() as f32 * STEP - 1.6).max(0.0) * size / 6.0
}

/// Writes `text` with its top left at `at` and its letters `size` high, `done` of it (0 to 1)
/// written so far.
pub(super) fn write(
    out: &mut Rgba,
    text: &str,
    at: [f32; 2],
    size: f32,
    done: f32,
    (rgb, hot): ([f32; 3], Hot),
) {
    let unit = size / 6.0;
    let count = text.chars().count() as f32;
    for (n, c) in text.chars().enumerate() {
        if n as f32 >= done * count {
            return;
        }
        // Every letter leans and sits a little differently.
        let own = |k: u32| hash01(n as u32, k, c as u32) - 0.5;
        let place = |(x, y): (u8, u8)| {
            let (x, y) = (f32::from(x), f32::from(y));
            [
                at[0] + (n as f32 * STEP + x + (6.0 - y) * (0.12 + 0.1 * own(1))) * unit,
                at[1] + (y + own(2) * 0.9 + own(3) * 0.12 * x) * unit,
            ]
        };
        for stroke in strokes(c) {
            for pair in stroke.windows(2) {
                hot_line(out, place(pair[0]), place(pair[1]), rgb, hot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_the_notes_use_is_known() {
        for c in "SHELF EDGE CORNER LAMP PX 0123456789"
            .chars()
            .filter(|c| *c != ' ')
        {
            assert!(!strokes(c).is_empty(), "{c}");
        }
        assert!(strokes(' ').is_empty());
        assert!(width("12", 6.0) > width("1", 6.0));
    }
}
