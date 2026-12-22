#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::companion::{CellState, CompanionConfig, SafeMap};
use crate::follower::{FollowerConfig, FollowerSlot, ZoneOverride};
use crate::project::{demo_project, Zone};
use crate::room_sound::Layout;
use std::collections::BTreeMap;

#[test]
fn layout_profile_extracts_primary_left_to_right_neighbors_and_zones() {
    let mut p = demo_project();
    p.game.set_surface_role("wall-left", Some("wall"));
    p.game.set_surface_role("wall-right", Some("door"));
    p.followers = FollowerConfig {
        slots: vec![FollowerSlot {
            id: "main".into(),
            name: "Main".into(),
            source: String::new(),
            surfaces: vec!["wall-left".into()],
            pinned_surface: Some("wall-left".into()),
        }],
        zone_overrides: vec![ZoneOverride {
            zone_id: "desk".into(),
            pin_followers: BTreeMap::from([("main".into(), "wall-left".into())]),
            activate_surfaces: vec!["logo".into()],
        }],
        ..FollowerConfig::default()
    };
    p.camera.zones.push(Zone {
        id: "bed".into(),
        points: vec![
            Vec2::new(0.1, 0.2),
            Vec2::new(0.4, 0.2),
            Vec2::new(0.4, 0.6),
            Vec2::new(0.1, 0.6),
        ],
        sensitivity: 1.0,
        kind: crate::project::ZoneKind::Unsaid,
    });

    let kit = build_stage_kit(&p);
    assert_eq!(kit.layout_profile.primary_surface, "wall-left");
    assert!(kit.layout_profile.has_door);
    assert_eq!(kit.layout_profile.minimum_viable_room, "multi_surface");
    assert_eq!(kit.layout_profile.surface_order.len(), 3);
    assert_eq!(kit.layout_profile.surface_order[0], "wall-left");
    assert!(kit.layout_profile.zone_tags.contains(&"desk".to_string()));
    assert!(kit.layout_profile.zone_tags.contains(&"bed".to_string()));
    assert!(kit
        .layout_profile
        .zone_tags
        .contains(&"follower".to_string()));

    let left_desc = kit
        .layout_profile
        .surface_descriptors
        .iter()
        .find(|d| d.id == "wall-left")
        .unwrap();
    assert!(left_desc.role_tags.contains(&"primary_wall".to_string()));

    let json = kit.to_json_pretty().unwrap();
    let round: StageKit = serde_json::from_str(&json).unwrap();
    assert_eq!(round.layout_profile, kit.layout_profile);
}

#[test]
fn playable_bounds_carve_out_safemap_clutter_blur_and_shadows() {
    let p = demo_project();
    let mut kit = build_stage_kit(&p);
    let cfg = CompanionConfig::default();
    let mut map = SafeMap::build(
        &cfg,
        &[("wall-left".into(), [0.0, 0.0, 1.0, 1.0])],
        None,
        None,
    );
    // Mark left half of wall-left as blurred/shadowed so playable_bounds shifts right.
    for row in 0..map.height {
        for col in 0..(map.width / 2) {
            let idx = row * map.width + col;
            map.cells[idx] = if row % 2 == 0 {
                CellState::AutoBlur
            } else {
                CellState::AutoShadow
            };
            map.legibility[idx] = 0.0;
        }
    }
    let spots = map.safe_spots([0.2, 0.2], 2);
    kit.safe_map = Some(StageSafeMap::from_safe_map(&p, "left", &map, &spots));
    kit.room_features.push(StageFeature {
        id: "ledge-1".into(),
        kind: "ledge".into(),
        output_id: "left".into(),
        outline_flat: vec![0.3, 0.5, 0.45, 0.5, 0.45, 0.55, 0.3, 0.55],
        keep_dark: true,
        score: 0.9,
    });

    recompute_layout_profile(&mut kit);
    assert!(kit.layout_profile.has_ledges);
    let left = kit
        .layout_profile
        .surface_descriptors
        .iter()
        .find(|d| d.id == "wall-left")
        .unwrap();
    assert!(
        left.playable_bounds[0] > left.bounds[0],
        "expected left edge trimmed past blurred/shadowed half: {:?} vs {:?}",
        left.playable_bounds,
        left.bounds
    );
    assert!(left.playable_bounds[2] < left.bounds[2]);
    let colliders = generate_ledge_colliders(&kit);
    assert!(colliders
        .iter()
        .any(|c| c.id == "ledge-1" && !c.virtual_fallback));
}

