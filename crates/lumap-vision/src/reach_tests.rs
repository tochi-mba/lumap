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

/// A pale box (230) in the middle of a wall (160), cut by the top of the picture, with a strip
/// of wall beside it that the camera could not see from where it stands; and a dark television
/// (20), unread, that runs off the left side. The mask and the photo, 640 by 360.
fn cut_by_the_frame() -> (Gray, Gray) {
    let strip = |x: u32, y: u32| (403..412).contains(&x) && y < 250;
    let tv = |x: u32, y: u32| x < 90 && (120..220).contains(&y);
    let mask = Gray::from_fn(
        640,
        360,
        |x, y| {
            if strip(x, y) || tv(x, y) {
                0
            } else {
                255
            }
        },
    );
    let photo = Gray::from_fn(640, 360, |x, y| {
        if tv(x, y) {
            20
        } else if (300..400).contains(&x) && y < 250 {
            230
        } else {
            160
        }
    });
    (mask, photo)
}

#[test]
fn a_box_and_a_dark_television_cut_by_the_frame_keep_their_outlines() {
    let (mask, photo) = cut_by_the_frame();
    let reach = Reach::from_decoded(&mask, (640, 360));
    let edges = reach.room_edges(&photo);
    let near = |x0: u32, y0: u32| {
        (x0 - 2..=x0 + 2).any(|x| (y0 - 2..=y0 + 2).any(|y| edges.get(x, y) > 0))
    };
    for y in 25..240 {
        assert!(near(300, y), "the box's open side at {y}");
        assert!(near(400, y), "its side by the hidden strip at {y}");
    }
    for x in 30..80 {
        assert!(near(x, 120) && near(x, 220), "the television at {x}");
    }
    assert!((130..210).all(|y| near(90, y)), "the television's far side");
    // An effect keeps its light on both sides of the box and round the television.
    for p in [[395.5, 150.5], [415.5, 150.5], [95.5, 170.5], [50.5, 116.5]] {
        assert_eq!(reach.fade_at(p), 1.0, "{p:?}");
    }
    let at = |x: f64, y: f64| Vec2::new(x, y);
    assert!(!reach.hugs_border(at(400.0, 0.0), at(400.0, 250.0)));
    // The frame itself is still the border, where the strip and the television meet it too.
    assert!(reach.is_unknown(407, 3) && reach.is_unknown(3, 170) && reach.is_unknown(200, 2));
}

#[test]
fn reading_that_stops_along_a_slanted_ragged_line_gives_no_edge_there() {
    let teeth = [0u32, 11, 4, 8, 2];
    let read = |x: u32, y: u32| x + 2 * y / 5 < 520 + teeth[(y / 16) as usize % 5];
    let mut mask = Gray::from_fn(640, 360, |x, y| if read(x, y) { 255 } else { 0 });
    // A few readings gone astray far past the line do not move it.
    for (x, y) in [(600, 40), (601, 40), (620, 200), (590, 300)] {
        mask.set(x, y, 255);
    }
    let photo = Gray::from_fn(640, 360, |x, y| if read(x, y) { 160 } else { 0 });
    let found = canny(&blur(&photo, 1.2), 25.0, 70.0);
    assert!(count(&found) > 300, "the edge finder sees the line");
    let reach = Reach::from_decoded(&mask, (640, 360));
    assert_eq!(count(&reach.room_edges(&photo)), 0);
    assert_eq!(reach.fade_at([600.5, 200.5]), 0.0, "past the line");
    assert_eq!(reach.fade_at([300.5, 200.5]), 1.0, "well inside it");
}

#[test]
fn a_few_scattered_readings_do_not_darken_the_picture() {
    let mask = Gray::from_fn(
        640,
        360,
        |x, y| {
            if x % 40 < 3 && y % 40 < 3 {
                255
            } else {
                0
            }
        },
    );
    let reach = Reach::from_decoded(&mask, (640, 360));
    assert_eq!(reach, Reach::whole(640, 360));
    assert!(reach.whole, "too little to say where the light ends");
}

#[test]
fn a_reach_says_when_too_little_was_read_to_find_the_end_of_the_light() {
    // A solid block of the picture's height by `wide` pixels.
    let block = |wide: u32| Gray::from_fn(640, 360, |x, _| if x < wide { 255 } else { 0 });
    let whole = |wide| Reach::from_decoded(&block(wide), (640, 360)).whole;
    assert!(whole(16), "2.5 % of the picture");
    assert!(!whole(64), "10 % of it");
    assert!(!whole(640));
}

#[test]
fn a_half_faded_pixel_gives_half_the_light() {
    let r = Reach::whole(640, 360);
    let mut frame = [200u8, 100, 50, 255].repeat(640 * 360);
    r.fade_rgba(&mut frame);
    // 10 pixels in is half way from the band (5.4) to the margin (14.4).
    let half = (180 * 640 + 9) * 4;
    let px = &frame[half..half + 4];
    assert_eq!(&px[..3], &[200, 100, 50], "the colour is straight");
    let light = f32::from(px[0]) * f32::from(px[3]) / 255.0;
    assert!((light - 100.0).abs() < 6.0, "{light}");
}

