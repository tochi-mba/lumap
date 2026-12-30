//! The shape of the place a source is shown in. A picture that can be drawn at any shape (a
//! generator, the alignment grid) is drawn at that one, so a circle in it comes out round on a
//! wall that is not square and its pixels are spent evenly across the surface.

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

/// How many pixels across and down something of the shape `warp` is on a picture `width` by
/// `height`: the middle of its two sides each way.
#[must_use]
pub fn pixels_across(warp: &WarpKind, (width, height): (u32, u32)) -> (f64, f64) {
    let corners = match warp {
        WarpKind::Quad(quad) => quad.corners,
        WarpKind::Bezier(mesh) => mesh.outer_quad().corners,
    };
    let (ow, oh) = (f64::from(width), f64::from(height));
    let side = |a: usize, b: usize| {
        ((corners[a].x - corners[b].x) * ow).hypot((corners[a].y - corners[b].y) * oh)
    };
    (
        0.5 * (side(0, 1) + side(3, 2)),
        0.5 * (side(0, 3) + side(1, 2)),
    )
}

/// The fewest pixels the short side of a widget or clock is drawn with, however small its
/// surface: under this the projector's own pixels are coarser than the picture.
pub const SHORT_LEAST: u32 = 288;
/// The most: a whole projector's height.
pub const SHORT_MOST: u32 = 1080;
/// The most pixels its long side is drawn with.
const LONG_MOST: f64 = 2560.0;
/// The short side is a multiple of this, so a corner being dragged does not ask for another
/// size at every pixel.
const SHORT_STEP: f64 = 72.0;
/// Shapes are told apart in steps of this share: a picture is never stretched by more than half
/// of one, which nobody can see.
const SHAPE_STEP: f64 = 1.02;

/// The place a source is shown in: its shape, and how many projector pixels it is worth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownPlace {
    /// How many times as wide as it is tall the whole of the source would be.
    pub aspect: f64,
    /// The shorter side of the whole of the source, in projector pixels.
    pub short: f64,
}

impl ShownPlace {
    /// The size to draw a picture at for this place: its shape, sharp for as many pixels as the
    /// projector gives it (`SHORT_LEAST` to `SHORT_MOST` on the short side).
    #[must_use]
    pub fn picture(self) -> (u32, u32) {
        let aspect = if self.aspect.is_finite() && self.aspect > 0.0 {
            self.aspect.clamp(1.0 / 16.0, 16.0)
        } else {
            1.0
        };
        let long = SHAPE_STEP.powf((aspect.ln().abs() / SHAPE_STEP.ln()).round());
        let short = if self.short.is_finite() {
            self.short
        } else {
            0.0
        };
        let short = ((short / SHORT_STEP).ceil() * SHORT_STEP)
            .clamp(f64::from(SHORT_LEAST), f64::from(SHORT_MOST))
            .min(LONG_MOST / long);
        let (short, long) = (short.round() as u32, (short * long).round() as u32);
        if aspect < 1.0 {
            (short, long)
        } else {
            (long, short)
        }
    }
}

/// How big the whole of the source of `surface` would be on its output, in that output's
/// pixels, at the scale the surface shows its part of it: wide and tall.
fn size_of(project: &Project, surface: &Surface) -> Option<(f64, f64)> {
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
    let wide = 0.5 * (side(0, 1) + side(3, 2)) / surface.crop.w;
    let tall = 0.5 * (side(0, 3) + side(1, 2)) / surface.crop.h;
    let sound = |v: f64| v.is_finite() && v > 0.0;
    (sound(wide) && sound(tall) && sound(wide / tall)).then_some((wide, tall))
}

/// How big `surface` is on its output, in that output's pixels, and how many times as wide as
/// it is tall the whole of its source would be at the scale the surface shows its part of it.
fn shape_of(project: &Project, surface: &Surface) -> Option<(f64, f64)> {
    let (wide, tall) = size_of(project, surface)?;
    Some((wide * tall * surface.crop.w * surface.crop.h, wide / tall))
}

/// How many times as wide as it is tall `surface` is (see [`shown_aspect`]).
#[must_use]
pub fn surface_aspect(project: &Project, surface: &Surface) -> Option<f64> {
    shape_of(project, surface).map(|(_, aspect)| aspect)
}

/// How many times as wide as it is tall the ambient piece showing `source` is: its surface, or
/// the part of it the piece keeps to. `None` when no piece shows it.
pub(crate) fn piece_aspect(project: &Project, source: &str) -> Option<f64> {
    let piece = project.ambient.pieces.iter().find(|p| p.source == source)?;
    let whole = surface_aspect(project, project.surface(&piece.surface)?)?;
    let part = piece.zone.map_or(1.0, |z| z.w / z.h);
    Some(whole * part).filter(|a| a.is_finite() && *a > 0.0)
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
    largest_showing(project, source).map(|(_, aspect)| aspect)
}

