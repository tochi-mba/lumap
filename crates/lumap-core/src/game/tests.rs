#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::*;
use crate::params::{ParamAddress, ParamPatch};
use crate::project::demo_project;

#[test]
fn untouched_game_config_is_omitted_from_toml() {
    let p = demo_project();
    assert!(p.game.is_empty());
    let text = p.to_toml().unwrap();
    assert!(!text.contains("[game]"), "{text}");
}

#[test]
fn old_toml_without_game_loads_with_defaults() {
    let text = demo_project().to_toml().unwrap();
    let loaded = Project::from_toml(&text).unwrap();
    assert_eq!(loaded.game, GameConfig::default());
    assert!(!loaded.game.enabled);
    assert_eq!(loaded.game.spout_sender, DEFAULT_SPOUT_SENDER);
    assert_eq!(loaded.game.osc_port, DEFAULT_OSC_PORT);
    assert!(loaded.game.fallback_to_ambient);
    assert!(loaded.game.keep_game_focus);
    assert!(loaded.game.stream_vision);
}

#[test]
fn game_config_round_trips_and_answers_params() {
    let mut p = demo_project();
    p.game.enabled = true;
    p.game.spout_sender = "unity-wall".into();
    p.game.surface_id = Some("wall-left".into());
    p.game.osc_port = 9123;
    let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(back.game, p.game);

    p.apply_patch(&ParamPatch {
        address: ParamAddress::parse("/game/enabled").unwrap(),
        value: ParamValue::Bool(false),
    })
    .unwrap();
    p.apply_patch(&ParamPatch {
        address: ParamAddress::parse("/game/osc_port").unwrap(),
        value: ParamValue::Number(9200.0),
    })
    .unwrap();
    p.apply_patch(&ParamPatch {
        address: ParamAddress::parse("/game/spout_sender").unwrap(),
        value: ParamValue::Text(" godot-game ".into()),
    })
    .unwrap();
    assert_eq!(
        p.get_param(&ParamAddress::parse("/game/enabled").unwrap()),
        Some(ParamValue::Bool(false))
    );
    assert_eq!(
        p.get_param(&ParamAddress::parse("/game/osc_port").unwrap()),
        Some(ParamValue::Number(9200.0))
    );
    assert_eq!(
        p.get_param(&ParamAddress::parse("/game/spout_sender").unwrap()),
        Some(ParamValue::Text("godot-game".into()))
    );
}

#[test]
fn build_stage_kit_maps_multi_projector_demo_and_json_round_trips() {
    let p = demo_project();
    let kit = build_stage_kit(&p);
    assert_eq!(kit.version, STAGE_KIT_VERSION);
    assert_eq!(kit.canvas_width, 3840);
    assert_eq!(kit.canvas_height, 1080);
    assert_eq!(kit.color_space, "sRGB");
    assert_eq!(kit.surfaces.len(), p.surfaces.len());

    let left = kit.surfaces.iter().find(|s| s.id == "wall-left").unwrap();
    assert_eq!(left.role, "wall");
    assert!(left.bounds[0] >= 0.0 && left.bounds[0] < 0.1);
    assert!(left.bounds[2] > 0.4 && left.bounds[2] <= 0.5);
    assert!(left.aspect_ratio > 1.5 && left.aspect_ratio < 2.2);

    let right = kit.surfaces.iter().find(|s| s.id == "wall-right").unwrap();
    assert!(right.bounds[0] >= 0.49);

    let json = kit.to_json_pretty().unwrap();
    let parsed: StageKit = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, kit);
}

#[test]
fn with_game_maps_surfaces_to_spout_source_and_preserves_original() {
    let mut p = demo_project();
    p.game.enabled = true;
    let game_proj = p.with_game(GAME_SOURCE_ID);
    assert_eq!(game_proj.surfaces.len(), p.surfaces.len());
    assert!(game_proj
        .surfaces
        .iter()
        .all(|s| s.source == GAME_SOURCE_ID && s.visible && s.opacity == 1.0));
    // Left surface should sample the left half via source_quad; right surface the right half.
    let left_quad = game_proj.surfaces[0].source_quad.unwrap();
    let right_quad = game_proj.surfaces[1].source_quad.unwrap();
    assert!(left_quad[0].x < 0.1 && left_quad[1].x <= 0.51);
    assert!(right_quad[0].x >= 0.49 && right_quad[1].x <= 1.0);

    // Single surface target uses full [0, 1] crop and no source_quad override.
    p.game.surface_id = Some("logo".into());
    let single = p.with_game(GAME_SOURCE_ID);
    assert_eq!(single.surfaces.len(), 1);
    assert_eq!(single.surfaces[0].id, "logo");
    assert_eq!(single.surfaces[0].crop, Crop::default());
    assert_eq!(single.surfaces[0].source_quad, None);
}

