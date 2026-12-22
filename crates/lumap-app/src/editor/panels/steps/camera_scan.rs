//! *Scan the room*, first on the camera card: the button, what it does and what it needs, and
//! which camera it looks through.

use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::dialogs::help_topics::{card_help_button, CardHelp};
use super::super::scan::{StudioTab, CAREFULLY};
use super::super::{Actions, PanelState};
use super::camera::CHECK_AND_FINE_TUNE;
use eframe::egui::{self, RichText};
use lumap_core::project::LooksAt;
use lumap_core::words::count;

/// The button that starts a scan.
const SCAN: &str = "Scan the room";
/// The button that makes the camera with the largest light the show's.
const USE_THAT_ONE: &str = "Use that one";

/// The cameras a scan can look through, as the card knows them.
pub(super) struct Cameras<'a> {
    /// Every camera this computer lists.
    pub(super) names: &'a [String],
    /// The one the show uses now, or nothing.
    pub(super) device: &'a str,
    /// They are still being listed.
    pub(super) looking: bool,
}

/// Why a scan cannot start now, in words: a show runs, or there is no camera (`device` is
/// empty) yet or at all.
pub(crate) fn why_not(show_mode: bool, device: &str, looking: bool) -> Option<&'static str> {
    if show_mode {
        Some("Leave show mode to scan.")
    } else if !device.is_empty() {
        None
    } else if looking {
        Some("lumap is still looking for cameras.")
    } else {
        Some("Scanning needs a camera that sees the wall. Plug one in, or use your phone as one.")
    }
}

/// The scan's part of the card.
pub(super) fn section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cameras: &Cameras<'_>,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let outputs = &editor.project.outputs;
    let total = outputs.len();
    let scanned = outputs
        .iter()
        .filter(|o| editor.scans.get(&o.id).is_some())
        .count();
    let placed = outputs.iter().any(|o| o.enabled && o.placement.is_some());
    let why = why_not(editor.show_mode, cameras.device, cameras.looking);
    ui.horizontal_wrapped(|ui| {
        let words = why.unwrap_or_default();
        if crate::theme::primary_button_enabled(ui, why.is_none(), SCAN, words)
            .on_hover_text("Keep the camera and projectors still while it runs")
            .clicked()
        {
            actions.scan = Some((Kind::Full, None));
        }
        checks_button(ui, scanned > 0, actions);
        card_help_button(
            ui,
            "?",
            CardHelp::ScanTheRoom,
            editor.show_mode,
            !editor.open_outputs.is_empty(),
        );
    });
    if let Some(missing) = editor.scan_missing() {
        ui.colored_label(crate::theme::LIVE, missing);
    }
    let about = if scanned == 0 {
        "Each projector shows stripes for about 20 seconds while the camera watches. Then lumap \
         knows exactly where every projector lands."
            .to_string()
    } else {
        format!(
            "{scanned} of {projectors} scanned. Scan again after moving anything: your surfaces \
             come along, and you see where to before anything changes.",
            projectors = count(total, "projector")
        )
    };
    ui.label(RichText::new(about).weak().small());
    if !placed && total > 0 {
        ui.label(
            RichText::new(
                "Tip: select a projector above and pick its Display so the camera can see its \
                 stripes.",
            )
            .weak()
            .small(),
        );
    }
    ui.checkbox(&mut state.scan_careful, CAREFULLY)
        .on_hover_text(
            "Photographs each stripe slowly and reads fainter ones: for a room the daylight \
             washes out. Two or three times as long. A bright room is scanned carefully by \
             itself.",
        );
    largest(ui, editor, cameras);
}

/// The way into the Calibration Studio.
fn checks_button(ui: &mut egui::Ui, scanned: bool, actions: &mut Actions) {
    let hint = if scanned {
        "Opens the Calibration Studio on its checklist: drift, edges, position, glare and \
         close-ups, each with a note on when to use it"
    } else {
        "Opens the Calibration Studio: scan, and see how the camera and the projectors are. The \
         checklist of fine-tuning checks opens here once a projector is scanned"
    };
    if ui.button(CHECK_AND_FINE_TUNE).on_hover_text(hint).clicked() {
        actions.open_calibration_studio = Some(if scanned {
            StudioTab::Verify
        } else {
            StudioTab::QuickScan
        });
    }
}

/// With several cameras: which of them sees the projector's light largest, once they have been
/// checked, and a way to take that one.
fn largest(ui: &mut egui::Ui, editor: &mut Editor, cameras: &Cameras<'_>) {
    let setup = &editor.project.camera;
    let mut keys: Vec<String> = cameras.names.to_vec();
    if !cameras.names.iter().any(|name| name == cameras.device) {
        keys.push(cameras.device.to_string());
    }
    keys.retain(|key| !key.is_empty() && setup.looks_at(key) == LooksAt::Wall);
    let Some(best) = editor.widest_camera(&keys) else {
        return;
    };
    if best == cameras.device {
        let said = "Of your cameras, this one sees the projector's light largest, so the scan \
                    uses it. You can choose another below.";
        ui.add(egui::Label::new(RichText::new(said).weak().small()).wrap());
        return;
    }
    if !cameras.names.contains(&best) {
        return;
    }
    let said = format!(
        "{best} sees the projector's light larger than the camera in use, so a scan with it \
         reads finer."
    );
    ui.add(egui::Label::new(RichText::new(said).small()).wrap());
    if ui
        .small_button(USE_THAT_ONE)
        .on_hover_text("Makes it the show's camera. Undo takes it back.")
        .clicked()
    {
        editor.edit(move |p| p.camera.choose_main_camera(best));
    }
}