/// The largest surface that shows `source`, and how many times as wide as it is tall it is: the
/// one a picture is drawn for (see [`shown_aspect`]).
pub(crate) fn largest_showing<'a>(
    project: &'a Project,
    source: &str,
) -> Option<(&'a Surface, f64)> {
    let direct = project
        .surfaces
        .iter()
        .filter(|surface| surface.source == source && !takes_a_slanted_part(surface))
        .filter_map(|surface| shape_of(project, surface).map(|shape| (surface, shape)));
    let ambient = project
        .ambient
        .pieces
        .iter()
        .filter(|piece| piece.source == source)
        .filter_map(|piece| {
            let surface = project.surface(&piece.surface)?;
            if takes_a_slanted_part(surface) {
                return None;
            }
            let (wide, tall) = size_of(project, surface)?;
            let (zw, zh) = piece.zone.map_or((1.0, 1.0), |z| (z.w, z.h));
            let (pw, ph) = (wide * zw, tall * zh);
            let sound = |v: f64| v.is_finite() && v > 0.0;
            if !sound(pw) || !sound(ph) || !sound(pw / ph) {
                return None;
            }
            let area = pw * ph * surface.crop.w * surface.crop.h;
            Some((surface, (area, pw / ph)))
        });
    direct
        .chain(ambient)
        .max_by(|a, b| a.1 .0.total_cmp(&b.1 .0))
        .map(|(surface, (_, aspect))| (surface, aspect))
}

/// How a person chose that pictures sit on the largest surface showing `source`, when somebody
/// has (`None` when nobody has, or when no surface shows it). A fit moved off `Stretch` (by a
/// cue or a controller) counts as a choice too.
#[must_use]
pub fn chosen_fit(project: &Project, source: &str) -> Option<FitMode> {
    let (surface, _) = largest_showing(project, source)?;
    let fit = surface.fit;
    (fit.chosen || !fit.is_stretch()).then_some(fit.mode)
}

/// The place the source `source` is shown in: that of the largest surface that shows it (see
/// [`shown_aspect`]).
pub fn shown_place(project: &Project, source: &str) -> Option<ShownPlace> {
    let direct = project
        .surfaces
        .iter()
        .filter(|surface| surface.source == source && !takes_a_slanted_part(surface))
        .filter_map(|surface| {
            let (area, aspect) = shape_of(project, surface)?;
            let (wide, tall) = size_of(project, surface)?;
            let place = ShownPlace {
                aspect,
                short: wide.min(tall),
            };
            Some((area, place))
        });
    let ambient = project
        .ambient
        .pieces
        .iter()
        .filter(|piece| piece.source == source)
        .filter_map(|piece| {
            let surface = project.surface(&piece.surface)?;
            if takes_a_slanted_part(surface) {
                return None;
            }
            let (wide, tall) = size_of(project, surface)?;
            let (zw, zh) = piece.zone.map_or((1.0, 1.0), |z| (z.w, z.h));
            let (pw, ph) = (wide * zw, tall * zh);
            let sound = |v: f64| v.is_finite() && v > 0.0;
            if !sound(pw) || !sound(ph) || !sound(pw / ph) {
                return None;
            }
            let area = pw * ph * surface.crop.w * surface.crop.h;
            let place = ShownPlace {
                aspect: pw / ph,
                short: pw.min(ph),
            };
            Some((area, place))
        });
    direct
        .chain(ambient)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, place)| place)
}

