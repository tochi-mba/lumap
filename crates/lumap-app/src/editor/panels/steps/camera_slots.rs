//! The extra cameras in Setup's Camera card. Every camera is equal to the main one: each has
//! its name and role, its own turn and mirror (`CameraSlot::view`), a live picture to aim it by
//! and its lag behind the projectors as the last scan measured it. The "+ Add camera" sheet
//! adds a system camera or a Wi-Fi camera.

#[path = "camera_quick_pair.rs"]
mod quick_pair;
#[path = "camera_slots_wifi.rs"]
mod wifi_edit;
pub(super) use wifi_edit::parse_inline_creds;
pub use wifi_edit::{main_wifi_status_row, WifiSlotEdit};

use super::super::super::camera::{CameraHub, CameraStatus};
use super::super::super::scan::times::{How, Timing};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::{camera_light, camera_password};
use eframe::egui::{self, RichText};
use lumap_core::camview::CameraView;
use lumap_core::project::{
    strip_url_credentials, CameraKind, CameraRole, CameraSlot, WifiCamProtocol, ACTIONCAM_ADDRESS,
    EXPOSURE_LIMIT,
};
use lumap_sources::camera_hub::Health;
use lumap_sources::live_input::camera::actioncam::{
    self, ExposureState, Life, ACTIONCAM_AWAY_MSG, ACTIONCAM_COST, ACTIONCAM_KEEP,
    ACTIONCAM_OPENING,
};
use std::time::{Duration, Instant, SystemTime};

/// The "+ Add camera" sheet's choice of a Wi-Fi camera instead of a system camera.
pub const WIFI_CAMERA: &str = "Wi-Fi camera";

/// Inline UI state for Setup's multi-camera list, Add camera sheet, and Wi-Fi camera setup.
#[derive(Debug, Default, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct CamerasUiState {
    /// Whether the inline Add camera sheet is open.
    pub adding: bool,
    /// Inline state for the **Use my phone** guide and live arrival watcher.
    pub phone_guide: super::camera::phone_camera::PhoneGuideState,
    /// Draft human name in the Add camera sheet.
    pub draft_name: String,
    /// Selected OS device name in the Add camera sheet.
    pub draft_device: String,
    /// Chosen purpose/role in the Add camera sheet.
    pub draft_role: CameraRole,
    /// Active inline rename `(slot_id, draft_text)`.
    pub renaming: Option<(String, String)>,
    /// The main camera's picture is to be scrolled into view when it next shows: it has only
    /// just been asked for.
    pub bring_picture: bool,
    /// What to do about the black bars in the main camera's picture, when it has any.
    pub bars: Option<String>,
    /// Consecutive frame counter debouncing `bars` warning transitions.
    pub bars_streak: (Option<String>, u8),
    /// True once the camera list has finished at least once or returned a camera.
    pub ever_listed: bool,
    /// Extra cameras being looked through, by slot id.
    pub looking: std::collections::BTreeSet<String>,
    /// Wi-Fi cameras: nearby hotspots, gateway probing, and network stream URLs.
    pub wifi: super::camera_wifi::WifiUi,
    /// Protocol hint selected in `+ Add camera` when `"Wi-Fi camera"` is chosen.
    pub draft_wifi_protocol: WifiCamProtocol,
    /// Stream URL entered in `+ Add camera` when `"Wi-Fi camera"` is chosen.
    pub draft_wifi_url: String,
    /// The passwords being typed for cameras that want one.
    pub passwords: camera_password::Drafts,
    /// Inline `Edit / Re-test` state for a `WifiCam` row under `Additional & role cameras`.
    pub editing_wifi: Option<WifiSlotEdit>,
    /// True while a `Re-test stream` runs, whichever row started it and even after its
    /// drawer was closed: a second never starts beside it.
    pub retest_running: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Mirror of `Settings::beam_dimming_acknowledged` (saved in computer settings, not the show).
    pub beam_dimming_acknowledged: bool,
    /// Slot id awaiting `"I understand"` before beam dimming turns on for the first time.
    pub beam_dimming_confirm_slot: Option<String>,
}

