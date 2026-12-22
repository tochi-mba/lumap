#![allow(clippy::expect_used, clippy::print_stdout)]

use super::*;
use crate::correspondence::Correspondence;
use crate::Gray;

fn white() -> Gray {
    let (w, h) = Sizes::SMALL.projector;
    Gray::from_fn(w, h, |_, _| 255)
}

/// The outlines of the faces a scan of `room` should find, as the projector would draw them.
fn true_outlines(room: &Room) -> Vec<Vec<Vec2>> {
    score::wanted(room)
        .iter()
        .map(|w| {
            let corners = room.faces[w.face].corners();
            corners
                .iter()
                .filter_map(|&c| room.projector.pixel(c))
                .collect()
        })
        .collect()
}

/// A map with no readings, for scoring outlines alone.
fn no_map() -> Correspondence {
    let ((cam_w, cam_h), (proj_w, proj_h)) = (Sizes::SMALL.camera, Sizes::SMALL.projector);
    let n = (cam_w * cam_h) as usize;
    Correspondence {
        cam_w,
        cam_h,
        proj_w,
        proj_h,
        proj: vec![[f32::NAN; 2]; n],
        confidence: vec![0; n],
        band: Vec::new(),
    }
}

fn scored(room: &Room, outlines: Vec<Vec<Vec2>>) -> Table {
    let shoot = Shoot::new(room, Camera::PERFECT);
    let mut table = Table::default();
    let map = no_map();
    table.add(room, &shoot, &Scanned { outlines, map });
    table
}

#[test]
fn a_place_in_a_picture_and_the_ray_through_it_agree() {
    let room = Room::plain(Sizes::SMALL);
    for eye in [room.projector, room.camera] {
        for (x, y) in [(3.0, 4.0), (100.5, 90.0), (300.0, 170.0)] {
            let p = Vec2::new(x, y);
            let hit = room
                .hit(eye.at, eye.ray(p))
                .expect("the wall is behind everything");
            let back = eye.pixel(hit.at).expect("it is in front of the eye");
            assert!(back.distance(p) < 1e-6, "{p:?} came back as {back:?}");
        }
    }
}

#[test]
fn the_photo_shows_each_true_side_where_the_truth_says_it_is() {
    let room = Room::plain(Sizes::SMALL);
    let shoot = Shoot::new(&room, Camera::PERFECT);
    let photo = shoot.grey(&white(), 0);
    let wanted = score::wanted(&room);
    let mut sides = 0;
    for want in &wanted {
        // Behind the box's top is its shadow, as dark as a thing: the wall begins further up.
        let plain = |s: &&score::Side| s.kind == Kind::Color || s.from != 2;
        for side in want.sides.iter().filter(plain) {
            // Across the side, find where the brightness is half way between its two ends.
            let run = side.places[16] - side.places[0];
            let out = Vec2::new(run.y, -run.x).scale(1.0 / run.length());
            let mut sum = 0.0;
            for p in &side.places {
                let at = |d: f64| {
                    let q = *p + out.scale(d);
                    let v = photo.sample(q.x, q.y) / 255.0;
                    v * v
                };
                let half = f64::midpoint(at(-3.0), at(3.0));
                let rising = at(3.0) > at(-3.0);
                let cross = (-300..300)
                    .map(|k| f64::from(k) / 100.0)
                    .find(|&d| (at(d) > half) == rising)
                    .expect("the side shows in the photo");
                sum += cross;
            }
            let off = sum / side.places.len() as f64;
            assert!(
                off.abs() < 0.2,
                "{:?} of face {} is {off:.2} px off",
                side,
                want.face
            );
            sides += 1;
        }
    }
    assert_eq!(sides, 7, "{wanted:?}");
}

#[test]
fn a_box_shades_the_wall_behind_it_and_a_painted_panel_does_not() {
    let room = Room::plain(Sizes::SMALL);
    let (mut shaded, mut by_panel) = (0, 0);
    for y in 0..180 {
        for x in 0..320 {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let Some(hit) = room.seen(p) else { continue };
            let from = room.projector.pixel(hit.at);
            let in_picture = from.is_some_and(|q| room.projector.holds(q, 0.0));
            if hit.face == 0 && in_picture && room.lit(&hit).is_none() {
                shaded += 1;
                by_panel += u32::from(hit.at[0] < -0.2);
            }
        }
    }
    assert!(shaded > 50, "{shaded} camera pixels in the box's shadow");
    assert_eq!(by_panel, 0);
}

#[test]
fn every_photo_has_noise_of_its_own_and_the_same_number_draws_the_same_photo() {
    let (room, camera) = Room::random(3, Sizes::SMALL).expect("a possible room");
    let shoot = Shoot::new(&room, camera);
    let [one, two] = [1, 2].map(|n| shoot.grey(&white(), n));
    let differ = one
        .data
        .iter()
        .zip(&two.data)
        .filter(|(a, b)| a != b)
        .count();
    assert!(differ * 4 > one.data.len(), "only {differ} pixels differ");
    let (again, same) = Room::random(3, Sizes::SMALL).expect("a possible room");
    assert_eq!((&room, camera), (&again, same));
    assert_eq!(one, Shoot::new(&again, same).grey(&white(), 1));
    assert_ne!(
        Room::random(4, Sizes::SMALL).expect("a possible room").0,
        room
    );
}

