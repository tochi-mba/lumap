//! Built-in calibration patterns.
//!
//! Patterns are generated procedurally so the binary ships no image assets and the goldens
//! are reproducible from code alone.

use crate::generator::cover;
use crate::{Frame, FrameSource};
use lumap_core::project::{SourceKind, TestPattern};
use std::sync::Arc;

/// Generates a pattern at the given size, for a place of that shape.
pub fn generate(pattern: TestPattern, width: u32, height: u32) -> Frame {
    match pattern {
        TestPattern::Grid => grid(
            width,
            height,
            f64::from(width.max(1)) / f64::from(height.max(1)),
        ),
        TestPattern::Bars => bars(width, height),
        TestPattern::Checker => checker(width, height),
        TestPattern::Ramp => ramp(width, height),
    }
}

/// The picture of `pattern` for a place `aspect` times as wide as it is tall (`None` when
/// that is not known). The alignment grid takes the shape of the place, so that the circle in
/// it, which is there to show a picture that is stretched, is round on the wall. The other
/// patterns are one square picture wherever they are shown: stretching them hides nothing.
pub fn generate_for(pattern: TestPattern, aspect: Option<f64>) -> Frame {
    let (side, _) = crate::PATTERN_SIZE;
    match aspect {
        Some(aspect) if pattern == TestPattern::Grid && aspect.is_finite() && aspect > 0.0 => {
            let (w, h) = crate::size_at_aspect(aspect, side);
            // A whole number of pixels to each of the eight cells keeps the grid's lines crisp.
            let whole = |v: u32| ((v + 4) / 8).max(1) * 8;
            grid(whole(w), whole(h), aspect.clamp(0.01, 100.0))
        }
        _ => generate(pattern, side, side),
    }
}

/// Lays `colour` over a pixel that it covers `share` of.
fn lay(pixel: &mut [f64; 3], colour: [f64; 3], share: f64) {
    for (part, over) in pixel.iter_mut().zip(colour) {
        *part += (over - *part) * share;
    }
}

/// Alignment grid: 8x8 cells, thick white border, cyan centre crosshair and a circle to reveal
/// aspect errors. Every edge is one pixel soft. `aspect` is how many times as wide as it is
/// tall the place it is shown in is: the circle is drawn round for that place, which is round
/// in the picture's own pixels only when the picture has the same shape.
fn grid(w: u32, h: u32, aspect: f64) -> Frame {
    const BACKGROUND: [f64; 3] = [20.0, 20.0, 20.0];
    const LINE: [f64; 3] = [200.0, 200.0, 200.0];
    const CIRCLE: [f64; 3] = [255.0, 200.0, 0.0];
    const CROSS: [f64; 3] = [0.0, 220.0, 255.0];
    const BORDER: [f64; 3] = [255.0, 255.0, 255.0];
    let (w, h) = (w.max(1), h.max(1));
    let (fw, fh) = (f64::from(w), f64::from(h));
    let line = (fw.min(fh) / 256.0).max(1.0);
    // What the border, the crosshair and the grid lines cover of each pixel along one side of
    // the picture, `len` pixels long: they are the same all the way down (or across) it.
    let along = |len: f64, pixels: u32| -> Vec<[f64; 3]> {
        let cell = len / 8.0;
        (0..pixels)
            .map(|i| {
                let at = f64::from(i) + 0.5;
                let into = at.rem_euclid(cell);
                [
                    cover(line * 3.0 - at.min(len - at), 1.0),
                    cover(line * 1.5 - (at - len / 2.0).abs(), 1.0),
                    cover(into.min(line - into).max(into - cell), 1.0),
                ]
            })
            .collect()
    };
    let (across, down) = (along(fw, w), along(fh, h));
    // The circle, measured as the wall shows it: a pixel is one high and `pitch` wide there.
    let pitch = aspect * fh / fw;
    let (cx, cy) = (fw * pitch / 2.0, fh / 2.0);
    let radius = (fw * pitch).min(fh) * 0.4;
    Frame::from_fn_scoped(w, h, |x, y| {
        let (ax, ay) = (across[x as usize], down[y as usize]);
        let from_middle = ((f64::from(x) + 0.5) * pitch - cx).hypot(f64::from(y) + 0.5 - cy);
        let mut pixel = BACKGROUND;
        lay(&mut pixel, LINE, ax[2].max(ay[2]));
        lay(
            &mut pixel,
            CIRCLE,
            cover(line - (from_middle - radius).abs(), 1.0),
        );
        lay(&mut pixel, CROSS, ax[1].max(ay[1]));
        lay(&mut pixel, BORDER, ax[0].max(ay[0]));
        [
            pixel[0].round() as u8,
            pixel[1].round() as u8,
            pixel[2].round() as u8,
            255,
        ]
    })
}

