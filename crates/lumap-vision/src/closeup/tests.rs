#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::*;

/// A camera of 160 by 120 that sees projector pixel `(300 + 2.5 x, 200 + 2.5 y)` at its
/// pixel `(x, y)`, on a wall that reflects `shine(x, y)` of the light and blurs stripes
/// finer than `blur(x, y)` pixels into their average.
fn photos(
    scan: &Closeup,
    shine: impl Fn(u32, u32) -> f64,
    blur: impl Fn(u32, u32) -> u32,
) -> Vec<Gray> {
    scan.shots()
        .into_iter()
        .map(|shot| {
            let picture = scan.render(shot);
            Gray::from_fn(160, 120, |x, y| {
                let (px, py) = (300 + x * 5 / 2, 200 + y * 5 / 2);
                let lit = match shot {
                    Shot::Stripes { bit, .. } if (1 << bit) < blur(x, y) => {
                        f64::midpoint(f64::from(scan.level), f64::from(scan.low))
                    }
                    _ => f64::from(picture.get(px, py)),
                };
                (lit * shine(x, y) + 3.0).clamp(0.0, 255.0) as u8
            })
        })
        .collect()
}

#[test]
fn the_box_is_kept_inside_the_picture_and_shown_coarsest_first() {
    let scan = Closeup::new((1920, 1080), [400, 300, 256, 256]).unwrap();
    // The grey, then bits 7 to 2 with their inverses, across and down: 24 stripe photos.
    let shots = scan.shots();
    assert_eq!(shots.len(), 25);
    assert_eq!(shots[0], Shot::Grey);
    assert_eq!(
        shots[1],
        Shot::Stripes {
            axis: Axis::X,
            bit: 7,
            inverted: false
        }
    );
    assert_eq!(
        shots[24],
        Shot::Stripes {
            axis: Axis::Y,
            bit: 2,
            inverted: true
        }
    );
    let grey = scan.render(Shot::Grey);
    assert!(grey.data.iter().all(|v| *v == SURROUND));
    let stripes = scan.render(shots[1]);
    assert_eq!(stripes.get(399, 400), SURROUND, "outside the box");
    // Gray code: the top bit is off over the first half of the box and on over the rest.
    assert_eq!(stripes.get(400, 400), scan.low);
    assert_eq!(stripes.get(400 + 128, 400), scan.level);
    assert_eq!(scan.render(shots[2]).get(400, 400), scan.level, "inverted");
    // Off the edge it is cut down; with nothing left there is no scan.
    let cut = Closeup::new((1920, 1080), [1800, 1000, 256, 256]).unwrap();
    assert_eq!(cut.area, [1800, 1000, 120, 80]);
    assert_eq!(Closeup::new((1920, 1080), [1916, 0, 256, 256]), None);
}

#[test]
fn stripes_are_lit_for_what_the_object_reads_under_grey() {
    // The white bowl of the rig: 173 under grey 40.
    assert_eq!(levels(173.0, 40), (49, 12));
    // A dark thing gets all the light there is; a blinding one keeps a floor.
    assert_eq!(levels(12.0, 40), (255, 64));
    assert_eq!(levels(250.0, 20), (20, 5));
    assert_eq!(levels(0.0, 40), (255, 64));
    let scan = Closeup::new((800, 600), [0, 0, 64, 64])
        .unwrap()
        .lit_for(173.0);
    assert_eq!((scan.level, scan.low), (49, 12));
    let mut photo = Gray::new(8, 8);
    for x in 2..6 {
        for y in 2..6 {
            photo.set(x, y, 173);
        }
    }
    assert_eq!(middle(&photo, [2, 2, 4, 4]), 173.0);
    assert_eq!(middle(&photo, [0, 0, 8, 8]), 0.0);
    assert_eq!(middle(&photo, [9, 9, 4, 4]), 0.0);
}

