use super::*;
use crate::companion::{CompanionConfig, SafeMap};
use std::f32::consts::{FRAC_PI_2, TAU};

#[test]
fn spatial_menu_config_toml_round_trips_with_serde_default() {
    let empty: SpatialMenuConfig = toml::from_str("").unwrap();
    assert_eq!(empty, SpatialMenuConfig::default());
    assert!(empty.is_empty());

    let mut cfg = SpatialMenuConfig {
        enabled: true,
        preferred_modality: ModalityPreference::Hand,
        skin: SpatialMenuSkin::CustomAccent,
        custom_accent: [240, 120, 40],
        backing_opacity: 0.72,
        button_scale: 1.25,
        animation: SpatialMenuAnimation::OrbitSlide,
        reduced_motion: false,
        glyph_style: ControllerGlyphStyle::PlayStation,
        gyro_anchor: GyroMenuAnchor::AnchoredToItem,
        confirm_on_stick_release: true,
        stick_deadzone: 0.25,
        hand_select_mode: HandSelectMode::DwellOrPinch,
        hand_dwell_ms: 850,
        hand_grace_ms: 180,
        hand_auto_dismiss_secs: 3.0,
        haptics: false,
        sound_cues: true,
        bindings: SpatialMenuBindings {
            confirm: GamepadButtonId::West,
            ..Default::default()
        },
    };
    let text = toml::to_string_pretty(&cfg).unwrap();
    let parsed: SpatialMenuConfig = toml::from_str(&text).unwrap();
    assert_eq!(parsed, cfg);

    cfg.reset_defaults();
    assert!(cfg.enabled);
    assert_eq!(cfg.skin, SpatialMenuSkin::MinimalGlass);
    assert_eq!(cfg.bindings, SpatialMenuBindings::default());
}

#[test]
fn a_file_with_the_old_gyro_sensitivity_opens_quietly_and_the_value_is_ignored() {
    let mut text = crate::project::demo_project().to_toml().unwrap();
    text.push_str(
        "\n[spatial_menu]\nenabled = true\nhand_dwell_ms = 850\ngyro_sensitivity = 1.6\n",
    );
    let (mut project, repaired) = Project::from_toml_repaired(&text).unwrap();
    assert!(repaired.is_empty(), "{repaired:?}");
    assert!(project.validate().is_empty());

    let cfg = read_spatial_menu_config(&project);
    let expected = SpatialMenuConfig {
        enabled: true,
        hand_dwell_ms: 850,
        ..Default::default()
    };
    assert_eq!(cfg, expected);

    write_spatial_menu_config(&mut project, &cfg);
    assert!(!project.to_toml().unwrap().contains("gyro_sensitivity"));
}

#[test]
fn wall_buttons_config_round_trips_and_generates_unique_ids() {
    let empty: WallButtonsConfig = toml::from_str("").unwrap();
    assert!(empty.is_empty());

    let mut wb = WallButtonsConfig::default();
    let id1 = wb.fresh_id("Bedside Lamp");
    wb.buttons.push(WallButton {
        id: id1.clone(),
        label: "Bedside Lamp".into(),
        surface_id: "wall-left".into(),
        anchor: [0.22, 0.70],
        icon: WallButtonIcon::Light,
        action: RuleAction::CallWebhook {
            target_id: "ha".into(),
            service: "light.toggle".into(),
            payload_json: "{\"entity_id\":\"light.bedside\"}".into(),
        },
        dwell_ms: 350,
        enabled: true,
    });
    let id2 = wb.fresh_id("Bedside Lamp");
    assert_ne!(id1, id2);

    let text = toml::to_string_pretty(&wb).unwrap();
    let parsed: WallButtonsConfig = toml::from_str(&text).unwrap();
    assert_eq!(parsed, wb);
}

