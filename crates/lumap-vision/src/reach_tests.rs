#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::features::{blur, canny};
use crate::image::Rgba;
use crate::room_fields::{Layers, RoomFields};

/// A mask of `size` decoded everywhere but the outer `ring` pixels.
fn decoded(size: (u32, u32), ring: u32) -> Gray {
    let (w, h) = size;
    Gray::from_fn(w, h, |x, y| {
        if x.min(y).min(w - 1 - x).min(h - 1 - y) < ring {
            0
        } else {
            255
        }
    })
}

/// The photo the projector "sees" of a flat wall that fills more than its light, 640 by 360:
/// nothing (black) on the outer `ring` pixels the camera did not read, a dim `fringe` inside
/// them where the light fades through the camera's lens, and the wall (160) within. With
/// `box_at`, a pale box (230) stands from that x to the right and from y 26 down to the floor.
fn wall_photo(ring: u32, fringe: u32, box_at: Option<u32>) -> Gray {
    let (w, h) = (640u32, 360u32);
    Gray::from_fn(w, h, |x, y| {
        let rim = x.min(y).min(w - 1 - x).min(h - 1 - y);
        if rim < ring {
            0
        } else if rim < ring + fringe {
            70
        } else if box_at.is_some_and(|b| x >= b && y >= 26) {
            230
        } else {
            160
        }
    })
}

fn count(g: &Gray) -> usize {
    g.data.iter().filter(|v| **v > 0).count()
}

#[test]
fn the_reach_is_what_was_read_and_a_hole_inside_it_is_not_its_border() {
    let mut mask = decoded((100, 60), 5);
    for y in 25..35 {
        for x in 40..50 {
            mask.set(x, y, 0);
        }
    }
    let r = Reach::from_decoded(&mask, (100, 60));
    assert_eq!(r.dt.get(2, 30), 0.0, "outside the reach");
    assert_eq!(r.dt.get(5, 30), 1.0, "the first pixel read");
    assert_eq!(r.inward.get(10, 30), [1.0, 0.0]);
    assert!(r.dt.get(45, 30) > 20.0, "a hole inside is no border");
    assert!(!r.is_unknown(45, 30) && r.is_unknown(6, 30) && r.is_unknown(2, 2));
    assert!(!r.is_unknown(999, 30));
    // With nothing to say, or a mask of another size, only the frame is the border.
    let whole = Reach::whole(100, 60);
    assert_eq!(whole.dt.get(0, 30), 1.0);
    assert_eq!(whole.dt.get(50, 0), 1.0);
    assert_eq!(Reach::from_decoded(&Gray::new(3, 3), (100, 60)), whole);
    assert_eq!(whole.border_distance([50.5, 30.5]), 30.0);
    assert_eq!(Reach::default().border_distance([1.0, 1.0]), 0.0);
    // A coarse camera blurs over more of the picture: a wider band, up to the fade's share.
    let band = |px: f32| Reach::seen_by(&mask, (1000, 1000), px).band;
    assert!((band(1.0) - 15.0).abs() < 1e-3 && (band(6.0) - 24.0).abs() < 1e-3);
    assert!((band(50.0) - 40.0).abs() < 1e-3 && (band(f32::NAN) - 15.0).abs() < 1e-3);
}

#[test]
fn edges_along_the_border_go_and_edges_across_it_stay() {
    let r = Reach::whole(640, 360);
    assert!((r.band - 5.4).abs() < 1e-4 && (r.margin - 14.4).abs() < 1e-4);
    let mut edges = Gray::new(640, 360);
    for x in 50..250 {
        edges.set(x, 3, 255); // along the top, within the band
        edges.set(x, 20, 255); // along the top, well inside
    }
    for y in 0..360 {
        edges.set(300, y, 255); // a door's side, top to bottom
    }
    let kept = r.keep_room_edges(&edges);
    assert!(
        (50..250).all(|x| kept.get(x, 3) == 0),
        "the border's own line"
    );
    assert!((50..250).all(|x| kept.get(x, 20) > 0), "a real edge inside");
    assert!(
        (0..360).all(|y| kept.get(300, y) > 0),
        "across the border, to the end"
    );
    // Edges of another size are not judged.
    assert_eq!(r.keep_room_edges(&Gray::new(4, 4)), Gray::new(4, 4));
    // A line found some other way, lying along the border, is the border's.
    let at = |x: f64, y: f64| Vec2::new(x, y);
    assert!(r.hugs_border(at(40.0, 4.0), at(600.0, 6.0)));
    assert!(!r.hugs_border(at(40.0, 4.0), at(600.0, 60.0)));
    assert!(
        !r.hugs_border(at(300.0, 0.0), at(300.0, 359.0)),
        "across it"
    );
    assert!(!r.hugs_border(at(f64::NAN, 0.0), at(1.0, 1.0)));
    // A surface outlined by the light itself is none; one with a side of its own is.
    let quad = |right: f64| {
        [
            at(2.0, 2.0),
            at(right, 2.0),
            at(right, 357.0),
            at(2.0, 357.0),
        ]
    };
    assert!(r.is_outline(&quad(637.0)));
    assert!(!r.is_outline(&quad(400.0)) && !r.is_outline(&[]));
}

