//! Tests for the shared creature mind, multi-projector seam rendering, road graph planning,
//! cover masks, soft light pools, lamp pins, and refusal messaging.

use super::*;
use crate::room::Runtime;
use lumap_core::geom::Vec2;
use lumap_core::pet::PetLook;
use lumap_core::project::{demo_project, BlendMode, Crop, Fit, Pin, Source};
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::software;
use lumap_render::Scene;
use lumap_sources::{SourceSet, StaticSource};
use lumap_vision::room_fields::Field;
use std::time::Duration;

fn two_projector_project() -> (Project, ProjectorSpan, ProjectorSpan) {
    let mut project = demo_project();
    let template_out = project.outputs[0].clone();
    let left_out = lumap_core::project::Output {
        id: "left".into(),
        width: 160,
        height: 90,
        enabled: true,
        blend: lumap_core::blend::EdgeBlend::none(),
        ..template_out.clone()
    };
    let right_out = lumap_core::project::Output {
        id: "right".into(),
        width: 160,
        height: 90,
        enabled: true,
        blend: lumap_core::blend::EdgeBlend::none(),
        ..template_out
    };
    project.outputs = vec![left_out, right_out];
    project.sources = vec![Source {
        id: "long-one".into(),
        kind: SourceKind::Pet(PetConfig {
            look: Some(PetLook {
                name: "The Long One".into(),
                ..PetLook::default()
            }),
            ..PetConfig::default()
        }),
    }];
    project.surfaces = vec![
        Surface {
            id: "shelf".into(),
            output: "left".into(),
            source: "long-one".into(),
            z: 0,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            fit: Fit::default(),
            warp: WarpKind::Quad(Quad::full_frame()),
            masks: Vec::new(),
            locked: false,
            pins: Vec::new(),
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        },
        Surface {
            id: "right-wall".into(),
            output: "right".into(),
            source: "long-one".into(),
            z: 0,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            fit: Fit::default(),
            warp: WarpKind::Quad(Quad::full_frame()),
            masks: Vec::new(),
            locked: false,
            pins: Vec::new(),
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        },
    ];
    let left_span = ProjectorSpan {
        projector: "left".into(),
        origin_x: 0.0,
        origin_y: 0.0,
        width: 160.0,
        height: 90.0,
    };
    let right_span = ProjectorSpan {
        projector: "right".into(),
        origin_x: 160.0,
        origin_y: 0.0,
        width: 160.0,
        height: 90.0,
    };
    (project, left_span, right_span)
}

fn lit_pixels(img: &lumap_render::RgbaImage) -> usize {
    img.pixels()
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count()
}

fn render_pair(
    project: &Project,
    left_span: &ProjectorSpan,
    right_span: &ProjectorSpan,
    room_xy: [f64; 2],
    radius: f64,
) -> (lumap_render::RgbaImage, lumap_render::RgbaImage) {
    let left_frame = Arc::new(render_dot_for_projector(
        left_span,
        room_xy,
        radius,
        [255, 180, 90, 255],
    ));
    let right_frame = Arc::new(render_dot_for_projector(
        right_span,
        room_xy,
        radius,
        [255, 180, 90, 255],
    ));
    let mut left_sources = SourceSet::new();
    left_sources.insert("long-one".into(), Box::new(StaticSource(left_frame)));
    left_sources.poll();
    let mut right_sources = SourceSet::new();
    right_sources.insert("long-one".into(), Box::new(StaticSource(right_frame)));
    right_sources.poll();
    let left_scene = Scene::build(project, "left", &left_sources, 4).unwrap();
    let right_scene = Scene::build(project, "right", &right_sources, 4).unwrap();
    (software::render(&left_scene), software::render(&right_scene))
}

#[test]
fn two_projectors_software_render_single_creature_across_seam_with_no_gap_or_double() {
    let (project, left_span, right_span) = two_projector_project();
    let radius = 12.0;

    // Fully on left projector: right must be completely dark.
    let (left_img, right_img) = render_pair(&project, &left_span, &right_span, [80.0, 45.0], radius);
    let expected_area = lit_pixels(&left_img);
    assert!(expected_area > 300, "creature should draw on left");
    assert_eq!(lit_pixels(&right_img), 0, "right must stay dark");

    // Straddling the seam at x = 160: left's right column and right's left column meet with no gap
    // and total lit area equals one creature (never doubled).
    let (seam_left, seam_right) =
        render_pair(&project, &left_span, &right_span, [160.0, 45.0], radius);
    let left_col: Vec<u8> = (0..90).map(|y| seam_left.get_pixel(159, y)[0]).collect();
    let right_col: Vec<u8> = (0..90).map(|y| seam_right.get_pixel(0, y)[0]).collect();
    assert_eq!(left_col, right_col, "seam columns must match pixel-for-pixel");
    assert!(
        left_col.iter().any(|&v| v > 0),
        "creature must touch the seam from both sides"
    );
    let seam_total = lit_pixels(&seam_left) + lit_pixels(&seam_right);
    assert!(
        seam_total.abs_diff(expected_area) <= 4,
        "seam area {seam_total} must match single creature {expected_area}"
    );

    // Fully on right projector: left must be completely dark.
    let (left_after, right_after) =
        render_pair(&project, &left_span, &right_span, [240.0, 45.0], radius);
    assert_eq!(lit_pixels(&left_after), 0, "left must stay dark");
    assert_eq!(lit_pixels(&right_after), expected_area);
}