#[test]
fn with_builtin_game_adds_stage_backdrop_when_no_full_wall_surface_exists() {
    let mut p = demo_project();
    p.game.enabled = true;
    // Shrink every surface so none covers the full wall.
    for s in &mut p.surfaces {
        s.warp = WarpKind::Quad(crate::warp::Quad {
            corners: [
                Vec2::new(0.1, 0.1),
                Vec2::new(0.35, 0.1),
                Vec2::new(0.35, 0.35),
                Vec2::new(0.1, 0.35),
            ],
        });
    }
    assert_eq!(p.with_game(GAME_SOURCE_ID).surfaces.len(), p.surfaces.len());
    let builtin = p.with_builtin_game(GAME_SOURCE_ID);
    assert!(builtin.surfaces.len() > p.surfaces.len());
    assert!(builtin
        .surfaces
        .iter()
        .any(|s| s.id.starts_with("__game-stage-")
            && s.z == i32::MIN
            && s.source == GAME_SOURCE_ID));

    // Each backdrop is cut away under the surfaces of its own projector: one on the left,
    // two on the right, and nowhere else.
    let backdrop = |output: &str| {
        let id = format!("__game-stage-{output}");
        builtin.surfaces.iter().find(|s| s.id == id).unwrap()
    };
    assert_eq!(backdrop("left").masks.len(), 1);
    assert_eq!(backdrop("right").masks.len(), 2);
    for output in ["left", "right"] {
        let shown = |x: f64, y: f64| {
            backdrop(output)
                .masks
                .iter()
                .map(|hole| hole.coverage(Vec2::new(x, y)))
                .product::<f64>()
        };
        assert!(shown(0.225, 0.225) < 1e-9, "under the surface");
        assert!((shown(0.7, 0.7) - 1.0).abs() < 1e-9, "on the open wall");
    }
    // The mapped surfaces themselves are as the room made them.
    assert!(builtin
        .surfaces
        .iter()
        .filter(|s| !s.id.starts_with("__game-stage-"))
        .all(|s| s.masks == p.surface(&s.id).unwrap().masks));

    // A projector a surface already covers has no backdrop, and so no holes.
    let whole = demo_project().with_builtin_game(GAME_SOURCE_ID);
    assert!(whole.surfaces.iter().all(|s| s.id != "__game-stage-right"));
}

#[test]
fn stage_template_renders_valid_rgba_buffer() {
    let kit = build_stage_kit(&demo_project());
    let (w, h, rgba) = render_stage_template_rgba(&kit);
    assert!(w >= 640 && h >= 360);
    assert_eq!(rgba.len(), (w * h * 4) as usize);
    // Should contain at least one Signal-orange outline pixel.
    assert!(rgba
        .chunks_exact(4)
        .any(|px| px[0] > 200 && px[1] > 80 && px[2] < 80));
}

#[test]
fn a_game_surface_that_cannot_show_the_game_falls_back_to_the_whole_stage() {
    let mut p = demo_project();
    let stage = build_stage_kit(&p);
    assert_eq!(p.game_surface(), None);

    p.game.surface_id = Some("wall-left".into());
    assert_eq!(p.game_surface(), Some("wall-left"));
    let alone = build_stage_kit(&p);
    assert_eq!(alone.surfaces.len(), 1);
    assert_eq!(alone.surfaces[0].bounds, [0.0, 0.0, 1.0, 1.0]);
    let game = crate::arcade::RoomBreaker::from_stage_kit(&alone);
    assert!(game.hud().bricks_left > 0, "the one surface gets bricks");

    // A name left over from a deleted surface: the whole stage, as validation says.
    p.game.surface_id = Some("gone".into());
    assert_eq!(p.game_surface(), None);
    let fallback = build_stage_kit(&p);
    assert_eq!(fallback.surfaces.len(), stage.surfaces.len());
    let drawn = p.with_builtin_game(GAME_SOURCE_ID);
    assert!(
        drawn.surfaces.len() >= stage.surfaces.len(),
        "every surface still shows the game"
    );
    assert_eq!(
        crate::arcade::RoomBreaker::from_stage_kit(&fallback).frame_size(),
        crate::arcade::RoomBreaker::from_stage_kit(&stage).frame_size()
    );
    assert!(p.validate().iter().any(|i| i.message.contains("\"gone\"")));

    // A surface on a projector that is switched off cannot show it either.
    p.game.surface_id = Some("wall-left".into());
    p.outputs[0].enabled = false;
    assert_eq!(p.game_surface(), None);
}

