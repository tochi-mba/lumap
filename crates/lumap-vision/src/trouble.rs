//! Where a scan could not read the wall, and why.
//!
//! A scan's totals hide its holes. On a test rig a white bowl took up a sixtieth of the
//! camera's picture: the phone, exposing for a dark room, clipped it to white, so a stripe and
//! its inverse looked the same there and almost nothing on it decoded, while the scan as a
//! whole reported itself fine. A hollow or glossy thing fails another way: light bounces
//! around inside it and the fine stripes blur into grey. This looks at the camera's picture
//! in squares and names the areas where either happened, so the person scanning knows which
//! object to dim, light differently or scan again close-up.

use crate::Gray;

/// The side of the squares the picture is looked at in, in camera pixels.
pub const CELL: u32 = 32;
/// A camera pixel at or above this under the white pattern is clipped.
pub const CLIPPED: u8 = 250;
/// A square is clipped when this share of its lit pixels are.
pub const CLIPPED_SHARE: f64 = 0.3;
/// A square is blurred when this many more of its finest stripe pairs went unread than is
/// usual for the scan.
pub const BLURRED_MORE: u32 = 2;
/// A square counts when this share of it is lit by the projector.
const LIT_SHARE: f64 = 0.06;
/// The most areas named.
pub const MOST: usize = 6;
/// A pixel the projector does not light, in the `unread` picture.
pub const UNLIT: u8 = 255;

/// What went wrong in an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The camera's picture is clipped white there.
    Clipped,
    /// The fine stripes did not read there.
    Blurred,
}

/// An area of the camera's picture the scan could not read well.
#[derive(Debug, Clone, PartialEq)]
pub struct Trouble {
    /// What went wrong.
    pub kind: Kind,
    /// The area's box in camera pixels: left, top, width, height.
    pub area: [u32; 4],
    /// The share of its lit pixels that are clipped, 0 to 1.
    pub clipped: f64,
    /// How many of the finest stripe pairs went unread there (the worse axis), typically.
    pub unread: u32,
    /// How many are unread over the scan as a whole, typically.
    pub usual: u32,
}

impl Trouble {
    /// The area and what to do about it, in a sentence or two.
    pub fn say(&self) -> String {
        let [x, y, w, h] = self.area;
        let at = format!(
            "An area {w} by {h} around camera pixel ({}, {})",
            x + w / 2,
            y + h / 2
        );
        match self.kind {
            Kind::Clipped => format!(
                "{at} is clipped to white over {:.0} % of it, so stripes could not be told \
                 apart there. Something bright is over-exposed: give the room a little light \
                 so the camera exposes lower, or scan that object again close-up with dimmer \
                 stripes.",
                self.clipped * 100.0
            ),
            Kind::Blurred => format!(
                "{at} did not read its finest {} stripe pairs (the scan as a whole misses \
                 {}). Light spreads there: a hollow, a gloss or soft focus. Expect shapes on \
                 it to be {} projector pixels out, or scan it again close-up.",
                self.unread,
                self.usual,
                1u32 << self.unread.min(12)
            ),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Cell {
    lit: u32,
    clipped: u32,
    unread: u32,
    kind: Option<Kind>,
}

fn middle(mut values: Vec<u32>) -> u32 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    values[values.len() / 2]
}

/// The areas of a scan that read badly, biggest first. `white` is the camera's picture with
/// the projector white; `unread` has, for every camera pixel, how many of its finest stripe
/// pairs went unread on the worse axis, or [`UNLIT`] where the projector does not light it.
pub fn troubles(white: &Gray, unread: &[u8]) -> Vec<Trouble> {
    let (w, h) = (white.width, white.height);
    if w == 0 || h == 0 || unread.len() != white.data.len() {
        return Vec::new();
    }
    let (cols, rows) = (w.div_ceil(CELL) as usize, h.div_ceil(CELL) as usize);
    let mut cells = vec![Cell::default(); cols * rows];
    let mut per_cell: Vec<Vec<u32>> = vec![Vec::new(); cells.len()];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if unread[i] == UNLIT {
                continue;
            }
            let c = (y / CELL) as usize * cols + (x / CELL) as usize;
            cells[c].lit += 1;
            if white.data[i] >= CLIPPED {
                cells[c].clipped += 1;
            }
            per_cell[c].push(u32::from(unread[i]));
        }
    }
    let enough = (f64::from(CELL * CELL) * LIT_SHARE) as u32;
    for (cell, values) in cells.iter_mut().zip(per_cell) {
        cell.unread = middle(values);
    }
    let usual = middle(
        cells
            .iter()
            .filter(|c| c.lit >= enough)
            .map(|c| c.unread)
            .collect(),
    );
    for cell in &mut cells {
        if cell.lit < enough {
            continue;
        }
        cell.kind = if f64::from(cell.clipped) >= f64::from(cell.lit) * CLIPPED_SHARE {
            Some(Kind::Clipped)
        } else if cell.unread >= usual + BLURRED_MORE {
            Some(Kind::Blurred)
        } else {
            None
        };
    }
    // Squares of one kind that touch are one area.
    let mut seen = vec![false; cells.len()];
    let mut found = Vec::new();
    for start in 0..cells.len() {
        let Some(kind) = cells[start].kind else {
            continue;
        };
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        let (mut lit, mut clipped, mut unread) = (0u32, 0u32, Vec::new());
        while let Some(c) = stack.pop() {
            let (cx, cy) = (c % cols, c / cols);
            (x0, y0, x1, y1) = (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy));
            lit += cells[c].lit;
            clipped += cells[c].clipped;
            unread.push(cells[c].unread);
            let mut visit = |n: usize| {
                if !seen[n] && cells[n].kind == Some(kind) {
                    seen[n] = true;
                    stack.push(n);
                }
            };
            if cx > 0 {
                visit(c - 1);
            }
            if cx + 1 < cols {
                visit(c + 1);
            }
            if cy > 0 {
                visit(c - cols);
            }
            if cy + 1 < rows {
                visit(c + cols);
            }
        }
        let (left, top) = (x0 as u32 * CELL, y0 as u32 * CELL);
        let right = ((x1 as u32 + 1) * CELL).min(w);
        let bottom = ((y1 as u32 + 1) * CELL).min(h);
        found.push((
            lit,
            Trouble {
                kind,
                area: [left, top, right - left, bottom - top],
                clipped: f64::from(clipped) / f64::from(lit.max(1)),
                unread: middle(unread),
                usual,
            },
        ));
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().take(MOST).map(|(_, t)| t).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 320 by 192 camera picture: lit everywhere from x = 32 on, at grey 120 with the
    /// finest pair unread, except where `spoil` says otherwise.
    fn scan(spoil: impl Fn(u32, u32) -> Option<(u8, u8)>) -> (Gray, Vec<u8>) {
        let (w, h) = (320, 192);
        let mut white = Gray::new(w, h);
        let mut unread = vec![UNLIT; (w * h) as usize];
        for y in 0..h {
            for x in 32..w {
                let (level, missed) = spoil(x, y).unwrap_or((120, 1));
                white.set(x, y, level);
                unread[(y * w + x) as usize] = missed;
            }
        }
        (white, unread)
    }

