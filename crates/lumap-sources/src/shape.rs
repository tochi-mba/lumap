//! The shape of the place a source is shown in. A picture that can be drawn at any shape (a
//! generator, the alignment grid) is drawn at that one, so a circle in it comes out round on a
//! wall that is not square and its pixels are spent evenly across the surface.

use crate::FrameSource;
use lumap_core::project::{FitMode, Project, Surface};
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
    shown_on(project, source).map(|(_, aspect)| aspect)
}

/// The surface that speaks for `source` (see [`shown_aspect`]), and the shape it gives.
fn shown_on<'a>(project: &'a Project, source: &str) -> Option<(&'a Surface, f64)> {
    project
        .surfaces
        .iter()
        .filter(|surface| surface.source == source && !takes_a_slanted_part(surface))
        .filter_map(|surface| shape_of(project, surface).map(|shape| (surface, shape)))
        .max_by(|(_, a), (_, b)| a.0.total_cmp(&b.0))
        .map(|(surface, (_, aspect))| (surface, aspect))
}

/// How a person chose that pictures sit on `surface`: by hand, or with a cue or a controller,
/// which moves it off Stretch without saying who did. `None` when nobody has, and on a surface
/// that shows its share of one picture, where the choice does nothing.
fn chosen_fit(surface: &Surface) -> Option<FitMode> {
    let fit = &surface.fit;
    (surface.source_quad.is_none() && (fit.chosen || !fit.is_stretch())).then_some(fit.mode)
}

/// Tells `src`, the source `id`, about the place it is shown in: what was chosen for it, then
/// its shape. True when that changes the picture it gives.
pub(crate) fn tell(src: &mut dyn FrameSource, project: &Project, id: &str) -> bool {
    let place = shown_on(project, id);
    src.set_shown_fit(place.and_then(|(surface, _)| chosen_fit(surface)));
    src.set_shown_aspect(place.map(|(_, aspect)| aspect))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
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
    fn a_tall_scene_fits_itself_until_somebody_chooses_how() {
        use lumap_core::project::{Fit, GeneratorKind, SourceKind};
        /// The size of the picture `p` gives its dish, after a change made while it runs.
        fn drawn(set: &mut crate::SourceSet, p: &Project, at: f64) -> (u32, u32) {
            set.sync(p);
            set.poll_at(at);
            let f = set.frame("radar").unwrap();
            (f.width, f.height)
        }
        let by_hand = |mode| Fit {
            chosen: true,
            ..Fit::of(mode)
        };
        let mut p = one_wall();
        let (mut set, errors) = crate::SourceSet::open(&p, std::path::Path::new("."));
        assert!(errors.is_empty(), "{errors:?}");
        // A look that takes any shape has the wall's, whatever was chosen.
        for (i, mode) in FitMode::ALL.into_iter().enumerate() {
            p.surfaces[1].fit = by_hand(mode);
            assert_eq!(drawn(&mut set, &p, i as f64), (341, 192), "{mode:?}");
        }

        let radar = p.sources.iter_mut().find(|s| s.id == "radar").unwrap();
        if let SourceKind::Generator { pattern, .. } = &mut radar.kind {
            *pattern = GeneratorKind::NeonSubway;
        }
        let own = (256, 456);
        for (i, (fit, size)) in [
            // Nobody chose: whole, with its soft sides.
            (Fit::default(), (811, 456)),
            // Fill and Stretch are the surface's to do, with the art as it is.
            (by_hand(FitMode::Fill), own),
            (by_hand(FitMode::Whole), (811, 456)),
            (by_hand(FitMode::Stretch), own),
            (Fit::default(), (811, 456)),
            // A controller's Fill counts too.
            (Fit::of(FitMode::Fill), own),
        ]
        .into_iter()
        .enumerate()
        {
            p.surfaces[1].fit = fit;
            assert_eq!(drawn(&mut set, &p, 5.0 + i as f64), size, "{fit:?}");
        }
        // With Fill the scene covers the wall in its own shape: all of its width, under a
        // third of its height, and no bar.
        let on = p.placed(&p.surfaces[1], (1920, 1080), own);
        assert!(
            (on.crop.w - 1.0).abs() < 1e-9 && on.edge.is_none(),
            "{on:?}"
        );
        assert!((0.3..0.33).contains(&on.crop.h), "{on:?}");

        // A place near its shape trims it by itself, and shows all of it to who asked for that.
        p.surfaces[1].warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.3, 0.0),
                Vec2::new(0.693_75, 0.0),
                Vec2::new(0.693_75, 1.0),
                Vec2::new(0.3, 1.0),
            ],
        });
        p.surfaces[1].fit = Fit::default();
        assert_eq!(drawn(&mut set, &p, 20.0), (256, 366));
        p.surfaces[1].fit = by_hand(FitMode::Whole);
        assert_eq!(drawn(&mut set, &p, 21.0), (319, 456));
        // One share of a picture laid across several has no choice of its own.
        p.surfaces[1].fit = by_hand(FitMode::Fill);
        p.surfaces[1].source_quad = Some(Quad::full_frame().corners);
        assert_eq!(drawn(&mut set, &p, 22.0), (256, 366));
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
