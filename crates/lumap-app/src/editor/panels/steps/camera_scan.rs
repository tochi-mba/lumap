//! *Scan the room*, on a card of its own at the top of Rig: the button, what it does and what it
//! needs, how long it takes, and which camera it looks through and why.

use super::super::super::scan::{how_long, Kind};
use super::super::super::Editor;
use super::super::dialogs::help_topics::{card_help_button, CardHelp};
use super::super::scan::{tape_ui, StudioTab, CAREFULLY};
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

/// Hover text when scanning is refused because blackout is on.
pub(crate) const BLACKOUT_SCAN_HINT: &str = "Blackout is on: turn it off to scan";

/// Why a scan cannot start now, in words: a show runs, blackout is on, or there is no camera
/// (`device` is empty) yet or at all.
pub(crate) fn why_not(
    show_mode: bool,
    blackout: bool,
    device: &str,
    looking: bool,
) -> Option<&'static str> {
    if show_mode {
        Some("Leave show mode to scan.")
    } else if blackout {
        Some(BLACKOUT_SCAN_HINT)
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
    let why = why_not(
        editor.show_mode,
        editor.project.blackout,
        cameras.device,
        cameras.looking,
    );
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
        format!(
            "Each projector shows stripes while the camera watches: {time}. Then lumap knows \
             exactly where every projector lands.",
            time = time_each(editor, cameras.device)
        )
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
                "Tip: select a projector below and pick its Display so the camera can see its \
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
    which_camera(ui, editor, cameras, state.sees.compares);
    scan_night_vision_hint(ui, &editor.project.camera, cameras.device);
    tape_ui::choice(ui, editor, state);
    tape_ui::kept(ui, editor, None, state, actions);
}

/// How long a scan of one projector takes with the camera opened by `device`, in words.
pub(crate) fn time_each(editor: &Editor, device: &str) -> String {
    let outputs = &editor.project.outputs;
    let largest = outputs.iter().map(|o| (o.width, o.height));
    let size = largest.max_by_key(|(w, h)| u64::from(*w) * u64::from(*h));
    how_long::say_honest(size.unwrap_or((1920, 1080)), editor.seen_delay(device))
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

/// With several cameras: which one the scan looks through, and why. `compares` says that a scan
/// asks them first while nobody has chosen one.
fn which_camera(ui: &mut egui::Ui, editor: &mut Editor, cameras: &Cameras<'_>, compares: bool) {
    let setup = &editor.project.camera;
    let wall = |key: &String| !key.is_empty() && setup.looks_at(key) == LooksAt::Wall;
    let listed = cameras.names.iter().filter(|name| wall(name)).count();
    let chosen = !setup.main_camera().is_empty();
    let mut keys: Vec<String> = cameras.names.to_vec();
    if !cameras.names.iter().any(|name| name == cameras.device) {
        keys.push(cameras.device.to_string());
    }
    keys.retain(wall);
    let line = |ui: &mut egui::Ui, said: String| {
        ui.add(egui::Label::new(RichText::new(said).weak().small()).wrap());
    };
    let Some(best) = editor.widest_camera(&keys) else {
        if !chosen && listed > 1 {
            line(ui, not_chosen(listed, cameras.device, compares));
        }
        return;
    };
    if best == cameras.device {
        let said = format!(
            "The scan uses {best}: of your cameras it sees the projector's light largest. You \
             can choose another below."
        );
        line(ui, said);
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

/// One-time hint when the scan camera's infrared night light is on, dismissed with *Got it*.
fn scan_night_vision_hint(
    ui: &mut egui::Ui,
    camera: &lumap_core::project::CameraSetup,
    device: &str,
) {
    let active = super::camera_light::key_ir_active(camera, device);
    let id = egui::Id::unique("lumap-scan-night-vision-dismissed").with(device);
    if !active {
        ui.data_mut(|d| d.remove::<bool>(id));
        return;
    }
    if ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        super::camera_light::night_vision_scan_hint(ui, true);
        if ui.small_button("Got it").clicked() {
            ui.data_mut(|d| d.insert_temp(id, true));
        }
    });
}

/// What a scan does while there are `n` cameras and nobody has chosen one.
fn not_chosen(n: usize, first: &str, compares: bool) -> String {
    if compares {
        format!(
            "You have {n} cameras and have not chosen one. The scan starts by looking through \
             each, and uses the one that sees the projector's light largest."
        )
    } else {
        format!(
            "You have {n} cameras and have not chosen one, so the scan uses {first}, the first \
             in the list. You can choose another below."
        )
    }
}