#[test]
fn a_far_reflection_does_not_stretch_the_reach_and_a_split_room_stays_whole() {
    let mask = |read: &dyn Fn(u32, u32) -> bool| {
        Gray::from_fn(640, 360, |x, y| if read(x, y) { 255 } else { 0 })
    };
    let photo = |read: &Gray| Gray::from_fn(640, 360, |x, y| read.get(x, y) / 2);
    // Light that ends at x 400, and a mirror that throws a patch of it far to the right.
    let read = mask(&|x, y| x < 400 || ((594..606).contains(&x) && (174..186).contains(&y)));
    let reach = Reach::from_decoded(&read, (640, 360));
    assert_eq!(count(&reach.room_edges(&photo(&read))), 0);
    assert_eq!(reach.fade_at([500.5, 180.5]), 0.0, "between the two");
    // A dark strip from top to bottom splits the room: both parts are lit, both sides edges.
    let read = mask(&|x, _| !(300..340).contains(&x));
    let reach = Reach::from_decoded(&read, (640, 360));
    let edges = reach.room_edges(&photo(&read));
    for (x0, name) in [(300, "left"), (340, "right")] {
        assert!(
            (x0 - 2..=x0 + 2).any(|x| edges.get(x, 180) > 0),
            "the strip's {name} side"
        );
    }
    assert_eq!(reach.fade_at([600.5, 180.5]), 1.0);
}

/// A camera with a wide lens in front of a flat wall that is all inside the projector's light:
/// its frame bows in on the wall, so what it reads of the picture is not convex.
fn wide_camera() -> Correspondence {
    let (w, h) = (640u32, 360u32);
    let proj = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (dx, dy) = (x as f32 + 0.5 - 320.0, y as f32 + 0.5 - 180.0);
            let r2 = (dx * dx + dy * dy) / (320.0 * 320.0 + 180.0 * 180.0);
            let f = 0.8 * (1.0 + 0.25 * r2);
            [320.0 + f * dx, 180.0 + f * dy]
        })
        .collect::<Vec<[f32; 2]>>();
    Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    }
}

#[test]
fn a_wide_camera_s_bowed_frame_is_the_border_all_along() {
    let corr = wide_camera();
    let map = corr.invert();
    let photo = Gray::from_fn(
        640,
        360,
        |x, y| {
            if map.get(x, y).is_some() {
                160
            } else {
                0
            }
        },
    );
    let found = canny(&blur(&photo, 1.2), 25.0, 70.0);
    assert!(count(&found) > 500, "the edge finder sees the bowed line");
    let reach = Reach::of_scan(&corr, &map);
    assert_eq!(count(&reach.room_edges(&photo)), 0);
    // Its middle lies 27 pixels in, past what a bay of any other kind gives up.
    assert_eq!(reach.fade_at([320.5, 20.5]), 0.0, "past the camera's frame");
    assert_eq!(reach.fade_at([320.5, 180.5]), 1.0);
}

#[test]
fn what_one_camera_s_frame_cut_off_and_another_read_is_not_cut_off() {
    let row = |v: [u8; 4]| Gray {
        width: 4,
        height: 1,
        data: v.to_vec(),
    };
    let mut a = Sight {
        read: row([255, 255, 0, 0]),
        cut: row([0, 255, 0, 0]),
    };
    a.join(&Sight {
        read: row([0, 255, 255, 0]),
        cut: row([0, 0, 255, 0]),
    });
    assert_eq!(a.read, row([255, 255, 255, 0]));
    assert_eq!(a.cut, row([0, 0, 255, 0]));
    let small = a.resized((2, 1));
    assert_eq!(
        (small.read.data, small.cut.data),
        (vec![255, 255], vec![0, 255])
    );
}

#[test]
fn a_small_light_in_the_camera_s_picture_has_its_own_border() {
    // 200 by 112 of the camera's 960 by 540 pixels: 4.3 % of them.
    let lit = |x: u32, y: u32| (380..580).contains(&x) && (214..326).contains(&y);
    let proj: Vec<[f32; 2]> = (0..540u32)
        .flat_map(|y| (0..960u32).map(move |x| (x, y)))
        .map(|(x, y)| {
            if lit(x, y) {
                [(x - 380) as f32 * 3.2 + 1.6, (y - 214) as f32 * 3.2 + 1.6]
            } else {
                [f32::NAN; 2]
            }
        })
        .collect();
    let corr = Correspondence {
        cam_w: 960,
        cam_h: 540,
        proj_w: 640,
        proj_h: 360,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    let leak = Gray::from_fn(960, 540, |x, y| if lit(x, y) { 60 } else { 20 });
    let reach = Reach::in_photo(&corr);
    assert!(count(&crate::room_view::edges(&leak)) > 300);
    assert_eq!(count(&crate::room_view::room_edges(&leak, &reach)), 0);
    assert_eq!(reach.fade_at([390.5, 270.5]), 1.0, "ten pixels in");
    assert_eq!(reach.fade_at([300.5, 270.5]), 0.0, "past the light");
}
