#![allow(unused_qualifications)]
use super::*;

/// Whether two outlines are the same place.
fn same_outline(a: &[Vec2], b: &[Vec2]) -> bool {
    outline::share(a, b) >= 0.8
}

fn quad(x0: f64, y0: f64, x1: f64, y1: f64) -> Suggestion {
    Suggestion {
        kind: SuggestionKind::Quad,
        points: vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
        score: 1.0,
        label: "Flat face".into(),
    }
}

#[test]
fn suggestions_are_named_by_shape_and_place_and_numbered_when_repeated() {
    let mut v = vec![
        quad(10.0, 100.0, 60.0, 400.0),
        quad(20.0, 110.0, 70.0, 410.0),
        quad(700.0, 20.0, 900.0, 80.0),
        quad(380.0, 200.0, 520.0, 300.0),
    ];
    names::give(&mut v, 1000.0, 500.0);
    assert_eq!(v[0].label, "Tall panel, left");
    assert_eq!(v[1].label, "Tall panel, left 2");
    assert_eq!(v[2].label, "Wide panel, top right");
    assert_eq!(v[3].label, "Panel, middle");
}

#[test]
fn from_camera_on_box_room_keeps_clean_non_overlapping_faces() {
    use crate::studio::{photograph, truth, CameraModel, Room};
    let (pw, ph, cw, ch) = (640, 360, 640, 360);
    let room = Room::box_on_wall(pw, ph, cw, ch);
    let cam = CameraModel {
        width: cw,
        height: ch,
        blur: 0.3,
        noise: 0.0,
        ..Default::default()
    };
    let white = Gray::from_fn(pw, ph, |_, _| 255);
    let photo = photograph(&room, &white, &cam);
    let mut proj = Vec::with_capacity((cw * ch) as usize);
    let mut conf = Vec::with_capacity((cw * ch) as usize);
    for y in 0..ch {
        for x in 0..cw {
            if let Some(p) = truth(&room, &cam, x, y) {
                proj.push([p.x as f32, p.y as f32]);
                conf.push(255);
            } else {
                proj.push([f32::NAN; 2]);
                conf.push(0);
            }
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj,
        confidence: conf,
        band: Vec::new(),
    };
    let found = from_camera(&photo, &corr, &FindSettings::default());
    assert!(!found.is_empty());
    for s in &found {
        assert!(s.points.len() <= 12, "too many corners: {}", s.points.len());
    }
    for i in 0..found.len() {
        for j in i + 1..found.len() {
            assert!(
                !same_outline(&found[i].points, &found[j].points),
                "duplicate suggestions {i} and {j}"
            );
        }
    }
    let Some(top_face) = room.faces.last() else {
        panic!("box room missing top face");
    };
    // faces[0] (full wall, >85% frame) and faces[1] (98% occluded behind faces[2..=3],
    // leaving <0.2% fragments) lie outside FindSettings::default() area bounds; both true
    // visible box faces (faces[3] whole quad and faces[2] L-shaped visible face) must match.
    let q2 = &room.faces[2].outline;
    let q3 = &room.faces[3].outline;
    let visible_mid = vec![
        q2[0],
        q2[1],
        q2[2],
        Vec2::new(q3[1].x, q2[2].y),
        q3[1],
        Vec2::new(q2[0].x, q3[0].y),
    ];
    for (name, target) in [
        ("mid box face", visible_mid.as_slice()),
        ("top box face", top_face.outline.as_slice()),
    ] {
        assert!(
            found.iter().any(|s| same_outline(&s.points, target)),
            "missed {name} {target:?} in {:?}",
            found.iter().map(|s| &s.points).collect::<Vec<_>>()
        );
    }
}

const WIDE: u32 = 320;
const HIGH: u32 = 240;

fn boxed(x0: f64, y0: f64, x1: f64, y1: f64) -> [Vec2; 4] {
    [
        Vec2::new(x0, y0),
        Vec2::new(x1, y0),
        Vec2::new(x1, y1),
        Vec2::new(x0, y1),
    ]
}

/// A grained wall with upright things on it, each a box and its brightness, the later in front.
fn wall(things: &[([Vec2; 4], u8)]) -> Rgba {
    Rgba::from_fn(WIDE, HIGH, |x, y| {
        let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        let on = |b: &[Vec2; 4]| p.x > b[0].x && p.x < b[2].x && p.y > b[0].y && p.y < b[2].y;
        let level = things.iter().rev().find(|t| on(&t.0)).map_or(150, |t| t.1);
        let grain = (x.wrapping_mul(7349) ^ y.wrapping_mul(9151)).wrapping_mul(31) / 64 % 9;
        let v = level + grain as u8;
        [v, v, v, 255]
    })
}

/// Readings of a camera that sits where the projector does, `shift` pixels off at each place.
fn readings(shift: impl Fn(u32, u32) -> f32) -> Correspondence {
    let mut proj = Vec::new();
    for y in 0..HIGH {
        for x in 0..WIDE {
            proj.push([x as f32 + 0.5 + shift(x, y), y as f32 + 0.5]);
        }
    }
    Correspondence {
        cam_w: WIDE,
        cam_h: HIGH,
        proj_w: WIDE,
        proj_h: HIGH,
        confidence: vec![255; proj.len()],
        proj,
        band: Vec::new(),
    }
}

fn look(photo: &Rgba, black: Option<&Gray>, map: &Correspondence) -> Found {
    let scene = Scene {
        photo,
        black,
        map,
        reach: None,
    };
    in_scan(&scene, &FindSettings::default())
}

/// The place in the list of the offer that is `outline`.
fn place(found: &Found, outline: &[Vec2]) -> Option<usize> {
    found
        .offers
        .iter()
        .position(|o| super::outline::share(&o.points, outline) > 0.85)
}

#[test]
fn a_door_whose_edges_run_into_others_is_among_the_first() {
    let door = boxed(110.0, 40.0, 200.0, 200.0);
    // A rail and a skirting board run from the door to the sides of the photo, so following the
    // outside of the edges sees one net and not a door.
    let photo = wall(&[
        (boxed(-9.0, 180.0, 400.0, 188.0), 90),
        (boxed(-9.0, 60.0, 400.0, 66.0), 210),
        (door, 60),
        (boxed(125.0, 60.0, 185.0, 110.0), 100),
    ]);
    let found = look(&photo, None, &readings(|_, _| 0.0));
    let at = place(&found, &door);
    assert!(
        at.is_some_and(|i| i < found.first),
        "the door is {at:?} of {} first: {:?}",
        found.first,
        found.offers
    );
    assert!(found.first <= 6 && found.nothing.is_none());
}

#[test]
fn what_the_projector_does_not_light_is_not_offered() {
    let (dark, lit) = (
        boxed(30.0, 60.0, 100.0, 180.0),
        boxed(210.0, 60.0, 290.0, 180.0),
    );
    let photo = wall(&[(dark, 70), (lit, 70)]);
    let white = Gray::from_rgba(&photo);
    // The projector's light starts at the middle of the photo.
    let black = Gray::from_fn(WIDE, HIGH, |x, y| {
        let v = white.get(x, y);
        if x < WIDE / 2 {
            v
        } else {
            v / 5
        }
    });
    let found = look(&photo, Some(&black), &readings(|_, _| 0.0));
    assert!(place(&found, &lit).is_some(), "{:?}", found.offers);
    assert!(place(&found, &dark).is_none(), "{:?}", found.offers);
}

#[test]
fn an_outline_across_two_depths_is_not_one_surface() {
    let thing = boxed(100.0, 60.0, 220.0, 180.0);
    let photo = wall(&[(thing, 70)]);
    let flat = look(&photo, None, &readings(|_, _| 0.0));
    assert!(place(&flat, &thing).is_some(), "{:?}", flat.offers);
    // Its right half stands 40 projector pixels off its left half.
    let map = readings(|x, _| if x < 160 { 0.0 } else { 40.0 });
    let split = look(&photo, None, &map);
    for across in [
        boxed(100.0, 60.0, 260.0, 180.0),
        boxed(100.0, 60.0, 220.0, 180.0),
        boxed(140.0, 60.0, 260.0, 180.0),
    ] {
        assert!(place(&split, &across).is_none(), "{:?}", split.offers);
    }
}

#[test]
fn an_empty_list_says_why() {
    let photo = wall(&[]);
    let plain = Rgba::from_fn(WIDE, HIGH, |_, _| [120, 120, 120, 255]);
    let map = readings(|_, _| 0.0);
    let unread = readings(|_, _| f32::NAN);
    let small = Rgba::new(16, 16);
    for (photo, map, why) in [
        (&small, &map, Nothing::NoPhoto),
        (&photo, &unread, Nothing::NoReadings),
        (&plain, &map, Nothing::NoShapes),
    ] {
        let found = look(photo, None, map);
        assert!(found.offers.is_empty() && found.first == 0);
        assert_eq!(found.nothing, Some(why));
        assert!(why.words().ends_with('.'));
    }
}

#[test]
fn the_same_scan_gives_the_same_list() {
    let photo = wall(&[
        (boxed(30.0, 40.0, 120.0, 200.0), 60),
        (boxed(180.0, 50.0, 280.0, 120.0), 220),
    ]);
    let map = readings(|_, _| 0.0);
    let said = |f: &Found| -> Vec<(String, Vec<Vec2>)> {
        f.offers
            .iter()
            .map(|o| (o.label.clone(), o.points.clone()))
            .collect()
    };
    let (one, two) = (look(&photo, None, &map), look(&photo, None, &map));
    assert!(!one.offers.is_empty());
    assert_eq!(said(&one), said(&two));
}

#[test]
fn shares_of_outlines_are_what_they_have_in_common() {
    let a = boxed(0.0, 0.0, 10.0, 10.0);
    assert!((outline::share(&a, &boxed(5.0, 0.0, 15.0, 10.0)) - 1.0 / 3.0).abs() < 1e-9);
    assert!((outline::share(&a, &a) - 1.0).abs() < 1e-9);
    assert!(outline::share(&a, &boxed(20.0, 0.0, 30.0, 10.0)) <= 0.0);
    // An L has three quarters of its box, whichever way round it is asked.
    let l = [
        Vec2::new(0.0, 0.0),
        Vec2::new(10.0, 0.0),
        Vec2::new(10.0, 5.0),
        Vec2::new(5.0, 5.0),
        Vec2::new(5.0, 10.0),
        Vec2::new(0.0, 10.0),
    ];
    assert!((outline::share(&l, &a) - 0.75).abs() < 1e-9);
    assert!((outline::share(&a, &l) - 0.75).abs() < 1e-9);
    assert!(outline::share(&l, &l) > 0.99);
}

#[test]
fn a_door_is_named_for_its_panels_and_nothing_else_is_guessed() {
    let quad = |b: [Vec2; 4]| Suggestion {
        kind: SuggestionKind::Quad,
        points: b.to_vec(),
        score: 1.0,
        label: String::new(),
    };
    let mut v = vec![
        quad(boxed(100.0, 50.0, 300.0, 450.0)),
        quad(boxed(130.0, 80.0, 270.0, 220.0)),
        quad(boxed(130.0, 260.0, 270.0, 420.0)),
        quad(boxed(700.0, 100.0, 900.0, 250.0)),
        quad(boxed(715.0, 112.0, 885.0, 238.0)),
    ];
    names::give(&mut v, 1000.0, 500.0);
    let said: Vec<&str> = v.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(said[0], "Door, left");
    assert!(said[1].starts_with("Door panel"), "{said:?}");
    assert!(said[2].starts_with("Door panel"), "{said:?}");
    assert!(said[3].starts_with("Panel"), "{said:?}");
    assert!(said[4].starts_with("Panel"), "{said:?}");
}

fn weighed_box(x0: f64, y0: f64, x1: f64, y1: f64, source: Source, backed: bool) -> Weighed {
    let pts = boxed(x0, y0, x1, y1).to_vec();
    Weighed {
        offer: Suggestion {
            kind: SuggestionKind::Quad,
            points: pts.clone(),
            score: 1.0,
            label: "Panel".into(),
        },
        camera: pts,
        source,
        shown: 0.9,
        least: 0.8,
        closed: 0.9,
        backed,
        step: (40.0, 60.0),
        across: 0.0,
        read: 1.0,
        light: (0.9, 0.8),
        on_plane: 1.0,
        placed: 1.0,
        beyond: 0.0,
        lean: (0.0, 0.0),
        border: 0.0,
    }
}

#[test]
fn worth_table_refuses_small_full_frame_border_and_stretch() {
    assert_eq!(
        refuse_stretch(crate::square::SHALLOW + 0.5),
        Some(LeftOutReason::TooSlanted)
    );
    assert_eq!(refuse_stretch(1.2), None);
    assert_eq!(LeftOutReason::TooSmall.words(), "Too small to light");
    assert_eq!(LeftOutReason::TooSlanted.words(), "Too slanted");
    assert_eq!(
        LeftOutReason::WholeFrame.words(),
        "Almost the whole picture"
    );
    assert_eq!(
        LeftOutReason::MostlyEdge.words(),
        "Mostly the edge of the projector's light"
    );

    let map = Correspondence {
        cam_w: 192,
        cam_h: 108,
        proj_w: 1920,
        proj_h: 1080,
        proj: vec![[0.0, 0.0]; 192 * 108],
        confidence: vec![255; 192 * 108],
        band: Vec::new(),
    };
    let mut border = weighed_box(0.0, 100.0, 300.0, 400.0, Source::Lines, true);
    border.border = 0.60;
    let shapes = vec![
        // Too small (< 60 px short side).
        weighed_box(100.0, 100.0, 300.0, 140.0, Source::Lines, true),
        // Almost the whole picture (> 95%).
        weighed_box(10.0, 10.0, 1910.0, 1070.0, Source::Lines, true),
        // Mostly the border of the projector's light (> 50%).
        border,
        // One valid surface.
        weighed_box(200.0, 200.0, 500.0, 500.0, Source::Lines, true),
    ];
    let found = worth::choose(&shapes, &map, &FindSettings::default());
    assert_eq!(found.first, 1);
    assert_eq!(found.offers.len(), 1);
    assert!(found.nothing.is_none());
}

#[test]
fn messy_room_with_twenty_plus_candidates_picks_at_most_ten_in_worth_order() {
    let map = Correspondence {
        cam_w: 192,
        cam_h: 108,
        proj_w: 1920,
        proj_h: 1080,
        proj: vec![[0.0, 0.0]; 192 * 108],
        confidence: vec![255; 192 * 108],
        band: Vec::new(),
    };
    let mut shapes = Vec::new();
    // 14 clean non-overlapping backed surfaces across a 5x3 grid, descending in area.
    for idx in 0..14u32 {
        let col = idx % 5;
        let row = idx / 5;
        let x0 = 40.0 + f64::from(col) * 360.0;
        let y0 = 40.0 + f64::from(row) * 330.0;
        let side = 280.0 - f64::from(idx) * 8.0;
        shapes.push(weighed_box(
            x0,
            y0,
            x0 + side,
            y0 + side,
            Source::Lines,
            true,
        ));
    }
    // Near-duplicate of the first surface (slightly shifted, overlap >= 0.8) with weaker source.
    shapes.push(weighed_box(45.0, 44.0, 320.0, 318.0, Source::Patch, false));
    // 4 slivers (< 60 px shorter side) and 3 dark/border/full-frame clutter candidates.
    for k in 0..4u32 {
        let x = 100.0 + f64::from(k) * 200.0;
        shapes.push(weighed_box(
            x,
            1000.0,
            x + 150.0,
            1030.0,
            Source::Patch,
            false,
        ));
    }
    let mut dark = weighed_box(1500.0, 720.0, 1750.0, 960.0, Source::Patch, false);
    dark.light = (0.05, 0.05);
    shapes.push(dark);
    let mut edge = weighed_box(0.0, 720.0, 260.0, 960.0, Source::Patch, false);
    edge.border = 0.7;
    shapes.push(edge);
    shapes.push(weighed_box(5.0, 5.0, 1915.0, 1075.0, Source::Lines, true));
    assert!(shapes.len() >= 21);

    let found = worth::choose(&shapes, &map, &FindSettings::default());
    assert!(found.first <= WORTH_TABLE.max_chosen && found.first == 10);
    // Extras stay available for "More found (N)".
    assert_eq!(found.offers.len(), 14);
    // Chosen ten are strictly non-overlapping and in descending worth order.
    for pair in found.offers[..found.first].windows(2) {
        assert!(pair[0].score >= pair[1].score);
    }
    for i in 0..found.first {
        for j in (i + 1)..found.first {
            assert!(
                outline::share(&found.offers[i].points, &found.offers[j].points) < 0.8,
                "duplicate leaked into top ten"
            );
        }
    }
}