/// A test pattern as a frame source. It draws its picture once and again only when the
/// pattern changes or, for the grid, when the shape of the place it is shown in does.
pub struct PatternSource {
    /// The pattern, or `None` once it has been made a solid colour instead.
    pattern: Option<TestPattern>,
    aspect: Option<f64>,
    frame: Arc<Frame>,
}

impl PatternSource {
    /// The pattern as it is before anything says where it is shown.
    pub fn new(pattern: TestPattern) -> Self {
        Self {
            pattern: Some(pattern),
            aspect: None,
            frame: Arc::new(generate_for(pattern, None)),
        }
    }
}

impl FrameSource for PatternSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(Arc::clone(&self.frame))
    }

    fn configure(&mut self, kind: &SourceKind) {
        match kind {
            SourceKind::TestPattern { pattern } => {
                self.pattern = Some(*pattern);
                self.frame = Arc::new(generate_for(*pattern, self.aspect));
            }
            SourceKind::Solid { color } => {
                let c = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                self.pattern = None;
                self.frame = Arc::new(Frame::solid(16, 16, c));
            }
            _ => {}
        }
    }

    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        if aspect == self.aspect {
            return false;
        }
        self.aspect = aspect;
        if self.pattern != Some(TestPattern::Grid) {
            return false;
        }
        self.frame = Arc::new(generate_for(TestPattern::Grid, aspect));
        true
    }
}

/// Seven colour bars.
fn bars(w: u32, h: u32) -> Frame {
    const COLORS: [[u8; 4]; 7] = [
        [255, 255, 255, 255],
        [255, 255, 0, 255],
        [0, 255, 255, 255],
        [0, 255, 0, 255],
        [255, 0, 255, 255],
        [255, 0, 0, 255],
        [0, 0, 255, 255],
    ];
    Frame::from_fn(w, h, |x, _| {
        let i = ((u64::from(x) * 7) / u64::from(w.max(1))) as usize;
        COLORS[i.min(6)]
    })
}

/// 16×16 black and white checkerboard.
fn checker(w: u32, h: u32) -> Frame {
    Frame::from_fn(w, h, |x, y| {
        let cx = (u64::from(x) * 16) / u64::from(w.max(1));
        let cy = (u64::from(y) * 16) / u64::from(h.max(1));
        if (cx + cy) % 2 == 0 {
            [240, 240, 240, 255]
        } else {
            [16, 16, 16, 255]
        }
    })
}

