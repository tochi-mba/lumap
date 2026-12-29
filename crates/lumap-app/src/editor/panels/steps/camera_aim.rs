//! *Aim it* on the camera card: the wall as an aiming screen, with what to do in words, and the
//! same marks over the camera's picture.

use super::super::super::camera::{CameraHub, CameraStatus};
use super::super::super::Editor;
use super::super::missing::{self, Step};
use super::super::PanelState;
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::haptics::RumblePulse;
use lumap_core::project::{CameraSlot, LooksAt};
use lumap_core::room_sound::Place;
use lumap_sources::audio::mixer::{MixedAudioOut, PcmClip, SAMPLE_RATE};
use lumap_sources::live_input::camera::actioncam::{self, Life};
use lumap_vision::sighting::{AimArrow, AimGuide, AimKind, Square, COLS, ROWS};
use std::time::Instant;

#[derive(Debug, Clone)]
struct AimUiState {
    tick_sound: bool,
    was_aiming: bool,
    last_seq: u64,
    closed_projectors: Vec<String>,
    inline_note: Option<String>,
    saw_squares: Option<bool>,
}

impl Default for AimUiState {
    fn default() -> Self {
        Self {
            tick_sound: true,
            was_aiming: false,
            last_seq: 0,
            closed_projectors: Vec::new(),
            inline_note: None,
            saw_squares: None,
        }
    }
}

/// Why Aim it does nothing during a blackout.
const DARK: &str = "Blackout is on, so the projector cannot light the wall.";
/// Why Aim it does nothing in a show without a projector.
const NO_PROJECTOR: &str = "Aiming needs a projector to light the wall.";

/// Under the reason aiming did not start: the button that does something about it. True once
/// the reason is gone.
fn aim_fix(ui: &mut egui::Ui, editor: &mut Editor, note: &str) -> bool {
    match note {
        DARK if editor.project.blackout => {
            let words = (
                "The projectors are black.",
                "End blackout",
                "Every projector shows its picture again.",
            );
            let pressed = missing::fix_button(ui, editor.show_mode, words, "aim the camera");
            if pressed {
                let now = ui.input(|i| i.time);
                editor.toggle_blackout(now);
            }
            pressed
        }
        NO_PROJECTOR if editor.project.outputs.is_empty() => {
            missing::row_button(ui, editor, Step::AddProjector, "aim the camera", Vec::new());
            false
        }
        DARK | NO_PROJECTOR => true,
        _ => false,
    }
}

fn aim_ui_id() -> egui::Id {
    egui::Id::unique("lumap-aim-by-wall-ui")
}

fn aim_start_request_id() -> egui::Id {
    egui::Id::unique("lumap-start-aim-camera")
}

/// Queues jumping to Rig's Camera card and starting **Aim it** on the next frame (used by the
/// `Ctrl+K` command palette).
pub(in crate::editor) fn request_start(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new("lumap-open-camera-card"), true);
        d.insert_temp(aim_start_request_id(), true);
    });
}

/// Renders the **Aim it** controls, projector-window checks, live aiming readout, keyboard
/// `Esc` exit, screen-reader live announcements, optional tick sound, and controller buzz.
pub(super) fn controls(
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
    let trouble = health.reason.is_trouble() || hub.is_lent(device);
    handle_requests_and_esc(ui, editor, hub, state, device, trouble, &mut ui_state);

    let still_aiming = editor.sightings.is_aiming();
    aim_buttons(
        ui,
        editor,
        hub,
        state,
        device,
        trouble,
        still_aiming,
        &mut ui_state,
    );
    render_inline_notes(
        ui,
        editor,
        hub,
        state,
        device,
        trouble,
        still_aiming,
        &mut ui_state,
    );

    if let Some(status) = editor.sightings.aim_status().cloned() {
        if status.change_seq != ui_state.last_seq {
            ui_state.last_seq = status.change_seq;
            if ui_state.tick_sound {
                play_aim_tick(status.primary.kind == AimKind::GotIt);
            }
        }
        if status.got_it_newly && !state.sees.aim_buzz_off {
            editor.game.pending_rumble = Some(RumblePulse::new(0.65, 0.65, 180));
        }
        render_aim_status(ui, editor, &status, &mut ui_state);
    }

    ui_state.was_aiming = editor.sightings.is_aiming();
    ui.data_mut(|d| d.insert_temp(aim_ui_id(), ui_state));
}

