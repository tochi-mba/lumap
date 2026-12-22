//! The camera in Setup: pick it, look through it to aim it, and start a scan of the room (the
//! scan itself plays in the scan sheet, `panels::scan`).

use super::super::super::camera::CameraHub;
use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::scan::CAREFULLY;
use super::super::{Actions, PanelState};
use super::camera_light;
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::haptics::RumblePulse;
use lumap_core::project::{CameraSlot, LooksAt};
use lumap_core::room_sound::Place;
use lumap_core::words::count;
use lumap_sources::audio::mixer::{MixedAudioOut, PcmClip, SAMPLE_RATE};
use lumap_sources::camera_hub::Reason;
use lumap_sources::live_input::camera::actioncam::{self, Life};
use lumap_vision::sighting::{AimArrow, AimGuide, AimKind, Square, COLS, ROWS};
use std::time::Instant;

#[path = "phone_camera.rs"]
pub mod phone_camera;

/// The camera card's one way into the Calibration Studio's checks, beside "Scan the room".
pub const CHECK_AND_FINE_TUNE: &str = "Check & fine-tune...";

pub use super::camera_slots::CamerasUiState;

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
    super::super::dialogs::help_topics::card_help_button(
        ui,
        "Camera setup help",
        super::super::dialogs::help_topics::CardHelp::CameraCard,
        editor.show_mode,
        !editor.open_outputs.is_empty(),
    );
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    phone_camera::section(ui, editor, hub, &mut state.cameras_ui.phone_guide, &names);
    if names.is_empty() && hub.looking() {
        // The cameras are listed on a thread of their own: the list is a few frames away.
        looking(ui);
        return;
    }
    if let Some(trouble) = hub.list_trouble() {
        // The list did not come (a camera driver that did not answer): the cameras found
        // before stay listed, and this says why the list may be out of date.
        ui.label(RichText::new(trouble).weak().small());
    }
    let chosen = editor.project.camera.main_camera();
    if names.is_empty() && chosen.is_empty() {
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
        chosen.clone()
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
    if let Some(pair) = editor.sees_pair_summary(&device) {
        ui.add(egui::Label::new(RichText::new(pair).small()).wrap());
    }
    aim_controls(ui, editor, hub, state, &device, &health);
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
                "{scanned} of {projectors} scanned. Scan again after moving anything: your \
                 surfaces come along, and you see where to before anything changes.",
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
        super::super::dialogs::help_topics::card_help_button(
            ui,
            "?",
            super::super::dialogs::help_topics::CardHelp::ScanTheRoom,
            editor.show_mode,
            !editor.open_outputs.is_empty(),
        );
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
    if let Some(status) = editor.sightings.aim_status() {
        paint_aim_overlay(ui.painter(), rect, &status.primary);
    }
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

#[derive(Debug, Clone)]
struct AimUiState {
    tick_sound: bool,
    last_seq: u64,
    closed_projectors: Vec<String>,
    inline_note: Option<String>,
    saw_squares: Option<bool>,
    last_was_got_it: bool,
}

impl Default for AimUiState {
    fn default() -> Self {
        Self {
            tick_sound: true,
            last_seq: 0,
            closed_projectors: Vec::new(),
            inline_note: None,
            saw_squares: None,
            last_was_got_it: false,
        }
    }
}

fn aim_ui_id() -> egui::Id {
    egui::Id::unique("lumap-aim-by-wall-ui")
}

/// Renders the **Aim it** controls, projector-window checks, live aiming readout, keyboard
/// `Esc` exit, screen-reader live announcements, optional tick sound, and controller buzz.
fn aim_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    device: &str,
    health: &lumap_sources::camera_hub::Health,
) {
    let mut ui_state = ui
        .data(|d| d.get_temp::<AimUiState>(aim_ui_id()))
        .unwrap_or_default();
    let aiming = editor.sightings.is_aiming();
    let trouble = health.reason.is_trouble() || hub.is_lent(device);

    if aiming {
        ui.ctx().request_repaint();
        if ui
            .ctx()
            .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            editor.stop_wall_aim();
            ui_state.saw_squares = None;
        } else {
            let ended = editor.tick_wall_aim(hub, Instant::now());
            if ended && ui_state.last_was_got_it {
                editor.game.pending_rumble = Some(RumblePulse::new(0.65, 0.65, 180));
            }
        }
    }

    let still_aiming = editor.sightings.is_aiming();
    ui.horizontal_wrapped(|ui| {
        if still_aiming {
            if ui
                .button("Stop aiming")
                .on_hover_text("Stops aiming by the wall and puts projector windows back (Esc).")
                .clicked()
            {
                editor.stop_wall_aim();
                ui_state.saw_squares = None;
            }
        } else {
            let resp = ui
                .add_enabled(!trouble, egui::Button::new("Aim it"))
                .on_disabled_hover_text("Resolve the camera problem before aiming.")
                .on_hover_text(
                    "Turns the wall into the aiming screen with dots, an arrow, and short words \
                     until the camera sees everything.",
                );
            if resp.clicked() {
                start_aim_from_card(editor, hub, state, device, &mut ui_state);
            }
        }
        crate::theme::toggle(ui, &mut ui_state.tick_sound, "Aiming tick sound")
            .on_hover_text("Plays a soft tick each time the aiming guidance changes.");
    });

    if trouble && !still_aiming {
        ui.label(
            RichText::new("Fix the camera first before aiming it at the wall.")
                .weak()
                .small(),
        );
    }

    if !ui_state.closed_projectors.is_empty() && !still_aiming {
        ui.group(|ui| {
            ui.label(
                RichText::new("The projector's window is closed.").color(crate::theme::WARNING),
            );
            if ui.button("Open it and check").clicked() {
                let projs = std::mem::take(&mut ui_state.closed_projectors);
                let open_before = editor.open_outputs.clone();
                let cams = wall_cameras(editor, hub, device);
                editor.start_wall_aim(cams, &projs, open_before, Instant::now());
                state.camera_preview = true;
                ui_state.inline_note = None;
                ui_state.saw_squares = None;
            }
        });
    } else if let Some(note) = &ui_state.inline_note {
        if !still_aiming {
            ui.label(RichText::new(note).color(crate::theme::LIVE).small());
        }
    }

    if let Some(status) = editor.sightings.aim_status().cloned() {
        ui_state.last_was_got_it = status.primary.kind == AimKind::GotIt;
        if status.change_seq != ui_state.last_seq {
            ui_state.last_seq = status.change_seq;
            if ui_state.tick_sound {
                play_aim_tick(status.primary.kind == AimKind::GotIt);
            }
        }
        if status.got_it_newly {
            editor.game.pending_rumble = Some(RumblePulse::new(0.65, 0.65, 180));
        }
        render_aim_status(ui, editor, &status, &mut ui_state);
    } else {
        ui_state.last_was_got_it = false;
    }

    ui.data_mut(|d| d.insert_temp(aim_ui_id(), ui_state));
}

