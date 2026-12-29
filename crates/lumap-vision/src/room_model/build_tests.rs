//! What the room model keeps, what it calls round, and how flat it says the wall is.

use super::build::{accept_circle_facet, accept_flat_facet, honest_facet_sure};
use super::validate::polygon_intersection_area;
use super::*;
use crate::correspondence::Correspondence;
use crate::facets::PlaneFit;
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

fn identity_plane(flat: f64, share_fitting: f64) -> PlaneFit {
    PlaneFit {
        map: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        error_px: 0.5,
        readings: 100,
        share_fitting,
        flat,
    }
}

fn face_on_plane(id: &str, outline: Vec<Vec2>, seen: f64, plane: PlaneFit) -> CandidateFace {
    let hint = EdgeHint {
        kind: LineKind::Step,
        seen,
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
        sure: 0.8,
        plane_fit: Some(plane),
    }
}

#[test]
fn scan3_nested_curtain_strips_do_not_form_overlapping_stacks() {
    let p = identity_plane(0.85, 0.90);
    // Five overlapping curtain strips each ~93% of the previous one (previously produced a 5-deep
    // Russian-doll stack with 64%-100% overlaps across cousins and siblings).
    let strips = vec![
        face_on_plane("s0", rect(100.0, 100.0, 600.0, 700.0), 0.7, p),
        face_on_plane("s1", rect(110.0, 110.0, 590.0, 690.0), 0.7, p),
        face_on_plane("s2", rect(120.0, 120.0, 580.0, 680.0), 0.7, p),
        face_on_plane("s3", rect(130.0, 130.0, 570.0, 670.0), 0.7, p),
        face_on_plane("s4", rect(140.0, 140.0, 560.0, 660.0), 0.7, p),
    ];
    let model = build_model("scan-3", Some(p), strips);
    assert_eq!(model.validate(), Ok(()));
    assert_eq!(
        model.face.len(),
        1,
        "curtain strips deduped: {:?}",
        model.face
    );
    assert!(model.face[0].parent.is_none());
}

#[test]
fn scan4_duplicate_panel_and_overlapping_curtain_are_deduped_and_cousins_do_not_overlap() {
    let p = identity_plane(0.85, 0.90);
    let wall = face_on_plane("wall", rect(0.0, 0.0, 1000.0, 800.0), 0.9, p);
    // Genuine inset door (25% of wall, depth 1).
    let door = face_on_plane("door", rect(100.0, 100.0, 500.0, 600.0), 0.9, p);
    // 93%-overlapping duplicate of the door panel.
    let dup_door = face_on_plane("dup-door", rect(105.0, 105.0, 490.0, 590.0), 0.9, p);
    // Inset panel on the door (30% of door, depth 2).
    let inset = face_on_plane("inset", rect(150.0, 150.0, 350.0, 450.0), 0.9, p);
    // 3rd-level box inside inset (would exceed depth 2; must not create a 3-deep stack or overlap).
    let too_deep = face_on_plane("too-deep", rect(180.0, 180.0, 280.0, 330.0), 0.9, p);
    // Weakly seen fragment overlapping the door (must not nest inside door).
    let unseen_child = face_on_plane("unseen", rect(260.0, 380.0, 420.0, 560.0), 0.10, p);

    let model = build_model(
        "scan-4",
        Some(p),
        vec![wall, door, dup_door, inset, too_deep, unseen_child],
    );
    assert_eq!(model.validate(), Ok(()));
    let ids: Vec<&str> = model.face.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, vec!["wall", "door", "inset"], "{ids:?}");
    let door_f = model.face.iter().find(|f| f.id == "door").unwrap();
    let inset_f = model.face.iter().find(|f| f.id == "inset").unwrap();
    assert_eq!(door_f.parent.as_deref(), Some("wall"));
    assert_eq!(inset_f.parent.as_deref(), Some("door"));
}

#[test]
fn scan1_low_flatness_blob_is_not_emitted_as_round_lamp_and_sure_is_honest() {
    let weak = identity_plane(0.07, 0.09);
    let outline = rect(100.0, 100.0, 702.0, 702.0);
    let good_hints = vec![
        EdgeHint {
            kind: LineKind::Colour,
            seen: 0.9,
            from: vec!["camera.png".into()],
            behind: None,
        };
        4
    ];
    assert_eq!(
        accept_circle_facet(0.07, Some(&weak), &outline, &good_hints),
        None
    );
    assert_eq!(
        accept_flat_facet(0.07, Some(&weak), &outline, &good_hints),
        None
    );
    let sure = honest_facet_sure(0.07, Some(&weak));
    assert!(sure < 0.20, "must not clamp 0.07 up to 0.50: {sure}");

    // Good flatness + strong plane fit still emits honestly.
    let strong = identity_plane(0.75, 0.85);
    let accepted = accept_circle_facet(0.80, Some(&strong), &outline, &good_hints).unwrap();
    assert!((0.75..=0.85).contains(&accepted), "{accepted}");
}