/// Horizontal grey ramp, 0 at the left edge to 255 at the right.
fn ramp(w: u32, h: u32) -> Frame {
    Frame::from_fn(w, h, |x, _| {
        let v = if w <= 1 {
            0
        } else {
            ((u64::from(x) * 255) / u64::from(w - 1)) as u8
        };
        [v, v, v, 255]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_is_consistent_and_opaque() {
        for p in [
            TestPattern::Grid,
            TestPattern::Bars,
            TestPattern::Checker,
            TestPattern::Ramp,
        ] {
            let f = generate(p, 128, 72);
            assert!(f.is_consistent(), "{p:?}");
            assert!(f.rgba.chunks_exact(4).all(|px| px[3] == 255), "{p:?}");
            assert_eq!((f.width, f.height), (128, 72));
        }
    }

    #[test]
    fn grid_has_border_cross_and_circle() {
        let f = generate(TestPattern::Grid, 256, 256);
        assert_eq!(f.pixel(0, 100), [255, 255, 255, 255], "border");
        assert_eq!(f.pixel(2, 100), [255, 255, 255, 255], "three pixels of it");
        assert_eq!(f.pixel(128, 40), [0, 220, 255, 255], "vertical crosshair");
        assert_eq!(f.pixel(40, 128), [0, 220, 255, 255], "horizontal crosshair");
        // Circle of radius 102.4 crosses the x axis at about x = 128 + 102 on the row y=128,
        // but that row is the crosshair; test on the diagonal instead.
        let d = (102.4f64 / 2f64.sqrt()).round() as i64;
        assert_eq!(f.pixel(128 + d, 128 + d), [255, 200, 0, 255], "circle");
        assert_eq!(f.pixel(20, 20), [20, 20, 20, 255], "cell interior");
        assert_eq!(f.pixel(32, 20), [200, 200, 200, 255], "grid line");
        assert_eq!(
            f.pixel(33, 20),
            [20, 20, 20, 255],
            "one pixel wide, and crisp"
        );
        assert_eq!(f.pixel(31, 20), [20, 20, 20, 255]);
        assert!(
            generate(TestPattern::Grid, 2, 2).is_consistent(),
            "tiny sizes do not panic"
        );
    }

    /// The box round every pixel of the grid's circle that is mostly circle: where it starts
    /// and how many pixels it is across and down.
    fn circle_box(f: &Frame) -> (u32, u32) {
        let (mut left, mut right, mut top, mut bottom) = (u32::MAX, 0, u32::MAX, 0);
        for y in 0..f.height {
            for x in 0..f.width {
                let p = f.pixel(i64::from(x), i64::from(y));
                if p[0] >= 200 && (150..=215).contains(&p[1]) && p[2] <= 60 {
                    left = left.min(x);
                    right = right.max(x);
                    top = top.min(y);
                    bottom = bottom.max(y);
                }
            }
        }
        (right - left + 1, bottom - top + 1)
    }

    #[test]
    fn the_grid_circle_is_round_at_16_9() {
        // Drawn at the shape of the place: as many pixels across as down, 80 % of the height.
        let f = generate(TestPattern::Grid, 1280, 720);
        let (across, down) = circle_box(&f);
        assert!(across.abs_diff(down) <= 1, "{across} across, {down} down");
        assert!((576..=584).contains(&down), "{down} down");
        // The picture the grid makes for a 16:9 place has that shape, to a cell's whole
        // pixels, and its circle is round where it is shown: each pixel of it is a 1920th of
        // the place across and a 1080th down, or the like.
        let f = generate_for(TestPattern::Grid, Some(16.0 / 9.0));
        assert_eq!((f.width, f.height), (1368, 768));
        let (across, down) = circle_box(&f);
        let on_the_wall =
            (f64::from(across) * 1920.0 / 1368.0) / (f64::from(down) * 1080.0 / 768.0);
        assert!((0.995..1.005).contains(&on_the_wall), "{across} by {down}");
        // Stretched onto a place of another shape, the circle is drawn squashed the other way
        // so that it is still round there: a square picture shown 16:9.
        let (across, down) = circle_box(&grid(512, 512, 16.0 / 9.0));
        let shown = f64::from(across) * (16.0 / 9.0) / f64::from(down);
        assert!((0.98..1.02).contains(&shown), "{across} by {down}");
        // Smooth edges: the circle has pixels that are part circle, part background.
        let soft = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[2] < 20 && p[0] > 40 && p[0] < 240)
            .count();
        assert!(soft > 500, "{soft} soft pixels");
    }

    #[test]
    fn only_the_grid_takes_the_shape_of_its_place() {
        let side = crate::PATTERN_SIZE.0;
        assert_eq!(generate_for(TestPattern::Grid, None).width, side);
        assert_eq!(generate_for(TestPattern::Grid, Some(f64::NAN)).height, side);
        assert_eq!(generate_for(TestPattern::Grid, Some(0.0)).height, side);
        let tall = generate_for(TestPattern::Grid, Some(0.5));
        assert_eq!((tall.width, tall.height), (728, 1448));
        for p in [TestPattern::Bars, TestPattern::Checker, TestPattern::Ramp] {
            let f = generate_for(p, Some(16.0 / 9.0));
            assert_eq!((f.width, f.height), crate::PATTERN_SIZE, "{p:?}");
            assert_eq!(f, generate(p, side, side), "{p:?}");
        }

        let mut source = PatternSource::new(TestPattern::Grid);
        let square = source.frame(0.0).unwrap();
        assert_eq!((square.width, square.height), crate::PATTERN_SIZE);
        assert!(!source.set_shown_aspect(None), "nothing changed");
        assert!(Arc::ptr_eq(&square, &source.frame(1.0).unwrap()));
        assert!(source.set_shown_aspect(Some(16.0 / 9.0)));
        let wide = source.frame(0.0).unwrap();
        assert_eq!((wide.width, wide.height), (1368, 768));
        assert!(!source.set_shown_aspect(Some(16.0 / 9.0)), "the same place");
        assert!(Arc::ptr_eq(&wide, &source.frame(0.0).unwrap()));
        // Another pattern keeps its square picture, and remembers the place for the grid.
        source.configure(&SourceKind::TestPattern {
            pattern: TestPattern::Bars,
        });
        assert_eq!(source.frame(0.0).unwrap().width, side);
        assert!(!source.set_shown_aspect(Some(2.0)), "bars do not change");
        source.configure(&SourceKind::TestPattern {
            pattern: TestPattern::Grid,
        });
        let two_to_one = source.frame(0.0).unwrap();
        assert_eq!((two_to_one.width, two_to_one.height), (1448, 728));
        // It can be made a solid colour, as any still picture can, and ignores the rest.
        source.configure(&SourceKind::Solid {
            color: [1.0, 0.0, 0.5, 1.0],
        });
        assert_eq!(source.frame(0.0).unwrap().pixel(0, 0), [255, 0, 128, 255]);
        assert!(!source.set_shown_aspect(Some(1.0)));
        source.configure(&SourceKind::Camera {
            device: String::new(),
        });
        assert_eq!(source.frame(0.0).unwrap().pixel(0, 0), [255, 0, 128, 255]);
    }

    #[test]
    fn bars_cover_all_seven_colours_in_order() {
        let f = generate(TestPattern::Bars, 70, 1);
        let firsts: Vec<[u8; 4]> = (0..7).map(|i| f.pixel(i * 10, 0)).collect();
        assert_eq!(firsts[0], [255, 255, 255, 255]);
        assert_eq!(firsts[6], [0, 0, 255, 255]);
        assert_eq!(
            firsts
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            7
        );
    }

    #[test]
    fn checker_alternates_and_ramp_is_monotonic() {
        let c = generate(TestPattern::Checker, 32, 32);
        assert_ne!(c.pixel(0, 0), c.pixel(2, 0));
        assert_eq!(c.pixel(0, 0), c.pixel(2, 2));
        let r = generate(TestPattern::Ramp, 256, 1);
        assert_eq!(r.pixel(0, 0)[0], 0);
        assert_eq!(r.pixel(255, 0)[0], 255);
        assert!((1..256).all(|x| r.pixel(x, 0)[0] >= r.pixel(x - 1, 0)[0]));
        assert_eq!(generate(TestPattern::Ramp, 1, 1).pixel(0, 0)[0], 0);
    }
}