#[test]
fn every_camera_pixel_on_the_box_reads_to_within_its_band() {
    let scan = Closeup::new((1920, 1080), [350, 250, 256, 256])
        .unwrap()
        .lit_for(120.0);
    let shots = photos(&scan, |_, _| 3.0, |_, _| 0);
    let region = [0, 0, 160, 120];
    let readings = scan.decode(&shots, region);
    // The box covers camera pixels 20..122 across and 20..122 down (to the picture's edge).
    let on_box = |x: u32, y: u32| {
        let (px, py) = (300 + x * 5 / 2, 200 + y * 5 / 2);
        (350..606).contains(&px) && (250..506).contains(&py)
    };
    let expected = (0..120)
        .flat_map(|y| (0..160).map(move |x| (x, y)))
        .filter(|(x, y)| on_box(*x, *y))
        .count();
    assert_eq!(readings.len(), expected);
    for r in &readings {
        let (px, py) = (300 + r.cam.0 * 5 / 2, 200 + r.cam.1 * 5 / 2);
        assert_eq!(r.band, [4, 4]);
        assert!((r.proj[0] - px as f32).abs() <= 2.5, "{r:?} sees {px}");
        assert!((r.proj[1] - py as f32).abs() <= 2.5, "{r:?} sees {py}");
    }
    let s = summary(&readings, region);
    assert_eq!((s.read, s.of), (expected, 160 * 120));
    assert_eq!(s.bands, [(4, expected)]);
    // Photos that are not this scan's read nothing.
    assert_eq!(scan.decode(&shots[1..], region), []);
    assert_eq!(scan.decode(&[], region), []);
}

#[test]
fn pale_paint_in_daylight_reads_only_slowly() {
    // Full-brightness stripes on a wall the room already lights to 170: a stripe and its
    // inverse differ by five levels.
    let mut scan = Closeup::new((1920, 1080), [350, 250, 256, 256]).unwrap();
    (scan.level, scan.low) = (255, 0);
    let shots: Vec<Gray> = photos(&scan, |_, _| 0.02, |_, _| 0)
        .into_iter()
        .map(|g| Gray::from_fn(g.width, g.height, |x, y| g.get(x, y).saturating_add(165)))
        .collect();
    let region = [0, 0, 160, 120];
    assert_eq!(
        scan.decode(&shots, region),
        [],
        "too faint for the usual floor"
    );
    scan.min_diff = SLOW_MIN_DIFF;
    let readings = scan.decode(&shots, region);
    assert!(readings.len() > 8000, "{}", readings.len());
    for r in &readings {
        let px = 300 + r.cam.0 * 5 / 2;
        assert!((r.proj[0] - px as f32).abs() <= 2.5, "{r:?} sees {px}");
    }
}

#[test]
fn a_hollow_keeps_the_bands_it_could_read_and_a_dark_patch_reads_nothing() {
    let scan = Closeup::new((1920, 1080), [350, 250, 256, 256])
        .unwrap()
        .lit_for(120.0);
    // Left of x = 60 the two finest pairs blur; a patch near the middle reflects nothing.
    let dark = |x: u32, y: u32| (80..90).contains(&x) && (60..70).contains(&y);
    let shots = photos(
        &scan,
        |x, y| if dark(x, y) { 0.0 } else { 3.0 },
        |x, _| if x < 60 { 16 } else { 0 },
    );
    let readings = scan.decode(&shots, [0, 0, 160, 120]);
    assert!(readings.iter().all(|r| !dark(r.cam.0, r.cam.1)));
    let hollow: Vec<&Reading> = readings.iter().filter(|r| r.cam.0 < 60).collect();
    assert!(!hollow.is_empty());
    for r in hollow {
        assert_eq!(r.band, [16, 16]);
        let px = 300 + r.cam.0 * 5 / 2;
        assert!((r.proj[0] - px as f32).abs() <= 8.5, "{r:?} sees {px}");
    }
    let s = summary(&readings, [0, 0, 160, 120]);
    assert_eq!(s.bands.iter().map(|(b, _)| *b).collect::<Vec<_>>(), [4, 16]);
}

#[test]
fn readings_go_into_the_room_scan_and_the_room_scan_says_where_to_look() {
    let mut corr = Correspondence {
        cam_w: 160,
        cam_h: 120,
        proj_w: 1920,
        proj_h: 1080,
        proj: vec![[f32::NAN; 2]; 160 * 120],
        confidence: vec![0; 160 * 120],
        band: Vec::new(),
    };
    // The room scan saw the box only at two camera pixels.
    corr.proj[(40 * 160 + 50) as usize] = [400.0, 300.0];
    corr.proj[(70 * 160 + 90) as usize] = [520.0, 380.0];
    assert_eq!(
        camera_region(&corr, [350, 250, 256, 256], 8),
        Some([42, 32, 57, 47])
    );
    assert_eq!(
        camera_region(&corr, [350, 250, 256, 256], 500),
        Some([0, 0, 160, 120])
    );
    assert_eq!(camera_region(&corr, [0, 0, 100, 100], 8), None);
    let readings = [
        Reading {
            cam: (50, 40),
            proj: [402.0, 298.0],
            band: [4, 4],
        },
        Reading {
            cam: (51, 40),
            proj: [406.0, 298.0],
            band: [4, 8],
        },
        Reading {
            cam: (500, 40),
            proj: [0.0, 0.0],
            band: [4, 4],
        },
    ];
    assert_eq!(merge(&mut corr, &readings), 2);
    assert_eq!(corr.proj[(40 * 160 + 50) as usize], [402.0, 298.0]);
    assert_eq!(corr.proj[(40 * 160 + 51) as usize], [406.0, 298.0]);
    assert_eq!(corr.confidence[(40 * 160 + 51) as usize], 255);
}

