//! Pictures for people to look at. A test leaves them in the folder `LUMAP_PICTURES` names and
//! draws none without it, so nothing waits for them otherwise. GitHub sets it for `todos/`
//! branches and keeps every PNG found there as the run's `pictures`. Only made-up content:
//! what belongs to a person or opens something (a token, an address) is painted over first.

use super::*;
use lumap_render::scene::BeamRaster;
use std::sync::Arc;

/// The folder pictures go to, made when it is missing.
fn folder() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LUMAP_PICTURES")?);
    std::fs::create_dir_all(&dir).unwrap();
    Some(dir)
}

/// Saves the window as `name`.png, `hidden` places painted over.
pub(super) fn picture(h: &mut Harness<'static, LumapApp>, name: &str, hidden: &[egui::Rect]) {
    let Some(dir) = folder() else {
        return;
    };
    let mut image = h.render().unwrap();
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
        if hidden.iter().any(|r| r.contains(at)) {
            pixel.0 = [96, 96, 96, 255];
        }
    }
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

/// What a projector sends to the wall with somebody standing in its light, with and without
/// *Beam dimming*: the figure is drawn, not seen.
#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_beam_dimming() {
    let Some(dir) = folder() else {
        return;
    };
    let mut project = demo_project();
    for o in &mut project.outputs {
        (o.width, o.height) = (960, 540);
    }
    let mut editor = Editor::new(project, None);
    editor.sources.set_time(2.0);
    editor.sources.poll();
    let mut scene = (*editor.output_scene("left").unwrap()).clone();
    let save = |scene: &lumap_render::scene::Scene, name: &str| {
        let image = lumap_render::software::render(scene);
        image.save(dir.join(format!("{name}.png"))).unwrap();
    };
    scene.beam = None;
    save(&scene, "beam dimming 1 off");
    let (w, h) = (160u32, 90u32);
    let figure = (0..w * h)
        .map(|i| {
            let (x, y) = (f64::from(i % w) - 80.0, f64::from(i / w));
            let head = x.hypot(y - 32.0) < 9.0;
            let body = y > 42.0 && x.abs() < 11.0 + (y - 42.0).min(7.0);
            if head || body {
                255
            } else {
                0
            }
        })
        .collect();
    scene.beam = BeamRaster::new(w, h, figure).map(Arc::new);
    assert!(scene.beam.is_some());
    save(&scene, "beam dimming 2 on");
}
