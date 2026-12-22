//! A point of a map lies in the pixel its floor names. Every lookup here is asked on one drawn
//! map whose points all sit three quarters into their pixel, where rounding reads the next one.
#![allow(clippy::expect_used, clippy::float_cmp)]

use crate::correspondence::{pixel_at, pixel_near, Correspondence, ProjectorMap};
use crate::{focus, glare, merge, spots, wall_lint, Gray, Rgba};
use lumap_core::geom::Vec2;

const W: u32 = 40;
const H: u32 = 20;

/// Projector pixel `(x, y)` is seen at `(x + 0.75, y + 0.75)`: in camera pixel `(x, y)`.
fn map() -> ProjectorMap {
    ProjectorMap {
        proj_w: W,
        proj_h: H,
        cam: points(W),
        filled: Vec::new(),
        guessed: Vec::new(),
    }
}

/// The same the other way round, read in the camera's first `across` columns only.
fn corr(across: u32) -> Correspondence {
    Correspondence {
        cam_w: W,
        cam_h: H,
        proj_w: W,
        proj_h: H,
        proj: points(across),
        confidence: vec![255; (W * H) as usize],
        band: Vec::new(),
    }
}

fn points(across: u32) -> Vec<[f32; 2]> {
    (0..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .map(|(x, y)| {
            if x < across {
                [x as f32 + 0.75, y as f32 + 0.75]
            } else {
                [f32::NAN; 2]
            }
        })
        .collect()
}

#[test]
fn a_point_lies_in_the_pixel_its_floor_names() {
    let at = |x, y| pixel_at(Vec2::new(x, y), 40, 20);
    assert_eq!(at(0.0, 0.0), Some((0, 0)));
    assert_eq!(at(7.5, 3.5), Some((7, 3)));
    assert_eq!(at(7.99, 3.99), Some((7, 3)));
    assert_eq!(at(39.99, 19.99), Some((39, 19)));
    assert_eq!(at(40.0, 3.0), None);
    assert_eq!(at(3.0, 20.0), None);
    assert_eq!(at(-0.01, 3.0), None);
    assert_eq!(at(f64::NAN, 3.0), None);
    let near = |x, y| pixel_near(Vec2::new(x, y), 40, 20);
    assert_eq!(near(7.99, 3.99), (7, 3));
    assert_eq!(near(-3.0, 25.0), (0, 19));
    assert_eq!(near(40.0, 20.0), (39, 19));
}

#[test]
fn focus_and_light_are_read_in_their_own_pixel() {
    // Ten cells across, four pixels each, look at the first, third and fourth of the four; the
    // second is blurred and dark, and only a lookup one pixel off meets it.
    let own = |x: u32| x % 4 != 1;
    let sharp = Rgba::from_fn(W, H, |x, _| {
        if own(x) {
            [100, 100, 100, 100]
        } else {
            [0, 0, 0, 0]
        }
    });
    let field = focus::field(&sharp, &map(), 10);
    assert_eq!((field.width, field.height), (10, 5));
    assert!(field.px.iter().all(|b| *b == Some(0.0)), "{:?}", field.px);

    let white = Gray::from_fn(W, H, |x, _| if own(x) { 220 } else { 0 });
    let black = Gray::from_fn(W, H, |_, _| 0);
    let optics = focus::room_optics(&sharp, &map(), &white, &black, 10);
    assert!(optics.light.iter().all(|l| *l > 0.99), "{:?}", optics.light);
}

#[test]
fn two_cameras_meet_in_the_pixel_they_read() {
    let (white, black) = (
        Gray::from_fn(W, H, |_, _| 200),
        Gray::from_fn(W, H, |_, _| 20),
    );
    let main = corr(12);
    let merged = merge::merge_projector_views(&[merge::CameraViewInput {
        camera_id: "main",
        corr: &main,
        white: &white,
        black: &black,
        unread: None,
    }]);
    // Columns 0 to 11 are reached, and no other.
    let row: Vec<bool> = merged.reached[..W as usize]
        .iter()
        .map(|r| *r == 255)
        .collect();
    let want: Vec<bool> = (0..W).map(|x| x < 12).collect();
    assert_eq!(row, want);
    let signal = merge::unreached_signal_pattern(&main);
    assert_eq!(signal.get(0, 0), [0, 0, 0, 255]);
    assert_eq!(signal.get(11, 5), [0, 0, 0, 255]);
    assert_eq!(signal.get(12, 5), [215, 255, 63, 255]);
}

#[test]
fn glare_is_marked_on_the_pixels_it_was_seen_on() {
    let dark = Gray::new(W, H);
    let lit = Gray::from_fn(W, H, |x, y| {
        if (8..12).contains(&x) && (4..8).contains(&y) {
            120
        } else {
            0
        }
    });
    let report = glare::analyze_with_gains(
        "left",
        &lit,
        &dark,
        &corr(W),
        &[],
        glare::GlareSettings::default(),
        1.0,
        1.0,
    );
    let stray = report
        .spots
        .iter()
        .find(|s| s.kind == glare::GlareKind::StrayLight)
        .expect("the lit block is stray light");
    assert_eq!(stray.projector_rect, Some([8, 4, 12, 8]));
}

#[test]
fn a_beacon_is_in_its_middle_pixel() {
    // Three pixels by three: the middle one is (10, 5), its own middle at (10.5, 5.5).
    let dark = Rgba::from_fn(W, H, |_, _| [0, 0, 0, 255]);
    let lit = Rgba::from_fn(W, H, |x, y| {
        if (9..12).contains(&x) && (4..7).contains(&y) {
            [255, 255, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    });
    let hit = spots::locate_beacon(&dark, &lit).expect("seen");
    assert_eq!(hit.camera_px, [10, 5]);
}

#[test]
fn a_bright_line_is_judged_by_the_paint_it_lands_on() {
    // One bright column of the picture, and one pale column of the wall.
    let frame = Rgba::from_fn(W, H, |x, _| {
        if x == 30 {
            [255, 255, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    });
    let map = map();
    let too_bright = |pale: u32| {
        let white = Gray::from_fn(W, H, |x, _| if x == pale { 230 } else { 90 });
        wall_lint::check_wall_frame(&wall_lint::WallLintInput {
            frame: &frame,
            blend: lumap_core::blend::EdgeBlend::default(),
            map: Some(&map),
            steps: None,
            edges: None,
            white: Some(&white),
            sharp: None,
        })
        .iter()
        .any(|f| f.code == "bright_cap")
    };
    assert!(too_bright(30), "the line lands on the pale column");
    assert!(!too_bright(31), "the pale column is beside the line");
}