/// Drops every camera picture the camera card keeps, on screen and in memory: the main
/// camera's, each extra camera's tile, the companion's preview, and the pictures a Wi-Fi probe
/// or re-test brought. Called every frame while cameras are turned off in lumap, so no picture
/// of the room outlives it.
pub fn forget_pictures(state: &mut PanelState, ctx: &egui::Context, slots: &[CameraSlot]) {
    state.camera_tex = None;
    state.camera_tex_device = None;
    state.camera_frame = None;
    state.cameras_ui.bars = None;
    state.cameras_ui.bars_streak = (None, 0);
    state.cameras_ui.wifi.forget_pictures();
    if let Some(edit) = &mut state.cameras_ui.editing_wifi {
        edit.forget_pictures();
    }
    super::companion_vision::forget_preview(ctx);
    ctx.data_mut(|d| {
        for slot in slots {
            let id = egui::Id::NULL.with(("lumap-camera-tile", &slot.id));
            d.remove::<(f64, egui::TextureHandle)>(id);
        }
    });
}

/// Records whether cameras are turned off in lumap for the companion's camera preview.
pub fn set_companion_camera_off(ctx: &egui::Context, off: bool) {
    super::companion_vision::set_camera_off(ctx, off);
}

/// Takes a pending "Turn the camera on" click from the companion's camera preview.
pub fn take_companion_turn_camera_on(ctx: &egui::Context) -> bool {
    super::companion_vision::take_turn_camera_on(ctx)
}

/// What stands in place of the picture of a camera lent to another app.
pub const LENT: &str = "Lent to another app.";

/// Renders configured camera role rows, each with its right-click menu, and the
/// `"+ Add camera"` inline sheet.
pub fn list_and_add_sheet(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
    names: &[String],
) {
    quick_pair::row(ui, editor, hub, state, names);
    let slots = editor.project.camera.views.clone();
    if !slots.is_empty() {
        ui.separator();
        ui.label(RichText::new("Additional & role cameras").weak().small());
    }
    for slot in &slots {
        let st = hub.status_for(&slot.hub_key());
        let row = ui.scope_builder(
            egui::UiBuilder::new()
                .id_salt(("lumap-camera-slot", &slot.id))
                .sense(egui::Sense::click()),
            |ui| slot_row(ui, editor, hub, state, actions, (slot, &st)),
        );
        super::rig_menus::camera_slot(&row.response, editor, hub, state, actions, slot);
    }
    camera_password::elsewhere(ui, editor);
    add_camera(ui, editor, state, names);
}

/// Under a camera: its lag behind the projectors as the last scan measured it.
pub fn lag_readout(ui: &mut egui::Ui, editor: &Editor, key: &str) {
    ui.label(
        RichText::new(lag_words(editor.scans.timing(key)))
            .weak()
            .small(),
    );
}

/// The lag readout in words.
pub fn lag_words(timing: Option<&Timing>) -> String {
    timing.map_or_else(
        || "Lag not measured yet: each scan measures it as it starts.".into(),
        |t| t.words(SystemTime::now()),
    )
}

/// The slot's lag: as it was last measured, else what its saved view recorded.
fn slot_lag(editor: &Editor, slot: &CameraSlot) -> Option<Timing> {
    let kept = editor.scans.timing(&slot.hub_key()).copied();
    kept.or_else(|| {
        editor
            .scans
            .ready()
            .iter()
            .find_map(|s| s.views.get(&slot.id).map(|v| v.lag_ms))
            .filter(|ms| *ms > 0)
            .map(|ms| Timing::new(Duration::from_millis(ms), How::Scan, SystemTime::now()))
    })
}