    #[test]
    fn a_scan_that_read_evenly_has_no_trouble() {
        let (white, unread) = scan(|_, _| None);
        assert_eq!(troubles(&white, &unread), []);
        assert_eq!(troubles(&white, &unread[1..]), [], "unlike sizes");
        assert_eq!(troubles(&Gray::default(), &[]), []);
    }

    #[test]
    fn a_clipped_object_and_a_blurred_one_are_each_named_with_their_place() {
        let (white, unread) = scan(|x, y| {
            if (96..160).contains(&x) && (64..128).contains(&y) {
                // A white bowl: clipped, and nothing fine read.
                Some((253, 5))
            } else if (224..256).contains(&x) && (32..64).contains(&y) {
                // A hollow: not clipped, the three finest pairs lost.
                Some((140, 4))
            } else {
                None
            }
        });
        let found = troubles(&white, &unread);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].kind, Kind::Clipped);
        assert_eq!(found[0].area, [96, 64, 64, 64]);
        assert!(found[0].clipped > 0.99);
        assert_eq!(found[1].kind, Kind::Blurred);
        assert_eq!(found[1].area, [224, 32, 32, 32]);
        assert_eq!((found[1].unread, found[1].usual), (4, 1));
        let said = found[0].say();
        assert!(
            said.contains("(128, 96)") && said.contains("100 %"),
            "{said}"
        );
        let said = found[1].say();
        assert!(
            said.contains("finest 4") && said.contains("16 projector"),
            "{said}"
        );
    }

    #[test]
    fn a_few_clipped_pixels_and_unlit_squares_are_not_trouble() {
        // A glint: a tenth of one square.
        let (white, unread) = scan(|x, y| (x % 32 < 10 && y < 10 && x < 64).then_some((255, 1)));
        assert_eq!(troubles(&white, &unread), []);
        // Nothing lit at all.
        let dark = Gray::new(64, 64);
        assert_eq!(troubles(&dark, &vec![UNLIT; 64 * 64]), []);
    }

    #[test]
    fn only_the_biggest_few_are_named() {
        // Clipped squares on a checkerboard never touch: each is an area of its own.
        let (white, unread) = scan(|x, y| ((x / 32 + y / 32) % 2 == 0).then_some((255, 1)));
        assert_eq!(troubles(&white, &unread).len(), MOST);
    }
}