#[test]
fn scan2_narrow_sliver_and_unseen_edge_fragment_are_rejected() {
    let strong = identity_plane(0.80, 0.85);
    let good_hints = vec![
        EdgeHint {
            kind: LineKind::Step,
            seen: 0.8,
            from: vec!["camera.png".into()],
            behind: None,
        };
        4
    ];
    let sliver = rect(100.0, 100.0, 150.0, 361.0); // 50 x 261 px
    assert_eq!(
        accept_flat_facet(0.85, Some(&strong), &sliver, &good_hints),
        None
    );
    assert_eq!(
        accept_circle_facet(0.85, Some(&strong), &sliver, &good_hints),
        None
    );

    let wide = rect(100.0, 100.0, 300.0, 280.0);
    let unseen_hints = vec![
        EdgeHint {
            kind: LineKind::Step,
            seen: 0.15,
            from: Vec::new(),
            behind: None,
        };
        4
    ];
    assert_eq!(
        accept_flat_facet(0.85, Some(&strong), &wide, &unseen_hints),
        None
    );
    assert_eq!(
        accept_circle_facet(0.85, Some(&strong), &wide, &unseen_hints),
        None
    );

    // Valid face with good size, flatness, plane, and edge support is kept.
    assert!(accept_flat_facet(0.85, Some(&strong), &wide, &good_hints).is_some());
}

#[test]
fn child_plane_inside_wall_is_kept_while_same_size_duplicate_is_dropped() {
    let p_wall = identity_plane(0.90, 0.95);
    let mut p_door = identity_plane(0.90, 0.95);
    p_door.map[2] = 15.0; // Distinct plane standing off the wall.
    let wall = face_on_plane("wall", rect(0.0, 0.0, 1000.0, 800.0), 0.9, p_wall);
    let wall_area = polygon_area(&wall.outline);
    let dup_wall = rect(8.0, 8.0, 990.0, 792.0);
    let child_door = rect(200.0, 150.0, 460.0, 650.0);
    let existing = [wall];
    assert!(build::is_duplicate_candidate(
        &dup_wall,
        polygon_area(&dup_wall),
        Some(&p_wall),
        &existing,
        0.75,
    ));
    // Flush coplanar poster/door inside a wall is kept (never dropped as a wall duplicate).
    assert!(!build::is_duplicate_candidate(
        &child_door,
        polygon_area(&child_door),
        Some(&p_wall),
        &existing,
        0.75,
    ));
    // Standing-off door/box inside a wall is also kept.
    assert!(!build::is_duplicate_candidate(
        &child_door,
        polygon_area(&child_door),
        Some(&p_door),
        &existing,
        0.75,
    ));
    let model = build_model(
        "dup-child",
        Some(p_wall),
        vec![
            face_on_plane("wall", rect(0.0, 0.0, 1000.0, 800.0), 0.9, p_wall),
            face_on_plane("dup", dup_wall, 0.9, p_wall),
            face_on_plane("door", child_door, 0.9, p_door),
        ],
    );
    assert_eq!(model.validate(), Ok(()));
    assert_eq!(
        model.face.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        vec!["wall", "door"]
    );
    assert_eq!(model.face[1].parent.as_deref(), Some("wall"));
    assert!(wall_area > polygon_area(&model.face_polygon(&model.face[1]).unwrap()));
}

