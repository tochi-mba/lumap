//! The night's own rules, ticked by hand: the switch, falling asleep and the Path Light.

use super::*;
use lumap_core::project::demo_project;

#[test]
fn manual_toggle_and_osc_control_update_night_status_cleanly() {
    let mut e = Editor::new(demo_project(), None);
    assert_eq!(e.night_status().phase, NightPhase::Off);
    assert!(!e.night_status().active);

    assert!(e.night_osc_control(&ParamValue::Bool(true), 1.0));
    let st = e.night_status();
    assert_eq!(st.phase, NightPhase::Manual);
    assert!(st.active);
    assert!(st.transition_slowdown > 1.5);
    assert!(e.effective_project_for_night().is_some());

    assert!(e.night_osc_control(&ParamValue::Bool(false), 2.0));
    assert_eq!(e.night_status().phase, NightPhase::Off);
    assert!(e.effective_project_for_night().is_none());
}

#[test]
fn stillness_in_bed_zone_auto_sleeps_and_dims_smoothly_to_blackout() {
    let mut e = Editor::new(demo_project(), None);
    e.edit_night_mode("Configure sleep", |cfg| {
        cfg.enabled = true;
        cfg.sleep_after_minutes = 1;
        cfg.orientation_sliver = false;
    });
    e.enter_follower_zone("bed", 0.0);

    // At 0s and 30s still awake.
    let s0 = e.tick_night_mode(0.0, Some(22.5));
    assert!(!s0.asleep);
    let s30 = e.tick_night_mode(30.0, Some(22.5));
    assert!(!s30.asleep);
    assert_eq!(s30.sleep_fade, 0.0);

    // At 67.5s (7.5s past 60s stillness threshold): asleep and ~50% faded into blackout.
    let s_mid = e.tick_night_mode(67.5, Some(22.5));
    assert!(s_mid.asleep);
    assert_eq!(s_mid.phase, NightPhase::Asleep);
    assert!(
        s_mid.sleep_fade > 0.3 && s_mid.sleep_fade < 0.7,
        "mid fade={}",
        s_mid.sleep_fade
    );

    // At 80s (20s past threshold): settled at full blackout.
    let s_full = e.tick_night_mode(80.0, Some(22.5));
    assert!(s_full.asleep);
    assert_eq!(s_full.sleep_fade, 1.0);
    let eff = e.effective_project_for_night().unwrap();
    assert!(eff.blackout);
    assert_eq!(eff.master, 0.0);

    // With orientation_sliver = true, blackout stays false so sliver can render.
    e.edit_night_mode("Enable sliver", |cfg| cfg.orientation_sliver = true);
    let eff_sliver = e.effective_project_for_night().unwrap();
    assert!(!eff_sliver.blackout);
}

#[test]
fn path_light_guards_daytime_ramps_under_cap_and_fades_back_to_asleep_blackout() {
    let mut e = Editor::new(demo_project(), None);
    // Guarded stand-up trigger refuses when awake.
    assert!(!e.trigger_standup_path_light_if_asleep(10.0));

    e.edit_night_mode("Configure sleep", |cfg| {
        cfg.enabled = true;
        cfg.sleep_after_minutes = 1;
        cfg.orientation_sliver = false;
    });
    e.enter_follower_zone("bed", 0.0);
    let _ = e.tick_night_mode(0.0, Some(23.5));
    let st = e.tick_night_mode(80.0, Some(23.5));
    assert!(st.asleep);

    assert!(e.trigger_standup_path_light_if_asleep(80.0));
    let mid_in = e.path_light_level(80.75);
    assert!(mid_in > 0.01 && mid_in <= 0.12);
    let hold = e.path_light_level(95.0);
    assert!(hold > 0.09 && hold <= 0.12);
    let mid_out = e.path_light_level(136.0);
    assert!(mid_out > 0.01 && mid_out < hold);
    assert_eq!(e.path_light_level(140.0), 0.0);
}

#[test]
fn path_light_glows_over_an_ambient_look_as_over_the_show() {
    use lumap_core::project::{day_part, Piece};
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    let output = p.surfaces[0].output.clone();
    let mut evening = Piece::new("evening", &surface, &source);
    evening.hours = Some(day_part("evening").unwrap().hours);
    p.ambient.pieces = vec![evening];
    p.ambient.enabled = true;
    p.ambient.fade_seconds = 1.0;
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(21.0 * 3600.0);
    // The scene shown with the editor's Preview on the wall, while editing; the room
    // started live has its own tests (`ambient_night_live_tests.rs`).
    e.ambient_show(true);
    for now in [0.0, 1.0, 2.0, 5.0] {
        e.tick_show(now);
    }
    assert!(e.ambient_look().changes_the_show(), "an ambient look is up");

    e.edit_night_mode("Configure sleep", |cfg| {
        cfg.enabled = true;
        cfg.sleep_after_minutes = 1;
        cfg.orientation_sliver = false;
    });
    e.enter_follower_zone("bed", 10.0);
    let _ = e.tick_night_mode(10.0, Some(21.0));
    assert!(e.tick_night_mode(90.0, Some(21.0)).asleep);
    let asleep = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(
        asleep.post.blackout || asleep.post.master == 0.0,
        "asleep, the wall is dark"
    );

    // Someone gets up: the glow comes up over the ambient look, not black.
    assert!(e.trigger_standup_path_light_if_asleep(90.0));
    e.sources.set_time(100.0);
    assert!(e.path_light_level(100.0) > 0.09);
    let glow = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(!glow.post.blackout);
    assert!(
        glow.post.master > 0.09,
        "the Path Light shows over the ambient look: master {}",
        glow.post.master
    );
}
