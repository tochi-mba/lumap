use super::*;
use lumap_core::mask::Mask;
use lumap_core::project::{BlendMode, Crop};
use lumap_core::project::{FaceAnchor, Pin};
use lumap_core::warp::{BezierMesh, Quad, WarpKind};

fn make_face(id: &str, name: &str, quad: [Vec2; 4], color: [f64; 3]) -> FaceDescriptor {
    let (pw, ph) = (1000.0, 1000.0);
    let proj_quad = quad.map(|p| Vec2::new(p.x * pw, p.y * ph));
    let width = proj_quad[0].distance(proj_quad[1]);
    let height = proj_quad[0].distance(proj_quad[3]);
    FaceDescriptor {
        id: id.into(),
        name: name.into(),
        kind: "panel".into(),
        proj_quad,
        proj_norm: quad,
        cam_quad: Some(quad.map(|p| Vec2::new(p.x * 320.0, p.y * 240.0))),
        area_norm: quad_area(&quad),
        aspect: (width / height.max(1e-6)).clamp(0.05, 20.0),
        centroid_norm: quad_centroid(&quad),
        color,
        neighbours: Vec::new(),
    }
}

fn make_surface(id: &str, warp: WarpKind, made_from: Option<MadeFrom>) -> Surface {
    Surface {
        id: id.into(),
        output: "main".into(),
        source: "src".into(),
        z: 0,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        blend_mode: BlendMode::Normal,
        crop: Crop::default(),
        fit: lumap_core::project::Fit::default(),
        warp,
        masks: Vec::new(),
        locked: false,
        pins: Vec::new(),
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from,
        guessed: None,
    }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> [Vec2; 4] {
    [
        Vec2::new(x0, y0),
        Vec2::new(x1, y0),
        Vec2::new(x1, y1),
        Vec2::new(x0, y1),
    ]
}

fn quad(corners: [Vec2; 4]) -> WarpKind {
    WarpKind::Quad(Quad { corners })
}

/// `face` as a camera sees it that saw it at `at` before the projector moved, and stood still.
fn seen_at(mut face: FaceDescriptor, at: [Vec2; 4]) -> FaceDescriptor {
    face.cam_quad = Some(at.map(|p| Vec2::new(p.x * 320.0, p.y * 240.0)));
    face
}

/// The camera still sees the room from where it did.
fn same_view() -> CameraMatch {
    CameraMatch {
        homography: Homography::identity(),
        score: 0.9,
        inlier_fraction: 1.0,
        shift_px: 0.0,
    }
}

/// Why `id` stays, which it must.
fn why(plan: &RematchPlan, id: &str) -> WhyStay {
    match plan.actions.iter().find(|a| a.surface_id() == id) {
        Some(SurfaceAction::Stay { why, .. }) => *why,
        other => panic!("{id}: {other:?}"),
    }
}

/// A door and a shelf, the picture `by` further right. The camera stands still.
fn two_faces(ids: [&str; 2], by: f64) -> Vec<FaceDescriptor> {
    let (door, shelf) = (rect(0.1, 0.1, 0.3, 0.7), rect(0.5, 0.2, 0.8, 0.4));
    let to = |at: [Vec2; 4]| at.map(|c| c + Vec2::new(by, 0.0));
    let mut faces = vec![
        seen_at(
            make_face(ids[0], "door", to(door), [200.0, 120.0, 80.0]),
            door,
        ),
        seen_at(
            make_face(ids[1], "shelf", to(shelf), [60.0, 140.0, 200.0]),
            shelf,
        ),
    ];
    populate_neighbours(&mut faces);
    faces
}

#[test]
fn hungarian_finds_optimal_pairing_for_rectangular_matrix() {
    let costs = vec![vec![0.8, 0.1, 0.9], vec![0.2, 0.9, 0.7]];
    assert_eq!(hungarian_assign(&costs), vec![(0, 1), (1, 0)]);
}

#[test]
fn untouched_hand_changed_freehand_missing_and_new_work() {
    let q_door_old = rect(0.1, 0.1, 0.3, 0.7);
    let q_door_new = rect(0.12, 0.11, 0.32, 0.71);
    let q_shelf_old = rect(0.5, 0.2, 0.8, 0.4);
    let q_shelf_new = rect(0.52, 0.21, 0.82, 0.41);
    let q_gone = rect(0.85, 0.6, 0.95, 0.8);
    let q_brand_new = rect(0.35, 0.75, 0.45, 0.95);

    let mut old_faces = vec![
        make_face("f-door", "door", q_door_old, [200.0, 120.0, 80.0]),
        make_face("f-shelf", "shelf", q_shelf_old, [60.0, 140.0, 200.0]),
        make_face("f-gone", "poster", q_gone, [220.0, 220.0, 60.0]),
    ];
    let mut new_faces = vec![
        seen_at(
            make_face("n-door", "door", q_door_new, [200.0, 120.0, 80.0]),
            q_door_old,
        ),
        seen_at(
            make_face("n-shelf", "shelf", q_shelf_new, [60.0, 140.0, 200.0]),
            q_shelf_old,
        ),
        make_face("n-extra", "lamp", q_brand_new, [240.0, 240.0, 240.0]),
    ];
    populate_neighbours(&mut old_faces);
    populate_neighbours(&mut new_faces);

    // Hand-edited shelf shifted 0.02 right relative to made_from.
    let shelf_edited = rect(0.52, 0.2, 0.82, 0.4);
    let mut s_door = make_surface(
        "door-surf",
        WarpKind::Quad(Quad {
            corners: q_door_old,
        }),
        Some(MadeFrom {
            face_id: "f-door".into(),
            corners: q_door_old,
            not_seen: false,
        }),
    );
    let mut s_shelf = make_surface(
        "shelf-surf",
        WarpKind::Quad(Quad {
            corners: shelf_edited,
        }),
        Some(MadeFrom {
            face_id: "f-shelf".into(),
            corners: q_shelf_old,
            not_seen: false,
        }),
    );
    let mut s_free = make_surface(
        "sticker",
        WarpKind::Quad(Quad {
            corners: rect(0.15, 0.2, 0.25, 0.3),
        }),
        None,
    );
    let mut s_gone = make_surface(
        "poster-surf",
        WarpKind::Quad(Quad { corners: q_gone }),
        Some(MadeFrom {
            face_id: "f-gone".into(),
            corners: q_gone,
            not_seen: false,
        }),
    );
    let refs = [&s_door, &s_shelf, &s_free, &s_gone];
    let plan = build_plan("main", &old_faces, &new_faces, Some(same_view()), &refs);
    assert_eq!(plan.moved_count, 3);
    assert_eq!(plan.stay_count, 1);
    assert_eq!(plan.new_count, 1);
    assert_eq!(plan.summary(), "3 to move, 1 to stay, 1 new.");
    assert_eq!(why(&plan, "poster-surf"), WhyStay::NotFound);

    let mut p = Project {
        surfaces: vec![
            s_door.clone(),
            s_shelf.clone(),
            s_free.clone(),
            s_gone.clone(),
        ],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    s_door = p.surface("door-surf").unwrap().clone();
    s_shelf = p.surface("shelf-surf").unwrap().clone();
    s_free = p.surface("sticker").unwrap().clone();
    s_gone = p.surface("poster-surf").unwrap().clone();

    assert!(s_door.visible);
    assert_eq!(s_door.made_from.as_ref().unwrap().face_id, "n-door");
    assert!((s_door.warp.outer_corners()[0] - q_door_new[0]).length() < 1e-6);
    assert!((s_shelf.warp.outer_corners()[0].x - 0.54).abs() < 1e-6);
    assert!((s_free.warp.outer_corners()[0].x - 0.17).abs() < 1e-6);
    assert!(s_gone.visible, "lumap turns nothing off by itself");
    assert_eq!(s_gone.warp.outer_corners(), q_gone);
    assert!(s_gone.is_left_behind());
    assert_eq!(p.surfaces.len(), 4, "never delete missing or auto-add new");
}

#[test]
fn what_was_not_found_is_turned_off_only_when_asked() {
    let frame = rect(0.2, 0.2, 0.6, 0.6);
    let old = make_face("f0", "poster", frame, [50.0; 3]);
    let on_it = make_surface("poster", quad(frame), None);
    let off_it = make_surface("loose", quad(rect(0.7, 0.7, 0.9, 0.9)), None);
    let mut plan = build_plan("main", &[old], &[], None, &[&on_it, &off_it]);
    assert!(plan.some_not_found());
    plan.turn_off = true;
    let mut p = Project {
        surfaces: vec![on_it, off_it],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    assert!(!p.surfaces[0].visible);
    assert_eq!(p.surfaces[0].warp.outer_corners(), frame);
    assert!(
        p.surfaces[1].visible,
        "it was on nothing, so nothing is gone"
    );
}

#[test]
fn twin_doors_ask_instead_of_guessing() {
    let mut old_faces = vec![
        make_face(
            "d1",
            "door",
            rect(0.1, 0.1, 0.25, 0.8),
            [150.0, 110.0, 80.0],
        ),
        make_face(
            "d2",
            "door",
            rect(0.3, 0.1, 0.45, 0.8),
            [150.0, 110.0, 80.0],
        ),
    ];
    let mut new_faces = vec![
        make_face(
            "n1",
            "door",
            rect(0.1, 0.1, 0.25, 0.8),
            [150.0, 110.0, 80.0],
        ),
        make_face(
            "n2",
            "door",
            rect(0.3, 0.1, 0.45, 0.8),
            [150.0, 110.0, 80.0],
        ),
    ];
    populate_neighbours(&mut old_faces);
    populate_neighbours(&mut new_faces);
    // Camera moved far (no overlap homography): identical twins must ask.
    let s = make_surface(
        "left-door",
        WarpKind::Quad(Quad {
            corners: rect(0.1, 0.1, 0.25, 0.8),
        }),
        Some(MadeFrom {
            face_id: "d1".into(),
            corners: rect(0.1, 0.1, 0.25, 0.8),
            not_seen: false,
        }),
    );
    let mut plan = build_plan("main", &old_faces, &new_faces, None, &[&s]);
    assert_eq!(plan.ask_count, 1);
    assert!(matches!(
        &plan.actions[0],
        SurfaceAction::Ask { question, .. } if question
            == "Is this the same door? There is another one like it, so check which."
    ));
    let mut project = Project {
        surfaces: vec![s.clone()],
        ..Project::default()
    };
    plan.apply_edits(&mut project, None);
    assert_eq!(project.surfaces[0], s);
    let mut rejected = plan.clone();
    rejected.answer_question("left-door", false);
    rejected.apply_edits(&mut project, None);
    assert_eq!(project.surfaces[0], s, "a no leaves it as it was");
    assert_eq!(why(&rejected, "left-door"), WhyStay::NotTheSame);
    plan.answer_question("left-door", true);
    assert_eq!(plan.ask_count, 0);
    assert!(matches!(plan.actions[0], SurfaceAction::Move(_)));
    plan.apply_edits(&mut project, None);
    assert!(project.surfaces[0].visible);
    assert_eq!(project.surfaces[0].source, s.source);
}

#[test]
fn no_matching_faces_keeps_the_old_places() {
    let frame = rect(0.2, 0.2, 0.6, 0.6);
    let old = make_face("door", "door", frame, [50.0; 3]);
    let surface = make_surface("poster", quad(frame), None);
    let plan = build_plan("main", &[old], &[], None, &[&surface]);
    assert!(plan.nothing_matched());
    assert_eq!(
        why(&plan, "poster"),
        WhyStay::NotFound,
        "named all the same"
    );
    assert_eq!(
        plan.summary(),
        "Nothing here could be matched to the scan before. 1 to stay."
    );
}

#[test]
fn bezier_mesh_stays_a_mesh_when_moved() {
    let q0 = rect(0.2, 0.2, 0.6, 0.6);
    let q1 = rect(0.25, 0.22, 0.65, 0.62);
    let mut mesh = BezierMesh::flat(2, 1).unwrap();
    for pt in &mut mesh.control_points {
        pt.x = 0.2 + pt.x * 0.4;
        pt.y = 0.2 + pt.y * 0.4;
    }
    let s = make_surface(
        "curved",
        WarpKind::Bezier(mesh.clone()),
        Some(MadeFrom {
            face_id: "f0".into(),
            corners: q0,
            not_seen: false,
        }),
    );
    let old_f = vec![make_face("f0", "arch", q0, [180.0, 180.0, 180.0])];
    let new_f = vec![seen_at(make_face("n0", "arch", q1, [180.0; 3]), q0)];
    let plan = build_plan("main", &old_f, &new_f, Some(same_view()), &[&s]);
    let mut p = Project::default();
    p.surfaces.push(s);
    plan.apply_edits(&mut p, None);
    match &p.surface("curved").unwrap().warp {
        WarpKind::Bezier(b) => {
            assert_eq!(b.control_points.len(), mesh.control_points.len());
            assert!((b.control_points[0].x - 0.25).abs() < 1e-6);
        }
        WarpKind::Quad(_) => panic!("bezier mesh turned into quad"),
    }
}

#[test]
fn only_the_place_of_a_surface_changes() {
    let mut s = make_surface("door-surf", quad(rect(0.12, 0.2, 0.28, 0.6)), None);
    s.opacity = 0.4;
    s.locked = true;
    s.nicknames = vec!["the way out".into()];
    s.masks = vec![Mask::hole(vec![
        Vec2::new(0.2, 0.2),
        Vec2::new(0.4, 0.2),
        Vec2::new(0.3, 0.5),
    ])];
    s.pins = vec![Pin {
        name: "keyhole".into(),
        at: Vec2::new(0.9, 0.5),
    }];
    s.face_anchor = Some(FaceAnchor {
        name: "door".into(),
        camera_quad: rect(0.1, 0.1, 0.3, 0.7),
        area: 0.1,
    });
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.05));
    let plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    let mut p = Project {
        surfaces: vec![s.clone()],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    let now = &p.surfaces[0];
    assert!((now.warp.outer_corners()[0].x - 0.17).abs() < 1e-9);
    let mut want = s;
    want.warp = now.warp.clone();
    assert_eq!(*now, want);
}

#[test]
fn a_surface_on_nothing_is_named_and_left_alone() {
    let across = make_surface("across", quad(rect(0.15, 0.1, 0.75, 0.5)), None);
    let loose = make_surface("loose", quad(rect(0.4, 0.8, 0.6, 0.95)), None);
    let whole = make_surface("snow", quad(rect(0.0, 0.0, 1.0, 1.0)), None);
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.05));
    let plan = build_plan(
        "main",
        &old,
        &new,
        Some(same_view()),
        &[&across, &loose, &whole],
    );
    assert_eq!(why(&plan, "across"), WhyStay::OnNothing);
    assert_eq!(why(&plan, "loose"), WhyStay::OnNothing);
    assert_eq!(why(&plan, "snow"), WhyStay::WholePicture);
    let before = vec![across, loose, whole];
    let mut p = Project {
        surfaces: before.clone(),
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    for (was, now) in before.iter().zip(&p.surfaces) {
        assert_eq!((&was.warp, was.visible), (&now.warp, now.visible));
    }
    assert_eq!(p.surfaces[2], before[2]);
}

#[test]
fn a_face_id_from_another_scan_is_not_believed() {
    // It was made from a scan where "a" was the shelf. In the scan before this one, "a" is the
    // door, and the surface lies on the shelf, "b".
    let shelf = rect(0.5, 0.2, 0.8, 0.4);
    let s = make_surface(
        "shelf-surf",
        quad(shelf),
        Some(MadeFrom {
            face_id: "a".into(),
            corners: shelf,
            not_seen: false,
        }),
    );
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.05));
    let plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    let SurfaceAction::Move(to) = &plan.actions[0] else {
        panic!("{:?}", plan.actions[0]);
    };
    assert_eq!(
        (to.old_face_id.as_str(), to.new_face_id.as_str()),
        ("b", "y")
    );
}