#[test]
fn adapt_game_viewports_handles_zero_one_two_three_and_four_walls_plus_ceiling() {
    // 0 walls -> virtual fallback
    let empty = StageLayoutProfile::default();
    let panes = adapt_game_viewports(&empty, 1.33, 3);
    assert_eq!(panes.len(), 1);
    assert!(panes[0].virtual_fallback);
    assert!(panes[0].aspect_ratio >= 1.32);

    // 1 wall
    let bedroom = single_wall_bedroom_fixture();
    let p1 = adapt_game_viewports(&bedroom.layout_profile, 1.0, 4);
    assert_eq!(p1.len(), 1);
    assert_eq!(p1[0].pane_role, "primary");
    assert!(!p1[0].virtual_fallback);
    assert_eq!(bedroom.layout_profile.minimum_viable_room, "single_wall");
    assert!(generate_ledge_colliders(&bedroom)
        .iter()
        .all(|c| c.virtual_fallback));
    assert_eq!(
        find_by_role_or_fallback(&bedroom, "door")[0].id,
        "wall-main"
    );

    // 2 corner walls + desk
    let corner = l_corner_desk_fixture();
    assert_eq!(corner.layout_profile.minimum_viable_room, "multi_surface");
    assert!(corner.layout_profile.neighbors.iter().any(|n| n.corner));
    let p2 = adapt_game_viewports(&corner.layout_profile, 0.8, 2);
    assert_eq!(p2.len(), 2);

    // 4 walls/surfaces (3 walls + floor) + ceiling
    let mut wrap = wide_dual_projector_fixture();
    let [fx, fy, fw, fh] = [0.32_f32, 0.0, 0.36, 0.05];
    let corners = [[fx, fy], [fx + fw, fy], [fx + fw, fy + fh], [fx, fy + fh]];
    wrap.surfaces.push(StageSurface {
        id: "ceiling-top".into(),
        name: "ceiling-top".into(),
        output_id: "left".into(),
        role: "ceiling".into(),
        role_auto: false,
        bounds: [fx, fy, fw, fh],
        corners,
        corners_flat: flatten_corners(&corners),
        masks: Vec::new(),
        aspect_ratio: 4.0,
    });
    recompute_layout_profile(&mut wrap);
    let p4 = adapt_game_viewports(&wrap.layout_profile, 1.0, 5);
    assert_eq!(p4.len(), 5);
    assert!(p4.iter().any(|v| v.pane_role == "floor"));
    assert!(p4.iter().any(|v| v.pane_role == "ceiling"));
}

#[test]
fn bundled_four_room_fixtures_and_starter_helpers_are_valid() {
    let fixtures = bundled_room_fixture_json();
    assert_eq!(fixtures.len(), 4);
    for (name, json) in &fixtures {
        let Ok(parsed) = serde_json::from_str::<StageKit>(json) else {
            panic!("failed to parse fixture {name}");
        };
        assert_eq!(parsed.version, STAGE_KIT_VERSION);
        assert!(!parsed.surfaces.is_empty(), "{name}");
        assert!(!parsed.layout_profile.primary_surface.is_empty(), "{name}");
        assert!(!parsed.spatial_audio.speakers.is_empty(), "{name}");
    }
    let unity = unity_adaptive_stage_helper();
    for sym in [
        "GetPrimarySurface()",
        "GetSurfacesLeftToRight()",
        "FindByRoleOrFallback",
        "GetBestHudPosition()",
        "GenerateLedgeColliders()",
    ] {
        assert!(unity.contains(sym), "unity missing {sym}");
    }
    assert!(unity_spatial_audio_helper().contains("LumapSpatialAudio"));
    let godot = godot_adaptive_stage_helper();
    for sym in [
        "get_primary_surface()",
        "get_surfaces_left_to_right()",
        "find_by_role_or_fallback",
        "get_best_hud_position()",
        "generate_ledge_colliders()",
    ] {
        assert!(godot.contains(sym), "godot missing {sym}");
    }
    assert!(godot_spatial_audio_helper().contains("LumapAudio"));
    assert!(unreal_adaptive_stage_helper().contains("FLumapSurfaceBounds"));
}