/// One extra camera's row: its name (or the rename field), how it is, its role and Remove,
/// its turn and mirror, its lag, and its live picture when looked through.
fn slot_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
    (slot, st): (&CameraSlot, &CameraStatus),
) {
    let health = hub.health(&slot.hub_key());
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| name_and_status(ui, editor, state, slot, &health));
        wifi_edit::wifi_cam_meta_row(ui, slot);
        ui.horizontal_wrapped(|ui| {
            let mut role = slot.role;
            let combo = egui::ComboBox::from_id_salt(("lumap-camera-role", &slot.id))
                .selected_text(role.label())
                .show_ui(ui, |ui| {
                    for r in CameraRole::ALL {
                        ui.selectable_value(&mut role, r, r.purpose());
                    }
                });
            name_combo(&combo.response, &format!("Role for {}", slot.id));
            ui.label("Role");
            if role != slot.role {
                let sid = slot.id.clone();
                editor.edit(move |p| {
                    if role == CameraRole::Main {
                        for v in &mut p.camera.views {
                            if v.id != sid && v.role == CameraRole::Main {
                                v.role = CameraRole::SecondView;
                            }
                        }
                    }
                    if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                        v.role = role;
                    }
                });
            }
        });
        super::sees::row(ui, editor, actions, (&slot.hub_key(), &slot.name));
        camera_light::night_vision_dark_job_hint(ui, camera_light::slot_ir_active(slot));
        camera_light::night_vision_selector(ui, editor, slot);
        view_row(ui, editor, slot);
        super::beam_ui::beam_row(ui, editor, state, slot, hub);
        ui.label(
            RichText::new(lag_words(slot_lag(editor, slot).as_ref()))
                .weak()
                .small(),
        );
        // Nothing opens before the yes, so there is nothing to look through or to put right.
        let waits = super::smart_home_calls::camera_notice(ui, editor, &slot.hub_key(), &slot.name);
        let look = !waits && look_row(ui, hub, state, slot);
        if slot.is_actioncam() {
            if !waits {
                actioncam_line(ui, slot, st);
            }
            exposure_row(ui, editor, slot);
        } else {
            if !waits {
                if !camera_password::wants_one(editor, hub, slot) {
                    camera_light::trouble(ui, hub, &slot.hub_key(), &slot.name);
                }
                let cams = &mut state.cameras_ui;
                let editing = cams.editing_wifi.as_ref();
                let editing = editing.is_some_and(|e| e.slot_id == slot.id);
                camera_password::row(ui, editor, hub, &mut cams.passwords, (slot, editing));
            }
            wifi_edit::edit_retest_row(ui, editor, hub, state, slot);
        }
        if look {
            tile(ui, hub, slot);
        }
        ui.separator();
        if camera_light::named_button(ui, "Remove", &format!("Remove {}", slot.id))
            .on_hover_text("Takes this camera off the list. Undo brings it back")
            .clicked()
        {
            remove(editor, slot);
        }
    });
}

/// Takes `slot` off the show's cameras, and says how to have it back.
pub fn remove(editor: &mut Editor, slot: &CameraSlot) {
    let sid = slot.id.clone();
    editor.edit(move |p| p.camera.views.retain(|v| v.id != sid));
    let password = if editor.camera_password(&slot.hub_key()).remembered {
        " This computer still remembers its password: forget it under the list of cameras."
    } else {
        ""
    };
    editor.status = format!(
        "{} is off the list. Undo brings it back.{password}",
        slot.name
    );
}

/// The button that shows this camera's picture, with the question an action camera's first
/// press asks. True while the picture is shown.
fn look_row(ui: &mut egui::Ui, hub: &CameraHub, state: &mut PanelState, slot: &CameraSlot) -> bool {
    let looking = &mut state.cameras_ui.looking;
    let on = looking.contains(&slot.id);
    let names = [
        format!("Look through {}", slot.id),
        format!("Stop looking through {}", slot.id),
    ];
    let pressed = camera_light::look_button(ui, on, [&names[0], &names[1]]).clicked();
    if on {
        if pressed {
            looking.remove(&slot.id);
        }
        return !pressed;
    }
    let key = slot.hub_key();
    let ask = ("card", key.as_str(), slot.name.as_str());
    let start = ui
        .horizontal_wrapped(|ui| camera_light::may_start(ui, hub, ask, pressed))
        .inner;
    if start {
        looking.insert(slot.id.clone());
    }
    start
}

/// What a screen reader calls a menu whose card says whose it is.
fn name_combo(response: &egui::Response, name: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
}

