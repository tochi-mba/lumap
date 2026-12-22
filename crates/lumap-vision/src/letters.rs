//! Letters: words that fall out of the dark and land on the room's ledges ([`rain`]), the
//! shapes they are drawn with ([`face`]), and a small dot font of its own.

pub mod face;
pub mod rain;

pub use face::{Face, Shape};
pub use rain::LetterRain;

/// A compact 5×7 uppercase bitmap glyph, one five-bit row per byte (16 is the left column).
/// Every ASCII letter and digit has its own shape, as do the common marks; lower case falls
/// back to upper case and anything else has none.
pub fn glyph(c: char) -> Option<[u8; 7]> {
    let c = c.to_ascii_uppercase();
    if c.is_ascii_uppercase() {
        return Some(LETTERS[c as usize - 'A' as usize]);
    }
    if c.is_ascii_digit() {
        return Some(DIGITS[c as usize - '0' as usize]);
    }
    let g = match c {
        ' ' => [0; 7],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '\'' => [12, 4, 8, 0, 0, 0, 0],
        '"' => [10, 10, 0, 0, 0, 0, 0],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        ';' => [0, 12, 12, 0, 12, 4, 8],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '/' => [0, 1, 2, 4, 8, 16, 0],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '#' => [10, 10, 31, 10, 31, 10, 10],
        '*' => [0, 4, 21, 14, 21, 4, 0],
        _ => return None,
    };
    Some(g)
}

/// `A` to `Z`.
const LETTERS: [[u8; 7]; 26] = [
    [14, 17, 17, 31, 17, 17, 17],
    [30, 17, 17, 30, 17, 17, 30],
    [14, 17, 16, 16, 16, 17, 14],
    [28, 18, 17, 17, 17, 18, 28],
    [31, 16, 16, 30, 16, 16, 31],
    [31, 16, 16, 30, 16, 16, 16],
    [14, 17, 16, 23, 17, 17, 15],
    [17, 17, 17, 31, 17, 17, 17],
    [31, 4, 4, 4, 4, 4, 31],
    [7, 2, 2, 2, 2, 18, 12],
    [17, 18, 20, 24, 20, 18, 17],
    [16, 16, 16, 16, 16, 16, 31],
    [17, 27, 21, 21, 17, 17, 17],
    [17, 25, 21, 19, 17, 17, 17],
    [14, 17, 17, 17, 17, 17, 14],
    [30, 17, 17, 30, 16, 16, 16],
    [14, 17, 17, 17, 21, 18, 13],
    [30, 17, 17, 30, 20, 18, 17],
    [15, 16, 16, 14, 1, 1, 30],
    [31, 4, 4, 4, 4, 4, 4],
    [17, 17, 17, 17, 17, 17, 14],
    [17, 17, 17, 17, 17, 10, 4],
    [17, 17, 17, 21, 21, 21, 10],
    [17, 17, 10, 4, 10, 17, 17],
    [17, 17, 10, 4, 4, 4, 4],
    [31, 1, 2, 4, 8, 16, 31],
];

/// `0` to `9`.
const DIGITS: [[u8; 7]; 10] = [
    [14, 17, 19, 21, 25, 17, 14],
    [4, 12, 4, 4, 4, 4, 14],
    [14, 17, 1, 2, 4, 8, 31],
    [31, 2, 4, 2, 1, 17, 14],
    [2, 6, 10, 18, 31, 2, 2],
    [31, 16, 30, 1, 1, 17, 14],
    [6, 8, 16, 30, 17, 17, 14],
    [31, 1, 2, 4, 8, 8, 8],
    [14, 17, 17, 14, 17, 17, 14],
    [14, 17, 17, 15, 1, 2, 12],
];
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_and_digit_has_its_own_glyph() {
        let chars: Vec<char> = ('A'..='Z').chain('0'..='9').collect();
        let shapes: Vec<[u8; 7]> = chars.iter().map(|&c| glyph(c).unwrap()).collect();
        for (i, a) in shapes.iter().enumerate() {
            assert!(a.iter().any(|&row| row != 0), "{} is blank", chars[i]);
            assert!(
                a.iter().all(|&row| row < 32),
                "{} is wider than 5",
                chars[i]
            );
            for (j, b) in shapes.iter().enumerate().skip(i + 1) {
                assert_ne!(a, b, "{} and {} share a glyph", chars[i], chars[j]);
            }
        }
        // The default poem draws its W and G, not a stand-in.
        let two = glyph('2').unwrap();
        for c in "THE WALL IS LISTENING TO YOU TONIGHT"
            .chars()
            .filter(|c| *c != ' ')
        {
            assert_ne!(glyph(c).unwrap(), two, "{c} drew as 2");
        }
        assert_eq!(glyph('w'), glyph('W'));
        assert!(glyph('.').is_some() && glyph('?').is_some() && glyph('~').is_none());
    }
}