#[test]
fn spatial_audio_matrix_panning_oracle_and_speaker_modes() {
    let p = demo_project();
    let mut kit = build_stage_kit(&p);
    assert_eq!(kit.spatial_audio.channel_mode, "stereo");
    assert_eq!(kit.spatial_audio.speaker_channels, 2);
    assert!(kit.spatial_audio.calibration_warning.is_none());

    // Mono emits an honest warning.
    let mono = Layout::custom(vec![crate::room_sound::Speaker::new("M", 0.0)]);
    apply_spatial_audio(&mut kit, &mono, PointerAudioParams::default());
    assert_eq!(kit.spatial_audio.channel_mode, "mono");
    assert_eq!(kit.spatial_audio.speaker_channels, 1);
    assert!(kit.spatial_audio.calibration_warning.is_some());

    // Surround 5.1 populates 5 speakers + canonical 6-element 5.1 vector.
    apply_spatial_audio(
        &mut kit,
        &Layout::surround_5_1(),
        PointerAudioParams::from_config(&p.followers.grab.gyro_audio),
    );
    assert_eq!(kit.spatial_audio.channel_mode, "surround_5_1");
    assert_eq!(kit.spatial_audio.speaker_channels, 5);
    let left_entry = kit
        .spatial_audio
        .surface_matrix
        .iter()
        .find(|e| e.surface_id == "wall-left")
        .unwrap();
    let right_entry = kit
        .spatial_audio
        .surface_matrix
        .iter()
        .find(|e| e.surface_id == "wall-right")
        .unwrap();
    assert!(left_entry.sound_angle_deg < 0.0);
    assert!(right_entry.sound_angle_deg > 0.0);
    assert!(left_entry.mix_5_1[0] > left_entry.mix_5_1[1]);
    assert!(right_entry.mix_5_1[1] > right_entry.mix_5_1[0]);

    let sfx = resolve_sfx_at(&kit, "brick", "wall-left", 0.25, 0.5, 0.9, 1.1);
    assert_eq!(sfx.surface_id, "wall-left");
    assert!(sfx.pan < -0.3);
    assert!(sfx.gain > 0.5 && sfx.pitch > 1.05);

    let em = resolve_emitter_pos(&Layout::surround_5_1(), "boss", 1.5, 0.0, 1.5, 0.8);
    assert!(em.pan > 0.2);
    assert!(em.place.round > 30.0);

    let (cue, px, py, pgain) = parse_sound_place_spec("portal,0.2,0.8,0.65").unwrap();
    assert_eq!(cue, "portal");
    assert!((px - 0.2).abs() < 1e-6);
    assert!((py - 0.8).abs() < 1e-6);
    assert!((pgain - 0.65).abs() < 1e-6);

    let (addr, args) = pointer_audio_osc_payload(
        0,
        0.9,
        0.2,
        true,
        &PointerAudioParams {
            enabled: true,
            style: "laser_hum".into(),
            gain: 0.7,
            min_hz: 140.0,
            max_hz: 960.0,
            pan_span_deg: 24.0,
        },
        &Layout::stereo(),
    );
    assert_eq!(addr, "/lumap/stage/audio/pointer/0");
    assert_eq!(args.len(), 5);
    assert!(args[0] > 0.7);
    assert!(args[1] > 0.6);
}