#[test]
fn a_surface_a_scan_left_behind_is_not_carried_by_what_it_lies_on_now() {
    // The projector moved and the person kept the old places: the door's surface now lies where
    // the new scan sees something else.
    let mut s = make_surface("door-surf", quad(rect(0.1, 0.1, 0.3, 0.7)), None);
    let (a, b) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.08));
    let mut plan = build_plan("main", &a, &b, Some(same_view()), &[&s]);
    plan.keep_all(true);
    let mut p = Project {
        surfaces: vec![s.clone()],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    assert_eq!(p.surfaces[0].warp, s.warp);
    // The next scan leaves it too, until it has been moved by hand.
    let c = two_faces(["m", "n"], 0.12);
    let next = build_plan("main", &b, &c, Some(same_view()), &[&p.surfaces[0]]);
    assert_eq!(why(&next, "door-surf"), WhyStay::LeftBefore);
    s = p.surfaces[0].clone();
    s.warp = quad(rect(0.18, 0.1, 0.38, 0.7));
    let next = build_plan("main", &b, &c, Some(same_view()), &[&s]);
    assert!(matches!(next.actions[0], SurfaceAction::Move(_)));
}

#[test]
fn keeping_the_old_places_when_nothing_moved_leaves_no_mark() {
    let s = make_surface("door-surf", quad(rect(0.1, 0.1, 0.3, 0.7)), None);
    let (a, b) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.0));
    let mut plan = build_plan("main", &a, &b, Some(same_view()), &[&s]);
    plan.keep_all(true);
    let mut p = Project {
        surfaces: vec![s.clone()],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    assert_eq!(p.surfaces[0], s);
}

