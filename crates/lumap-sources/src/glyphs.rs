//! Single letters of the app's own font as coverage, for whatever draws them one at a time (the
//! room effect Letters): how much of each pixel a letter covers, at a capital height in pixels.

use crate::banner;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};

/// One letter as a picture of how much of each pixel it covers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Glyph {
    /// The picture's width in pixels.
    pub wide: u32,
    /// The picture's height in pixels.
    pub tall: u32,
    /// How much of each pixel it covers, row by row, 0 to 255.
    pub cover: Vec<u8>,
    /// Where the picture's left edge is from where the letter starts, in pixels.
    pub left: f32,
    /// Where the picture's top is from the top of a capital, in pixels (negative above it).
    pub top: f32,
    /// How far on the next letter starts, in pixels.
    pub advance: f32,
}

/// The letter `c` in the app's semi-bold font, its capitals `cap` pixels tall. `None` for a
/// letter the font lacks or one with no ink, and for a size that is no size.
#[must_use]
pub fn bold(c: char, cap: f32) -> Option<Glyph> {
    letter(&banner::font()?, c, cap)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn letter(font: &FontRef<'_>, c: char, cap: f32) -> Option<Glyph> {
    let id = font.glyph_id(c);
    if id.0 == 0 || !cap.is_finite() || !(1.0..=1000.0).contains(&cap) {
        return None;
    }
    // How tall an H is at a size of 100 says what size makes capitals `cap` tall.
    let rule = font.glyph_id('H').with_scale(PxScale::from(100.0));
    let high = font.outline_glyph(rule)?.px_bounds().height();
    if high < 1.0 {
        return None;
    }
    let scale = PxScale::from(100.0 * cap / high);
    // The baseline is the foot of a capital, `cap` below its top.
    let placed = id.with_scale_and_position(scale, point(0.0, cap));
    let outline = font.outline_glyph(placed)?;
    let bounds = outline.px_bounds();
    let (wide, tall) = (bounds.width().ceil() as u32, bounds.height().ceil() as u32);
    let mut cover = vec![0u8; wide as usize * tall as usize];
    outline.draw(|x, y, k| {
        if x < wide && y < tall {
            cover[(y * wide + x) as usize] = (k.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    });
    Some(Glyph {
        wide,
        tall,
        cover,
        left: bounds.min.x,
        top: bounds.min.y,
        advance: font.as_scaled(scale).h_advance(id),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_as_tall_as_asked_with_smooth_sides() {
        let h = bold('H', 40.0).unwrap();
        assert!((39..=42).contains(&h.tall), "{}", h.tall);
        assert!(h.top.abs() <= 1.0 && h.advance > h.wide as f32);
        assert_eq!(h.cover.len(), h.wide as usize * h.tall as usize);
        let o = bold('O', 40.0).unwrap();
        assert!(o.cover.contains(&255), "solid inside");
        let soft = o.cover.iter().filter(|v| (1..255).contains(*v)).count();
        assert!(soft > 40, "a round edge is blended: {soft}");
        // Twice the size is twice the width.
        let big = bold('H', 80.0).unwrap();
        assert!((big.advance / h.advance - 2.0).abs() < 0.01);
    }

    #[test]
    fn a_space_a_missing_letter_and_no_size_give_nothing() {
        assert!(bold(' ', 40.0).is_none());
        assert!(bold('\u{10ffff}', 40.0).is_none());
        for cap in [0.0, -3.0, f32::NAN, f32::INFINITY] {
            assert!(bold('A', cap).is_none(), "{cap}");
        }
    }
}
