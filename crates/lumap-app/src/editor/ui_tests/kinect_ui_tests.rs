//! Headless UI tests for the Camera card's Kinect depth sensor section, live depth heatmap
//! toggle, tilt/wall controls, readiness states, and verbatim error messages.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::camera;
use crate::editor::panels::steps::kinect_ui::KinectAction;
use crate::editor::panels::{Actions, PanelState};
use lumap_core::project::Project;
use lumap_session::kinect_settings::KinectSensorChoice;
use lumap_sources::live_input::camera::{CameraBackend, FakeCamera, FakeRig};
use lumap_sources::live_input::kinect::BridgeSupervisorState;
use lumap_sources::live_input::kinect_probe::{KinectModel, KinectReadiness};
use lumap_vision::depth_input::{BridgeHand, DepthDecodeError, DepthMaskFrame, SensorKind};
use std::sync::Arc;

struct CardHarnessState {
    editor: Editor,
    hub: CameraHub,
    panels: PanelState,
    actions: Actions,
    themed: bool,
}

fn card_harness(cameras: Arc<dyn CameraBackend>) -> Harness<'static, CardHarnessState> {
    let hub = listed(CameraHub::new(cameras));
    let state = CardHarnessState {
        editor: Editor::new(Project::default(), None),
        hub,
        panels: PanelState::default(),
        actions: Actions::default(),
        themed: false,
    };
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(420.0, 900.0))
        .build_ui_state(
            |ui, st: &mut CardHarnessState| {
                if !st.themed {
                    crate::theme::apply(ui.ctx());
                    st.themed = true;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    camera::card(
                        ui,
                        &mut st.editor,
                        &mut st.hub,
                        &mut st.panels,
                        &mut st.actions,
                    );
                });
            },
            state,
        );
    h.run_steps(3);
    h
}

fn no_cameras() -> Arc<dyn CameraBackend> {
    Arc::new(FakeRig::new(Vec::new()))
}

fn settle_card(h: &mut Harness<'static, CardHarnessState>) {
    h.run_steps(3);
}

fn click_card(h: &mut Harness<'static, CardHarnessState>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(6);
    h.get_by_label(label).click();
    settle_card(h);
}

fn one_webcam() -> Arc<dyn CameraBackend> {
    Arc::new(FakeCamera::solid(
        "Logitech C920",
        64,
        36,
        [30, 30, 30, 255],
    ))
}

#[test]
fn needs_driver_shown_in_none_found_with_zero_webcams() {
    let mut h = card_harness(no_cameras());
    h.state_mut().panels.kinect.readiness = KinectReadiness::NeedsDriver {
        model: KinectModel::V1,
        also_check_power: true,
    };
    settle_card(&mut h);

    assert!(h.query_by_label("Driver needed").is_some());
    assert!(h.query_by_label("Get Kinect v1.8 driver").is_some());
    assert!(h.query_by_label("Check again").is_some());
    assert!(h.query_by_label_contains("12V power brick").is_some());

    click_card(&mut h, "Get Kinect v1.8 driver");
    assert_eq!(
        h.state().actions.kinect,
        Some(KinectAction::OpenDriverPage(KinectModel::V1))
    );

    h.state_mut().actions.kinect = None;
    click_card(&mut h, "Check again");
    assert_eq!(h.state().actions.kinect, Some(KinectAction::CheckAgain));
}

#[test]
fn needs_power_shows_adapter_instructions() {
    let mut h = card_harness(no_cameras());
    h.state_mut().panels.kinect.readiness = KinectReadiness::NeedsPower {
        model: KinectModel::V1,
    };
    settle_card(&mut h);

    assert!(h.query_by_label("Needs power").is_some());
    assert!(h.query_by_label_contains("12V power adapter").is_some());
    assert!(h.query_by_label_contains("solid green light").is_some());
    assert!(h.query_by_label("Check again").is_some());
}

