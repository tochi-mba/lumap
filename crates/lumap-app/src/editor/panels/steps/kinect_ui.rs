//! Camera card UI for optional Kinect depth sensors: hardware readiness guidance, live status,
//! colour-mapped depth heatmap preview with hand markers, wall distance, and Kinect v1 tilt.

use super::super::Actions;
use crate::theme::PillTone;
use eframe::egui::{self, Color32, ColorImage, RichText, Stroke};
use lumap_session::kinect_settings::{
    KinectMode, KinectSensorChoice, KinectSettings, MAX_TILT_DEGREES, MAX_WALL_DISTANCE_M,
    MIN_TILT_DEGREES, MIN_WALL_DISTANCE_M,
};
use lumap_sources::live_input::kinect::BridgeSupervisorState;
use lumap_sources::live_input::kinect_probe::{KinectModel, KinectReadiness};
use lumap_vision::depth_input::{BridgeHand, DepthMaskFrame, DepthReport, SensorKind};

/// Maximum width of the rendered depth heatmap preview image, in pixels.
const PREVIEW_MAX_W: u32 = 240;
/// Maximum height of the rendered depth heatmap preview image, in pixels.
const PREVIEW_MAX_H: u32 = 180;
/// Near bound of the depth colour gradient, in millimetres.
const DEPTH_NEAR_MM: f32 = 500.0;
/// Far bound of the depth colour gradient, in millimetres.
const DEPTH_FAR_MM: f32 = 4500.0;
/// Hand marker circle radius in preview pixels.
const HAND_RADIUS_PX: i32 = 4;
/// Dark slate background colour for pixels with no depth return.
const SLATE_BG: [u8; 3] = [18, 22, 28];
/// Emerald/mint highlight colour blended over tracked person silhouette pixels.
const SILHOUETTE_MINT: [u8; 3] = [64, 240, 165];
/// Amber marker colour for pinching hands.
const PINCH_AMBER: Color32 = Color32::from_rgb(240, 180, 41);
/// White marker colour for open tracked hands.
const HAND_WHITE: Color32 = Color32::WHITE;
/// Hold duration for the last valid centre wall depth across brief IR dropouts.
const WALL_DEPTH_HOLD_MS: u64 = 1_500;

/// Actions emitted by the Kinect controls inside the Camera card.
#[derive(Debug, Clone, PartialEq)]
pub enum KinectAction {
    /// Re-run hardware, driver, and power detection.
    CheckAgain,
    /// Clear retry backoff and try starting the depth helper again.
    TryAgain,
    /// Open the official Microsoft driver download page for a Kinect model.
    OpenDriverPage(KinectModel),
    /// Select the Kinect's RGB camera as the room camera and show its preview.
    UseAsRoomCamera(KinectModel),
    /// Change the bridge activation mode (`Auto`, `On`, or `Off`).
    SetMode(KinectMode),
    /// Choose which Kinect generation to use (`Auto`, `V1`, or `V2`).
    SetSensor(KinectSensorChoice),
    /// Update the wall distance setting in metres (`0.5..=8.0`).
    SetWallDistance(f32),
    /// Update the Kinect v1 motor tilt angle in degrees (`-27..=27`).
    SetTilt(i8),
}

/// Transient UI and mirrored status state for the Kinect section of the Camera card.
#[allow(clippy::struct_excessive_bools)]
pub struct KinectPanelState {
    /// Latest evaluated hardware/driver/power readiness state.
    pub readiness: KinectReadiness,
    /// True while a background hardware probe is running.
    pub probing: bool,
    /// Current lifecycle state of the depth helper process.
    pub supervisor_state: BridgeSupervisorState,
    /// Latest plain-English status line from the supervisor.
    pub supervisor_status: String,
    /// Last error line captured from the helper's stderr, if any.
    pub last_error: Option<String>,
    /// Latest vision depth ingest report (active flag, mask, hands, status).
    pub report: DepthReport,
    /// Mirrored persistent Kinect settings.
    pub settings: KinectSettings,
    /// True when the active show has a room scan to map Kinect hands into room space.
    pub has_scan: bool,
    /// True when the Kinect RGB camera is currently selected as the room camera.
    pub is_room_camera: bool,
    /// Whether the inline depth heatmap preview is expanded.
    pub show_depth_preview: bool,
    /// Cached egui texture paired with the `DepthMaskFrame::timestamp_ms` it came from.
    pub depth_tex: Option<(u64, egui::TextureHandle)>,
    /// Last valid centre wall depth paired with the `DepthMaskFrame::timestamp_ms` it came from.
    pub cached_wall_depth: Option<(u64, f32)>,
    /// Latched once hands are seen without a room scan so the hint does not blink on dropout.
    pub saw_hands_without_scan: bool,
    /// Last seen sensor generation so the v1 Tilt row stays visible across brief mask gaps.
    pub last_sensor_kind: Option<SensorKind>,
    /// Pending wall-distance slider value while dragging (committed on release).
    pub draft_wall_m: Option<f32>,
    /// Pending tilt slider value while dragging (committed on release).
    pub draft_tilt_deg: Option<i8>,
}

