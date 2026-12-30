//! Optional Kinect depth sensor auto-probe, bridge supervisor lifecycle, standalone polling
//! (when no RGB webcam worker is running), and Camera card action handling.

use super::LumapApp;
use crate::editor::panels::steps::kinect_ui::KinectAction;
use lumap_session::kinect_settings::{KinectMode, KinectSensorChoice, KinectSettings};
use lumap_sources::live_input::depth_bridge::DepthBridgeReceiver;
use lumap_sources::live_input::kinect::{
    kinect_bridge_path, BridgeSupervisorState, KinectBridgeConfig, KinectBridgeController,
    KinectSensorArg,
};
use lumap_sources::live_input::kinect_camera::{
    camera_name_for_model, is_kinect_bridge_camera, kinect_camera_wanted,
    set_available_kinect_cameras,
};
use lumap_sources::live_input::kinect_probe::{
    evaluate_readiness, open_kinect_driver_page, try_probe_kinect_hardware, KinectHardwareProbe,
    KinectModel, KinectReadiness,
};
use lumap_vision::depth_input::{DepthIngestState, DepthReport, SensorKind};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// How often to re-probe USB hardware while no ready Kinect is attached.
const PROBE_INTERVAL: Duration = Duration::from_secs(10);

/// Persistent runtime state for the optional Kinect depth sensor bridge.
pub(crate) struct KinectState {
    probe_rx: Option<mpsc::Receiver<Option<KinectHardwareProbe>>>,
    manual_probe: bool,
    pub(crate) probe: KinectHardwareProbe,
    pub(crate) readiness: KinectReadiness,
    pub(crate) initial_probed: bool,
    pub(crate) last_probe_at: Option<Instant>,
    pub(crate) receiver: Option<Arc<DepthBridgeReceiver>>,
    pub(crate) controller: KinectBridgeController,
    prev_supervisor_state: BridgeSupervisorState,
    pub(crate) standalone_ingest: DepthIngestState,
    pub(crate) latest_report: DepthReport,
    started_at: Instant,
    last_sent_wall_z: Option<f32>,
    last_sent_tilt: Option<i8>,
    last_advertised_cameras: Vec<KinectModel>,
    pub(crate) start_error: Option<String>,
    depth_acc: lumap_vision::metric_depth::DepthSnapshotAccumulator,
    last_acc_ts: Option<u64>,
}

impl Default for KinectState {
    fn default() -> Self {
        Self {
            probe_rx: None,
            manual_probe: false,
            probe: KinectHardwareProbe::default(),
            readiness: KinectReadiness::NotConnected,
            initial_probed: false,
            last_probe_at: None,
            receiver: None,
            controller: KinectBridgeController::new(0, 0),
            prev_supervisor_state: BridgeSupervisorState::Disabled,
            standalone_ingest: DepthIngestState::default(),
            latest_report: DepthReport::default(),
            started_at: Instant::now(),
            last_sent_wall_z: None,
            last_sent_tilt: None,
            last_advertised_cameras: Vec::new(),
            start_error: None,
            depth_acc: lumap_vision::metric_depth::DepthSnapshotAccumulator::default(),
            last_acc_ts: None,
        }
    }
}

impl KinectState {
    /// True while a probe, local receiver, or bridge process needs periodic polling.
    pub(crate) fn needs_background_poll(&self) -> bool {
        self.probe_rx.is_some() || self.receiver.is_some() || self.controller.is_running()
    }