#[test]
fn multiple_detected_lets_user_pick_v1_or_v2() {
    let mut h = card_harness(no_cameras());
    h.state_mut().panels.kinect.readiness = KinectReadiness::MultipleDetected;
    h.state_mut().panels.kinect.settings.sensor = KinectSensorChoice::Auto;
    settle_card(&mut h);

    assert!(h.query_by_label("Pick a Kinect").is_some());
    assert!(h.query_by_label("Kinect v1").is_some());
    assert!(h.query_by_label("Kinect v2").is_some());

    click_card(&mut h, "Kinect v1");
    assert_eq!(
        h.state().actions.kinect,
        Some(KinectAction::SetSensor(KinectSensorChoice::V1))
    );
}

#[test]
fn active_kinect_v1_without_scan_shows_controls_and_depth_preview() {
    let mut h = card_harness(one_webcam());
    let (w, ht) = (64u32, 48u32);
    let mut silhouette = vec![0u8; (w * ht) as usize];
    silhouette[24 * w as usize + 32] = 255;
    let mask = DepthMaskFrame {
        width: w,
        height: ht,
        silhouette,
        depth_mm: Some(vec![1800u16; (w * ht) as usize]),
        sensor: SensorKind::KinectV1,
        timestamp_ms: 100,
    };
    let k = &mut h.state_mut().panels.kinect;
    k.readiness = KinectReadiness::Ready {
        model: KinectModel::V1,
    };
    k.has_scan = false;
    k.settings.tilt_degrees = 8;
    k.report.active = true;
    k.report.status = "Kinect v1 depth sensor active (dark-room tracking)".into();
    k.report.mask = Some(Arc::new(mask));
    k.report.hands.push(BridgeHand {
        id: 0,
        x: 0.5,
        y: 0.5,
        pinch: false,
        z_m: 1.8,
        confidence: 0.95,
    });
    settle_card(&mut h);

    assert!(h.query_by_label("Active").is_some());
    assert!(h
        .query_by_label("Scan the room so lumap knows where the Kinect's hands are.")
        .is_some());
    assert!(h.query_by_label("Show depth view").is_some());
    assert!(h
        .query_by_role_and_label(Role::Slider, "Wall distance")
        .is_some());
    assert!(h.query_by_role_and_label(Role::Slider, "Tilt").is_some());
    assert!(h.query_by_label("Level").is_some());

    click_card(&mut h, "Show depth view");
    assert!(h.state().panels.kinect.show_depth_preview);
    assert!(h.query_by_label("Hide depth view").is_some());
    assert!(h.query_by_label("Kinect depth preview").is_some());

    click_card(&mut h, "Use as room camera");
    assert_eq!(
        h.state().actions.kinect,
        Some(KinectAction::UseAsRoomCamera(KinectModel::V1))
    );

    h.state_mut().actions.kinect = None;
    click_card(&mut h, "Set wall here");
    assert_eq!(
        h.state().actions.kinect,
        Some(KinectAction::SetWallDistance(1.8))
    );
    assert!((h.state().panels.kinect.settings.wall_distance_m - 1.8).abs() < 1e-4);

    click_card(&mut h, "Level");
    assert_eq!(h.state().actions.kinect, Some(KinectAction::SetTilt(0)));
}

#[test]
fn gave_up_and_exited_display_stderr_last_line_and_try_again() {
    let mut h = card_harness(one_webcam());
    {
        let k = &mut h.state_mut().panels.kinect;
        k.supervisor_state = BridgeSupervisorState::GaveUp;
        k.supervisor_status =
            "The Kinect helper would not start. lumap will not try again until you press Try again."
                .into();
        k.last_error = Some("USB pipe stalled on bulk IN".into());
    }
    settle_card(&mut h);

    assert!(h.query_by_label("Stopped").is_some());
    assert!(h
        .query_by_label_contains("USB pipe stalled on bulk IN")
        .is_some());
    assert!(h.query_by_label("Try again").is_some());

    click_card(&mut h, "Try again");
    assert_eq!(h.state().actions.kinect, Some(KinectAction::TryAgain));

    {
        let k = &mut h.state_mut().panels.kinect;
        k.supervisor_state = BridgeSupervisorState::Exited;
        k.supervisor_status = "The Kinect helper stopped: exit code 42.".into();
        k.last_error = Some("exit code 42".into());
    }
    settle_card(&mut h);
    assert!(h.query_by_label("Stopped").is_some());
    assert!(h.query_by_label_contains("exit code 42").is_some());
    assert!(h.query_by_label("Try again").is_some());
}