#[test]
fn one_answer_goes_for_everything_on_the_thing() {
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.05));
    // Another kind of thing in the same place is never taken without asking.
    let mut new = new;
    new[0].kind = "frame".into();
    let one = make_surface("one", quad(rect(0.1, 0.1, 0.3, 0.3)), None);
    let two = make_surface("two", quad(rect(0.1, 0.4, 0.3, 0.6)), None);
    let mut plan = build_plan("main", &old, &new, Some(same_view()), &[&one, &two]);
    assert_eq!(plan.ask_count, 2);
    plan.answer_question("two", true);
    assert_eq!((plan.ask_count, plan.moved_count), (0, 2));
    // The answer stands while the show is worked on, and can be changed.
    let p = Project {
        surfaces: vec![one, two],
        ..Project::default()
    };
    plan.follow_show(&p);
    assert_eq!((plan.ask_count, plan.moved_count), (0, 2));
    let said = plan.answered_questions();
    assert_eq!(said.len(), 1);
    assert_eq!(
        (said[0].yes, &said[0].surfaces[..]),
        (true, &["one", "two"][..])
    );
    plan.ask_again("one");
    assert_eq!((plan.ask_count, plan.moved_count), (2, 0));
    assert!(plan.answered_questions().is_empty());
    // Where a yes would put it is known before it is said.
    let at = plan.proposed(&plan.actions[0], &p).unwrap();
    assert!((at[0].x - 0.15).abs() < 1e-9, "{at:?}");
    assert_eq!(
        plan.lands(&plan.actions[0], &p),
        Some(rect(0.1, 0.1, 0.3, 0.3))
    );
    plan.answer_question("one", false);
    plan.follow_show(&p);
    assert_eq!(why(&plan, "two"), WhyStay::NotTheSame);
}

