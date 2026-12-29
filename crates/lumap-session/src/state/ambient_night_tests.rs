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

#[test]
fn hand_set_wind_down_ends_after_end_hour_fading_smoothly_and_clears_room_file() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    let mut e = Editor::new(demo_project(), None);
    e.use_room_file(file.clone());
    assert!(!e.project.night_mode.schedule_enabled);
    assert_eq!(e.project.night_mode.end_hour, 7);
    assert_eq!(e.project.night_mode.ramp_minutes, 30);

    e.fixed_clock_secs = Some(22.0 * 3600.0);
    assert!(e.set_night_mode(true));
    assert!(e.project.night_mode.enabled);
    let undo_before = e.history.undo_len();

    // Still on through the night (23:00..=03:00..=06:59).
    let mut t = 10.0;
    for h in [23.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 6.9] {
        e.fixed_clock_secs = Some(h * 3600.0);
        t += 60.0;
        let st = e.tick_night_mode(t, Some(h));
        assert!(e.project.night_mode.enabled, "still on at {h}");
        assert!((st.max_luminance - 0.55).abs() < 1e-5, "ceiling at {h}");
    }

    // Crossing 7:00 switches it off without touching undo and clears the room file.
    e.fixed_clock_secs = Some(7.0 * 3600.0);
    t += 60.0;
    let at_end = e.tick_night_mode(t, Some(7.0));
    assert!(!e.project.night_mode.enabled);
    assert!(e.remote_dirty);
    assert_eq!(e.history.undo_len(), undo_before);
    assert!(
        (at_end.max_luminance - 0.55).abs() < 1e-5,
        "no jump at 7:00"
    );
    e.flush_disk_writer();

    let mut restarted = Editor::new(demo_project(), None);
    let _ = restarted.use_room_file(file.clone());
    assert!(!restarted.project.night_mode.enabled);
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(
        !saved.contains("enabled = true"),
        "room file still held enabled: {saved}"
    );

    // Ceiling rises smoothly over 30 minutes with no step larger than the schedule's own.
    let sched_max_step = (1.0 - 0.55) * 1.5 * 60.0 / 1800.0;
    let mut prev_lum = at_end.max_luminance;
    for _ in 0..30 {
        t += 60.0;
        let st = e.tick_night_mode(t, Some(7.0));
        let step = st.max_luminance - prev_lum;
        assert!(step >= -1e-6, "ceiling fell by {step}");
        assert!(
            step <= sched_max_step + 1e-5,
            "step {step} exceeded schedule max {sched_max_step}"
        );
        prev_lum = st.max_luminance;
    }
    let done = e.night_status();
    assert_eq!(done.phase, NightPhase::Off);
    assert!(!done.active);
    assert!((done.max_luminance - 1.0).abs() < 1e-5);
}

#[test]
fn held_hour_and_large_or_backward_clock_jumps_do_not_end_hand_set_wind_down() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    let mut e = Editor::new(demo_project(), None);
    e.use_room_file(file.clone());
    e.fixed_clock_secs = Some(22.0 * 3600.0);
    assert!(e.set_night_mode(true));

    // A held preview hour past end_hour changes nothing because tick_night_mode reads known_hour.
    let _ = e.tick_night_mode(10.0, Some(12.0));
    assert!(e.project.night_mode.enabled);
    e.flush_disk_writer();
    let mut check = Editor::new(demo_project(), None);
    check.use_room_file(file);
    assert!(check.project.night_mode.enabled);

    // Large forward jump (computer sleep from 22:00 to 10:00) is ignored.
    e.fixed_clock_secs = Some(10.0 * 3600.0);
    let _ = e.tick_night_mode(20.0, Some(10.0));
    assert!(e.project.night_mode.enabled);

    // Backward jump (clock adjusted back across end_hour) is ignored.
    e.fixed_clock_secs = Some(7.1 * 3600.0);
    let _ = e.tick_night_mode(30.0, Some(7.1));
    e.fixed_clock_secs = Some(6.9 * 3600.0);
    let _ = e.tick_night_mode(40.0, Some(6.9));
    assert!(e.project.night_mode.enabled);
}