#[test]
fn unknown_sensor_and_old_protocol_errors_display_verbatim() {
    let mut h = card_harness(one_webcam());
    let unknown_msg = DepthDecodeError::InvalidSensorKind(99).plain_message();
    h.state_mut().panels.kinect.report.status = unknown_msg.to_string();
    settle_card(&mut h);
    assert!(h.query_by_label(unknown_msg).is_some());

    let old_proto_msg = DepthDecodeError::UnsupportedVersion(0).plain_message();
    h.state_mut().panels.kinect.report.status = old_proto_msg.to_string();
    settle_card(&mut h);
    assert!(h.query_by_label(old_proto_msg).is_some());
}

#[test]
fn hidden_when_not_connected_and_disabled_and_more_row_is_available() {
    let mut h = card_harness(one_webcam());
    assert!(h.query_by_label("Depth sensor").is_none());
    assert!(h.query_by_label("Driver needed").is_none());
    assert!(h.query_by_label("Active").is_none());
    assert!(h.query_by_label("Stopped").is_none());

    click_card(&mut h, camera::MORE);
    assert!(h
        .query_by_role_and_label(Role::ComboBox, "Depth sensor mode")
        .is_some());
    assert!(h
        .query_by_role_and_label(Role::ComboBox, "Which Kinect")
        .is_some());
    assert!(h.query_by_label("Check for Kinect").is_some());

    click_card(&mut h, "Check for Kinect");
    assert_eq!(h.state().actions.kinect, Some(KinectAction::CheckAgain));
}

#[test]
fn needs_xbox_360_sdk_shows_full_sdk_guidance_and_download_button() {
    let mut h = card_harness(no_cameras());
    h.state_mut().panels.kinect.readiness = KinectReadiness::NeedsXbox360Sdk;
    settle_card(&mut h);

    assert!(h.query_by_label("Driver needed").is_some());
    assert!(h
        .query_all_by_label_contains("KinectSDK-v1.8-Setup.exe")
        .next()
        .is_some());
    assert!(h
        .query_all_by_label_contains("DeviceNotSupported")
        .next()
        .is_some());
    assert!(h.query_by_label("Get Kinect v1.8 driver").is_some());
    assert!(h.query_by_label("Check again").is_some());

    click_card(&mut h, "Get Kinect v1.8 driver");
    assert_eq!(
        h.state().actions.kinect,
        Some(KinectAction::OpenDriverPage(KinectModel::V1))
    );
}

#[test]
fn set_wall_here_row_stays_present_and_disabled_when_center_depth_is_missing() {
    let mut h = card_harness(no_cameras());
    let (w, ht) = (64u32, 48u32);
    let mask = DepthMaskFrame {
        width: w,
        height: ht,
        silhouette: vec![0u8; (w * ht) as usize],
        depth_mm: Some(vec![0u16; (w * ht) as usize]),
        sensor: SensorKind::KinectV1,
        timestamp_ms: 500,
    };
    let k = &mut h.state_mut().panels.kinect;
    k.readiness = KinectReadiness::Ready {
        model: KinectModel::V1,
    };
    k.report.active = true;
    k.report.status = "Kinect v1 depth sensor active (dark-room tracking)".into();
    k.report.mask = Some(Arc::new(mask));
    settle_card(&mut h);

    assert!(h.query_by_label("Set wall here").is_some());
    assert!(h.query_by_label("Center: --").is_some());
    assert_eq!(h.state().actions.kinect, None);
}
