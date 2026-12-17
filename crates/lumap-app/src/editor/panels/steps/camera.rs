//! The camera in Setup: pick it, look through it to aim it, and start a scan of the room (the
//! scan itself plays in the scan sheet, `panels::scan`).

use super::super::super::camera::CameraHub;
use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::scan::CAREFULLY;
use super::super::{Actions, PanelState};
use super::camera_light;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::words::count;
use lumap_sources::camera_hub::Reason;
use std::time::Instant;

/// The camera card's one way into the Calibration Studio's checks, beside "Scan the room".
pub const CHECK_AND_FINE_TUNE: &str = "Check & fine-tune...";

/// Inline UI state for Setup's multi-camera list & Add camera sheet.
#[derive(Debug, Default, Clone)]
pub struct CamerasUiState {
    /// Whether the inline Add camera sheet is open.
    pub adding: bool,
    phone: Option<bool>,
    before_phone: Vec<String>,
    phone_refresh: Option<Instant>,
    /// Draft human name in the Add camera sheet.
    pub draft_name: String,
    /// Selected OS device name in the Add camera sheet.
    pub draft_device: String,
    /// Chosen purpose/role in the Add camera sheet.
    pub draft_role: lumap_core::project::CameraRole,
    /// Active inline rename `(slot_id, draft_text)`.
    pub renaming: Option<(String, String)>,
    /// The main camera's picture is to be scrolled into view when it next shows: it has only
    /// just been asked for.
    pub bring_picture: bool,
    /// Extra cameras being looked through, by slot id.
    pub looking: std::collections::BTreeSet<String>,
    /// Action camera Wi-Fi: the adapters and networks found, and a join waiting for its yes.
    pub wifi: super::camera_wifi::WifiUi,
}

/// How often the preview texture refreshes.
pub(super) const PREVIEW_EVERY: f64 = 0.1;

/// The Camera card at the bottom of Setup's projector list, with its right-click menu (an
/// extra camera's row has its own).
pub fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let menu = ui
        .scope_builder(
            egui::UiBuilder::new()
                .id_salt("lumap-camera-card")
                .sense(egui::Sense::click()),
            |ui| card_body(ui, editor, hub, state, actions),
        )
        .response;
    super::rig_menus::camera_card(&menu, editor, hub, state, actions);
}