#[test]
fn context_actions_match_target_and_flag_destructive_dismiss() {
    let b = SpatialMenuBindings::default();
    let pin_actions = actions_for_target(
        &MenuTargetKind::MemoryPin {
            id: "keys".into(),
            title: "Grab keys".into(),
            surface_id: "door".into(),
            anchor: [0.5, 0.5],
            has_timer: true,
        },
        &b,
    );
    assert!(pin_actions
        .iter()
        .any(|a| a.kind == MenuActionKind::SnoozePin15m));
    let dismiss = pin_actions
        .iter()
        .find(|a| a.kind == MenuActionKind::DismissPin)
        .unwrap();
    assert!(dismiss.destructive);

    let follower_actions = actions_for_target(
        &MenuTargetKind::Follower {
            id: "primary".into(),
            name: "Main screen".into(),
            surface_id: "wall".into(),
            anchor: [0.5, 0.5],
            pinned: false,
        },
        &b,
    );
    assert!(follower_actions
        .iter()
        .any(|a| a.kind == MenuActionKind::ToggleFollowerPin && a.label == "Pin here"));

    let empty_actions = actions_for_target(
        &MenuTargetKind::EmptyWall {
            surface_id: "wall".into(),
            anchor: [0.4, 0.4],
        },
        &b,
    );
    assert!(empty_actions
        .iter()
        .any(|a| a.kind == MenuActionKind::DropQuickPin));
}

#[test]
fn gamepad_radial_deadzone_and_magnetic_stickiness() {
    // Inside deadzone yields None.
    assert_eq!(select_radial_slice_stick([0.1, 0.1], 0.22, 5, None), None);
    // Pointing straight up selects slice 0 (start_angle = -PI/2).
    let up = gamepad_stick_to_screen(0.0, 0.9);
    let idx = select_radial_slice_stick(up, 0.22, 5, None);
    assert_eq!(idx, Some(0));

    // Slight tremor near the boundary between slice 0 and slice 1 stays sticky on 0.
    let step = TAU / 5.0;
    let boundary_ang = -FRAC_PI_2 + step * 0.52;
    let tremor = [boundary_ang.cos() * 0.9, boundary_ang.sin() * 0.9];
    assert_eq!(select_radial_slice_stick(tremor, 0.22, 5, Some(0)), Some(0));
    // Farther into slice 1 switches cleanly.
    let far_ang = -FRAC_PI_2 + step * 0.95;
    let far = [far_ang.cos() * 0.9, far_ang.sin() * 0.9];
    assert_eq!(select_radial_slice_stick(far, 0.22, 5, Some(0)), Some(1));
}

#[test]
fn gyro_follow_pointer_vs_anchored_and_corner_clamping() {
    let target = MenuTargetKind::MemoryPin {
        id: "p1".into(),
        title: "Tea".into(),
        surface_id: "wall".into(),
        anchor: [0.01, 0.02],
        has_timer: false,
    };
    let mut cfg = SpatialMenuConfig {
        enabled: true,
        gyro_anchor: GyroMenuAnchor::FollowPointer,
        ..Default::default()
    };

    let follow = compute_menu_layout(&LayoutInput {
        target: &target,
        modality: InputModality::GyroPointer,
        config: &cfg,
        pointer_pos: Some([0.60, 0.50]),
        prev_menu_center: Some([0.20, 0.20]),
        follow_lerp: 0.5,
    });
    assert_eq!(follow.mode, MenuLayoutMode::GyroFollowMenu);
    assert!(follow.tether.is_some());
    assert!((follow.menu_center[0] - 0.40).abs() < 1e-4);

    // Corner clamping keeps every tile center inside [0.04..=0.96].
    let corner_follow = compute_menu_layout(&LayoutInput {
        target: &target,
        modality: InputModality::GyroPointer,
        config: &cfg,
        pointer_pos: Some([0.0, 0.0]),
        prev_menu_center: Some([0.0, 0.0]),
        follow_lerp: 1.0,
    });
    assert!(corner_follow.flipped_inward);
    for t in &corner_follow.tiles {
        assert!((WALL_EDGE_MARGIN..=1.0 - WALL_EDGE_MARGIN).contains(&t.center[0]));
        assert!((WALL_EDGE_MARGIN..=1.0 - WALL_EDGE_MARGIN).contains(&t.center[1]));
    }

    cfg.gyro_anchor = GyroMenuAnchor::AnchoredToItem;
    let anchored = compute_menu_layout(&LayoutInput {
        target: &target,
        modality: InputModality::GyroPointer,
        config: &cfg,
        pointer_pos: Some([0.70, 0.70]),
        prev_menu_center: None,
        follow_lerp: 0.5,
    });
    assert!(anchored.tether.is_none());
    assert!(anchored.flipped_inward);
}