#[test]
fn a_canvas_point_is_placed_along_the_games_picture() {
    let mut p = demo_project();
    // Two projectors side by side: the middle of each is a quarter and three quarters along.
    let left = game_picture_x(&p, "left", [0.5, 0.5]).unwrap();
    let right = game_picture_x(&p, "right", [0.5, 0.5]).unwrap();
    assert!((left - 0.25).abs() < 1e-6 && (right - 0.75).abs() < 1e-6);
    assert_eq!(game_picture_x(&p, "left", [f64::NAN, 0.5]), None);

    // The game alone on the leaning left wall: its corners are the picture's ends.
    p.game.surface_id = Some("wall-left".into());
    let first = game_picture_x(&p, "left", [0.05, 0.08]).unwrap();
    let last = game_picture_x(&p, "left", [0.98, 0.04]).unwrap();
    assert!(first < 0.01 && last > 0.99, "{first} {last}");
    let middle = game_picture_x(&p, "left", [0.5, 0.5]).unwrap();
    assert!(middle > 0.3 && middle < 0.7, "{middle}");
    // Outside the wall is held to its edge, and the other projector steers nothing.
    assert_eq!(game_picture_x(&p, "left", [0.0, 0.5]), Some(0.0));
    assert_eq!(game_picture_x(&p, "right", [0.5, 0.5]), None);
    // The height too, for a cursor that goes anywhere on the wall.
    let [_, top] = game_picture_point(&p, "left", [0.05, 0.08]).unwrap();
    let [_, low] = game_picture_point(&p, "left", [0.5, 0.99]).unwrap();
    assert!(top < 0.01 && low > 0.9, "{top} {low}");
    assert_eq!(game_picture_point(&p, "right", [0.5, 0.5]), None);
    assert_eq!(game_picture_point(&p, "left", [0.5, f64::INFINITY]), None);
    p.game.surface_id = None;
    let [x, y] = game_picture_point(&p, "right", [0.5, 0.25]).unwrap();
    assert!(
        (x - 0.75).abs() < 1e-6 && (y - 0.25).abs() < 1e-6,
        "{x} {y}"
    );
}

#[test]
fn difficulty_is_chill_for_old_and_new_shows_and_a_game_parameter() {
    use crate::arcade::Difficulty;
    assert_eq!(GameConfig::default().difficulty, Difficulty::Chill);
    // A show saved before there was a difficulty, with its own [game] table, plays Chill.
    let mut old = demo_project();
    old.game.vibration_percent = 40;
    let text = old.to_toml().unwrap();
    assert!(
        text.contains("[game]") && !text.contains("difficulty"),
        "{text}"
    );
    let loaded = Project::from_toml(&text).unwrap();
    assert_eq!(loaded.game.difficulty, Difficulty::Chill);

    let address = ParamAddress::parse("/game/difficulty").unwrap();
    let set = |p: &mut Project, value: ParamValue| {
        p.apply_patch(&ParamPatch {
            address: address.clone(),
            value,
        })
    };
    let mut p = demo_project();
    assert_eq!(
        p.get_param(&address),
        Some(ParamValue::Text("chill".into()))
    );
    set(&mut p, ParamValue::Text("Normal".into())).unwrap();
    assert_eq!(p.game.difficulty, Difficulty::Normal);
    set(&mut p, ParamValue::Number(2.0)).unwrap();
    assert_eq!(p.game.difficulty, Difficulty::Arcade);
    assert!(set(&mut p, ParamValue::Text("impossible".into())).is_err());
    assert_eq!(p.game.difficulty, Difficulty::Arcade);
    // Kept with the show when it is not Chill.
    let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(back.game.difficulty, Difficulty::Arcade);
}
