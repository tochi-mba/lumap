//! The real surface finder asked for a brown door on plaster with a grain, in a drawn photo.

use lumap_core::geom::Vec2;
use lumap_vision::{
    correspondence::Correspondence,
    find::{from_camera, FindSettings, Suggestion, SuggestionKind},
    scan_bench::room::Rng,
    Rgba,
};

/// The camera's picture. One of its pixels is two of the projector's.
const CAMERA: (u32, u32) = (320, 180);
/// The door's left, top, right and bottom in camera pixels.
const DOOR: [u32; 4] = [60, 40, 120, 160];
const PLASTER: [f64; 3] = [120.0, 118.0, 112.0];
/// How far the plaster's grain goes up and down before the lens softens it: 2.3 levels of
/// spread is left in the photo.
const GRAIN: f64 = 12.0;

/// A photo of a door painted `door` on a plaster wall. Everything has the grain, and each pixel
/// is the mean of the nine around it, as a lens would soften them.
fn photo(door: [f64; 3], grain: f64) -> Rgba {
    let (w, h) = CAMERA;
    let mut rng = Rng::new(1);
    // One pixel more on every side, so that the softening has something to look at there.
    let sharp: Vec<[f64; 3]> = (0..(w + 2) * (h + 2))
        .map(|i| {
            let (x, y) = (i % (w + 2), i / (w + 2));
            let [left, top, right, bottom] = DOOR;
            let on = (left + 1..=right).contains(&x) && (top + 1..=bottom).contains(&y);
            let up = rng.between(-grain, grain);
            (if on { door } else { PLASTER }).map(|v| v + up)
        })
        .collect();
    Rgba::from_fn(w, h, |x, y| {
        let mut sum = [0.0; 3];
        for row in y..y + 3 {
            for col in x..x + 3 {
                let near = sharp[(row * (w + 2) + col) as usize];
                for (total, v) in sum.iter_mut().zip(near) {
                    *total += v;
                }
            }
        }
        let [r, g, b] = sum.map(|v| (v / 9.0).round() as u8);
        [r, g, b, 255]
    })
}

/// What the finder offers for `photo`, whose every pixel a scan has read.
fn offered(photo: &Rgba) -> Vec<Suggestion> {
    let (cam_w, cam_h) = CAMERA;
    let proj: Vec<[f32; 2]> = (0..cam_w * cam_h)
        .map(|i| [(i % cam_w * 2 + 1) as f32, (i / cam_w * 2 + 1) as f32])
        .collect();
    let map = Correspondence {
        cam_w,
        cam_h,
        proj_w: cam_w * 2,
        proj_h: cam_h * 2,
        confidence: vec![255; proj.len()],
        proj,
        band: Vec::new(),
    };
    from_camera(photo, &map, &FindSettings::default())
}

/// The door is offered as a flat face, named as a person would look for it, with every corner
/// within 4 projector pixels of the real one.
fn assert_offers_the_door(found: &[Suggestion]) {
    let [left, top, right, bottom] = DOOR.map(|v| f64::from(v) * 2.0);
    let corners = [
        Vec2::new(left, top),
        Vec2::new(right, top),
        Vec2::new(right, bottom),
        Vec2::new(left, bottom),
    ];
    let door = found.iter().find(|s| {
        s.kind == SuggestionKind::Quad
            && s.points.len() == 4
            && s.points
                .iter()
                .zip(&corners)
                .all(|(p, c)| p.distance(*c) < 4.0)
    });
    assert!(
        door.is_some_and(|s| s.label.starts_with("Tall panel, left")),
        "no door at {corners:?} in {found:?}"
    );
}

#[test]
fn a_dark_brown_door_on_grainy_plaster_is_offered() {
    assert_offers_the_door(&offered(&photo([80.0, 48.0, 28.0], GRAIN)));
}

/// The door First light's own tests draw: plainly brown, but in grey only 16 levels from the
/// plaster. The first call shows that it is the grain that hides it, not the drawing.
#[test]
fn a_brown_door_about_as_bright_as_its_grainy_plaster_is_offered() {
    let brown = [160.0, 90.0, 50.0];
    assert_offers_the_door(&offered(&photo(brown, 0.0)));
    assert_offers_the_door(&offered(&photo(brown, GRAIN)));
}
