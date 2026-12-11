//! Recording only where the projector shows.
//!
//! The camera sees the whole room: the kitchen beside the wall, the table in front of it, the
//! floor. A recording of the show is of the part the projector lights, so the film is cut to
//! that, with a little room round it, and at the camera picture's own shape: a box as wide in
//! shares of the picture as it is tall has the picture's aspect ratio, so nothing is stretched
//! and the film plays like any other.

use crate::Frame;

/// Room left round the projection, as a share of the box's side.
pub const MARGIN: f64 = 0.04;
/// A box at least this share of the picture each way is the whole picture: no cut.
const WHOLE: f64 = 0.95;
/// The cut keeps at least this share of the picture each way. A show on one small thing (a
/// bowl) would otherwise be a postage stamp blown up into a blurred film; this keeps it sharp
/// and shows what is round it.
const LEAST: f64 = 0.5;

/// The part of the camera's picture to record, from the boxes the projectors light (left, top,
/// right, bottom, as shares of the picture): their union with a margin, grown to the
/// picture's shape and kept inside it. `None` when there is nothing lit, or the cut would be
/// most of the picture anyway.
pub fn around(lit: &[[f64; 4]]) -> Option<[f64; 4]> {
    let mut boxes = lit
        .iter()
        .filter(|b| b.iter().all(|v| v.is_finite()) && b[2] > b[0] && b[3] > b[1]);
    let first = *boxes.next()?;
    let [x0, y0, x1, y1] = boxes.fold(first, |a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    });
    // Equal shares across and down: the picture's own aspect ratio.
    let side = ((x1 - x0).max(y1 - y0) * (1.0 + 2.0 * MARGIN)).max(LEAST);
    if side >= WHOLE {
        return None;
    }
    let place = |centre: f64| (centre - side / 2.0).clamp(0.0, 1.0 - side);
    let (left, top) = (place(f64::midpoint(x0, x1)), place(f64::midpoint(y0, y1)));
    Some([left, top, left + side, top + side])
}

/// `frame` cut to `area` (shares of it: left, top, right, bottom).
pub fn cut(frame: &Frame, area: [f64; 4]) -> Frame {
    let (fw, fh) = (f64::from(frame.width), f64::from(frame.height));
    let px = |share: f64, of: f64, most: u32| ((share * of).round().max(0.0) as u32).min(most);
    let (x0, y0) = (px(area[0], fw, frame.width), px(area[1], fh, frame.height));
    let (x1, y1) = (px(area[2], fw, frame.width), px(area[3], fh, frame.height));
    let (w, h) = (x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));
    let (w, h) = (
        w.min(frame.width - x0.min(frame.width - 1)),
        h.min(frame.height - y0.min(frame.height - 1)),
    );
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for y in y0..y0 + h {
        let from = (y as usize * frame.width as usize + x0 as usize) * 4;
        rgba.extend_from_slice(&frame.rgba[from..from + w as usize * 4]);
    }
    Frame {
        width: w,
        height: h,
        rgba,
    }
}

/// `area` (shares) of a picture `size` as whole pixels for ffmpeg's crop: left, top, width,
/// height, all even (H.264 stores no odd size) and inside the picture.
#[must_use]
pub fn pixels(area: [f64; 4], size: (u32, u32)) -> (u32, u32, u32, u32) {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let even = |v: f64| ((v.round().max(0.0) as u32) & !1).max(2);
    let (cw, ch) = (
        even((area[2] - area[0]) * w).min(size.0 & !1),
        even((area[3] - area[1]) * h).min(size.1 & !1),
    );
    let x = even(area[0] * w).min(size.0.saturating_sub(cw)) & !1;
    let y = even(area[1] * h).min(size.1.saturating_sub(ch)) & !1;
    let x = if area[0] * w < 1.0 { 0 } else { x };
    let y = if area[1] * h < 1.0 { 0 } else { y };
    (x, y, cw, ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_is_round_the_projection_at_the_pictures_shape() {
        // The projection on the right of the room, as on the rig.
        let b = around(&[[0.32, 0.23, 0.96, 0.62]]).unwrap_or_default();
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        assert!((w - h).abs() < 1e-9, "the picture's aspect ratio: {b:?}");
        assert!(
            b[0] <= 0.32 && b[1] <= 0.23 && b[2] >= 0.96 && b[3] >= 0.62,
            "{b:?}"
        );
        assert!(
            b[0] >= 0.0 && b[2] <= 1.0 + 1e-9,
            "inside the picture: {b:?}"
        );
        // Two projectors: one box round both.
        let both = around(&[[0.1, 0.4, 0.3, 0.6], [0.5, 0.45, 0.6, 0.55]]).unwrap_or_default();
        assert!(both[0] <= 0.1 && both[2] >= 0.6, "{both:?}");
        // Nothing lit, nonsense, or a projection that fills the picture: no cut.
        assert_eq!(around(&[]), None);
        assert_eq!(
            around(&[[0.5, 0.5, 0.4, 0.6], [f64::NAN, 0.0, 1.0, 1.0]]),
            None
        );
        assert_eq!(around(&[[0.02, 0.03, 0.97, 0.98]]), None);
        // One small thing near the bottom: half the picture round it, never a postage stamp.
        let small = around(&[[0.28, 0.94, 0.37, 0.99]]).unwrap_or_default();
        assert!((small[2] - small[0] - LEAST).abs() < 1e-9, "{small:?}");
        assert!(
            small[0] <= 0.28 && small[2] >= 0.37 && small[3] >= 0.99 - 1e-9,
            "{small:?}"
        );
    }

    #[test]
    fn a_cut_in_pixels_is_even_inside_and_keeps_the_shape() {
        let (x, y, w, h) = pixels([0.3, 0.2, 0.9, 0.8], (1920, 1080));
        assert_eq!((x % 2, y % 2, w % 2, h % 2), (0, 0, 0, 0));
        assert!(x + w <= 1920 && y + h <= 1080);
        let shape = f64::from(w) / f64::from(h);
        assert!((shape - 16.0 / 9.0).abs() < 0.01, "{w}x{h}");
        assert_eq!(pixels([0.0, 0.0, 1.0, 1.0], (1281, 721)), (0, 0, 1280, 720));
        let (x, _, w, _) = pixels([0.95, 0.0, 1.0, 0.05], (100, 100));
        assert!(x + w <= 100);
    }

    #[test]
    fn a_frame_is_cut_to_its_part_and_keeps_its_shape() {
        let frame = Frame {
            width: 160,
            height: 90,
            rgba: (0..160 * 90)
                .flat_map(|i| [(i % 160) as u8, (i / 160) as u8, 0, 255])
                .collect(),
        };
        let out = cut(&frame, [0.5, 0.5, 1.0, 1.0]);
        assert_eq!((out.width, out.height), (80, 45));
        assert_eq!(
            &out.rgba[..4],
            &[80, 45, 0, 255],
            "starts where the box does"
        );
        // 16:9 in, 16:9 out.
        assert!((f64::from(out.width) / f64::from(out.height) - 16.0 / 9.0).abs() < 0.01);
        // A box past the edge is held inside the frame.
        let edge = cut(&frame, [0.9, 0.9, 1.3, 1.3]);
        assert!(edge.width >= 1 && edge.height >= 1);
        assert_eq!(
            edge.rgba.len(),
            edge.width as usize * edge.height as usize * 4
        );
    }
}