impl Default for KinectPanelState {
    fn default() -> Self {
        Self {
            readiness: KinectReadiness::NotConnected,
            probing: false,
            supervisor_state: BridgeSupervisorState::Disabled,
            supervisor_status: String::new(),
            last_error: None,
            report: DepthReport::default(),
            settings: KinectSettings::default(),
            has_scan: false,
            is_room_camera: false,
            show_depth_preview: false,
            depth_tex: None,
            cached_wall_depth: None,
            saw_hands_without_scan: false,
            last_sensor_kind: None,
            draft_wall_m: None,
            draft_tilt_deg: None,
        }
    }
}

fn has_custom_report_status(status: &str) -> bool {
    let trimmed = status.trim();
    !trimmed.is_empty() && !trimmed.starts_with("Using standard")
}

fn is_hidden(state: &KinectPanelState) -> bool {
    matches!(state.readiness, KinectReadiness::NotConnected)
        && state.supervisor_state == BridgeSupervisorState::Disabled
        && !state.report.active
        && state.last_error.is_none()
        && !has_custom_report_status(&state.report.status)
}

fn status_header(ui: &mut egui::Ui, pill_text: &str, tone: PillTone) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Depth sensor")
                .family(crate::theme::strong_family())
                .color(crate::theme::TEXT),
        );
        crate::theme::pill_tone(ui, pill_text, tone);
    });
}

fn mode_label(mode: KinectMode) -> &'static str {
    match mode {
        KinectMode::Auto => "Auto",
        KinectMode::On => "On",
        KinectMode::Off => "Off",
    }
}

fn sensor_label(sensor: KinectSensorChoice) -> &'static str {
    match sensor {
        KinectSensorChoice::Auto => "Auto",
        KinectSensorChoice::V1 => "v1",
        KinectSensorChoice::V2 => "v2",
    }
}

fn driver_button_label(model: KinectModel) -> &'static str {
    match model {
        KinectModel::V1 => "Get Kinect v1.8 driver",
        KinectModel::V2 => "Get Kinect v2.0 driver",
    }
}

/// Renders the optional Kinect depth sensor section inside the Camera card.
///
/// Renders nothing when no Kinect is connected, the helper is disabled, depth is inactive,
/// and there is no error or non-default status to report.
pub fn section(ui: &mut egui::Ui, state: &mut KinectPanelState, actions: &mut Actions) {
    if is_hidden(state) {
        return;
    }
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(crate::theme::TOKENS.radius_sm))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_body(ui, state, actions);
        });
}

fn section_body(ui: &mut egui::Ui, state: &mut KinectPanelState, actions: &mut Actions) {
    if state.report.active {
        active_body(ui, state, actions);
        return;
    }
    match state.readiness.clone() {
        KinectReadiness::NeedsDriver {
            model,
            also_check_power,
        } => {
            needs_driver_body(ui, model, also_check_power, actions);
        }
        KinectReadiness::NeedsXbox360Sdk => {
            needs_xbox360_sdk_body(ui, actions);
        }
        KinectReadiness::NeedsPower { model } => {
            needs_power_body(ui, model, actions);
        }
        KinectReadiness::NeedsRestart { model } => {
            needs_restart_body(ui, model, actions);
        }
        KinectReadiness::NeedsBridgeBinary { model } => {
            needs_bridge_body(ui, Some(model), actions);
        }
        KinectReadiness::MultipleDetected if state.settings.sensor == KinectSensorChoice::Auto => {
            multiple_detected_body(ui, actions);
        }
        _ => {
            bridge_status_body(ui, state, actions);
        }
    }
}

