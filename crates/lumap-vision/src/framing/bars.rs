//! Black bars in the camera's picture. A phone that stands upright sends an upright picture
//! inside a wide one, with nothing but black to the left and right of it: most of the camera's
//! pixels then see nothing, and each one left has to cover more of the wall.
//!
//! A bar is flat: the same near-black in the photo with the projector white and in the one with
//! it black, from one end of the picture to the other, alike on both sides, with a straight end
//! where the picture starts. A dark room is not: the projector's light does not reach the top
//! and the bottom of the picture there, or the dark ends at another place on each side.

use crate::image::Gray;

/// The brightest a bar may be. Some cameras send their black as 16.
const NEAR_BLACK: u8 = 20;
/// How far a pixel may be from its bar's own black: what a compressed picture adds.
const FLAT: u8 = 4;
/// Share of a column (or a row) that has to be flat for it to belong to a bar.
const WHOLE: f64 = 0.98;
/// Each bar is more than this share of the picture's width (or height).
const LEAST: f64 = 0.10;
/// How far the two bars may differ, as a share of the picture's width (or height).
const ALIKE: f64 = 0.02;
/// Where the picture starts, this share of the rows is lit, in both photos.
const STARTS: f64 = 0.4;
/// A flat strip this share of the picture along the other sides means a dark room round a
/// light, not bars.
const ROOM: f64 = 0.03;
/// The most places looked at along a column or a row.
const LOOKS: u32 = 180;

/// Black bars along two opposite sides of the camera's picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bars {
    /// The share of the picture both bars take up together.
    pub share: f64,
    /// True when the picture between them is taller than it is wide: the phone stands upright.
    pub upright: bool,
}

impl Bars {
    /// What to do about them, in words.
    pub fn advice(&self) -> String {
        let much = if self.share > 0.5 {
            "more than half"
        } else if self.share > 1.0 / 3.0 {
            "more than a third"
        } else if self.share > 0.25 {
            "more than a quarter"
        } else {
            "more than a fifth"
        };
        if self.upright {
            "The camera's picture is upright. Turn the phone on its side.".into()
        } else {
            format!(
                "Black bars take up {much} of the camera's picture. Set the camera app to its \
                 widest picture, so that all of it sees the wall."
            )
        }
    }
}

/// The black bars in a camera's photos of the projector white and black, when there are any.
/// The same photo twice asks it of one picture.
pub fn bars(white: &Gray, black: &Gray) -> Option<Bars> {
    if (white.width, white.height) != (black.width, black.height) {
        return None;
    }
    bars_of(white.width, white.height, |x, y| {
        (white.get(x, y), black.get(x, y))
    })
}

/// [`bars`] of a `width` by `height` picture whose pixels `at` gives, white photo first.
pub fn bars_of(width: u32, height: u32, at: impl Fn(u32, u32) -> (u8, u8)) -> Option<Bars> {
    if width < 32 || height < 32 {
        return None;
    }
    if let Some(share) = pair(width, height, &at) {
        let between = f64::from(width) * (1.0 - share);
        return Some(Bars {
            share,
            upright: between < f64::from(height),
        });
    }
    pair(height, width, &|x, y| at(y, x)).map(|share| Bars {
        share,
        upright: false,
    })
}

/// The share of the picture two bars at the left and right end take up.
fn pair(width: u32, height: u32, at: &impl Fn(u32, u32) -> (u8, u8)) -> Option<f64> {
    let level = at(0, height / 2);
    if level.0.max(level.1) > NEAR_BLACK {
        return None;
    }
    let flat = |(w, b): (u8, u8)| w.abs_diff(level.0) <= FLAT && b.abs_diff(level.1) <= FLAT;
    let column = |x: u32| share_of(height, |y| flat(at(x, y)));
    let row = |y: u32| share_of(width, |x| flat(at(x, y)));
    let half = width / 2;
    let left = (0..half).take_while(|&x| column(x) >= WHOLE).count() as u32;
    // Nothing on this side, or black all over: most pictures end here.
    if f64::from(left) <= f64::from(width) * LEAST || left >= half {
        return None;
    }
    let right = (0..half)
        .take_while(|&x| column(width - 1 - x) >= WHOLE)
        .count() as u32;
    let alike = f64::from(left.abs_diff(right)) <= (f64::from(width) * ALIKE).max(2.0);
    if f64::from(right) <= f64::from(width) * LEAST || right >= half || !alike {
        return None;
    }
    // The dark goes all the way round: a light in a dark room.
    let edge = ((f64::from(height) * ROOM).ceil() as u32).max(2);
    if row(edge - 1) >= WHOLE || row(height - edge) >= WHOLE {
        return None;
    }
    // The picture starts at once, all along the bar, whatever the projector shows.
    let starts = |x: u32| {
        let lit = share_of(height, |y| at(x, y).0 > level.0.saturating_add(FLAT));
        let seen = share_of(height, |y| at(x, y).1 > level.1.saturating_add(FLAT));
        lit >= STARTS && seen >= STARTS
    };
    if !starts((left + 2).min(width - 1)) || !starts(width.saturating_sub(right + 3)) {
        return None;
    }
    Some(f64::from(left + right) / f64::from(width))
}