/// The room as it was, found again: each corner of each outline a little off.
fn found_again(mut faces: Vec<FaceDescriptor>, off: f64) -> Vec<FaceDescriptor> {
    for f in &mut faces {
        for (i, by) in [(1.0, -1.0), (-1.0, 0.5), (0.5, 1.0), (-0.5, -1.0)]
            .iter()
            .enumerate()
        {
            let by = Vec2::new(by.0 * off, by.1 * off);
            f.proj_norm[i] = f.proj_norm[i] + by;
            let seen = f.cam_quad.as_mut().unwrap();
            seen[i] = seen[i] + Vec2::new(by.x * 320.0, by.y * 240.0);
        }
    }
    faces
}

#[test]
fn where_nothing_moved_every_surface_stays_exactly_where_it_was() {
    let old = two_faces(["a", "b"], 0.0);
    let new = found_again(two_faces(["x", "y"], 0.0), 0.004);
    // A map made by hand, a little inside the door on one side and over its edge on another.
    let by_hand = quad([
        Vec2::new(0.103, 0.11),
        Vec2::new(0.306, 0.098),
        Vec2::new(0.297, 0.705),
        Vec2::new(0.1, 0.69),
    ]);
    let made = MadeFrom {
        face_id: "a".into(),
        corners: old[0].proj_norm,
        not_seen: false,
    };
    let door = make_surface("door-surf", by_hand, Some(made));
    let sticker = make_surface("sticker", quad(rect(0.55, 0.25, 0.6, 0.3)), None);
    let plan = build_plan("main", &old, &new, Some(same_view()), &[&door, &sticker]);
    assert_eq!(
        (plan.moved_count, plan.ask_count, plan.stay_count),
        (0, 0, 2)
    );
    let mut p = Project {
        surfaces: vec![door.clone(), sticker.clone()],
        ..Project::default()
    };
    let did = plan.apply_edits(&mut p, None);
    assert_eq!(did, Applied::default());
    assert_eq!(p.surfaces[0].warp, door.warp, "to the last digit");
    assert_eq!(p.surfaces[1], sticker);
    // The next scan knows the door by the name this one gave it.
    assert_eq!(p.surfaces[0].made_from.as_ref().unwrap().face_id, "x");
}