#[test]
fn hand_big_buttons_meet_minimum_width_and_margin() {
    let target = MenuTargetKind::EmptyWall {
        surface_id: "wall".into(),
        anchor: [0.5, 0.5],
    };
    let cfg = SpatialMenuConfig {
        enabled: true,
        ..Default::default()
    };
    let layout = compute_menu_layout(&LayoutInput {
        target: &target,
        modality: InputModality::Hand,
        config: &cfg,
        pointer_pos: None,
        prev_menu_center: None,
        follow_lerp: 0.3,
    });
    assert_eq!(layout.mode, MenuLayoutMode::HandBigButtons);
    assert!(!layout.tiles.is_empty());
    for t in &layout.tiles {
        assert!(t.half_size[0] * 2.0 >= MIN_HAND_TILE_WIDTH - 1e-5);
        assert!((WALL_EDGE_MARGIN..=1.0 - WALL_EDGE_MARGIN).contains(&t.center[0]));
        assert!((WALL_EDGE_MARGIN..=1.0 - WALL_EDGE_MARGIN).contains(&t.center[1]));
    }
    let first = &layout.tiles[0];
    assert_eq!(
        hit_test_menu_layout(&layout, first.center, None),
        Some(first.index)
    );
}

#[test]
fn dwell_timer_handles_fill_grace_destructive_cooldown_and_owner_lock() {
    let cfg = DwellConfig {
        dwell_ms: 400,
        grace_ms: 150,
        cooldown_ms: 500,
        auto_dismiss_secs: 2.5,
        destructive_multiplier: 1.5,
    };
    let mut dwell = DwellTimer::new();
    let hand_owner = Some(InputOwner {
        modality: InputModality::Hand,
        device_id: 0,
    });
    let gyro_owner = Some(InputOwner {
        modality: InputModality::GyroPointer,
        device_id: 0,
    });

    // Advance halfway (200 ms / 400 ms = 0.5).
    let out1 = dwell.step(
        DwellStepInput {
            dt_ms: 200,
            hovered_index: Some(0),
            hovered_destructive: false,
            instant_confirm: false,
            hand_present: true,
            owner: hand_owner,
        },
        &cfg,
    );
    assert!((out1.progress - 0.5).abs() < 1e-4);
    assert_eq!(out1.triggered_index, None);

    // Conflicting gyro input cannot hijack active hand owner.
    let hijack = dwell.step(
        DwellStepInput {
            dt_ms: 300,
            hovered_index: Some(2),
            hovered_destructive: false,
            instant_confirm: true,
            hand_present: true,
            owner: gyro_owner,
        },
        &cfg,
    );
    assert_eq!(hijack.triggered_index, None);
    assert_eq!(hijack.active_index, Some(0));

    // One dropped webcam frame (100 ms < 150 ms grace) preserves progress instead of resetting!
    let dropped = dwell.step(
        DwellStepInput {
            dt_ms: 100,
            hovered_index: None,
            hovered_destructive: false,
            instant_confirm: false,
            hand_present: true,
            owner: hand_owner,
        },
        &cfg,
    );
    assert!(dropped.in_grace);
    assert!((dropped.progress - 0.5).abs() < 1e-4);

    // Resume and complete dwell (another 200 ms).
    let fired = dwell.step(
        DwellStepInput {
            dt_ms: 200,
            hovered_index: Some(0),
            hovered_destructive: false,
            instant_confirm: false,
            hand_present: true,
            owner: hand_owner,
        },
        &cfg,
    );
    assert_eq!(fired.triggered_index, Some(0));
    assert_eq!(fired.cooldown_remaining_ms, 500);

    // Anti-double-click cooldown blocks instant confirm for 500 ms.
    let blocked = dwell.step(
        DwellStepInput {
            dt_ms: 250,
            hovered_index: Some(0),
            hovered_destructive: false,
            instant_confirm: true,
            hand_present: true,
            owner: hand_owner,
        },
        &cfg,
    );
    assert_eq!(blocked.triggered_index, None);
    assert!(blocked.cooldown_remaining_ms > 0);

    // Clear cooldown and test destructive + away auto-dismiss in second phase.
    let _ = dwell.step(
        DwellStepInput {
            dt_ms: 300,
            hovered_index: None,
            hovered_destructive: false,
            instant_confirm: false,
            hand_present: true,
            owner: None,
        },
        &cfg,
    );
}

