//! A line of text as a picture of how much of each pixel its letters cover, for something that
//! puts words on the wall in its own light.

use crate::companion::bold_font;
use ab_glyph::{point, Font, PxScale, ScaleFont};

/// How far apart the letters stand, over what the font says, in ems: read from across a room.
const TRACK: f32 = 0.06;

/// `text` in lumap's bold font at `size` pixels: the width and height of the picture and one
/// byte a pixel. Empty for no text; a character the font lacks is left out.
#[must_use]
pub fn letters(text: &str, size: f32) -> (u32, u32, Vec<u8>) {
    let Some(font) = bold_font().filter(|_| size.is_finite() && size >= 1.0) else {
        return (0, 0, Vec::new());
    };
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut pen = 1.0;
    let mut last = None;
    let mut placed = Vec::new();
    for c in text.trim().chars() {
        let id = scaled.glyph_id(c);
        if id.0 == 0 {
            continue;
        }
        if let Some(last) = last {
            pen += scaled.kern(last, id) + TRACK * size;
        }
        placed.push(id.with_scale_and_position(scale, point(pen, scaled.ascent())));
        pen += scaled.h_advance(id);
        last = Some(id);
    }
    if placed.is_empty() {
        return (0, 0, Vec::new());
    }
    let (w, h) = (pen.ceil() as u32 + 1, scaled.height().ceil() as u32 + 1);
    let mut mask = vec![0u8; w as usize * h as usize];
    for outline in placed.into_iter().filter_map(|g| font.outline_glyph(g)) {
        let from = outline.px_bounds().min;
        outline.draw(|x, y, covered| {
            let (x, y) = (from.x as i64 + i64::from(x), from.y as i64 + i64::from(y));
            if (0..i64::from(w)).contains(&x) && (0..i64::from(h)).contains(&y) {
                let at = &mut mask[y as usize * w as usize + x as usize];
                *at = (*at).max((covered.clamp(0.0, 1.0) * 255.0) as u8);
            }
        });
    }
    (w, h, mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_cover_some_pixels_and_no_text_is_no_picture() {
        let (w, h, mask) = letters("Tall panel", 16.0);
        assert!(w > 40 && (14..30).contains(&h), "{w} by {h}");
        assert_eq!(mask.len(), (w * h) as usize);
        assert!(mask.contains(&255) && mask.contains(&0));
        let (wider, _, _) = letters("Tall panel, left", 16.0);
        assert!(wider > w);
        for (text, size) in [("", 16.0), ("  ", 16.0), ("a", 0.0), ("a", f32::NAN)] {
            assert_eq!(letters(text, size), (0, 0, Vec::new()));
        }
    }
}