    /// Returns an accumulated metric depth snapshot, optionally aligned to camera space.
    #[allow(
        dead_code,
        reason = "groundwork: scan-kinect-metric-depth-fusion reads it"
    )]
    pub(crate) fn metric_depth_snapshot(
        &self,
        aligned_to_camera: bool,
    ) -> Option<lumap_vision::metric_depth::MetricDepthMap> {
        self.depth_acc.snapshot(aligned_to_camera)
    }

    /// Clones the active localhost depth bridge receiver, if started.
    pub(crate) fn receiver(&self) -> Option<Arc<DepthBridgeReceiver>> {
        self.receiver.clone()
    }

    /// Returns the most recently ingested depth/body report.
    pub(crate) fn latest_report(&self) -> &DepthReport {
        &self.latest_report
    }

    /// Starts a non-blocking background hardware/driver/power probe thread.
    pub(crate) fn start_probe(&mut self, now: Instant, manual: bool) {
        if self.probe_rx.is_some() {
            if manual {
                self.manual_probe = true;
            }
            return;
        }
        self.last_probe_at = Some(now);
        self.initial_probed = true;
        self.manual_probe = manual;
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new()
            .name("lumap-kinect-probe".into())
            .spawn(move || {
                let _ = tx.send(try_probe_kinect_hardware());
            }) {
            Ok(_) => self.probe_rx = Some(rx),
            Err(e) => {
                log::warn!("cannot start Kinect hardware probe: {e}");
                self.probe_rx = None;
                self.manual_probe = false;
            }
        }
    }

    /// Maps persistent sensor selection into the bridge CLI `--sensor` argument.
    pub(crate) const fn sensor_arg(choice: KinectSensorChoice) -> KinectSensorArg {
        match choice {
            KinectSensorChoice::Auto => KinectSensorArg::Auto,
            KinectSensorChoice::V1 => KinectSensorArg::V1,
            KinectSensorChoice::V2 => KinectSensorArg::V2,
        }
    }

    /// Pure activation policy deciding whether the Kinect bridge should run this frame.
    pub(crate) const fn should_run(
        mode: KinectMode,
        sensor: KinectSensorChoice,
        readiness: &KinectReadiness,
        camera_busy: bool,
        optical_scan_active: bool,
    ) -> bool {
        if camera_busy || optical_scan_active {
            return false;
        }
        match mode {
            KinectMode::Off => false,
            KinectMode::On => true,
            KinectMode::Auto => {
                matches!(readiness, KinectReadiness::Ready { .. })
                    || (matches!(readiness, KinectReadiness::MultipleDetected)
                        && !matches!(sensor, KinectSensorChoice::Auto))
            }
        }
    }

    fn poll_probe(&mut self) {
        let Some(rx) = self.probe_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Some(probe)) => {
                let was_connected = !matches!(self.readiness, KinectReadiness::NotConnected);
                self.probe = probe;
                self.readiness = evaluate_readiness(&self.probe, kinect_bridge_path().is_some());
                self.probe_rx = None;
                self.manual_probe = false;
                if was_connected && matches!(self.readiness, KinectReadiness::NotConnected) {
                    self.clear_stale_after_unplug();
                }
            }
            Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                self.probe_rx = None;
                self.manual_probe = false;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn clear_stale_after_unplug(&mut self) {
        self.standalone_ingest = DepthIngestState::default();
        self.latest_report = DepthReport::default();
        self.depth_acc.clear();
        self.last_acc_ts = None;
        self.last_advertised_cameras.clear();
        self.start_error = None;
        lumap_sources::live_input::kinect_camera::clear_color_frames();
    }
}

