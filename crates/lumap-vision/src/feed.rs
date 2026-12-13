//! Is the camera sending a picture of the room at all? A phone streamed as a webcam sends a
//! loading spinner on black while it connects and a crossed-out phone on black when its camera
//! is paused or the link drops. Both are a small drawing on a dead-flat dark background, which
//! no real camera picture is: a sensor always shows something where light falls.

pub use lumap_core::feed::{is_blank, is_dead, is_sign, liveliness, BLANK};

#[cfg(test)]
#[allow(clippy::float_cmp)]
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
