//! The camera in Setup: the scan of the room, first on the page (the scan itself plays in the
//! scan sheet, `panels::scan`), and under the projectors the camera's own card: pick it, and look
//! through it to aim it.

use super::super::super::camera::CameraHub;
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::{camera_aim, camera_light, camera_scan};
use eframe::egui::{self, RichText, Stroke};
use lumap_core::geom::Vec2;
use lumap_sources::camera_hub::Reason;
use std::time::Instant;

#[path = "phone_camera.rs"]
pub mod phone_camera;

/// The camera card's one way into the Calibration Studio's checks, beside "Scan the room".
pub const CHECK_AND_FINE_TUNE: &str = "Check & fine-tune...";
/// The fold with the controls few people need.
pub const MORE: &str = "More for this camera";

pub(crate) use super::camera_aim::paint_aim_overlay;
pub(in crate::editor) use super::camera_aim::request_start as request_aim_start;
#[cfg(test)]
pub(crate) use super::camera_scan::BLACKOUT_SCAN_HINT;
pub(crate) use super::camera_scan::{time_each, why_not};

pub use super::camera_slots::CamerasUiState;

/// How often the preview texture refreshes.
pub(super) const PREVIEW_EVERY: f64 = 0.1;
/// Consecutive frames required before toggling the black-bars warning.
const BARS_HYSTERESIS_FRAMES: u8 = 5;

/// The camera the show uses: the one that was chosen, or the first one there is.
fn in_use(editor: &Editor, names: &[String]) -> String {
    let chosen = editor.project.camera.main_camera();
    if chosen.is_empty() {
        names.first().cloned().unwrap_or_default()
    } else {
        chosen
    }
}

/// *Scan the room* on a card of its own at the top of the page: it is what most people come
/// here for, and under the projectors a small window hid it.
pub fn scan_card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    let device = in_use(editor, &names);
    let cameras = camera_scan::Cameras {
        names: &names,
        device: &device,
        looking: hub.looking(),
    };
    egui::Frame::new()
        .fill(crate::theme::PANEL)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            camera_scan::section(ui, editor, &cameras, state, actions);
        });
    ui.add_space(6.0);
}

/// Consumes a request to jump to Rig's Camera card and queues scrolling it into view.
pub(in crate::editor) fn take_open_camera_card(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let open_id = egui::Id::unique("lumap-open-camera-card");
        let want = d.get_temp::<bool>(open_id).unwrap_or(false);
        if want {
            d.remove::<bool>(open_id);
            d.insert_temp(egui::Id::unique("lumap-scroll-camera-card"), true);
        }
        want
    })
}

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
    let scroll = ui.ctx().data_mut(|d| {
        let key = egui::Id::unique("lumap-scroll-camera-card");
        let want = d.get_temp::<bool>(key).unwrap_or(false);
        if want {
            d.remove::<bool>(key);
        }
        want
    });
    if scroll {
        menu.scroll_to_me(Some(egui::Align::Center));
    }
    super::rig_menus::camera_card(&menu, editor, hub, state, actions);
}

