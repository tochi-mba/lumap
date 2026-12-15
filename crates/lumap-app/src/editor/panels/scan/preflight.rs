//! Step 0 asynchronous camera pre-flight & plain-English camera error recovery for Room
//! Calibration Studio and the Setup camera card.

use super::super::super::camera::{CameraHub, CameraStatus};
use super::super::super::Editor;
use super::super::steps::turn;
use super::super::Actions;
use crate::theme::{LIVE, PANEL, RAISED, SIGNAL, WARNING};
use eframe::egui::{self, RichText, Stroke};
use lumap_sources::live_input::camera::actioncam::{
    self, needs_restart, out_of_reach, Life, ACTIONCAM_AWAY_MSG, ACTIONCAM_COST,
    ACTIONCAM_SPENT_ADVICE,
};
use std::time::Instant;

/// Categorized camera failure mode for plain-English recovery guidance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraRecoveryKind {
    /// Camera is locked or in use by another app (Zoom, OBS, Teams, etc.).
    BusyByOtherApp,
    /// Camera is streaming identical frames (frozen USB capture or stalled virtual cam).
    FrozenStream,
    /// Phone / RTSP / virtual camera over Wi-Fi looks asleep or offline.
    WifiOffline,
    /// Camera is still warming up asynchronously.
    Starting,
    /// No camera device is currently detected.
    NoCamera,
    /// An action camera that has given its one live picture.
    NeedsRestart,
    /// An action camera this computer cannot reach.
    OutOfReach,
    /// Other device failure.
    Generic,
}

/// Human-friendly headline and actionable recovery hint for a camera issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraRecovery {
    /// Failure category.
    pub kind: CameraRecoveryKind,
    /// Short headline for the recovery banner.
    pub headline: String,
    /// Actionable troubleshooting guidance.
    pub detail: String,
}

/// Classifies the current [`CameraStatus`] + hub error into a plain-English [`CameraRecovery`].
#[must_use]
pub fn classify_camera_problem(
    status: &CameraStatus,
    problem: Option<&str>,
    has_devices: bool,
) -> Option<CameraRecovery> {
    if !has_devices {
        return Some(CameraRecovery {
            kind: CameraRecoveryKind::NoCamera,
            headline: "No camera detected".into(),
            detail: "Plug in a webcam or start a phone/virtual camera, or calibrate manually \
                     using 4-corner pinning."
                .into(),
        });
    }
    let msg = match status {
        CameraStatus::Failed(e) | CameraStatus::NeedsRestart(e) => Some(e.as_str()),
        _ => problem,
    };
    // An action camera's own two, before its words are taken for a phone's.
    if msg.is_some_and(needs_restart) {
        return Some(CameraRecovery {
            kind: CameraRecoveryKind::NeedsRestart,
            headline: "The action camera needs restarting".into(),
            detail: ACTIONCAM_SPENT_ADVICE.into(),
        });
    }
    if msg.is_some_and(out_of_reach) {
        return Some(CameraRecovery {
            kind: CameraRecoveryKind::OutOfReach,
            headline: "The action camera cannot be reached".into(),
            detail: format!("{ACTIONCAM_AWAY_MSG}."),
        });
    }
    if matches!(status, CameraStatus::Frozen { .. })
        || msg.is_some_and(|m| contains_any(m, &["frozen", "identical frames"]))
    {
        return Some(CameraRecovery {
            kind: CameraRecoveryKind::FrozenStream,
            headline: "Camera feed is frozen".into(),
            detail: "Unplug and replug the USB cable or restart your virtual camera app, then \
                     click Retry camera."
                .into(),
        });
    }
    if let Some(raw) = msg {
        if contains_any(
            raw,
            &[
                "in use",
                "busy",
                "access denied",
                "locked",
                "already open",
                "sharing",
            ],
        ) {
            return Some(CameraRecovery {
                kind: CameraRecoveryKind::BusyByOtherApp,
                headline: "Camera is busy in another app".into(),
                detail: "Close Zoom, OBS, Teams, or any other app holding the camera, then \
                         click Retry camera."
                    .into(),
            });
        }
        if contains_any(
            raw,
            &[
                "wifi",
                "wi-fi",
                "network",
                "timeout",
                "timed out",
                "connection",
                "offline",
                "rtsp",
                "phone",
                "virtual",
            ],
        ) {
            return Some(CameraRecovery {
                kind: CameraRecoveryKind::WifiOffline,
                headline: "Phone or Wi-Fi camera looks offline".into(),
                detail: "Wake the phone screen and confirm both devices are on the same \
                         Wi-Fi, then click Retry camera."
                    .into(),
            });
        }
        return Some(CameraRecovery {
            kind: CameraRecoveryKind::Generic,
            headline: "Camera could not start".into(),
            detail: raw.to_string(),
        });
    }
    if matches!(status, CameraStatus::Starting) {
        return Some(CameraRecovery {
            kind: CameraRecoveryKind::Starting,
            headline: "Waking camera…".into(),
            detail: "Waiting asynchronously for live camera frames to arrive.".into(),
        });
    }
    None
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    let lower = haystack.to_ascii_lowercase();
    needles.iter().any(|n| lower.contains(n))
}

