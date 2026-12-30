//! Each fault of a real camera, against an answer known beforehand.
#![allow(clippy::expect_used)]

use super::real::{Follow, Tone, FAULTS};
use super::report::{self, Reading};
use super::*;
use crate::graycode::{Axis, PatternFrame};
use crate::{Gray, Rgba};

const WHITE: PatternFrame = PatternFrame::White;
const BLACK: PatternFrame = PatternFrame::Black;
const HALF: PatternFrame = PatternFrame::Bit {
    axis: Axis::X,
    bit: 3,
    inverted: false,
};

/// A camera with no fault at all, in the small easy room.
fn faultless() -> Real {
    Real::plain(Sizes::SMALL.camera, Camera::PERFECT)
}

/// The easy room as `real` sees it, with the room's own light at `daylight`.
fn easy(real: &Real, daylight: f64) -> Room {
    let mut room = real.in_room(Room::plain(Sizes::SMALL));
    room.daylight = daylight;
    room
}

/// The mean level of the columns `x` in the middle rows of a photo.
fn mean(photo: &Gray, x: std::ops::Range<u32>) -> f64 {
    let rows = photo.height * 2 / 5..photo.height * 3 / 5;
    let n = f64::from(x.len() as u32 * rows.len() as u32);
    rows.flat_map(|y| x.clone().map(move |x| (x, y)))
        .map(|(x, y)| f64::from(photo.get(x, y)))
        .sum::<f64>()
        / n
}

/// The projector's picture ends well before these columns of the small camera's picture.
const UNLIT: std::ops::Range<u32> = 2..14;

#[test]
fn the_exposure_swings_as_far_as_it_was_asked_to() {
    let mut real = faultless();
    real.camera.bright = 0.2;
    real.follow = Some(Follow {
        white: 0.6,
        black: 1.5,
        pace: 1.0,
    });
    let room = easy(&real, 0.3);
    let mut film = Film::new(&room, real);
    // Wall that the projector never lights: only the camera changes it.
    let white = mean(&film.grey(&WHITE, 0), UNLIT);
    assert!((film.swing() - 0.6).abs() < 1e-6, "{}", film.swing());
    let black = mean(&film.grey(&BLACK, 1), UNLIT);
    assert!((film.swing() - 1.5).abs() < 1e-6, "{}", film.swing());
    let ratio = white / black;
    assert!((ratio - 0.6 / 1.5).abs() < 0.015, "{white} over {black}");
    film.grey(&HALF, 2);
    assert!((0.75..1.25).contains(&film.swing()), "{}", film.swing());
}

#[test]
fn a_slow_exposure_is_still_on_its_way_when_the_photo_is_taken() {
    let mut real = faultless();
    real.camera.bright = 0.2;
    real.follow = Some(Follow {
        white: 0.6,
        black: 1.6,
        pace: 0.5,
    });
    let room = easy(&real, 0.3);
    let mut film = Film::new(&room, real);
    // It begins settled on black: half the way from 1.6 to 0.6, then half the way back.
    let white = mean(&film.grey(&WHITE, 0), UNLIT);
    assert!((film.swing() - 1.1).abs() < 1e-6, "{}", film.swing());
    let black = mean(&film.grey(&BLACK, 1), UNLIT);
    assert!((film.swing() - 1.35).abs() < 1e-6, "{}", film.swing());
    assert!((white / black - 1.1 / 1.35).abs() < 0.015);
}

#[test]
fn a_burnt_wall_is_white_and_the_same_wall_not_burnt_is_not() {
    let mut real = faultless();
    real.camera.bright = 4.0;
    let burnt = |real: Real| {
        let room = easy(&real, 0.05);
        let photo = Film::new(&room, real).grey(&WHITE, 0);
        let (mut lit, mut white) = (0, 0);
        for y in (0..180).step_by(3) {
            for x in (0..320).step_by(3) {
                let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let hit = room.seen(p).filter(|h| h.face == 0);
                if hit.is_some_and(|h| room.lit(&h).is_some()) {
                    lit += 1;
                    white += u32::from(photo.get(x, y) >= 250);
                }
            }
        }
        f64::from(white) / f64::from(lit)
    };
    assert!(burnt(real) > 0.95, "{}", burnt(real));
    let kept = burnt(real.without("burnt").expect("a fault"));
    assert!(kept < 0.02, "{kept}");
}

