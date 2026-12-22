//! What the camera is told to expect while room effects follow people's shadows.
//!
//! A shadow is a place the camera sees darker than the projector's picture says it should
//! be. That picture must not include what the shadow effects themselves draw: a fill in the
//! sum changes what its own shadow is expected to look like, the shadow is lost, the fill
//! goes, the shadow is found again, and the room strobes at the pace the picture is
//! refreshed. What is expected instead is the show behind those effects plus the one thing
//! they draw whatever the shadows do: the backlight that gives a dark wall light to stand in,
//! a pool that fades to pure black well before every edge of the frame.

use super::Inputs;
use crate::vision::Seen;
use lumap_core::geom::Vec2;
use lumap_render::Scene;
use lumap_sources::Frame;
use lumap_vision::{shadow, shadowplay, Gray, Rgba};
use std::collections::HashMap;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

/// One of the camera's shadow masks for the projector of `inputs.scan` (`which` picks it from
/// the camera's report), carried from camera pixels to source pixels `size` big through the
/// scan. `None` without a scan, a camera, a mask for that projector or a map for that camera,
/// and from a camera that stopped: its last shadow says nothing about where anybody is now.
pub(super) fn from_camera(
    inputs: &Inputs,
    (w, h): (u32, u32),
    which: impl Fn(&Seen) -> &HashMap<String, Arc<Gray>>,
) -> Option<Gray> {
    let (scan, vision) = (inputs.scan.as_ref()?, inputs.vision.as_ref()?);
    let (mask, eye) = {
        let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if seen.stale(Instant::now(), vision.delay()) {
            return None;
        }
        let mask = which(&seen).get(&scan.projector).cloned();
        (mask, scan.eye(&seen.camera))
    };
    let (mask, eye) = (mask?, eye?);
    let (sx, sy) = (
        f64::from(scan.corr.proj_w) / f64::from(w),
        f64::from(scan.corr.proj_h) / f64::from(h),
    );
    Some(shadow::to_projector(&mask, w, h, &|p: Vec2| {
        eye.map.sample(Vec2::new(p.x * sx, p.y * sy))
    }))
}

/// The shadow somebody has held still for about a second on the projector of `inputs.scan`,
/// in source pixels `size` big: what an effect that takes a person's shadow takes. A moving
/// picture or somebody walking past never makes one, however late the camera runs (see
/// `vision::Seen::caught`). `None` while nobody stands still.
#[must_use]
pub fn caught_shadow(inputs: &Inputs, size: (u32, u32)) -> Option<Gray> {
    from_camera(inputs, size, |seen| &seen.caught)
}

/// The luma of `scene` drawn `w` by `h` pixels.
pub(crate) fn luma(scene: &Scene, (w, h): (u32, u32)) -> Gray {
    let image = lumap_render::software::render_at(scene, w, h);
    Gray::from_rgba(&Rgba {
        width: image.width(),
        height: image.height(),
        data: image.into_raw(),
    })
}

/// How many times finer than asked a picture is drawn before its brightest points are kept.
const FINER: u32 = 2;

/// The brightest channel of everything `scene` shows, `size` pixels big. Each pixel is the
/// brightest point of the picture under it and just around it, so a thin painted line counts
/// in full wherever it runs, and a camera a little out of step still finds it there. This is
/// the light a spot tracker must not take for somebody's torch (see `vision::Wants::lit`): a
/// saturated colour is dim as luma and as bright as white to a tracker that looks at the
/// brightest channel.
pub fn brightest(scene: &Scene, (w, h): (u32, u32)) -> Gray {
    let image = lumap_render::software::render_at(scene, w * FINER, h * FINER);
    let (fw, fh) = (i64::from(image.width()), i64::from(image.height()));
    let fine = image.as_raw();
    let peak = |x: i64, y: i64| {
        if x < 0 || y < 0 || x >= fw || y >= fh {
            return 0;
        }
        let i = (y * fw + x) as usize * 4;
        fine[i].max(fine[i + 1]).max(fine[i + 2])
    };
    let f = i64::from(FINER);
    Gray::from_fn(w, h, |x, y| {
        let (x0, y0) = (i64::from(x) * f, i64::from(y) * f);
        let mut best = 0;
        for yy in y0 - 1..=y0 + f {
            for xx in x0 - 1..=x0 + f {
                best = best.max(peak(xx, yy));
            }
        }
        best
    })
}

