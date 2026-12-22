//! Drawing the tags as a picture for the projector.

use super::{pattern, TagGrid, PATTERN, TILE};
use crate::image::Gray;

impl TagGrid {
    /// The picture: dark tags on a ground of `light`, about half of it lit. How bright the
    /// projector may be is the caller's to say.
    #[must_use]
    pub fn draw(&self, light: u8) -> Gray {
        let mut out = Gray::from_fn(self.size.0, self.size.1, |_, _| light);
        for number in 0..self.across * self.down {
            let (left, top) = self.origin(number);
            let bits = pattern(self.dot, number);
            for y in 1..TILE - 1 {
                for x in 1..TILE - 1 {
                    if !lit(bits, x, y) {
                        self.fill(&mut out, (left + x * self.dot, top + y * self.dot));
                    }
                }
            }
        }
        out
    }

    /// Darkens the dot whose top-left pixel is `(left, top)`.
    fn fill(&self, out: &mut Gray, (left, top): (u32, u32)) {
        for y in top..top + self.dot {
            for x in left..left + self.dot {
                out.set(x, y, 0);
            }
        }
    }
}

/// Whether the dot at `(x, y)` of a tag, inside its quiet edge, is light: the border never is.
fn lit(bits: u64, x: u32, y: u32) -> bool {
    let inside = 2..2 + PATTERN;
    inside.contains(&x) && inside.contains(&y) && (bits >> ((y - 2) * PATTERN + x - 2)) & 1 == 1
}