#[test]
fn dwell_timer_destructive_multiplier_and_away_dismiss() {
    let cfg = DwellConfig {
        dwell_ms: 400,
        grace_ms: 150,
        cooldown_ms: 500,
        auto_dismiss_secs: 2.5,
        destructive_multiplier: 1.5,
    };
    let mut dwell = DwellTimer::new();
    let hand_owner = Some(InputOwner {
        modality: InputModality::Hand,
        device_id: 0,
    });

    // Destructive target requires 1.5x (600 ms instead of 400 ms).
    let mid_destr = dwell.step(
        DwellStepInput {
            dt_ms: 450,
            hovered_index: Some(1),
            hovered_destructive: true,
            instant_confirm: false,
            hand_present: true,
            owner: hand_owner,
        },
        &cfg,
    );
    assert!(mid_destr.destructive);
    assert_eq!(mid_destr.triggered_index, None);
    assert!((mid_destr.progress - 0.75).abs() < 1e-4);

    let done_destr = dwell.step(
        DwellStepInput {
            dt_ms: 160,
            hovered_index: Some(1),
            hovered_destructive: true,
            instant_confirm: false,
            hand_present: true,
            owner: hand_owner,
        },
        &cfg,
    );
    assert_eq!(done_destr.triggered_index, Some(1));

    // Away auto-dismiss after 2.5 s without hand.
    let away = dwell.step(
        DwellStepInput {
            dt_ms: 1000,
            hovered_index: None,
            hovered_destructive: false,
            instant_confirm: false,
            hand_present: false,
            owner: None,
        },
        &cfg,
    );
    assert!(!away.auto_dismissed);
    let _ = dwell.step(
        DwellStepInput {
            dt_ms: 1000,
            hovered_index: None,
            hovered_destructive: false,
            instant_confirm: false,
            hand_present: false,
            owner: None,
        },
        &cfg,
    );
    let dismissed = dwell.step(
        DwellStepInput {
            dt_ms: 600,
            hovered_index: None,
            hovered_destructive: false,
            instant_confirm: false,
            hand_present: false,
            owner: None,
        },
        &cfg,
    );
    assert!(dismissed.auto_dismissed);
}

#[test]
fn anim_state_falls_back_to_fade_calm_under_reduced_motion_or_night() {
    let mut anim = MenuAnimState {
        open: true,
        ..Default::default()
    };
    anim.advance(
        0.10,
        MenuAnimInput {
            style: SpatialMenuAnimation::PopSnap,
            calm: false,
            hovered: true,
            clicked: true,
        },
    );
    assert_eq!(anim.effective_animation, SpatialMenuAnimation::PopSnap);
    assert!(anim.click_ripple > 0.5);
    assert!(anim.hover_scale > 1.0);

    // Reduced motion forces FadeCalm and clears ripple/hover scale.
    anim.advance(
        0.10,
        MenuAnimInput {
            style: SpatialMenuAnimation::PopSnap,
            calm: true,
            hovered: true,
            clicked: true,
        },
    );
    assert_eq!(anim.effective_animation, SpatialMenuAnimation::FadeCalm);
    assert_eq!(anim.click_ripple, 0.0);
    assert_eq!(anim.hover_scale, 1.0);

    // Evening Wind-Down calm mode also forces FadeCalm.
    anim.advance(
        0.10,
        MenuAnimInput {
            style: SpatialMenuAnimation::OrbitSlide,
            calm: true,
            hovered: true,
            clicked: false,
        },
    );
    assert_eq!(anim.effective_animation, SpatialMenuAnimation::FadeCalm);
}

#[test]
fn wall_button_safemap_snap_and_unified_hit_test() {
    let map = SafeMap::build(
        &CompanionConfig::default(),
        &[("wall-1".into(), [0.0, 0.0, 1.0, 1.0])],
        None,
        None,
    );
    let btn = WallButton {
        id: "bed-light".into(),
        label: "Lights".into(),
        surface_id: "wall-1".into(),
        anchor: [0.5, 0.5],
        icon: WallButtonIcon::Light,
        action: RuleAction::Ambient { on: false },
        dwell_ms: 350,
        enabled: true,
    };
    let obstacle = PinObstacle {
        label: "light switch".into(),
        position: [0.5, 0.5],
        radius: 0.08,
    };
    let (snapped, nudged, reason) = btn.snap_with_safe_map(&map, &[obstacle]);
    assert!(nudged);
    assert!(reason.is_some());
    assert!((snapped[0] - 0.5).hypot(snapped[1] - 0.5) >= 0.05);

    let surfaces = vec![("wall-1".to_string(), [0.0, 0.0, 1.0, 1.0])];
    assert_eq!(
        hit_test_wall_buttons(&[btn], &surfaces, [0.5, 0.5], 0.08),
        Some(0)
    );
}