#[test]
fn thousand_trips_never_leap_outside_road_graph_and_hidden_legs_are_timed() {
    let mut g = RoadGraph::new();
    for (id, x, y, label) in [
        (0, 0.0, 0.0, "a"),
        (1, 50.0, 0.0, "b"),
        (2, 120.0, 0.0, "c"),
        (3, 0.0, 60.0, "d"),
        (4, 60.0, 60.0, "e"),
        (5, 120.0, 60.0, "f"),
    ] {
        g.add_node(RoadNode {
            id,
            x,
            y,
            label: label.into(),
        });
    }
    assert!(g
        .add_edge(RoadEdge {
            from: 0,
            to: 1,
            kind: RoadKind::Walk,
            real_length: 50.0,
            speed: 25.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 1,
            to: 0,
            kind: RoadKind::Walk,
            real_length: 50.0,
            speed: 25.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 1,
            to: 2,
            kind: RoadKind::Hidden,
            real_length: 70.0,
            speed: 14.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 2,
            to: 1,
            kind: RoadKind::Hidden,
            real_length: 70.0,
            speed: 14.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 0,
            to: 3,
            kind: RoadKind::Climb,
            real_length: 60.0,
            speed: 20.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 3,
            to: 0,
            kind: RoadKind::Climb,
            real_length: 60.0,
            speed: 20.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 3,
            to: 4,
            kind: RoadKind::Leap,
            real_length: 60.0,
            speed: 40.0,
            max_leap: Some(70.0),
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 4,
            to: 3,
            kind: RoadKind::Leap,
            real_length: 60.0,
            speed: 40.0,
            max_leap: Some(70.0),
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 4,
            to: 5,
            kind: RoadKind::Walk,
            real_length: 60.0,
            speed: 20.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 5,
            to: 4,
            kind: RoadKind::Walk,
            real_length: 60.0,
            speed: 20.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 2,
            to: 5,
            kind: RoadKind::Climb,
            real_length: 60.0,
            speed: 20.0,
            max_leap: None,
        })
        .is_ok());
    assert!(g
        .add_edge(RoadEdge {
            from: 5,
            to: 2,
            kind: RoadKind::Climb,
            real_length: 60.0,
            speed: 20.0,
            max_leap: None,
        })
        .is_ok());

    let mut seed = 0x1234_5678_9ABC_DEF0u64;
    for _ in 0..1000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let start = ((seed >> 32) as u32) % 6;
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let goal = ((seed >> 32) as u32) % 6;
        let trip = plan_trip(&g, start, goal).unwrap();
        let mut sum = 0.0;
        for leg in &trip.legs {
            assert!(
                g.edges()
                    .iter()
                    .any(|e| e.from == leg.from && e.to == leg.to && e.kind == leg.kind && e.is_usable()),
                "trip chose edge not allowed by graph: {leg:?}"
            );
            assert!((leg.duration_s - leg.real_length / leg.speed).abs() < 1e-12);
            sum += leg.duration_s;
        }
        assert!((trip.total_duration_s - sum).abs() < 1e-12);
    }

    let hidden_trip = plan_trip(&g, 1, 2).unwrap();
    assert_eq!(hidden_trip.legs.len(), 1);
    assert_eq!(hidden_trip.legs[0].kind, RoadKind::Hidden);
    assert!((hidden_trip.total_duration_s - 5.0).abs() < 1e-12);
}