fn start_aim_from_card(
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    device: &str,
    ui_state: &mut AimUiState,
) {
    ui_state.closed_projectors.clear();
    ui_state.inline_note = None;
    ui_state.saw_squares = None;
    if editor.show_mode {
        ui_state.inline_note = Some("Leave show mode to aim the camera.".into());
        return;
    }
    if editor.project.blackout {
        ui_state.inline_note =
            Some("Blackout is on: turn it off so the projector can light the wall.".into());
        return;
    }
    let enabled: Vec<_> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .collect();
    if enabled.is_empty() {
        ui_state.inline_note = Some("Add a projector above before aiming the camera.".into());
        return;
    }
    let placed: Vec<String> = enabled
        .iter()
        .filter(|o| o.placement.is_some() || editor.open_outputs.contains(&o.id))
        .map(|o| o.id.clone())
        .collect();
    if placed.is_empty() {
        ui_state.inline_note = Some("This projector is not on a display yet.".into());
        return;
    }
    let any_open = placed.iter().any(|id| editor.open_outputs.contains(id));
    if !any_open {
        ui_state.closed_projectors = placed;
        return;
    }
    let cams = wall_cameras(editor, hub, device);
    let open_before = editor.open_outputs.clone();
    editor.start_wall_aim(cams, &placed, open_before, Instant::now());
    state.camera_preview = true;
}