/// What an action camera's card says of its one picture: what it costs before it is asked for,
/// what would end it while it runs, and what to do once it has ended or cannot be had.
fn actioncam_line(ui: &mut egui::Ui, slot: &CameraSlot, st: &CameraStatus) {
    let key = slot.hub_key();
    let (text, colour) = match (st, actioncam::life(&key)) {
        (CameraStatus::NeedsRestart(why), _) => {
            (plain_reason(why, &key).to_string(), crate::theme::LIVE)
        }
        (_, Life::Ended(why)) => (why, crate::theme::LIVE),
        (CameraStatus::Failed(why), _) if actioncam::out_of_reach(why) => (
            format!("{ACTIONCAM_AWAY_MSG}. lumap keeps trying."),
            crate::theme::WARNING,
        ),
        (CameraStatus::Failed(why), _) => (
            format!("{} lumap keeps trying.", sentence(plain_reason(why, &key))),
            crate::theme::LIVE,
        ),
        (CameraStatus::On { .. } | CameraStatus::Frozen { .. }, _) | (_, Life::Running) => {
            (ACTIONCAM_KEEP.to_string(), crate::theme::MUTED)
        }
        (_, Life::Opening) => (ACTIONCAM_OPENING.to_string(), crate::theme::MUTED),
        (CameraStatus::Off | CameraStatus::Starting, Life::NotAsked) => {
            (ACTIONCAM_COST.to_string(), crate::theme::WARNING)
        }
    };
    ui.add(egui::Label::new(RichText::new(text).color(colour).small()).wrap());
}

/// An exposure in stops, as the camera's own menu writes it: `+1 1/3`, `0`, `-2`.
pub fn exposure_words(thirds: i8) -> String {
    let sign = match thirds {
        1.. => "+",
        0 => "",
        _ => "-",
    };
    let whole = thirds.unsigned_abs() / 3;
    match (whole, thirds.unsigned_abs() % 3) {
        (whole, 0) => format!("{sign}{whole}"),
        (0, part) => format!("{sign}{part}/3"),
        (whole, part) => format!("{sign}{whole} {part}/3"),
    }
}

/// How an action camera is asked to expose, and what it says it uses: a projector's light on a
/// dark wall is easily too much for a camera that decides by the whole picture.
fn exposure_row(ui: &mut egui::Ui, editor: &mut Editor, slot: &CameraSlot) {
    let CameraKind::ActionCam { exposure, .. } = slot.kind else {
        return;
    };
    let words = |exposure: Option<i8>| {
        exposure.map_or_else(
            || "As the camera has it".to_string(),
            |thirds| {
                let s = if thirds.abs() == 3 { "" } else { "s" };
                format!("{} stop{s}", exposure_words(thirds))
            },
        )
    };
    let mut next = exposure;
    ui.horizontal_wrapped(|ui| {
        let combo = egui::ComboBox::from_id_salt(("lumap-camera-exposure", &slot.id))
            .selected_text(words(exposure))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut next, None, words(None));
                for thirds in (-EXPOSURE_LIMIT..=EXPOSURE_LIMIT).rev() {
                    ui.selectable_value(&mut next, Some(thirds), words(Some(thirds)));
                }
            })
            .response
            .on_hover_text(
                "Asks the camera to film darker or brighter than it chooses by itself. Go down \
                 when the projected picture is burnt out in its picture.",
            );
        name_combo(&combo, &format!("Exposure of {}", slot.id));
        ui.label("Exposure");
    });
    let said = match actioncam::exposure_state(&slot.hub_key()) {
        _ if exposure.is_none() => None,
        ExposureState::Idle => Some("Asked of the camera when its picture starts.".to_string()),
        ExposureState::Asking => Some("Asking the camera.".to_string()),
        ExposureState::Reads(thirds) if Some(thirds) == exposure => Some(format!(
            "The camera says it uses {} stops. Look through it to see what that changes.",
            exposure_words(thirds)
        )),
        ExposureState::Reads(thirds) => Some(format!(
            "The camera did not take it: it still uses {} stops.",
            exposure_words(thirds)
        )),
        ExposureState::Refused(why) => Some(format!("The camera would not: {why}.")),
    };
    if let Some(said) = said {
        ui.add(egui::Label::new(RichText::new(said).weak().small()).wrap());
    }
    if next != exposure {
        let sid = slot.id.clone();
        editor.edit(move |p| {
            let slot = p.camera.views.iter_mut().find(|v| v.id == sid);
            if let Some(CameraKind::ActionCam { exposure, .. }) = slot.map(|v| &mut v.kind) {
                *exposure = next;
            }
        });
    }
}