#[test]
fn restart_at_any_hour_finds_creature_at_exact_same_spot() {
    let (project, left_span, right_span) = two_projector_project();
    let left_sfs: Vec<&Surface> = project.surfaces_for_output("left");
    let right_sfs: Vec<&Surface> = project.surfaces_for_output("right");
    let g_left = build_roads_from_fields(None, &left_sfs, (160, 90), &[], 80.0, 20.0);
    let g_right = build_roads_from_fields(None, &right_sfs, (160, 90), &[], 80.0, 20.0);
    let stitched = build_multi_projector_roads(
        &[left_span, right_span],
        &[("left", &g_left), ("right", &g_right)],
        24.0,
        20.0,
    );
    for hour in [0.0, 60.0, 3_600.0, 43_200.0, 76_200.0] {
        let a = creature_state_at(&stitched, 20_261_229, hour, 77);
        let b = creature_state_at(&stitched, 20_261_229, hour, 77);
        assert_eq!(a, b);
    }
}

#[test]
fn second_surface_on_same_projector_is_refused_with_exact_copy() {
    let (mut project, _, _) = two_projector_project();
    let second_sf = Surface {
        id: "desk".into(),
        output: "left".into(),
        source: "other".into(),
        ..project.surfaces[0].clone()
    };
    project.surfaces.push(second_sf);
    let mut editor = Editor::new(project, None);

    let err = place_creature_on_surface(&mut editor, "long-one", "desk", PlacementChoice::LeaveIt)
        .unwrap_err();
    assert_eq!(
        err.message(),
        "The Long One is already on this projector (on shelf). A creature lives in one place."
    );
    assert_eq!(editor.project.surface("shelf").unwrap().source, "long-one");
    assert_eq!(editor.project.surface("desk").unwrap().source, "other");

    // Moving it replaces the old surface binding on the same projector as one undo step.
    assert!(place_creature_on_surface(&mut editor, "long-one", "desk", PlacementChoice::MoveItHere).is_ok());
    assert_eq!(editor.project.surface("desk").unwrap().source, "long-one");
    assert_ne!(editor.project.surface("shelf").unwrap().source, "long-one");
    assert!(editor.undo());
    assert_eq!(editor.project.surface("shelf").unwrap().source, "long-one");

    // Placing the same creature on the second projector is allowed.
    assert_eq!(
        conflict_on_projector(&editor.project, "long-one", "right", Some("right-wall")),
        None
    );
}

#[test]
fn cover_defaults_mask_light_pool_and_hints_match_spec() {
    let (mut project, _, _) = two_projector_project();
    let mut shelf_box = project.surfaces[0].clone();
    shelf_box.id = "box".into();
    shelf_box.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.25, 0.25),
            Vec2::new(0.55, 0.25),
            Vec2::new(0.55, 0.75),
            Vec2::new(0.25, 0.75),
        ],
    });
    shelf_box.made_from = Some(lumap_core::project::MadeFrom {
        face_id: "box-face".into(),
        corners: [
            Vec2::new(0.25, 0.25),
            Vec2::new(0.55, 0.25),
            Vec2::new(0.55, 0.75),
            Vec2::new(0.25, 0.75),
        ],
        not_seen: false,
    });
    project.surfaces.push(shelf_box);

    let defaults = default_cover_surfaces(&project, None, "left");
    assert_eq!(defaults, vec!["box".to_string()]);
    assert!(!EMPTY_COVER_HINT.is_empty());
    assert!(!NO_SCAN_ROADS_HINT.is_empty());

    let mut rf = RoomFields {
        width: 300,
        height: 240,
        clutter_keep: Field::filled(300, 240, 1.0),
        steps_proj: Field::from_fn(300, 240, |x, _| if x == 210 { 1.0 } else { 0.0 }),
        ..RoomFields::default()
    };
    let cover = build_creature_cover(&rf, &project, "left", &defaults, DEFAULT_FEATHER_PX);
    assert_eq!(cover.get(120, 120), 0.0);
    assert_eq!(cover.get(200, 120), 1.0);

    let creature = Rgba::new(300, 240);
    let mut out = Rgba::new(300, 240);
    composite_with_cover_and_pool(&rf, &cover, [190.0, 120.0], 40.0, 1.2, [1.0; 3], &creature, &mut out);
    let step_idx = (120 * 300 + 210) * 4;
    assert_eq!(out.data[step_idx..step_idx + 4], [0, 0, 0, 0]);
    let near_idx = (120 * 300 + 200) * 4;
    assert!(out.data[near_idx] > 0 && out.data[near_idx] <= (MAX_POOL_PEAK * 255.0).ceil() as u8);

    // Fallback to clutter_keep when no cover surface is ticked.
    rf.clutter_keep = Field::from_fn(300, 240, |x, y| {
        if (10..40).contains(&x) && (10..40).contains(&y) {
            0.0
        } else {
            1.0
        }
    });
    let fallback = build_creature_cover(&rf, &project, "left", &[], 0.0);
    assert_eq!(fallback.get(25, 25), 0.0);
}