#[test]
fn the_tone_curve_gives_the_levels_worked_out_by_hand() {
    let mut real = faultless();
    assert_eq!(
        [0.0, 0.25, 1.0, 7.0].map(|l| real.level(l)),
        [0, 128, 255, 255]
    );
    real.tone = Some(Tone {
        shoulder: 0.0,
        contrast: 0.5,
    });
    // The root is 1/4, its steep curve 5/32, and half way between them 13/64.
    assert_eq!(real.level(0.0625), 52);
    real.tone = Some(Tone {
        shoulder: 1.0,
        contrast: 0.0,
    });
    // Half the light is lifted to two thirds, whose root is 0.8165.
    assert_eq!(real.level(0.5), 208);
    assert_eq!([0.0, 1.0].map(|l| real.level(l)), [0, 255]);
}

/// A square of a photo, and what Windows' own JPEG encoder made of it at quality 50 (made with
/// `System.Drawing`, 2026-12-22).
const SQUARE: [u8; 64] = [
    52, 55, 61, 66, 70, 61, 64, 73, 63, 59, 55, 90, 109, 85, 69, 72, 62, 59, 68, 113, 144, 104, 66,
    73, 63, 58, 71, 122, 154, 106, 70, 69, 67, 61, 68, 104, 126, 88, 68, 70, 79, 65, 60, 70, 77,
    68, 58, 75, 85, 71, 64, 59, 55, 61, 65, 83, 87, 79, 69, 68, 65, 76, 78, 94,
];
const PRESSED: [u8; 64] = [
    62, 65, 57, 60, 72, 63, 60, 82, 57, 55, 56, 82, 108, 87, 62, 71, 58, 50, 60, 111, 148, 114, 67,
    65, 65, 55, 66, 120, 155, 114, 68, 70, 70, 63, 67, 101, 122, 88, 60, 78, 71, 71, 64, 70, 80,
    62, 56, 81, 75, 82, 67, 54, 63, 65, 66, 83, 81, 94, 75, 54, 68, 81, 81, 87,
];

#[test]
fn compression_does_what_a_real_encoder_does() {
    let mut square = SQUARE;
    jpeg::grey(&mut square, 8, 50);
    for (i, (ours, theirs)) in square.iter().zip(PRESSED).enumerate() {
        assert!(ours.abs_diff(theirs) <= 1, "{i}: {ours} is not {theirs}");
    }
    let off = |quality| {
        let mut square = SQUARE;
        jpeg::grey(&mut square, 8, quality);
        let off = square.iter().zip(SQUARE).map(|(a, b)| a.abs_diff(b));
        off.map(u32::from).sum::<u32>()
    };
    assert!(off(35) > off(90) * 2, "{} and {}", off(35), off(90));
}

#[test]
fn compression_keeps_an_even_picture_of_any_size_even() {
    let mut grey = vec![100u8; 21 * 13];
    jpeg::grey(&mut grey, 21, 90);
    assert!(grey.iter().all(|v| v.abs_diff(100) <= 1), "{grey:?}");
    let mut image = Rgba::from_fn(21, 13, |_, _| [200, 120, 60, 255]);
    jpeg::color(&mut image, 90);
    for px in image.data.chunks_exact(4) {
        let near = |i: usize, v: u8| px[i].abs_diff(v) <= 4;
        assert!(near(0, 200) && near(1, 120) && near(2, 60), "{px:?}");
        assert_eq!(px[3], 255);
    }
}

/// The spread of the levels of unlit wall, and the light there as a share of a full pixel.
fn noise(well: f64, read: f64, amplify: f64, daylight: f64) -> (f64, f64) {
    let mut real = faultless();
    real.camera = Camera {
        well,
        read,
        bright: 0.5,
        ..real.camera
    };
    real.amplify = amplify;
    let room = easy(&real, daylight);
    let photo = Film::new(&room, real).grey(&BLACK, 1);
    let middle = mean(&photo, UNLIT);
    let (mut sum, mut n) = (0.0, 0.0);
    for y in 20..160 {
        for x in UNLIT {
            sum += (f64::from(photo.get(x, y)) - middle).powi(2);
            n += 1.0;
        }
    }
    ((sum / n).sqrt(), (middle / 255.0).powi(2))
}