/// A projector's picture as its shadows should be judged against it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expectation {
    /// The luma of what the projector shows behind the effects that follow its shadows: what
    /// those effects lay their backlight over (see `Runtime::set_backdrop`).
    pub backdrop: Gray,
    /// The luma of what reaches the wall whatever the shadows do: the backdrop under the
    /// backlight of the effects that have one, a pool that is pure black at every edge of the
    /// frame. This is what the camera should see where nobody stands.
    pub steady: Gray,
}

/// Works out what to expect of the projector `scene` is drawn for, `size` pixels big.
/// `watchers` are the sources whose picture follows that projector's shadows, each with
/// whether it lays a backlight (see `Runtime::shadow_watchers`): their own pictures are left
/// out, and the backlit ones count for their backlight alone.
pub fn expectation(scene: &Scene, watchers: &[(String, bool)], size: (u32, u32)) -> Expectation {
    let watching = |id: &str| watchers.iter().find(|(w, _)| w == id).map(|(_, lit)| *lit);
    let mut behind = scene.clone();
    behind.draws.retain(|d| watching(&d.source_id).is_none());
    let backdrop = luma(&behind, size);
    if !scene
        .draws
        .iter()
        .any(|d| watching(&d.source_id) == Some(true))
    {
        return Expectation {
            steady: backdrop.clone(),
            backdrop,
        };
    }
    let mut light = Rgba::default();
    shadowplay::pool(&mut light, &backdrop);
    let light = Arc::new(Frame {
        width: light.width,
        height: light.height,
        rgba: light.data,
    });
    let mut lit = scene.clone();
    lit.draws.retain_mut(|d| match watching(&d.source_id) {
        None => true,
        Some(false) => false,
        Some(true) => {
            d.frame = Arc::clone(&light);
            true
        }
    });
    Expectation {
        steady: luma(&lit, size),
        backdrop,
    }
}