fn wall_cameras(editor: &Editor, hub: &CameraHub, main_device: &str) -> Vec<String> {
    let setup = &editor.project.camera;
    let extra = setup.view_cameras().into_iter().map(CameraSlot::hub_key);
    let mut keys = Vec::new();
    for key in std::iter::once(main_device.to_string()).chain(extra) {
        let unasked = key.starts_with("actioncam://")
            && hub.status_for(&key) == super::super::super::camera::CameraStatus::Off
            && actioncam::life(&key) != Life::Running;
        if setup.looks_at(&key) == LooksAt::Wall
            && !unasked
            && !hub.is_lent(&key)
            && !keys.contains(&key)
        {
            keys.push(key);
        }
    }
    if keys.is_empty() {
        keys.push(main_device.to_string());
    }
    keys
}

fn render_aim_status(
    ui: &mut egui::Ui,
    editor: &Editor,
    status: &lumap_session::sighting::AimStatus,
    ui_state: &mut AimUiState,
) {
    ui.group(|ui| {
        let headline = if status.primary.words.is_empty() {
            "Looking for the squares…"
        } else {
            status.primary.words.as_str()
        };
        let tone = if status.primary.border_signal {
            crate::theme::SIGNAL
        } else {
            crate::theme::TEXT
        };
        let ann_resp = ui.label(
            RichText::new(headline)
                .family(crate::theme::strong_family())
                .color(tone),
        );
        let live_text = status.announcement.clone();
        ann_resp.ctx.accesskit_node_builder(ann_resp.id, |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_live(egui::accesskit::Live::Polite);
            node.set_label(live_text);
        });
        ui.add(egui::Label::new(RichText::new(&status.primary.detail).small()).wrap());
        if let Some(rem) = status.remaining_got_it {
            ui.label(
                RichText::new(format!("Finishing in {:.1} s…", rem.max(0.0)))
                    .color(crate::theme::SIGNAL)
                    .small(),
            );
        }
        if status.cameras.len() > 1 {
            for cam in &status.cameras {
                let delay = cam
                    .guide
                    .delay
                    .map_or_else(String::new, |d| format!(" ({d:.1} s behind)"));
                let what = if cam.guide.words.is_empty() {
                    "Looking…"
                } else {
                    cam.guide.words.as_str()
                };
                ui.label(
                    RichText::new(format!("{}: {what}{delay}", cam.key))
                        .weak()
                        .small(),
                );
            }
        }
        if matches!(
            status.primary.kind,
            AimKind::NoSignal | AimKind::Searching | AimKind::Unsure
        ) {
            ui.separator();
            ui.label(RichText::new("Do you see light squares on the wall?").small());
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Yes").clicked() {
                    ui_state.saw_squares = Some(true);
                }
                if ui.small_button("No").clicked() {
                    ui_state.saw_squares = Some(false);
                }
            });
            match ui_state.saw_squares {
                Some(true) => {
                    ui.label(
                        RichText::new("Aim the camera towards the squares on the wall.")
                            .weak()
                            .small(),
                    );
                }
                Some(false) => {
                    ui.label(
                        RichText::new(
                            "Switch the projector on and pick the input the laptop is on.",
                        )
                        .color(crate::theme::WARNING)
                        .small(),
                    );
                    if ui.small_button("Bring the window to the front").clicked() {
                        bring_projector_windows_front(ui.ctx(), editor);
                    }
                }
                None => {}
            }
        }
    });
}

fn bring_projector_windows_front(ctx: &egui::Context, editor: &Editor) {
    for id in &editor.open_outputs {
        let fullscreen = editor
            .project
            .output(id)
            .and_then(|o| o.placement.as_ref())
            .is_some();
        let tag = if fullscreen {
            "lumap-output-fs"
        } else {
            "lumap-output-float"
        };
        let vid = egui::ViewportId::from_hash_of((tag, id));
        ctx.send_viewport_cmd_to(vid, egui::ViewportCommand::Focus);
    }
}