fn needs_driver_body(
    ui: &mut egui::Ui,
    model: KinectModel,
    also_check_power: bool,
    actions: &mut Actions,
) {
    status_header(ui, "Driver needed", PillTone::Warning);
    ui.add(
        egui::Label::new(
            RichText::new(format!(
                "Detected {}. Install {} to turn on dark-room depth and body tracking.",
                model.label(),
                model.driver_label()
            ))
            .small(),
        )
        .wrap(),
    );
    if also_check_power {
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Also check the Kinect 12V power brick (solid green light on the adapter, \
                     blinking green light on the sensor).",
                )
                .weak()
                .small(),
            )
            .wrap(),
        );
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button(driver_button_label(model)).clicked() {
            actions.kinect = Some(KinectAction::OpenDriverPage(model));
        }
        if ui.button("Check again").clicked() {
            actions.kinect = Some(KinectAction::CheckAgain);
        }
    });
}

fn needs_xbox360_sdk_body(ui: &mut egui::Ui, actions: &mut Actions) {
    status_header(ui, "Driver needed", PillTone::Warning);
    ui.add(
        egui::Label::new(
            RichText::new(
                "Detected an Xbox 360 Kinect with only the Runtime v1.8 package installed. \
                 The Runtime-only installer rejects Xbox 360 sensors with DeviceNotSupported; \
                 the full Kinect for Windows SDK v1.8 (KinectSDK-v1.8-Setup.exe) is required.",
            )
            .small(),
        )
        .wrap(),
    );
    ui.add(
        egui::Label::new(
            RichText::new(
                "Unplug the Kinect USB cable, uninstall Kinect for Windows Runtime v1.8, \
                 install KinectSDK-v1.8-Setup.exe, then reconnect and press Check again.",
            )
            .weak()
            .small(),
        )
        .wrap(),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button(driver_button_label(KinectModel::V1)).clicked() {
            actions.kinect = Some(KinectAction::OpenDriverPage(KinectModel::V1));
        }
        if ui.button("Check again").clicked() {
            actions.kinect = Some(KinectAction::CheckAgain);
        }
    });
}

fn needs_power_body(ui: &mut egui::Ui, model: KinectModel, actions: &mut Actions) {
    status_header(ui, "Needs power", PillTone::Warning);
    ui.add(
        egui::Label::new(
            RichText::new(format!(
                "{} is plugged into USB, but its camera is not powered on. Plug in the 12V power \
                 adapter and check for a solid green light.",
                model.label()
            ))
            .small(),
        )
        .wrap(),
    );
    if ui.button("Check again").clicked() {
        actions.kinect = Some(KinectAction::CheckAgain);
    }
}

fn needs_restart_body(ui: &mut egui::Ui, model: KinectModel, actions: &mut Actions) {
    status_header(ui, "Restart needed", PillTone::Warning);
    ui.add(
        egui::Label::new(
            RichText::new(format!(
                "Restart this computer to finish setting up {}.",
                model.label()
            ))
            .small(),
        )
        .wrap(),
    );
    if ui.button("Check again").clicked() {
        actions.kinect = Some(KinectAction::CheckAgain);
    }
}

fn needs_bridge_body(ui: &mut egui::Ui, model: Option<KinectModel>, actions: &mut Actions) {
    status_header(ui, "Helper missing", PillTone::Live);
    let msg = match model {
        Some(m) => format!(
            "{} is ready, but lumap-kinect-bridge.exe is missing beside lumap.exe. Install \
             lumap again.",
            m.label()
        ),
        None => "The Kinect depth helper (lumap-kinect-bridge.exe) is missing beside lumap.exe. \
             Install lumap again."
            .to_string(),
    };
    ui.add(egui::Label::new(RichText::new(msg).small()).wrap());
    if ui.button("Check again").clicked() {
        actions.kinect = Some(KinectAction::CheckAgain);
    }
}

fn multiple_detected_body(ui: &mut egui::Ui, actions: &mut Actions) {
    status_header(ui, "Pick a Kinect", PillTone::Warning);
    ui.add(
        egui::Label::new(
            RichText::new(
                "Both Kinect v1 and Kinect v2 are plugged in. Choose which one lumap should use.",
            )
            .small(),
        )
        .wrap(),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Kinect v1").clicked() {
            actions.kinect = Some(KinectAction::SetSensor(KinectSensorChoice::V1));
        }
        if ui.button("Kinect v2").clicked() {
            actions.kinect = Some(KinectAction::SetSensor(KinectSensorChoice::V2));
        }
    });
}