#[test]
fn a_moved_picture_carries_a_hand_made_map_and_not_the_noise_of_finding_it() {
    let old = two_faces(["a", "b"], 0.0);
    let new = found_again(two_faces(["x", "y"], 0.05), 0.004);
    let s = make_surface("door-surf", quad(rect(0.11, 0.12, 0.29, 0.68)), None);
    let plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    assert_eq!(plan.moved_count, 1);
    let mut p = Project {
        surfaces: vec![s],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    let now = p.surfaces[0].warp.outer_corners();
    for (got, want) in now.iter().zip(rect(0.16, 0.12, 0.34, 0.68)) {
        assert!(got.distance(want) < 1e-6, "{got:?}, not {want:?}");
    }
}

#[test]
fn a_door_found_only_in_part_is_asked_about_and_never_squeezed() {
    let old = two_faces(["a", "b"], 0.0);
    let mut new = two_faces(["x", "y"], 0.05);
    // The top three quarters of it.
    let part = make_face(
        "x",
        "door",
        rect(0.15, 0.1, 0.35, 0.55),
        [200.0, 120.0, 80.0],
    );
    new[0] = seen_at(part, rect(0.1, 0.1, 0.3, 0.55));
    populate_neighbours(&mut new);
    let s = make_surface("door-surf", quad(old[0].proj_norm), None);
    let mut plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    assert!(
        plan.face_pairs[0].cost <= SURE_COST_SAME_VIEW,
        "cheap enough"
    );
    assert_eq!((plan.moved_count, plan.ask_count), (0, 1));
    plan.answer_question("door-surf", true);
    let mut p = Project {
        surfaces: vec![s],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    let now = p.surfaces[0].warp.outer_corners();
    for (got, want) in now.iter().zip(rect(0.15, 0.1, 0.35, 0.7)) {
        assert!(got.distance(want) < 1e-6, "{got:?}, not {want:?}");
    }
}

#[test]
fn a_thing_that_was_itself_moved_takes_its_surface_along() {
    let old = two_faces(["a", "b"], 0.0);
    let mut new = two_faces(["x", "y"], 0.0);
    // The shelf was pushed along the wall by a tenth of its width; nothing else moved.
    let there = rect(0.53, 0.2, 0.83, 0.4);
    new[1] = make_face("y", "shelf", there, [60.0, 140.0, 200.0]);
    populate_neighbours(&mut new);
    let door = make_surface("door-surf", quad(old[0].proj_norm), None);
    let shelf = make_surface("shelf-surf", quad(old[1].proj_norm), None);
    let mut plan = build_plan("main", &old, &new, Some(same_view()), &[&door, &shelf]);
    assert!(!plan.picture_moved);
    assert_eq!(
        (plan.moved_count, plan.ask_count, plan.stay_count),
        (0, 1, 1)
    );
    plan.answer_question("shelf-surf", true);
    let mut p = Project {
        surfaces: vec![door.clone(), shelf],
        ..Project::default()
    };
    plan.apply_edits(&mut p, None);
    assert_eq!(p.surfaces[0], door);
    let now = p.surfaces[1].warp.outer_corners();
    for (got, want) in now.iter().zip(there) {
        assert!(got.distance(want) < 1e-6, "{got:?}, not {want:?}");
    }
}

#[test]
fn a_copy_put_on_the_thing_beside_goes_with_that_thing() {
    // The projector moved so far that the door is seen where the panel beside it was.
    let pair = |ids: [&str; 2], by: f64| {
        let (door, panel) = (rect(0.1, 0.1, 0.3, 0.7), rect(0.34, 0.1, 0.52, 0.66));
        let to = |at: [Vec2; 4]| at.map(|c| c + Vec2::new(by, 0.0));
        let mut faces = vec![
            seen_at(
                make_face(ids[0], "door", to(door), [200.0, 120.0, 80.0]),
                door,
            ),
            seen_at(
                make_face(ids[1], "panel", to(panel), [60.0, 140.0, 200.0]),
                panel,
            ),
        ];
        populate_neighbours(&mut faces);
        faces
    };
    let (old, new) = (pair(["a", "b"], 0.0), pair(["x", "y"], 0.23));
    let copy = make_surface(
        "copy",
        quad(old[1].proj_norm),
        Some(MadeFrom {
            face_id: "a".into(),
            corners: old[0].proj_norm,
            not_seen: false,
        }),
    );
    let plan = build_plan("main", &old, &new, Some(same_view()), &[&copy]);
    let SurfaceAction::Move(to) = &plan.actions[0] else {
        panic!("{:?}", plan.actions[0]);
    };
    assert_eq!(to.new_face_id, "y");
}

#[test]
fn a_surface_deleted_and_brought_back_goes_where_it_would_have_gone() {
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.05));
    let s = make_surface("door-surf", quad(rect(0.1, 0.1, 0.3, 0.7)), None);
    let mut plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    let mut p = Project::default();
    plan.follow_show(&p);
    assert!(plan.actions.is_empty());
    p.surfaces.push(s);
    plan.follow_show(&p);
    assert_eq!(plan.moved_count, 1);
}

