use super::*;
use lumap_core::project::demo_project;
use lumap_core::room_clock::Zone;
use lumap_sources::audio::mixer::ClipDecoder;

#[test]
fn overdue_night_countdown_pins_wait_until_morning() {
    let decoder: ClipDecoder = Arc::new(|_| Err("no files".into()));
    let out = Arc::new(MixedAudioOut::headless(decoder));
    let mut e = Editor::new(demo_project(), None);
    e.use_room_mixer(Arc::clone(&out));
    let wall = e.project.surfaces[0].id.clone();
    e.add_memory_pin(&wall, [0.5, 0.5], "alarm", None, Some(1_000), None)
        .unwrap();
    e.edit_night_mode("Sleep", |c| {
        (
            c.schedule_enabled,
            c.start_hour,
            c.end_hour,
            c.sleep_after_minutes,
        ) = (true, 21, 7, 1);
    });
    e.fixed_clock_secs = Some(3.0 * 3600.0);
    let _ = e.tick_night_mode(0.0, Some(3.0));
    assert!(e.tick_night_mode(80.0, Some(3.0)).asleep);

    // Pin due while asleep at 3 am stays silent and unfired.
    e.tick_rule_clock_at(1_001.0, Some(Zone::fixed(0)), 81.0);
    assert_eq!(out.active_channels(), 0);

    // Morning wakes the room and the waiting pin rings once.
    e.fixed_clock_secs = Some(8.0 * 3600.0);
    e.wake_from_sleep(90.0);
    let _ = e.tick_night_mode(90.5, Some(8.0));
    let _ = e.tick_night_mode(93.0, Some(8.0));
    e.tick_rule_clock_at(1_002.0, Some(Zone::fixed(0)), 93.5);
    assert_eq!(out.active_channels(), 1);
    e.tick_rule_clock_at(1_003.0, Some(Zone::fixed(0)), 94.5);
    assert_eq!(out.active_channels(), 1);
}

#[test]
fn night_restart_bed_motion_morning_fade_and_kind_rules() {
    let mk = |zones: &[&str], mw: bool| {
        let mut e = Editor::new(demo_project(), None);
        e.edit_night_mode("cfg", |c| {
            (
                c.schedule_enabled,
                c.start_hour,
                c.end_hour,
                c.sleep_after_minutes,
            ) = (true, 21, 7, 1);
            c.bed_zones = zones.iter().map(|s| (*s).into()).collect();
            c.movement_wakes_at_night = mw;
        });
        e
    };
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("night-state.toml");
    let mut e1 = mk(&["cama"], false);
    e1.set_night_persist_path(file.clone());
    e1.enter_follower_zone("bed", 0.0);
    let _ = e1.tick_night_mode(0.0, Some(2.0));
    assert!(
        !e1.tick_night_mode(90.0, Some(2.0)).asleep,
        "English 'bed' ignored"
    );
    e1.enter_follower_zone("cama", 100.0);
    let _ = e1.tick_night_mode(100.0, Some(2.0));
    assert!(e1.tick_night_mode(180.0, Some(2.0)).asleep);
    assert_eq!(
        e1.asleep_status_line().as_deref(),
        Some("Asleep until 7:00. Wake it now")
    );
    let mut e2 = mk(&["cama"], true);
    assert!(e2.restore_night_sleep_from(&file, 200.0, Some(3.0)));
    assert!(e2.effective_project_for_night().unwrap().blackout);
    e2.enter_follower_zone("cama", 200.0);
    e2.presence.seeing_someone = true;
    assert!(e2.tick_night_mode(210.0, Some(3.0)).asleep && e2.path_light_level(212.0) == 0.0);
    e2.leave_follower_zone(215.0);
    assert!(e2.tick_night_mode(215.0, Some(3.0)).asleep);
    assert!((0.05..=0.12).contains(&e2.path_light_level(217.0)));
    e2.presence.seeing_someone = false;
    let _ = e2.tick_night_mode(220.0, Some(6.99));
    let _ = e2.tick_night_mode(220.0, Some(7.0));
    let mid = e2.tick_night_mode(250.0, Some(7.01));
    assert!(
        !mid.asleep && (mid.sleep_fade - 0.5).abs() < 0.05,
        "fade={}",
        mid.sleep_fade
    );
    assert!(e2.tick_night_mode(280.0, Some(7.02)).sleep_fade.abs() < 1e-6);
    let mut e3 = mk(&["cama"], false);
    assert!(!e3.restore_night_sleep_from(&file, 300.0, Some(8.0)));
}