#[test]
fn noise_is_as_strong_as_the_sensor_makes_it_and_grows_in_the_dark() {
    // A level is the root of the light, so a spread in light is divided by twice that root.
    let expected = |well: f64, read: f64, louder: f64, light: f64| {
        let spread = (light * louder / well + (read * louder).powi(2)).sqrt();
        film::MIDDLE_OF_THREE * 255.0 * spread / (2.0 * light.sqrt())
    };
    let mut spreads = Vec::new();
    for (well, read, louder, daylight) in [
        (500.0, 0.0, 1.0, 0.3),
        (4_000.0, 0.0, 8.0, 0.3),
        (4_000.0, 0.01, 1.0, 0.3),
        (4_000.0, 0.01, 1.0, 0.1),
    ] {
        let (spread, light) = noise(well, read, louder, daylight);
        let known = expected(well, read, louder, light);
        assert!(
            (spread / known - 1.0).abs() < 0.12,
            "{spread:.2} levels, not {known:.2}"
        );
        spreads.push(spread);
    }
    assert!(spreads[3] > spreads[2] * 1.2, "{spreads:?}");
}

/// How wide the left side of the easy room's panel is spread in a photo: its variance, in
/// camera pixels squared.
fn side_spread(blur: f64) -> f64 {
    let mut real = faultless();
    real.camera.blur = blur;
    let room = easy(&real, 0.05);
    let photo = Film::new(&room, real).grey(&WHITE, 0);
    let at = room.camera.pixel([-0.85, 1.35, 0.0]).expect("in front");
    let (x, y) = (at.x as u32, at.y as u32);
    // Several rows, so that the rounding to whole levels evens out.
    let light = |x: u32| {
        let rows = y - 6..y + 7;
        rows.map(|y| (f64::from(photo.get(x, y)) / 255.0).powi(2))
            .sum::<f64>()
    };
    let steps: Vec<(f64, f64)> = (x - 9..x + 9)
        .map(|x| (f64::from(x), (light(x) - light(x + 1)).max(0.0)))
        .collect();
    let all: f64 = steps.iter().map(|s| s.1).sum();
    let middle = steps.iter().map(|s| s.0 * s.1).sum::<f64>() / all;
    let spread = steps.iter().map(|s| (s.0 - middle).powi(2) * s.1);
    spread.sum::<f64>() / all
}

#[test]
fn a_soft_lens_spreads_a_side_as_far_as_it_was_asked_to() {
    // Variances add up, so whatever else blurs the side falls out of the difference.
    let more = side_spread(2.0) - side_spread(1.0);
    assert!((more - 3.0).abs() < 0.5, "{more:.2} instead of 2^2 - 1^2");
}

#[test]
fn an_upright_phone_shows_the_same_wall_between_black_bars() {
    let mut real = faultless();
    real.size = (400, 225);
    real.upright = Some(0.4);
    let room = easy(&real, 0.3);
    assert_eq!(room.camera.view(), [120, 0, 160, 225]);
    let photo = Film::new(&room, real).grey(&WHITE, 0);
    for y in 0..225 {
        for x in 0..400 {
            let bar = !(120..280).contains(&x);
            assert_eq!(photo.get(x, y) == 0, bar, "at {x}, {y}");
        }
    }
    // As much of the wall is in sight across as before, at half the pixels.
    let wide = easy(&faultless(), 0.3);
    for place in [[-0.85, 1.35, 0.0], [0.4, 1.2, 0.0]] {
        let there = wide.camera.pixel(place).expect("in front");
        let here = room.camera.pixel(place).expect("in front");
        let moved = Vec2::new(120.0 + there.x / 2.0, 112.5 + (there.y - 90.0) / 2.0);
        assert!(here.distance(moved) < 1e-6, "{here:?} is not {moved:?}");
        assert!(room.seen(here).is_some());
    }
    assert!(room.seen(Vec2::new(60.0, 100.0)).is_none());
}