/// Renders an inline plain-English camera recovery box with Retry, Switch Cam, and 4-corner pin.
///
/// `in_use` is the camera the caller resolved and is looking at: the show's choice, or the
/// first camera when the show names none. Retry camera closes that one so the hub opens it
/// afresh on its next `ensure`.
pub fn recovery_card(
    ui: &mut egui::Ui,
    recovery: &CameraRecovery,
    device_names: &[String],
    in_use: &str,
    editor: &mut Editor,
    hub: &mut CameraHub,
    actions: &mut Actions,
) {
    let tone = match recovery.kind {
        CameraRecoveryKind::Starting => WARNING,
        _ => LIVE,
    };
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, tone))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(&recovery.headline)
                    .family(crate::theme::strong_family())
                    .color(tone),
            );
            ui.add(egui::Label::new(RichText::new(&recovery.detail).weak().small()).wrap());
            ui.add_space(4.0);
            recovery_actions_row(ui, device_names, in_use, editor, hub, actions);
        });
}

/// The label of the recovery row's button that opens the camera in use afresh.
pub const RETRY_CAMERA: &str = "Retry camera";
/// The accessible name of the recovery row's camera picker.
pub const SWITCH_CAMERA: &str = "Switch camera";

fn recovery_actions_row(
    ui: &mut egui::Ui,
    device_names: &[String],
    in_use: &str,
    editor: &mut Editor,
    hub: &mut CameraHub,
    actions: &mut Actions,
) {
    let chosen = editor.project.camera.device.clone();
    ui.horizontal_wrapped(|ui| {
        if ui.small_button(RETRY_CAMERA).clicked() {
            // The camera actually in use, which is the first camera when none was picked (a
            // phone webcam, usually): closing only the picked one left a frozen phone frozen.
            let device = if in_use.is_empty() {
                chosen.as_str()
            } else {
                in_use
            };
            if !device.is_empty() {
                // Stopped first, so a stream shared with camera content is not handed back
                // as it was when the hub opens the camera again.
                hub.restart(device);
                hub.close_device(device);
            }
            hub.refresh();
        }
        if device_names.len() > 1 {
            let label = if chosen.is_empty() {
                SWITCH_CAMERA.to_string()
            } else {
                format!("Camera: {chosen}")
            };
            egui::ComboBox::from_id_salt("cam-recovery-switch")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for n in device_names {
                        if ui.selectable_label(*n == chosen, n).clicked() {
                            let n = n.clone();
                            editor.edit(move |p| p.camera.device = n);
                        }
                    }
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::accesskit::Role::ComboBox, true, SWITCH_CAMERA)
                });
        }
        if ui
            .small_button("Manual 4-corner pin")
            .on_hover_text("Skip the camera scan and drag surface corners manually on the wall")
            .clicked()
        {
            actions.manual_corner_pin = true;
        }
    });
}

/// Step 0 Pre-Flight card inside the Room Calibration Studio modal.
pub fn preflight_panel(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    actions: &mut Actions,
) {
    let now = Instant::now();
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    let selected = if editor.project.camera.device.is_empty() {
        names.first().cloned().unwrap_or_default()
    } else {
        editor.project.camera.device.clone()
    };
    if !selected.is_empty() {
        let _ = hub.ensure(&selected, now);
    }
    let status = if selected.is_empty() {
        hub.status()
    } else {
        hub.status_for(&selected)
    };
    let problem = (!selected.is_empty())
        .then(|| hub.problem(&selected))
        .flatten();
    let recovery = classify_camera_problem(&status, problem.as_deref(), !names.is_empty());

    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            preflight_header(ui, &selected, &status, recovery.as_ref(), hub);
            ui.add_space(4.0);
            if let Some(rec) = &recovery {
                recovery_card(ui, rec, &names, &selected, editor, hub, actions);
                ui.add_space(4.0);
            }
            if !selected.is_empty() {
                turn::row(ui, editor, hub, &selected);
            }
            extra_cameras_row(ui, editor, hub, now);
            preflight_projectors_row(ui, editor);
        });
}

fn preflight_header(
    ui: &mut egui::Ui,
    selected: &str,
    status: &CameraStatus,
    recovery: Option<&CameraRecovery>,
    hub: &CameraHub,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Step 0 · Pre-Flight Check").family(crate::theme::strong_family()));
        if hub.looking() {
            crate::theme::pill_tone(ui, "looking", crate::theme::PillTone::Warning);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        } else if matches!(status, CameraStatus::On { .. }) && recovery.is_none() {
            crate::theme::pill_tone(ui, "camera ready", crate::theme::PillTone::Signal);
        } else if matches!(status, CameraStatus::Starting) {
            crate::theme::pill_tone(ui, "waking camera", crate::theme::PillTone::Warning);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        } else {
            crate::theme::pill_tone(ui, "attention", crate::theme::PillTone::Live);
        }
        if !selected.is_empty() {
            ui.label(RichText::new(selected).weak().small());
        }
    });
}

