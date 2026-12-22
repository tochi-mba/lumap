use super::*;
use lumap_core::project::demo_project;

#[test]
fn zone_presets_crossfade_smoothly_without_restarting_sources() {
    let mut e = Editor::new(demo_project(), None);
    let initial_epoch = e.sources_epoch;
    let id = e.add_follower_slot("Main screen", "grid");
    assert_eq!(
        e.sources_epoch, initial_epoch,
        "adding follower must not reopen sources"
    );

    e.apply_zone_preset(ZonePreset::Desk, "wall-left", vec!["logo".into()]);
    e.apply_zone_preset(ZonePreset::Kitchen, "wall-right", Vec::new());
    e.apply_zone_preset(ZonePreset::Bed, "wall-left", Vec::new());

    // Enter desk -> starts on wall-left, wakes logo.
    e.enter_follower_zone("desk", 0.0);
    e.tick_followers(0.5);
    assert_eq!(
        e.follower_current_surface(&id).as_deref(),
        Some("wall-left")
    );
    assert!(e
        .follower_activated_surfaces()
        .iter()
        .any(|(s, w)| s == "logo" && *w > 0.9));

    // Enter kitchen -> crossfades smoothly over default 400 ms (300..=500 ms) without source restart.
    e.enter_follower_zone("kitchen", 1.0);
    e.tick_followers(1.2);
    let mid_weights = e.follower_surface_weights(&id);
    assert_eq!(
        mid_weights.len(),
        2,
        "mid-crossfade should blend two surfaces: {mid_weights:?}"
    );
    let left_w = mid_weights.iter().find(|x| x.0 == "wall-left").unwrap().1;
    let right_w = mid_weights.iter().find(|x| x.0 == "wall-right").unwrap().1;
    assert!((left_w - 0.5).abs() < 1e-5 && (right_w - 0.5).abs() < 1e-5);

    // At 1.45s (past 400 ms), settled completely on wall-right.
    e.tick_followers(1.45);
    assert_eq!(
        e.follower_surface_weights(&id),
        vec![("wall-right".to_string(), 1.0)]
    );
    assert_eq!(
        e.sources_epoch, initial_epoch,
        "source playback must never restart"
    );

    // Leave zone -> returns to follow-me mode and moves cleanly to left when position moves left.
    e.leave_follower_zone(2.0);
    e.feed_follower_position(Some([0.1, 0.5]), 2.0);
    e.tick_followers(2.2);
    assert_eq!(e.follower_surface_weights(&id).len(), 2);
    e.tick_followers(2.5);
    assert_eq!(
        e.follower_current_surface(&id).as_deref(),
        Some("wall-left")
    );
}

#[test]
fn pin_here_locks_follower_across_zone_transitions_until_unpinned() {
    let mut e = Editor::new(demo_project(), None);
    let id = e.add_follower_slot("Companion", COMPANION_SOURCE_ID);
    e.apply_zone_preset(ZonePreset::Desk, "wall-left", Vec::new());
    e.apply_zone_preset(ZonePreset::Kitchen, "wall-right", Vec::new());
    e.apply_zone_preset(ZonePreset::Bed, "wall-left", Vec::new());

    e.enter_follower_zone("bed", 0.0);
    e.tick_followers(0.5);
    assert_eq!(
        e.follower_current_surface(&id).as_deref(),
        Some("wall-left")
    );

    // Global Pin here via OSC helper locks onto wall-left.
    assert!(e.follower_osc_control(&[&id, "pin"], &ParamValue::Bool(true), 1.0));
    assert!(e.any_follower_pinned());

    // Moving into kitchen zone or changing position does not move pinned follower.
    e.enter_follower_zone("kitchen", 2.0);
    e.feed_follower_position(Some([0.9, 0.5]), 2.1);
    e.tick_followers(3.0);
    assert_eq!(
        e.follower_current_surface(&id).as_deref(),
        Some("wall-left")
    );

    // Unpinning returns it to the active zone's surface (kitchen -> wall-right).
    assert!(e.follower_osc_control(&[&id, "pin"], &ParamValue::Bool(false), 3.5));
    e.tick_followers(4.0);
    assert_eq!(
        e.follower_current_surface(&id).as_deref(),
        Some("wall-right")
    );
}

#[test]
fn dwell_prevents_jitter_on_brief_zone_glance() {
    let mut e = Editor::new(demo_project(), None);
    e.project.camera.zones.push(lumap_core::project::Zone {
        id: "desk".into(),
        points: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(0.4, 0.0),
            Vec2::new(0.4, 1.0),
            Vec2::new(0.0, 1.0),
        ],
        sensitivity: 1.0,
        kind: lumap_core::project::ZoneKind::Unsaid,
    });
    let id = e.add_follower_slot("Primary", "grid");
    e.edit_followers("Set dwell", |cfg| cfg.dwell_ms = 500);
    e.apply_zone_preset(ZonePreset::Desk, "wall-right", Vec::new());

    // Brief glance into desk zone for 200 ms does not trigger zone snap.
    e.feed_follower_position(Some([0.2, 0.5]), 1.0);
    e.feed_follower_position(Some([0.2, 0.5]), 1.2);
    assert_eq!(e.follower_active_zone(), None);
    assert_eq!(
        e.follower_current_surface(&id).as_deref(),
        Some("wall-left")
    );

    // Sustained dwell >= 500 ms snaps into desk zone.
    e.feed_follower_position(Some([0.2, 0.5]), 1.6);
    assert_eq!(e.follower_active_zone().as_deref(), Some("desk"));
    e.tick_followers(2.1);
    assert_eq!(
        e.follower_current_surface(&id).as_deref(),
        Some("wall-right")
    );
}
