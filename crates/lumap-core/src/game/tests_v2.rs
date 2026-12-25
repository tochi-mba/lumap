//! `stage.json` version 2: flat corners, chosen roles, masks, features, the legibility map and
//! the located controller.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::companion::{CellState, CompanionConfig, SafeMap};
use crate::project::demo_project;

#[test]
fn stage_kit_v2_carries_flat_corners_chosen_roles_masks_and_the_controller() {
    let mut p = demo_project();
    p.game.set_surface_role("wall-left", Some("Door"));
    p.game.controller_location = Some(ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([0.5, 0.5]),
        stage_pos: [0.25, 0.6],
        surface_id: Some("wall-left".into()),
        confidence: 0.9,
        by_hand: false,
    });
    let kit = build_stage_kit(&p);
    assert_eq!(kit.version, 2);
    for s in &kit.surfaces {
        assert_eq!(s.corners_flat, flatten_corners(&s.corners));
    }
    let left = kit.surfaces.iter().find(|s| s.id == "wall-left").unwrap();
    assert_eq!(left.role, "door");
    assert!(!left.role_auto);
    let right = kit.surfaces.iter().find(|s| s.id == "wall-right").unwrap();
    assert_eq!(right.role, "wall");
    assert!(right.role_auto);

    // The logo's triangle mask lands inside the logo's own box on the stage.
    let logo = kit.surfaces.iter().find(|s| s.id == "logo").unwrap();
    assert_eq!(logo.masks.len(), 1);
    let mask = &logo.masks[0];
    assert_eq!(mask.points.len(), 3);
    assert_eq!(mask.points_flat.len(), 6);
    let [bx, by, bw, bh] = logo.bounds;
    for [x, y] in &mask.points {
        assert!(
            *x >= bx - 1e-4 && *x <= bx + bw + 1e-4,
            "{x} outside {bx}+{bw}"
        );
        assert!(
            *y >= by - 1e-4 && *y <= by + bh + 1e-4,
            "{y} outside {by}+{bh}"
        );
    }
    assert!(left.masks.is_empty());

    assert!(kit.controller.located);
    assert!((kit.controller.stage_x - 0.25).abs() < 1e-6);
    assert!((kit.controller.stage_y - 0.6).abs() < 1e-6);
    assert_eq!(kit.controller.surface_id, "wall-left");

    let json = kit.to_json_pretty().unwrap();
    for key in [
        "corners_flat",
        "points_flat",
        "room_features",
        "\"controller\"",
        "role_auto",
    ] {
        assert!(json.contains(key), "{key} missing");
    }
    assert!(!json.contains("safe_map"));
    let parsed: StageKit = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, kit);
}

#[test]
fn a_surface_given_the_game_alone_keeps_its_masks_in_its_own_space() {
    let mut p = demo_project();
    p.game.surface_id = Some("logo".into());
    let kit = build_stage_kit(&p);
    assert_eq!(kit.surfaces.len(), 1);
    let pts = &kit.surfaces[0].masks[0].points;
    assert_eq!(pts[0], [0.4, 0.4]);
    assert_eq!(pts[2], [0.5, 0.6]);
    assert!(!kit.controller.located);
}

#[test]
fn surface_roles_fall_back_to_the_name_and_follow_a_rename() {
    let mut p = demo_project();
    assert_eq!(p.game.surface_role("wall-left"), "wall");
    assert_eq!(p.game.surface_role("logo"), "surface");
    // Choosing the role the name suggests anyway keeps nothing.
    p.game.set_surface_role("wall-left", Some("wall"));
    assert!(p.game.surface_roles.is_empty());
    p.game.set_surface_role("logo", Some("portal"));
    assert_eq!(p.game.surface_role("logo"), "portal");
    assert!(!p.game.is_empty());
    let text = p.to_toml().unwrap();
    assert!(text.contains("surface_roles"), "{text}");
    let back = Project::from_toml(&text).unwrap();
    assert_eq!(back.game.surface_role("logo"), "portal");

    p.rename_surface("logo", "badge").unwrap();
    assert_eq!(p.game.surface_role("badge"), "portal");
    assert!(!p.game.surface_roles.contains_key("logo"));
    p.game.set_surface_role("badge", None);
    assert!(p.game.surface_roles.is_empty());
}

