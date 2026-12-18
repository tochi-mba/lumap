//! Step 0 asynchronous camera pre-flight & plain-English camera error recovery for Room
//! Calibration Studio and the Setup camera card.

use super::super::super::camera::CameraHub;
use super::super::super::Editor;
use super::super::steps::{camera_light, turn};
use super::super::Actions;
use crate::theme::{LIVE, PANEL, RAISED, SIGNAL, WARNING};
use eframe::egui::{self, RichText, Stroke};
use lumap_core::project::{redact_url, CameraKind};
use lumap_core::words::count;
use lumap_sources::camera_hub::{Health, Reason};
use lumap_sources::live_input::camera::actioncam::ACTIONCAM_COST;
use lumap_sources::live_input::camera::{is_netcam_key, stream_metadata};
use std::time::Instant;

/// What the recovery box says of a camera that needs somebody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraRecovery {
    /// Why, by name. `None` when there is no camera at all.
    pub reason: Option<Reason>,
    /// Short headline for the recovery banner.
    pub headline: String,
    /// What it means and what to do.
    pub detail: String,
}

/// The recovery box for a camera's [`Health`], or `None` when it needs none.
#[must_use]
pub fn recovery(health: &Health, has_devices: bool) -> Option<CameraRecovery> {
    recovery_for(health, has_devices, "")
}

/// The recovery box for a specific `device` / stream key's [`Health`], using clean
/// network-camera hints (and never battery-pull text) when `device` is a `WifiCam`.
#[must_use]
pub fn recovery_for(health: &Health, has_devices: bool, device: &str) -> Option<CameraRecovery> {
    if !has_devices {
        return Some(CameraRecovery {
            reason: None,
            headline: "No camera detected".into(),
            detail: "Plug in a webcam or start a phone/virtual camera, or calibrate manually \
                     using 4-corner pinning."
                .into(),
        });
    }
    let shows = health.reason.is_trouble() || health.reason == Reason::Starting;
    if !shows {
        return None;
    }
    if is_netcam_key(device) && health.reason.is_trouble() {
        let detail = if health.reason == Reason::Other && !health.detail.is_empty() {
            format!(
                "{}. Check the camera is powered on and on the same network.",
                health.detail.trim_end_matches('.')
            )
        } else if matches!(
            health.reason,
            Reason::NoAnswer
                | Reason::Stopped
                | Reason::Quiet
                | Reason::WillNotStart
                | Reason::Other
        ) {
            "Check the camera is powered on and on the same network.".to_string()
        } else {
            health.say()
        };
        let headline = if health.reason == Reason::NoAnswer {
            "Wi-Fi camera looks offline".to_string()
        } else {
            health.reason.headline().to_string()
        };
        return Some(CameraRecovery {
            reason: Some(health.reason),
            headline,
            detail,
        });
    }
    Some(CameraRecovery {
        reason: Some(health.reason),
        headline: health.reason.headline().into(),
        detail: health.say(),
    })
}

