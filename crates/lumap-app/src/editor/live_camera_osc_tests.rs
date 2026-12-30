//! Tests for Vision OSC forwarding and bridge hand index isolation.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::editor::Editor;
use lumap_core::companion::{CellState, CompanionConfig, FollowCameraMode, SafeMap};
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{CameraBackend, CaptureSettings, FakeCamera};
use lumap_sources::live_input::depth_bridge::{send_tcp_frame, DepthBridgeReceiver};
use lumap_vision::depth_input::{
    encode_depth_frame, DepthMaskFrame, SensorKind, WATCHDOG_TIMEOUT_SECS,
};
use std::net::UdpSocket;
use std::sync::Arc;
use std::time::Duration;

fn sample_hand(x: f32, y: f32, pinch: bool) -> HandOscSample {
    HandOscSample {
        cam_x: x,
        cam_y: y,
        stage_x: x,
        stage_y: y,
        pinch,
        z_m: 0.0,
        confidence: 0.92,
    }
}

#[test]
fn emits_multi_hand_zero_one_and_caps_at_twelve_with_compatible_prefixes() {
    let mut tracker = OscStreamTracker::default();
    let many: Vec<HandOscSample> = (0..15)
        .map(|i| sample_hand(i as f32 * 0.05, 0.5, i % 2 == 0))
        .collect();
    let pkts = tracker.build_packets(&many, &[], None);
    // 12 hands * 2 addresses (/lumap/hand/<n> and /lumap/stage/hand/<n>).
    assert_eq!(pkts.len(), 24);
    assert_eq!(pkts[0].0, "/lumap/hand/0");
    assert_eq!(pkts[0].1.len(), 6);
    assert!((pkts[0].1[0] - 0.0).abs() < 1e-6);
    assert!((pkts[0].1[1] - 0.5).abs() < 1e-6);
    assert!((pkts[0].1[2] - 1.0).abs() < 1e-6);
    assert!((pkts[0].1[3] - 1.0).abs() < 1e-6);
    assert_eq!(pkts[1].0, "/lumap/stage/hand/0");
    assert_eq!(pkts[2].0, "/lumap/hand/1");
    assert_eq!(pkts[3].0, "/lumap/stage/hand/1");
    assert_eq!(pkts[22].0, "/lumap/hand/11");
    assert!(pkts.iter().all(|(a, _)| !a.ends_with("/12")));

    // Dropping to 1 hand emits zeroed `seen = 0` once for gone indices 1..12.
    let gone = tracker.build_packets(&[sample_hand(0.25, 0.75, false)], &[], None);
    assert_eq!(gone.iter().filter(|(a, _)| a == "/lumap/hand/1").count(), 1);
    let gone_hand_1 = gone.iter().find(|(a, _)| a == "/lumap/hand/1").unwrap();
    assert_eq!(gone_hand_1.1, vec![0.0; 6]);
}

#[test]
fn emits_unified_stage_touch_and_smoothed_viewer_pose() {
    let mut tracker = OscStreamTracker::default();
    let two_cam = StageTouchEvent::from_two_camera_touch(
        "box",
        TouchState::Touch {
            u: 0.4,
            v: 0.6,
            distance_m: 0.015,
        },
    )
    .unwrap();
    let dwell = StageTouchEvent::from_dwell("btn", 0.1, 0.2, 0.95, true);
    let shadow = StageTouchEvent::from_shadow_touch("wall", 0.8, 0.3, 0.85, true);
    let pose = BridgeViewerPose {
        x: 1.0,
        y: 1.6,
        z: 2.5,
        yaw: 0.2,
        pitch: -0.1,
        seen: true,
    };
    let pkts = tracker.build_packets(&[], &[two_cam, dwell, shadow], Some(pose));
    let box_touch = pkts
        .iter()
        .find(|(a, _)| a == "/lumap/stage/touch/box")
        .unwrap();
    assert_eq!(box_touch.1, vec![0.4, 0.6, 0.015, 1.0]);
    assert!(pkts.iter().any(|(a, _)| a == "/lumap/stage/touch/btn"));
    assert!(pkts.iter().any(|(a, _)| a == "/lumap/stage/touch/wall"));
    let v0 = pkts
        .iter()
        .find(|(a, _)| a == "/lumap/stage/viewer/0")
        .unwrap();
    assert_eq!(v0.1, vec![1.0, 1.6, 2.5, 0.2, -0.1, 1.0]);

    // Smooths toward new viewer pose and sends `seen = 0` once when lost.
    let pose2 = BridgeViewerPose { x: 2.0, ..pose };
    let pkts2 = tracker.build_packets(&[], &[], Some(pose2));
    let v2 = pkts2
        .iter()
        .find(|(a, _)| a == "/lumap/stage/viewer/0")
        .unwrap();
    assert!(v2.1[0] > 1.0 && v2.1[0] < 2.0);
    // Touches disappeared -> emitted once with touching = 0.0.
    let released_box = pkts2
        .iter()
        .find(|(a, _)| a == "/lumap/stage/touch/box")
        .unwrap();
    assert_eq!(released_box.1[3], 0.0);

    let pkts3 = tracker.build_packets(&[], &[], None);
    let v3 = pkts3
        .iter()
        .find(|(a, _)| a == "/lumap/stage/viewer/0")
        .unwrap();
    assert_eq!(v3.1, vec![0.0; 6]);
}