#[test]
fn the_only_thing_found_is_asked_about_once_the_camera_has_moved() {
    let at = rect(0.1, 0.1, 0.3, 0.7);
    let s = make_surface("door-surf", quad(at), None);
    let old = [make_face("a", "door", at, [90.0; 3])];
    let new = [seen_at(
        make_face("x", "door", rect(0.15, 0.1, 0.35, 0.7), [90.0; 3]),
        at,
    )];
    let plan = build_plan("main", &old, &new, None, &[&s]);
    assert_eq!(plan.ask_count, 1);
    let plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    assert_eq!(plan.moved_count, 1);
}

#[test]
fn a_place_that_folds_the_shape_is_refused() {
    let from = rect(0.2, 0.2, 0.6, 0.6);
    let mut to = from;
    to.swap(0, 1);
    to.swap(2, 3);
    let mv = FaceMove {
        surface_id: "s".into(),
        old_face_id: "a".into(),
        new_face_id: "b".into(),
        from,
        to,
        made_from_it: false,
        followed: true,
    };
    assert!(mv.carried(&quad(from)).is_none(), "mirrored");
    let same = FaceMove { to: from, ..mv };
    assert!(same.carried(&quad(from)).is_some());
}

/// The faces' corners in the camera are told in the pixels of the photo they are compared on,
/// which is smaller than a big camera's own picture.
#[test]
fn corners_in_the_camera_are_in_the_photos_pixels() {
    let things = [fixture::Thing {
        name: "door",
        kind: "door",
        at: [40.0, 20.0, 80.0, 70.0],
        colour: [160, 90, 50],
    }];
    let folder = crate::folders::sandbox_root().join("photo-pixels");
    let mut scan = fixture::wall_scan("p", folder, &things, Vec2::ZERO);
    // The photo kept is half as wide as the camera's picture.
    let small = Rgba::new(80, 45);
    scan.camera_preview = Some(std::sync::Arc::new(small));
    let faces = extract_faces(&scan);
    assert_eq!(faces.len(), 1);
    let seen = faces[0].cam_quad.unwrap();
    for (got, want) in seen.iter().zip(rect(20.0, 10.0, 40.0, 35.0)) {
        assert!(got.distance(want) < 1.0, "{got:?}, not {want:?}");
    }
}

