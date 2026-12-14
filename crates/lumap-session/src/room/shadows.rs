//! What the camera is told to expect while room effects follow people's shadows.
//!
//! A shadow is a place the camera sees darker than the projector's picture says it should
//! be. That picture must not include what the shadow effects themselves draw: a fill in the
//! sum changes what its own shadow is expected to look like, the shadow is lost, the fill
//! goes, the shadow is found again, and the room strobes at the pace the picture is
//! refreshed. What is expected instead is the show behind those effects plus the one thing
//! they draw whatever the shadows do: the backlight that gives a dark wall light to stand in.

use lumap_render::Scene;
use lumap_sources::Frame;
use lumap_vision::{shadowplay, Gray, Rgba};
use std::sync::Arc;

/// The luma of `scene` drawn `w` by `h` pixels.
fn luma(scene: &Scene, (w, h): (u32, u32)) -> Gray {
    let image = lumap_render::software::render_at(scene, w, h);
    Gray::from_rgba(&Rgba {
        width: image.width(),
        height: image.height(),
        data: image.into_raw(),
    })
}

/// A projector's picture as its shadows should be judged against it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expectation {
    /// The luma of what the projector shows behind the effects that follow its shadows: what
    /// those effects lay their backlight over (see `Runtime::set_backdrop`).
    pub backdrop: Gray,
    /// The luma of what reaches the wall whatever the shadows do: the backdrop under the
    /// backlight of the effects that have one. This is what the camera should see where
    /// nobody stands.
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
    shadowplay::wash(&mut light, &backdrop);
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