#[test]
fn noisy_or_non_solid_polygon_is_not_promoted_to_round_lamp() {
    // 1. Small circle polygon (r = 8 < MIN_CIRCLE_RADIUS_PX = 10) on a bright disc stays "object".
    let tiny_pts: Vec<Vec2> = (0..12)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 12.0;
            Vec2::new(160.0 + 8.0 * a.cos(), 90.0 + 8.0 * a.sin())
        })
        .collect();
    let tiny_disc = |p: Vec2| p.distance(Vec2::new(160.0, 90.0)) <= 8.0;
    let tiny = called(tiny_pts, SuggestionKind::Polygon, &tiny_disc);
    assert_eq!((tiny.kind.as_str(), tiny.curve), ("object", None));

    // 2. Concave star/non-solid polygon with vertices near r = 50 fails solidity and area ratio.
    let star: Vec<Vec2> = (0..12)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 12.0;
            let r = if i % 2 == 0 { 50.0 } else { 15.0 };
            Vec2::new(160.0 + r * a.cos(), 90.0 + r * a.sin())
        })
        .collect();
    let disc = |p: Vec2| p.distance(Vec2::new(160.0, 90.0)) <= 50.0;
    let not_solid = called(star, SuggestionKind::Polygon, &disc);
    assert_eq!((not_solid.kind.as_str(), not_solid.curve), ("object", None));

    // 3. Low-confidence circle suggestion (score = 0.2 < MIN_FACET_FLATNESS) stays "object".
    let photo = Rgba::from_fn(320, 180, |x, y| {
        if Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5).distance(Vec2::new(160.0, 90.0))
            <= 50.0
        {
            [240, 236, 220, 255]
        } else {
            [110, 110, 110, 255]
        }
    });
    let low = Suggestion {
        kind: SuggestionKind::Circle,
        points: on_a_circle(12),
        score: 0.2,
        label: "Noisy".into(),
    };
    let model = from_scan_inputs(
        "scan-low",
        &Rgba::new(0, 0),
        &photo,
        &plain(320, 180),
        None,
        &[low],
        &[],
        "camera.png",
    );
    assert_eq!(model.face.len(), 1);
    assert_eq!(
        (model.face[0].kind.as_str(), model.face[0].curve.clone()),
        ("object", None)
    );
}

#[test]
fn noisy_mixed_sign_ring_is_not_promoted_to_round_lamp() {
    // Alternating bright and dark wedges around a circle produce mixed radial gradient signs
    // (like hallway glare streaks) and must not be classified as a round lamp.
    let pie = |p: Vec2| {
        let d = p - Vec2::new(160.0, 90.0);
        if d.length() > 50.0 {
            return false;
        }
        let sector = (d.y.atan2(d.x).rem_euclid(std::f64::consts::TAU)
            / (std::f64::consts::TAU / 12.0))
            .floor() as u32;
        sector.is_multiple_of(2)
    };
    let photo = Rgba::from_fn(320, 180, |x, y| {
        let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        if p.distance(Vec2::new(160.0, 90.0)) <= 50.0 {
            if pie(p) {
                [240, 236, 220, 255]
            } else {
                [20, 20, 20, 255]
            }
        } else {
            [110, 110, 110, 255]
        }
    });
    let found = Suggestion {
        kind: SuggestionKind::Circle,
        points: on_a_circle(12),
        score: 0.85,
        label: "Glare".into(),
    };
    let model = from_scan_inputs(
        "scan-glare",
        &Rgba::new(0, 0),
        &photo,
        &plain(320, 180),
        None,
        &[found],
        &[],
        "camera.png",
    );
    assert_eq!(model.face.len(), 1);
    assert_eq!(
        (model.face[0].kind.as_str(), model.face[0].curve.clone()),
        ("object", None)
    );
}

#[test]
fn multi_neighbour_noisy_overlap_leaves_no_residual_overlap() {
    let model = build_model(
        "scan-noisy",
        None,
        vec![
            face("left", rect(0.0, 0.0, 120.0, 200.0)),
            face("right", rect(116.0, 0.0, 240.0, 200.0)),
            face("mid", rect(110.0, 20.0, 132.0, 180.0)),
            face(
                "degenerate",
                vec![
                    Vec2::new(f64::NAN, 0.0),
                    Vec2::new(10.0, 0.0),
                    Vec2::new(0.0, 10.0),
                ],
            ),
        ],
    );
    assert_eq!(model.validate(), Ok(()));
    for i in 0..model.face.len() {
        for j in (i + 1)..model.face.len() {
            let a = model.face_polygon(&model.face[i]).unwrap();
            let b = model.face_polygon(&model.face[j]).unwrap();
            assert!(
                polygon_intersection_area(&a, &b) <= validate::OVERLAP_PX2,
                "residual overlap between {} and {}",
                model.face[i].id,
                model.face[j].id
            );
        }
    }
}

