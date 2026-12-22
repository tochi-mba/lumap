//! The date and time some cameras write into the corner of their picture.

use crate::letters::glyph;

/// Writes the stamp of photo `number` into a picture of `size` through `set`, which is given a
/// pixel's number and its level: white letters on a black ground a dot wider than they are.
pub(super) fn draw(size: (u32, u32), number: u64, mut set: impl FnMut(usize, u8)) {
    let text = format!("2026-01-01 20:{:02}:{:02}", number / 60 % 60, number % 60);
    let dot = (size.1 / 180).max(1);
    let (wide, high) = (text.len() as u32 * 6 + 1, 9);
    let (Some(left), Some(top)) = (
        size.0.checked_sub((wide + 4) * dot),
        size.1.checked_sub((high + 4) * dot),
    ) else {
        return;
    };
    let rows: Vec<[u8; 7]> = text.chars().map(|c| glyph(c).unwrap_or_default()).collect();
    for y in 0..high * dot {
        for x in 0..wide * dot {
            let (column, row) = (x / dot, y / dot);
            let on = column > 0 && (1..8).contains(&row) && {
                let (letter, bit) = ((column - 1) / 6, (column - 1) % 6);
                bit < 5 && rows[letter as usize][row as usize - 1] >> (4 - bit) & 1 == 1
            };
            let at = (top + y) * size.0 + left + x;
            set(at as usize, if on { 255 } else { 0 });
        }
    }
}
