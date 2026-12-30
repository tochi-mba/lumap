//! Persistent unified room model (`room.toml`) shared across scan stages (`one-model-of-the-room`).

pub mod already_mapped;
pub mod build;
mod build_edges;
pub mod choose;
pub mod creases;
pub mod cuts;
pub mod lines;
pub mod model;
pub mod planes;
mod round;
pub mod rules;
pub mod solve;
mod touching;
pub mod validate;
pub mod wall_clean;
pub mod worth_having;

pub use build::{
    build_model, from_scan_inputs, from_scan_inputs_with_planes, CandidateFace, EdgeHint,
};
pub use model::{
    EditKind, FaceCurve, LineKind, PlanePose, RoomCorner, RoomEdit, RoomFace, RoomLine, RoomModel,
    RoomPlane, RoomRule, INFERRED_FOURTH_SIDE, REBUILT_NOTICE, ROOM_MODEL_VERSION,
};
pub use validate::validate;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod build_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::correspondence::Correspondence;
    use crate::find::{self, FindSettings};
    use crate::screen;
    use crate::Rgba;
    use lumap_core::geom::Vec2;

    fn rect_candidate(
        id: &str,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        kind: &str,
        name: &str,
    ) -> CandidateFace {
        CandidateFace {
            id: Some(id.to_string()),
            outline: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
            curve: None,
            kind: kind.to_string(),
            name: name.to_string(),
            name_from: "bench".to_string(),
            size: Some([x1 - x0, y1 - y0]),
            sure: 0.95,
            plane_fit: None,
            edge_hints: vec![
                EdgeHint {
                    kind: LineKind::Step,
                    seen: 1.0,
                    from: vec!["camera.png".to_string()],
                    behind: None,
                };
                4
            ],
        }
    }

    fn simple_rect_model() -> RoomModel {
        build_model(
            "scan-1",
            None,
            vec![rect_candidate(
                "f0", 10.0, 20.0, 110.0, 120.0, "panel", "Panel",
            )],
        )
    }

    #[test]
    fn validate_rejects_dangling_ids_parent_cycles_open_loops_and_overlapping_siblings() {
        let base = simple_rect_model();
        assert_eq!(base.validate(), Ok(()));

        // 1. Dangling line id in face loop.
        let mut dangling_line = base.clone();
        dangling_line.face[0].line_loop[0] = "missing-line".into();
        let err = dangling_line.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("missing line")), "{err:?}");

        // 2. Dangling parent id.
        let mut dangling_parent = base.clone();
        dangling_parent.face[0].parent = Some("missing-parent".into());
        let err = dangling_parent.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("missing parent")), "{err:?}");

        // 3. Direct parent self-cycle.
        let mut self_cycle = base.clone();
        self_cycle.face[0].parent = Some("f0".into());
        let err = self_cycle.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("own parent")), "{err:?}");

        // 4. Multi-hop ancestor cycle.
        let mut two = build_model(
            "scan-1",
            None,
            vec![
                rect_candidate("a", 10.0, 10.0, 100.0, 100.0, "door", "Door"),
                rect_candidate("b", 20.0, 20.0, 80.0, 80.0, "panel", "Panel"),
            ],
        );
        assert_eq!(two.face[1].parent.as_deref(), Some("a"));
        two.face[0].parent = Some("b".into());
        let err = two.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("parent cycle")), "{err:?}");

        // 5. Open loop (missing closing edge -> consecutive parallel sides don't meet).
        let mut open_loop = base.clone();
        open_loop.face[0].line_loop.pop(); // leaves [top, right, bottom]: bottom & top are parallel!
        let err = open_loop.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("do not meet")), "{err:?}");

        // 6. Overlapping sibling faces sharing one parent.
        let mut siblings = build_model(
            "scan-1",
            None,
            vec![
                rect_candidate("door", 0.0, 0.0, 200.0, 400.0, "door", "Door"),
                rect_candidate("p1", 20.0, 20.0, 120.0, 150.0, "panel", "Top"),
                rect_candidate("p2", 20.0, 200.0, 120.0, 350.0, "panel", "Bottom"),
            ],
        );
        assert_eq!(siblings.validate(), Ok(()));
        // Move p2's top line into p1's area so the two sibling panels overlap.
        let p2_top_id = siblings.face("p2").expect("p2 exists").line_loop[0].clone();
        if let Some(l) = siblings.line.iter_mut().find(|l| l.id == p2_top_id) {
            let (angle, offset) =
                RoomLine::from_points(Vec2::new(20.0, 100.0), Vec2::new(120.0, 100.0))
                    .expect("valid points");
            l.angle = angle;
            l.offset = offset;
        }
        let err = siblings.validate().unwrap_err();
        assert!(err.iter().any(|e| e.contains("overlap")), "{err:?}");
    }

    #[test]
    fn touching_siblings_along_shared_edge_are_allowed() {
        let model = build_model(
            "scan-1",
            None,
            vec![
                rect_candidate("wall", 0.0, 0.0, 400.0, 300.0, "wall", "Wall"),
                rect_candidate("left", 40.0, 40.0, 140.0, 200.0, "box", "Left"),
                rect_candidate("right", 140.0, 40.0, 240.0, 200.0, "box", "Right"),
            ],
        );
        assert_eq!(model.validate(), Ok(()));
        assert_eq!(model.face[1].parent.as_deref(), Some("wall"));
        assert_eq!(model.face[2].parent.as_deref(), Some("wall"));
    }

    #[test]
    fn provenance_helper_explains_fourth_side_worked_out_from_other_three() {
        let mut model = simple_rect_model();
        let fourth_id = model.face[0].line_loop[3].clone();
        if let Some(line) = model.line.iter_mut().find(|l| l.id == fourth_id) {
            line.seen = 0.0;
            line.from.clear();
        }
        assert_eq!(
            model.explain_line_for_face("f0", &fourth_id).as_deref(),
            Some(INFERRED_FOURTH_SIDE)
        );
    }

    #[test]
    fn edit_replay_updates_names_positions_and_preserves_order() {
        let mut model = simple_rect_model();
        let top_id = model.face[0].line_loop[0].clone();
        let edits = vec![
            RoomEdit {
                kind: EditKind::Renamed,
                target: "f0".into(),
                detail: None,
                coords: Vec::new(),
                text: Some("Studio Door".into()),
                value: None,
            },
            RoomEdit {
                kind: EditKind::Moved,
                target: "f0".into(),
                detail: Some(top_id),
                coords: vec![[10.0, 35.0], [110.0, 35.0]],
                text: None,
                value: None,
            },
        ];
        model.replay_edits(&edits);
        assert_eq!(model.validate(), Ok(()));
        let f = model.face("f0").expect("face exists");
        assert_eq!(f.name, "Studio Door");
        assert_eq!(f.name_from, "user");
        let poly = model.face_polygon(f).expect("closed polygon");
        assert!((poly[0].y - 35.0).abs() < 1e-6);
        assert_eq!(model.edit.len(), 2);
    }

    #[test]
    fn furnished_synthetic_bench_room_builds_parent_child_tree_and_validates() {
        // Synthetic furnished bench room (640x360):
        // - Door on the left with 2 child panels inside it
        // - Box standing in front
        // - Shelf front
        // - Picture frame
        // - Round lamp
        let (w, h) = (640u32, 360u32);
        let lamp_c = Vec2::new(545.0, 115.0);
        let lamp_r = 40.0_f64;
        let photo = Rgba::from_fn(w, h, |x, y| {
            let fx = f64::from(x) + 0.5;
            let fy = f64::from(y) + 0.5;
            if (fx - lamp_c.x).hypot(fy - lamp_c.y) <= lamp_r {
                return [246, 238, 198, 255];
            }
            // Door panels inside door:
            if (60..160).contains(&x) && ((55..150).contains(&y) || (185..295).contains(&y)) {
                return [78, 58, 42, 255];
            }
            // Door:
            if (38..182).contains(&x) && (28..332).contains(&y) {
                return [132, 102, 78, 255];
            }
            // Shelf front:
            if (225..445).contains(&x) && (95..138).contains(&y) {
                return [102, 72, 48, 255];
            }
            // Picture frame:
            if (370..470).contains(&x) && (175..275).contains(&y) {
                return [48, 76, 122, 255];
            }
            // Box:
            if (225..335).contains(&x) && (205..325).contains(&y) {
                return [198, 148, 92, 255];
            }
            [176, 176, 176, 255]
        });

        let proj: Vec<[f32; 2]> = (0..h)
            .flat_map(|y| {
                (0..w).map(move |x| {
                    let fx = x as f32 + 0.5;
                    let fy = y as f32 + 0.5;
                    [fx, fy]
                })
            })
            .collect();
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence: vec![255; (w * h) as usize],
            band: Vec::new(),
        };
        let wall = screen::wall(&corr);
        let suggestions = find::from_camera(&photo, &corr, &FindSettings::default());
        let model = crate::facets::to_room_model(
            "bench-room",
            &photo,
            &photo,
            &corr,
            wall.as_ref(),
            &suggestions,
            &[],
            "camera.png",
        );
        assert_eq!(model.validate(), Ok(()));
        assert!(!model.plane.is_empty());
        assert!(model.plane[0].flat > 0.9, "flat={}", model.plane[0].flat);

        // Locate the door (largest non-wall face covering ~144x304 = ~43k px) and its 2 child panels.
        let door = model
            .face
            .iter()
            .find(|f| {
                let c = f
                    .frame
                    .iter()
                    .fold(Vec2::ZERO, |a, p| a + Vec2::new(p[0], p[1]))
                    * 0.25;
                c.x < 200.0
                    && crate::features::polygon_area(&model.face_polygon(f).unwrap_or_default())
                        > 25_000.0
            })
            .expect("door face found");
        let child_panels: Vec<&RoomFace> = model
            .face
            .iter()
            .filter(|f| f.parent.as_deref() == Some(door.id.as_str()))
            .collect();
        assert_eq!(
            child_panels.len(),
            2,
            "expected 2 child panels under door {}, got {child_panels:?} in {:?}",
            door.id,
            model.face
        );

        // Round lamp should carry circle curve metadata.
        let Some(lamp) = model
            .face
            .iter()
            .find(|f| f.curve.as_ref().is_some_and(|c| c.kind == "circle"))
        else {
            panic!(
                "round lamp face missing; suggestions={suggestions:?}; faces={:?}",
                model.face
            );
        };
        assert_eq!(lamp.kind, "lamp");

        // Box, shelf front, and frame should also be present cleanly.
        assert!(model.face.len() >= 7, "faces={:?}", model.face);
    }
}