#[test]
fn turning_on_right_at_end_hour_after_being_off_stays_on() {
    let mut e = Editor::new(demo_project(), None);
    e.fixed_clock_secs = Some(6.9 * 3600.0);
    let _ = e.tick_night_mode(0.0, Some(6.9));
    e.fixed_clock_secs = Some(7.0 * 3600.0);
    assert!(e.set_night_mode(true));
    assert!(e.project.night_mode.enabled);
    assert_eq!(e.night_status().phase, NightPhase::Manual);
}

#[test]
fn kept_night_standup_card_fires_through_presence_only_when_safe() {
    use crate::state::ambient_presence::PresenceReading;
    use lumap_core::bedside_dock::{MAX_PATH_LIGHT_LUMINANCE, NIGHT_STANDUP_PRESET_ID};
    use lumap_core::rules::remap::RuleTargets;
    use lumap_core::rules::suggest::{suggest_for_room, RoomCapabilities};

    let setup = |wake_on: bool| {
        let mut p = demo_project();
        p.ambient.presence.enabled = true;
        p.ambient.presence.wake_secs = 0.0;
        let mut e = Editor::new(p, None);
        e.edit_night_mode("Configure night", |cfg| {
            cfg.enabled = true;
            cfg.sleep_after_minutes = 1;
            cfg.orientation_sliver = false;
            cfg.movement_wakes_at_night = wake_on;
        });
        let sug = suggest_for_room(&e.project, &RoomCapabilities::from_project(&e.project));
        let card = sug
            .featured
            .iter()
            .find(|c| c.id == NIGHT_STANDUP_PRESET_ID)
            .unwrap();
        let rule = card.build_rule(&[0], 0, &RuleTargets::of(&e.project));
        let _ = e.keep_suggested_rule(rule);
        e
    };

    let move_now = PresenceReading {
        motion: 0.8,
        at: Some([0.5, 0.5]),
    };

    // Asleep at night with switch ON: person appearing via presence triggers warm glow <= cap.
    let mut e = setup(true);
    let _ = e.tick_night_mode(0.0, Some(23.5));
    let _ = e.tick_night_mode(80.0, Some(23.5));
    assert!(e.night_status().asleep);
    e.feed_presence(81.0, Some(move_now));
    let _ = e.tick_night_mode(81.0, Some(23.5));
    let glow = e.path_light_level(85.0);
    assert!(
        glow > 0.01 && glow <= MAX_PATH_LIGHT_LUMINANCE,
        "glow={glow}"
    );

    // With switch OFF: no glow even when asleep and moving.
    let mut off = setup(false);
    let _ = off.tick_night_mode(0.0, Some(23.5));
    let _ = off.tick_night_mode(80.0, Some(23.5));
    assert!(off.night_status().asleep);
    off.feed_presence(81.0, Some(move_now));
    let _ = off.tick_night_mode(81.0, Some(23.5));
    assert_eq!(off.path_light_level(85.0), 0.0);

    // Under Blackout: no glow.
    let mut dark = setup(true);
    let _ = dark.tick_night_mode(0.0, Some(23.5));
    let _ = dark.tick_night_mode(80.0, Some(23.5));
    dark.project.blackout = true;
    dark.feed_presence(81.0, Some(move_now));
    let _ = dark.tick_night_mode(81.0, Some(23.5));
    assert_eq!(dark.path_light_level(85.0), 0.0);

    // By day (awake, night mode off): no glow.
    let mut day = setup(true);
    day.edit_night_mode("Day", |cfg| cfg.enabled = false);
    day.feed_presence(10.0, Some(move_now));
    let _ = day.tick_night_mode(10.0, Some(13.0));
    assert_eq!(day.path_light_level(15.0), 0.0);

    // In a live show: no glow.
    let mut live = setup(true);
    live.show_mode = true;
    live.feed_presence(81.0, Some(move_now));
    let _ = live.tick_night_mode(81.0, Some(23.5));
    assert_eq!(live.path_light_level(85.0), 0.0);
}
