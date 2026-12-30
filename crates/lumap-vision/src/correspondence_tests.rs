#![allow(clippy::expect_used)]
use super::*;

/// A camera at half the projector's resolution looking straight at it: camera pixel (x, y)
/// sees projector pixel (2x + 1, 2y + 1).
fn straight(cam_w: u32, cam_h: u32) -> Correspondence {
    let mut proj = Vec::with_capacity((cam_w * cam_h) as usize);
    for y in 0..cam_h {
        for x in 0..cam_w {
            proj.push([(2 * x + 1) as f32, (2 * y + 1) as f32]);
        }
    }
    Correspondence {
        cam_w,
        cam_h,
        proj_w: cam_w * 2,
        proj_h: cam_h * 2,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    }
}

fn error_at(map: &ProjectorMap, x: u32, y: u32) -> Option<f64> {
    let c = map.get(x, y)?;
    let want = Vec2::new(f64::from(x) / 2.0, f64::from(y) / 2.0);
    Some(((c.x - want.x).powi(2) + (c.y - want.y).powi(2)).sqrt())
}

#[test]
fn inversion_fills_every_projector_pixel_the_camera_spans() {
    let map = straight(160, 90).invert();
    let mut worst: f64 = 0.0;
    for y in 0..180 {
        for x in 0..320 {
            let e = error_at(&map, x, y).expect("filled");
            worst = worst.max(e);
        }
    }
    assert!(worst < 1.5, "worst {worst}");
}

#[test]
fn an_unreadable_strip_is_bridged_and_stray_light_ignored() {
    let mut c = straight(160, 90);
    // Rows 40..46 unreadable (a stripe boundary the camera blurred).
    for y in 40..46 {
        for x in 0..160 {
            c.proj[y * 160 + x] = [f32::NAN; 2];
        }
    }
    // Light bounced onto the far right decodes as the projector's top-left corner region.
    for y in 60..90 {
        for x in 140..160 {
            c.proj[y * 160 + x] = [(x - 140) as f32 * 3.0, (y - 60) as f32 * 2.0];
        }
    }
    let map = c.invert();
    // The top-left keeps its own camera position, not one pulled toward the stray patch.
    for (x, y) in [(10, 10), (40, 20), (55, 70)] {
        let e = error_at(&map, x, y).expect("filled");
        assert!(e < 2.0, "({x}, {y}) off by {e}");
    }
    // The strip is filled from either side, close to where it really is.
    for x in [20, 100, 200, 300] {
        let e = error_at(&map, x, 86).expect("bridged");
        assert!(e < 3.0, "strip at {x} off by {e}");
    }
}

#[test]
fn a_lone_misread_is_dropped() {
    let mut c = straight(40, 40);
    c.proj[20 * 40 + 20] = [70.0, 3.0];
    assert!(!c.agrees(20, 20, Vec2::new(70.0, 3.0)));
    assert!(c.agrees(10, 10, Vec2::new(21.0, 21.0)));
    let map = c.invert();
    let e = error_at(&map, 70, 3).expect("filled");
    assert!(e < 2.0, "misread pulled (70, 3) off by {e}");
}

#[test]
fn the_edge_missing_the_most_is_named_first_and_a_stray_corner_is_not_cut_off() {
    // Every projector pixel lands inside a 100x60 camera picture, one camera pixel each.
    let (w, h) = (100u32, 60u32);
    let mut map = ProjectorMap {
        proj_w: w,
        proj_h: h,
        cam: (0..h)
            .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
            .collect(),
        filled: Vec::new(),
        guessed: Vec::new(),
    };
    assert!(map.cut_off_edges(w, h).is_empty());
    // One unread pixel in the bottom-left corner cuts nothing off.
    map.cam[((h - 1) * w) as usize] = [f32::NAN, f32::NAN];
    assert!(map.cut_off_edges(w, h).is_empty());
    // The camera misses the bottom rows, and with them the foot of both side edges: the
    // bottom is the edge to fix, and it comes first.
    for y in h - 6..h {
        for x in 0..w {
            map.cam[(y * w + x) as usize] = [f32::NAN, f32::NAN];
        }
    }
    let cut = map.cut_off_edges(w, h);
    assert_eq!(cut.first(), Some(&Edge::Bottom), "{cut:?}");
    assert!(!cut.contains(&Edge::Top));
    // Landing outside the camera's picture counts as missed too.
    for y in 0..h {
        map.cam[(y * w + w - 1) as usize] = [w as f32 + 4.0, y as f32];
    }
    assert!(map.cut_off_edges(w, h).contains(&Edge::Right));
}

