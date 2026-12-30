//! Unit tests for external depth/body ingest, stale-entity pruning, and watchdog fallback.

#![allow(clippy::unwrap_used)]

use super::*;

fn encode_osc_test(addr: &str, args: &[f32]) -> Vec<u8> {
    let mut buf = Vec::new();
    for s in [addr, &format!(",{}", "f".repeat(args.len()))] {
        buf.extend_from_slice(s.as_bytes());
        buf.push(0);
        while buf.len() % 4 != 0 {
            buf.push(0);
        }
    }
    for &a in args {
        buf.extend_from_slice(&a.to_be_bytes());
    }
    buf
}

fn filled_mask(w: u32, h: u32) -> DepthMaskFrame {
    let mut sil = vec![0u8; (w * h) as usize];
    for y in (h / 4)..((h * 3) / 4) {
        for x in (w / 4)..((w * 3) / 4) {
            sil[(y * w + x) as usize] = 255;
        }
    }
    DepthMaskFrame::new(w, h, sil)
}

#[test]
fn roundtrips_kinect_v1_640x480_and_v2_512x424_frames() {
    for (sensor, (w, h)) in [
        (SensorKind::KinectV1, KINECT_V1_SIZE),
        (SensorKind::KinectV2, KINECT_V2_SIZE),
    ] {
        let px = (w * h) as usize;
        let mut sil = vec![0u8; px];
        sil[100] = 255;
        sil[px - 1] = 180;
        let depth: Vec<u16> = (0..px).map(|i| (1200 + (i % 500)) as u16).collect();
        let frame = DepthMaskFrame {
            width: w,
            height: h,
            silhouette: sil,
            depth_mm: Some(depth),
            sensor,
            timestamp_ms: 42_000,
        };
        let wire = encode_depth_frame(&frame).unwrap();
        assert_eq!(decode_depth_frame(&wire).unwrap(), frame);
    }
}

#[test]
fn rejects_malformed_absurd_truncated_and_oversized_packets() {
    assert_eq!(
        decode_depth_frame(b"short"),
        Err(DepthDecodeError::TooShort)
    );
    let mut bad_magic = vec![0u8; HEADER_BYTES];
    bad_magic[0..4].copy_from_slice(b"NOPE");
    assert_eq!(
        decode_depth_frame(&bad_magic),
        Err(DepthDecodeError::BadMagic)
    );
    let mut wire = encode_depth_frame(&DepthMaskFrame::new(4, 4, vec![255; 16])).unwrap();
    let mut bad_ver = wire.clone();
    bad_ver[4..6].copy_from_slice(&99u16.to_le_bytes());
    assert_eq!(
        decode_depth_frame(&bad_ver),
        Err(DepthDecodeError::UnsupportedVersion(99))
    );
    let mut absurd = wire.clone();
    absurd[8..12].copy_from_slice(&99_999u32.to_le_bytes());
    assert_eq!(
        decode_depth_frame(&absurd),
        Err(DepthDecodeError::InvalidDimensions(99_999, 4))
    );
    wire.pop();
    assert!(matches!(
        decode_depth_frame(&wire),
        Err(DepthDecodeError::LengthMismatch(..))
    ));
    assert_eq!(
        decode_depth_frame(&vec![0u8; MAX_PAYLOAD_BYTES + 1]),
        Err(DepthDecodeError::PayloadTooLarge(MAX_PAYLOAD_BYTES + 1))
    );
}

#[test]
fn converts_silhouette_to_clutter_rects_beam_dimming_and_presence() {
    let mut sil = vec![0u8; 32 * 18];
    for y in 6..12 {
        sil[y * 32 + 10..y * 32 + 16].fill(255);
    }
    let frame = DepthMaskFrame::new(32, 18, sil);
    let rects = frame.silhouette_clutter_rects(16, 9, 0.25);
    assert!(!rects.is_empty() && rects.iter().all(|r| r[2] > 0.0 && r[3] > 0.0));
    let beam = frame.to_beam_dimming_mask(32, 18, 1);
    assert_eq!((beam[5 * 32 + 9], beam[0]), (255, 0));
    let (energy, centre) = frame.presence_from_silhouette();
    let c = centre.unwrap();
    assert!(energy > 0.1 && (c.x - 0.4).abs() < 0.15 && (c.y - 0.5).abs() < 0.15);
}

