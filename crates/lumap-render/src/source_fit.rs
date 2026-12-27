//! Source pictures larger than a texture may be.
//!
//! A Spout sender with a wide canvas, a tall GIF or sequence frame, or a calibration overlay on
//! a very large output can hand over a picture wider or taller than the graphics card takes in
//! one texture. Both renderers draw such a picture halved, each step a 2 by 2 box average, until
//! it fits [`MAX_SOURCE_SIDE`], so the GPU never asks its device for a texture it refuses and
//! the oracle draws exactly the same pixels.

use lumap_sources::Frame;

/// The longest side either renderer draws a source picture at. The app's graphics device
/// allows 8192 px a side (egui-wgpu's default limits), and so does wgpu's own default.
pub const MAX_SOURCE_SIDE: u32 = 8192;

/// `frame` halved until neither side is over `max_side` (taken as at least 1), or `None` when
/// it already fits. Each halving averages 2 by 2 pixels, rounding to nearest; an odd last row or
/// column is left out (a side one pixel long stays one, its pixel counted twice).
#[must_use]
pub fn fit_source(frame: &Frame, max_side: u32) -> Option<Frame> {
    let max_side = max_side.max(1);
    if frame.width <= max_side && frame.height <= max_side {
        return None;
    }
    let mut fitted = halve(frame);
    while fitted.width > max_side || fitted.height > max_side {
        fitted = halve(&fitted);
    }
    Some(fitted)
}

fn halve(f: &Frame) -> Frame {
    let (w, h) = ((f.width / 2).max(1), (f.height / 2).max(1));
    Frame::from_fn_scoped(w, h, |x, y| {
        let (x, y) = (i64::from(x) * 2, i64::from(y) * 2);
        let mut sum = [0u32; 4];
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let p = f.pixel(x + dx, y + dy);
            for k in 0..4 {
                sum[k] += u32::from(p[k]);
            }
        }
        sum.map(|s| ((s + 2) / 4) as u8)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_fits_is_left_alone() {
        let f = Frame::solid(8192, 4, [1, 2, 3, 4]);
        assert!(fit_source(&f, MAX_SOURCE_SIDE).is_none());
    }

    #[test]
    fn a_wide_picture_is_halved_until_it_fits_and_keeps_its_colour() {
        // Three 4K outputs side by side, as a media server's Spout canvas.
        let f = Frame::solid(11_520, 2, [10, 20, 30, 255]);
        let fitted = fit_source(&f, MAX_SOURCE_SIDE).unwrap();
        assert_eq!((fitted.width, fitted.height), (5760, 1));
        assert!(fitted.is_consistent());
        assert_eq!(fitted.pixel(100, 0), [10, 20, 30, 255]);
        let tall = Frame::solid(2, 40_000, [9; 4]);
        let fitted = fit_source(&tall, MAX_SOURCE_SIDE).unwrap();
        assert_eq!((fitted.width, fitted.height), (1, 5000));
    }

    #[test]
    fn halving_averages_each_two_by_two_block() {
        // A one-pixel checkerboard of black and white averages to mid grey, rounded.
        let f = Frame::from_fn(8, 4, |x, y| {
            if (x + y) % 2 == 0 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let fitted = fit_source(&f, 4).unwrap();
        assert_eq!((fitted.width, fitted.height), (4, 2));
        assert!(fitted.rgba.chunks(4).all(|p| p == [128, 128, 128, 255]));
        // An odd last column is repeated, not read past the edge.
        let odd = Frame::from_fn(5, 1, |x, _| [if x == 4 { 200 } else { 0 }, 0, 0, 255]);
        let fitted = fit_source(&odd, 2).unwrap();
        assert_eq!((fitted.width, fitted.height), (2, 1));
        assert_eq!(
            fitted.pixel(1, 0)[0],
            0,
            "columns 2 and 3; column 4 is dropped"
        );
    }

    #[test]
    fn the_oracle_draws_an_oversized_picture_as_its_fitted_copy() {
        use crate::scene::{MaskRaster, Post, Scene, SurfaceDraw};
        use lumap_core::blend::EdgeBlend;
        use lumap_core::project::{BlendMode, ColorAdjust, Crop};
        use lumap_core::warp::{Quad, Warp};
        use std::sync::Arc;
        // One-pixel stripes at a width no texture may have: halved, they are flat grey.
        let big = Frame::from_fn(9000, 2, |x, _| {
            let v = if x % 2 == 0 { 255 } else { 0 };
            [v, v, v, 255]
        });
        let fitted = fit_source(&big, MAX_SOURCE_SIDE).unwrap();
        // Sixteen of the big picture's columns over 32 pixels: drawn as it is, the stripes
        // would show.
        let crop = Crop {
            x: 0.5,
            y: 0.0,
            w: 16.0 / 9000.0,
            h: 1.0,
        };
        let scene_of = |frame: Frame| Scene {
            output_id: "o".into(),
            width: 32,
            height: 4,
            draws: vec![SurfaceDraw {
                id: "s".into(),
                mesh: Arc::new(Quad::full_frame().tessellate(1).unwrap()),
                frame: Arc::new(frame),
                look: None,
                source_id: "f".into(),
                opacity: 1.0,
                level: 1.0,
                tint: [1.0; 3],
                blend_mode: BlendMode::Normal,
                crop,
                source_map: None,
                edge: None,
                mask: Arc::new(MaskRaster::full(4)),
            }],
            post: Post {
                blend: EdgeBlend::none(),
                color: ColorAdjust::default(),
                master: 1.0,
                blackout: false,
            },
            beam: None,
            tile: None,
        };
        let drawn = crate::software::render(&scene_of(big));
        assert_eq!(drawn, crate::software::render(&scene_of(fitted)));
        assert!(
            drawn.pixels().all(|p| p.0 == [128, 128, 128, 255]),
            "the stripes are averaged, as the GPU's texture holds them"
        );
    }
}