/// The edge of the picture cut the door off in the scan before; the projector then moved and the
/// whole of it shows. The camera stood still, so it sees both in one place.
fn door_cut_off_before() -> ([FaceDescriptor; 1], [FaceDescriptor; 1]) {
    let old = make_face("a", "door", rect(0.0, 0.1, 0.14, 0.7), [90.0; 3]);
    let new = make_face("x", "door", rect(0.14, 0.1, 0.34, 0.7), [90.0; 3]);
    ([old], [seen_at(new, rect(-0.06, 0.1, 0.14, 0.7))])
}

#[test]
fn a_thing_the_pictures_edge_cut_off_is_asked_about_and_never_stretched() {
    let (old, new) = door_cut_off_before();
    let s = make_surface("door-surf", quad(old[0].proj_norm), None);
    let mut plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    assert_eq!((plan.moved_count, plan.ask_count), (0, 1));
    plan.answer_question("door-surf", true);
    let mut p = Project {
        surfaces: vec![s.clone()],
        ..Project::default()
    };
    let did = plan.apply_edits(&mut p, None);
    assert_eq!(did.moved, ["door-surf"]);
    // The part it covered, in its new place and as wide as it was: not the whole door.
    let now = p.surfaces[0].warp.outer_corners();
    for (got, want) in now.iter().zip(rect(0.2, 0.1, 0.34, 0.7)) {
        assert!(got.distance(want) < 1e-6, "{got:?}, not {want:?}");
    }
    // With the camera moved nothing tells which part was seen: it stays.
    let plan = build_plan("main", &old, &new, None, &[&s]);
    assert_eq!(why(&plan, "door-surf"), WhyStay::CutOff);
}

#[test]
fn the_wall_the_whole_picture_falls_on_carries_nothing() {
    let wall = |id: &str| make_face(id, "Main wall", rect(0.0, 0.0, 1.0, 1.0), [120.0; 3]);
    let (mut old, mut new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.05));
    old.insert(0, wall("w"));
    new.insert(0, wall("v"));
    let loose = make_surface("loose", quad(rect(0.4, 0.8, 0.6, 0.95)), None);
    let plan = build_plan("main", &old, &new, Some(same_view()), &[&loose]);
    assert_eq!(why(&plan, "loose"), WhyStay::OnNothing);
    assert!(plan.face_pairs.iter().all(|p| p.old_id != "w"));
    assert!(plan.new_faces.is_empty(), "nor is it news");
    assert!(plan.picture_moved);
}

#[test]
fn a_surface_already_put_right_by_hand_is_not_moved_again() {
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.08));
    let door = rect(0.1, 0.1, 0.3, 0.7);
    let made = MadeFrom {
        face_id: "a".into(),
        corners: door,
        not_seen: false,
    };
    let there = quad(rect(0.18, 0.1, 0.38, 0.7));
    for from in [Some(made), None] {
        let s = make_surface("door-surf", there.clone(), from);
        let plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
        assert_eq!(why(&plan, "door-surf"), WhyStay::AlreadyPlaced);
        let mut p = Project {
            surfaces: vec![s],
            ..Project::default()
        };
        let did = plan.apply_edits(&mut p, None);
        assert_eq!(did, Applied::default(), "nothing to look at");
        assert_eq!(p.surfaces[0].warp, there);
        assert!(!p.surfaces[0].is_left_behind(), "it counts as placed");
    }
}

#[test]
fn a_surface_dragged_there_during_the_review_is_not_moved_again() {
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.08));
    let s = make_surface("door-surf", quad(rect(0.1, 0.1, 0.3, 0.7)), None);
    let mut plan = build_plan("main", &old, &new, Some(same_view()), &[&s]);
    assert_eq!(plan.moved_count, 1);
    let mut p = Project {
        surfaces: vec![s.clone()],
        ..Project::default()
    };
    p.surfaces[0].warp = quad(rect(0.18, 0.1, 0.38, 0.7));
    plan.follow_show(&p);
    assert_eq!(why(&plan, "door-surf"), WhyStay::AlreadyPlaced);
    // Dragged back, it moves again.
    p.surfaces[0] = s;
    plan.follow_show(&p);
    assert_eq!(plan.moved_count, 1);
}

