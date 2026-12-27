//! Fourteen photorealistic Odyssey architectural, deep-sea, cosmic, and prismatic projection
//! scenes. Each is drawn at its photograph's own shape, ends softly at its border, throws
//! nothing where the photograph is dark, and closes its 12 s loop with no seam: whatever moves
//! through it goes round a whole number of times and is never seen to arrive or to vanish.

use super::canvas::{cover, off_line, smoothstep, Canvas};
use super::scenes::EmbeddedTex;
use super::{hash, hsv_to_rgb};
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::sync::OnceLock;

#[path = "scenes_living.rs"]
mod living;
#[path = "scenes_living_more.rs"]
mod living_more;

/// How many streaks of rain fall in the alley at once, one to a column of the picture.
const RAIN: usize = 30;
/// How many paper cranes rise through the paper forest.
const CRANES: usize = 6;
/// How many stars glint in the stained glass.
const GLINTS: usize = 24;
/// How long each arm of a glint is, in the square measure.
const GLINT_ARM: f64 = 0.035;
/// How many fireflies rise over the village.
const FIREFLIES: usize = 14;

fn abyssal_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/abyssal_hallway.jpg"),
            1.14,
        )
    })
}

fn airlock_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/orbital_airlock.jpg"),
            1.12,
        )
    })
}

fn escher_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/escher_stairwell.jpg"),
            1.14,
        )
    })
}

fn jelly_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/biolum_jellyfish.jpg"),
            1.08,
        )
    })
}

fn rift_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/monolith_rift.jpg"),
            1.12,
        )
    })
}

fn saturn_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/floating_saturn.jpg"),
            1.08,
        )
    })
}

fn alley_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/nocturnal_alley.jpg"),
            1.14,
        )
    })
}

fn tesseract_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/tesseract_prism.jpg"),
            1.10,
        )
    })
}

fn ghibli_workshop_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/ghibli_workshop.jpg"),
            1.10,
        )
    })
}

fn neon_subway_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/neon_subway.jpg"),
            1.10,
        )
    })
}

fn paper_forest_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/paper_forest.jpg"),
            1.10,
        )
    })
}

fn ukiyoe_storm_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/ukiyoe_storm.jpg"),
            1.10,
        )
    })
}

fn stained_glass_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/stained_glass_waltz.jpg"),
            1.10,
        )
    })
}

fn stopmotion_village_tex() -> &'static EmbeddedTex {
    static TEX: OnceLock<EmbeddedTex> = OnceLock::new();
    TEX.get_or_init(|| {
        EmbeddedTex::from_jpeg(
            include_bytes!("../../../../assets/scenes/stopmotion_village.jpg"),
            1.10,
        )
    })
}

/// Where the point is on a square picture shown whole in the middle of the canvas (`0..1`
/// across and down it; outside that off the picture), and how much of the picture's light is
/// kept there: none on its outermost pixels and beyond, all of it 0.06 further in.
fn square_fit(c: &Canvas, u: f64, v: f64) -> (f64, f64, f64) {
    let (sx, sy) = c.sq(u, v);
    let (pu, pv) = (sx + 0.5, sy + 0.5);
    let border = pu.min(1.0 - pu).min(pv).min(1.0 - pv);
    let lip = 0.5 * c.px;
    (pu, pv, smoothstep(lip, lip + 0.06, border))
}

/// How much of a paper crane covers the point `(x, y)`, measured in half wingspans from its
/// body with `y` down: two tapering wings, raised or lowered by `flap` (`-1..=1`), a neck
/// ahead of it and a tail behind. `soft` is one pixel in the same measure. The left wing is
/// the brighter fold of the paper.
fn crane(x: f64, y: f64, flap: f64, soft: f64) -> f64 {
    let tip = -0.15 - 0.5 * flap;
    let wing = |side: f64, fold: f64| {
        let along = ((x * side + y * tip) / (1.0 + tip * tip)).clamp(0.0, 1.0);
        let off = (x - side * along).hypot(y - tip * along);
        fold * cover(0.17 * (1.0 - 0.85 * along) - off, soft)
    };
    let body = 0.85 * cover(0.055 - off_line(x, y, (0.0, -0.45), (0.0, 0.3)), soft);
    wing(-1.0, 1.0).max(wing(1.0, 0.7)).max(body)
}

