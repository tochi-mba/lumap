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
    }
}