fn bridge_status_body(ui: &mut egui::Ui, state: &KinectPanelState, actions: &mut Actions) {
    let stopped = matches!(
        state.supervisor_state,
        BridgeSupervisorState::GaveUp
            | BridgeSupervisorState::Exited
            | BridgeSupervisorState::Unavailable(_)
    ) || state.last_error.is_some()
        || has_custom_report_status(&state.report.status);
    if stopped {
        stopped_body(ui, state, actions);
    } else if state.supervisor_state == BridgeSupervisorState::Running {
        status_header(ui, "Starting", PillTone::Warning);
        ui.label(
            RichText::new("Starting Kinect depth helper...")
                .weak()
                .small(),
        );
    } else if state.supervisor_state == BridgeSupervisorState::Missing {
        let model = match state.readiness {
            KinectReadiness::Ready { model } => Some(model),
            _ => None,
        };
        needs_bridge_body(ui, model, actions);
    } else if let KinectReadiness::Ready { model } = state.readiness {
        status_header(ui, "Ready", PillTone::Signal);
        ui.label(
            RichText::new(format!(
                "{} is ready for dark-room tracking.",
                model.label()
            ))
            .weak()
            .small(),
        );
    }
}

fn stopped_body(ui: &mut egui::Ui, state: &KinectPanelState, actions: &mut Actions) {
    status_header(ui, "Stopped", PillTone::Live);
    let mut showed_any = false;
    let report_status = state.report.status.trim();
    let supervisor_status = state.supervisor_status.trim();
    if has_custom_report_status(report_status) {
        ui.add(egui::Label::new(RichText::new(report_status).small()).wrap());
        showed_any = true;
    }
    if !supervisor_status.is_empty() && supervisor_status != report_status {
        ui.add(egui::Label::new(RichText::new(supervisor_status).small()).wrap());
        showed_any = true;
    }
    if let Some(err) = state
        .last_error
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let already_shown = (showed_any && supervisor_status.contains(err))
            || (has_custom_report_status(report_status) && report_status.contains(err));
        if !already_shown {
            ui.add(egui::Label::new(RichText::new(err).weak().small()).wrap());
        }
    }
    if ui.button("Try again").clicked() {
        actions.kinect = Some(KinectAction::TryAgain);
    }
}

fn active_body(ui: &mut egui::Ui, state: &mut KinectPanelState, actions: &mut Actions) {
    status_header(ui, "Active", PillTone::Signal);
    let status = if state.report.status.trim().is_empty() {
        "Kinect depth sensor active (dark-room tracking)"
    } else {
        state.report.status.trim()
    };
    ui.add(egui::Label::new(RichText::new(status).small()).wrap());
    if state.has_scan {
        state.saw_hands_without_scan = false;
    } else if !state.report.hands.is_empty() {
        state.saw_hands_without_scan = true;
    }
    if state.saw_hands_without_scan && !state.has_scan {
        ui.add(
            egui::Label::new(
                RichText::new("Scan the room so lumap knows where the Kinect's hands are.")
                    .color(crate::theme::WARNING)
                    .small(),
            )
            .wrap(),
        );
    }
    let toggle_label = if state.show_depth_preview {
        "Hide depth view"
    } else {
        "Show depth view"
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button(toggle_label).clicked() {
            state.show_depth_preview = !state.show_depth_preview;
        }
        if state.is_room_camera {
            ui.label(RichText::new("Selected as room camera").weak().small());
        } else if ui.button("Use as room camera").clicked() {
            actions.kinect = Some(KinectAction::UseAsRoomCamera(active_model(state)));
        }
    });
    if state.show_depth_preview {
        draw_depth_preview(ui, state);
    }
    active_controls(ui, state, actions);
}

fn active_model(state: &KinectPanelState) -> KinectModel {
    if state
        .report
        .mask
        .as_deref()
        .is_some_and(|m| m.sensor == SensorKind::KinectV2)
        || matches!(
            state.readiness,
            KinectReadiness::Ready {
                model: KinectModel::V2
            }
        )
        || state.settings.sensor == KinectSensorChoice::V2
    {
        KinectModel::V2
    } else {
        KinectModel::V1
    }
}

