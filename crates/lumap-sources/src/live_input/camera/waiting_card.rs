//! What a surface shows while the camera meant for it waits for a yes: a card that says so, so
//! whoever stands in front of the wall knows it is not broken and where to answer. It names
//! neither the camera nor its address: a wall is for everybody to read.

use crate::status::canvas::{Canvas, Ink, Rgb};
use crate::Frame;
use std::sync::{Arc, OnceLock};

const LIGHT: Rgb = [0.93, 0.93, 0.9];
const LINES: [&str; 2] = [
    "Nobody has said yes to this camera's address yet.",
    "Answer at the computer that runs lumap.",
];

/// The card, drawn once.
pub(super) fn card() -> Arc<Frame> {
    static CARD: OnceLock<Arc<Frame>> = OnceLock::new();
    Arc::clone(CARD.get_or_init(|| Arc::new(draw())))
}

fn draw() -> Frame {
    let mut canvas = Canvas::new(640, 360);
    canvas.rounded_outline(320.0, 180.0, 300.0, 150.0, 24.0, 3.0, Ink::new(LIGHT, 0.5));
    if let Some(font) = crate::banner::font() {
        let title = Ink::new(LIGHT, 0.9);
        canvas.text(
            &font,
            "Waiting for you",
            (320.0, 135.0),
            60.0,
            0.5,
            0.0,
            title,
        );
        for (line, y) in LINES.into_iter().zip([208.0, 244.0]) {
            canvas.text(
                &font,
                line,
                (320.0, y),
                21.0,
                0.5,
                0.0,
                Ink::new(LIGHT, 0.7),
            );
        }
    }
    let mut frame = canvas.into_frame(0.8);
    // On black, as a camera's picture is: nothing beneath the surface shows through.
    for p in frame.rgba.chunks_exact_mut(4) {
        let alpha = u16::from(p[3]);
        for c in &mut p[..3] {
            *c = u8::try_from(u16::from(*c) * alpha / 255).unwrap_or(u8::MAX);
        }
        p[3] = 255;
    }
    frame
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_card_can_be_read_and_its_words_fit() {
        let card = card();
        assert_eq!((card.width, card.height), (640, 360));
        assert!(card.rgba.chunks_exact(4).all(|p| p[3] == 255));
        let lit = |y0: u32, y1: u32| {
            let row = |y: u32| (y * 640 + 40) as usize * 4..(y * 640 + 600) as usize * 4;
            let rows = (y0..y1).flat_map(|y| card.rgba[row(y)].chunks_exact(4));
            rows.filter(|p| p[0] > 120).count()
        };
        assert!(lit(100, 170) > 2000, "the title");
        assert!(lit(195, 222) > 500 && lit(231, 258) > 300, "the lines");
        let font = crate::banner::font().unwrap();
        for (words, size) in [
            ("Waiting for you", 60.0),
            (LINES[0], 21.0),
            (LINES[1], 21.0),
        ] {
            let wide = Canvas::measure(&font, words, size, 0.0);
            assert!(wide < 570.0, "{words}: {wide}");
        }
    }
}
