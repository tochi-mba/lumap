//! The arcade HUD's letters: five by seven cells, each letter only as wide as its lit columns
//! (an `I` three, an `M` five), drawn as joined round-ended strokes so the score and the
//! prompts read from across a room.

/// Rows in a letter.
pub(crate) const ROWS: usize = 7;
/// Columns in the widest letter.
pub(crate) const COLS: i32 = 5;

/// The letter for `ch`, one row per entry from the top, bit 4 the left column; blank for a
/// space or anything the HUD does not draw.
#[must_use]
pub(crate) const fn glyph(ch: char) -> [u8; ROWS] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x11, 0x0A, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '-' => [0x00, 0x00, 0x00, 0x0E, 0x00, 0x00, 0x00],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        _ => [0; ROWS],
    }
}

/// Whether column `col` (0 the left) of row `row` of `g` is lit; false off the letter.
#[must_use]
pub(crate) fn lit(g: [u8; ROWS], row: i32, col: i32) -> bool {
    (0..ROWS as i32).contains(&row)
        && (0..COLS).contains(&col)
        && (g[row as usize] >> (COLS - 1 - col)) & 1 == 1
}

/// A letter placed on a line: its cells, its first lit column, and where that column starts
/// along the line, in cells.
pub(crate) type Placed = ([u8; ROWS], i32, i32);

/// Lays out `text`: each letter as wide as its lit columns, one column apart, a space three
/// columns. Gives the letters and the width of the line, in cells.
#[must_use]
pub(crate) fn layout(text: &str) -> (Vec<Placed>, i32) {
    let mut out = Vec::with_capacity(text.len());
    let mut x = 0;
    for ch in text.chars() {
        let g = glyph(ch);
        let cols: Vec<i32> = (0..COLS)
            .filter(|c| (0..ROWS as i32).any(|r| lit(g, r, *c)))
            .collect();
        let (Some(first), Some(last)) = (cols.first(), cols.last()) else {
            x += 3;
            continue;
        };
        out.push((g, *first, x));
        x += last - first + 2;
    }
    // No gap after the last letter.
    let units = if out.is_empty() { x } else { x - 1 };
    (out, units.max(0))
}

/// The strokes that draw a letter, from cell to cell (in cells, from its top left): every lit
/// cell joins its lit neighbour to the right and below, and a diagonal neighbour when no
/// straight path already joins them. A lone cell is a stroke to itself (a dot).
#[must_use]
pub(crate) fn strokes(g: [u8; ROWS]) -> Vec<((i32, i32), (i32, i32))> {
    let mut out = Vec::new();
    for row in 0..ROWS as i32 {
        for col in 0..COLS {
            if !lit(g, row, col) {
                continue;
            }
            let mut joined = false;
            for (dr, dc) in [(0, 1), (1, 0)] {
                if lit(g, row + dr, col + dc) {
                    out.push(((row, col), (row + dr, col + dc)));
                    joined = true;
                }
            }
            for dc in [-1, 1] {
                let (r, c) = (row + 1, col + dc);
                if lit(g, r, c) && !lit(g, row, c) && !lit(g, r, col) {
                    out.push(((row, col), (r, c)));
                    joined = true;
                }
            }
            let touched = [(-1, 0), (0, -1), (-1, -1), (-1, 1)]
                .iter()
                .any(|(dr, dc)| lit(g, row + dr, col + dc));
            if !joined && !touched {
                out.push(((row, col), (row, col)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_as_wide_as_they_need() {
        // An I is three columns, an M five, one column apart.
        assert_eq!(layout("I").1, 3);
        assert_eq!(layout("M").1, 5);
        assert_eq!(layout("MI").1, 5 + 1 + 3);
        assert_eq!(layout(".").1, 1);
        // A space is three columns, and nothing trails the last letter.
        assert_eq!(layout("M M").1, 5 + 1 + 3 + 5);
        assert_eq!(layout("").1, 0);
        let (letters, _) = layout("SCORE 110   WAVE 1   LIVES 3");
        assert_eq!(letters.len(), 19);
        for pair in letters.windows(2) {
            assert!(pair[1].2 > pair[0].2, "left to right");
        }
    }

    #[test]
    fn every_lit_cell_is_drawn_and_diagonals_join() {
        for ch in ('A'..='Z').chain('0'..='9').chain("-:.!?/+%'".chars()) {
            let g = glyph(ch);
            let s = strokes(g);
            for row in 0..ROWS as i32 {
                for col in 0..COLS {
                    if lit(g, row, col) {
                        assert!(
                            s.iter().any(|(a, b)| *a == (row, col) || *b == (row, col)),
                            "{ch} {row} {col}"
                        );
                    }
                }
            }
        }
        // The V's point joins its arms diagonally.
        let v = strokes(glyph('V'));
        assert!(v.contains(&((5, 1), (6, 2))));
        // A full stop is one dot.
        assert_eq!(strokes(glyph('.')), vec![((6, 2), (6, 2))]);
        assert_eq!(glyph('~'), [0; ROWS]);
    }
}