/// Computes the median centre depth in metres rounded to `0.05 m`, clamped to wall bounds.
#[must_use]
pub fn center_wall_depth_m(mask: &DepthMaskFrame) -> Option<f32> {
    let depth = mask.depth_mm.as_deref()?;
    let (w, h) = (mask.width as usize, mask.height as usize);
    if w == 0 || h == 0 || depth.len() < w * h {
        return None;
    }
    let half = 32usize;
    let cx = w / 2;
    let cy = h / 2;
    let x0 = cx.saturating_sub(half);
    let x1 = (cx + half).min(w);
    let y0 = cy.saturating_sub(half);
    let y1 = (cy + half).min(h);
    let mut samples = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let mm = depth[y * w + x];
            if (500..=8000).contains(&mm) {
                samples.push(mm);
            }
        }
    }
    if samples.is_empty() {
        return None;
    }
    samples.sort_unstable();
    let median_mm = samples[samples.len() / 2];
    let rounded = (f32::from(median_mm) / 1000.0 * 20.0).round() / 20.0;
    Some(rounded.clamp(MIN_WALL_DISTANCE_M, MAX_WALL_DISTANCE_M))
}

fn draw_depth_preview(ui: &mut egui::Ui, state: &mut KinectPanelState) {
    if let Some(mask) = state.report.mask.as_deref() {
        state.last_sensor_kind = Some(mask.sensor);
        let stale = state
            .depth_tex
            .as_ref()
            .is_none_or(|(ts, _)| *ts != mask.timestamp_ms);
        if stale {
            let image = depth_preview_image(mask, &state.report.hands);
            if let Some((ts, tex)) = &mut state.depth_tex {
                tex.set(image, egui::TextureOptions::LINEAR);
                *ts = mask.timestamp_ms;
            } else {
                let tex = ui.ctx().load_texture(
                    "kinect-depth-preview",
                    image,
                    egui::TextureOptions::LINEAR,
                );
                state.depth_tex = Some((mask.timestamp_ms, tex));
            }
        }
    }
    let Some((_, tex)) = &state.depth_tex else {
        ui.label(RichText::new("Waiting for a depth frame...").weak().small());
        return;
    };
    let size = tex.size_vec2();
    let w = ui.available_width().min(PREVIEW_MAX_W as f32);
    let h = w * size.y / size.x.max(1.0);
    let response = ui.add(
        egui::Image::new((tex.id(), egui::vec2(w, h)))
            .corner_radius(egui::CornerRadius::same(crate::theme::TOKENS.radius_sm)),
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Kinect depth preview"));
}

fn stable_wall_depth_m(state: &mut KinectPanelState) -> Option<f32> {
    if !state.report.active {
        state.cached_wall_depth = None;
        return None;
    }
    let Some(mask) = state.report.mask.as_deref() else {
        state.cached_wall_depth = None;
        return None;
    };
    if let Some(m) = center_wall_depth_m(mask) {
        state.cached_wall_depth = Some((mask.timestamp_ms, m));
        return Some(m);
    }
    if let Some((ts, m)) = state.cached_wall_depth {
        if mask.timestamp_ms >= ts && mask.timestamp_ms.saturating_sub(ts) <= WALL_DEPTH_HOLD_MS {
            return Some(m);
        }
    }
    state.cached_wall_depth = None;
    None
}

fn active_controls(ui: &mut egui::Ui, state: &mut KinectPanelState, actions: &mut Actions) {
    if let Some(mask) = state.report.mask.as_deref() {
        state.last_sensor_kind = Some(mask.sensor);
    }
    ui.horizontal(|ui| {
        let mut wall = state.draft_wall_m.unwrap_or(state.settings.wall_distance_m);
        let wall_resp = ui.add(
            egui::Slider::new(&mut wall, MIN_WALL_DISTANCE_M..=MAX_WALL_DISTANCE_M)
                .step_by(0.05)
                .suffix(" m")
                .text("Wall distance"),
        );
        if wall_resp.changed() {
            state.draft_wall_m = Some(wall);
            state.settings.wall_distance_m = wall;
        }
        if wall_resp.drag_stopped()
            || wall_resp.lost_focus()
            || (wall_resp.changed() && !wall_resp.dragged())
        {
            let final_wall = state.draft_wall_m.take().unwrap_or(wall);
            state.settings.wall_distance_m = final_wall;
            actions.kinect = Some(KinectAction::SetWallDistance(final_wall));
        }
    });
    let measured_m = stable_wall_depth_m(state);
    ui.horizontal(|ui| {
        let btn = ui
            .add_enabled(
                measured_m.is_some(),
                egui::Button::new("Set wall here").small(),
            )
            .on_disabled_hover_text(
                "Aim the Kinect at a clear surface between 0.5 m and 8.0 m away.",
            );
        if let Some(m) = measured_m {
            if btn.clicked() {
                state.draft_wall_m = None;
                state.settings.wall_distance_m = m;
                actions.kinect = Some(KinectAction::SetWallDistance(m));
            }
            ui.label(
                RichText::new(format!("Center: {m:.2} m"))
                    .weak()
                    .small()
                    .monospace(),
            );
        } else {
            ui.label(RichText::new("Center: --").weak().small().monospace());
        }
    });
    let is_v1 = matches!(
        state.readiness,
        KinectReadiness::Ready {
            model: KinectModel::V1
        }
    ) || state.settings.sensor == KinectSensorChoice::V1
        || state.last_sensor_kind == Some(SensorKind::KinectV1);
    if is_v1 {
        ui.horizontal(|ui| {
            let mut tilt = state.draft_tilt_deg.unwrap_or(state.settings.tilt_degrees);
            let tilt_resp = ui.add(
                egui::Slider::new(&mut tilt, MIN_TILT_DEGREES..=MAX_TILT_DEGREES)
                    .step_by(1.0)
                    .suffix(" deg")
                    .text("Tilt"),
            );
            if tilt_resp.changed() {
                state.draft_tilt_deg = Some(tilt);
                state.settings.tilt_degrees = tilt;
            }
            if tilt_resp.drag_stopped()
                || tilt_resp.lost_focus()
                || (tilt_resp.changed() && !tilt_resp.dragged())
            {
                let final_tilt = state.draft_tilt_deg.take().unwrap_or(tilt);
                state.settings.tilt_degrees = final_tilt;
                actions.kinect = Some(KinectAction::SetTilt(final_tilt));
            }
            if ui.small_button("Level").clicked() {
                state.draft_tilt_deg = None;
                state.settings.tilt_degrees = 0;
                actions.kinect = Some(KinectAction::SetTilt(0));
            }
        });
    }
}

/// Renders persistent Kinect controls inside the Camera card's `"More for this camera"` fold.
pub fn more_row(ui: &mut egui::Ui, state: &mut KinectPanelState, actions: &mut Actions) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Depth sensor").small());
        let mut mode = state.settings.mode;
        let mode_combo = egui::ComboBox::from_id_salt("lumap-kinect-mode")
            .selected_text(mode_label(mode))
            .width(72.0)
            .show_ui(ui, |ui| {
                for choice in [KinectMode::Auto, KinectMode::On, KinectMode::Off] {
                    ui.selectable_value(&mut mode, choice, mode_label(choice));
                }
            });
        mode_combo.response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Depth sensor mode")
        });
        if mode != state.settings.mode {
            state.settings.mode = mode;
            actions.kinect = Some(KinectAction::SetMode(mode));
        }

        ui.label(RichText::new("Which Kinect").small());
        let mut sensor = state.settings.sensor;
        let sensor_combo = egui::ComboBox::from_id_salt("lumap-kinect-sensor")
            .selected_text(sensor_label(sensor))
            .width(72.0)
            .show_ui(ui, |ui| {
                for choice in [
                    KinectSensorChoice::Auto,
                    KinectSensorChoice::V1,
                    KinectSensorChoice::V2,
                ] {
                    ui.selectable_value(&mut sensor, choice, sensor_label(choice));
                }
            });
        sensor_combo
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Which Kinect"));
        if sensor != state.settings.sensor {
            state.settings.sensor = sensor;
            actions.kinect = Some(KinectAction::SetSensor(sensor));
        }

        let check_label = if state.probing {
            "Probing..."
        } else {
            "Check for Kinect"
        };
        if ui
            .add_enabled(!state.probing, egui::Button::new(check_label).small())
            .on_disabled_hover_text("Already checking for a connected Kinect.")
            .clicked()
        {
            actions.kinect = Some(KinectAction::CheckAgain);
        }
    });
}