#[test]
fn circle_and_flat_facet_gates_reject_borderline_and_non_finite_planes() {
    let outline = rect(80.0, 80.0, 160.0, 145.0); // 80 x 65 px legitimate small frame
    let seen_hints = vec![
        EdgeHint {
            kind: LineKind::Step,
            seen: 0.85,
            from: vec!["camera.png".into()],
            behind: None,
        };
        4
    ];
    let zero_hints = vec![
        EdgeHint {
            kind: LineKind::Step,
            seen: 0.0,
            from: Vec::new(),
            behind: None,
        };
        4
    ];

    // Exact circle gate boundaries: flatness >= 0.60, plane flat >= 0.30, share >= 0.45.
    assert_eq!(
        accept_circle_facet(
            0.59,
            Some(&identity_plane(0.80, 0.80)),
            &outline,
            &seen_hints
        ),
        None
    );
    assert_eq!(
        accept_circle_facet(
            0.60,
            Some(&identity_plane(0.29, 0.80)),
            &outline,
            &seen_hints
        ),
        None
    );
    assert_eq!(
        accept_circle_facet(
            0.60,
            Some(&identity_plane(0.80, 0.44)),
            &outline,
            &seen_hints
        ),
        None
    );
    assert_eq!(
        accept_circle_facet(
            0.60,
            Some(&identity_plane(0.80, 0.80)),
            &outline,
            &zero_hints
        ),
        None
    );
    let edge_ok = accept_circle_facet(
        0.60,
        Some(&identity_plane(0.30, 0.45)),
        &outline,
        &seen_hints,
    );
    assert!(edge_ok.is_some(), "boundary circle must pass");
    assert!(
        accept_flat_facet(
            0.60,
            Some(&identity_plane(0.30, 0.45)),
            &outline,
            &seen_hints
        )
        .is_some(),
        "small 80x65 frame must pass"
    );

    // Non-finite plane metrics are rejected and never poison sure with NaN.
    for bad in [
        identity_plane(f64::NAN, 0.80),
        identity_plane(0.80, f64::INFINITY),
    ] {
        assert_eq!(
            accept_circle_facet(0.85, Some(&bad), &outline, &seen_hints),
            None
        );
        assert_eq!(
            accept_flat_facet(0.85, Some(&bad), &outline, &seen_hints),
            None
        );
        let sure = honest_facet_sure(0.85, Some(&bad));
        assert!(sure.is_finite() && (0.0..=0.95).contains(&sure), "{sure}");
    }
}

#[test]
fn legitimate_small_lamp_and_frame_survive_from_scan_inputs() {
    // Small lamp (r = 32 px, 64 px diameter) survives end-to-end as a round lamp.
    let small_lamp_pts: Vec<Vec2> = (0..12)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 12.0;
            Vec2::new(160.0 + 32.0 * a.cos(), 90.0 + 32.0 * a.sin())
        })
        .collect();
    let small_disc = |p: Vec2| p.distance(Vec2::new(160.0, 90.0)) <= 32.0;
    let lamp = called(small_lamp_pts, SuggestionKind::Circle, &small_disc);
    assert_eq!(lamp.kind, "lamp");
    assert_eq!(lamp.curve.map(|c| c.kind), Some("circle".to_string()));

    // Small frame (80 x 65 px) survives end-to-end as a panel.
    let outline = rect(80.0, 80.0, 160.0, 145.0);
    let frame_photo = Rgba::from_fn(320, 180, |x, y| {
        if (80..160).contains(&x) && (80..145).contains(&y) {
            [230, 224, 210, 255]
        } else {
            [90, 90, 90, 255]
        }
    });
    let frame_suggestion = Suggestion {
        kind: SuggestionKind::Quad,
        points: outline,
        score: 0.85,
        label: "Frame".into(),
    };
    let model = from_scan_inputs(
        "scan-small-frame",
        &Rgba::new(0, 0),
        &frame_photo,
        &plain(320, 180),
        None,
        &[frame_suggestion],
        &[],
        "camera.png",
    );
    assert_eq!(model.face.len(), 1);
    assert_eq!(model.face[0].kind, "panel");
}