#[test]
fn glow_reaches_past_a_side_and_leaves_an_even_picture_alone() {
    let picture = |light: fn(usize) -> f32| photo::Plane {
        width: 320,
        data: (0..320 * 96).map(|i| light(i % 320)).collect(),
    };
    let mut even = picture(|_| 0.5);
    film::glow(&mut even, 0.1);
    assert!(even.data.iter().all(|v| (v - 0.5).abs() < 1e-4));
    let mut half = picture(|x| if x < 160 { 1.0 } else { 0.0 });
    film::glow(&mut half, 0.1);
    let row = &half.data[48 * 320..49 * 320];
    // At the side itself half of what glows comes from the bright half.
    assert!((row[160] - 0.05).abs() < 0.01, "{}", row[160]);
    assert!((row[159] - 0.95).abs() < 0.01, "{}", row[159]);
    assert!(row[300].abs() < 1e-4 && (row[20] - 1.0).abs() < 1e-4);
}

#[test]
fn a_bright_wall_lights_the_side_of_a_box_and_never_itself() {
    let room = Room::plain(Sizes::SMALL);
    let whole = Some([[0.0; 2], [1.0; 2]]);
    let bounce = bounce::Bounce::new(&room, &vec![whole; room.faces.len()], 1.0);
    let beam = beam::Beam::new(room.projector.size, &WHITE, 0.0, [0.5; 2]);
    // Paint that gives all light back.
    let light = bounce.light(&beam, &vec![1.0; room.faces.len()]);
    // The faces are the wall, the panel, and the box's front, right, left, top and bottom.
    for y in [0.2f32, 0.5, 0.8] {
        let side = |deep: f32| bounce.at(&light, 4, [deep, y]);
        // A wall that went on for ever would give half its light to what stands square to it.
        assert!((0.15..0.55).contains(&side(0.3)), "{}", side(0.3));
        assert!(side(1.0) < side(0.3), "less further from the wall");
    }
    // With the box gone nothing faces the wall, and it cannot light itself.
    let mut flat = room;
    flat.faces.truncate(2);
    let bounce = bounce::Bounce::new(&flat, &[whole; 2], 1.0);
    let light = bounce.light(&beam, &[1.0; 2]);
    assert!(light.iter().all(|v| v.abs() < 1e-6), "{light:?}");
}

#[test]
fn the_date_is_written_in_the_corner_and_nowhere_else() {
    let mut real = faultless();
    let room = easy(&real, 0.05);
    let bare = Film::new(&room, real).grey(&WHITE, 7);
    real.stamp = true;
    let stamped = Film::new(&room, real).grey(&WHITE, 7);
    let (mut white, mut changed) = (0, 0);
    for y in 0..180 {
        for x in 0..320 {
            let corner = x >= 320 - 119 && y >= 180 - 13;
            if !corner {
                assert_eq!(bare.get(x, y), stamped.get(x, y), "at {x}, {y}");
            } else if bare.get(x, y) != stamped.get(x, y) {
                changed += 1;
                white += u32::from(stamped.get(x, y) == 255);
            }
        }
    }
    assert!(white > 150 && changed > white, "{white} of {changed}");
}

#[test]
fn a_map_is_scored_by_its_own_bands() {
    let room = easy(&faultless(), 0.05);
    let ((cam_w, cam_h), (proj_w, proj_h)) = (Sizes::SMALL.camera, Sizes::SMALL.projector);
    let map = |off: f32, band: u8| {
        let place = |i: u32| {
            let p = Vec2::new(f64::from(i % cam_w) + 0.5, f64::from(i / cam_w) + 0.5);
            let from = room.seen(p).and_then(|hit| room.lit(&hit));
            from.map_or([f32::NAN; 2], |q| [q.x as f32 + off, q.y as f32])
        };
        Correspondence {
            cam_w,
            cam_h,
            proj_w,
            proj_h,
            proj: (0..cam_w * cam_h).map(place).collect(),
            confidence: vec![255; (cam_w * cam_h) as usize],
            band: vec![band; (cam_w * cam_h) as usize],
        }
    };
    let right = Reading::of(&room, &map(0.0, 0));
    assert!(right.lit > 1000 && right.wrong == 0, "{right:?}");
    assert_eq!((right.read, right.fine), (right.lit, right.lit));
    // 7 px off is wrong for a band of 1 and of 8 (half of it and 2 px are allowed), but not for
    // one of 16, which is too wide to be fine.
    for band in [0, 3] {
        let off = Reading::of(&room, &map(7.0, band));
        assert!(off.wrong * 10 > off.readings * 9, "{off:?}");
        assert!(off.fine * 10 < off.read, "{off:?}");
    }
    let coarse = Reading::of(&room, &map(7.0, 4));
    assert_eq!((coarse.wrong, coarse.fine), (0, 0), "{coarse:?}");
}