/// `why` ended with a full stop.
fn sentence(why: &str) -> String {
    let why = why.trim_end();
    if why.ends_with('.') {
        why.to_string()
    } else {
        format!("{why}.")
    }
}

/// The camera's name and how it is, or the rename field.
fn name_and_status(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    slot: &CameraSlot,
    health: &Health,
) {
    let is_renaming = state
        .cameras_ui
        .renaming
        .as_ref()
        .is_some_and(|(id, _)| id == &slot.id);
    if is_renaming {
        if let Some((_, draft)) = &mut state.cameras_ui.renaming {
            let lbl = ui.label(format!("Rename {}", slot.id));
            ui.add(egui::TextEdit::singleline(draft).desired_width(110.0))
                .labelled_by(lbl.id);
        }
        if ui.small_button("Save name").clicked() {
            if let Some((rid, draft)) = state.cameras_ui.renaming.take() {
                let next = draft.trim().to_string();
                if !next.is_empty() {
                    editor.edit(|p| {
                        if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == rid) {
                            v.name = next;
                        }
                    });
                }
            }
        }
        return;
    }
    ui.strong(&slot.name);
    if slot.is_actioncam() {
        ui.label(RichText::new("Wi-Fi action camera").weak().small());
    } else {
        wifi_edit::wifi_cam_badge(ui, slot);
    }
    if camera_light::named_button(ui, "Rename", &format!("Rename {}", slot.name))
        .on_hover_text("Rename this camera")
        .clicked()
    {
        state.cameras_ui.renaming = Some((slot.id.clone(), slot.name.clone()));
    }
    camera_light::pill(ui, health);
    camera_light::night_vision_pill(ui, camera_light::slot_ir_active(slot));
}

/// The camera's own turn and mirror: a phone on its side shows the room upright everywhere.
fn view_row(ui: &mut egui::Ui, editor: &mut Editor, slot: &CameraSlot) {
    let view = slot.view;
    let mut next = None;
    ui.horizontal_wrapped(|ui| {
        if camera_light::named_button(ui, "Rotate left", &format!("Rotate {} left", slot.id))
            .on_hover_text("Turns this camera's picture a quarter anticlockwise")
            .clicked()
        {
            next = Some(view.turned(-90));
        }
        if camera_light::named_button(ui, "Rotate right", &format!("Rotate {} right", slot.id))
            .on_hover_text("Turns this camera's picture a quarter clockwise")
            .clicked()
        {
            next = Some(view.turned(90));
        }
        let mut mirror = view.mirror;
        let tick = ui.checkbox(&mut mirror, "Mirror");
        tick.widget_info(|| {
            let name = format!("Mirror {}", slot.id);
            egui::WidgetInfo::selected(egui::Role::CheckBox, true, mirror, name)
        });
        if tick
            .on_hover_text("Flips this camera's picture left to right")
            .changed()
        {
            next = Some(CameraView { mirror, ..view });
        }
        if view.degrees() != 0 {
            ui.label(
                RichText::new(format!("turned {} degrees", view.degrees()))
                    .weak()
                    .small(),
            );
        }
    });
    if turned_since_scan(editor, slot) {
        ui.label(RichText::new(TURNED_SINCE_SCAN).color(crate::theme::WARNING));
    }
    if let Some(v) = next {
        set_slot_view(editor, slot, v);
    }
}

/// What a camera's card says when its picture was turned or mirrored after the scan.
pub const TURNED_SINCE_SCAN: &str =
    "Turned since the scan. Scan again before it can follow anything on the wall.";

/// Whether a scan holds a map of `slot`'s picture as it was before it was turned.
fn turned_since_scan(editor: &Editor, slot: &CameraSlot) -> bool {
    editor.scans.ready().iter().any(|scan| {
        scan.views
            .get(&slot.id)
            .is_some_and(|v| v.stats.view != slot.view)
    })
}