fn handle_requests_and_esc(
    ui: &egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    device: &str,
    trouble: bool,
    ui_state: &mut AimUiState,
) {
    let requested = ui.ctx().data_mut(|d| {
        let id = aim_start_request_id();
        let want = d.get_temp::<bool>(id).unwrap_or(false);
        if want {
            d.remove::<bool>(id);
        }
        want
    });
    if requested && !editor.sightings.is_aiming() {
        if trouble {
            ui_state.inline_note =
                Some("Fix the camera first before aiming it at the wall.".into());
        } else {
            start_aim_from_card(editor, hub, state, device, ui_state);
        }
    }
    let aiming = editor.sightings.is_aiming();
    if aiming {
        ui.ctx().request_repaint();
        if ui
            .ctx()
            .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            editor.stop_wall_aim();
            editor.status = "Aiming stopped.".into();
            ui_state.saw_squares = None;
        }
    } else if ui_state.was_aiming {
        if editor.project.blackout {
            ui_state.inline_note = Some(DARK.into());
        } else if editor.show_mode {
            ui_state.inline_note = Some("Aiming stopped because show mode started.".into());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn aim_buttons(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    device: &str,
    trouble: bool,
    still_aiming: bool,
    ui_state: &mut AimUiState,
) {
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
                start_aim_from_card(editor, hub, state, device, ui_state);
            }
        }
        crate::theme::toggle(ui, &mut ui_state.tick_sound, "Aiming tick sound")
            .on_hover_text("Plays a soft tick each time the aiming guidance changes.");
        let mut buzz_on = !state.sees.aim_buzz_off;
        if crate::theme::toggle(ui, &mut buzz_on, "Aiming buzz")
            .on_hover_text("Buzzes a connected controller once when the camera sees every square.")
            .changed()
        {
            state.sees.aim_buzz_off = !buzz_on;
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_inline_notes(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    device: &str,
    trouble: bool,
    still_aiming: bool,
    ui_state: &mut AimUiState,
) {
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
    } else if let Some(note) = ui_state.inline_note.clone().filter(|_| !still_aiming) {
        ui.label(RichText::new(&note).color(crate::theme::LIVE).small());
        if aim_fix(ui, editor, &note) {
            ui_state.inline_note = None;
        }
    }
}

/// Opens the aiming view from the quick-pair second-camera prompt using the same window checks
/// as pressing **Aim it** on the Camera card.
pub(super) fn begin_from_quick_pair(
    ui: &egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    device: &str,
) {
    let mut ui_state = ui
        .data(|d| d.get_temp::<AimUiState>(aim_ui_id()))
        .unwrap_or_default();
    start_aim_from_card(editor, hub, state, device, &mut ui_state);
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
        ui_state.inline_note = Some(DARK.into());
        return;
    }
    let enabled: Vec<_> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .collect();
    if enabled.is_empty() {
        ui_state.inline_note = Some(if editor.project.outputs.is_empty() {
            NO_PROJECTOR.into()
        } else {
            "Every projector is off: turn one on in its card, then aim.".into()
        });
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
            && hub.status_for(&key) == CameraStatus::Off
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
    if !mixer.available_now() {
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
    use crate::editor::ui_tests::{app, click};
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

        // Unplaced projector shows plain-English message. The camera's card stands under the
        // projectors, so its controls are scrolled to.
        click(&mut h, "Aim it");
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
        click(&mut h, "Aim it");
        assert!(h
            .query_by_label("The projector's window is closed.")
            .is_some());
        click(&mut h, "Open it and check");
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

    #[test]
    fn keyboard_palette_starts_aim_buzz_toggles_and_blackout_explains_stop() {
        let name = "Aim keyboard cam";
        let cam = Arc::new(FakeCamera::solid(name, 64, 36, [40, 40, 40, 255]));
        let mut ed = Editor::new(demo_project(), None);
        ed.project.camera.device = name.into();
        let proj = ed.project.outputs[0].id.clone();
        ed.open_outputs = vec![proj];
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(|ui, a: &mut crate::editor::LumapApp| a.frame(ui), app(ed));
        crate::theme::apply(&h.ctx);
        h.state_mut().editor.cameras = Arc::clone(&cam) as Arc<_>;
        h.state_mut().camera = listed(CameraHub::new(cam));
        h.state_mut().panels.workspace = Workspace::Design;
        h.run_steps(2);

        // Start from Ctrl+K command palette with keyboard only.
        h.state_mut().panels.palette.open_fresh();
        h.state_mut().panels.palette.query = "Aim the camera".into();
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        assert_eq!(h.state().panels.workspace, Workspace::Rig);
        assert!(h.state().editor.sightings.is_aiming());

        // Polite live status node exists with initial announcement, and buzz can be turned off.
        let status_label = h
            .query_all_by_role(egui::accesskit::Role::Status)
            .find(|n| n.accesskit_node().live() == egui::accesskit::Live::Polite)
            .and_then(|n| n.accesskit_node().label().map(str::to_string));
        assert_eq!(
            status_label.as_deref(),
            Some("Looking for the projector squares on the wall.")
        );
        click(&mut h, "Aiming buzz");
        assert!(h.state().panels.sees.aim_buzz_off);

        // Blackout wins over aiming, stops it, and tells the card why with an End blackout button.
        h.state_mut().editor.project.blackout = true;
        let now = Instant::now();
        let mut dummy_hub = CameraHub::new(Arc::clone(&cam) as Arc<_>);
        assert!(h.state_mut().editor.tick_wall_aim(&mut dummy_hub, now));
        h.run_steps(3);
        assert!(!h.state().editor.sightings.is_aiming());
        assert!(h.query_by_label(super::DARK).is_some());
        assert!(h.query_by_label("End blackout").is_some());
        click(&mut h, "End blackout");
        assert!(!h.state().editor.project.blackout);
    }
}