/// If this fails on one system only, something the drawing uses rounds differently there. If it
/// fails everywhere, the drawing changed: pin the new number, and the tables of before and after
/// are no longer of the same photos.
#[test]
fn every_system_draws_the_same_photo() {
    let sizes = Sizes::TINY;
    let (room, camera) = Room::random(3, sizes).expect("a possible room");
    let white = Gray::from_fn(sizes.projector.0, sizes.projector.1, |_, _| 255);
    let photo = Shoot::new(&room, camera).grey(&white, 1);
    let mark = photo
        .data
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |mark, &v| {
            (mark ^ u64::from(v)).wrapping_mul(0x0100_0000_01b3)
        });
    assert_eq!(mark, 0xba35_4309_f0f4_2e83, "{mark:#x}");
}

#[test]
fn the_true_outlines_score_full_marks_and_moved_ones_score_how_far_they_moved() {
    let room = Room::plain(Sizes::SMALL);
    let truth = true_outlines(&room);
    let table = scored(&room, truth.clone());
    assert_eq!(table.faces_found, table.faces);
    assert!((table.within(0.01, None) - 100.0).abs() < 1e-9, "{table}");
    assert_eq!((table.spare, table.false_sides), (0, 0));
    assert!(table.corners.iter().all(|c| *c < 0.01));

    // 4 projector pixels to the right is about 2 camera pixels here: the upright sides are that
    // far off, the level ones are not.
    let moved = truth
        .iter()
        .map(|o| o.iter().map(|&p| p + Vec2::new(4.0, 0.0)).collect())
        .collect();
    let table = scored(&room, moved);
    assert!(table.within(1.0, None) < 60.0, "{table}");
    assert!(table.within(5.0, None) > 99.0, "{table}");

    let nowhere = [(200.0, 20.0), (240.0, 20.0), (240.0, 45.0), (200.0, 45.0)]
        .map(|(x, y)| Vec2::new(x, y))
        .to_vec();
    let table = scored(&room, vec![nowhere]);
    assert_eq!(
        (table.faces_found, table.spare, table.false_sides),
        (0, 1, 4)
    );
    assert!(table.within(5.0, None).abs() < 1e-9);
}

fn scan_plain(camera: Camera) -> Table {
    let room = Room::plain(Sizes::TINY);
    let shoot = Shoot::new(&room, camera);
    let mut table = Table::default();
    table.add(&room, &shoot, &scan(&shoot));
    println!("{table}");
    table
}

// The floors below are for the easy room, measured on 2026-12-21: the panel's sides were within
// 0.4 px with either camera, so a finder or a map that is worse by two pixels fails here.
#[test]
fn a_camera_without_faults_finds_the_sides_within_a_pixel() {
    let table = scan_plain(Camera::PERFECT);
    assert_eq!(table.faces_found, 2, "{table}");
    assert!(table.within(1.0, Some(Kind::Color)) > 99.0, "{table}");
}

#[test]
fn a_phone_camera_still_finds_a_dark_panel_on_a_white_wall() {
    let (_, camera) = Room::random(3, Sizes::TINY).expect("a possible room");
    let table = scan_plain(camera);
    assert!(table.within(2.0, Some(Kind::Color)) > 99.0, "{table}");
}

#[test]
fn a_random_room_makes_a_table_worth_reading() {
    let mut table = Table::default();
    table.join(run([5], Sizes::TINY, false));
    println!("{table}");
    assert_eq!((table.rooms, table.impossible), (1, 0));
    assert!(table.sides.len() >= 8 && table.outlines > 0, "{table}");
    assert!(table.read * 10 > table.lit * 9, "{table}");
    assert!(table.misread * 5 < table.read, "{table}");
}

/// Scans [`Room::cupboard`]: how many camera pixels see its right side in the projector's light,
/// how many of them the scan read, and how many of those over 8 projector pixels off.
fn read_the_side(gloss: f64) -> (u32, u32, u32) {
    let room = Room::cupboard(Sizes::TINY, gloss);
    let map = scan(&Shoot::new(&room, Camera::PERFECT)).map;
    let (w, h) = room.camera.size;
    let (mut lit, mut read, mut wrong) = (0, 0, 0);
    for y in 0..h {
        for x in 0..w {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let side = room
                .seen(p)
                .filter(|hit| room.faces[hit.face].normal[0] > 0.5);
            let Some(truth) = side.and_then(|hit| room.lit(&hit)) else {
                continue;
            };
            lit += 1;
            if let Some(got) = map.get(x, y) {
                read += 1;
                wrong += u32::from(got.distance(truth) > 8.0);
            }
        }
    }
    println!("gloss {gloss}: {lit} lit, {read} read, {wrong} wrong");
    (lit, read, wrong)
}

/// A fault of today's scan, kept in sight: a glossy side mirrors the stripes on the wall beside
/// it, sharp enough to pass for direct light, and is read as if it lay where the mirrored light
/// fell. The decision on what should catch it is in `docs/plans/one-scan.md` ("A sharp
/// reflection"). When it is caught, turn the last assertion round: few wrong readings are left. A
/// check that only marks them unsure leaves them in the map: count the unmarked ones then.
#[test]
fn a_glossy_side_is_read_where_its_reflection_lies_and_a_matt_one_is_not() {
    let (lit, read, wrong) = read_the_side(0.0);
    assert!(lit > 400, "only {lit} pixels see the side");
    assert!(read * 20 >= lit * 19, "{read} of {lit} read on a matt side");
    assert!(wrong * 50 <= read, "{wrong} of {read} wrong on a matt side");

    let (_, read, wrong) = read_the_side(0.35);
    assert!(read > 100, "only {read} read on the glossy side");
    assert!(
        wrong * 4 >= read,
        "only {wrong} of {read} wrong: if the fault is mended, turn this assertion round"
    );
}