impl LumapApp {
    /// Ticks Kinect hardware probing, bridge supervision, standalone ingest, and panel sync.
    pub(crate) fn tick_kinect(&mut self, now: Instant) {
        self.live.kinect.poll_probe();
        if !cfg!(test) && self.live.kinect.probe_rx.is_none() {
            let should_reprobe =
                matches!(
                    self.live.kinect.readiness,
                    KinectReadiness::NotConnected
                        | KinectReadiness::NeedsDriver { .. }
                        | KinectReadiness::NeedsXbox360Sdk
                        | KinectReadiness::NeedsPower { .. }
                        | KinectReadiness::NeedsRestart { .. }
                        | KinectReadiness::NeedsBridgeBinary { .. }
                        | KinectReadiness::MultipleDetected
                ) || (matches!(self.live.kinect.readiness, KinectReadiness::Ready { .. })
                    && !self.live.kinect.latest_report.active);
            let due = !self.live.kinect.initial_probed
                || (should_reprobe
                    && self
                        .live
                        .kinect
                        .last_probe_at
                        .is_some_and(|at| now.saturating_duration_since(at) >= PROBE_INTERVAL));
            if due {
                self.live.kinect.start_probe(now, false);
            }
        }
        let clamped = self.settings.kinect.clamped();
        let chosen = self.editor.project.camera.main_camera();
        let using_kinect_cam = is_kinect_bridge_camera(&chosen)
            || (chosen.is_empty()
                && self
                    .camera
                    .devices()
                    .first()
                    .is_some_and(|d| is_kinect_bridge_camera(&d.name)));
        let optical_scan_blocks = self.optical_scan_active() && !using_kinect_cam;
        let mut want_running = KinectState::should_run(
            clamped.mode,
            clamped.sensor,
            &self.live.kinect.readiness,
            self.live.camera_busy,
            optical_scan_blocks,
        );
        let hardware_present = !matches!(self.live.kinect.readiness, KinectReadiness::NotConnected)
            || clamped.mode == KinectMode::On;
        if !self.live.camera_busy
            && !optical_scan_blocks
            && clamped.mode != KinectMode::Off
            && hardware_present
            && !cfg!(test)
            && kinect_camera_wanted()
        {
            want_running = true;
        }
        self.sync_kinect_supervisor(want_running, &clamped, now);
        let cur_sup = self.live.kinect.controller.state().clone();
        let exited_or_gave_up = cur_sup != self.live.kinect.prev_supervisor_state
            && matches!(
                cur_sup,
                BridgeSupervisorState::Exited | BridgeSupervisorState::GaveUp
            );
        self.live.kinect.prev_supervisor_state = cur_sup;
        if exited_or_gave_up && !cfg!(test) {
            self.live.kinect.start_probe(now, false);
        }
        self.poll_kinect_ingest(now);
        self.sync_advertised_kinect_cameras(&clamped);
        self.sync_kinect_panel(clamped);
    }

    fn sync_advertised_kinect_cameras(&mut self, clamped: &KinectSettings) {
        if cfg!(test) {
            return;
        }
        let models = if clamped.mode == KinectMode::Off {
            Vec::new()
        } else {
            match self.live.kinect.readiness {
                KinectReadiness::Ready { model } => vec![model],
                KinectReadiness::MultipleDetected => vec![KinectModel::V1, KinectModel::V2],
                _ if self.live.kinect.latest_report.active => {
                    let is_v2 = self
                        .live
                        .kinect
                        .latest_report
                        .mask
                        .as_deref()
                        .is_some_and(|m| m.sensor == SensorKind::KinectV2);
                    vec![if is_v2 {
                        KinectModel::V2
                    } else {
                        KinectModel::V1
                    }]
                }
                _ => Vec::new(),
            }
        };
        set_available_kinect_cameras(&models);
        if models != self.live.kinect.last_advertised_cameras {
            self.live.kinect.last_advertised_cameras = models;
            self.camera.refresh();
        }
    }