/// Sets `slot`'s turn and mirror, in one undo step, and its live picture. What the scans hold of
/// it follows by itself.
pub fn set_slot_view(editor: &mut Editor, slot: &CameraSlot, view: CameraView) {
    lumap_sources::live_input::camera::set_view(&slot.hub_key(), view);
    let sid = slot.id.clone();
    editor.edit(move |p| {
        if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
            v.view = view;
        }
    });
}

/// A camera's problem without the "cannot play video (its address):" in front of it.
pub fn plain_reason<'a>(why: &'a str, key: &str) -> &'a str {
    why.split_once(&format!("{key}: "))
        .map_or(why, |(_, reason)| reason)
}

/// The camera's live picture, small, and why there is none when there is none.
fn tile(ui: &mut egui::Ui, hub: &mut CameraHub, slot: &CameraSlot) {
    let key = slot.hub_key();
    let id = egui::Id::NULL.with(("lumap-camera-tile", &slot.id));
    let cached = ui
        .ctx()
        .data(|d| d.get_temp::<(f64, egui::TextureHandle)>(id));
    let stream = hub.ensure(&key, Instant::now());
    let Some(stream) = stream else {
        if hub.is_lent(&key) {
            ui.label(RichText::new(LENT).weak().small());
            return;
        }
        if let Some((_, tex)) = cached {
            let size = tex.size_vec2();
            let w = ui.available_width().min(200.0);
            let h = w * size.y / size.x.max(1.0);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
            let name = format!("{} picture", slot.name);
            camera_light::paint(
                ui,
                (rect, &response),
                tex.id(),
                Some("Reconnecting..."),
                &name,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(250));
            return;
        }
        if hub.starting(&key) {
            ui.label(RichText::new("Starting the camera...").weak().small());
        } else if !slot.is_actioncam() {
            ui.label(
                RichText::new("The camera did not start: lumap keeps trying.")
                    .weak()
                    .small(),
            );
        }
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        return;
    };
    let t = ui.input(|i| i.time);
    let last = camera_light::not_live(ui, id, &*stream, hub.health(&key).reason, t);
    let stale = cached
        .as_ref()
        .is_none_or(|(at, _)| t - *at >= super::camera::PREVIEW_EVERY);
    let mut tex = cached.map(|(_, tex)| tex);
    if stale {
        if let Some(f) = stream.latest() {
            let image = crate::editor::thumbs::downscale_rgba(&f.rgba, f.width, f.height, 240);
            match &mut tex {
                Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                None => {
                    tex = Some(ui.ctx().load_texture(
                        format!("camera-tile-{}", slot.id),
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            if let Some(tex) = &tex {
                ui.ctx().data_mut(|d| d.insert_temp(id, (t, tex.clone())));
            }
        }
    }
    ui.ctx()
        .request_repaint_after(Duration::from_secs_f64(super::camera::PREVIEW_EVERY));
    let Some(tex) = tex else {
        ui.label(RichText::new("Waiting for the camera...").weak().small());
        return;
    };
    let size = tex.size_vec2();
    let w = ui.available_width().min(200.0);
    let h = w * size.y / size.x.max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let name = format!("{} picture", slot.name);
    camera_light::paint(ui, (rect, &response), tex.id(), last.as_deref(), &name);
}

/// The `"+ Add camera"` button, or the inline sheet it opens.
#[allow(clippy::too_many_lines)]
fn add_camera(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, names: &[String]) {
    if !state.cameras_ui.adding {
        if ui
            .small_button("+ Add camera")
            .on_hover_text("Assign another camera (second view, audience seat, desk paint, film)")
            .clicked()
        {
            state.cameras_ui.adding = true;
            if state.cameras_ui.draft_device.is_empty() && !names.is_empty() {
                state.cameras_ui.draft_device = names.last().cloned().unwrap_or_default();
            }
            if state.cameras_ui.draft_name.is_empty() {
                state.cameras_ui.draft_name = "Second view".into();
            }
            if state.cameras_ui.draft_role == CameraRole::Main {
                state.cameras_ui.draft_role = CameraRole::SecondView;
            }
        }
        return;
    }
    ui.group(|ui| {
        ui.strong("Add camera");
        let ui_state = &mut state.cameras_ui;
        if !names.contains(&ui_state.draft_device) && ui_state.draft_device != WIFI_CAMERA {
            ui_state.draft_device = names
                .first()
                .cloned()
                .unwrap_or_else(|| WIFI_CAMERA.to_string());
        }
        egui::ComboBox::from_label("Device")
            .selected_text(&ui_state.draft_device)
            .show_ui(ui, |ui| {
                for n in names {
                    ui.selectable_value(&mut ui_state.draft_device, n.clone(), n);
                }
                ui.selectable_value(
                    &mut ui_state.draft_device,
                    WIFI_CAMERA.to_string(),
                    WIFI_CAMERA,
                );
            });
        let is_wifi = ui_state.draft_device == WIFI_CAMERA;
        if is_wifi {
            egui::ComboBox::from_label("Protocol")
                .selected_text(ui_state.draft_wifi_protocol.label())
                .show_ui(ui, |ui| {
                    for p in WifiCamProtocol::ALL {
                        ui.selectable_value(&mut ui_state.draft_wifi_protocol, p, p.label());
                    }
                });
            let hint = if ui_state.draft_wifi_protocol == WifiCamProtocol::Generalplus {
                "192.168.100.1 (Generalplus default)"
            } else {
                "rtsp://192.168.1.50:554/stream1 or http://..."
            };
            ui.horizontal(|ui| {
                let lbl = ui.label("Stream URL");
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.draft_wifi_url)
                        .desired_width(210.0)
                        .hint_text(hint),
                )
                .labelled_by(lbl.id);
            });
            if ui
                .add(
                    egui::Button::new("Open Wi-Fi / probe setup")
                        .min_size(egui::vec2(0.0, crate::theme::TARGET)),
                )
                .on_hover_text(
                    "Scan nearby Wi-Fi hotspots, join with a password, auto-probe an IP, or find \
                     ONVIF cameras",
                )
                .clicked()
            {
                ui_state.wifi.open_requested = true;
                if ui_state.draft_wifi_url.trim().is_empty() {
                    ui_state.wifi.tab = super::camera_wifi::WifiSetupTab::Hotspot;
                } else {
                    ui_state.wifi.tab = super::camera_wifi::WifiSetupTab::Network;
                    ui_state.wifi.net_url = ui_state.draft_wifi_url.trim().to_string();
                    ui_state.wifi.net_protocol = ui_state.draft_wifi_protocol;
                }
            }
        }
        egui::ComboBox::from_label("Purpose")
            .selected_text(ui_state.draft_role.label())
            .show_ui(ui, |ui| {
                for r in CameraRole::ALL {
                    ui.selectable_value(&mut ui_state.draft_role, r, r.purpose());
                }
            });
        ui.horizontal(|ui| {
            let lbl = ui.label("Camera name");
            ui.add(egui::TextEdit::singleline(&mut ui_state.draft_name).desired_width(140.0))
                .labelled_by(lbl.id);
        });
        let can_save = !is_wifi
            || ui_state.draft_wifi_protocol == WifiCamProtocol::Generalplus
            || !ui_state.draft_wifi_url.trim().is_empty();
        ui.horizontal(|ui| {
            if crate::theme::primary_button_enabled(
                ui,
                can_save,
                "Save camera",
                "Enter a stream URL above, or click Open Wi-Fi / probe setup below",
            )
            .clicked()
            {
                let kind = if is_wifi {
                    let raw = ui_state.draft_wifi_url.trim();
                    if ui_state.draft_wifi_protocol == WifiCamProtocol::Generalplus
                        && !raw.contains("://")
                    {
                        CameraKind::ActionCam {
                            address: if raw.is_empty() {
                                ACTIONCAM_ADDRESS.into()
                            } else {
                                raw.to_string()
                            },
                            adapter: None,
                            exposure: None,
                        }
                    } else {
                        let kind = CameraKind::WifiCam {
                            url: strip_url_credentials(raw),
                            protocol: ui_state.draft_wifi_protocol,
                            adapter: None,
                            wakeup_url: None,
                            username: wifi_edit::extract_inline_username(raw),
                        };
                        wifi_edit::store_inline_credentials(&kind, raw);
                        kind
                    }
                } else {
                    CameraKind::Device {
                        device: ui_state.draft_device.clone(),
                    }
                };
                let role = ui_state.draft_role;
                let name = ui_state.draft_name.trim().to_string();
                super::smart_home_calls::camera_typed(ui.ctx(), editor, &kind);
                add_slot_for_role(editor, &name, kind, role);
                ui_state.adding = false;
                ui_state.draft_name.clear();
                ui_state.draft_wifi_url.clear();
                ui_state.draft_wifi_protocol = WifiCamProtocol::Auto;
            }
            if ui.button("Cancel camera").clicked() {
                ui_state.adding = false;
            }
        });
    });
}

/// Adds a camera called `name` (its role's name when blank) with an id no other camera has.
/// When `role` is [`CameraRole::Main`], any existing `Main` slot is demoted to `SecondView`.
pub fn add_slot_for_role(editor: &mut Editor, name: &str, kind: CameraKind, role: CameraRole) {
    if role == CameraRole::Main {
        editor.edit(|p| {
            for v in &mut p.camera.views {
                if v.role == CameraRole::Main {
                    v.role = CameraRole::SecondView;
                }
            }
        });
    }
    add_slot(editor, name, kind, role);
}

/// Adds a camera called `name` (its role's name when blank) with an id no other camera has.
pub fn add_slot(editor: &mut Editor, name: &str, kind: CameraKind, role: CameraRole) {
    let name = if name.trim().is_empty() {
        role.label().to_string()
    } else {
        name.trim().to_string()
    };
    let base_id = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    let base_id = if base_id.is_empty() {
        "cam".to_string()
    } else {
        base_id
    };
    let mut id = base_id.clone();
    let mut idx = 2usize;
    while editor.project.camera.views.iter().any(|v| v.id == id) {
        id = format!("{base_id}-{idx}");
        idx += 1;
    }
    editor.edit(move |p| {
        p.camera.views.push(CameraSlot {
            id,
            name,
            kind,
            role,
            view: CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_lag_is_said_in_words() {
        assert_eq!(
            lag_words(Some(&Timing::new(
                Duration::from_millis(1040),
                How::Scan,
                SystemTime::now()
            ))),
            "Runs 1040 ms behind the projectors (measured by the last scan)."
        );
        assert!(lag_words(None).starts_with("Lag not measured yet"));
    }

    #[test]
    fn turning_or_mirroring_a_slot_turns_its_scan_map_too() {
        let mut p = lumap_core::project::demo_project();
        let slot = CameraSlot {
            id: "side".into(),
            name: "Side".into(),
            kind: CameraKind::Device {
                device: "Side cam (slot turn test)".into(),
            },
            role: CameraRole::SecondView,
            view: CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        };
        p.camera.views.push(slot.clone());
        let mut editor = Editor::new(p, None);
        let mut scan = crate::editor::wall::tests::leaning_scan("left");
        let mut aux_stats = scan.stats.clone();
        aux_stats.camera = "Side cam (slot turn test)".into();
        scan.views.insert(
            "side".into(),
            lumap_session::scan::multicam::AuxScanView {
                camera_id: "side".into(),
                camera_name: "Side".into(),
                role: CameraRole::SecondView,
                corr: scan.corr.clone(),
                map: scan.map.clone(),
                white: scan.white.clone(),
                black: scan.black.clone(),
                stats: aux_stats,
                lag_ms: 0,
            },
        );
        editor.scans.put(scan);
        let turned = CameraView {
            turn: 90,
            mirror: true,
            ..CameraView::default()
        };
        set_slot_view(&mut editor, &slot, turned);
        let until = Instant::now() + Duration::from_secs(20);
        while editor.scans.any_loading() && Instant::now() < until {
            editor.scans.receive();
            std::thread::sleep(Duration::from_millis(5));
        }
        let updated_slot = editor
            .project
            .camera
            .views
            .iter()
            .find(|v| v.id == "side")
            .unwrap()
            .clone();
        assert!(!turned_since_scan(&editor, &updated_slot));
        let ready = editor.scans.get("left").unwrap();
        assert!(ready.eye("Side cam (slot turn test)").is_some());
        lumap_sources::live_input::camera::set_view(&slot.hub_key(), CameraView::default());
    }
}