#[test]
fn a_flat_wall_past_the_projector_s_light_has_no_edge_anywhere() {
    // The camera stopped reading 4 pixels in, or read all the way to the frame; either way
    // the light dims at its border.
    for ring in [4, 0] {
        let photo = wall_photo(ring, 3, None);
        let reach = Reach::from_decoded(&decoded((640, 360), ring), (640, 360));
        let found = canny(&blur(&photo, 1.2), 25.0, 70.0);
        assert!(
            count(&found) > 1000,
            "the edge finder sees the border: {ring}"
        );
        let edges = reach.room_edges(&photo);
        assert_eq!(count(&edges), 0, "no room edge on a flat wall: ring {ring}");
    }
}

#[test]
fn a_real_box_edge_near_the_border_stays_and_none_runs_along_it() {
    let photo = wall_photo(4, 3, Some(256));
    let reach = Reach::from_decoded(&decoded((640, 360), 4), (640, 360));
    let edges = reach.room_edges(&photo);
    let near = |x0: u32, y0: u32| {
        (x0 - 1..=x0 + 1).any(|x| (y0 - 1..=y0 + 1).any(|y| edges.get(x, y) > 0))
    };
    assert!(near(256, 180), "the box's side");
    assert!(near(330, 26), "the box's top, 22 pixels into the light");
    assert!(near(256, 340), "its side, down towards the floor");
    for y in 0..360 {
        for x in 0..640 {
            if edges.get(x, y) == 0 || reach.dt.get(x, y) > reach.band {
                continue;
            }
            // Only where the box's own edges run into the border.
            assert!(
                x.abs_diff(256) <= 3 || y.abs_diff(26) <= 3,
                "an edge along the border at ({x}, {y})"
            );
        }
    }
}

#[test]
fn room_fields_find_no_edge_step_or_shadow_rim_along_the_border() {
    let size = (213u32, 120u32);
    let (w, h) = size;
    // Edges from an older finder: a box one pixel in from the frame, and a real upright.
    let edges = Gray::from_fn(w, h, |x, y| {
        let on_box = (x == 1 || x == w - 2 || y == 1 || y == h - 2)
            && (1..w - 1).contains(&x)
            && (1..h - 1).contains(&y);
        if on_box || x == 100 {
            255
        } else {
            0
        }
    });
    let strip = Gray::from_fn(w, h, |_, y| if y < 2 { 255 } else { 0 });
    let photo = Rgba::new(0, 0);
    let f = RoomFields::compute(&Layers {
        size,
        edges: &edges,
        off_wall: &Field::new(w, h),
        steps: &strip,
        unreached: &strip,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 3.0,
        reach: None,
    });
    assert_eq!(f.edge_dt.get(100, 60), 0.0, "the real upright");
    assert_eq!(f.edge_dt.get(1, 60), 99.0, "nothing on the border");
    assert!(f.edge_dt.get(50, 1) > 49.0, "nor along the top");
    assert!(f.steps_proj.data.iter().all(|v| *v == 0.0), "no step");
    assert!(f.unreached_edges.data.iter().all(|v| *v == 0.0), "no rim");
    assert_eq!(f.unreached_mask.get(50, 0), 1.0, "the patch itself is kept");
    assert_eq!(f.reach.dt.get(0, 0), 1.0);
}

#[test]
fn effects_fade_to_nothing_before_the_border() {
    let r = Reach::from_decoded(&decoded((213, 120), 3), (213, 120));
    assert_eq!(r.band, 2.0);
    assert!((r.margin - 4.8).abs() < 1e-4);
    // Outside, on the band and up to it: dark. Past the margin: full light.
    for x in 0..5 {
        assert_eq!(r.fade.get(x, 60), 0.0, "{x}");
    }
    assert!(r.fade.get(5, 60) > 0.0 && r.fade.get(6, 60) < 1.0);
    assert!(r.fade.get(5, 60) < r.fade.get(6, 60));
    assert_eq!(r.fade.get(7, 60), 1.0);
    assert_eq!(r.fade_at([106.5, 60.5]), 1.0);
    assert_eq!(Reach::default().fade_at([1.0, 1.0]), 0.0);
    let mut frame = vec![255u8; 213 * 120 * 4];
    // A faint pixel in the fade comes out transparent, and so true black.
    let faint = (60 * 213 + 5) * 4;
    frame[faint..faint + 4].copy_from_slice(&[200, 200, 200, 1]);
    r.fade_rgba(&mut frame);
    assert_eq!(&frame[faint..faint + 4], &[0; 4]);
    assert_eq!(&frame[..4], &[0, 0, 0, 0]);
    let mid = (60 * 213 + 106) * 4;
    assert_eq!(&frame[mid..mid + 4], &[255; 4]);
    // A frame of another size is left alone.
    let mut odd = vec![9u8; 8];
    r.fade_rgba(&mut odd);
    assert_eq!(odd, vec![9u8; 8]);
}
