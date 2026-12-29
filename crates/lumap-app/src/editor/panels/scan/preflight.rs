//! How the camera is before a scan, and what to do when it is in trouble: for the Room
//! Calibration Studio and the camera card.

use super::super::super::camera::CameraHub;
use super::super::super::Editor;
use super::super::steps::{camera_light, turn};
use super::super::Actions;
use crate::theme::{LIVE, RAISED, WARNING};
use eframe::egui::{self, RichText, Stroke};
use lumap_core::project::{redact_url, CameraKind};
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
    let waits = recovery.reason == Some(Reason::WaitingForYou);
    let tone = if waits || recovery.reason == Some(Reason::Starting) {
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
            if waits {
                super::super::steps::smart_home_calls::camera_notice(
                    ui,
                    editor,
                    in_use,
                    "the camera",
                );
            }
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

/// Pre-scan warning when the checked camera sees too few pixels on the lit wall.
pub const WALL_TOO_SMALL: &str = "This camera sees the wall very small. The scan will be \
    coarse. Move it closer or turn the phone sideways.";

/// Warning box shown before a scan when the camera sees the wall very small, offering to scan
/// anyway or check again after moving it.
pub(super) fn wall_too_small_card(
    ui: &mut egui::Ui,
    editor: &Editor,
    device: &str,
    actions: &mut Actions,
) {
    if device.is_empty() || !editor.wall_too_small(device) {
        return;
    }
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, WARNING))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(WALL_TOO_SMALL).color(WARNING).small()).wrap());
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Scan anyway").clicked() {
                    actions.scan = Some((lumap_session::scan::Kind::Full, None));
                }
                if ui.small_button("I moved it, look again").clicked() {
                    actions.check_sees = Some(device.to_string());
                }
            });
        });
}

/// How the camera and the projectors are, under the Studio's scan button: a line while all is
/// well, and a box with what to do for a camera that is in trouble. It opens the cameras, so
/// that they run by the time the scan starts.
pub fn preflight_panel(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    actions: &mut Actions,
) {
    let now = Instant::now();
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    let selected = in_use(editor, &names);
    if !selected.is_empty() {
        let _ = hub.ensure(&selected, now);
    }
    let health = hub.health(&selected);
    let has_any = !names.is_empty() || !selected.is_empty();
    // A camera that is only starting is said in the line: no box comes and goes over that.
    let trouble = (has_any || !hub.looking())
        .then(|| recovery_for(&health, has_any, &selected))
        .flatten()
        .filter(|told| told.reason != Some(Reason::Starting));
    let called = if selected.is_empty() {
        String::new()
    } else {
        let friendly = editor.project.camera.main_camera_name();
        if friendly.is_empty() {
            redact_url(&selected)
        } else {
            friendly
        }
    };
    ui.horizontal_wrapped(|ui| {
        camera_pill(ui, health.reason, hub);
        if !called.is_empty() {
            ui.label(RichText::new(&called).weak().small());
        }
        if health.reason == Reason::Good {
            crate::editor::panels::steps::sees::pill(ui, editor, &selected);
        }
    });
    if let Some(told) = &trouble {
        ui.add_space(4.0);
        recovery_card(ui, told, &names, &selected, editor, hub, actions);
        ui.add_space(4.0);
    } else if health.reason == Reason::Good && editor.wall_too_small(&selected) {
        ui.add_space(4.0);
        wall_too_small_card(ui, editor, &selected, actions);
        ui.add_space(4.0);
    }
    extra_cameras_row(ui, editor, hub, now);
    unplaced_row(ui, editor);
    if !selected.is_empty() {
        egui::CollapsingHeader::new("Turn the camera's picture")
            .id_salt("lumap-studio-turn")
            .show(ui, |ui| turn::row(ui, editor, hub, &selected, actions));
    }
}

/// The camera a scan would use now: the show's choice, or the first one there is.
pub(super) fn in_use(editor: &Editor, names: &[String]) -> String {
    let chosen = editor.project.camera.main_camera();
    if chosen.is_empty() {
        names.first().cloned().unwrap_or_default()
    } else {
        chosen
    }
}

/// The camera's state in a word or two.
fn camera_pill(ui: &mut egui::Ui, reason: Reason, hub: &CameraHub) {
    use crate::theme::PillTone;
    let (word, tone) = if hub.looking() {
        ("looking for cameras", PillTone::Warning)
    } else if reason == Reason::Good {
        ("camera ready", PillTone::Signal)
    } else if matches!(reason, Reason::Starting | Reason::Idle) {
        ("starting the camera", PillTone::Warning)
    } else {
        (reason.pill(), camera_light::tone(reason))
    };
    if tone == PillTone::Warning {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(80));
    }
    crate::theme::pill_tone(ui, word, tone);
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

/// Said only when no projector is on a display yet: nothing to say is nothing shown.
fn unplaced_row(ui: &mut egui::Ui, editor: &Editor) {
    let outputs = &editor.project.outputs;
    let msg = if outputs.is_empty() {
        "There is no projector in this show yet: lumap adds one when you scan."
    } else if outputs.iter().any(|o| o.enabled && o.placement.is_some()) {
        return;
    } else {
        "No projector is on a display yet: lumap looks for the right one when you scan."
    };
    ui.add(egui::Label::new(RichText::new(msg).color(WARNING).small()).wrap());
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

    #[test]
    fn too_small_wall_warning_offers_scan_anyway_and_look_again() {
        use egui_kittest::kittest::Queryable as _;
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let proj = editor.project.outputs[0].id.clone();
        editor.set_sighting_light_for_test("cam0", &proj, (1280, 720), 40_000.0);
        assert!(editor.wall_too_small("cam0"));

        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 200.0))
            .build_ui_state(
                |ui, (ed, act): &mut (Editor, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                    }
                    wall_too_small_card(ui, ed, "cam0", act);
                },
                (editor, Actions::default()),
            );
        h.run_steps(2);
        assert!(h.query_by_label(WALL_TOO_SMALL).is_some());
        h.get_by_label("Scan anyway").click();
        h.run_steps(1);
        assert_eq!(
            h.state().1.scan,
            Some((lumap_session::scan::Kind::Full, None))
        );
        h.get_by_label("I moved it, look again").click();
        h.run_steps(1);
        assert_eq!(h.state().1.check_sees.as_deref(), Some("cam0"));

        h.state_mut()
            .0
            .set_sighting_light_for_test("cam0", &proj, (1280, 720), 150_000.0);
        assert!(!h.state().0.wall_too_small("cam0"));
        h.run_steps(2);
        assert!(h.query_by_label(WALL_TOO_SMALL).is_none());
    }
}