#[test]
fn coarse_readings_give_way_to_fine_ones_and_survive_the_file() {
    // A patch the fine stripes did not reach reads only the middle of a wide band: every
    // camera pixel in it lands on one projector pixel, which a fine pixel also reads.
    let mut c = straight(160, 90);
    let (px, py) = (101.0, 81.0);
    for y in 35..46 {
        for x in 50..90 {
            if (x, y) == (50, 40) {
                continue;
            }
            let i = (y * 160 + x) as usize;
            c.proj[i] = [px + 0.5, py + 0.5];
            c.set_band(i, 5);
        }
    }
    assert_eq!(c.band(40 * 160 + 51), 5);
    assert_eq!(c.band(40 * 160 + 50), 0, "the fine pixel");
    let map = c.invert();
    let at = map.get(101, 81).expect("read");
    assert!(
        (at.x - 50.5).abs() < 1.0 && (at.y - 40.5).abs() < 1.0,
        "the coarse pile pulled it to {at:?}"
    );
    // The band goes into the map's file and comes back.
    let back = Correspondence::from_rgba16(160, 90, 320, 180, &c.to_rgba16()).expect("loads");
    assert_eq!(back.band(40 * 160 + 51), 5);
    assert_eq!(back.band(40 * 160 + 50), 0);
    // A map with no coarse reading keeps no band at all.
    let plain = straight(4, 4);
    let back = Correspondence::from_rgba16(4, 4, 8, 8, &plain.to_rgba16()).expect("loads");
    assert!(back.band.is_empty());
    let mut quiet = straight(4, 4);
    quiet.set_band(0, 0);
    assert!(quiet.band.is_empty(), "setting nothing makes nothing");
}

#[test]
fn a_gap_the_camera_missed_is_filled_and_marked_so() {
    // A glossy patch the camera read nothing in: camera x 60..76, y 30..46.
    let mut c = straight(160, 90);
    for y in 30..46 {
        for x in 60..76 {
            c.proj[y * 160 + x] = [f32::NAN; 2];
        }
    }
    let map = c.invert();
    // Its middle is filled close to where it really is, and marked filled.
    let e = error_at(&map, 135, 75).expect("filled, not black");
    assert!(e < 1.0, "off by {e}");
    assert!(map.is_filled(135, 75));
    assert!(map.reading(135, 75).is_none(), "a fit never sees it");
    assert!(map.sample_reading(Vec2::new(135.2, 74.8)).is_none());
    // A pixel the camera read is a reading, and so is one between two readings.
    assert!(!map.is_filled(21, 21));
    assert!(map.reading(21, 21).is_some());
    assert!(map.reading(22, 22).is_some());
    let share = map.filled_fraction();
    assert!(share > 0.0 && share < 0.05, "{share}");
    // Out of range is neither filled nor read.
    assert!(!map.is_filled(320, 0));
    assert!(map.reading(0, 180).is_none());
    // A map with no gaps marks nothing.
    assert!(straight(40, 30).invert().filled.is_empty());
}

#[test]
fn wall_the_camera_never_saw_is_guessed_and_a_gap_it_saw_is_not() {
    // A glossy patch the camera saw but read nothing in: filled, not guessed.
    let mut gloss = straight(160, 90);
    for y in 30..46 {
        for x in 60..76 {
            gloss.proj[y * 160 + x] = [f32::NAN; 2];
        }
    }
    let map = gloss.invert();
    assert!(map.is_filled(135, 75));
    assert!(!map.is_guessed(135, 75), "the camera saw that place");
    // Something in front of the wall: from camera column 60 on, the camera sees projector
    // columns 32 further right, so projector columns 121..153 land where it never looks.
    let mut hidden = straight(160, 90);
    for y in 0..90 {
        for x in 60..160 {
            hidden.proj[y * 160 + x][0] += 32.0;
        }
    }
    let map = hidden.invert();
    assert!(map.is_guessed(136, 75) && map.is_filled(136, 75));
    assert!(
        map.get(136, 75).is_some(),
        "still bridged, for whoever wants a guess"
    );
    assert!(!map.is_guessed(21, 21) && !map.is_guessed(200, 75));
    assert!(!map.is_guessed(400, 0), "out of range is not a guess");
    // A map with no holes guesses nothing.
    assert!(straight(40, 30).invert().guessed.is_empty());
}