fn play_aim_tick(got_it: bool) {
    static MIXER: std::sync::OnceLock<MixedAudioOut> = std::sync::OnceLock::new();
    if cfg!(test) {
        return;
    }
    let mixer = MIXER.get_or_init(MixedAudioOut::open_system);
    if !mixer.available() {
        return;
    }
    let dur_ms = if got_it { 90 } else { 32 };
    let frames = (SAMPLE_RATE as usize * dur_ms) / 1000;
    let freq = if got_it { 880.0 } else { 620.0 };
    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (1.0 - i as f32 / frames as f32).powf(1.5);
        mono.push((t * freq * std::f32::consts::TAU).sin() * 0.22 * env);
    }
    mixer.play_placed_clip(&PcmClip::from_mono(&mono), Place::center(), 0.35);
}

/// Draws the identical aiming overlay (dots, empty rings, camera-perspective arrow, <= 4 words,
/// and signal border on **Got it**) over a camera preview rectangle.
pub(crate) fn paint_aim_overlay(painter: &egui::Painter, picture: egui::Rect, guide: &AimGuide) {
    if guide.border_signal {
        painter.rect_stroke(
            picture,
            0.0,
            Stroke::new(3.5, crate::theme::SIGNAL),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(squares) = guide.squares {
        let map = guide
            .corners
            .and_then(|c| Homography::unit_square_to(c).ok());
        for (idx, sq) in squares.iter().enumerate() {
            let u = ((idx % COLS) as f64 + 0.5) / COLS as f64;
            let v = ((idx / COLS) as f64 + 0.5) / ROWS as f64;
            let p = map
                .as_ref()
                .and_then(|m| m.map(Vec2::new(u, v)))
                .unwrap_or_else(|| Vec2::new(u, v));
            if !(0.0..=1.0).contains(&p.x) || !(0.0..=1.0).contains(&p.y) {
                continue;
            }
            let pos = egui::pos2(
                picture.min.x + p.x as f32 * picture.width(),
                picture.min.y + p.y as f32 * picture.height(),
            );
            match sq {
                Square::Seen => {
                    painter.circle_filled(pos, 5.5, crate::theme::INK);
                    painter.circle_filled(pos, 4.2, crate::theme::SIGNAL);
                }
                Square::OutOfView | Square::Dark => {
                    painter.circle_stroke(pos, 5.2, Stroke::new(3.0, crate::theme::INK));
                    painter.circle_stroke(pos, 5.2, Stroke::new(1.6, Color32::WHITE));
                }
            }
        }
    }
    if guide.kind == AimKind::Searching {
        return;
    }
    let accent = if guide.border_signal {
        crate::theme::SIGNAL
    } else {
        Color32::WHITE
    };
    if guide.arrow != AimArrow::None {
        paint_aim_arrow(painter, picture.center(), guide.arrow, accent);
    }
    if !guide.words.is_empty() {
        let font = egui::FontId::new(13.0, crate::theme::strong_family());
        let galley = painter.layout(
            guide.words.clone(),
            font,
            accent,
            (picture.width() - 24.0).max(60.0),
        );
        let text_center = if guide.arrow == AimArrow::None {
            picture.center()
        } else {
            picture.center() + egui::vec2(0.0, 26.0)
        };
        let back = egui::Rect::from_center_size(text_center, galley.size() + egui::vec2(14.0, 8.0));
        painter.rect_filled(back, 5.0, crate::theme::INK.gamma_multiply(0.88));
        painter.rect_stroke(
            back,
            5.0,
            Stroke::new(1.2, accent),
            egui::StrokeKind::Inside,
        );
        painter.galley(back.center() - galley.size() * 0.5, galley, accent);
    }
}

fn paint_aim_arrow(painter: &egui::Painter, center: egui::Pos2, arrow: AimArrow, color: Color32) {
    let dir = match arrow {
        AimArrow::Left => egui::vec2(-1.0, 0.0),
        AimArrow::Right => egui::vec2(1.0, 0.0),
        AimArrow::Up => egui::vec2(0.0, -1.0),
        AimArrow::Down => egui::vec2(0.0, 1.0),
        AimArrow::Back => {
            let l = egui::vec2(-20.0, 0.0);
            let r = egui::vec2(20.0, 0.0);
            painter.arrow(center - egui::vec2(4.0, 0.0), l, Stroke::new(3.0, color));
            painter.arrow(center + egui::vec2(4.0, 0.0), r, Stroke::new(3.0, color));
            return;
        }
        AimArrow::None => return,
    };
    let len = 30.0;
    painter.arrow(
        center - dir * (len * 0.5),
        dir * len,
        Stroke::new(3.5, color),
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::editor::camera::fakes::listed;
    use crate::editor::camera::CameraHub;
    use crate::editor::panels::shell::Workspace;
    use crate::editor::ui_tests::app;
    use crate::editor::Editor;
    use eframe::egui;
    use egui_kittest::kittest::{NodeT, Queryable};
    use lumap_core::project::{demo_project, Placement};
    use lumap_sources::live_input::camera::FakeCamera;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn aim_it_handles_unplaced_closed_window_question_live_region_and_esc() {
        let name = "Aim test cam";
        let cam = Arc::new(FakeCamera::solid(name, 64, 36, [40, 40, 40, 255]));
        let mut ed = Editor::new(demo_project(), None);
        ed.project.camera.device = name.into();
        for o in &mut ed.project.outputs {
            o.placement = None;
        }
        ed.open_outputs.clear();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(|ui, a: &mut crate::editor::LumapApp| a.frame(ui), app(ed));
        crate::theme::apply(&h.ctx);
        h.state_mut().editor.cameras = Arc::clone(&cam) as Arc<_>;
        h.state_mut().camera = listed(CameraHub::new(cam));
        h.state_mut().panels.workspace = Workspace::Rig;
        h.run_steps(3);

        // Unplaced projector shows plain-English message.
        h.get_by_label("Aim it").click();
        h.run_steps(2);
        assert!(h
            .query_by_label("This projector is not on a display yet.")
            .is_some());

        // Placed closed projector offers "Open it and check", then opens & runs aiming.
        h.state_mut().editor.project.outputs[0].placement = Some(Placement {
            monitor: "HDMI-1".into(),
            x: 1920,
            y: 0,
        });
        h.run_steps(2);
        h.get_by_label("Aim it").click();
        h.run_steps(2);
        assert!(h
            .query_by_label("The projector's window is closed.")
            .is_some());
        h.get_by_label("Open it and check").click();
        h.run_steps(3);
        assert!(h.state().editor.sightings.is_aiming());
        assert!(!h.state().editor.open_outputs.is_empty());
        assert!(h.query_by_label("Stop aiming").is_some());
        assert!(h.query_by_label("Aiming tick sound").is_some());
        assert!(h
            .query_by_label("Do you see light squares on the wall?")
            .is_some());
        let has_live_status = h
            .query_all_by_role(egui::accesskit::Role::Status)
            .any(|n| n.accesskit_node().live() == egui::accesskit::Live::Polite);
        assert!(has_live_status);

        // The picture comes from a camera thread in real time; when it lands it pushes "No" down
        // and scrolls the card. On a slow runner (Windows CI) it landed between reading where
        // "No" was and the click arriving there. Wait for it, then for "No" to stay put.
        let deadline = Instant::now() + Duration::from_secs(10);
        while h.query_by_label("Camera picture").is_none() {
            assert!(Instant::now() < deadline, "the camera picture never came");
            std::thread::sleep(Duration::from_millis(5));
            h.run_steps(1);
        }
        h.get_by_label("No").scroll_to_me();
        h.run_steps(22);
        let mut at = h.get_by_label("No").rect();
        let still = (0..20).any(|_| {
            h.run_steps(1);
            let now = h.get_by_label("No").rect();
            std::mem::replace(&mut at, now) == now
        });
        assert!(still, "\"No\" keeps moving");
        h.get_by_label("No").click();
        h.run_steps(6);
        assert!(h.query_by_label("Bring the window to the front").is_some());

        // Pressing Esc ends aiming and restores closed projector windows.
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(!h.state().editor.sightings.is_aiming());
        assert!(h.state().editor.open_outputs.is_empty());
    }
}