#[test]
fn external_depth_bridge_feeds_safemap_beam_dimming_and_vision_osc() {
    let rx = Arc::new(DepthBridgeReceiver::start(0, 0).unwrap());
    let tcp_addr = rx.tcp_addr();
    let udp_addr = rx.udp_addr();

    // Dark room camera (`[0, 0, 0, 255]`) so RGB camera sees pitch black.
    let fake = FakeCamera::solid("dark", 32, 18, [0, 0, 0, 255]);
    let stream = fake.open("dark", &CaptureSettings::default()).unwrap();
    let v = vision::Vision::start("dark", stream, None);
    *v.shared().depth_bridge.lock().unwrap() = Some(rx);
    v.want(vision::Wants {
        presence: true,
        ..vision::Wants::default()
    });

    let mut sil = vec![0u8; 32 * 18];
    for y in 4..14 {
        for x in 10..22 {
            sil[y * 32 + x] = 255;
        }
    }
    let wire = encode_depth_frame(&DepthMaskFrame {
        width: 32,
        height: 18,
        silhouette: sil,
        depth_mm: None,
        sensor: SensorKind::KinectV2,
        timestamp_ms: 100,
    })
    .unwrap();
    send_tcp_frame(tcp_addr, &wire).unwrap();

    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut osc_touch = Vec::new();
    osc_touch.extend_from_slice(b"/lumap/bridge/touch/wall\0\0\0\0");
    osc_touch.extend_from_slice(b",ffff\0\0\0");
    for val in [0.5f32, 0.5, 0.02, 1.0] {
        osc_touch.extend_from_slice(&val.to_be_bytes());
    }
    udp.send_to(&osc_touch, udp_addr).unwrap();

    let deadline = Instant::now() + Duration::from_secs(4);
    let seen = loop {
        let s = v.seen();
        if s.depth.active && !s.depth.touches.is_empty() && s.presence.is_some() {
            break s;
        }
        assert!(
            Instant::now() < deadline,
            "depth bridge did not arrive: {s:?}"
        );
        std::thread::sleep(Duration::from_millis(15));
    };
    assert!(
        !seen.cannot_see,
        "depth silhouette gives presence in dark room"
    );
    assert!(seen.presence.unwrap().energy > 0.1);

    // SafeMap avoidance from external person silhouette mask.
    let mut clutter = Vec::new();
    merge_depth_clutter(&seen, &mut clutter);
    assert!(!clutter.is_empty());
    let map = SafeMap::build_with_clutter(
        &CompanionConfig::default(),
        &[("wall".into(), [0.0, 0.0, 1.0, 1.0])],
        None,
        None,
        &clutter,
    );
    assert!(map.cells.contains(&CellState::AutoClutter));

    // Beam dimming raster from external person silhouette mask.
    let beam = external_beam_dimming(&seen, 32, 18).unwrap();
    assert_eq!(beam.data[9 * 32 + 16], 255);
    assert_eq!(beam.data[0], 0);

    // Watchdog fallback verified deterministically at 1.5 s.
    let mut ingest = lumap_vision::depth_input::DepthIngestState::default();
    ingest.ingest_frame(DepthMaskFrame::new(4, 4, vec![255; 16]), 0.0);
    assert!(ingest.tick_watchdog(WATCHDOG_TIMEOUT_SECS));
    assert!(!ingest.active);
}

