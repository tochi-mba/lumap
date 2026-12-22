//! The shape of the place a source is shown in. A picture that can be drawn at any shape (a
//! generator, the alignment grid) is drawn at that one, so a circle in it comes out round on a
//! wall that is not square and its pixels are spent evenly across the surface.

use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;

/// The size of a picture `aspect` times as wide as it is tall with about as many pixels as a
/// square `side` across: a square for an aspect of 1, or one that is not a positive number.
/// A place more than four times as long as it is wide gets a picture four times as long: past
/// that the short side would be too few pixels to draw on.
pub fn size_at_aspect(aspect: f64, side: u32) -> (u32, u32) {
    if !aspect.is_finite() || aspect <= 0.0 {
        return (side, side);
    }
    let stretch = aspect.clamp(0.25, 4.0).sqrt();
    let pixels = |v: f64| (v.round() as u32).max(2);
    (
        pixels(f64::from(side) * stretch),
        pixels(f64::from(side) / stretch),
    )
}

/// How big `surface` is on its output, in that output's pixels, and how many times as wide as
/// it is tall the whole of its source would be at the scale the surface shows its part of it.
fn shape_of(project: &Project, surface: &Surface) -> Option<(f64, f64)> {
    let output = project.output(&surface.output)?;
    let corners = match &surface.warp {
        WarpKind::Quad(quad) => quad.corners,
        WarpKind::Bezier(mesh) => mesh.outer_quad().corners,
    };
    let (ow, oh) = (f64::from(output.width), f64::from(output.height));
    let side = |a: usize, b: usize| {
        ((corners[a].x - corners[b].x) * ow).hypot((corners[a].y - corners[b].y) * oh)
    };
    // Corners run top left, top right, bottom right, bottom left.
    let wide = 0.5 * (side(0, 1) + side(3, 2));
    let tall = 0.5 * (side(0, 3) + side(1, 2));
    let aspect = (wide / surface.crop.w) / (tall / surface.crop.h);
    (wide > 0.0 && tall > 0.0 && aspect.is_finite() && aspect > 0.0)
        .then_some((wide * tall, aspect))
}

/// Whether `surface` takes a slanted part of its source. A source quad that is simply the whole
/// of the source is no slant: it draws exactly what no quad does, so it has the same shape.
fn takes_a_slanted_part(surface: &Surface) -> bool {
    const WHOLE: [(f64, f64); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    surface.source_quad.is_some_and(|quad| {
        quad.iter()
            .zip(WHOLE)
            .any(|(p, (x, y))| (p.x - x).abs() > 1e-9 || (p.y - y).abs() > 1e-9)
    })
}

/// How many times as wide as it is tall the place the source `source` is shown in is: the
/// shape of the largest surface that shows it, measured in the pixels of its output and
/// allowing for the part of the source the surface crops to (two projectors that each show
/// 60 % of one picture make a place wider than either of them). `None` when no surface shows
/// it, or only surfaces that take a slanted part of it and so have no one shape to give it.
pub fn shown_aspect(project: &Project, source: &str) -> Option<f64> {
    project
        .surfaces
        .iter()
        .filter(|surface| surface.source == source && !takes_a_slanted_part(surface))
        .filter_map(|surface| shape_of(project, surface))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, aspect)| aspect)
}