fn preview_size(width: u32, height: u32) -> (usize, usize) {
    if width == 0 || height == 0 {
        return (PREVIEW_MAX_W as usize, PREVIEW_MAX_H as usize);
    }
    let scale_w = PREVIEW_MAX_W as f32 / width as f32;
    let scale_h = PREVIEW_MAX_H as f32 / height as f32;
    let scale = scale_w.min(scale_h);
    let out_w = ((width as f32 * scale).round() as u32).clamp(1, PREVIEW_MAX_W);
    let out_h = ((height as f32 * scale).round() as u32).clamp(1, PREVIEW_MAX_H);
    (out_w as usize, out_h as usize)
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let val = f32::from(a) + (f32::from(b) - f32::from(a)) * t.clamp(0.0, 1.0);
    val.round().clamp(0.0, 255.0) as u8
}

fn depth_color(depth_mm: u16) -> [u8; 3] {
    if depth_mm == 0 {
        return SLATE_BG;
    }
    let t =
        ((f32::from(depth_mm) - DEPTH_NEAR_MM) / (DEPTH_FAR_MM - DEPTH_NEAR_MM)).clamp(0.0, 1.0);
    let indigo = [65u8, 70, 210];
    let cyan = [40u8, 210, 230];
    let amber = [240u8, 175, 45];
    if t < 0.5 {
        let local = t * 2.0;
        [
            lerp_u8(indigo[0], cyan[0], local),
            lerp_u8(indigo[1], cyan[1], local),
            lerp_u8(indigo[2], cyan[2], local),
        ]
    } else {
        let local = (t - 0.5) * 2.0;
        [
            lerp_u8(cyan[0], amber[0], local),
            lerp_u8(cyan[1], amber[1], local),
            lerp_u8(cyan[2], amber[2], local),
        ]
    }
}