#[test]
fn paint_is_as_uneven_as_it_was_asked_to_be_and_softly_so() {
    let room = Room::plain(Sizes::SMALL);
    let wall = &room.faces[0];
    let step = 0.001 / 12.0;
    let line = |v: f32| -> Vec<f64> {
        let at = |k: u32| [k as f32 * step, v];
        (0..6000)
            .map(|k| f64::from(grain::at(wall, 0, at(k), 0.04, 9)))
            .collect()
    };
    let lines: Vec<Vec<f64>> = (0..40).map(|j| line(0.2 + j as f32 * 0.013)).collect();
    let all: Vec<f64> = lines.concat();
    let n = all.len() as f64;
    let middle = all.iter().sum::<f64>() / n;
    let spread = (all.iter().map(|v| (v - middle).powi(2)).sum::<f64>() / n).sqrt();
    assert!((middle - 1.0).abs() < 0.004, "{middle}");
    assert!((spread / 0.04 - 1.0).abs() < 0.12, "{spread}");
    // A millimetre further on it has hardly changed.
    for line in &lines {
        assert!(line.windows(2).all(|w| (w[0] - w[1]).abs() < 0.03));
    }
    let bare = grain::at(wall, 0, [0.3, 0.3], 0.0, 9);
    assert!((bare - 1.0).abs() < f32::EPSILON);
}

/// Where the projector draws the rectangle from `lo` to `hi` that stands `out` from the wall.
fn drawn(room: &Room, lo: [f64; 2], hi: [f64; 2], out: f64) -> Vec<Vec2> {
    [
        [lo[0], lo[1]],
        [hi[0], lo[1]],
        [hi[0], hi[1]],
        [lo[0], hi[1]],
    ]
    .iter()
    .filter_map(|p| room.projector.pixel([p[0], p[1], out]))
    .collect()
}

#[test]
fn a_half_hidden_face_is_found_by_its_part_in_sight() {
    let plain = Room::plain(Sizes::SMALL);
    let mut room = Room::new([0.8; 3], plain.projector, plain.camera);
    let paint = [0.3; 3];
    room.put(Thing::Box {
        at: [0.0, 1.0],
        size: [0.8, 0.6, 0.02],
        turn: 0.0,
        paint,
    });
    // It hides the right of the frame, for the camera from 9 cm left of the middle on.
    room.put(Thing::Box {
        at: [0.2, 0.9],
        size: [0.5, 0.8, 0.3],
        turn: 0.0,
        paint,
    });
    let seen = drawn(&room, [-0.4, 1.0], [-0.09, 1.6], 0.02);
    let scanned = Scanned {
        outlines: vec![seen],
        map: tests::no_map(),
    };
    let found = |against| {
        let mut table = Table::default();
        table.add_against(&room, &scanned, against);
        (table.faces_found, table.spare)
    };
    assert_eq!(found(score::Against::Whole), (0, 1));
    assert_eq!(found(score::Against::InSight), (1, 0));
}

#[test]
fn the_first_six_offers_are_counted_beside_all_of_them() {
    let room = Room::plain(Sizes::SMALL);
    let nowhere = drawn(&room, [-0.1, 1.8], [0.1, 1.9], 0.0);
    let panel = drawn(&room, [-0.85, 1.0], [-0.25, 1.7], 0.0);
    let mut outlines = vec![nowhere; 6];
    outlines.push(panel);
    let map = tests::no_map();
    let mut report = Report::default();
    report.add(&room, &Scanned { outlines, map });
    assert_eq!((report.first_found, report.first_extra), (0, 6));
    assert_eq!((report.table.faces_found, report.table.spare), (1, 6));
}