#[test]
fn decodes_bridge_osc_and_enforces_watchdog_fallback() {
    let touch_pkt = encode_osc_test("/lumap/bridge/touch/wall", &[0.3, 0.7, 0.02, 1.0]);
    let decoded_touch = decode_bridge_osc_packet(&touch_pkt).unwrap();
    assert!(matches!(
        decoded_touch,
        BridgePacket::Touch(BridgeTouch { touching: true, .. })
    ));
    let viewer_pkt = encode_osc_test("/lumap/bridge/viewer/0", &[0.1, 1.5, 2.3, 0.2, -0.1, 1.0]);
    assert!(matches!(
        decode_bridge_osc_packet(&viewer_pkt).unwrap(),
        BridgePacket::Viewer(BridgeViewerPose { seen: true, .. })
    ));
    let bad_nan = encode_osc_test("/lumap/bridge/touch/wall", &[f32::NAN, 0.5, 0.01, 1.0]);
    assert_eq!(
        decode_bridge_osc_packet(&bad_nan),
        Err(BridgeOscError::NonFiniteValue)
    );
    assert_eq!(
        parse_bridge_osc("/lumap/bridge/body/99/joint/0", &[0.5, 0.5, 1.0, 1.0]),
        Err(BridgeOscError::IndexOutOfRange)
    );
    let mut ingest = DepthIngestState::default();
    ingest.ingest_frame(DepthMaskFrame::new(4, 4, vec![255; 16]), 10.0);
    ingest.ingest_packet(decoded_touch, 10.0);
    assert!(ingest.active && !ingest.tick_watchdog(11.0));
    assert!(ingest.tick_watchdog(10.0 + WATCHDOG_TIMEOUT_SECS));
    assert!(!ingest.active && ingest.fell_back && ingest.latest_mask.is_none());
    assert!(ingest.touches.is_empty());
    assert!(ingest
        .status_text()
        .contains("The depth sensor stopped answering"));
    assert!(ingest.status_text().contains("webcam"));
}

#[test]
fn pings_alone_for_two_seconds_drop_old_mask_and_bodies() {
    let mut ingest = DepthIngestState::default();
    ingest.ingest_frame(filled_mask(16, 12), 10.0);
    ingest.ingest_packet(
        BridgePacket::Hand(BridgeHand {
            id: 0,
            x: 0.4,
            y: 0.5,
            pinch: false,
            z_m: 1.5,
            confidence: 0.9,
        }),
        10.0,
    );
    ingest.ingest_packet(
        BridgePacket::BodyJoint(BridgeJoint {
            body_id: 0,
            joint_index: 7,
            x: 0.5,
            y: 0.3,
            z_m: 2.0,
            confidence: 0.95,
        }),
        10.0,
    );
    assert!(ingest.fallback_presence().is_some());

    // Keep sending heartbeats only for 2.0 seconds (no fresh mask, hand, or joint).
    let mut tripped = false;
    for step in 1..=8 {
        let now = 10.0 + f64::from(step) * 0.25;
        ingest.ingest_packet(BridgePacket::Heartbeat, now);
        if ingest.tick_watchdog(now) {
            tripped = true;
        }
    }
    assert!(tripped, "pings alone must not keep stale depth data alive");
    assert!(!ingest.active);
    assert!(ingest.fell_back);
    assert!(ingest.latest_mask.is_none());
    assert!(ingest.fallback_presence().is_none());
    assert!(ingest.hands.is_empty());
    assert!(ingest.joints.is_empty());
    assert!(ingest.touches.is_empty());
    assert!(ingest.viewer.is_none());
}

#[test]
fn ping_alone_never_activates_idle_sensor() {
    let mut ingest = DepthIngestState::default();
    ingest.ingest_packet(BridgePacket::Heartbeat, 1.0);
    assert!(!ingest.active);
    assert!(ingest.fallback_presence().is_none());
}

#[test]
fn bodies_hands_and_touches_that_stop_updating_are_removed_even_while_others_stay_live() {
    let mut ingest = DepthIngestState::default();
    // Body 0 and Body 1 arrive at t = 10.0.
    ingest.ingest_packet(
        BridgePacket::BodyJoint(BridgeJoint {
            body_id: 0,
            joint_index: 3,
            x: 0.2,
            y: 0.4,
            z_m: 2.0,
            confidence: 0.9,
        }),
        10.0,
    );
    ingest.ingest_packet(
        BridgePacket::Hand(BridgeHand {
            id: 0,
            x: 0.2,
            y: 0.5,
            pinch: false,
            z_m: 1.8,
            confidence: 0.9,
        }),
        10.0,
    );
    ingest.ingest_packet(
        BridgePacket::BodyJoint(BridgeJoint {
            body_id: 1,
            joint_index: 3,
            x: 0.8,
            y: 0.4,
            z_m: 2.1,
            confidence: 0.9,
        }),
        10.0,
    );
    ingest.ingest_packet(
        BridgePacket::Touch(BridgeTouch {
            id: "old".to_string(),
            x: 0.1,
            y: 0.1,
            depth_m_or_strength: 0.5,
            touching: true,
        }),
        10.0,
    );

    // Only body 1 keeps sending updates past the watchdog window.
    ingest.ingest_packet(
        BridgePacket::BodyJoint(BridgeJoint {
            body_id: 1,
            joint_index: 3,
            x: 0.78,
            y: 0.41,
            z_m: 2.1,
            confidence: 0.92,
        }),
        11.0,
    );
    ingest.ingest_packet(
        BridgePacket::BodyJoint(BridgeJoint {
            body_id: 1,
            joint_index: 3,
            x: 0.76,
            y: 0.42,
            z_m: 2.1,
            confidence: 0.93,
        }),
        11.6,
    );
    assert!(!ingest.tick_watchdog(11.6), "body 1 is still fresh");
    assert!(ingest.active);
    assert_eq!(ingest.joints.len(), 1);
    assert_eq!(ingest.joints[0].body_id, 1);
    assert!(ingest.hands.is_empty(), "stale hand from body 0 removed");
    assert!(ingest.touches.is_empty(), "stale touch removed");
}