/// The surfaces that show `source` in another shape than the one it is drawn for (that of its
/// largest surface): it is stretched there by more than a seventh.
pub fn stretched_on(project: &Project, source: &str) -> Vec<String> {
    let Some(place) = shown_place(project, source) else {
        return Vec::new();
    };
    project
        .surfaces
        .iter()
        .filter(|s| s.source == source && !takes_a_slanted_part(s))
        .filter(|s| {
            shape_of(project, s)
                .is_some_and(|(_, aspect)| (aspect / place.aspect).ln().abs() > 0.14)
        })
        .map(|s| s.id.clone())
        .collect()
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
                own: lumap_core::project::LookTuning::default(),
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

    #[test]
    fn a_place_is_drawn_at_its_shape_and_as_sharp_as_its_surface() {
        let at = |aspect, short| ShownPlace { aspect, short }.picture();
        assert_eq!(at(1.0, 700.0), (720, 720));
        assert_eq!(
            at(1.0, 5000.0),
            (1080, 1080),
            "never past a projector's height"
        );
        assert_eq!(at(1.0, 40.0), (288, 288));
        for aspect in [16.0 / 9.0, 0.4, 3.3, 8.0] {
            let (w, h) = at(aspect, 600.0);
            let drawn = f64::from(w) / f64::from(h);
            assert!((drawn / aspect - 1.0).abs() < 0.011, "{aspect}: {drawn}");
            assert!(w.max(h) <= 2560);
        }
        // A corner moved by a pixel asks for the same picture.
        assert_eq!(at(1.6, 600.0), at(1.601, 601.0));
        assert_eq!(at(f64::NAN, f64::NAN), (288, 288));
    }

    #[test]
    fn a_source_on_two_shapes_takes_the_larger_and_names_the_other() {
        let mut p = demo_project();
        let mut big = p.surfaces[0].clone();
        big.source = "both".into();
        big.id = "wall".into();
        big.source_quad = None;
        big.crop = Crop::default();
        let quad = |w: f64, h: f64| {
            WarpKind::Quad(Quad {
                corners: [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(w, 0.0),
                    Vec2::new(w, h),
                    Vec2::new(0.0, h),
                ],
            })
        };
        big.warp = quad(0.8, 0.8);
        let mut door = big.clone();
        door.id = "door".into();
        door.warp = quad(0.1, 0.6);
        let mut same = big.clone();
        same.id = "small wall".into();
        same.warp = quad(0.2, 0.2);
        p.surfaces = vec![door, big, same];
        let place = shown_place(&p, "both").unwrap();
        assert_eq!(Some(place.aspect), shown_aspect(&p, "both"));
        assert!(place.aspect > 1.0, "the wall's: {}", place.aspect);
        assert_eq!(stretched_on(&p, "both"), vec!["door".to_string()]);
        assert!(stretched_on(&p, "nothing").is_empty());
        assert_eq!(shown_place(&p, "nothing"), None);
    }

    #[test]
    fn a_tall_scene_fits_itself_until_somebody_chooses_how() {
        use lumap_core::project::{Fit, GeneratorKind, LookTuning, Source, SourceKind};
        let drawn = |set: &crate::SourceSet| {
            let f = set.frame("subway").unwrap();
            (f.width, f.height)
        };
        let subway_kind = SourceKind::Generator {
            pattern: GeneratorKind::NeonSubway,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: LookTuning::default(),
        };
        let mut p = one_wall();
        p.sources.push(Source {
            id: "subway".into(),
            kind: subway_kind.clone(),
        });
        p.surfaces[1].source = "subway".into();
        let (mut set, errors) = crate::SourceSet::open(&p, std::path::Path::new("."));
        assert!(errors.is_empty(), "{errors:?}");
        // Nobody chose: the 16:9 wall gets the tall scene whole with soft sides.
        assert_eq!(chosen_fit(&p, "subway"), None);
        assert_eq!(chosen_fit(&p, "nothing"), None);
        set.poll_at(0.0);
        assert_eq!(drawn(&set), (811, 456));

        // Choosing Fill or Stretch hands the art straight to the surface.
        for mode in [FitMode::Fill, FitMode::Stretch] {
            p.surfaces[1].fit = Fit {
                chosen: true,
                ..Fit::of(mode)
            };
            assert_eq!(chosen_fit(&p, "subway"), Some(mode));
            set.sync(&p);
            set.poll_at(0.1);
            assert_eq!(drawn(&set), (256, 456), "{mode:?}");
        }

        // A cue or controller moving off 0 counts as a choice too.
        p.surfaces[1].fit = Fit::of(FitMode::Fill);
        assert_eq!(chosen_fit(&p, "subway"), Some(FitMode::Fill));
        set.sync(&p);
        set.poll_at(0.2);
        assert_eq!(drawn(&set), (256, 456));

        // Back to Automatic (Fit::for_content) restores automatic fitting.
        p.surfaces[1].fit = Fit::for_content(&subway_kind);
        assert_eq!(chosen_fit(&p, "subway"), None);
        set.sync(&p);
        set.poll_at(0.3);
        assert_eq!(drawn(&set), (811, 456));

        // On a surface near the art's shape (0.7), Automatic cuts and Whole shows all of it.
        p.surfaces[1].warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.39375, 0.0),
                Vec2::new(0.39375, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        });
        set.sync(&p);
        set.poll_at(0.4);
        assert_eq!(drawn(&set), (256, 366));
        p.surfaces[1].fit = Fit {
            chosen: true,
            ..Fit::of(FitMode::Whole)
        };
        assert_eq!(chosen_fit(&p, "subway"), Some(FitMode::Whole));
        set.sync(&p);
        set.poll_at(0.5);
        assert_eq!(drawn(&set), (319, 456));

        // When two surfaces show one tall scene, the largest surface's choice wins.
        let mut small = p.surfaces[1].clone();
        small.id = "small".into();
        small.fit = Fit {
            chosen: true,
            ..Fit::of(FitMode::Fill)
        };
        small.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.1, 0.0),
                Vec2::new(0.1, 0.2),
                Vec2::new(0.0, 0.2),
            ],
        });
        p.surfaces.push(small);
        assert_eq!(chosen_fit(&p, "subway"), Some(FitMode::Whole));
    }
}