fn card_body(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Camera");
    super::super::dialogs::help_topics::card_help_button(
        ui,
        "Camera setup help",
        super::super::dialogs::help_topics::CardHelp::CameraCard,
        editor.show_mode,
        !editor.open_outputs.is_empty(),
    );
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    let chosen = editor.project.camera.main_camera();
    let device = in_use(editor, &names);
    if !hub.looking() || !names.is_empty() {
        state.cameras_ui.ever_listed = true;
    }
    phone_camera::section(ui, editor, hub, &mut state.cameras_ui.phone_guide, &names);
    if !state.cameras_ui.ever_listed && names.is_empty() && hub.looking() {
        // The cameras are listed on a thread of their own: the list is a few frames away.
        looking(ui);
        return;
    }
    if let Some(trouble) = hub.list_trouble() {
        // The list did not come (a camera driver that did not answer): the cameras found
        // before stay listed, and this says why the list may be out of date.
        ui.label(RichText::new(trouble).weak().small());
    }
    if names.is_empty() && chosen.is_empty() {
        none_found(ui, editor, hub, state, actions, &names);
        if hub.looking() {
            looking(ui);
        }
        return;
    }
    picker(ui, editor, hub, &names, &chosen);
    if is_kinect_camera(&device) {
        ui.add(egui::Label::new(RichText::new(KINECT_COLOUR_ONLY_NOTE).weak().small()).wrap());
    }
    super::kinect_ui::section(ui, &mut state.kinect, actions);
    let health = hub.health(&device);
    ui.horizontal_wrapped(|ui| {
        if camera_light::look_button(ui, state.camera_preview, camera_light::LOOK).clicked() {
            state.camera_preview = !state.camera_preview;
        }
        if health.reason != Reason::Idle {
            camera_light::pill(ui, &health);
        }
        camera_light::night_vision_pill(
            ui,
            camera_light::key_ir_active(&editor.project.camera, &device),
        );
        if hub.looking() {
            looking(ui);
        }
    });
    super::camera_slots::main_wifi_status_row(ui, editor, &device);
    if health.reason.is_trouble() {
        let has_any = !names.is_empty() || !chosen.is_empty();
        if let Some(rec) = super::super::scan::preflight::recovery_for(&health, has_any, &device) {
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
    super::sees::row(ui, editor, actions, (&device, "the camera"));
    if let Some(pair) = editor.sees_pair_summary(&device) {
        ui.add(egui::Label::new(RichText::new(pair).small()).wrap());
    }
    camera_aim::controls(ui, editor, hub, state, &device, &health);
    super::turn::row(ui, editor, hub, &device, actions);
    super::beam_ui::main_beam_row(ui, editor, state, hub);
    seldom(ui, editor, state, &device, actions);
    controller_scan_controls(ui, editor, state, actions);
    super::camera_slots::list_and_add_sheet(ui, editor, hub, state, actions, &names);
    if !state.scan_sheet {
        // The Calibration Studio shows the same section over this card: one on screen at a time.
        super::camera_wifi::section(ui, editor, &mut state.cameras_ui, "Rig");
    }
    super::super::scan::place_by_light::row(ui, editor, hub, state, actions);
    super::super::scan::walkaround_ui::section(ui, editor, hub, state, actions);
}

/// Notice shown under a Kinect camera in the camera list.
pub(crate) const KINECT_COLOUR_ONLY_NOTE: &str =
    "Kinect supports dark-room depth, person mask, and body tracking on Windows.";

/// True when `device` names a Kinect camera.
#[must_use]
pub(crate) fn is_kinect_camera(device: &str) -> bool {
    device.to_ascii_lowercase().contains("kinect")
}

/// The card while there is no camera at all: what one is for, and the ways to get one.
fn none_found(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
    names: &[String],
) {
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
    super::kinect_ui::section(ui, &mut state.kinect, actions);
    super::camera_slots::list_and_add_sheet(ui, editor, hub, state, actions, names);
    if !state.scan_sheet {
        super::camera_wifi::section(ui, editor, &mut state.cameras_ui, "Rig");
    }
    super::super::scan::walkaround_ui::section(ui, editor, hub, state, actions);
}

/// The list the show's camera is picked from, and *Refresh*.
fn picker(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    names: &[String],
    chosen: &str,
) {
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
                        if names.is_empty() {
                            ui.label(RichText::new("No USB/system cameras found").weak().small());
                        }
                        for n in names {
                            if ui.selectable_label(n == chosen, n).clicked() {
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
}

/// The controls few people need, folded away. The fold stands open while one of them is on.
fn seldom(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    device: &str,
    actions: &mut Actions,
) {
    let on = state.camera_hold.is_some() || state.camera_busy;
    egui::CollapsingHeader::new(MORE)
        .id_salt("lumap-camera-more")
        .open(on.then_some(true))
        .show(ui, |ui| {
            hold_and_busy(ui, state, actions);
            super::kinect_ui::more_row(ui, &mut state.kinect, actions);
            super::camera_slots::lag_readout(ui, editor, device);
            let verdict = lumap_core::camera_speed::camera_speed_verdict(
                editor.scans.timing(device).map(|t| t.lag().as_secs_f64()),
            );
            ui.label(RichText::new(verdict.line).weak().small());
        });
}

fn hold_and_busy(ui: &mut egui::Ui, state: &PanelState, actions: &mut Actions) {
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

/// Applies consecutive-frame hysteresis to `cameras_ui.bars` so dark scenes do not flicker.
fn update_bars_hysteresis(ui_state: &mut CamerasUiState, next_bars: Option<String>) {
    if next_bars == ui_state.bars {
        ui_state.bars_streak = (None, 0);
    } else if ui_state.bars_streak.0 == next_bars {
        ui_state.bars_streak.1 = ui_state.bars_streak.1.saturating_add(1);
        if ui_state.bars_streak.1 >= BARS_HYSTERESIS_FRAMES {
            ui_state.bars = next_bars;
            ui_state.bars_streak = (None, 0);
        }
    } else {
        ui_state.bars_streak = (next_bars, 1);
    }
}

fn paint_preview_box(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    tex: &egui::TextureHandle,
    not_live: Option<&str>,
) {
    let size = tex.size_vec2();
    let w = ui.available_width().min(320.0);
    let h = w * size.y / size.x.max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    if std::mem::take(&mut state.cameras_ui.bring_picture) {
        response.scroll_to_me(None);
    }
    camera_light::paint(ui, (rect, &response), tex.id(), not_live, "Camera picture");
    footprints(ui, editor, rect);
    if let Some(status) = editor.sightings.aim_status() {
        paint_aim_overlay(ui.painter(), rect, &status.primary);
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
    let tex_matches = state
        .camera_tex_device
        .as_deref()
        .is_none_or(|d| d == device);
    let Some(stream) = hub.ensure(device, now) else {
        if !hub.is_lent(device) && tex_matches {
            if let Some((_, tex)) = state.camera_tex.clone() {
                paint_preview_box(ui, editor, state, &tex, Some("Reconnecting..."));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                if !hub.starting(device) {
                    still_trying(ui);
                }
                return;
            }
        }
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
    let stale = !tex_matches
        || state
            .camera_tex
            .as_ref()
            .is_none_or(|(at, _)| t - *at >= PREVIEW_EVERY);
    let mut updated = tex_matches;
    if stale {
        if let Some(f) = stream.latest() {
            update_bars_hysteresis(&mut state.cameras_ui, bars_words(&f));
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
            state.camera_tex_device = Some(device.to_string());
            updated = true;
        }
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(PREVIEW_EVERY));
    let Some((_, tex)) = (if updated {
        state.camera_tex.clone()
    } else {
        None
    }) else {
        ui.label(RichText::new("Waiting for the camera…").weak());
        return;
    };
    paint_preview_box(ui, editor, state, &tex, last.as_deref());
    ui.label(
        RichText::new("Aim it so every projector's picture is inside the frame.")
            .weak()
            .small(),
    );
    if state.try_hand.camera.held.as_deref() == Some(device) {
        ui.label(
            RichText::new(
                "lumap set this camera for quick hands, so the picture can look darker or \
                 grainier. Try your hands has the switch.",
            )
            .weak()
            .small(),
        );
    }
    if let Some(bars) = &state.cameras_ui.bars {
        ui.add(egui::Label::new(RichText::new(bars).color(crate::theme::WARNING).small()).wrap());
    }
}

/// What to do about the black bars in the camera's picture, when it has any.
fn bars_words(picture: &lumap_sources::Frame) -> Option<String> {
    let grey = |x: u32, y: u32| {
        let at = (y as usize * picture.width as usize + x as usize) * 4;
        let level = picture.rgba.get(at..at + 3);
        let level = level.and_then(|rgb| rgb.iter().copied().max()).unwrap_or(0);
        (level, level)
    };
    lumap_vision::framing::bars_of(picture.width, picture.height, grey).map(|bars| bars.advice())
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
        let footprint: Vec<Vec2> = ui
            .ctx()
            .data_mut(|d| {
                if let Some((cached_ptr, pts)) = d.get_temp::<(usize, Vec<Vec2>)>(cache_id) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinect_camera_notice_matches_d14_copy() {
        assert!(is_kinect_camera("Kinect v2 Sensor"));
        assert!(is_kinect_camera("xbox kinect"));
        assert!(!is_kinect_camera("Logitech C920"));
        assert_eq!(
            KINECT_COLOUR_ONLY_NOTE,
            "Kinect supports dark-room depth, person mask, and body tracking on Windows."
        );
    }
}
