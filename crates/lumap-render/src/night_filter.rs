//! Projector-friendly warm-amber colour shift and peak-luminance glare cap for Evening Wind-Down.

use crate::mask_raster::MaskRaster;
use crate::scene::{MaskCache, Post, Scene, SurfaceDraw};
use lumap_core::geom::Vec2;
use lumap_core::night::NightAppearance;
use lumap_core::project::{BlendMode, Crop};
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::Frame;
use std::sync::{Arc, OnceLock};

/// Returns `[R, G, B]` multipliers for a warm-amber shift at `warmth` (`0.0..=1.0`).
///
/// At `warmth == 0.0`, returns `[1.0, 1.0, 1.0]` so inactive rendering is bit-identical.
#[must_use]
pub fn amber_gain(warmth: f32) -> [f64; 3] {
    let w = if warmth.is_finite() {
        f64::from(warmth).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if w <= 0.0 {
        return [1.0, 1.0, 1.0];
    }
    [1.0, 1.0 - 0.28 * w, 1.0 - 0.78 * w]
}

/// Applies warm-amber channel attenuation and a hard peak-luminance ceiling to `post`.
///
/// Leaves `0.0` black levels and dark masks untouched, and does nothing when inactive.
pub fn apply_night_to_post(post: &mut Post, warmth: f32, max_luminance: f32) {
    let w = if warmth.is_finite() {
        warmth.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cap = if max_luminance.is_finite() {
        max_luminance.clamp(0.05, 1.0)
    } else {
        1.0
    };
    if w <= 0.0 && cap >= 1.0 - 1e-6 {
        return;
    }
    let gain = amber_gain(w);
    for (chan, mult) in post.color.gain.iter_mut().zip(gain) {
        let base = if chan.is_finite() {
            chan.clamp(0.0, 2.0)
        } else {
            1.0
        };
        *chan = (base * mult).clamp(0.0, 2.0);
    }
    let master = if post.master.is_finite() {
        post.master.clamp(0.0, 1.0)
    } else {
        1.0
    };
    post.master = (master * f64::from(cap)).clamp(0.0, 1.0);
}

/// Pure RGB helper applying warm-amber attenuation and peak-luminance cap to a single pixel.
#[must_use]
pub fn apply_night_rgb(rgb: [f64; 3], warmth: f32, max_luminance: f32) -> [f64; 3] {
    let gain = amber_gain(warmth);
    let cap = if max_luminance.is_finite() {
        f64::from(max_luminance).clamp(0.05, 1.0)
    } else {
        1.0
    };
    [0, 1, 2].map(|i| (rgb[i].clamp(0.0, 1.0) * gain[i] * cap).clamp(0.0, cap))
}

impl Scene {
    /// Applies an interpolated [`NightAppearance`] to this scene's post pass (no-op when inactive).
    pub fn apply_night_appearance(&mut self, appearance: NightAppearance) {
        if appearance.is_active() {
            apply_night_to_post(&mut self.post, appearance.warmth, appearance.max_luminance);
        }
    }

    /// Lays a night of its own on the ambient pieces alone, while the scene crosses to or from a
    /// show that plays as it was made: `light` (`0.0..=1.0`) of their brightness and the amber
    /// of `warmth`, the same on the wall as [`apply_night_to_post`] with that cap and warmth.
    /// The cap there comes after the output's gamma and here before it, hence the power. A
    /// multiplied piece only shades what is under it, which is dimmed already. Where bright
    /// pieces are added or screened over each other the sum may come out brighter than that
    /// cap would leave it: they are dimmed one by one, before they are mixed.
    pub fn lay_night_on_ambient(&mut self, light: f64, warmth: f32) {
        let dim = light.clamp(0.0, 1.0).powf(self.post.color.gamma.max(1e-3));
        let tint = amber_gain(warmth).map(|gain| gain * dim);
        for draw in &mut self.draws {
            if draw.id.starts_with("ambient-piece-") && draw.blend_mode != BlendMode::Multiply {
                draw.tint = tint;
            }
        }
    }

    /// Adds a tiny low-glare warm-amber orientation sliver near the bottom edge when asleep.
    ///
    /// Intended for scenes dimmed to sleep where `post.blackout` is `false` (surfaces cleared or
    /// faded out) so only the subtle floor/door bar stays visible.
    pub fn add_orientation_sliver(
        &mut self,
        cache: &mut MaskCache,
        warmth: f32,
        max_luminance: f32,
    ) {
        static SLIVER: OnceLock<Arc<Frame>> = OnceLock::new();
        let frame = SLIVER.get_or_init(|| Arc::new(Frame::solid(4, 4, [255, 150, 55, 255])));
        let quad = Quad {
            corners: [
                Vec2::new(0.35, 0.985),
                Vec2::new(0.65, 0.985),
                Vec2::new(0.65, 0.995),
                Vec2::new(0.35, 0.995),
            ],
        };
        let id = "night-orientation-sliver".to_string();
        let Ok(mesh) = cache.warp(&id, &WarpKind::Quad(quad), 1) else {
            return;
        };
        let cap = if max_luminance.is_finite() {
            f64::from(max_luminance).clamp(0.05, 1.0)
        } else {
            0.55
        };
        let _ = amber_gain(warmth);
        self.draws.push(SurfaceDraw {
            id: id.clone(),
            mesh,
            frame: Arc::clone(frame),
            look: None,
            source_id: id,
            opacity: (0.14 * cap).clamp(0.02, 0.14),
            level: 1.0,
            tint: [1.0; 3],
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            source_map: None,
            edge: None,
            mask: MaskRaster::shared_unit_full(),
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::software;
    use lumap_core::mask::Mask;
    use lumap_core::night::NightModeConfig;
    use lumap_core::project::{demo_project, Source, SourceKind};
    use lumap_sources::SourceSet;
    use std::path::Path;

    fn solid_white_project() -> (lumap_core::project::Project, SourceSet) {
        let mut p = demo_project();
        for o in &mut p.outputs {
            o.width = 64;
            o.height = 36;
        }
        p.sources.push(Source {
            id: "white-card".into(),
            kind: SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
        });
        p.surfaces[0].source = "white-card".into();
        p.surfaces[0].opacity = 1.0;
        p.surfaces[0].level = 1.0;
        let (mut sources, errs) = SourceSet::open(&p, Path::new("."));
        assert!(errs.is_empty());
        sources.poll();
        (p, sources)
    }

    /// A light warms itself and gives back what this takes (`lumap_core::lamps`), so the two
    /// must be the same rule.
    #[test]
    fn a_light_gives_back_exactly_what_the_evening_takes() {
        for step in 0_u8..=10 {
            let warmth = f32::from(step) / 10.0;
            let (taken, given) = (amber_gain(warmth), lumap_core::lamps::evening_tint(warmth));
            for c in 0..3 {
                assert!((taken[c] - f64::from(given[c])).abs() < 1e-6, "{warmth}");
            }
        }
    }

    #[test]
    fn inactive_night_mode_is_bit_identical_to_baseline() {
        let mut p = demo_project();
        for o in &mut p.outputs {
            o.width = 64;
            o.height = 36;
        }
        let (mut sources, errs) = SourceSet::open(&p, Path::new("."));
        assert!(errs.is_empty());
        sources.poll();

        let base_scene = Scene::build(&p, "left", &sources, 4).unwrap();
        let base_img = software::render(&base_scene);

        assert_eq!(p.night_mode, NightModeConfig::default());
        p.night_mode.warmth = 0.0;
        p.night_mode.max_luminance = 1.0;
        p.night_mode.enabled = true;
        let zero_scene = Scene::build(&p, "left", &sources, 4).unwrap();
        let zero_img = software::render(&zero_scene);
        assert_eq!(base_img.as_raw(), zero_img.as_raw());
    }

    #[test]
    fn warm_amber_attenuates_blue_preserves_black_and_clamps_white_glare() {
        let (mut p, sources) = solid_white_project();
        p.surfaces[0].masks.push(Mask::hole(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(0.25, 0.0),
            Vec2::new(0.25, 1.0),
            Vec2::new(0.0, 1.0),
        ]));
        p.night_mode = NightModeConfig {
            enabled: true,
            warmth: 1.0,
            max_luminance: 0.40,
            ..Default::default()
        };
        let scene = Scene::build(&p, "left", &sources, 4).unwrap();
        let img = software::render(&scene);

        // Dark masked region stays pure black (0, 0, 0).
        let masked_px = img.get_pixel(4, 18).0;
        assert_eq!(masked_px, [0, 0, 0, 255]);

        // Unmasked #FFFFFF white card is capped below max_luminance and warm-amber shifted (R > G > B).
        let lit_px = img.get_pixel(48, 18).0;
        let cap_u8 = (0.40 * 255.0_f64).round() as u8 + 1;
        assert!(
            lit_px[0] <= cap_u8 && lit_px[1] <= cap_u8 && lit_px[2] <= cap_u8,
            "white glare must be clamped <= {cap_u8}: got {lit_px:?}"
        );
        assert!(
            lit_px[0] > lit_px[1] && lit_px[1] > lit_px[2],
            "amber shift must attenuate blue strongly: got {lit_px:?}"
        );
        assert!(lit_px[0] >= 95, "red stays near cap: got {lit_px:?}");
    }

    #[test]
    fn a_night_on_the_ambient_pieces_alone_looks_as_the_night_on_the_whole_wall() {
        for (linear, gamma) in [(false, 1.0), (true, 1.0), (false, 2.2), (true, 2.2)] {
            let (mut p, sources) = solid_white_project();
            p.surfaces.truncate(1);
            p.surfaces[0].id = "ambient-piece-evening".into();
            for o in &mut p.outputs {
                o.color.linear_light = linear;
                o.color.gamma = gamma;
            }
            let mut pieces = Scene::build(&p, "left", &sources, 4).unwrap();
            let mut wall = pieces.clone();
            pieces.lay_night_on_ambient(0.55, 0.8);
            apply_night_to_post(&mut wall.post, 0.8, 0.55);
            let (a, b) = (software::render(&pieces), software::render(&wall));
            let (a, b) = (a.get_pixel(16, 18).0, b.get_pixel(16, 18).0);
            assert!(b[0] > 100, "lit: {b:?}");
            for (x, y) in a.iter().zip(b) {
                assert!(x.abs_diff(y) <= 1, "{linear} {gamma}: {a:?}, not {b:?}");
            }
        }
    }

    #[test]
    fn orientation_sliver_draws_subtle_warm_strip_on_black_scene() {
        let mut p = demo_project();
        for o in &mut p.outputs {
            o.width = 64;
            o.height = 36;
        }
        p.surfaces.clear();
        let (mut sources, _) = SourceSet::open(&p, Path::new("."));
        sources.poll();
        let mut cache = MaskCache::default();
        let mut scene = Scene::build_cached(&p, "left", &sources, 2, &mut cache).unwrap();
        scene.add_orientation_sliver(&mut cache, 0.8, 0.5);
        let img = software::render(&scene);
        // Center top is black; bottom center sliver is dimly lit warm amber.
        assert_eq!(img.get_pixel(32, 10).0, [0, 0, 0, 255]);
        let sliver = img.get_pixel(32, 35).0;
        assert!(sliver[0] > 0 && sliver[0] <= 40, "sliver={sliver:?}");
        assert!(sliver[0] >= sliver[1] && sliver[1] >= sliver[2]);
    }
}
