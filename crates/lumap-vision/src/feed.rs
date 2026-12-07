//! Is the camera sending a picture of the room at all? A phone streamed as a webcam sends a
//! loading spinner on black while it connects and a crossed-out phone on black when its camera
//! is paused or the link drops. Both are a small drawing on a dead-flat dark background, which
//! no real camera picture is: a sensor always shows something where light falls.

/// Side of the cells the picture is judged in, in pixels.
const CELL: u32 = 16;
/// Step between the pixels sampled inside a cell.
const STEP: u32 = 4;
/// A cell whose samples differ by no more than this is flat.
const FLAT: u8 = 3;
/// A flat cell no brighter than this is dead: nothing of the room shows in it.
const DARK: u8 = 24;

/// Liveliness below which a picture is blank: a placeholder, a covered lens, or a camera that
/// sees nothing lit. A loading spinner or a paused-camera icon lights well under this share.
pub const BLANK: f64 = 0.03;

/// The share of an RGBA picture that shows something: cells that are neither flat nor dark.
/// Around 0 for a placeholder screen or a covered lens; a lit wall counts wherever it is lit,
/// even where the camera clips it to plain white.
pub fn liveliness(width: u32, height: u32, rgba: &[u8]) -> f64 {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return 0.0;
    }
    let luma = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        ((u32::from(rgba[i]) * 54 + u32::from(rgba[i + 1]) * 183 + u32::from(rgba[i + 2]) * 19)
            >> 8) as u8
    };
    let (mut cells, mut alive) = (0u32, 0u32);
    for cy in (0..height).step_by(CELL as usize) {
        for cx in (0..width).step_by(CELL as usize) {
            let (mut lo, mut hi) = (u8::MAX, u8::MIN);
            for y in (cy..(cy + CELL).min(height)).step_by(STEP as usize) {
                for x in (cx..(cx + CELL).min(width)).step_by(STEP as usize) {
                    let l = luma(x as usize, y as usize);
                    lo = lo.min(l);
                    hi = hi.max(l);
                }
            }
            cells += 1;
            if hi > DARK || hi - lo > FLAT {
                alive += 1;
            }
        }
    }
    f64::from(alive) / f64::from(cells.max(1))
}

/// True when the picture is a placeholder or shows nothing lit.
pub fn is_blank(width: u32, height: u32, rgba: &[u8]) -> bool {
    liveliness(width, height, rgba) < BLANK
}

/// True when no camera is behind the picture: it is black through and through, or black but for
/// a small drawing with hard edges (a loading spinner, the crossed-out phone of a paused
/// camera). A phone streamed as a webcam sends these once its camera has stopped (too hot,
/// taken by another app, put away), and can go on sending them until the stream is opened
/// afresh. A dark room is not this: a sensor grains its picture, and whatever is lit glows
/// into the dark around it. On a test rig a room at night was exactly black over a quarter of
/// the picture; the paused sign over ninety-nine hundredths of it, with nothing dim at all.
pub fn is_dead(width: u32, height: u32, rgba: &[u8]) -> bool {
    drawing(width, height, rgba).is_some()
}

/// True when the picture is a sign and not a room: black through and through but for a drawing
/// that is plainly there (a loading spinner, a padlock, a crossed-out phone). A phone streamed
/// as a webcam sends one while it connects, while it is locked and while its camera is paused.
/// Plain black can also be a camera in a dark room; this cannot, because whatever is bright in
/// a room glows into the dark around it. On a test rig the padlock lit one sample in eighty and
/// the spinner one in a hundred and fifty, each on exact black with nothing dim.
pub fn is_sign(width: u32, height: u32, rgba: &[u8]) -> bool {
    drawing(width, height, rgba).is_some_and(|(lit, samples)| lit > samples / 500)
}