fn blend_rgb(base: [u8; 3], overlay: [u8; 3], alpha: f32) -> [u8; 3] {
    [
        lerp_u8(base[0], overlay[0], alpha),
        lerp_u8(base[1], overlay[1], alpha),
        lerp_u8(base[2], overlay[2], alpha),
    ]
}

fn draw_hand_dot(image: &mut ColorImage, hand: &BridgeHand) {
    if !hand.x.is_finite() || !hand.y.is_finite() {
        return;
    }
    let (w, h) = (image.size[0], image.size[1]);
    if w == 0 || h == 0 {
        return;
    }
    let cx = (hand.x.clamp(0.0, 1.0) * (w - 1) as f32).round() as i32;
    let cy = (hand.y.clamp(0.0, 1.0) * (h - 1) as f32).round() as i32;
    let color = if hand.pinch { PINCH_AMBER } else { HAND_WHITE };
    let r2 = HAND_RADIUS_PX * HAND_RADIUS_PX;
    for dy in -HAND_RADIUS_PX..=HAND_RADIUS_PX {
        let py = cy + dy;
        if py < 0 || py >= h as i32 {
            continue;
        }
        for dx in -HAND_RADIUS_PX..=HAND_RADIUS_PX {
            let px = cx + dx;
            if px < 0 || px >= w as i32 || dx * dx + dy * dy > r2 {
                continue;
            }
            image.pixels[py as usize * w + px as usize] = color;
        }
    }
}

