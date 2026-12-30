//! What a quiet room does to a picture: a flash held to a glow, the cards and casts dimmed, and
//! how bright the wall is now. Which of them, and how far, `lumap_core::quiet` decides.

use crate::scene::{MaskCache, Scene, SurfaceDraw};
use crate::software;
use lumap_core::project::{BlendMode, Project};
use lumap_sources::Frame;
use std::sync::Arc;

/// The small picture the wall's light is read from, in pixels.
const LOOK: (u32, u32) = (32, 18);
/// A source with a longer side than this is read from a few of its pixels.
const READ_WHOLE: u32 = 1920;
/// The few pixels read of a larger source.
const READ_FEW: (u32, u32) = (96, 54);

impl Scene {
    /// Lights `surface_id` as [`Scene::add_flash`] does, but as a wash no brighter than `light`
    /// (`0.0..=1.0`): what is brighter already comes down to it, so nothing on the surface ends
    /// up brighter than the brighter of the two.
    #[allow(clippy::too_many_arguments)] // `add_flash` and how bright
    pub fn add_held_flash(
        &mut self,
        project: &Project,
        surface_id: &str,
        rgb: [u8; 3],
        strength: f64,
        light: f64,
        mesh_density: u32,
        cache: &mut MaskCache,
    ) {
        // The night's own dimming comes after: `light` is what reaches the wall.
        let safe_light = if light.is_finite() {
            light.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let safe_master = if self.post.master.is_finite() {
            self.post.master.clamp(0.05, 1.0)
        } else {
            0.05
        };
        let share = (safe_light / safe_master).min(1.0);
        let held = rgb.map(|c| (f64::from(c) * share).floor() as u8);
        self.add_flash(project, surface_id, held, strength, mesh_density, cache);
        let id = format!("flash:{surface_id}");
        if let Some(draw) = self.draws.iter_mut().rev().find(|d| d.id == id) {
            draw.blend_mode = BlendMode::Normal;
        }
    }

    /// Dims every draw `which` picks to `light` (`0.0..=1.0`) of its brightness. What it covers
    /// stays covered, so white words on a black card stay readable.
    pub fn dim_draws(&mut self, light: f64, which: impl Fn(&SurfaceDraw) -> bool) {
        let light = if light.is_finite() {
            light.clamp(0.0, 1.0)
        } else {
            0.0
        };
        for draw in self.draws.iter_mut().filter(|d| which(d)) {
            // A multiplied picture only shades what is under it.
            if draw.blend_mode != BlendMode::Multiply {
                draw.tint = draw.tint.map(|t| t * light);
            }
        }
    }

    /// How bright this picture is on the wall, `0.0..=1.0`: the mean over the whole of it,
    /// with the draws `left_out` picks left out. Read from a very small copy.
    #[must_use]
    pub fn mean_light(&self, left_out: impl Fn(&SurfaceDraw) -> bool) -> f32 {
        let mut small = self.clone();
        small.draws.retain(|d| !left_out(d));
        for draw in &mut small.draws {
            let (w, h) = (draw.frame.width, draw.frame.height);
            if w.max(h) > READ_WHOLE {
                let full = Arc::clone(&draw.frame);
                draw.frame = Arc::new(Frame::from_fn(READ_FEW.0, READ_FEW.1, |x, y| {
                    let at = |i: u32, few: u32, all: u32| {
                        (2 * i64::from(i) + 1) * i64::from(all) / (2 * i64::from(few))
                    };
                    full.pixel(at(x, READ_FEW.0, w), at(y, READ_FEW.1, h))
                }));
            }
        }
        let seen = software::render_at(&small, LOOK.0, LOOK.1);
        let sum: u32 = seen
            .pixels()
            .map(|p| u32::from(p.0[0].max(p.0[1]).max(p.0[2])))
            .sum();
        sum as f32 / ((LOOK.0 * LOOK.1) as f32 * 255.0)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Source, SourceKind};
    use lumap_sources::SourceSet;
    use std::path::Path;

    fn wall(grey: f32) -> (Project, Scene) {
        let mut p = demo_project();
        for o in &mut p.outputs {
            (o.width, o.height) = (64, 36);
        }
        p.sources.push(Source {
            id: "card".into(),
            kind: SourceKind::Solid {
                color: [grey, grey, grey, 1.0],
            },
        });
        for s in &mut p.surfaces {
            s.source = "card".into();
            (s.opacity, s.level) = (1.0, 1.0);
        }
        let (mut sources, errs) = SourceSet::open(&p, Path::new("."));
        assert!(errs.is_empty());
        sources.poll();
        let scene = Scene::build(&p, "left", &sources, 4).unwrap();
        (p, scene)
    }

    fn brightest(scene: &Scene) -> u8 {
        let seen = software::render(scene);
        seen.pixels()
            .map(|p| p.0[0].max(p.0[1]).max(p.0[2]))
            .max()
            .unwrap()
    }

    #[test]
    fn a_held_flash_is_seen_and_never_brighter_than_the_wall_or_its_light() {
        let mut cache = MaskCache::default();
        for (grey, light) in [(0.0, 0.12), (0.2, 0.25), (0.8, 0.3)] {
            let (p, plain) = wall(grey);
            let before = software::render(&plain);
            for strength in [0.2, 0.7, 1.0] {
                let mut lit = plain.clone();
                lit.add_held_flash(&p, "wall-left", [255; 3], strength, light, 4, &mut cache);
                assert_eq!(lit.draws.len(), plain.draws.len() + 1);
                let after = software::render(&lit);
                assert_ne!(before.as_raw(), after.as_raw(), "{grey} {light} {strength}");
                let most = (light * 255.0).ceil() as u8;
                for (a, b) in after.pixels().zip(before.pixels()) {
                    for k in 0..3 {
                        assert!(
                            a.0[k] <= b.0[k].max(most) + 1,
                            "{grey} {light}: {a:?} {b:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_held_flash_reaches_its_light_under_a_wind_down() {
        let (p, mut scene) = wall(0.0);
        scene.post.master = 0.5;
        scene.add_held_flash(
            &p,
            "wall-left",
            [255; 3],
            1.0,
            0.2,
            4,
            &mut MaskCache::default(),
        );
        assert!(
            (48..=52).contains(&brightest(&scene)),
            "{}",
            brightest(&scene)
        );
    }

    #[test]
    fn dimming_picks_its_draws_and_the_light_is_read_without_them() {
        let (_, mut scene) = wall(0.8);
        let all = scene.mean_light(|_| false);
        assert!(all > 0.2, "{all}");
        assert!(scene.mean_light(|_| true) < 1e-6);
        let before = brightest(&scene);
        scene.dim_draws(0.25, |d| d.id == "nobody");
        assert_eq!(brightest(&scene), before);
        scene.dim_draws(0.25, |_| true);
        let after = brightest(&scene);
        assert!(
            u32::from(after) * 3 < u32::from(before),
            "{before} -> {after}"
        );
        assert!(scene.mean_light(|_| false) < all);
    }

    #[test]
    fn a_very_large_picture_is_read_from_a_few_of_its_pixels() {
        let (_, mut scene) = wall(0.5);
        let small = scene.mean_light(|_| false);
        for draw in &mut scene.draws {
            draw.frame = Arc::new(Frame::solid(2400, 32, [128, 128, 128, 255]));
        }
        assert!((scene.mean_light(|_| false) - small).abs() < 0.02);
    }

    #[test]
    fn non_finite_light_or_master_fails_safe_to_dark() {
        let (p, mut scene) = wall(0.8);
        scene.dim_draws(f64::NAN, |_| true);
        assert_eq!(brightest(&scene), 0);

        let (_, mut flash_scene) = wall(0.0);
        flash_scene.post.master = f64::NAN;
        flash_scene.add_held_flash(
            &p,
            "wall-left",
            [255; 3],
            1.0,
            f64::NAN,
            4,
            &mut MaskCache::default(),
        );
        assert_eq!(brightest(&flash_scene), 0);
    }
}