/// Whether the place the source `source` is shown in is round: the largest surface that shows it
/// has a window cut in it (a mask that hides what is outside) that is close to a circle or an
/// oval filling the surface. A round table, a plate or a clock is mapped that way.
pub fn shown_round(project: &Project, source: &str) -> bool {
    project
        .surfaces
        .iter()
        .filter(|surface| surface.source == source)
        .filter_map(|surface| Some((shape_of(project, surface)?.0, surface)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .is_some_and(|(_, surface)| {
            surface
                .masks
                .iter()
                .any(|mask| !mask.subtract && is_oval(&mask.points))
        })
}

/// Whether a closed outline is close to an oval that fills most of its unit square.
fn is_oval(points: &[lumap_core::Vec2]) -> bool {
    if points.len() < 8 {
        return false;
    }
    let range = |of: fn(&lumap_core::Vec2) -> f64| {
        points
            .iter()
            .map(of)
            .fold((f64::MAX, f64::MIN), |(low, high), v| {
                (low.min(v), high.max(v))
            })
    };
    let ((left, right), (top, low)) = (range(|p| p.x), range(|p| p.y));
    let (rx, ry) = (0.5 * (right - left), 0.5 * (low - top));
    rx > 0.3
        && ry > 0.3
        && points.iter().all(|p| {
            let r = ((p.x - left - rx) / rx).hypot((p.y - top - ry) / ry);
            (0.9..1.1).contains(&r)
        })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_round_window_makes_a_place_round_and_a_square_one_does_not() {
        let ring = |n: u32, r: f64| -> Vec<Vec2> {
            (0..n)
                .map(|i| {
                    let (sin, cos) =
                        (f64::from(i) / f64::from(n) * std::f64::consts::TAU).sin_cos();
                    Vec2::new(0.5 + r * cos, 0.5 + r * sin)
                })
                .collect()
        };
        let mut p = one_wall();
        assert!(!shown_round(&p, "grid"));
        let mut mask = lumap_core::mask::Mask::hole(ring(24, 0.49));
        p.surfaces[0].masks = vec![mask.clone()];
        assert!(
            !shown_round(&p, "grid"),
            "a round hole is not a round place"
        );
        mask.subtract = false;
        p.surfaces[0].masks = vec![mask.clone()];
        assert!(shown_round(&p, "grid"));
        assert!(!shown_round(&p, "radar"), "another surface's window");
        for points in [ring(4, 0.49), ring(24, 0.1)] {
            mask.points = points;
            p.surfaces[0].masks = vec![mask.clone()];
            assert!(!shown_round(&p, "grid"));
        }
    }
    use lumap_core::project::{demo_project, Crop};
    use lumap_core::warp::Quad;
    use lumap_core::Vec2;

    #[test]
    fn a_picture_takes_the_shape_of_its_place_for_the_same_pixels() {
        assert_eq!(size_at_aspect(1.0, 256), (256, 256));
        assert_eq!(size_at_aspect(16.0 / 9.0, 256), (341, 192));
        assert_eq!(size_at_aspect(9.0 / 16.0, 256), (192, 341));
        assert_eq!(size_at_aspect(16.0 / 9.0, 1024), (1365, 768));
        assert_eq!(size_at_aspect(4.0, 256), (512, 128));
        assert_eq!(
            size_at_aspect(40.0, 256),
            (512, 128),
            "no longer than four to one"
        );
        assert_eq!(size_at_aspect(0.001, 256), (128, 512));
        for bad in [0.0, -2.0, f64::NAN, f64::INFINITY] {
            assert_eq!(size_at_aspect(bad, 256), (256, 256), "{bad}");
        }
        assert_eq!(size_at_aspect(4.0, 2), (4, 2), "never under two pixels");
        for aspect in [0.3, 0.75, 1.2, 1.6, 2.35, 3.9] {
            let (w, h) = size_at_aspect(aspect, 256);
            let pixels = f64::from(w * h) / (256.0 * 256.0);
            assert!((0.98..1.02).contains(&pixels), "{aspect}: {w}x{h}");
            let shape = f64::from(w) / f64::from(h) / aspect;
            assert!((0.99..1.01).contains(&shape), "{aspect}: {w}x{h}");
        }
    }

    #[test]
    fn a_source_is_as_wide_as_the_place_it_is_shown_in() {
        // The demo's grid runs across two 1920 by 1080 projectors, each showing 60 % of it:
        // the wall is 3200 by 1080 of their pixels.
        let mut p = demo_project();
        let wall = shown_aspect(&p, "grid").unwrap();
        assert!((wall - 3200.0 / 1080.0).abs() < 1e-9, "{wall}");
        assert_eq!(shown_aspect(&p, "nothing-shows-this"), None);

        // One surface filling a 16:9 output is 16:9; half its width is 8:9.
        p.surfaces.truncate(1);
        p.surfaces[0].crop = Crop::default();
        p.surfaces[0].warp = WarpKind::Quad(Quad::full_frame());
        let full = shown_aspect(&p, "grid").unwrap();
        assert!((full - 16.0 / 9.0).abs() < 1e-9, "{full}");
        let half = [
            Vec2::new(0.25, 0.0),
            Vec2::new(0.75, 0.0),
            Vec2::new(0.75, 1.0),
            Vec2::new(0.25, 1.0),
        ];
        p.surfaces[0].warp = WarpKind::Quad(Quad { corners: half });
        let narrow = shown_aspect(&p, "grid").unwrap();
        assert!((narrow - 8.0 / 9.0).abs() < 1e-9, "{narrow}");
        // A mesh gives the shape of its outline.
        let mesh = p.surfaces[0].warp.to_bezier(2, 2).unwrap();
        p.surfaces[0].warp = WarpKind::Bezier(mesh);
        let meshed = shown_aspect(&p, "grid").unwrap();
        assert!((meshed - 8.0 / 9.0).abs() < 1e-6, "{meshed}");

        // The largest surface speaks for the source.
        let mut small = p.surfaces[0].clone();
        small.id = "small".into();
        small.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.1, 0.0),
                Vec2::new(0.1, 0.5),
                Vec2::new(0.0, 0.5),
            ],
        });
        p.surfaces.push(small);
        let still = shown_aspect(&p, "grid").unwrap();
        assert!((still - 8.0 / 9.0).abs() < 1e-6, "{still}");

        // A surface on an output that is gone, one squashed to nothing and one that takes a
        // slanted part of the picture have no shape to give.
        p.surfaces.truncate(1);
        p.surfaces[0].source_quad = Some(half);
        assert_eq!(shown_aspect(&p, "grid"), None);
        // The whole of the picture as a quad is no slant: the shape is the one no quad gives.
        p.surfaces[0].source_quad = Some(Quad::full_frame().corners);
        assert_eq!(shown_aspect(&p, "grid"), Some(still));
        p.surfaces[0].source_quad = None;
        assert_eq!(shown_aspect(&p, "grid"), Some(still));
        p.surfaces[0].warp = WarpKind::Quad(Quad {
            corners: [Vec2::new(0.5, 0.5); 4],
        });
        assert_eq!(shown_aspect(&p, "grid"), None);
        p.surfaces[0].warp = WarpKind::Quad(Quad::full_frame());
        p.surfaces[0].crop.w = 0.0;
        assert_eq!(shown_aspect(&p, "grid"), None);
        p.surfaces[0].crop.w = 1.0;
        p.surfaces[0].output = "gone".into();
        assert_eq!(shown_aspect(&p, "grid"), None);
    }

    /// One 1920 by 1080 projector with the grid and a radar each filling it, and the bars
    /// that nothing shows.
    fn one_wall() -> Project {
        let mut p = demo_project();
        p.surfaces.truncate(1);
        p.surfaces[0].crop = Crop::default();
        p.surfaces[0].warp = WarpKind::Quad(Quad::full_frame());
        p.sources.push(lumap_core::project::Source {
            id: "radar".into(),
            kind: lumap_core::project::SourceKind::Generator {
                pattern: lumap_core::project::GeneratorKind::Radar,
                speed: 1.0,
                color: [1.0; 4],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
            },
        });
        let mut dish = p.surfaces[0].clone();
        dish.id = "dish".into();
        dish.source = "radar".into();
        p.surfaces.push(dish);
        p
    }

    #[test]
    fn a_show_draws_its_grid_and_its_generators_at_the_shape_of_their_surfaces() {
        let size = |set: &crate::SourceSet, id: &str| {
            let f = set.frame(id).unwrap();
            (f.width, f.height)
        };
        let mut p = one_wall();
        let (mut set, errors) = crate::SourceSet::open(&p, std::path::Path::new("."));
        assert!(errors.is_empty(), "{errors:?}");
        set.poll_at(0.0);
        // 16:9 for what the wall shows, and the square they come as for what nothing shows.
        assert_eq!(size(&set, "grid"), (1368, 768));
        assert_eq!(size(&set, "radar"), (341, 192));
        assert_eq!(size(&set, "bars"), crate::PATTERN_SIZE);

        // Nothing changed: the same pictures.
        let grid = std::sync::Arc::clone(set.frame("grid").unwrap());
        set.sync(&p);
        assert!(std::sync::Arc::ptr_eq(&grid, set.frame("grid").unwrap()));

        // The grid's surface is pulled in to half the width: it is drawn again at once, tall.
        p.surfaces[0].warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.25, 0.0),
                Vec2::new(0.75, 0.0),
                Vec2::new(0.75, 1.0),
                Vec2::new(0.25, 1.0),
            ],
        });
        set.sync(&p);
        assert_eq!(size(&set, "grid"), (968, 1088));
        assert_eq!(
            size(&set, "radar"),
            (341, 192),
            "the radar's surface has not moved"
        );
        // The radar's surface now shows the left half of it across the whole wall: the whole
        // radar is twice as wide again, and it is drawn so the next time it is asked.
        p.surfaces[1].crop.w = 0.5;
        set.sync(&p);
        set.poll_at(0.1);
        assert_eq!(size(&set, "radar"), (483, 136));
        assert_eq!(size(&set, "grid"), (968, 1088));

        // A set opened again later, or mended after an edit, starts from the same shapes.
        let (mut again, _) = crate::SourceSet::open(&p, std::path::Path::new("."));
        again.poll_at(0.0);
        assert_eq!(size(&again, "grid"), (968, 1088));
        assert_eq!(size(&again, "radar"), (483, 136));
        p.sources.push(lumap_core::project::Source {
            id: "second".into(),
            kind: lumap_core::project::SourceKind::TestPattern {
                pattern: lumap_core::project::TestPattern::Grid,
            },
        });
        p.surfaces[1].source = "second".into();
        p.surfaces[1].crop = Crop::default();
        let cameras = crate::live_input::camera::backend();
        let errors = again.reload_diff(&p, std::path::Path::new("."), &cameras);
        assert!(errors.is_empty(), "{errors:?}");
        again.poll_at(0.2);
        assert_eq!(size(&again, "second"), (1368, 768));
    }
}