    fn sync_kinect_supervisor(
        &mut self,
        want_running: bool,
        clamped: &KinectSettings,
        now: Instant,
    ) {
        if !want_running {
            self.live.kinect.controller.set_enabled(false);
            self.live.kinect.last_sent_wall_z = None;
            self.live.kinect.last_sent_tilt = None;
            if let Some(rx) = self.live.kinect.receiver.take() {
                rx.stop();
            }
            return;
        }
        if self.live.kinect.receiver.is_none() {
            match DepthBridgeReceiver::start(0, 0) {
                Ok(rx) => {
                    self.live.kinect.receiver = Some(Arc::new(rx));
                    self.live.kinect.start_error = None;
                }
                Err(e) => {
                    self.live.kinect.start_error =
                        Some(format!("Could not open local depth port: {e}"));
                    self.live.kinect.controller.set_enabled(false);
                    return;
                }
            }
        }
        let Some(rx) = self.live.kinect.receiver.as_ref() else {
            return;
        };
        let (tcp_port, udp_port) = (rx.tcp_addr().port(), rx.udp_addr().port());
        self.live.kinect.controller.set_ports(tcp_port, udp_port);
        self.live.kinect.controller.set_config(KinectBridgeConfig {
            sensor: KinectState::sensor_arg(clamped.sensor),
            wall_z_m: clamped.wall_distance_m,
            override_exe: None,
        });
        self.live.kinect.controller.set_enabled(true);
        self.live.kinect.controller.tick(now);
        if self.live.kinect.controller.is_running() {
            self.push_live_kinect_controls(clamped);
        } else {
            self.live.kinect.last_sent_wall_z = None;
            self.live.kinect.last_sent_tilt = None;
        }
    }

    fn push_live_kinect_controls(&mut self, clamped: &KinectSettings) {
        let wall_changed = self
            .live
            .kinect
            .last_sent_wall_z
            .is_none_or(|prev| (prev - clamped.wall_distance_m).abs() > 1e-4);
        if wall_changed
            && self
                .live
                .kinect
                .controller
                .send_wall_z(clamped.wall_distance_m)
        {
            self.live.kinect.last_sent_wall_z = Some(clamped.wall_distance_m);
        }
        // Avoid jerking the physical tilt motor to 0 deg unasked on startup.
        if self.live.kinect.last_sent_tilt != Some(clamped.tilt_degrees)
            && (clamped.tilt_degrees != 0 || self.live.kinect.last_sent_tilt.is_some())
            && self.live.kinect.controller.send_tilt(clamped.tilt_degrees)
        {
            self.live.kinect.last_sent_tilt = Some(clamped.tilt_degrees);
        }
    }

    fn poll_kinect_ingest(&mut self, now: Instant) {
        let now_s = now
            .saturating_duration_since(self.live.kinect.started_at)
            .as_secs_f64();
        let disconnected = !self.live.kinect.controller.is_running()
            && matches!(self.live.kinect.readiness, KinectReadiness::NotConnected)
            && self.settings.kinect.mode != KinectMode::On;
        if disconnected {
            self.live.kinect.latest_report = DepthReport::default();
            return;
        }
        if let Some(v) = &self.vision {
            self.live.kinect.latest_report = v.seen().depth;
        } else if let Some(rx) = &self.live.kinect.receiver {
            let poll = rx.poll();
            if self.live.kinect.standalone_ingest.poll_raw(
                poll.latest_frame.as_deref(),
                &poll.osc_packets,
                now_s,
            ) {
                log::info!("{}", self.live.kinect.standalone_ingest.status_text());
            }
            self.live.kinect.latest_report = self.live.kinect.standalone_ingest.report();
        } else {
            if self.live.kinect.standalone_ingest.tick_watchdog(now_s) {
                log::info!("{}", self.live.kinect.standalone_ingest.status_text());
            }
            self.live.kinect.latest_report = self.live.kinect.standalone_ingest.report();
        }
        if self.live.kinect.latest_report.active {
            if let Some(mask) = self.live.kinect.latest_report.mask.as_deref() {
                if Some(mask.timestamp_ms) != self.live.kinect.last_acc_ts {
                    self.live.kinect.last_acc_ts = Some(mask.timestamp_ms);
                    self.live.kinect.depth_acc.push(mask);
                }
            }
        }
    }