#[test]
fn sample_interpolates_between_pixel_centres_and_clean_drops_shared_piles() {
    let mut c = straight(20, 20);
    // Pixel (3, 4) has (7.0, 9.0); pixel (4, 5) has (9.0, 11.0).
    // Pixel centres sit at +0.5, so sample() interpolates smoothly between them.
    assert_eq!(c.sample(Vec2::new(3.5, 4.5)), Some(Vec2::new(7.0, 9.0)));
    assert_eq!(c.sample(Vec2::new(4.0, 5.0)), Some(Vec2::new(8.0, 10.0)));
    assert_eq!(c.sample(Vec2::new(3.75, 4.5)), Some(Vec2::new(7.5, 9.0)));
    let map = c.invert();
    let at_7_9 = map.get(7, 9);
    assert_eq!(map.sample(Vec2::new(7.5, 9.5)), at_7_9);
    assert_eq!(map.sample_reading(Vec2::new(7.5, 9.5)), at_7_9);
    // A depth discontinuity falls back to the containing pixel instead of blending.
    let mut jump = straight(20, 20);
    jump.proj[4 * 20 + 4] = [100.0, 100.0];
    assert_eq!(jump.sample(Vec2::new(3.75, 4.5)), Some(Vec2::new(7.0, 9.0)));

    // 31 camera pixels sharing (32.0, 16.0) are dropped by clean(); 30 sharing (20.0, 10.0) stay.
    for x in 0..20 {
        c.proj[x] = [32.0, 16.0];
        c.proj[20 + x] = if x < 11 { [32.0, 16.0] } else { [20.0, 10.0] };
        c.proj[40 + x] = [20.0, 10.0];
    }
    c.proj[60] = [20.0, 10.0];
    let cleaned = c.clean();
    assert!(cleaned.get(0, 0).is_none());
    assert_eq!(cleaned.get(11, 1), Some(Vec2::new(20.0, 10.0)));
    assert_eq!(cleaned.get(0, 2), Some(Vec2::new(20.0, 10.0)));
}

#[test]
fn median_filter_removes_isolated_spike_without_smoothing_across_step() {
    let mut c = straight(24, 24);
    // Box sits in x in [4..12), y in [4..12) shifted +30 projector px from the wall behind.
    for y in 4..12 {
        for x in 4..12 {
            let i = y * 24 + x;
            c.proj[i][0] += 30.0;
        }
    }
    // Single isolated decode outlier on the flat wall.
    let spike = 18 * 24 + 18;
    let expected_wall = c.proj[spike];
    c.proj[spike][0] += 40.0;
    let before_corner = c.proj[4 * 24 + 4];
    let before_edge = c.proj[8 * 24 + 11];
    let before_wall_next = c.proj[8 * 24 + 12];

    c.median_filter();

    // Isolated spike is repaired and its confidence halved.
    let repaired = c.proj[spike];
    assert!(
        (repaired[0] - expected_wall[0]).abs() <= 2.0,
        "{repaired:?}"
    );
    assert!(c.confidence[spike] < 255);
    // Sharp 30 px box corner, edge, and adjacent wall pixel stay exact.
    assert_eq!(
        c.proj[4 * 24 + 4].map(f32::to_bits),
        before_corner.map(f32::to_bits)
    );
    assert_eq!(
        c.proj[8 * 24 + 11].map(f32::to_bits),
        before_edge.map(f32::to_bits)
    );
    assert_eq!(
        c.proj[8 * 24 + 12].map(f32::to_bits),
        before_wall_next.map(f32::to_bits)
    );
}
