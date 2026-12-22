#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::demo_project;
use lumap_sources::StaticSource;

#[test]
fn game_lightbar_off_clears_the_runtime_override_without_dirtying_the_show_or_its_history() {
    let mut e = Editor::new(demo_project(), None);
    let saved = e.project.game.lightbar;
    assert!(e.game_lightbar_control(&ParamValue::Text("cyan".into())));
    assert_eq!(e.game.dev.osc_lightbar, Some(([56, 189, 248], 0, 0)));
    assert_eq!(e.game.pending_lightbar.take(), Some(([56, 189, 248], 0, 0)));
    assert_eq!(e.eval_lamp(0.0), ([56, 189, 248], 0, 0));
    assert_eq!(e.game.lamp_owner, "Game");
    assert_eq!(e.project.game.lightbar, saved);
    assert!(!e.dirty);
    assert!(!e.history.can_undo());

    // "off" hands the light back to the Room Lamp, still without an edit.
    assert!(e.game_lightbar_control(&ParamValue::Text("off".into())));
    assert_eq!(e.game.dev.osc_lightbar, None);
    e.eval_lamp(0.0);
    assert_ne!(e.game.lamp_owner, "Game");
    assert_eq!(e.project.game.lightbar, saved);
    assert!(!e.dirty);
    assert!(!e.history.can_undo());

    // Every way of letting go, and "black" to hold it dark.
    for release in [
        ParamValue::Bool(false),
        ParamValue::Number(0.0),
        ParamValue::Text("release".into()),
        ParamValue::Text(" Room ".into()),
    ] {
        assert!(e.game_lightbar_control(&ParamValue::Text("red".into())));
        assert!(e.game.dev.osc_lightbar.is_some());
        assert!(e.game_lightbar_control(&release));
        assert_eq!(e.game.dev.osc_lightbar, None, "{release:?}");
    }
    assert!(e.game_lightbar_control(&ParamValue::Text("black".into())));
    assert_eq!(e.game.dev.osc_lightbar, Some(([0, 0, 0], 0, 0)));
    assert!(e.game_lightbar_control(&ParamValue::Bool(true)));
    assert_eq!(e.game.dev.osc_lightbar, Some((saved.rgb, 0, 0)));
    assert!(!e.game_lightbar_control(&ParamValue::Text("nonsense".into())));
    assert!(!e.game_lightbar_control(&ParamValue::Number(f64::NAN)));
    assert_eq!(e.game.dev.osc_lightbar, Some((saved.rgb, 0, 0)));

    // Leaving Game Mode lets go too.
    e.toggle_game_mode(true);
    e.toggle_game_mode(false);
    assert_eq!(e.game.dev.osc_lightbar, None);
}

#[test]
fn a_blackout_darkens_the_games_light_bar() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.game_lightbar_control(&ParamValue::Text("#ff3366".into())));
    e.edit(|p| p.blackout = true);
    assert_eq!(e.eval_lamp(0.0), ([0, 0, 0], 0, 0));
    // The game still holds it for when the blackout ends.
    assert_eq!(e.game.dev.osc_lightbar, Some(([255, 51, 102], 0, 0)));
}

#[test]
fn the_games_light_bar_follows_the_lamp_brightness() {
    assert_eq!(at_brightness([200, 100, 0], 50), [100, 50, 0]);
    assert_eq!(at_brightness([200, 100, 1], 100), [200, 100, 1]);
    assert_eq!(at_brightness([200, 100, 1], 250), [200, 100, 1]);
    assert_eq!(at_brightness([200, 100, 1], 0), [0, 0, 0]);
}