#[test]
fn companion_watching_receives_projected_light_floor_in_spot_inputs() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.editor
        .scans
        .put(crate::editor::wall::tests::leaning_scan("left"));
    let t0 = Instant::now();
    assert!(app.spot_inputs(t0).is_empty());
    app.editor.project.companion.enabled = true;
    app.editor.project.companion.follow_camera = FollowCameraMode::BesideUser;
    let told = app.spot_inputs(t0);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].projector, "left");
}

#[test]
fn controller_pointer_emits_stage_pointer_and_falls_back_to_point_zero() {
    let mut tracker = OscStreamTracker::default();
    let pads = vec![
        ControllerPointerOscSample {
            seat: 0,
            x: 0.25,
            y: 0.75,
            trigger: true,
            rgb: [232, 111, 44],
        },
        ControllerPointerOscSample {
            seat: 1,
            x: 0.80,
            y: 0.40,
            trigger: false,
            rgb: [56, 189, 248],
        },
    ];
    let pkts = tracker.build_packets_with_pointers(&[], &[], None, &pads);
    let p0 = pkts
        .iter()
        .find(|(a, _)| a == "/lumap/stage/pointer/0")
        .unwrap();
    assert_eq!(p0.1.len(), 7);
    assert!((p0.1[0] - 0.25).abs() < 1e-6);
    assert!((p0.1[1] - 0.75).abs() < 1e-6);
    assert_eq!(p0.1[2], 1.0);
    assert_eq!(p0.1[3], 1.0);
    assert!((p0.1[4] - 232.0 / 255.0).abs() < 1e-4);

    let p1 = pkts
        .iter()
        .find(|(a, _)| a == "/lumap/stage/pointer/1")
        .unwrap();
    assert_eq!(p1.1[2], 1.0);
    assert_eq!(p1.1[3], 0.0);

    let fb = fallback_controller_point(&pads).unwrap();
    assert_eq!(fb, [0.25, 0.75, 1.0]);

    // Removing pointers emits a zero clear packet once per departed seat.
    let cleared = tracker.build_packets_with_pointers(&[], &[], None, &[]);
    assert_eq!(
        cleared
            .iter()
            .find(|(a, _)| a == "/lumap/stage/pointer/0")
            .unwrap()
            .1,
        vec![0.0; 7]
    );
    assert_eq!(
        cleared
            .iter()
            .find(|(a, _)| a == "/lumap/stage/pointer/1")
            .unwrap()
            .1,
        vec![0.0; 7]
    );
}