    fn sync_kinect_panel(&mut self, clamped: KinectSettings) {
        let chosen = self.editor.project.camera.main_camera();
        let is_room_camera = if chosen.is_empty() {
            self.camera
                .devices()
                .first()
                .is_some_and(|d| is_kinect_bridge_camera(&d.name))
        } else {
            is_kinect_bridge_camera(&chosen)
        };
        let k = &self.live.kinect;
        let p = &mut self.panels.kinect;
        p.readiness = k.readiness.clone();
        p.probing = k.probe_rx.is_some() && k.manual_probe;
        p.supervisor_state = k.controller.state().clone();
        p.supervisor_status = k.controller.status().to_string();
        p.last_error = k
            .start_error
            .clone()
            .or_else(|| k.controller.last_error().map(str::to_string));
        p.report = k.latest_report.clone();
        p.settings = clamped;
        p.has_scan = !self.editor.scans.ready().is_empty();
        p.is_room_camera = is_room_camera;
        if matches!(k.readiness, KinectReadiness::NotConnected)
            && !k.latest_report.active
            && k.controller.state() == &BridgeSupervisorState::Disabled
        {
            p.depth_tex = None;
            p.cached_wall_depth = None;
            p.last_sensor_kind = None;
            p.show_depth_preview = false;
        }
    }