/// The extra cameras, opened and warmed here so they are running before a scan's stripes start
/// (each opens on a thread of its own, and a phone can take many seconds).
fn extra_cameras_row(ui: &mut egui::Ui, editor: &Editor, hub: &mut CameraHub, now: Instant) {
    let extras = editor.project.camera.view_cameras();
    if extras.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Extra cameras:").weak().small());
        for slot in extras {
            let key = slot.hub_key();
            if hub.is_lent(&key) {
                let word = format!("{}: lent to another app", slot.name);
                crate::theme::pill_tone(ui, &word, crate::theme::PillTone::Neutral);
                continue;
            }
            // Opening an action camera uses up the one picture it gives each time it is
            // switched on, so that waits for a yes. Once asked it is kept open like the rest.
            let unasked = slot.is_actioncam()
                && hub.status_for(&key) == CameraStatus::Off
                && actioncam::life(&key) == Life::NotAsked;
            if unasked && !ask_for_picture(ui, &slot.name) {
                continue;
            }
            let _ = hub.ensure(&key, now);
            let (word, tone) = match hub.status_for(&key) {
                CameraStatus::On { .. } => ("ready", crate::theme::PillTone::Signal),
                CameraStatus::Starting | CameraStatus::Off => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(200));
                    ("waking", crate::theme::PillTone::Warning)
                }
                CameraStatus::Frozen { .. } => ("frozen", crate::theme::PillTone::Live),
                CameraStatus::Failed(_) => ("problem", crate::theme::PillTone::Live),
                CameraStatus::NeedsRestart(_) => ("needs restarting", crate::theme::PillTone::Live),
            };
            let pill = crate::theme::pill_tone(ui, &format!("{}: {word}", slot.name), tone);
            if let Some(why) = hub.problem(&key) {
                pill.on_hover_text(format!(
                    "{why}. A scan goes on without this camera if it is not ready."
                ));
            }
        }
    });
}

/// An action camera nobody has asked for its picture yet, with the button that asks. True when
/// it was clicked.
fn ask_for_picture(ui: &mut egui::Ui, name: &str) -> bool {
    crate::theme::pill_tone(
        ui,
        &format!("{name}: not asked yet"),
        crate::theme::PillTone::Neutral,
    )
    .on_hover_text(ACTIONCAM_COST);
    ui.small_button(format!("Start {name}"))
        .on_hover_text(ACTIONCAM_COST)
        .clicked()
}

fn preflight_projectors_row(ui: &mut egui::Ui, editor: &Editor) {
    let total = editor.project.outputs.len();
    let placed = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled && o.placement.is_some())
        .count();
    let msg = if total == 0 {
        "No projector configured yet — lumap can add one when you scan.".to_string()
    } else if placed == 0 {
        "No projector is assigned to a secondary display yet (auto-placement will try when \
         scanning)."
            .to_string()
    } else {
        format!("{placed} of {total} projector(s) placed and ready.")
    };
    let col = if placed > 0 { SIGNAL } else { WARNING };
    ui.label(RichText::new(msg).color(col).small());
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn classifies_busy_frozen_wifi_and_missing_cameras() {
        let missing = classify_camera_problem(&CameraStatus::Off, None, false).unwrap();
        assert_eq!(missing.kind, CameraRecoveryKind::NoCamera);

        let frozen = classify_camera_problem(
            &CameraStatus::Frozen {
                name: "USB Cam".into(),
                same_frames: 60,
            },
            None,
            true,
        )
        .unwrap();
        assert_eq!(frozen.kind, CameraRecoveryKind::FrozenStream);
        assert!(frozen.headline.contains("frozen"));

        let busy = classify_camera_problem(
            &CameraStatus::Failed("Device is already open in OBS / Zoom".into()),
            None,
            true,
        )
        .unwrap();
        assert_eq!(busy.kind, CameraRecoveryKind::BusyByOtherApp);
        assert!(busy.detail.contains("Zoom"));

        let wifi = classify_camera_problem(
            &CameraStatus::Failed("Timed out waiting for Wi-Fi phone stream".into()),
            None,
            true,
        )
        .unwrap();
        assert_eq!(wifi.kind, CameraRecoveryKind::WifiOffline);

        // An action camera's words are its own, not a phone's.
        let spent = classify_camera_problem(
            &CameraStatus::NeedsRestart(format!("It ended. {ACTIONCAM_SPENT_ADVICE}")),
            None,
            true,
        )
        .unwrap();
        assert_eq!(spent.kind, CameraRecoveryKind::NeedsRestart);
        assert!(spent.detail.contains("battery"));
        let away = classify_camera_problem(
            &CameraStatus::Failed(format!("{ACTIONCAM_AWAY_MSG}. Nothing answered")),
            None,
            true,
        )
        .unwrap();
        assert_eq!(away.kind, CameraRecoveryKind::OutOfReach);
        assert!(wifi.detail.contains("Wi-Fi"));

        assert!(classify_camera_problem(
            &CameraStatus::On {
                name: "USB Cam".into(),
                size: (1280, 720),
            },
            None,
            true,
        )
        .is_none());
    }
}