/// A four-pointed glint at `(dx, dy)` from its middle (square measure): a bright core and two
/// thin arms. `thin` is how wide an arm is.
fn glint(dx: f64, dy: f64, thin: f64) -> f64 {
    if dx.abs() >= GLINT_ARM || dy.abs() >= GLINT_ARM {
        return 0.0;
    }
    let arm = |along: f64, across: f64| {
        (1.0 - along.abs() / GLINT_ARM).powi(2) * (-(across / thin).powi(2)).exp()
    };
    (-(dx * dx + dy * dy) / (0.006 * 0.006)).exp() + 0.7 * arm(dx, dy) + 0.7 * arm(dy, dx)
}

pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    let frame = match kind {
        GeneratorKind::AbyssalHallway => living::render_abyssal(abyssal_tex(), t, c, color),
        GeneratorKind::OrbitalAirlock => living::render_airlock(airlock_tex(), t, c, color),
        GeneratorKind::EscherStairwell => living_more::render_escher(escher_tex(), t, c, color),
        GeneratorKind::BiolumJellyfish => living_more::render_jelly(jelly_tex(), t, c, color),
        GeneratorKind::MonolithRift => living_more::render_rift(rift_tex(), t, c, color),
        GeneratorKind::FloatingSaturn => living_more::render_saturn(saturn_tex(), t, c, color),
        GeneratorKind::NocturnalAlley => living_more::render_alley(alley_tex(), t, c, color),
        GeneratorKind::TesseractPrism => {
            living_more::render_tesseract(tesseract_tex(), t, c, color)
        }
        GeneratorKind::GhibliWorkshop => {
            living_more::render_workshop(ghibli_workshop_tex(), t, c, color)
        }
        GeneratorKind::NeonSubway => living_more::render_subway(neon_subway_tex(), t, c, color),
        GeneratorKind::PaperForest => living::render_paper_forest(paper_forest_tex(), t, c, color),
        GeneratorKind::UkiyoeStorm => living::render_ukiyoe_storm(ukiyoe_storm_tex(), t, c, color),
        GeneratorKind::StainedGlassWaltz => {
            living_more::render_stained_glass(stained_glass_tex(), t, c, color)
        }
        GeneratorKind::StopmotionVillage => {
            living_more::render_village(stopmotion_village_tex(), t, c, color)
        }
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_square_picture_is_shown_whole_in_the_middle_of_any_canvas() {
        let square = Canvas::new(128, 128);
        assert_eq!(
            square_fit(&square, 0.25, 0.75),
            (0.25, 0.75, 1.0),
            "a square canvas is the picture"
        );
        assert!(
            square_fit(&square, 0.5, 0.5 / 128.0).2 < 1e-9,
            "black on its last pixels"
        );
        // On a wide canvas it keeps its shape in the middle, and the sides are off it.
        let wide = Canvas::new(256, 128);
        assert_eq!(square_fit(&wide, 0.5, 0.5), (0.5, 0.5, 1.0));
        let (pu, _, edge) = square_fit(&wide, 0.25, 0.5);
        assert_eq!(
            (pu, edge),
            (0.0, 0.0),
            "a quarter in is the picture's left edge"
        );
        let (pu, _, edge) = square_fit(&wide, 0.1, 0.5);
        assert!(pu < 0.0 && edge == 0.0, "and further out is off it");
        let tall = Canvas::new(128, 256);
        assert_eq!(square_fit(&tall, 0.5, 0.75).1, 1.0);
        assert_eq!(square_fit(&tall, 0.5, 0.9).2, 0.0);
    }

    #[test]
    fn a_crane_has_two_wings_a_neck_and_a_tail() {
        let soft = 0.05;
        assert_eq!(crane(0.0, 0.0, 0.0, soft), 1.0, "where the wings meet");
        // Half way along each wing, on its middle line: the left is the brighter fold.
        let (left, right) = (
            crane(-0.5, -0.075, 0.0, soft),
            crane(0.5, -0.075, 0.0, soft),
        );
        assert_eq!((left, right), (1.0, 0.7));
        assert_eq!(crane(0.0, -0.4, 0.0, soft), 0.85, "the neck ahead");
        assert_eq!(crane(0.0, 0.25, 0.0, soft), 0.85, "the tail behind");
        // Wings up, wings down: the tip moves and the paper with it.
        assert!(crane(-0.9, -0.585, 1.0, soft) > 0.5, "raised");
        assert_eq!(crane(-0.9, -0.585, -1.0, soft), 0.0);
        assert!(crane(-0.9, 0.315, -1.0, soft) > 0.5, "lowered");
        // Nothing beyond the wing tips or far from the body.
        assert_eq!(crane(1.25, 0.0, 0.0, soft), 0.0);
        assert_eq!(crane(0.6, 0.9, 0.0, soft), 0.0);
    }

    #[test]
    fn a_glint_is_a_core_with_four_thin_arms() {
        let thin = 0.0022;
        assert!(
            (glint(0.0, 0.0, thin) - 2.4).abs() < 1e-12,
            "core and both arms"
        );
        assert!(glint(0.02, 0.0, thin) > 0.1, "along an arm");
        assert!(glint(0.0, -0.02, thin) > 0.1, "and the other");
        assert!(glint(0.02, 0.02, thin) < 1e-9, "dark between the arms");
        assert_eq!(glint(0.035, 0.0, thin), 0.0, "and it ends");
        assert_eq!(glint(0.0, 0.05, thin), 0.0);
    }

    /// The outermost ring of pixels.
    fn ring(f: &Frame) -> Vec<[u8; 4]> {
        let (w, h) = (i64::from(f.width), i64::from(f.height));
        let mut out = Vec::new();
        for x in 0..w {
            out.push(f.pixel(x, 0));
            out.push(f.pixel(x, h - 1));
        }
        for y in 0..h {
            out.push(f.pixel(0, y));
            out.push(f.pixel(w - 1, y));
        }
        out
    }

    /// The scenes this file draws.
    const ODYSSEY: [GeneratorKind; 14] = [
        GeneratorKind::AbyssalHallway,
        GeneratorKind::OrbitalAirlock,
        GeneratorKind::EscherStairwell,
        GeneratorKind::BiolumJellyfish,
        GeneratorKind::MonolithRift,
        GeneratorKind::FloatingSaturn,
        GeneratorKind::NocturnalAlley,
        GeneratorKind::TesseractPrism,
        GeneratorKind::GhibliWorkshop,
        GeneratorKind::NeonSubway,
        GeneratorKind::PaperForest,
        GeneratorKind::UkiyoeStorm,
        GeneratorKind::StainedGlassWaltz,
        GeneratorKind::StopmotionVillage,
    ];

    #[test]
    fn every_odyssey_scene_ends_in_black_and_shows_its_picture() {
        for kind in ODYSSEY {
            let own = crate::generator::native_size(kind);
            // Its own size, a small square, and a wide and a tall canvas.
            for (w, h) in [own, (48, 48), (96, 54), (54, 96)] {
                for t in [0.0, 4.2, 11.99] {
                    let f = render(kind, t, Canvas::new(w, h), [1.0; 4]).unwrap();
                    assert_eq!((f.width, f.height), (w, h), "{kind:?}");
                    assert!(
                        ring(&f).iter().all(|p| *p == [0, 0, 0, 255]),
                        "{kind:?} at {w}x{h}, {t} s: the border is black"
                    );
                    assert!(
                        f.rgba.chunks_exact(4).any(|p| p[0] > 40 || p[2] > 40),
                        "{kind:?} at {w}x{h}, {t} s shows something"
                    );
                }
            }
        }
        // And it draws nothing that is not its own.
        assert!(render(GeneratorKind::Plasma, 0.0, Canvas::new(8, 8), [1.0; 4]).is_none());
    }

    #[test]
    fn rain_falls_through_the_alley_and_the_loop_closes() {
        let c = Canvas::new(96, 170);
        let start = render(GeneratorKind::NocturnalAlley, 0.0, c, [1.0; 4]).unwrap();
        let end = render(GeneratorKind::NocturnalAlley, 12.0, c, [1.0; 4]).unwrap();
        assert_eq!(start.rgba, end.rgba, "the loop closes");
        let a = render(GeneratorKind::NocturnalAlley, 3.0, c, [1.0; 4]).unwrap();
        let b = render(GeneratorKind::NocturnalAlley, 3.1, c, [1.0; 4]).unwrap();
        let moved = a
            .rgba
            .chunks_exact(4)
            .zip(b.rgba.chunks_exact(4))
            .filter(|(p, q)| p[2].abs_diff(q[2]) > 6)
            .count();
        assert!(moved > 20, "{moved} pixels changed as the rain fell");
    }
}