#[test]
fn osc_monitor_keeps_the_newest_lines_and_counts_both_ways() {
    let mut m = OscMonitor::default();
    for i in 0..45 {
        m.note(OscDir::In, &format!("/in/{i}"), String::new());
    }
    for i in 0..3 {
        m.note(OscDir::Out, &format!("/out/{i}"), "1".into());
    }
    assert_eq!(m.lines().count(), MONITOR_LINES);
    assert_eq!(m.received, 45);
    assert_eq!(m.sent, 3);
    // 48 noted, 40 kept: the first kept is the ninth.
    assert_eq!(m.lines().next().unwrap().address, "/in/8");
    let newest = m.lines().next_back().unwrap();
    assert_eq!(newest.address, "/out/2");
    assert_eq!(newest.dir, OscDir::Out);
    m.clear();
    assert_eq!(m.lines().count(), 0);
    assert_eq!(m.received, 45);

    assert_eq!(value_text(&ParamValue::Bool(true)), "true");
    assert_eq!(value_text(&ParamValue::Number(0.5)), "0.5");
    assert_eq!(value_text(&ParamValue::Text("hi".into())), "\"hi\"");
}

#[test]
fn feed_meter_reads_size_and_rate_and_stalls_to_zero() {
    let t0 = Instant::now();
    let mut meter = FeedMeter::default();
    assert_eq!(meter.reading(t0), None);
    meter.observe(None, t0);
    assert_eq!(meter.reading(t0), None);

    // 51 new frames 20 ms apart: 50 frames a second.
    let mut last = None;
    for i in 0..=50u64 {
        let frame = Arc::new(Frame::solid(8, 4, [0, 0, 0, 255]));
        meter.observe(Some(&frame), t0 + Duration::from_millis(i * 20));
        last = Some(frame);
    }
    // The same frame again is not a new one.
    meter.observe(last.as_ref(), t0 + Duration::from_millis(1010));
    let r = meter.reading(t0 + Duration::from_millis(1010)).unwrap();
    assert_eq!((r.width, r.height), (8, 4));
    assert!((r.fps - 50.0).abs() < 0.01, "{}", r.fps);
    // Nothing new for over a second: stalled.
    let stalled = meter.reading(t0 + Duration::from_millis(2500)).unwrap();
    assert!(stalled.fps.abs() < f32::EPSILON);
    assert_eq!(stalled.width, 8);

    // 10 frames a second for 3 seconds: only the last 2 seconds count.
    meter.reset();
    let mut keep = Vec::new();
    for i in 0..=30u64 {
        let frame = Arc::new(Frame::solid(2, 2, [0, 0, 0, 255]));
        meter.observe(Some(&frame), t0 + Duration::from_millis(i * 100));
        keep.push(frame);
    }
    let r = meter.reading(t0 + Duration::from_secs(3)).unwrap();
    assert!((r.fps - 10.0).abs() < 0.01, "{}", r.fps);
}

#[test]
fn the_editor_measures_the_game_feed_while_game_mode_is_on() {
    let mut e = Editor::new(demo_project(), None);
    let now = Instant::now();
    e.game_dev_tick(now);
    assert_eq!(e.game_feed(now), None);
    e.toggle_game_mode(true);
    e.sources.insert(
        GAME_SOURCE_ID.to_string(),
        Box::new(StaticSource(Arc::new(Frame::solid(4, 2, [0, 255, 0, 255])))),
    );
    e.sources.poll();
    e.game_dev_tick(now);
    let r = e.game_feed(now).unwrap();
    assert_eq!((r.width, r.height), (4, 2));
    e.toggle_game_mode(false);
    assert_eq!(e.game_feed(now), None);
}

#[test]
fn export_game_kit_writes_the_kit_and_remembers_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    let report = e.export_game_kit(dir.path(), KitPacks::ALL).unwrap();
    assert!(report.baked_outputs > 0);
    assert!(dir.path().join("baked_warp.json").is_file());
    assert!(dir
        .path()
        .join("unity/urp/LumapBakedWarpURP.shader")
        .is_file());
    assert!(dir.path().join("godot/lumap_baked_warp.gdshader").is_file());
    assert_eq!(e.game_standing().last_export.as_deref(), Some(dir.path()));
    assert!(e.status.contains("Complete Game Kit"), "{}", e.status);
    assert_eq!(e.game.dev.synced.as_deref(), Some(report.json.as_str()));
}

