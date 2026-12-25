//! The black bars of a picture told at a glance: from a few hundred of its pixels, read where
//! they are, whatever its size.
//!
//! [`super::bars`] reads every pixel to cut a picture to the very line, which is worth it once,
//! when somebody asks. Knowing every few seconds, on the thread that draws, whether a phone was
//! turned needs no such line.

use super::view::{BAR_DARK, ROOM_LIT};
use super::Bars;
use crate::Frame;

/// Pixels looked at across and down.
const ACROSS: usize = 32;
const DOWN: usize = 18;

/// The black bars of a picture `size` big, to about a thirtieth of its side, where `luma` says
/// how bright (0 to 255) the pixel at a column and row is. It is asked 576 times.
pub fn bars_at_a_glance(size: (u32, u32), luma: impl Fn(u32, u32) -> u32) -> Bars {
    let (w, h) = size;
    if w == 0 || h == 0 {
        return Bars::Unknown;
    }
    // The middle of the `i`th of `of` equal parts of a side.
    let middle = |i: usize, of: usize, side: u32| {
        ((2 * i as u64 + 1) * u64::from(side) / (2 * of as u64)) as u32
    };
    let mut seen = [[0; ACROSS]; DOWN];
    for (y, line) in seen.iter_mut().enumerate() {
        for (x, v) in line.iter_mut().enumerate() {
            *v = luma(middle(x, ACROSS, w), middle(y, DOWN, h));
        }
    }
    // One lit pixel does not make a bar part of the room: a camera writes noise into it.
    let dark = |lit: usize, of: usize| lit * 16 <= of;
    let column = |x: usize| dark(seen.iter().filter(|l| l[x] > BAR_DARK).count(), DOWN);
    let row = |y: usize| dark(seen[y].iter().filter(|v| **v > BAR_DARK).count(), ACROSS);
    let left = (0..ACROSS).take_while(|&x| column(x)).count();
    let top = (0..DOWN).take_while(|&y| row(y)).count();
    if left == ACROSS || top == DOWN {
        return Bars::Unknown;
    }
    let right = (0..ACROSS).rev().take_while(|&x| column(x)).count();
    let bottom = (0..DOWN).rev().take_while(|&y| row(y)).count();
    // A phone's bars are about as wide on either side; a dark corner has no fellow.
    let room = |a: usize, b: usize, of: usize| {
        let pair = a.min(b) > 0 && a.abs_diff(b) <= 1 && of - a - b >= of / 5;
        if pair {
            (a, of - b)
        } else {
            (0, of)
        }
    };
    let ((l, r), (t, b)) = (room(left, right, ACROSS), room(top, bottom, DOWN));
    let lit: u32 = seen[t..b].iter().flat_map(|line| &line[l..r]).sum();
    if lit < ROOM_LIT * ((r - l) * (b - t)) as u32 {
        return Bars::Unknown;
    }
    if (l, t, r, b) == (0, 0, ACROSS, DOWN) {
        return Bars::None;
    }
    let edge = |i: usize, of: usize, side: u32| (i as u64 * u64::from(side) / of as u64) as u32;
    Bars::Room([
        edge(l, ACROSS, w),
        edge(t, DOWN, h),
        edge(r, ACROSS, w),
        edge(b, DOWN, h),
    ])
}

/// [`bars_at_a_glance`] of a camera's picture. Nothing of it is copied.
pub fn glance(frame: &Frame) -> Bars {
    let across = frame.width as usize;
    if frame.rgba.len() < across * frame.height as usize * 4 {
        return Bars::Unknown;
    }
    bars_at_a_glance((frame.width, frame.height), |x, y| {
        let i = (y as usize * across + x as usize) * 4;
        let p = &frame.rgba[i..i + 3];
        (u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8
    })
}

#[cfg(test)]
mod tests {
    use super::super::bars;
    use super::*;
    use std::cell::Cell;

    /// `size` of a grey room in `room` (left, top, right, bottom), dark round it.
    fn boxed(size: (u32, u32), [l, t, r, b]: [u32; 4]) -> Frame {
        Frame::from_fn(size.0, size.1, |x, y| {
            if (l..r).contains(&x) && (t..b).contains(&y) {
                [120, 110, 100, 255]
            } else {
                [3, 3, 3, 255]
            }
        })
    }

    #[test]
    fn a_4k_picture_costs_no_more_looks_than_a_small_one() {
        for size in [(16, 16), (320, 180), (3840, 2160)] {
            let looks = Cell::new(0);
            let found = bars_at_a_glance(size, |x, y| {
                assert!(x < size.0 && y < size.1);
                looks.set(looks.get() + 1);
                90
            });
            assert_eq!(found, Bars::None);
            assert!(looks.get() <= 600, "{size:?}: {} pixels read", looks.get());
        }
    }

    #[test]
    fn a_glance_says_what_reading_every_pixel_does() {
        let size = (1280, 720);
        // The rig's phone; one held upright; bars above and below; no bars; a dark strip on one
        // side; a room in the dark.
        for room in [
            [388, 0, 893, 720],
            [440, 0, 840, 720],
            [0, 90, 1280, 630],
            [0, 0, 1280, 720],
            [200, 0, 1280, 720],
            [0, 0, 0, 0],
        ] {
            let frame = boxed(size, room);
            match (glance(&frame), bars(&frame)) {
                (Bars::Room(quick), Bars::Room(exact)) => {
                    for (q, e) in quick.into_iter().zip(exact) {
                        assert!(q.abs_diff(e) <= 40, "{quick:?} is not {exact:?}");
                    }
                    // A bar that is not there is not made up.
                    assert_eq!(quick.map(|v| v == 0), exact.map(|v| v == 0));
                }
                (quick, exact) => assert_eq!(quick, exact, "{room:?}"),
            }
        }
    }

    #[test]
    fn a_picture_with_nothing_to_tell_says_so() {
        assert_eq!(bars_at_a_glance((0, 90), |_, _| 200), Bars::Unknown);
        // One bright line in the dark: no room between bars.
        let line = Frame::from_fn(320, 180, |x, _| [if x == 165 { 255 } else { 0 }; 4]);
        assert_eq!(glance(&line), Bars::Unknown);
        // Cut short on its way.
        let mut short = Frame::solid(320, 180, [90, 90, 90, 255]);
        short.rgba.truncate(1000);
        assert_eq!(glance(&short), Bars::Unknown);
    }
}