/// The recovery box after a scan that ended with `why`: the camera's own trouble first, and
/// what ended the scan where the camera has none.
#[must_use]
pub fn after_scan(health: &Health, why: &str, has_devices: bool) -> Option<CameraRecovery> {
    if health.reason.is_trouble() {
        return recovery(health, has_devices);
    }
    let ended = Health {
        reason: Reason::of(why),
        detail: why.to_string(),
    };
    let mut told = recovery(&ended, has_devices)?;
    if ended.reason == Reason::Other {
        told.headline = "The scan could not finish".into();
    }
    Some(told)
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
    let tone = if recovery.reason == Some(Reason::Starting) {
        WARNING
    } else {
        LIVE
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
            let retry = recovery.reason.is_none_or(Reason::retry_helps);
            recovery_actions_row(ui, device_names, in_use, retry, editor, hub, actions);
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
    retry: bool,
    editor: &mut Editor,
    hub: &mut CameraHub,
    actions: &mut Actions,
) {
    let chosen = editor.project.camera.main_camera();
    ui.horizontal_wrapped(|ui| {
        if retry && ui.small_button(RETRY_CAMERA).clicked() {
            // The camera actually in use, which is the first camera when none was picked (a
            // phone webcam, usually): closing only the picked one left a frozen phone frozen.
            let device = if in_use.is_empty() {
                chosen.as_str()
            } else {
                in_use
            };
            if !device.is_empty() {
                camera_light::again(hub, device);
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
                            editor.edit(move |p| p.camera.choose_main_camera(n));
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
    let mut selected = editor.project.camera.main_camera();
    if selected.is_empty() {
        selected = names.first().cloned().unwrap_or_default();
    }
    if !selected.is_empty() {
        let _ = hub.ensure(&selected, now);
    }
    let health = hub.health(&selected);
    let has_any = !names.is_empty() || !selected.is_empty();
    let recovery = recovery_for(&health, has_any, &selected);
    let display_selected = if selected.is_empty() {
        String::new()
    } else {
        let friendly = editor.project.camera.main_camera_name();
        if friendly.is_empty() {
            redact_url(&selected)
        } else {
            friendly
        }
    };

    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            preflight_header(
                ui,
                &display_selected,
                health.reason,
                recovery.is_some(),
                hub,
            );
            if health.reason == Reason::Good {
                ui.horizontal_wrapped(|ui| {
                    crate::editor::panels::steps::sees::pill(ui, editor, &selected);
                });
            }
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
    reason: Reason,
    needs_help: bool,
    hub: &CameraHub,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Step 0 · Pre-Flight Check").family(crate::theme::strong_family()));
        if hub.looking() {
            crate::theme::pill_tone(ui, "looking", crate::theme::PillTone::Warning);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        } else if reason == Reason::Good && !needs_help {
            crate::theme::pill_tone(ui, "camera ready", crate::theme::PillTone::Signal);
        } else if reason == Reason::Starting {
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
            if camera_light::unasked(hub, &key) {
                let pressed = ask_for_picture(ui, &slot.name);
                let ask = ("checks", key.as_str(), slot.name.as_str());
                if !camera_light::may_start(ui, hub, ask, pressed) {
                    continue;
                }
            }
            let _ = hub.ensure(&key, now);
            let health = hub.health(&key);
            let (word, tone) = match health.reason {
                Reason::Good => ("ready", crate::theme::PillTone::Signal),
                Reason::Starting | Reason::Idle => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(200));
                    ("waking", crate::theme::PillTone::Warning)
                }
                reason => (reason.pill(), camera_light::tone(reason)),
            };
            let pill = crate::theme::pill_tone(ui, &format!("{}: {word}", slot.name), tone);
            if matches!(slot.kind, CameraKind::WifiCam { .. }) && health.reason == Reason::Good {
                if let Some(meta) = stream_metadata(&key) {
                    crate::theme::pill_tone(ui, &meta.badge(), crate::theme::PillTone::Neutral);
                }
            }
            if health.reason.is_trouble() {
                pill.on_hover_text(format!(
                    "{}\nA scan goes on without this camera if it is not ready.",
                    camera_light::more(&health)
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
        "No projector configured yet - lumap can add one when you scan.".to_string()
    } else if placed == 0 {
        "No projector is assigned to a secondary display yet (auto-placement will try when \
         scanning)."
            .to_string()
    } else {
        format!(
            "{placed} of {projectors} placed and ready.",
            projectors = count(total, "projector")
        )
    };
    let col = if placed > 0 { SIGNAL } else { WARNING };
    ui.label(RichText::new(msg).color(col).small());
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn health(reason: Reason) -> Health {
        Health {
            reason,
            detail: "its own words".into(),
        }
    }

    #[test]
    fn the_box_names_the_real_reason_and_is_gone_when_the_camera_is_well() {
        let missing = recovery(&health(Reason::Idle), false).unwrap();
        assert_eq!(missing.reason, None);
        assert_eq!(missing.headline, "No camera detected");

        let locked = recovery(&health(Reason::PhonePaused), true).unwrap();
        assert!(locked.detail.starts_with("Your phone is locked"));
        let held = recovery(&health(Reason::HeldByAnotherApp), true).unwrap();
        assert_eq!(held.headline, "Camera is busy in another app");
        assert!(held.detail.contains("Zoom") && !held.detail.contains("phone"));
        let odd = recovery(&health(Reason::Other), true).unwrap();
        assert_eq!(odd.detail, "its own words");

        for well in [Reason::Good, Reason::Idle, Reason::Lent, Reason::CardInUse] {
            assert_eq!(recovery(&health(well), true), None, "{well:?}");
        }
    }

    #[test]
    fn a_scan_that_failed_blames_the_camera_only_when_it_was_the_camera() {
        let why = "No projector light was seen on the wall";
        let told = after_scan(&health(Reason::Good), why, true).unwrap();
        assert_eq!(told.headline, "The scan could not finish");
        assert_eq!(told.detail, why);
        let told = after_scan(&health(Reason::Frozen), why, true).unwrap();
        assert_eq!(told.headline, "Camera feed is frozen");
        let why = format!(
            "The camera stopped: {}",
            lumap_sources::camera_hub::WENT_PAUSED
        );
        let told = after_scan(&health(Reason::Good), &why, true).unwrap();
        assert_eq!(told.reason, Some(Reason::PhonePaused));
    }
}
