//! The scan sheet when a scan ends with nothing to show for it, and what a drift check found:
//! what happened, and the one button that helps.

use super::super::super::camera::CameraHub;
use super::super::super::scan::{Kind, ScanSession, CAMERA_MOVED};
use super::super::super::Editor;
use super::super::steps::camera::wall_taken;
use super::super::Actions;
use super::{done, preflight};
use crate::theme::{primary_button_enabled, strong_family, LIVE, SIGNAL};
use eframe::egui::{self, RichText};

/// Said on *Stop scanning* while several projectors are scanned.
pub(super) const STOP_LOSES_ALL: &str =
    "Stops the scan. Nothing of it is kept, also not of the projectors that are done.";
/// From here on (projector pixels) a drift check says that a projector moved.
const DRIFTED: f64 = 2.0;

/// A scan that ended with `why`: the camera's trouble with what helps against it, or the reason
/// alone when it was not the camera.
pub(super) fn failed(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    session: &ScanSession,
    why: &str,
    skipped: &[String],
    actions: &mut Actions,
) {
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    let in_use = hub
        .resolve_kept(&editor.project.camera.main_camera())
        .unwrap_or_default();
    let health = hub.health(&in_use);
    if let Some(told) = preflight::after_scan(&health, why, !names.is_empty()) {
        preflight::recovery_card(ui, &told, &names, &in_use, editor, hub, actions);
    } else {
        ui.label(
            RichText::new("The scan could not finish")
                .family(strong_family())
                .color(LIVE),
        );
        ui.add(egui::Label::new(why).wrap());
    }
    done::camera_told(ui, session);
    scans_kept(ui, editor);
    ui.add_space(4.0);
    let taken = wall_taken(editor);
    let words = taken.unwrap_or_default();
    // A scan of one projector is made again for that one.
    let mut ids = session.projectors();
    let one = match (ids.next(), ids.next()) {
        (Some(id), None) if skipped.is_empty() => Some(id.to_string()),
        _ => None,
    };
    let again = match session.kind {
        Kind::Full => "Scan again",
        Kind::Drift => "Check again",
        Kind::Realign => "Re-align again",
    };
    ui.horizontal_wrapped(|ui| {
        if primary_button_enabled(ui, taken.is_none(), again, words).clicked() {
            actions.scan = Some((session.kind, one.clone()));
        }
        if session.kind != Kind::Drift
            && ui
                .add_enabled(
                    taken.is_none(),
                    egui::Button::new("Try again carefully (slower, for daylight)"),
                )
                .on_disabled_hover_text(words)
                .clicked()
        {
            actions.scan_careful = true;
            actions.scan = Some((session.kind, one));
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
}

/// A scan somebody stopped: what became of the projectors before the one it stopped at.
pub(super) fn stopped(ui: &mut egui::Ui, editor: &Editor, session: &ScanSession) {
    let progress = session.progress();
    if session.kind != Kind::Drift && (1..progress.of).contains(&progress.index) {
        let done: Vec<&str> = session.projectors().take(progress.index).collect();
        let said = format!(
            "Stopped. Nothing of this scan was kept, also not of {}. To scan them all, start \
             again.",
            done.join(", ")
        );
        ui.add(egui::Label::new(said).wrap());
    } else {
        ui.label("Stopped.");
    }
    scans_kept(ui, editor);
}

/// That the scans from before are still there, when there are any.
fn scans_kept(ui: &mut egui::Ui, editor: &Editor) {
    if !editor.scans.ready().is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Your previous room scan is still saved and active.")
                .color(SIGNAL)
                .small(),
        );
    }
}

/// What a drift check found. A re-align compares the new scan with the old one by camera pixel,
/// so once the camera stands elsewhere it would move every surface wrongly: then the bright
/// button scans the room again, and there is no re-align to press.
pub(super) fn drift(
    ui: &mut egui::Ui,
    editor: &Editor,
    session: &ScanSession,
    actions: &mut Actions,
) {
    let reports = session.drifts();
    for d in reports {
        let text = if d.camera_moved > CAMERA_MOVED {
            format!(
                "{}: the camera moved since the scan. Scan again.",
                d.projector
            )
        } else if d.mean < DRIFTED {
            format!("{}: where it was scanned.", d.projector)
        } else {
            format!("{}: moved {:.0} px since its scan.", d.projector, d.mean)
        };
        ui.label(text);
    }
    for problem in session.problems() {
        ui.label(RichText::new(problem).color(LIVE));
    }
    let taken = wall_taken(editor);
    let words = taken.unwrap_or_default();
    ui.horizontal(|ui| {
        if reports.iter().any(|d| d.camera_moved > CAMERA_MOVED) {
            if primary_button_enabled(ui, taken.is_none(), "Scan again", words)
                .on_hover_text(
                    "Scans the room with the camera where it is now. You see where your surfaces \
                     would go before anything changes.",
                )
                .clicked()
            {
                actions.scan = Some((Kind::Full, None));
            }
        } else if reports.iter().any(|d| d.mean >= DRIFTED)
            && primary_button_enabled(ui, taken.is_none(), "Re-align", words)
                .on_hover_text(
                    "For a projector that was nudged while the camera stayed where it was: scans \
                     again and moves the surfaces along.",
                )
                .clicked()
        {
            actions.scan = Some((Kind::Realign, None));
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
}