#[test]
fn with_the_camera_moved_a_thing_like_the_one_taken_away_is_asked_about() {
    // The left of two pictures was taken down; one like it hangs somewhere else.
    let picture = |id: &str, x: f64| {
        let at = rect(x, 0.2, x + 0.1, 0.4);
        make_face(id, "picture", at, [150.0, 90.0, 60.0])
    };
    let shelf = |id: &str| make_face(id, "shelf", rect(0.4, 0.7, 0.8, 0.8), [60.0; 3]);
    let mut old = vec![picture("a", 0.1), shelf("s")];
    let mut new = vec![picture("x", 0.2), shelf("t")];
    populate_neighbours(&mut old);
    populate_neighbours(&mut new);
    let s = make_surface("art", quad(old[0].proj_norm), None);
    let plan = build_plan("main", &old, &new, None, &[&s]);
    assert_eq!((plan.moved_count, plan.ask_count), (0, 1));
    // One like it in the scan before is worth a word too.
    old.push(picture("b", 0.8));
    populate_neighbours(&mut old);
    let plan = build_plan("main", &old, &new, None, &[&s]);
    assert!(plan.face_pairs.iter().any(|p| matches!(
        &p.confidence,
        MatchConfidence::Ask { question, .. } if question.contains("another one like it")
    )));
}

#[test]
fn only_what_is_still_on_the_projector_under_its_name_is_moved_and_counted() {
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.05));
    let on = |id: &str, y: f64| make_surface(id, quad(rect(0.12, y, 0.28, y + 0.1)), None);
    let mut p = Project {
        surfaces: vec![on("stays", 0.1), on("leaves", 0.3), on("renamed", 0.5)],
        ..Project::default()
    };
    let refs: Vec<&Surface> = p.surfaces.iter().collect();
    let mut plan = build_plan("main", &old, &new, Some(same_view()), &refs);
    assert_eq!(plan.moved_count, 3);
    p.surfaces[1].output = "other".into();
    p.surfaces[2].id = "new-name".into();
    p.surfaces.push(on("added", 0.55));
    let before = p.clone();
    // Even a plan that did not follow the show touches nothing on another projector.
    assert_eq!(plan.apply_edits(&mut p.clone(), None).moved, ["stays"]);
    plan.follow_show(&p);
    assert_eq!(why(&plan, "added"), WhyStay::Added);
    let did = plan.apply_edits(&mut p, None);
    assert_eq!(did.moved, ["stays"]);
    assert_eq!(did.left, ["new-name", "added"]);
    assert_eq!(p.surfaces[1], before.surfaces[1]);
    for i in 1..4 {
        assert_eq!(p.surfaces[i].warp, before.surfaces[i].warp);
    }
}

#[test]
fn old_places_that_still_lie_on_their_thing_are_not_left_behind() {
    let (old, new) = (two_faces(["a", "b"], 0.0), two_faces(["x", "y"], 0.02));
    let on = make_surface("door-surf", quad(rect(0.1, 0.1, 0.3, 0.7)), None);
    let off = make_surface("loose", quad(rect(0.4, 0.8, 0.6, 0.95)), None);
    for asked in [true, false] {
        let mut plan = build_plan("main", &old, &new, Some(same_view()), &[&on, &off]);
        assert!(plan.picture_moved);
        plan.keep_all(asked);
        let mut p = Project {
            surfaces: vec![on.clone(), off.clone()],
            ..Project::default()
        };
        plan.apply_edits(&mut p, None);
        // With nobody there to say the old places are right, every one is marked.
        assert_eq!(p.surfaces[0].is_left_behind(), !asked);
        assert!(p.surfaces[1].is_left_behind());
    }
}

#[test]
fn a_shape_past_the_horizon_or_far_off_the_picture_is_refused() {
    // Its new place narrows to the right: the face's map has a horizon a little beyond it.
    let from = rect(0.2, 0.2, 0.4, 0.6);
    let to = [
        Vec2::new(0.2, 0.2),
        Vec2::new(0.4, 0.35),
        Vec2::new(0.4, 0.45),
        Vec2::new(0.2, 0.6),
    ];
    let mv = FaceMove {
        surface_id: "s".into(),
        old_face_id: "a".into(),
        new_face_id: "b".into(),
        from,
        to,
        made_from_it: false,
        followed: true,
    };
    let mut mesh = BezierMesh::flat(1, 1).unwrap();
    for c in &mut mesh.control_points {
        *c = Vec2::new(0.2 + 0.2 * c.x, 0.2 + 0.4 * c.y);
    }
    assert!(mv.carried(&WarpKind::Bezier(mesh.clone())).is_some());
    // One inner point pulled far to the side, the corners as they were.
    mesh.control_points[5].x = -0.9;
    assert!(mv.carried(&WarpKind::Bezier(mesh)).is_none());
}

#[test]
fn a_thing_nobody_named_is_told_by_where_it_is() {
    let face = |name: &str| make_face("f", name, rect(0.1, 0.1, 0.2, 0.2), [90.0; 3]);
    assert_eq!(
        face("Flat face").question(false, false),
        "Is the thing at the top left of the picture the same in both photos?"
    );
    assert_eq!(
        face("Blue door").question(false, true),
        "Is this the same Blue door? The edge of the projector's picture cuts it off."
    );
}