#[test]
fn lamp_pin_beats_located_controller_and_card_note_matches_spec() {
    let (mut project, _, _) = two_projector_project();
    let loc = ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([0.7, 0.4]),
        stage_pos: [0.7, 0.4],
        surface_id: None,
        confidence: 0.9,
        by_hand: false,
    };
    let lamps = vec![(Lamp::default(), loc)];

    let from_ctrl = resolve_lamp(&project, &lamps, "left", None, Some("21:10")).unwrap();
    assert!(!from_ctrl.from_pin);
    assert!((from_ctrl.pos[0] - 0.7).abs() < 1e-5);
    assert_eq!(
        from_ctrl.card_note().as_deref(),
        Some("The controller was found at 21:10. If you moved it, press Locate again.")
    );

    project.surfaces[0].pins.push(Pin {
        name: "Lamp".into(),
        at: Vec2::new(0.2, 0.8),
    });
    let from_pin = resolve_lamp(&project, &lamps, "left", None, Some("21:10")).unwrap();
    assert!(from_pin.from_pin);
    assert!((from_pin.pos[0] - 0.2).abs() < 1e-5);
    assert!((from_pin.pos[1] - 0.8).abs() < 1e-5);
    assert_eq!(from_pin.card_note(), None);
}

#[test]
fn runtime_steps_one_mind_and_obeys_outline_roads_blackout_and_night() {
    let (mut project, _, _) = two_projector_project();
    write_creature_settings(
        &mut project,
        "long-one",
        CreatureSettings {
            seed: 42,
            ..CreatureSettings::default()
        },
    );
    assert!(read_creature_settings(&project, "long-one").is_some());

    let mut editor = Editor::new(project, None);
    editor.fixed_clock_secs = Some(14.0 * 3600.0);
    let mut rt = Runtime::default();
    let now = Instant::now();
    rt.sync(&mut editor, None);
    let snap = rt.creatures.snapshot("long-one").unwrap().clone();
    assert!(snap.using_outline_roads);
    assert!(snap.step.lit);
    assert!(snap.road_spot.is_some());

    // Blackout hides the creature completely.
    editor.project.blackout = true;
    rt.creatures
        .sync(&mut editor, &[], &LiveSignals::default(), now + Duration::from_millis(33));
    let dark = rt.creatures.snapshot("long-one").unwrap();
    assert!(!dark.step.lit);
    assert!(dark.road_spot.is_none());

    // Night hours put the creature to unlit sleep.
    editor.project.blackout = false;
    editor.fixed_clock_secs = Some(2.0 * 3600.0);
    rt.creatures
        .sync(&mut editor, &[], &LiveSignals::default(), now + Duration::from_millis(66));
    let night = rt.creatures.snapshot("long-one").unwrap();
    assert_eq!(night.step.state, PetState::NightSleep);
    assert!(!night.step.lit);

    // Extra settings round-trip cleanly and remove cleanly.
    remove_creature_settings(&mut editor.project, "long-one");
    assert!(read_creature_settings(&editor.project, "long-one").is_none());
}

#[test]
fn road_graph_with_200_edges_plans_trip_and_steps_fast() {
    let mut g = RoadGraph::new();
    for i in 0..101u32 {
        g.add_node(RoadNode {
            id: i,
            x: f64::from(i) * 10.0,
            y: 0.0,
            label: format!("n{i}"),
        });
    }
    for i in 0..100u32 {
        assert!(g
            .add_edge(RoadEdge {
                from: i,
                to: i + 1,
                kind: RoadKind::Walk,
                real_length: 10.0,
                speed: 20.0,
                max_leap: None,
            })
            .is_ok());
        assert!(g
            .add_edge(RoadEdge {
                from: i + 1,
                to: i,
                kind: RoadKind::Walk,
                real_length: 10.0,
                speed: 20.0,
                max_leap: None,
            })
            .is_ok());
    }
    assert_eq!(g.edges().len(), 200);
    let started = Instant::now();
    let trip = plan_trip(&g, 0, 100).unwrap();
    let mut life = PetLife::new(7, 0.2);
    let _ = life.step(&PetCharacter::default(), 1.0 / 30.0, &PetContext::default());
    let elapsed = started.elapsed();
    assert_eq!(trip.legs.len(), 100);
    assert!((trip.total_duration_s - 50.0).abs() < 1e-12);
    // Target is < 0.5 ms in release; allow headroom for unoptimized debug CI runners.
    assert!(
        elapsed < Duration::from_millis(50),
        "200-edge trip + step took {elapsed:?}"
    );
}