#[test]
fn room_features_and_the_safe_map_land_on_the_stage() {
    let p = demo_project();
    let outline = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 0.5),
        Vec2::new(0.0, 0.5),
    ];
    let f = stage_feature(&p, "right", ("ledge-1", "ledge", &outline), false, 1.7);
    assert_eq!(f.output_id, "right");
    assert_eq!(f.outline_flat.len(), 8);
    // The right projector is the right half of the stage.
    assert!((f.outline_flat[0] - 0.5).abs() < 1e-6);
    assert!((f.outline_flat[2] - 1.0).abs() < 1e-6);
    assert!((f.outline_flat[5] - 0.5).abs() < 1e-6);
    assert!((f.score - 1.0).abs() < 1e-6);

    let cfg = CompanionConfig::default();
    let surfaces = vec![("wall-left".to_string(), [0.0, 0.0, 1.0, 1.0])];
    let map = SafeMap::build(&cfg, &surfaces, None, None);
    let spots = map.safe_spots([0.2, 0.2], 3);
    let stage = StageSafeMap::from_safe_map(&p, "left", &map, &spots);
    assert_eq!(stage.width as usize, map.width);
    assert_eq!(stage.height as usize, map.height);
    assert_eq!(stage.cells.len(), map.cells.len());
    assert_eq!(stage.legibility.len(), map.cells.len());
    assert_eq!(stage.spots.len(), spots.len());
    for s in &stage.spots {
        // The left projector is the left half of the stage.
        assert!(s.stage_x >= 0.0 && s.stage_x <= 0.5 + 1e-6, "{}", s.stage_x);
    }
    for c in [
        CellState::Clear,
        CellState::AutoBlur,
        CellState::AutoShadow,
        CellState::AutoClutter,
        CellState::Unmapped,
        CellState::UserDeadZone,
    ] {
        let json = serde_json::to_value(c).unwrap();
        assert_eq!(json.as_str().unwrap(), cell_name(c));
    }
}

#[test]
fn a_version_1_stage_json_still_reads() {
    let v1 = r#"{"version":1,"project_name":"Old","canvas_width":1920,"canvas_height":1080,
        "color_space":"sRGB","spout_sender":"lumap-game","osc_port":9001,
        "surfaces":[{"id":"room","name":"room","output_id":"wall","role":"surface",
        "bounds":[0,0,1,1],"corners":[[0,0],[1,0],[1,1],[0,1]],"aspect_ratio":1.77}]}"#;
    let kit: StageKit = serde_json::from_str(v1).unwrap();
    assert_eq!(kit.version, 1);
    assert!(kit.room_features.is_empty());
    assert!(kit.safe_map.is_none());
    assert!(!kit.controller.located);
    assert!(kit.surfaces[0].masks.is_empty());
    assert_eq!(kit.surfaces[0].corners_flat, [0.0; 8]);
    assert!(!kit.surfaces[0].role_auto);
}

#[test]
fn the_unity_starters_stage_json_is_what_the_atelier_show_exports() {
    // examples/unity-starter/stage.json is the atelier game show's export: when the format
    // or the show changes, export it again (`lumap export-stage examples/atelier-room-game.
    // lumap.toml --out <dir> --complete`) and copy its stage.json over.
    let text = include_str!("../../../../examples/atelier-room-game.lumap.toml");
    let want = build_stage_kit(&Project::from_toml(text).unwrap());
    let file: StageKit = serde_json::from_str(include_str!(
        "../../../../examples/unity-starter/stage.json"
    ))
    .unwrap();
    assert_eq!(file.version, STAGE_KIT_VERSION);
    assert_eq!(
        (
            &file.project_name,
            file.canvas_width,
            file.canvas_height,
            &file.color_space,
            &file.spout_sender,
            file.osc_port,
        ),
        (
            &want.project_name,
            want.canvas_width,
            want.canvas_height,
            &want.color_space,
            &want.spout_sender,
            want.osc_port,
        )
    );
    assert_eq!(file.controller, want.controller);
    assert_eq!(file.controller_location, want.controller_location);
    assert_eq!(file.room_features, want.room_features);
    assert_eq!(file.safe_map, want.safe_map);
    assert_eq!(file.surfaces.len(), want.surfaces.len());
    let near = |a: &[f32], b: &[f32], tol: f32| {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
    };
    for (got, exp) in file.surfaces.iter().zip(&want.surfaces) {
        assert_eq!(
            (&got.id, &got.name, &got.output_id, &got.role, got.role_auto),
            (&exp.id, &exp.name, &exp.output_id, &exp.role, exp.role_auto)
        );
        assert!(near(&got.bounds, &exp.bounds, 1e-5), "{}", got.id);
        assert!(
            near(got.corners.as_flattened(), exp.corners.as_flattened(), 1e-5),
            "{}",
            got.id
        );
        assert!(
            near(&got.corners_flat, &exp.corners_flat, 1e-5),
            "{}",
            got.id
        );
        assert!(
            near(&[got.aspect_ratio], &[exp.aspect_ratio], 1e-4),
            "{}",
            got.id
        );
        assert_eq!(got.masks, exp.masks, "{}", got.id);
    }
}
