//! What the room model keeps, what it calls round, and how flat it says the wall is.

use super::validate::polygon_intersection_area;
use super::*;
use crate::correspondence::Correspondence;
use crate::features::polygon_area;
use crate::find::{Suggestion, SuggestionKind};
use crate::{screen, Rgba};
use lumap_core::geom::Vec2;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec2> {
    vec![
        Vec2::new(x0, y0),
        Vec2::new(x1, y0),
        Vec2::new(x1, y1),
        Vec2::new(x0, y1),
    ]
}

fn face(id: &str, outline: Vec<Vec2>) -> CandidateFace {
    let hint = EdgeHint {
        kind: LineKind::Step,
        seen: 1.0,
        from: vec!["camera.png".into()],
        behind: None,
    };
    CandidateFace {
        id: Some(id.into()),
        edge_hints: vec![hint; outline.len()],
        outline,
        curve: None,
        kind: "panel".into(),
        name: id.into(),
        name_from: "bench".into(),
        size: None,
        sure: 0.9,
        plane_fit: None,
    }
}

/// The outlines the model ends up with, after checking that it holds together.
fn outlines(faces: Vec<CandidateFace>) -> Vec<(String, Vec<Vec2>)> {
    let model = build_model("scan-1", None, faces);
    assert_eq!(model.validate(), Ok(()));
    model
        .face
        .iter()
        .map(|f| (f.id.clone(), model.face_polygon(f).unwrap()))
        .collect()
}

#[test]
fn two_things_that_touch_are_both_kept_and_no_longer_overlap() {
    // Each pair lies a few pixels over the other, as two outlines found apart always do.
    for (what, one, two) in [
        (
            "a shelf and the wall under it",
            rect(100.0, 137.0, 400.0, 300.0),
            rect(100.0, 100.0, 400.0, 141.0),
        ),
        (
            "a door and the side of its frame",
            rect(100.0, 40.0, 220.0, 340.0),
            rect(217.0, 40.0, 240.0, 340.0),
        ),
        (
            "a neighbour that leans a little",
            rect(100.0, 100.0, 300.0, 260.0),
            vec![
                Vec2::new(296.0, 100.0),
                Vec2::new(380.0, 100.0),
                Vec2::new(380.0, 250.0),
                Vec2::new(301.0, 250.0),
            ],
        ),
    ] {
        let whole = polygon_area(&two);
        let kept = outlines(vec![face("one", one.clone()), face("two", two)]);
        assert_eq!(kept.len(), 2, "{what}: {kept:?}");
        let (big, small) = (&kept[0].1, &kept[1].1);
        assert!(
            polygon_intersection_area(big, small) < 1.0,
            "{what}: {kept:?}"
        );
        // The big one is as it was found, and the small one lost no more than the overlap's strip.
        assert!((polygon_area(big) - polygon_area(&one)).abs() < 1.0);
        assert!(polygon_area(small) > 0.8 * whole, "{what}: {kept:?}");
        assert_eq!(small.len(), 4, "{what} keeps its shape: {kept:?}");
    }
}

#[test]
fn a_thing_in_the_bend_of_an_l_moves_off_both_arms() {
    let bend = vec![
        Vec2::new(100.0, 40.0),
        Vec2::new(180.0, 40.0),
        Vec2::new(180.0, 260.0),
        Vec2::new(420.0, 260.0),
        Vec2::new(420.0, 340.0),
        Vec2::new(100.0, 340.0),
    ];
    let inner = rect(177.0, 150.0, 300.0, 264.0);
    let kept = outlines(vec![face("l", bend.clone()), face("box", inner)]);
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(
        polygon_intersection_area(&kept[0].1, &kept[1].1) < 1.0,
        "{kept:?}"
    );
    assert!(
        (polygon_area(&kept[1].1) - 120.0 * 110.0).abs() < 2.0,
        "{kept:?}"
    );
}

#[test]
fn one_thing_found_twice_is_still_kept_once() {
    let kept = outlines(vec![
        face("one", rect(100.0, 100.0, 300.0, 200.0)),
        face("two", rect(103.0, 98.0, 302.0, 199.0)),
        face("half over it", rect(200.0, 100.0, 390.0, 200.0)),
    ]);
    assert_eq!(kept.len(), 1, "{kept:?}");
}

/// A camera and a projector that see the same picture, one pixel to one.
fn plain(w: u32, h: u32) -> Correspondence {
    Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: (0..h)
            .flat_map(|y| (0..w).map(move |x| [x as f32 + 0.5, y as f32 + 0.5]))
            .collect(),
        confidence: vec![255; (w * h) as usize],
        band: Vec::new(),
    }
}

fn on_a_circle(corners: u32) -> Vec<Vec2> {
    (0..corners)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(corners);
            Vec2::new(160.0 + 50.0 * a.cos(), 90.0 + 50.0 * a.sin())
        })
        .collect()
}

/// What the model calls `outline`, when the photo shows pale inside `drawn` on a grey wall.
fn called(outline: Vec<Vec2>, kind: SuggestionKind, drawn: &dyn Fn(Vec2) -> bool) -> RoomFace {
    let photo = Rgba::from_fn(320, 180, |x, y| {
        if drawn(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)) {
            [240, 236, 220, 255]
        } else {
            [110, 110, 110, 255]
        }
    });
    let found = Suggestion {
        kind,
        points: outline,
        score: 0.8,
        label: "Round".into(),
    };
    // The camera's photo is left out, so nothing but the one suggestion is in the model.
    let model = from_scan_inputs(
        "scan-1",
        &Rgba::new(0, 0),
        &photo,
        &plain(320, 180),
        None,
        &[found],
        &[],
        "camera.png",
    );
    assert_eq!(model.face.len(), 1, "{:?}", model.face);
    model.face[0].clone()
}

#[test]
fn only_a_round_edge_in_the_photo_makes_a_lamp() {
    let disc = |p: Vec2| p.distance(Vec2::new(160.0, 90.0)) <= 50.0;
    for kind in [SuggestionKind::Circle, SuggestionKind::Polygon] {
        let lamp = called(on_a_circle(12), kind, &disc);
        assert_eq!(lamp.kind, "lamp", "{kind:?}");
        assert_eq!(lamp.curve.unwrap().kind, "circle");
        // The same corners where the photo shows no edge at all.
        let nothing = called(on_a_circle(12), kind, &|_| false);
        assert_eq!((nothing.kind.as_str(), nothing.curve), ("object", None));
    }
    // A six-sided box: its corners lie on a circle, its sides do not.
    let six = on_a_circle(6);
    let sides = six.clone();
    let hexagon = move |p: Vec2| crate::features::point_in_polygon(p, &sides);
    let found = called(six, SuggestionKind::Polygon, &hexagon);
    assert_eq!((found.kind.as_str(), found.curve), ("object", None));
}

#[test]
fn a_flat_wall_in_a_full_room_is_told_by_its_own_area() {
    // The wall fills the left 60 % of the view; another face stands 30 pixels off it.
    let mut corr = plain(320, 180);
    for (i, p) in corr.proj.iter_mut().enumerate() {
        if i % 320 >= 192 {
            p[0] -= 30.0;
        }
    }
    let wall = screen::wall(&corr).unwrap();
    let model = from_scan_inputs(
        "scan-1",
        &Rgba::new(0, 0),
        &Rgba::new(0, 0),
        &corr,
        Some(&wall),
        &[],
        &[],
        "camera.png",
    );
    let plane = &model.plane[0];
    assert!(plane.share_fitting > 0.95, "{plane:?}");
    assert!(plane.flat > 0.9, "{plane:?}");
}