/// A room scan of a camera 64 by 48 that sees projector pixel `(4 x + 2, 4 y + 2)` at its
/// pixel `(x, y)`, every reading 8 pixels coarse (band 3), with a hole where `hole` says.
fn room(hole: impl Fn(u32, u32) -> bool) -> Correspondence {
    let (w, h) = (64u32, 48u32);
    let mut corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: 256,
        proj_h: 192,
        proj: vec![[f32::NAN; 2]; (w * h) as usize],
        confidence: vec![0; (w * h) as usize],
        band: Vec::new(),
    };
    for y in 0..h {
        for x in 0..w {
            if !hole(x, y) {
                let i = (y * w + x) as usize;
                corr.proj[i] = [(4 * x + 2) as f32, (4 * y + 2) as f32];
                corr.confidence[i] = 100;
                corr.set_band(i, 3);
            }
        }
    }
    corr
}

fn reading(x: u32, y: u32, dx: f32, band: u32) -> Reading {
    Reading {
        cam: (x, y),
        proj: [(4 * x + 2) as f32 + dx, (4 * y + 2) as f32],
        band: [band, band],
    }
}

#[test]
fn an_agreeing_close_up_improves_the_map_and_fills_its_holes() {
    let hole = |x: u32, y: u32| (20..40).contains(&x) && (10..30).contains(&y);
    let mut corr = room(hole);
    let readings: Vec<Reading> = (12..32)
        .flat_map(|y| (16..44).map(move |x| reading(x, y, 0.5, 4)))
        .collect();
    let merged = merge_checked(&mut corr, &readings);
    // Inside the hole, deep in it, nothing of the room scan is near: taken all the same.
    let holes = readings.iter().filter(|r| hole(r.cam.0, r.cam.1)).count();
    assert_eq!(merged.filled, holes);
    assert_eq!(
        merged.improved,
        readings.len() - holes,
        "band 2 beats band 3"
    );
    assert_eq!((merged.flagged, merged.moved, merged.kept), (0, false, 0));
    assert_eq!(merged.merged(), readings.len());
    let i = (15 * 64 + 25) as usize;
    assert_eq!(corr.proj[i], [102.5, 62.0]);
    assert_eq!((corr.band(i), corr.confidence[i]), (2, 255));
    // What was guessed in the projector's map is read now.
    let before = room(hole).invert();
    let after = corr.invert();
    assert!(before.is_filled(110, 80));
    assert!(!after.is_filled(110, 80));
    // A reading no finer than the map's is kept out.
    let mut fine = room(|_, _| false);
    let same = merge_checked(&mut fine, &[reading(5, 5, 1.0, 8)]);
    assert_eq!((same.kept, same.merged()), (1, 0));
    assert_eq!(fine.proj[(5 * 64 + 5) as usize], [22.0, 22.0]);
}

#[test]
fn a_disagreeing_close_up_is_flagged_and_a_moved_one_goes_in_nowhere() {
    let mut corr = room(|_, _| false);
    let mut readings: Vec<Reading> = (0..20).map(|x| reading(x, 5, 0.0, 4)).collect();
    // Three readings 60 projector pixels off where the room scan reads round them.
    readings.extend((30..33).map(|x| reading(x, 20, 60.0, 4)));
    let merged = merge_checked(&mut corr, &readings);
    assert_eq!((merged.improved, merged.flagged), (20, 3));
    assert_eq!(merged.flagged_area, Some([30, 20, 3, 1]));
    assert_eq!(
        corr.proj[(20 * 64 + 31) as usize],
        [126.0, 82.0],
        "left alone"
    );
    // Most of a close-up disagreeing: the projector moved. Nothing goes in.
    let mut corr = room(|_, _| false);
    let readings: Vec<Reading> = (0..48)
        .flat_map(|y| (0..10).map(move |x| reading(x, y, 80.0, 4)))
        .chain((0..20).map(|x| reading(x + 20, 2, 0.0, 4)))
        .collect();
    let merged = merge_checked(&mut corr, &readings);
    assert!(merged.moved, "{merged:?}");
    assert_eq!(merged.merged(), 0);
    assert_eq!(corr.band((2 * 64 + 25) as usize), 3, "untouched");
    assert_eq!(band_of(&reading(0, 0, 0.0, 16)), 4);
    assert_eq!(band_of(&reading(0, 0, 0.0, 0)), 0);
}

