//! Where the parts of a Now Playing panel go, in proportion to its size and shape: the art and
//! the titles in a header, and the meters (visualizer, progress, volume) in the body.
//!
//! Three arrangements: a tall panel puts the art above the titles; a wide one (more than
//! [`WIDE`] times as wide as it is tall) puts the art and titles in a left column and the
//! meters beside them, so nothing is squeezed into the short height; anything else has the
//! art beside the titles and the meters underneath.

/// The panel's design height: type and strokes are sized for a panel this many pixels on its
/// shorter side and scale with it.
pub const DESIGN_SHORT: f32 = 288.0;
/// Wider than this many times its height, the meters go beside the header instead of under it.
pub const WIDE: f32 = 2.2;

/// The panel laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// How much bigger than the design size everything is drawn.
    pub unit: f32,
    /// The margin, in pixels.
    pub pad: f32,
    /// The art's centre and side, when it is shown.
    pub art: Option<(f32, f32, f32)>,
    /// The titles' box: left, top and width.
    pub text: [f32; 3],
    /// The meters' box: left, top, width and height.
    pub body: [f32; 4],
}

/// The titles' height in design pixels (status line, title and artist).
const TEXT_H: f32 = 58.0;

/// Lays out a `w` by `h` panel.
#[must_use]
pub fn plan(w: f32, h: f32, show_art: bool) -> Plan {
    let w = w.max(1.0);
    let h = h.max(1.0);
    let unit = (w.min(h) / DESIGN_SHORT).clamp(0.4, 4.0);
    let pad = (w.min(h) * 0.056).clamp(6.0, 40.0);
    let text_h = TEXT_H * unit;
    let max_art = 88.0 * unit;
    if w >= h * WIDE {
        // Wide: the header is a column on the left, the meters fill the rest.
        let col = (w * 0.45).min(h * 2.2);
        let side = if show_art {
            (h - 2.0 * pad).min(col * 0.38).min(max_art * 1.4).max(1.0)
        } else {
            0.0
        };
        let text_x = if show_art {
            pad + side + pad * 0.75
        } else {
            pad
        };
        let art = show_art.then_some((pad + side * 0.5, h * 0.5, side));
        let text_top = (h * 0.5 - text_h * 0.5).max(pad);
        let body_x = col + pad;
        return Plan {
            unit,
            pad,
            art,
            text: [text_x, text_top, (col - text_x).max(1.0)],
            body: [
                body_x,
                pad,
                (w - body_x - pad).max(1.0),
                (h - 2.0 * pad).max(1.0),
            ],
        };
    }
    let tall = show_art && (w < 210.0 * unit || h > w * 1.15);
    let (art, text_x, text_top, header_bottom) = if tall {
        let side = (w * 0.42).min(h * 0.28).clamp(40.0 * unit, max_art * 1.4);
        let top = pad + side + pad * 0.65;
        (
            Some((w * 0.5, pad + side * 0.5, side)),
            pad,
            top,
            top + text_h,
        )
    } else if show_art {
        let side = if h < 150.0 * unit {
            (h - 2.0 * pad).min(w * 0.21)
        } else {
            w * 0.21
        }
        .clamp(28.0 * unit, max_art);
        (
            Some((pad + side * 0.5, pad + side * 0.5, side)),
            pad + side + pad * 0.75,
            pad,
            pad + side.max(text_h) + pad * 0.55,
        )
    } else {
        (None, pad, pad, pad + text_h + pad * 0.25)
    };
    Plan {
        unit,
        pad,
        art,
        text: [text_x, text_top, (w - text_x - pad).max(1.0)],
        body: [
            pad,
            header_bottom,
            (w - 2.0 * pad).max(1.0),
            (h - pad - header_bottom).max(0.0),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(p: &Plan, w: f32, h: f32) {
        let [x, y, bw, bh] = p.body;
        assert!(
            x >= 0.0 && y >= 0.0 && x + bw <= w + 1e-3 && y + bh <= h + 1e-3,
            "{p:?}"
        );
        let [tx, ty, tw] = p.text;
        assert!(tx >= 0.0 && ty >= 0.0 && tx + tw <= w + 1e-3, "{p:?}");
        if let Some((cx, cy, side)) = p.art {
            assert!(
                cx - side * 0.5 >= -1e-3 && cx + side * 0.5 <= w + 1e-3,
                "{p:?}"
            );
            assert!(
                cy - side * 0.5 >= -1e-3 && cy + side * 0.5 <= h + 1e-3,
                "{p:?}"
            );
        }
    }

    #[test]
    fn a_wide_panel_puts_the_meters_beside_the_header() {
        let (w, h) = (1152.0, 288.0);
        let p = plan(w, h, true);
        inside(&p, w, h);
        let (cx, _, side) = p.art.unwrap_or_default();
        // The art, then the titles, then the meters, left to right, never overlapping.
        assert!(cx + side * 0.5 <= p.text[0]);
        assert!(p.text[0] + p.text[2] <= p.body[0]);
        // The meters get the whole height bar the margins.
        assert!((p.body[3] - (h - 2.0 * p.pad)).abs() < 1e-3);
        assert!((p.unit - 1.0).abs() < 1e-3);
    }

    #[test]
    fn square_and_tall_panels_stack_the_meters_under_the_header() {
        for (w, h, art) in [
            (432.0, 288.0, true),
            (432.0, 288.0, false),
            (288.0, 720.0, true),
            (150.0, 150.0, true),
        ] {
            let p = plan(w, h, art);
            inside(&p, w, h);
            assert!((p.body[0] - p.pad).abs() < 1e-3, "{p:?}");
            if let Some((_, cy, side)) = p.art {
                // The meters start below the art.
                assert!(p.body[1] >= cy + side * 0.5, "{p:?}");
            }
            assert_eq!(p.art.is_some(), art);
        }
        // A tall panel puts the art above the titles, centred.
        let p = plan(288.0, 720.0, true);
        let (cx, cy, side) = p.art.unwrap_or_default();
        assert!((cx - 144.0).abs() < 1e-3 && p.text[1] >= cy + side * 0.5);
    }

    #[test]
    fn everything_grows_with_the_panel() {
        let small = plan(432.0, 288.0, true);
        let big = plan(864.0, 576.0, true);
        assert!((big.unit - 2.0 * small.unit).abs() < 1e-3);
        assert!(big.art.unwrap_or_default().2 > small.art.unwrap_or_default().2 * 1.9);
        assert!(big.pad > small.pad);
    }
}