/// Renders a crisp depth heatmap with foreground silhouette highlight and tracked hand dots.
///
/// Scales frames preserving aspect ratio inside `240x180`. Empty or zero depth values use a dark
/// slate background, `500..=4500 mm` maps across indigo to cyan to amber, non-zero silhouette
/// pixels receive a bright emerald/mint tint, and hands draw as 4 px radius circles (amber when
/// pinching, white otherwise).
#[must_use]
pub fn depth_preview_image(mask: &DepthMaskFrame, hands: &[BridgeHand]) -> ColorImage {
    let slate = Color32::from_rgb(SLATE_BG[0], SLATE_BG[1], SLATE_BG[2]);
    if !mask.is_valid() {
        return ColorImage::filled([PREVIEW_MAX_W as usize, PREVIEW_MAX_H as usize], slate);
    }
    let (out_w, out_h) = preview_size(mask.width, mask.height);
    let (sw, sh) = (mask.width as usize, mask.height as usize);
    let mut pixels = Vec::with_capacity(out_w * out_h);
    for oy in 0..out_h {
        let sy = (oy * sh) / out_h;
        for ox in 0..out_w {
            let sx = (ox * sw) / out_w;
            let idx = sy * sw + sx;
            let depth = mask
                .depth_mm
                .as_deref()
                .and_then(|d| d.get(idx))
                .copied()
                .unwrap_or(0);
            let mut rgb = depth_color(depth);
            if mask.silhouette.get(idx).copied().unwrap_or(0) > 0 {
                rgb = blend_rgb(rgb, SILHOUETTE_MINT, 0.62);
            }
            pixels.push(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        }
    }
    let mut image = ColorImage::new([out_w, out_h], pixels);
    for hand in hands {
        draw_hand_dot(&mut image, hand);
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(c: Color32) -> u32 {
        u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b())
    }

    #[test]
    fn preview_preserves_aspect_and_handles_invalid_frames() {
        let v1 = DepthMaskFrame::new(640, 480, vec![0; 640 * 480]);
        let img_v1 = depth_preview_image(&v1, &[]);
        assert_eq!(img_v1.size, [240, 180]);

        let v2 = DepthMaskFrame::new(512, 424, vec![0; 512 * 424]);
        let img_v2 = depth_preview_image(&v2, &[]);
        assert!(img_v2.size[0] <= 240 && img_v2.size[1] <= 180);
        assert_eq!(img_v2.size[1], 180);

        let invalid = DepthMaskFrame::new(0, 0, Vec::new());
        let img_bad = depth_preview_image(&invalid, &[]);
        assert_eq!(img_bad.size, [240, 180]);
        assert_eq!(
            img_bad.pixels[0],
            Color32::from_rgb(SLATE_BG[0], SLATE_BG[1], SLATE_BG[2])
        );
    }

    #[test]
    fn preview_highlights_silhouette_depth_gradient_and_hand_dots() {
        let (w, h) = (240u32, 180u32);
        let len = (w * h) as usize;
        let mut silhouette = vec![0u8; len];
        let mut depth_mm = vec![0u16; len];
        // Near, mid, far depth bands along top row.
        depth_mm[10] = 500;
        depth_mm[20] = 2500;
        depth_mm[30] = 4500;
        // Tracked person silhouette pixel in middle of frame.
        silhouette[90 * w as usize + 60] = 255;

        let mask = DepthMaskFrame {
            width: w,
            height: h,
            silhouette,
            depth_mm: Some(depth_mm),
            sensor: SensorKind::KinectV1,
            timestamp_ms: 42,
        };
        let hands = [
            BridgeHand {
                id: 0,
                x: 0.5,
                y: 0.5,
                pinch: false,
                z_m: 1.8,
                confidence: 0.9,
            },
            BridgeHand {
                id: 1,
                x: 0.75,
                y: 0.5,
                pinch: true,
                z_m: 1.6,
                confidence: 0.9,
            },
            BridgeHand {
                id: 2,
                x: f32::NAN,
                y: 0.5,
                pinch: true,
                z_m: 1.0,
                confidence: 1.0,
            },
        ];

        let img = depth_preview_image(&mask, &hands);
        assert_eq!(img.size, [240, 180]);

        let bg = img.pixels[0];
        let near = img.pixels[10];
        let mid = img.pixels[20];
        let far = img.pixels[30];
        assert_eq!(bg, Color32::from_rgb(SLATE_BG[0], SLATE_BG[1], SLATE_BG[2]));
        assert!(near.b() > near.r(), "near should be cool indigo");
        assert!(mid.g() > 150 && mid.b() > 150, "mid should be cyan");
        assert!(far.r() > far.b(), "far should be warm amber");

        let person = img.pixels[90 * 240 + 60];
        assert!(luma(person) > luma(bg), "silhouette must stand out from bg");
        assert!(person.g() > person.r(), "silhouette should have mint tint");

        let open_hand_x = (0.5 * 239.0_f32).round() as usize;
        let pinch_hand_x = (0.75 * 239.0_f32).round() as usize;
        let hand_y = (0.5 * 179.0_f32).round() as usize;
        assert_eq!(img.pixels[hand_y * 240 + open_hand_x], HAND_WHITE);
        assert_eq!(img.pixels[hand_y * 240 + pinch_hand_x], PINCH_AMBER);
    }

    #[test]
    fn stable_wall_depth_holds_across_brief_dropout_and_expires() {
        use std::sync::Arc;
        let frame = |timestamp_ms: u64, depth_val: u16| {
            Arc::new(DepthMaskFrame {
                width: 64,
                height: 64,
                silhouette: vec![0u8; 64 * 64],
                depth_mm: Some(vec![depth_val; 64 * 64]),
                sensor: SensorKind::KinectV1,
                timestamp_ms,
            })
        };
        let mut state = KinectPanelState::default();
        state.report.active = true;
        state.report.mask = Some(frame(1_000, 1_800));
        assert_eq!(stable_wall_depth_m(&mut state), Some(1.8));

        // Brief dropout within WALL_DEPTH_HOLD_MS keeps the last valid reading.
        state.report.mask = Some(frame(1_800, 0));
        assert_eq!(stable_wall_depth_m(&mut state), Some(1.8));

        // Prolonged dropout beyond WALL_DEPTH_HOLD_MS clears the cached reading.
        state.report.mask = Some(frame(3_000, 0));
        assert_eq!(stable_wall_depth_m(&mut state), None);
    }
}