#[allow(clippy::too_many_lines)]
fn card_body(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Camera");
    super::super::shell::manual(ui, editor, "Camera setup help", "rig/camera");
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    phone_guide(ui, hub, &mut state.cameras_ui, &names);
    if names.is_empty() && hub.looking() {
        // The cameras are listed on a thread of their own: the list is a few frames away.
        looking(ui);
        return;
    }
    if names.is_empty() {
        ui.label(
            RichText::new(
                "No camera found. A webcam that sees the wall lets lumap scan the room, find \
                 surfaces and react to people.",
            )
            .weak()
            .small(),
        );
        if ui.button("Look for cameras again").clicked() {
            hub.refresh();
        }
        super::camera_slots::list_and_add_sheet(ui, editor, hub, state, actions, &names);
        if !state.scan_sheet {
            super::camera_wifi::section(ui, editor, &mut state.cameras_ui, "Rig");
        }
        super::super::scan::walkaround_ui::section(ui, editor, hub, state, actions);
        return;
    }
    let chosen = editor.project.camera.main_camera();
    let shown = if chosen.is_empty() {
        format!("{} (first camera)", names[0])
    } else {
        editor.project.camera.main_camera_name()
    };
    ui.horizontal_wrapped(|ui| {
        // The box gets what the label leaves: a long camera name would otherwise take the whole
        // row and leave the label a letter's width.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let label_w = ui
            .painter()
            .layout_no_wrap("Camera".into(), font, crate::theme::TEXT)
            .size()
            .x;
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - label_w - gap).clamp(90.0, 175.0);
        let combo = ui
            .allocate_ui(egui::vec2(width, ui.spacing().interact_size.y), |ui| {
                egui::ComboBox::from_id_salt("lumap-main-camera")
                    .width(width)
                    .truncate()
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for n in &names {
                            if ui.selectable_label(*n == chosen, n).clicked() {
                                let n = n.clone();
                                editor.edit(move |p| p.camera.choose_main_camera(n));
                            }
                        }
                    })
                    .response
            })
            .inner;
        let label = ui.add(egui::Label::new("Camera").extend());
        combo.labelled_by(label.id);
        if ui
            .small_button("Refresh")
            .on_hover_text("Look for cameras again")
            .clicked()
        {
            hub.refresh();
        }
    });
    if hub.looking() {
        looking(ui);
    }
    let device = if chosen.is_empty() {
        names[0].clone()
    } else {
        chosen
    };
    let health = hub.health(&device);
    ui.horizontal_wrapped(|ui| {
        if camera_light::look_button(ui, state.camera_preview, camera_light::LOOK).clicked() {
            state.camera_preview = !state.camera_preview;
        }
        if health.reason != Reason::Idle {
            camera_light::pill(ui, &health);
        }
    });
    if health.reason.is_trouble() {
        if let Some(rec) = super::super::scan::preflight::recovery(&health, !names.is_empty()) {
            super::super::scan::preflight::recovery_card(
                ui, &rec, &names, &device, editor, hub, actions,
            );
        }
    }
    // Right under its button: further down it opened below the fold, where nobody saw it. The
    // menu turns it on too, so what counts is that it has come on, not which control did it.
    if !state.camera_preview {
        state.cameras_ui.bring_picture = true;
    } else if !state.scan_sheet {
        preview(ui, editor, hub, state, &device);
    }
    ui.horizontal_wrapped(|ui| {
        let mut hold = state.camera_hold.is_some();
        let hold_resp = ui
            .checkbox(&mut hold, "Keep the camera open")
            .on_hover_text("Hold the camera open for up to 30 minutes between scans and photos");
        if hold_resp.changed() {
            actions.camera_hold_toggle = true;
        }
        if let Some(until) = state.camera_hold {
            if let Some(rem) = until.checked_duration_since(Instant::now()) {
                let mins = (rem.as_secs_f64() / 60.0).ceil().max(1.0) as u64;
                ui.label(RichText::new(format!("{mins} min left")).weak().small());
            }
        }
        let mut busy = state.camera_busy;
        if ui
            .checkbox(&mut busy, "Camera busy")
            .on_hover_text(
                "Release the camera for another app while leaving the projector show alone",
            )
            .changed()
        {
            actions.camera_busy_toggle = true;
        }
    });
    super::sees::row(ui, editor, actions, (&device, "the camera"));
    super::turn::row(ui, editor, hub, &device);
    super::camera_slots::lag_readout(ui, editor, &device);
    let scanned = editor
        .project
        .outputs
        .iter()
        .filter(|o| editor.scans.get(&o.id).is_some())
        .count();
    ui.label(
        RichText::new(if scanned == 0 {
            "Scan the room: each projector shows stripes for about 20 seconds while the camera \
             watches. Then lumap knows exactly where every projector lands."
                .to_string()
        } else {
            format!(
                "{scanned} of {projectors} scanned. Scan again after moving anything.",
                projectors = count(editor.project.outputs.len(), "projector")
            )
        })
        .weak()
        .small(),
    );
    if let Some(missing) = editor.scan_missing() {
        ui.colored_label(crate::theme::LIVE, missing);
    }
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "Scan the room")
            .on_hover_text("Keep the camera and projectors still while it runs")
            .clicked()
        {
            actions.scan = Some((Kind::Full, None));
        }
        if ui
            .button(CHECK_AND_FINE_TUNE)
            .on_hover_text(if scanned > 0 {
                "Opens the Calibration Studio on its checklist: drift, edges, position, glare \
                 and close-ups, each with a note on when to use it"
            } else {
                "Opens the Calibration Studio: check the camera and the room, then scan. The \
                 checklist of fine-tuning checks opens here once a projector is scanned"
            })
            .clicked()
        {
            actions.open_calibration_studio = Some(if scanned > 0 {
                super::super::scan::StudioTab::Verify
            } else {
                super::super::scan::StudioTab::QuickScan
            });
        }
    });
    let has_placed = editor
        .project
        .outputs
        .iter()
        .any(|o| o.enabled && o.placement.is_some());
    if !has_placed && !editor.project.outputs.is_empty() {
        ui.label(
            RichText::new(
                "Tip: select a projector above and pick its Display so the camera can see its stripes.",
            )
            .weak()
            .small(),
        );
    }
    ui.checkbox(&mut state.scan_careful, CAREFULLY)
        .on_hover_text(
        "Photographs each stripe slowly and reads fainter ones: for a room the daylight washes \
             out. Two or three times as long. A bright room is scanned carefully by itself.",
    );
    controller_scan_controls(ui, editor, state, actions);
    super::camera_slots::list_and_add_sheet(ui, editor, hub, state, actions, &names);
    if !state.scan_sheet {
        // The Calibration Studio shows the same section over this card: one on screen at a time.
        super::camera_wifi::section(ui, editor, &mut state.cameras_ui, "Rig");
    }
    super::super::scan::place_by_light::row(ui, editor, hub, state, actions);
    super::super::scan::walkaround_ui::section(ui, editor, hub, state, actions);
}