#[test]
fn every_fault_can_be_left_out_and_every_camera_has_a_name() {
    assert!(Preset::ActionCamera.camera(1).without("hair").is_none());
    let mut used = Vec::new();
    for preset in Preset::ALL {
        assert_eq!(Preset::named(preset.name()), Some(preset));
        let camera = preset.camera(3);
        assert_eq!(camera, preset.camera(3));
        assert_ne!(camera, preset.camera(4));
        for (fault, _) in FAULTS {
            let left = camera.without(fault).expect("a fault");
            assert_eq!(left.without(fault), Some(left), "{fault}");
            if left != camera {
                used.push(fault);
            }
        }
    }
    for (fault, _) in FAULTS {
        assert!(used.contains(&fault), "no camera has {fault}");
    }
}

#[test]
fn the_cameras_are_asked_for_the_same_faces_in_the_same_rooms() {
    let projector = Sizes::FULL.projector;
    let room = |preset: Preset| preset.camera(2).room(2, projector).expect("a room");
    let first = room(Preset::GoodWebcam);
    let asked = |room: &Room| {
        score::wanted(room)
            .iter()
            .map(|w| w.face)
            .collect::<Vec<_>>()
    };
    for preset in Preset::ALL {
        let other = room(preset);
        assert_eq!(first.faces, other.faces);
        assert_eq!(first.projector, other.projector);
        // A camera with few pixels may lose a face that is thin, never gain one.
        let (all, some) = (asked(&first), asked(&other));
        assert!(some.iter().all(|f| all.contains(f)), "{some:?} of {all:?}");
        assert!(some.len() + 2 >= all.len(), "{some:?} of {all:?}");
    }
}

#[test]
fn a_real_cameras_photos_are_the_same_every_time_and_make_a_row_and_a_line() {
    let small = |preset: Preset| Real {
        size: Sizes::TINY.camera,
        ..preset.camera(5)
    };
    let camera = small(Preset::GoodWebcam);
    let room = camera.room(5, Sizes::TINY.projector).expect("a room");
    let photo = || Film::new(&room, camera).color(&WHITE, 0);
    assert_eq!(photo(), photo());

    let report = run_real(5, camera, Sizes::TINY.projector);
    let [read, fine, wrong] = report.shares();
    assert!(read > 80.0 && fine > 80.0 && wrong < 10.0, "{report:?}");
    assert_eq!(report.table.rooms, 1);
    let text = report::table("5 to 5", &[(Preset::GoodWebcam, report)]);
    let last = text.lines().last().expect("a line");
    assert!(
        last.starts_with("to compare: rooms 5 to 5; good-webcam "),
        "{text}"
    );
    assert!(last.contains("; all "), "{text}");
}

#[test]
fn sharpening_boosts_edges_and_leaves_flat_pictures_alone() {
    let mut flat = vec![120u8; 8 * 8];
    film::sharpen_u8(&mut flat, 8, 8, 0.5);
    assert!(flat.iter().all(|&v| v == 120));

    let mut step = vec![0u8; 8 * 8];
    for y in 0..8 {
        for x in 0..8 {
            step[y * 8 + x] = if x < 4 { 100 } else { 200 };
        }
    }
    film::sharpen_u8(&mut step, 8, 8, 0.5);
    // Left of edge undershoots, right of edge overshoots.
    assert!(step[4 * 8 + 3] < 100, "{}", step[4 * 8 + 3]);
    assert!(step[4 * 8 + 4] > 200, "{}", step[4 * 8 + 4]);
    // Interior flat pixels stay untouched.
    assert_eq!(step[4 * 8 + 1], 100);
    assert_eq!(step[4 * 8 + 6], 200);
}

#[test]
fn compression_ghost_keeps_still_blocks_and_updates_changed_blocks() {
    // 16x8 grey: left 8x8 changes by 3 (<= threshold 4 -> ghost kept), right 8x8 jumps by 100.
    let prev: Vec<u8> = (0..16 * 8).map(|_| 50).collect();
    let mut cur: Vec<u8> = (0..16 * 8)
        .map(|i| if i % 16 < 8 { 53 } else { 150 })
        .collect();
    film::ghost_grey(&mut cur, &prev, 16, 8, 4);
    assert_eq!(cur[0], 50, "low-change block keeps previous frame ghost");
    assert_eq!(cur[8], 150, "high-change block updates to new frame");

    // Same check for RGBA.
    let prev_rgba: Vec<u8> = (0..16 * 8).flat_map(|_| [40, 40, 40, 255]).collect();
    let mut cur_rgba: Vec<u8> = (0..16 * 8)
        .flat_map(|i| {
            if i % 16 < 8 {
                [42, 42, 42, 255]
            } else {
                [180, 180, 180, 255]
            }
        })
        .collect();
    film::ghost_rgba(&mut cur_rgba, &prev_rgba, 16, 8, 4);
    assert_eq!(cur_rgba[0], 40);
    assert_eq!(cur_rgba[8 * 4], 180);
}