/// For a dead picture (see [`is_dead`]): how many of its samples are lit, and how many samples
/// there are. `None` for a picture with a room in it.
fn drawing(width: u32, height: u32, rgba: &[u8]) -> Option<(usize, usize)> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return Some((0, 0));
    }
    // Every fourth pixel each way. The drawing may light what a blank picture may show, and
    // one sample in five hundred may be dim: the soft edge of a drawn line.
    let samples = h.div_ceil(STEP as usize) * w.div_ceil(STEP as usize);
    let (drawn_most, dim_most) = (samples as f64 * BLANK, samples / 500);
    let (mut drawn, mut dim) = (0usize, 0usize);
    for y in (0..h).step_by(STEP as usize) {
        for x in (0..w).step_by(STEP as usize) {
            let i = (y * w + x) * 4;
            let v = rgba[i].max(rgba[i + 1]).max(rgba[i + 2]);
            if v > 1 {
                drawn += 1;
                dim += usize::from(v <= DARK);
                if drawn as f64 > drawn_most || dim > dim_most {
                    return None;
                }
            }
        }
    }
    Some((drawn - dim, samples))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rgba;

    const W: u32 = 320;
    const H: u32 = 180;

    fn picture(f: impl Fn(u32, u32) -> u8) -> Rgba {
        Rgba::from_fn(W, H, |x, y| {
            let v = f(x, y);
            [v, v, v, 255]
        })
    }

    /// A white ring on black in the middle: the loading spinner a phone sends while connecting.
    fn spinner() -> Rgba {
        picture(|x, y| {
            let (dx, dy) = (f64::from(x) - 160.0, f64::from(y) - 90.0);
            let r = (dx * dx + dy * dy).sqrt();
            if (16.0..19.0).contains(&r) {
                255
            } else {
                0
            }
        })
    }

    #[test]
    fn placeholders_and_covered_lenses_are_blank() {
        let s = spinner();
        assert!(
            is_blank(W, H, &s.data),
            "spinner {}",
            liveliness(W, H, &s.data)
        );
        let black = picture(|_, _| 0);
        assert_eq!(liveliness(W, H, &black.data), 0.0);
        let murk = picture(|_, _| 16);
        assert!(
            is_blank(W, H, &murk.data),
            "a flat dark grey is still nothing"
        );
    }

    #[test]
    fn a_room_is_not_blank_even_where_the_camera_clips_the_light() {
        // A dark room with a projector's clipped white patch over a fifth of the picture.
        let lit = picture(|x, y| {
            if (100..220).contains(&x) && (40..140).contains(&y) {
                255
            } else {
                0
            }
        });
        let share = liveliness(W, H, &lit.data);
        assert!(share > 0.15, "{share}");
        // Sensor noise in a dim room: not flat, so not blank.
        let noisy = picture(|x, y| 8 + ((x * 7 + y * 13) % 11) as u8);
        assert!(!is_blank(W, H, &noisy.data));
        // A coarse stripe pattern lights half the patch: still far from blank.
        let stripes = picture(|x, y| {
            if (100..160).contains(&x) && (40..140).contains(&y) {
                255
            } else {
                0
            }
        });
        assert!(liveliness(W, H, &stripes.data) > 2.0 * BLANK);
    }

    #[test]
    fn broken_pictures_count_as_blank() {
        assert_eq!(liveliness(0, 0, &[]), 0.0);
        assert_eq!(liveliness(4, 4, &[0; 8]), 0.0, "too few bytes");
        assert!(is_dead(0, 0, &[]));
        assert!(is_dead(4, 4, &[0; 8]), "too few bytes");
    }

    #[test]
    fn only_a_picture_black_through_and_through_is_dead() {
        let black = picture(|_, _| 0);
        assert!(is_dead(W, H, &black.data));
        assert!(is_dead(2, 2, &[0, 1, 0, 255].repeat(4)), "a tiny picture");
        // A loading spinner or a paused sign: a small hard-edged drawing on black.
        let s = spinner();
        assert!(is_blank(W, H, &s.data) && is_dead(W, H, &s.data));
        assert!(is_sign(W, H, &s.data), "and plainly a drawing");
        assert!(
            !is_sign(W, H, &black.data),
            "plain black may be a dark room"
        );
        // One hot pixel on black is no drawing.
        let speck = picture(|x, y| if (x, y) == (160, 88) { 255 } else { 0 });
        assert!(is_dead(W, H, &speck.data) && !is_sign(W, H, &speck.data));
        // A dark room is grainy, a covered lens rarely quite black.
        let grain = picture(|x, y| ((x * 7 + y * 13) % 5) as u8);
        assert!(!is_dead(W, H, &grain.data));
        let murk = picture(|_, _| 3);
        assert!(!is_dead(W, H, &murk.data));
        // One small light in a room too dark for the camera glows into the black around it.
        let lamp = picture(|x, y| {
            let (dx, dy) = (f64::from(x) - 200.0, f64::from(y) - 60.0);
            (255.0 * (-(dx * dx + dy * dy) / 40.0).exp()) as u8
        });
        assert!(!is_dead(W, H, &lamp.data));
        // A projector lighting a wall in the dark is far too much picture to be a drawing.
        let wall = picture(|x, y| {
            if (100..220).contains(&x) && (40..140).contains(&y) {
                255
            } else {
                0
            }
        });
        assert!(!is_dead(W, H, &wall.data));
        assert!(!is_sign(W, H, &wall.data) && !is_sign(W, H, &lamp.data));
        assert!(!is_sign(0, 0, &[]), "no picture at all is not a sign");
    }
}