#[test]
fn a_picture_of_the_room_goes_into_the_kit_only_when_asked_and_the_status_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    for o in &mut e.project.outputs {
        (o.width, o.height) = (160, 90);
    }
    let photo = KitPacks {
        room_photo: true,
        ..KitPacks::NONE
    };
    let err = e.export_game_kit(dir.path(), photo).unwrap_err();
    assert_eq!(err.to_string(), "Scan the room first");

    e.scans.put(crate::scan::leaning_scan("left"));
    e.export_game_kit(dir.path(), KitPacks::ALL).unwrap();
    assert!(!dir.path().join("room.jpg").exists());
    assert!(!e.status.contains("photo"), "{}", e.status);

    e.export_game_kit(dir.path(), photo).unwrap();
    assert!(dir.path().join("room.jpg").is_file());
    assert!(!dir.path().join("depth.png").exists());
    assert!(
        e.status.ends_with(", with the room's photo"),
        "{}",
        e.status
    );
    // Left out the next time: the one from before stays, and the status says so.
    let before = std::fs::read(dir.path().join("room.jpg")).unwrap();
    e.export_game_kit(dir.path(), KitPacks::ALL).unwrap();
    assert!(
        e.status
            .contains("An earlier room.jpg is still in that folder"),
        "{}",
        e.status
    );
    assert_eq!(std::fs::read(dir.path().join("room.jpg")).unwrap(), before);
    // One camera saw the room, so there is no depth to give.
    let depth = KitPacks {
        room_depth: true,
        ..KitPacks::NONE
    };
    let err = e.export_game_kit(dir.path(), depth).unwrap_err();
    assert!(err.to_string().contains("second place"), "{err}");

    // A game on a surface of the other projector has no use for this scan.
    e.project.game.surface_id = Some("wall-right".into());
    assert!(e.kit_room_scans().is_empty());
}

#[test]
fn auto_sync_rewrites_stage_json_only_when_the_room_changes() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    let t0 = Instant::now();
    // Nowhere to write yet.
    assert!(!e.set_stage_auto_sync(true));
    assert!(!e.auto_sync_stage(t0));
    e.export_game_kit(dir.path(), KitPacks::NONE).unwrap();
    assert!(e.set_stage_auto_sync(true));

    assert!(!e.auto_sync_stage(t0), "nothing changed");
    e.game_settings(|g| g.set_surface_role("logo", Some("portal")));
    assert!(
        !e.auto_sync_stage(t0 + Duration::from_millis(500)),
        "looks once a second"
    );
    assert!(e.auto_sync_stage(t0 + SYNC_EVERY));
    let json = std::fs::read_to_string(dir.path().join("stage.json")).unwrap();
    assert!(json.contains("\"portal\""), "{json}");
    assert!(!e.auto_sync_stage(t0 + SYNC_EVERY * 2), "written already");

    e.set_stage_auto_sync(false);
    e.game_settings(|g| g.set_surface_role("logo", Some("door")));
    assert!(!e.auto_sync_stage(t0 + SYNC_EVERY * 5));
    let json = std::fs::read_to_string(dir.path().join("stage.json")).unwrap();
    assert!(!json.contains("\"door\""));
}

#[test]
fn a_vision_port_on_lumaps_own_osc_port_is_named() {
    let mut e = Editor::new(demo_project(), None);
    assert_eq!(e.game_osc_clash(), None);
    let port = e.start_ephemeral_osc();
    assert_eq!(e.game_osc_clash(), None);
    e.game_settings(|g| g.osc_port = port);
    let clash = e.game_osc_clash().unwrap();
    assert!(clash.contains(&port.to_string()), "{clash}");
    e.game_settings(|g| g.osc_host = "192.168.1.20".into());
    assert_eq!(e.game_osc_clash(), None);
    e.osc_error = Some("OSC port 9000 is already in use".into());
    assert_eq!(
        e.game_osc_clash().as_deref(),
        Some("OSC port 9000 is already in use")
    );
}
