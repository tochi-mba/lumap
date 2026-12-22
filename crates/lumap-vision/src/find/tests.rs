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
    names::by_shape(&mut v, 1000.0, 500.0);
    assert_eq!(v[0].label, "Tall panel, left");
    assert_eq!(v[1].label, "Tall panel, left 2");
    assert_eq!(v[2].label, "Wide panel, top right");
    assert_eq!(v[3].label, "Panel, middle");
}

#[test]
fn from_camera_on_box_room_keeps_clean_non_overlapping_faces() {
    use crate::correspondence::Correspondence;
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