/// The share of `0..n`, looked at in even steps, for which `is` holds.
fn share_of(n: u32, is: impl Fn(u32) -> bool) -> f64 {
    let step = n.div_ceil(LOOKS).max(1) as usize;
    let (mut all, mut yes) = (0u32, 0u32);
    for i in (0..n).step_by(step) {
        all += 1;
        yes += u32::from(is(i));
    }
    f64::from(yes) / f64::from(all.max(1))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::framing::{check, Problem};

    /// A lit room as an upright phone sends it: 320 by 180, the picture in columns
    /// `from..to`, the projector's light inside it.
    fn phone(from: u32, to: u32) -> (Gray, Gray) {
        let wall = |x: u32, y: u32| 60 + ((x * 7 + y * 3) % 40) as u8;
        let black = Gray::from_fn(320, 180, |x, y| {
            if (from..to).contains(&x) {
                wall(x, y)
            } else {
                2
            }
        });
        let white = Gray::from_fn(320, 180, |x, y| {
            let lit = (from + 10..to - 10).contains(&x) && (40..140).contains(&y);
            match ((from..to).contains(&x), lit) {
                (true, true) => wall(x, y) + 110,
                (true, false) => wall(x, y),
                (false, _) => 3,
            }
        });
        (white, black)
    }

    #[test]
    fn an_upright_phone_is_told_to_lie_on_its_side() {
        // 110 of 320 columns black on each side: 0.69 of the picture.
        let (white, black) = phone(110, 210);
        let found = bars(&white, &black).unwrap();
        assert!((found.share - 0.6875).abs() < 0.01, "{}", found.share);
        assert!(found.upright);
        assert_eq!(
            found.advice(),
            "The camera's picture is upright. Turn the phone on its side."
        );
        // One picture is enough to say it, before anything is projected.
        assert_eq!(bars(&black, &black), Some(found));
        // It is said first, pauses so the scan sheet explains it, and still allows Scan anyway.
        let framing = check(&white, &black);
        assert_eq!(framing.problems.first(), Some(&Problem::Bars(found)));
        assert_eq!(framing.bars(), Some(found.advice()));
        assert!(!framing.good(), "{:?}", framing.problems);
        assert!(Problem::Bars(found).pauses() && !Problem::Bars(found).is_blocking());
    }

    #[test]
    fn bars_round_a_wide_picture_ask_for_a_wider_one_instead() {
        // 40 columns on each side: 240 by 180 is 4 to 3, and turning the phone would not help.
        let (white, black) = phone(40, 280);
        let found = bars(&white, &black).unwrap();
        assert!((found.share - 0.25).abs() < 0.01 && !found.upright);
        assert!(found
            .advice()
            .starts_with("Black bars take up more than a fifth"));
        // Above and below too.
        let (tall, wide) = (
            Gray::from_fn(180, 320, |x, y| white.get(y, x)),
            Gray::from_fn(180, 320, |x, y| black.get(y, x)),
        );
        assert!(!bars(&tall, &wide).unwrap().upright);
        // 20 of 320 is no bar to speak of.
        let (white, black) = phone(20, 300);
        assert_eq!(bars(&white, &black), None);
    }

    #[test]
    fn a_dark_room_has_no_bars() {
        let room = |rect: [u32; 4], leak: u8, night: u8| {
            let inside =
                |x: u32, y: u32| x >= rect[0] && x < rect[2] && y >= rect[1] && y < rect[3];
            (
                Gray::from_fn(320, 180, |x, y| if inside(x, y) { 180 } else { night }),
                Gray::from_fn(320, 180, |x, y| if inside(x, y) { leak } else { night }),
            )
        };
        // The light in the middle of a black room, the dark as wide on both sides.
        for rect in [[80, 45, 240, 135], [80, 20, 240, 170], [100, 60, 220, 180]] {
            for leak in [2, 12] {
                let (white, black) = room(rect, leak, 2);
                assert_eq!(bars(&white, &black), None, "{rect:?} {leak}");
            }
        }
        // Off the top and the bottom of the picture, the dark not the same on both sides...
        let (white, black) = room([60, 0, 230, 180], 12, 2);
        assert_eq!(bars(&white, &black), None);
        // ...or the same, in a room where a black projector shows nothing.
        let (white, black) = room([80, 0, 240, 180], 2, 2);
        assert_eq!(bars(&white, &black), None);
        // Black all over, and photos of two sizes.
        let night = Gray::from_fn(320, 180, |_, _| 3);
        assert_eq!(bars(&night, &night), None);
        assert_eq!(bars(&night, &Gray::new(160, 90)), None);
    }
}
