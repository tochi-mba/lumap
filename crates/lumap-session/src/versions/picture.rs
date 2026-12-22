//! The picture of an earlier version: what its projectors show at rest, small, drawn from the
//! copy itself with the reference renderer.
//!
//! Drawing one opens nothing but files: a camera, a shared window, a web page and whatever else
//! is live are drawn as a plain grey, so looking at old shows never turns a camera on and never
//! calls anywhere. The outlines of the surfaces are drawn over it, so a show whose films are gone
//! or whose wall is dark at rest can still be told from another.

use image::{Rgba, RgbaImage};
use lumap_core::geom::Vec2;
use lumap_core::project::{Output, Project, SourceKind};
use lumap_render::scene::{MaskCache, Scene, DEFAULT_MESH_DENSITY};
use lumap_sources::SourceSet;
use std::path::Path;

/// How wide a picture is.
pub const WIDTH: u32 = 320;
/// How high a picture is.
pub const HEIGHT: u32 = 180;

/// How many projectors are drawn side by side: more would be too small to tell apart.
const MOST_PROJECTORS: usize = 3;

/// What content that is not drawn looks like.
const STANDS_IN: [f32; 4] = [0.16, 0.18, 0.17, 1.0];

/// The colour of the outlines, and how much of it is laid over the picture, of 255.
const OUTLINE: [u8; 3] = [214, 220, 210];
const OUTLINE_OVER: u16 = 130;

/// True for content that is read from the show or its files, and from nowhere else.
fn only_files(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::TestPattern { .. }
            | SourceKind::Solid { .. }
            | SourceKind::Image { .. }
            | SourceKind::Video { .. }
            | SourceKind::Sequence { .. }
            | SourceKind::Generator { .. }
            | SourceKind::Clock { .. }
    )
}

/// `project` as it is drawn: lit, and with everything live taken out.
fn at_rest(project: &Project) -> Project {
    let mut still = project.clone();
    still.blackout = false;
    still.master = 1.0;
    still.outside_music = false;
    for source in &mut still.sources {
        if !only_files(&source.kind) {
            source.kind = SourceKind::Solid { color: STANDS_IN };
        }
    }
    still
}

/// The picture of `project`, whose files are named from the folder `base`. `None` when it has no
/// projector or cannot be drawn.
#[must_use]
pub fn draw(project: &Project, base: &Path) -> Option<RgbaImage> {
    let still = at_rest(project);
    let on = still.outputs.iter().filter(|o| o.enabled);
    let mut shown: Vec<&Output> = on.take(MOST_PROJECTORS).collect();
    if shown.is_empty() {
        shown = still.outputs.iter().take(MOST_PROJECTORS).collect();
    }
    if shown.is_empty() || !still.is_valid() {
        return None;
    }
    let (mut sources, _) = SourceSet::open(&still, base);
    sources.sync(&still);
    sources.poll_now();
    let mut picture = RgbaImage::from_pixel(WIDTH, HEIGHT, Rgba([0, 0, 0, 255]));
    let cell = WIDTH / shown.len() as u32;
    for (i, output) in shown.iter().enumerate() {
        let (w, h) = fitted(output, cell);
        let left = i as u32 * cell + (cell - w) / 2;
        let top = (HEIGHT - h) / 2;
        let mut masks = MaskCache::default();
        let scene = Scene::build_with(
            &still,
            &output.id,
            &sources,
            DEFAULT_MESH_DENSITY,
            &mut masks,
            false,
        )
        .ok()?;
        let mut drawn = lumap_render::software::render_at(&scene, w, h);
        outline(&mut drawn, &still, &output.id);
        image::imageops::replace(&mut picture, &drawn, i64::from(left), i64::from(top));
    }
    Some(picture)
}

/// The size `output` is drawn at, in a place `cell` wide and [`HEIGHT`] high.
fn fitted(output: &Output, cell: u32) -> (u32, u32) {
    let (w, h) = (output.width.max(1), output.height.max(1));
    let scale = (f64::from(cell) / f64::from(w)).min(f64::from(HEIGHT) / f64::from(h));
    let side = |v: u32, most: u32| ((f64::from(v) * scale).round() as u32).clamp(1, most);
    (side(w, cell), side(h, HEIGHT))
}

/// Draws the outline of every surface shown on `output` over its picture.
fn outline(picture: &mut RgbaImage, project: &Project, output: &str) {
    /// The steps along one side: a curved one is drawn as this many straight pieces.
    const STEPS: u32 = 8;
    let corners = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    let shown = project.surfaces_for_output(output);
    for surface in shown.into_iter().filter(|s| s.visible) {
        for i in 0..4 {
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            let at = |step: u32| {
                let along = f64::from(step) / f64::from(STEPS);
                surface.warp.uv_to_output(from + (to - from) * along)
            };
            for step in 0..STEPS {
                line(picture, at(step), at(step + 1));
            }
        }
    }
}

/// Draws a straight line between two points in 0 to 1 of `picture`.
fn line(picture: &mut RgbaImage, from: Vec2, to: Vec2) {
    let (w, h) = (f64::from(picture.width()), f64::from(picture.height()));
    let far = ((to.x - from.x) * w).abs().max(((to.y - from.y) * h).abs());
    // Also what no picture holds: a point that is no number, or one far outside.
    if !far.is_finite() || far > 4.0 * (w + h) {
        return;
    }
    let steps = far.ceil().max(1.0) as u32;
    for step in 0..=steps {
        let at = from + (to - from) * (f64::from(step) / f64::from(steps));
        let (x, y) = ((at.x * w).floor(), (at.y * h).floor());
        if x < 0.0 || y < 0.0 || x >= w || y >= h {
            continue;
        }
        let pixel = picture.get_pixel_mut(x as u32, y as u32);
        for (value, over) in pixel.0.iter_mut().zip(OUTLINE) {
            let mixed = u16::from(*value) * (255 - OUTLINE_OVER) + u16::from(over) * OUTLINE_OVER;
            *value = (mixed / 255) as u8;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Source};

    #[test]
    fn the_demo_has_a_picture_of_the_right_size_with_something_on_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut show = demo_project();
        // A blackout left on is not what a person knows the show by.
        show.blackout = true;
        show.master = 0.0;
        let picture = draw(&show, dir.path()).unwrap();
        assert_eq!((picture.width(), picture.height()), (WIDTH, HEIGHT));
        let lit = picture
            .pixels()
            .filter(|p| p.0[..3].iter().any(|v| *v > 60));
        assert!(lit.count() > 500);
        assert!(draw(&Project::default(), dir.path()).is_none());
    }

    #[test]
    fn a_picture_opens_no_camera_and_nothing_live() {
        let mut show = demo_project();
        show.sources.push(Source {
            id: "cam".into(),
            kind: SourceKind::Camera {
                device: "http://192.0.2.1/video".into(),
            },
        });
        show.sources.push(Source {
            id: "stage".into(),
            kind: SourceKind::Spout {
                sender: String::new(),
            },
        });
        let still = at_rest(&show);
        assert!(still.sources.iter().all(|s| only_files(&s.kind)));
        assert_eq!(still.sources.len(), show.sources.len());
    }
}