    /// Handles a user action emitted by the Kinect controls in the Camera card.
    pub(crate) fn handle_kinect_action(&mut self, action: &KinectAction, now: Instant) {
        match *action {
            KinectAction::CheckAgain => {
                self.live.kinect.start_probe(now, true);
            }
            KinectAction::TryAgain => {
                self.live.kinect.controller.try_again();
                self.live.kinect.start_error = None;
            }
            KinectAction::OpenDriverPage(model) => {
                open_kinect_driver_page(model);
            }
            KinectAction::UseAsRoomCamera(model) => {
                let cam_name = camera_name_for_model(model).to_string();
                self.camera.refresh();
                self.editor
                    .edit(move |p| p.camera.choose_main_camera(cam_name));
                self.panels.camera_preview = true;
                self.panels.kinect.is_room_camera = true;
            }
            KinectAction::SetMode(mode) => {
                self.settings.kinect.mode = mode;
                self.settings.save();
                self.panels.kinect.settings = self.settings.kinect.clamped();
            }
            KinectAction::SetSensor(sensor) => {
                self.settings.kinect.sensor = sensor;
                self.settings.save();
                let clamped = self.settings.kinect.clamped();
                self.panels.kinect.settings = clamped.clone();
                if self.live.kinect.controller.is_running() {
                    let (tcp_port, udp_port) = self
                        .live
                        .kinect
                        .receiver
                        .as_ref()
                        .map_or((0, 0), |rx| (rx.tcp_addr().port(), rx.udp_addr().port()));
                    let cfg = KinectBridgeConfig {
                        sensor: KinectState::sensor_arg(sensor),
                        wall_z_m: clamped.wall_distance_m,
                        override_exe: None,
                    };
                    self.live
                        .kinect
                        .controller
                        .restart_with(cfg, tcp_port, udp_port);
                    self.live.kinect.last_sent_wall_z = None;
                    self.live.kinect.last_sent_tilt = None;
                }
            }
            KinectAction::SetWallDistance(z) => {
                self.settings.kinect.wall_distance_m = z;
                self.settings.kinect = self.settings.kinect.clamped();
                self.settings.save();
                let clamped_z = self.settings.kinect.wall_distance_m;
                self.panels.kinect.settings = self.settings.kinect.clone();
                if self.live.kinect.controller.send_wall_z(clamped_z) {
                    self.live.kinect.last_sent_wall_z = Some(clamped_z);
                }
            }
            KinectAction::SetTilt(deg) => {
                self.settings.kinect.tilt_degrees = deg;
                self.settings.kinect = self.settings.kinect.clamped();
                self.settings.save();
                let clamped_deg = self.settings.kinect.tilt_degrees;
                self.panels.kinect.settings = self.settings.kinect.clone();
                if self.live.kinect.controller.send_tilt(clamped_deg) {
                    self.live.kinect.last_sent_tilt = Some(clamped_deg);
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::editor::panels::Actions;
    use crate::editor::Editor;
    use lumap_core::camview::CameraView;
    use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot};
    use lumap_sources::live_input::depth_bridge::send_tcp_frame;
    use lumap_sources::live_input::kinect_probe::KinectModel;
    use lumap_vision::depth_input::{
        encode_depth_frame, DepthMaskFrame, SensorKind, WATCHDOG_TIMEOUT_SECS,
    };
    use std::net::UdpSocket;

    fn test_app() -> LumapApp {
        crate::editor::ui_tests::app(Editor::new(demo_project(), None))
    }

    fn person_frame(width: u32, height: u32) -> DepthMaskFrame {
        let mut sil = vec![0u8; (width * height) as usize];
        for y in (height / 4)..(height * 3 / 4) {
            for x in (width / 3)..(width * 2 / 3) {
                sil[(y * width + x) as usize] = 255;
            }
        }
        DepthMaskFrame {
            width,
            height,
            silhouette: sil,
            depth_mm: None,
            sensor: SensorKind::KinectV1,
            timestamp_ms: 42,
        }
    }

    #[test]
    fn should_run_policy_matrix() {
        let ready = KinectReadiness::Ready {
            model: KinectModel::V1,
        };
        let multi = KinectReadiness::MultipleDetected;
        let missing = KinectReadiness::NotConnected;
        let needs_drv = KinectReadiness::NeedsDriver {
            model: KinectModel::V2,
            also_check_power: false,
        };

        assert!(!KinectState::should_run(
            KinectMode::Off,
            KinectSensorChoice::Auto,
            &ready,
            false,
            false
        ));
        assert!(!KinectState::should_run(
            KinectMode::On,
            KinectSensorChoice::Auto,
            &ready,
            true,
            false
        ));
        assert!(!KinectState::should_run(
            KinectMode::On,
            KinectSensorChoice::Auto,
            &ready,
            false,
            true
        ));
        assert!(KinectState::should_run(
            KinectMode::On,
            KinectSensorChoice::Auto,
            &missing,
            false,
            false
        ));
        assert!(KinectState::should_run(
            KinectMode::Auto,
            KinectSensorChoice::Auto,
            &ready,
            false,
            false
        ));
        assert!(!KinectState::should_run(
            KinectMode::Auto,
            KinectSensorChoice::Auto,
            &missing,
            false,
            false
        ));
        assert!(!KinectState::should_run(
            KinectMode::Auto,
            KinectSensorChoice::Auto,
            &needs_drv,
            false,
            false
        ));
        assert!(!KinectState::should_run(
            KinectMode::Auto,
            KinectSensorChoice::Auto,
            &multi,
            false,
            false
        ));
        assert!(KinectState::should_run(
            KinectMode::Auto,
            KinectSensorChoice::V2,
            &multi,
            false,
            false
        ));
    }

    #[test]
    fn poll_probe_updates_readiness_and_preserves_prior_on_none() {
        let mut app = test_app();
        app.live.kinect.readiness = KinectReadiness::Ready {
            model: KinectModel::V1,
        };
        let (tx, rx) = mpsc::channel();
        app.live.kinect.probe_rx = Some(rx);
        app.live.kinect.manual_probe = true;
        tx.send(None).unwrap();
        app.tick_kinect(Instant::now());
        assert!(app.live.kinect.probe_rx.is_none());
        assert!(!app.panels.kinect.probing);
        assert_eq!(
            app.live.kinect.readiness,
            KinectReadiness::Ready {
                model: KinectModel::V1
            }
        );

        let (tx, rx) = mpsc::channel();
        app.live.kinect.probe_rx = Some(rx);
        tx.send(Some(KinectHardwareProbe::default())).unwrap();
        app.tick_kinect(Instant::now());
        assert!(app.live.kinect.probe_rx.is_none());
        assert_eq!(app.live.kinect.readiness, KinectReadiness::NotConnected);
        assert!(!app.panels.kinect.probing);
        assert_eq!(app.panels.kinect.readiness, KinectReadiness::NotConnected);
    }

    #[test]
    fn actions_clamp_persist_and_dispatch_via_lab_check_actions() {
        let mut app = test_app();
        let now = Instant::now();
        app.live.kinect.start_error = Some("port busy".into());

        let actions = Actions {
            kinect: Some(KinectAction::TryAgain),
            ..Actions::default()
        };
        app.run_lab_check_actions(&actions, now);
        assert_eq!(app.live.kinect.start_error, None);

        app.handle_kinect_action(&KinectAction::SetMode(KinectMode::On), now);
        assert_eq!(app.settings.kinect.mode, KinectMode::On);

        app.handle_kinect_action(&KinectAction::SetSensor(KinectSensorChoice::V2), now);
        assert_eq!(app.settings.kinect.sensor, KinectSensorChoice::V2);

        app.handle_kinect_action(&KinectAction::SetWallDistance(99.0), now);
        assert!((app.settings.kinect.wall_distance_m - 8.0).abs() < 1e-5);
        app.handle_kinect_action(&KinectAction::SetWallDistance(f32::NAN), now);
        assert!((app.settings.kinect.wall_distance_m - 2.2).abs() < 1e-5);

        app.handle_kinect_action(&KinectAction::SetTilt(-45), now);
        assert_eq!(app.settings.kinect.tilt_degrees, -27);
    }

    fn send_wall_touch_udp(udp_addr: std::net::SocketAddr) {
        let udp_tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut touch_pkt = Vec::new();
        touch_pkt.extend_from_slice(b"/lumap/bridge/touch/wall\0\0\0\0");
        touch_pkt.extend_from_slice(b",ffff\0\0\0");
        for val in [0.5f32, 0.5, 0.02, 1.0] {
            touch_pkt.extend_from_slice(&val.to_be_bytes());
        }
        udp_tx.send_to(&touch_pkt, udp_addr).unwrap();
    }

    #[test]
    fn standalone_kinect_polls_feeds_dark_room_presence_streams_osc_and_dims_beams() {
        let mut app = test_app();
        let t0 = Instant::now();
        app.live.kinect.started_at = t0;
        app.settings.kinect.mode = KinectMode::On;
        app.editor.project.camera.views.push(CameraSlot {
            id: "kinect-slot".into(),
            name: "Kinect".into(),
            kind: CameraKind::Device {
                device: "missing-webcam".into(),
            },
            role: CameraRole::Main,
            view: CameraView::default(),
            beam_dimming: true,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::Auto,
        });

        // First tick opens the localhost receiver because mode is On.
        app.tick_kinect(t0);
        let rx = app.live.kinect.receiver().unwrap();
        let (tcp_addr, udp_addr) = (rx.tcp_addr(), rx.udp_addr());

        // Send a Kinect silhouette frame over TCP and a wall-touch OSC packet over UDP.
        let wire = encode_depth_frame(&person_frame(32, 18)).unwrap();
        send_tcp_frame(tcp_addr, &wire).unwrap();

        let osc_rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        osc_rx
            .set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        app.editor.project.game.enabled = true;
        app.editor.project.game.stream_vision = true;
        app.editor.project.game.osc_host = "127.0.0.1".into();
        app.editor.project.game.osc_port = osc_rx.local_addr().unwrap().port();
        let asked = app.editor.asked_game().unwrap();
        app.editor.allow_address(&asked);
        assert!(app.editor.game_messages_may_go());
        send_wall_touch_udp(udp_addr);

        let deadline = Instant::now() + Duration::from_secs(3);
        let now = loop {
            let step = Instant::now();
            app.tick_kinect(step);
            if app.live.kinect.latest_report().active
                && app.live.kinect.latest_report().mask.is_some()
                && !app.live.kinect.latest_report().touches.is_empty()
            {
                break step;
            }
            assert!(
                Instant::now() < deadline,
                "standalone Kinect frame did not arrive"
            );
            std::thread::sleep(Duration::from_millis(10));
        };

        assert!(app.vision.is_none());
        assert!(app.panels.kinect.report.active);

        // Standalone dark-room presence and Game Mode OSC work with zero webcam.
        let reading = app
            .watch_vision(now, true)
            .expect("standalone Kinect presence");
        assert!(!reading.is_cannot_see());
        assert!(reading.motion > 0.1);

        let mut buf = [0u8; 2048];
        let mut got_touch_osc = false;
        while let Ok((n, _)) = osc_rx.recv_from(&mut buf) {
            if buf[..n].starts_with(b"/lumap/stage/touch/wall") {
                got_touch_osc = true;
                break;
            }
        }
        assert!(
            got_touch_osc,
            "expected /lumap/stage/touch/wall over Game Mode OSC"
        );

        // Beam dimming merges Kinect silhouette for Kinect-only rigs with beam_dimming enabled.
        // Owner rule D1 starts RasterRamp completely dark (255) and rises over RISE_SECS (0.5 s).
        app.tick_beams(now);
        let proj_id = app
            .editor
            .project
            .outputs
            .iter()
            .find(|o| o.enabled)
            .unwrap()
            .id
            .clone();
        let mid = {
            let first = app.editor.beams.get(&proj_id).expect("Kinect beam raster");
            let mid = (first.height as usize / 2) * first.width as usize + first.width as usize / 2;
            assert_eq!(first.data[mid], 255);
            assert_eq!(first.data[0], 255);
            mid
        };
        let mut beam_now = now;
        for _ in 0..12 {
            beam_now += Duration::from_millis(50);
            app.tick_beams(beam_now);
        }
        let raster = app.editor.beams.get(&proj_id).expect("Kinect beam raster");
        assert_eq!(raster.data[mid], 255);
        assert_eq!(raster.data[0], 0);

        // Watchdog falls back cleanly after 1.5 s without new frames.
        app.settings.kinect.mode = KinectMode::Off;
        app.tick_kinect(now + Duration::from_secs_f64(WATCHDOG_TIMEOUT_SECS + 0.1));
        assert!(app.live.kinect.receiver().is_none());
        assert!(!app.live.kinect.latest_report().active);
    }

    #[test]
    fn unplugging_kinect_clears_report_depth_cache_and_hides_card() {
        let mut app = test_app();
        let now = Instant::now();
        app.live.kinect.readiness = KinectReadiness::Ready {
            model: KinectModel::V1,
        };
        app.live.kinect.latest_report = DepthReport {
            active: true,
            status:
                "The depth sensor stopped answering; switched back to standard webcam tracking."
                    .to_string(),
            ..DepthReport::default()
        };
        app.live.kinect.last_advertised_cameras = vec![KinectModel::V1];
        app.panels.kinect.show_depth_preview = true;
        app.panels.kinect.cached_wall_depth = Some((100, 2.0));
        app.panels.kinect.last_sensor_kind = Some(SensorKind::KinectV1);

        let (tx, rx) = mpsc::channel();
        tx.send(Some(KinectHardwareProbe::default())).unwrap();
        app.live.kinect.probe_rx = Some(rx);
        app.tick_kinect(now);

        assert_eq!(app.live.kinect.readiness, KinectReadiness::NotConnected);
        assert!(!app.live.kinect.latest_report.active);
        assert!(app.live.kinect.latest_report.status.is_empty());
        assert!(app.panels.kinect.depth_tex.is_none());
        assert!(app.panels.kinect.cached_wall_depth.is_none());
        assert!(app.panels.kinect.last_sensor_kind.is_none());
        assert!(!app.panels.kinect.show_depth_preview);
        assert!(app.live.kinect.last_advertised_cameras.is_empty());
    }
}
