use super::*;
use lumap_core::project::{BlendMode, Crop};
use lumap_core::warp::BezierMesh;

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
        warp,
        masks: Vec::new(),
        locked: false,
        pins: Vec::new(),
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from,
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
        make_face("n-door", "door", q_door_new, [200.0, 120.0, 80.0]),
        make_face("n-shelf", "shelf", q_shelf_new, [60.0, 140.0, 200.0]),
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
    let cm = Some(CameraMatch {
        homography: Homography::identity(),
        score: 0.9,
        inlier_fraction: 1.0,
        shift_px: 0.0,
    });
    let plan = build_plan("main", &old_faces, &new_faces, cm, &refs, 1000, 1000);
    assert_eq!(plan.moved_count, 3);
    assert_eq!(plan.not_seen_count, 1);
    assert_eq!(plan.new_count, 1);
    assert_eq!(plan.summary(), "3 moved, 1 not seen, 1 new");

    let mut p = Project {
        surfaces: vec![
            s_door.clone(),
            s_shelf.clone(),
            s_free.clone(),
            s_gone.clone(),
        ],
        ..Project::default()
    };
    plan.apply_edits(&mut p);
    s_door = p.surface("door-surf").unwrap().clone();
    s_shelf = p.surface("shelf-surf").unwrap().clone();
    s_free = p.surface("sticker").unwrap().clone();
    s_gone = p.surface("poster-surf").unwrap().clone();

    assert!(s_door.visible);
    assert_eq!(s_door.made_from.as_ref().unwrap().face_id, "n-door");
    assert!((outer_corners(&s_door.warp)[0] - q_door_new[0]).length() < 1e-6);
    assert!((outer_corners(&s_shelf.warp)[0].x - 0.54).abs() < 1e-6);
    assert!((outer_corners(&s_free.warp)[0].x - 0.17).abs() < 1e-6);
    assert!(!s_gone.visible);
    assert!(s_gone.made_from.as_ref().unwrap().not_seen);
    assert_eq!(p.surfaces.len(), 4, "never delete missing or auto-add new");
    p.surface_mut("door-surf").unwrap().visible = false;
    plan.apply_edits(&mut p);
    assert!(!p.surface("door-surf").unwrap().visible);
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
    let mut plan = build_plan("main", &old_faces, &new_faces, None, &[&s], 1000, 1000);
    assert_eq!(plan.ask_count, 1);
    assert!(matches!(
        &plan.actions[0],
        SurfaceAction::Ask { question, .. } if question == "Is this the same door?"
    ));
    let mut project = Project {
        surfaces: vec![s.clone()],
        ..Project::default()
    };
    plan.apply_edits(&mut project);
    assert_eq!(project.surfaces[0], s);
    let mut rejected = plan.clone();
    rejected.answer_question("left-door", false);
    rejected.apply_edits(&mut project);
    assert!(!project.surfaces[0].visible);
    assert_eq!(rejected.not_seen_count, 1);
    plan.answer_question("left-door", true);
    assert_eq!((plan.ask_count, plan.moved_count), (0, 1));
    plan.apply_edits(&mut project);
    assert!(project.surfaces[0].visible);
    assert_eq!(project.surfaces[0].source, s.source);
}

#[test]
fn no_matching_faces_keeps_the_old_places() {
    let frame = rect(0.2, 0.2, 0.6, 0.6);
    let old = make_face("door", "door", frame, [50.0; 3]);
    let surface = make_surface("poster", WarpKind::Quad(Quad { corners: frame }), None);
    let plan = build_plan("main", &[old], &[], None, &[&surface], 1000, 1000);
    assert!(plan.fallback_no_match);
    assert!(plan.actions.is_empty());
    assert!(!plan.has_changes());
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
    let new_f = vec![make_face("n0", "arch", q1, [180.0, 180.0, 180.0])];
    let plan = build_plan("main", &old_f, &new_f, None, &[&s], 1000, 1000);
    let mut p = Project::default();
    p.surfaces.push(s);
    plan.apply_edits(&mut p);
    match &p.surface("curved").unwrap().warp {
        WarpKind::Bezier(b) => {
            assert_eq!(b.control_points.len(), mesh.control_points.len());
            assert!((b.control_points[0].x - 0.25).abs() < 1e-6);
        }
        WarpKind::Quad(_) => panic!("bezier mesh turned into quad"),
    }
}