fn phone_guide(
    ui: &mut egui::Ui,
    hub: &mut CameraHub,
    state: &mut CamerasUiState,
    names: &[String],
) {
    ui.collapsing("Use my phone",|ui|{
 ui.horizontal_wrapped(|ui|{
 for (android,label) in [(true,"Android"),(false,"iPhone")]{
 if crate::theme::choice(ui, state.phone==Some(android), label).clicked(){
 state.phone=Some(android);
 state.before_phone=names.to_vec();
 state.phone_refresh=None;
 }
 }
 });
 let platform=lumap_sources::live_input::os::host_platform();
 match state.phone{
 Some(true)=>{
 if matches!(platform,lumap_sources::live_input::os::HostPlatform::Windows){
 ui.label("On Windows 11, open Settings > Bluetooth & devices > Mobile devices > Manage devices. Link the phone and turn on Use as connected camera.");
 }
 ui.label("For a steadier picture, connect a USB data cable. On supported Android 14 or newer phones, tap the USB notification and choose Webcam.");
 }
 Some(false)=>{
 if matches!(platform,lumap_sources::live_input::os::HostPlatform::MacOs){
 ui.label("With Continuity Camera enabled, lock the iPhone and put it near your Mac with the rear camera facing the wall.");
 }else{
 ui.label("Use a webcam app for iPhone and install its companion on this computer. Open both, connect the phone and allow camera access.");
 }
 }
 None=>return,
 }
 if let Some(found)=names.iter().find(|n|!state.before_phone.contains(n)){
 ui.label(format!("Found a new camera: {found}. Choose it in Camera below."));
 return;
 }
 ui.label("Waiting for a camera. If your phone is already listed, choose it below.");
 let interval=std::time::Duration::from_secs(3);
 if !hub.looking() && state.phone_refresh.is_none_or(|t|t.elapsed()>=interval){
 hub.refresh();
 state.phone_refresh=Some(Instant::now());
 }
 ui.ctx().request_repaint_after(interval);
 });
}

fn controller_scan_controls(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    // The scan sheet shows the same row over this card: one on screen at a time.
    if state.scan_sheet || !super::locate_ui::worth_showing(editor) {
        return;
    }
    ui.add_space(4.0);
    if editor.lamps_to_look_for() {
        ui.checkbox(&mut state.locate_after_scan, "Also locate controller light")
            .on_hover_text(
                "Turns the controller lightbar off then white right after scanning to pin its \
                 exact room location.",
            );
    }
    super::locate_ui::row(
        ui,
        editor,
        actions,
        "Games and the Light Bridge use where it sits.",
    );
}

/// Says the cameras are being listed. The list arrives from a thread of its own, and the hub
/// only takes it in when a frame asks, so this keeps frames coming.
pub fn looking(ui: &mut egui::Ui) {
    ui.label(RichText::new("Looking for cameras…").weak().small());
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(50));
}

/// Under a camera that is not running: that it comes back without being asked. Why it is away
/// stands in the box above. The hub only tries again when a frame asks it to, so this keeps
/// frames coming.
fn still_trying(ui: &mut egui::Ui) {
    ui.label(
        RichText::new("lumap keeps trying: the picture comes back by itself when the camera does.")
            .weak()
            .small(),
    );
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));
}

