use super::*;
use lumap_core::project::demo_project;

/// The camera sees somebody move at `at`, which is where a follower takes its place from.
fn seen_at(e: &mut Editor, at: [f64; 2], now: f64) {
    let cfg = lumap_core::presence::PresenceConfig {
        enabled: true,
        ..Default::default()
    };
    e.ambient.tick_presence(now, 0.5, Some(at), &cfg);
    e.tick_followers(now);
}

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
    seen_at(&mut e, [0.1, 0.5], 2.0);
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
    seen_at(&mut e, [0.9, 0.5], 2.1);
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
fn a_wait_saved_in_an_older_show_does_not_hold_a_follower_back() {
    for wait in [0, 5000] {
        let mut show = demo_project();
        show.followers.dwell_ms = wait;
        let mut e = Editor::new(show, None);
        let id = e.add_follower_slot("Primary", "grid");
        seen_at(&mut e, [0.1, 0.5], 1.0);
        assert_eq!(
            e.follower_current_surface(&id).as_deref(),
            Some("wall-left")
        );

        // It sets off at once, whatever the file says, and is there when the crossfade is over.
        seen_at(&mut e, [0.75, 0.5], 2.0);
        e.tick_followers(2.2);
        assert_eq!(e.follower_surface_weights(&id).len(), 2, "wait {wait}");
        e.tick_followers(2.5);
        assert_eq!(
            e.follower_surface_weights(&id),
            vec![("wall-right".to_string(), 1.0)],
            "wait {wait}"
        );
        assert_eq!(e.project.followers.dwell_ms, wait, "the file keeps it");
    }
}