#[test]
fn vision_osc_throttles_audio_emits_layout_on_change_and_places_sound() {
    let mut tracker = OscStreamTracker::default();
    let t0 = Instant::now();
    let features = lumap_core::game::LiveAudioFeatures {
        beat: 0.9,
        energy: 0.65,
        bands: [0.8, 0.5, 0.3],
        active: true,
    };
    let mut out = Vec::new();
    tracker.emit_stage_audio(features, t0, &mut out);
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].0, "/lumap/stage/audio/beat");
    assert_eq!(out[1].0, "/lumap/stage/audio/energy");
    assert_eq!(out[2].0, "/lumap/stage/audio/bands");
    assert_eq!(out[2].1, vec![0.8, 0.5, 0.3]);

    // Within AUDIO_OSC_INTERVAL it is throttled.
    let mut throttled = Vec::new();
    tracker.emit_stage_audio(features, t0 + Duration::from_millis(10), &mut throttled);
    assert!(throttled.is_empty());

    // After AUDIO_OSC_INTERVAL it emits again, then zeroes once when stopped.
    let mut after = Vec::new();
    tracker.emit_stage_audio(features, t0 + AUDIO_OSC_INTERVAL, &mut after);
    assert_eq!(after.len(), 3);

    let mut stopped = Vec::new();
    tracker.emit_stage_audio(
        lumap_core::game::LiveAudioFeatures::default(),
        t0 + AUDIO_OSC_INTERVAL * 2,
        &mut stopped,
    );
    assert_eq!(stopped.len(), 3);
    assert_eq!(stopped[2].1, vec![0.0, 0.0, 0.0]);

    // Layout emits once until changed.
    let mut proj = demo_project();
    let kit1 = lumap_core::game::build_stage_kit(&proj);
    let mut l1 = Vec::new();
    tracker.emit_layout_if_changed(&kit1, &mut l1);
    assert_eq!(l1.len(), 1);
    assert_eq!(l1[0].0, "/lumap/stage/layout");
    let mut l2 = Vec::new();
    tracker.emit_layout_if_changed(&kit1, &mut l2);
    assert!(l2.is_empty());
    proj.game.set_surface_role("wall-left", Some("door"));
    let kit2 = lumap_core::game::build_stage_kit(&proj);
    tracker.emit_layout_if_changed(&kit2, &mut l2);
    assert_eq!(l2.len(), 1);

    // /game/sound/place plays on the room's mixer (never queues GameSound) and emits OSC mix guidance.
    let mut ed = Editor::new(demo_project(), None);
    assert!(
        ed.game_sound_place_control(&lumap_core::params::ParamValue::Text(
            "brick 0.15 0.5 0.85".into()
        ))
    );
    assert!(ed.take_game_sfx().is_empty());
    assert!(ed
        .game
        .pending_game_osc
        .iter()
        .any(|(a, args)| a == "/lumap/stage/audio/mix" && args[0] < -0.5));
}

#[test]
fn bridge_hands_keep_their_own_index_and_require_a_scan() {
    let mut seen = vision::Seen {
        size: (640, 360),
        ..Default::default()
    };
    seen.depth.active = true;
    seen.depth.hands = vec![lumap_vision::depth_input::BridgeHand {
        id: 0,
        x: 0.4,
        y: 0.6,
        pinch: true,
        z_m: 1.8,
        confidence: 0.9,
    }];
    let map_stage = |p: Vec2| [(p.x / 640.0) as f32 * 0.5, (p.y / 360.0) as f32];
    assert!(collect_bridge_hand_samples(&seen, false, map_stage).is_empty());

    let bridge = collect_bridge_hand_samples(&seen, true, map_stage);
    assert_eq!(bridge.len(), 1);
    assert_eq!(bridge[0].0, BRIDGE_HAND_INDEX_BASE);
    assert!((bridge[0].1.stage_x - 0.2).abs() < 1e-5);

    let mut tracker = OscStreamTracker::default();
    let webcam = [sample_hand(0.1, 0.2, false)];
    let mut pkts_both = tracker.build_packets(&webcam, &[], None);
    tracker.emit_bridge_hands(&bridge, &mut pkts_both);
    assert!(pkts_both
        .iter()
        .any(|(a, args)| a == "/lumap/hand/0" && args[3] == 1.0));
    assert!(pkts_both
        .iter()
        .any(|(a, args)| a == "/lumap/hand/6" && args[3] == 1.0));

    // When the webcam hand disappears, bridge hand stays at slot 6 and slot 0 clears.
    let mut pkts_bridge_only = tracker.build_packets(&[], &[], None);
    tracker.emit_bridge_hands(&bridge, &mut pkts_bridge_only);
    assert!(pkts_bridge_only
        .iter()
        .any(|(a, args)| a == "/lumap/hand/0" && args[3] == 0.0));
    assert!(pkts_bridge_only
        .iter()
        .any(|(a, args)| a == "/lumap/hand/6" && args[3] == 1.0));

    // When the bridge hand disappears, slot 6 clears once.
    let mut pkts_gone = tracker.build_packets(&[], &[], None);
    tracker.emit_bridge_hands(&[], &mut pkts_gone);
    assert!(pkts_gone
        .iter()
        .any(|(a, args)| a == "/lumap/hand/6" && args[3] == 0.0));
}