#[test]
fn frozen_frame_repeats_previous_photo_verbatim() {
    let mut real = faultless();
    real.freeze = 1.0;
    let room = easy(&real, 0.05);
    let mut film = Film::new(&room, real);
    let first = film.grey(&WHITE, 0);
    let frozen = film.grey(&BLACK, 1);
    assert_eq!(first.data, frozen.data);
    assert!(real.without("freeze").expect("freeze").freeze.abs() < 1e-12);
}

#[test]
fn sliding_picture_shifts_frame_position_smoothly() {
    let mut real = faultless();
    real.slide = 1.0;
    let room = easy(&real, 0.05);
    let mut film = Film::new(&room, real);
    let zero = film.grey(&WHITE, 0);
    let moved = film.grey(&WHITE, 3);
    assert_ne!(zero.data, moved.data);
    assert!(real.without("slide").expect("slide").slide.abs() < 1e-12);
}

#[test]
fn size_error_and_spill_mm_measure_true_and_shifted_outlines() {
    let room = Room::plain(Sizes::SMALL);
    let truth: Vec<Vec<Vec2>> = score::wanted(&room)
        .iter()
        .map(|w| {
            room.faces[w.face]
                .corners()
                .iter()
                .filter_map(|&c| room.projector.pixel(c))
                .collect()
        })
        .collect();
    let mut exact = Table::default();
    exact.add(
        &room,
        &Scanned {
            outlines: truth.clone(),
            map: tests::no_map(),
        },
    );
    assert!(!exact.size_errors_pct.is_empty());
    assert!(exact.size_errors_pct.iter().all(|&e| e < 0.05));
    assert!(exact.spill_mm.iter().all(|&s| s < 0.5));

    let shifted: Vec<Vec<Vec2>> = truth
        .iter()
        .map(|o| o.iter().map(|&p| p + Vec2::new(6.0, 0.0)).collect())
        .collect();
    let mut off = Table::default();
    off.add(
        &room,
        &Scanned {
            outlines: shifted,
            map: tests::no_map(),
        },
    );
    assert!(
        off.spill_mm.iter().any(|&s| s > 5.0),
        "shifted outline must register spill in mm: {:?}",
        off.spill_mm
    );
}

#[test]
fn baseline_toml_round_trip_and_regression_guard_catches_broken_snap() {
    let base = guard::Baseline {
        rooms: "1 to 12".into(),
        rows: vec![guard::Row {
            name: "good-webcam".into(),
            read_pct: 99.0,
            fine_pct: 95.0,
            wrong_pct: 0.4,
            faces_found: 10,
            faces_total: 12,
            spare: 1,
            corner_mid_px: 0.8,
            corner_p90_px: 1.9,
            within_1px: 80.0,
            within_2px: 92.0,
            within_5px: 98.0,
            size_err_mid_pct: 1.2,
            spill_p90_mm: 4.0,
        }],
    };
    let text = base.to_toml();
    let parsed = guard::Baseline::parse_toml(&text).expect("valid baseline toml");
    assert_eq!(parsed, base);

    let allowance = guard::Allowance::default();
    assert!(guard::compare(&base, &parsed, &allowance).is_ok());

    // Simulate a broken snap: sides move off and corners double.
    let mut broken = base.clone();
    broken.rows[0].within_1px = 65.0;
    broken.rows[0].corner_mid_px = 2.4;
    broken.rows[0].spill_p90_mm = 18.0;
    let cmp = guard::compare(&base, &broken, &allowance);
    assert!(!cmp.is_ok());
    let summary = cmp.to_string();
    assert!(summary.contains("within_1px"), "{summary}");
    assert!(summary.contains("corner_mid_px"), "{summary}");
    assert!(summary.contains("spill_p90_mm"), "{summary}");

    // Bad TOML fails cleanly.
    assert!(guard::Baseline::parse_toml("not valid toml").is_err());
}