#[test]
fn noisy_specks_and_unsupported_slivers_produce_zero_phantom_faces() {
    let weak = |seen: f64, n: usize| {
        vec![
            EdgeHint {
                kind: LineKind::Step,
                seen,
                from: vec!["camera.png".into()],
                behind: None,
            };
            n
        ]
    };
    let make = |id: &str, outline: Vec<Vec2>, seen: f64| CandidateFace {
        id: Some(id.into()),
        edge_hints: weak(seen, outline.len()),
        outline,
        curve: None,
        kind: "panel".into(),
        name: id.into(),
        name_from: "bench".into(),
        size: None,
        sure: 0.7,
        plane_fit: None,
    };
    let noise_only = build_model(
        "scan-specks",
        None,
        vec![
            make("speck-5", rect(10.0, 10.0, 15.0, 15.0), 0.9),
            make("speck-7", rect(30.0, 30.0, 37.0, 37.0), 0.9),
            make("sliver-6", rect(80.0, 20.0, 86.0, 240.0), 0.10),
            make("sliver-8", rect(120.0, 20.0, 128.0, 200.0), 0.20),
        ],
    );
    assert_eq!(noise_only.validate(), Ok(()));
    assert!(
        noise_only.face.is_empty(),
        "expected zero phantom faces, got {:?}",
        noise_only.face
    );

    // A thin strip backed by strong continuous edge support survives.
    let kept = build_model(
        "scan-strip",
        None,
        vec![make("strip", rect(120.0, 20.0, 128.0, 240.0), 0.90)],
    );
    assert_eq!(kept.validate(), Ok(()));
    assert_eq!(kept.face.len(), 1);
    assert_eq!(kept.face[0].id, "strip");
}

#[test]
fn slanted_edges_snap_shared_line_to_stronger_measurement_without_shifting_clean_rooms() {
    let p = identity_plane(0.92, 0.95);
    // Two slanted faces sharing a tilted TV/curtain seam (~22 deg off vertical):
    // left_face is slightly wider so it runs first with weaker support (-0.9 px gap along x),
    // and right_face runs second with crisp support on the exact seam.
    let seam_top = Vec2::new(220.0, 60.0);
    let seam_bot = Vec2::new(300.0, 260.0);
    let shift = Vec2::new(-0.9, 0.0);
    let left_face = face_on_plane(
        "tv-left",
        vec![
            Vec2::new(0.0, 60.0),
            seam_top + shift,
            seam_bot + shift,
            Vec2::new(80.0, 260.0),
        ],
        0.40,
        p,
    );
    let right_face = face_on_plane(
        "curtain-right",
        vec![
            seam_top,
            Vec2::new(420.0, 60.0),
            Vec2::new(500.0, 260.0),
            seam_bot,
        ],
        0.95,
        p,
    );
    let model = build_model("scan-slant", Some(p), vec![left_face, right_face]);
    assert_eq!(model.validate(), Ok(()));
    assert_eq!(model.face.len(), 2);
    let f0 = &model.face[0];
    let f1 = &model.face[1];
    assert_eq!(f0.id, "tv-left");
    assert_eq!(f1.id, "curtain-right");
    let seam_mid = seam_top.lerp(seam_bot, 0.5);
    let Some(shared) = f0
        .line_loop
        .iter()
        .filter(|id| f1.line_loop.contains(id))
        .filter_map(|id| model.line(id))
        .min_by(|a, b| {
            a.signed_distance(seam_mid)
                .abs()
                .total_cmp(&b.signed_distance(seam_mid).abs())
        })
    else {
        panic!("slanted faces must share a deduplicated line");
    };
    assert!(shared.signed_distance(seam_top).abs() < 1e-6);
    assert!(shared.signed_distance(seam_bot).abs() < 1e-6);
    assert!((shared.seen - 0.95).abs() < 1e-6);

    // Clean synthetic room keeps exact corner positions with zero drift.
    let clean_wall = rect(0.0, 0.0, 800.0, 600.0);
    let clean_door = rect(120.0, 80.0, 340.0, 520.0);
    let clean = build_model(
        "scan-clean",
        Some(p),
        vec![
            face_on_plane("wall", clean_wall.clone(), 1.0, p),
            face_on_plane("door", clean_door.clone(), 1.0, p),
        ],
    );
    assert_eq!(clean.validate(), Ok(()));
    let wall_poly = clean.face_polygon(&clean.face[0]).unwrap();
    assert_eq!(wall_poly.len(), 4);
    for got in &wall_poly {
        assert!(
            clean_wall.iter().any(|w| got.distance(*w) < 1e-6),
            "{got:?}"
        );
    }
    let door_poly = clean.face_polygon(&clean.face[1]).unwrap();
    assert_eq!(door_poly.len(), 4);
    for got in &door_poly {
        assert!(
            clean_door.iter().any(|w| got.distance(*w) < 1e-6),
            "{got:?}"
        );
    }
}