/// Offline Simulated Wall shadow blob in source pixels.
pub(super) fn sim_shadow_blob(w: u32, h: u32, u: f32, v: f32) -> Gray {
    let mut out = Gray::new(w, h);
    let cx = f64::from(u.clamp(0.0, 1.0)) * f64::from(w.max(1));
    let cy = f64::from(v.clamp(0.0, 1.0)) * f64::from(h.max(1));
    let r = f64::from(w.max(h).max(1)) * 0.048;
    let r2 = r * r;
    let x0 = (cx - r).floor().max(0.0) as u32;
    let y0 = (cy - r).floor().max(0.0) as u32;
    let x1 = ((cx + r).ceil() as u32).min(w);
    let y1 = ((cy + r).ceil() as u32).min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = f64::from(x) + 0.5 - cx;
            let dy = f64::from(y) + 0.5 - cy;
            if dx * dx + dy * dy <= r2 {
                out.set(x, y, 255);
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Editor;
    use lumap_core::project::{demo_project, Source, SourceKind, Surface};
    use lumap_core::warp::{Quad, WarpKind};

    /// The demo's left projector showing a flat `wall` with a flat blue "effect" over it,
    /// both across the whole frame.
    fn scene(wall: f32) -> Arc<Scene> {
        let mut editor = Editor::new(demo_project(), None);
        let solid = |id: &str, color: [f32; 4]| Source {
            id: id.into(),
            kind: SourceKind::Solid { color },
        };
        assert!(editor.edit(|p| {
            let Some(mut surface) = p.surfaces.first().cloned() else {
                return;
            };
            surface.output = "left".into();
            surface.warp = WarpKind::Quad(Quad::full_frame());
            surface.visible = true;
            surface.opacity = 1.0;
            surface.level = 1.0;
            surface.source_quad = None;
            surface.blend_mode = lumap_core::project::BlendMode::Normal;
            surface.crop = lumap_core::project::Crop::default();
            surface.masks.clear();
            p.surfaces.clear();
            p.sources.push(solid("wall", [wall, wall, wall, 1.0]));
            p.sources.push(solid("fx", [0.0, 0.0, 1.0, 1.0]));
            for (z, id) in ["wall", "fx"].into_iter().enumerate() {
                p.surfaces.push(Surface {
                    id: format!("{id}-surface"),
                    source: id.into(),
                    z: z as i32,
                    ..surface.clone()
                });
            }
        }));
        let scene = crate::helpers::scene_for(&mut editor, "left").unwrap();
        assert_eq!(scene.draws.len(), 2, "both layers have a picture");
        scene
    }

    /// The pixel a quarter of the way across and halfway down a 64 by 36 picture: clear of
    /// the demo's edge blend on the right.
    fn at(g: &Gray) -> u8 {
        g.get(16, 18)
    }

    #[test]
    fn an_effect_s_own_picture_is_never_part_of_what_the_camera_expects() {
        let scene = scene(0.1);
        let size = (64, 36);
        // Nothing watches: what is shown is what is expected, blue layer and all.
        let all = expectation(&scene, &[], size);
        assert_eq!(all.backdrop, all.steady);
        assert_eq!((all.backdrop.width, all.backdrop.height), size);
        assert!(
            (16..=20).contains(&at(&all.steady)),
            "blue: {}",
            at(&all.steady)
        );
        // An effect that follows the shadows without a backlight is left out altogether.
        let bare = expectation(&scene, &[("fx".into(), false)], size);
        assert_eq!(bare.backdrop, bare.steady);
        assert!(
            (24..=27).contains(&at(&bare.steady)),
            "{}",
            at(&bare.steady)
        );
        // One with a backlight counts for the backlight alone: the dark wall comes up to
        // the backlight's level, and the blue is nowhere in it.
        let lit = expectation(&scene, &[("fx".into(), true)], size);
        assert_eq!(lit.backdrop, bare.backdrop);
        assert!((73..=80).contains(&at(&lit.steady)), "{}", at(&lit.steady));
        // A source that is not in the scene changes nothing.
        let other = expectation(&scene, &[("ghost".into(), true)], size);
        assert_eq!(other.steady, all.steady);
    }

    #[test]
    fn the_backlight_the_camera_expects_is_a_pool_that_is_black_at_every_edge() {
        let scene = scene(0.0);
        let (w, h) = (64, 36);
        let lit = expectation(&scene, &[("fx".into(), true)], (w, h));
        // A black wall stays black at every edge of the frame: no light is expected there.
        for x in 0..w {
            for y in [0, h - 1] {
                assert_eq!(lit.steady.get(x, y), 0, "light expected at ({x}, {y})");
            }
        }
        for y in 0..h {
            for x in [0, w - 1] {
                assert_eq!(lit.steady.get(x, y), 0, "light expected at ({x}, {y})");
            }
        }
        // In the middle the pool brings it up to the backlight.
        assert!(
            (73..=80).contains(&lit.steady.get(24, 18)),
            "{}",
            lit.steady.get(24, 18)
        );
    }

    #[test]
    fn the_brightest_channel_counts_a_saturated_colour_in_full() {
        let scene = scene(0.0);
        let lit = brightest(&scene, (64, 36));
        assert_eq!((lit.width, lit.height), (64, 36));
        // Pure blue is dim as luma and as bright as white where any channel counts.
        assert!(at(&lit) >= 250, "{}", at(&lit));
        assert!(at(&luma(&scene, (64, 36))) < 40);
    }

    #[test]
    fn a_bright_backdrop_needs_no_backlight() {
        let scene = scene(0.9);
        let lit = expectation(&scene, &[("fx".into(), true)], (64, 36));
        assert!(
            (227..=232).contains(&at(&lit.backdrop)),
            "{}",
            at(&lit.backdrop)
        );
        assert_eq!(at(&lit.steady), at(&lit.backdrop));
    }
}