#[test]
fn empty_mask_returns_no_fallback_presence_and_explicit_leave_clears_immediately() {
    let mut ingest = DepthIngestState::default();
    ingest.ingest_frame(DepthMaskFrame::new(16, 12, vec![0u8; 16 * 12]), 5.0);
    assert!(ingest.active);
    assert!(
        ingest.fallback_presence().is_none(),
        "empty depth mask must not report nobody presence"
    );

    // Explicit leave packets clear hands, joints, touches, and viewer immediately.
    ingest.ingest_packet(
        BridgePacket::Hand(BridgeHand {
            id: 2,
            x: 0.3,
            y: 0.3,
            pinch: true,
            z_m: 1.2,
            confidence: 0.8,
        }),
        5.1,
    );
    assert_eq!(ingest.hands.len(), 1);
    ingest.ingest_packet(
        BridgePacket::Hand(BridgeHand {
            id: 2,
            x: 0.3,
            y: 0.3,
            pinch: false,
            z_m: 1.2,
            confidence: 0.0,
        }),
        5.2,
    );
    assert!(ingest.hands.is_empty());

    ingest.ingest_packet(
        BridgePacket::Touch(BridgeTouch {
            id: "door".to_string(),
            x: 0.5,
            y: 0.5,
            depth_m_or_strength: 1.0,
            touching: true,
        }),
        5.2,
    );
    assert_eq!(ingest.touches.len(), 1);
    ingest.ingest_packet(
        BridgePacket::Touch(BridgeTouch {
            id: "door".to_string(),
            x: 0.5,
            y: 0.5,
            depth_m_or_strength: 0.0,
            touching: false,
        }),
        5.3,
    );
    assert!(ingest.touches.is_empty());

    ingest.ingest_packet(
        BridgePacket::BodyJoint(BridgeJoint {
            body_id: 0,
            joint_index: 5,
            x: 0.5,
            y: 0.5,
            z_m: 1.5,
            confidence: 0.9,
        }),
        5.3,
    );
    assert_eq!(ingest.joints.len(), 1);
    ingest.ingest_packet(
        BridgePacket::BodyJoint(BridgeJoint {
            body_id: 0,
            joint_index: 5,
            x: 0.5,
            y: 0.5,
            z_m: 1.5,
            confidence: 0.0,
        }),
        5.4,
    );
    assert!(ingest.joints.is_empty());
}

#[test]
fn unknown_sensor_and_wrong_version_are_named_in_status_then_cleared() {
    let valid_frame = DepthMaskFrame::new(4, 4, vec![255; 16]);
    let valid_wire = encode_depth_frame(&valid_frame).unwrap();

    let mut unknown_sensor = valid_wire.clone();
    unknown_sensor[6] = 99;
    let mut ingest = DepthIngestState::default();
    ingest.poll_raw(Some(&unknown_sensor), &[], 1.0);
    assert_eq!(
        ingest.last_error,
        Some(DepthDecodeError::InvalidSensorKind(99))
    );
    assert_eq!(
        ingest.status_text(),
        "This depth sensor is not one lumap knows."
    );

    let mut older_ver = valid_wire.clone();
    older_ver[4..6].copy_from_slice(&0u16.to_le_bytes());
    ingest.poll_raw(Some(&older_ver), &[], 1.1);
    assert_eq!(
        ingest.last_error,
        Some(DepthDecodeError::UnsupportedVersion(0))
    );
    assert_eq!(
        ingest.status_text(),
        "The Kinect helper is older than this lumap: install lumap again."
    );

    let mut newer_ver = valid_wire.clone();
    newer_ver[4..6].copy_from_slice(&2u16.to_le_bytes());
    ingest.poll_raw(Some(&newer_ver), &[], 1.2);
    assert_eq!(
        ingest.last_error,
        Some(DepthDecodeError::UnsupportedVersion(2))
    );
    assert_eq!(
        ingest.status_text(),
        "The Kinect helper is newer than this lumap: update lumap."
    );

    ingest.poll_raw(Some(&valid_wire), &[], 1.3);
    assert!(ingest.last_error.is_none());
    assert!(ingest.active);
    assert!(ingest.status_text().contains("active"));
}