#[test]
fn a_close_up_measures_how_sharp_the_picture_is_where_it_read() {
    let scan = Closeup::new((1920, 1080), [350, 250, 256, 256])
        .unwrap()
        .lit_for(120.0);
    // Left of x = 60 the stripes finer than 16 pixels blur away.
    let shots = photos(&scan, |_, _| 3.0, |x, _| if x < 60 { 16 } else { 0 });
    let sharp = scan.sharpness(&shots, [0, 0, 160, 120]);
    let at = |x: u32, y: u32| sharp.iter().find(|(p, _)| *p == (x, y)).map(|(_, v)| *v);
    let crisp = at(100, 60).unwrap();
    let soft = at(40, 60).unwrap();
    // The 8 px stripes keep their contrast on the right and lose it on the left.
    assert!(crisp[1] >= 50, "{crisp:?}");
    assert!(soft[1] < 50, "{soft:?}");
    assert!(at(5, 5).is_none(), "off the box nothing is measured");
    assert!(scan.sharpness(&shots[1..], [0, 0, 160, 120]).is_empty());
}

#[test]
fn the_box_is_lit_and_dark_first_to_tell_whether_it_can_be_read() {
    let corr = room(|_, _| false);
    let mut scan = Closeup::new((256, 192), [40, 40, 64, 64]).unwrap();
    (scan.level, scan.low, scan.surround) = (200, 20, 0);
    let lit = scan.fill(scan.level);
    assert_eq!(
        (lit.get(50, 50), lit.get(39, 50), lit.get(104, 50)),
        (200, 0, 0)
    );
    assert_eq!(scan.fill(scan.low).get(50, 50), 20);
    // Camera pixels 10..26 see the box (projector 42..102).
    let at = seen_in(&corr, scan.area);
    assert_eq!(at.len(), 16 * 16);
    assert!(at.contains(&(10 * 64 + 10)) && !at.contains(&(9 * 64 + 10)));
    // A camera that sees the box brighten by a quarter of the projector's light reads it;
    // pale paint in daylight, brightened by two levels, does not.
    let seen = |g: &Gray, k: f64, room: f64| {
        Gray::from_fn(64, 48, |x, y| {
            (room + k * f64::from(g.get(4 * x + 2, 4 * y + 2))) as u8
        })
    };
    let dark = scan.fill(scan.low);
    let good = contrast(&seen(&lit, 0.25, 20.0), &seen(&dark, 0.25, 20.0), &at).unwrap();
    assert_eq!(good, 45.0);
    let day = contrast(&seen(&lit, 0.012, 200.0), &seen(&dark, 0.012, 200.0), &at).unwrap();
    assert!(day < LEAST_CONTRAST, "{day}");
    assert_eq!(contrast(&lit, &dark, &[]), None);
}

#[test]
fn short_plane_sequence_skips_2px_and_renders_multiple_boxes_together() {
    let s = short_shots(&[2, 8, 16]);
    assert_eq!(s.len(), 12);
    assert!(s.iter().all(|shot| shot.width_px >= 4));
    let s3 = short_shots(&[2, 4, 8, 16, 32]);
    assert_eq!(s3.len(), MAX_SHORT_PHOTOS);
    let b1 = Closeup::new((320, 180), [16, 16, 64, 64]).unwrap();
    let b2 = Closeup::new((320, 180), [160, 48, 64, 64]).unwrap();
    let img = render_short_boxes((320, 180), &[&b1, &b2], s[0]);
    assert_eq!(img.get(0, 0), SURROUND);
    assert!(img.get(32, 32) == b1.level || img.get(32, 32) == b1.low);
    assert!(img.get(180, 64) == b2.level || img.get(180, 64) == b2.low);
}
