//! A still picture of square tags for the projector, and a reader that finds them in the
//! camera's picture: each tag says which projector pixels it covers, so one photo from anywhere
//! gives pairs of matched points, four a tag.
//!
//! There is no timing in it: the picture never changes, so a camera that runs late or stutters
//! reads it as well as a quick one. A tag is ten dots across: a light quiet edge one dot wide, a
//! dark border one dot wide, and six by six dots of its own pattern. The four corners of the
//! dark border are what is measured.
//!
//! Nothing shows the picture yet: this is the picture and the reader alone.

mod draw;
mod read;
#[cfg(test)]
mod tests;

use crate::physics::rng::mix;
use lumap_core::geom::Vec2;

/// Projector pixels to a dot: a tag is 100 pixels across, 19 by 10 of them on a 1920x1080
/// picture.
pub const DOT: u32 = 10;
/// Projector pixels to a dot for a camera that reads too few of the tags at [`DOT`]: a small
/// picture, or one in which the wall is small.
pub const LARGE_DOT: u32 = 16;
/// Dots across a tag, its quiet edge included.
const TILE: u32 = 10;
/// Dots across its pattern, which begins two dots in.
const PATTERN: u32 = 6;

/// Where the tags lie on one projector's picture, and what each looks like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagGrid {
    size: (u32, u32),
    dot: u32,
    across: u32,
    down: u32,
    /// The top-left pixel of the first tag: what the tags leave over is shared by both sides.
    first: (u32, u32),
    /// Every tag's pattern and its number, by pattern.
    codes: Vec<(u64, u32)>,
}

/// One tag as a camera sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tag {
    /// Its number: from 0, along the rows.
    pub number: u32,
    /// The corners of its dark border on the projector's picture: top-left, top-right,
    /// bottom-right, bottom-left. Continuous positions, a pixel's centre at `+0.5`.
    pub projector: [Vec2; 4],
    /// The same four corners in the camera's picture, in the same order however the camera is
    /// turned.
    pub camera: [Vec2; 4],
}

impl TagGrid {
    /// The tags of a picture of `size` pixels at `dot` pixels to a dot ([`DOT`] or
    /// [`LARGE_DOT`]). `None` when not one fits.
    #[must_use]
    pub fn new(size: (u32, u32), dot: u32) -> Option<Self> {
        let tile = dot.checked_mul(TILE).filter(|&t| t > 0)?;
        let (across, down) = (size.0 / tile, size.1 / tile);
        let count = across.checked_mul(down).filter(|&n| n > 0)?;
        let mut codes: Vec<(u64, u32)> = (0..count).map(|n| (pattern(dot, n), n)).collect();
        codes.sort_unstable();
        Some(Self {
            size,
            dot,
            across,
            down,
            first: ((size.0 - across * tile) / 2, (size.1 - down * tile) / 2),
            codes,
        })
    }

    /// How many tags lie across the picture and down it.
    #[must_use]
    pub fn counts(&self) -> (u32, u32) {
        (self.across, self.down)
    }

    /// The top-left pixel of tag `number`, its quiet edge included.
    fn origin(&self, number: u32) -> (u32, u32) {
        let tile = self.dot * TILE;
        (
            self.first.0 + number % self.across * tile,
            self.first.1 + number / self.across * tile,
        )
    }

    /// The corners of tag `number`'s dark border on the projector's picture.
    fn corners(&self, number: u32) -> [Vec2; 4] {
        let (x, y) = self.origin(number);
        let (near, far) = (self.dot, self.dot * (TILE - 1));
        let at = |dx: u32, dy: u32| Vec2::new(f64::from(x + dx), f64::from(y + dy));
        [at(near, near), at(far, near), at(far, far), at(near, far)]
    }
}

/// The pattern of a tag: 36 dots, along the rows from the lowest bit, a set bit a light dot.
///
/// The dots are a hash of the tag's number and size, so nothing needs a table. Nothing in the hash
/// keeps two tags apart: the test `no_two_tags_look_alike_however_they_are_turned` does, for the
/// picture sizes it lists, up to 3840x2160 (at least 4 dots however either is turned). The reader
/// wants all 36 right: 190 patterns out of 2^36 are far too few for a square thing in the room to
/// pass for one.
fn pattern(dot: u32, number: u32) -> u64 {
    mix((u64::from(dot) << 32) | u64::from(number)) >> (64 - PATTERN * PATTERN)
}