/// In place of the picture of a camera that has none to show.
fn no_picture(ui: &mut egui::Ui, hub: &CameraHub, device: &str) {
    if hub.is_lent(device) {
        ui.label(RichText::new(super::camera_slots::LENT).weak());
    } else if hub.starting(device) {
        // The camera opens on a thread of its own: the picture is a few frames away.
        ui.label(RichText::new("Starting the camera…").weak());
    } else {
        ui.label(RichText::new("The camera did not start.").color(crate::theme::LIVE));
        still_trying(ui);
    }
}

/// The camera's picture, with each scanned projector's footprint outlined in its colour.
fn preview(
    ui: &mut egui::Ui,
    editor: &Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    device: &str,
) {
    let now = Instant::now();
    let Some(stream) = hub.ensure(device, now) else {
        no_picture(ui, hub, device);
        return;
    };
    if hub.problem(device).is_some() {
        ui.label(RichText::new("The camera stopped.").color(crate::theme::LIVE));
        still_trying(ui);
    }
    let t = ui.input(|i| i.time);
    let id = egui::Id::NULL.with(("lumap-camera-preview", device));
    let last = camera_light::not_live(ui, id, &*stream, hub.health(device).reason, t);
    let stale = state
        .camera_tex
        .as_ref()
        .is_none_or(|(at, _)| t - *at >= PREVIEW_EVERY);
    if stale {
        if let Some(f) = stream.latest() {
            let image = crate::editor::thumbs::downscale_rgba(&f.rgba, f.width, f.height, 480);
            if let Some((at, tex)) = &mut state.camera_tex {
                tex.set(image, egui::TextureOptions::LINEAR);
                *at = t;
            } else {
                let tex =
                    ui.ctx()
                        .load_texture("camera-preview", image, egui::TextureOptions::LINEAR);
                state.camera_tex = Some((t, tex));
            }
        }
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(PREVIEW_EVERY));
    let Some((_, tex)) = &state.camera_tex else {
        ui.label(RichText::new("Waiting for the camera…").weak());
        return;
    };
    let size = tex.size_vec2();
    let w = ui.available_width().min(320.0);
    let h = w * size.y / size.x.max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    if std::mem::take(&mut state.cameras_ui.bring_picture) {
        response.scroll_to_me(None);
    }
    let name = "Camera picture";
    camera_light::paint(ui, (rect, &response), tex.id(), last.as_deref(), name);
    footprints(ui, editor, rect);
    ui.label(
        RichText::new("Aim it so every projector's picture is inside the frame.")
            .weak()
            .small(),
    );
}

/// Where the scans found each projector's picture, outlined over the camera's in `rect`.
fn footprints(ui: &egui::Ui, editor: &Editor, rect: egui::Rect) {
    for (index, o) in editor.project.outputs.iter().enumerate() {
        let Some(scan) = editor.scans.get(&o.id) else {
            continue;
        };
        let (cw, ch) = (scan.corr.cam_w as f32, scan.corr.cam_h as f32);
        let ptr = std::sync::Arc::as_ptr(&scan) as usize;
        let cache_id = egui::Id::NULL.with(("lumap-cam-footprint", &o.id));
        let footprint: Vec<lumap_core::geom::Vec2> = ui
            .ctx()
            .data_mut(|d| {
                if let Some((cached_ptr, pts)) =
                    d.get_temp::<(usize, Vec<lumap_core::geom::Vec2>)>(cache_id)
                {
                    if cached_ptr == ptr {
                        return Some(pts);
                    }
                }
                None
            })
            .unwrap_or_else(|| {
                let pts = scan.map.footprint();
                ui.ctx()
                    .data_mut(|d| d.insert_temp(cache_id, (ptr, pts.clone())));
                pts
            });
        let points: Vec<egui::Pos2> = footprint
            .iter()
            .map(|p| {
                egui::pos2(
                    rect.min.x + p.x as f32 / cw * rect.width(),
                    rect.min.y + p.y as f32 / ch * rect.height(),
                )
            })
            .collect();
        if points.len() > 2 {
            ui.painter().add(egui::Shape::closed_line(
                points,
                Stroke::new(2.0, super::super::super::handles::output_color(index)),
            ));
        }
    }
}
