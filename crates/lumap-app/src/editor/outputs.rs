//! Output windows: one borderless, always-on-top viewport per open output.

use super::handles::{self, HandleState, Mapping};
use super::scan::reveal;
use super::{monitor_at, physical_to_points, Editor, MonitorInfo};
use eframe::egui::{self, Sense};
use lumap_session::displays::shape_kept;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use super::outputs_paint::paint_scene;
#[path = "outputs_desk.rs"]
pub mod desk_behind;
/// Paints a scene into the current egui render pass through the shared [`GpuRenderer`].
use super::outputs_paint::{
    draw_countdown, draw_hand_cursor, draw_pad_cursor, draw_wall_calm_dot, draw_wall_toast,
    held_ring, paint_edge_glow, paint_pattern,
};

/// Where and how big an output window should be, in egui points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSpec {
    /// Outer position.
    pub pos: Option<[f32; 2]>,
    /// Inner size.
    pub size: [f32; 2],
    /// Borderless, always-on-top projector window versus a movable preview.
    pub locked: bool,
    /// Borderless fullscreen on the display the window opens on: placed on a connected display,
    /// the window covers it exactly, whatever the displays' scaling (a 125% laptop screen next
    /// to a 100% projector put sized-by-hand windows short of the projector's edges).
    pub fullscreen: bool,
}

/// Decides the window for an output: placed outputs open borderless at full size on their
/// monitor; unplaced ones open as a small decorated preview the user can drag to a projector.
/// True on the frames a projector window that has gone fullscreen is told again that it has no
/// frame. A window made without one gets a drop shadow from the windowing library, which
/// makes room for it by moving the picture down one pixel: on a projector that is the top row
/// of the desktop showing as a thin bright line over the show, and the bottom row lost.
/// Saying "no frame" once the window is fullscreen takes the shadow, and the pixel, back. It
/// is said for a few frames because fullscreen takes a moment to arrive.
pub fn fills_the_display(fullscreen: bool, this_frame: bool, frames_since: u32) -> bool {
    fullscreen && !this_frame && (1..=FILL_FRAMES).contains(&frames_since)
}

/// How many frames after going fullscreen a window is told it has no frame.
pub const FILL_FRAMES: u32 = 10;

/// Initial outer window position in root-window egui points so `egui-winit` places a new
/// projector window cleanly inside monitor `m` even across mixed-DPI displays (where the root
/// window scale differs from `m.scale`).
pub fn initial_pos_for_root_scale(m: &MonitorInfo, root_ppp: f32) -> [f32; 2] {
    let ppp = root_ppp.max(0.01);
    let px = m.x.saturating_add((m.width / 4) as i32);
    let py = m.y.saturating_add((m.height / 4) as i32);
    [px as f32 / ppp, py as f32 / ppp]
}

/// `zoom` is how much larger the editor's text was made. It is one setting for every window of
/// the toolkit, so it is taken out again here: a projector window keeps its size on the wall.
pub fn window_spec(
    output: &lumap_core::project::Output,
    monitors: &[MonitorInfo],
    zoom: f32,
) -> WindowSpec {
    let mut spec = unzoomed_spec(output, monitors);
    spec.pos = spec.pos.map(|pos| pos.map(|v| v / zoom));
    spec.size = spec.size.map(|v| v / zoom);
    spec
}

/// [`window_spec`] with the text at its normal size.
fn unzoomed_spec(output: &lumap_core::project::Output, monitors: &[MonitorInfo]) -> WindowSpec {
    if let Some(m) = super::displays::placed_on(output, monitors) {
        // Open well inside the display, so fullscreen takes the right one.
        let inset = |origin: i32, extent: u32| origin + (extent / 4) as i32;
        return WindowSpec {
            pos: Some([
                physical_to_points(inset(m.x, m.width), m.scale),
                physical_to_points(inset(m.y, m.height), m.scale),
            ]),
            size: [
                physical_to_points(m.width as i32, m.scale),
                physical_to_points(m.height as i32, m.scale),
            ],
            locked: true,
            fullscreen: true,
        };
    }
    if let Some(p) = &output.placement {
        let scale = monitor_at(monitors, p.x, p.y).map_or(1.0, |m| m.scale);
        WindowSpec {
            pos: Some([
                physical_to_points(p.x, scale),
                physical_to_points(p.y, scale),
            ]),
            size: [
                physical_to_points(output.width as i32, scale),
                physical_to_points(output.height as i32, scale),
            ],
            locked: true,
            fullscreen: false,
        }
    } else {
        let aspect = output.width.max(1) as f32 / output.height.max(1) as f32;
        WindowSpec {
            pos: None,
            size: [480.0, (480.0 / aspect).max(120.0)],
            locked: false,
            fullscreen: false,
        }
    }
}

/// Idle time after which the pointer disappears over an output window.
pub const CURSOR_HIDE_AFTER: Duration = Duration::from_secs(2);

/// Per-window interaction state.
#[allow(clippy::struct_excessive_bools)]
pub struct OutputUiState {
    /// Handle interaction on the wall.
    pub handles: HandleState,
    /// Last pointer movement seen on this window.
    pub last_move: Instant,
    /// Last pointer position seen.
    pub last_pos: Option<egui::Pos2>,
    /// The scan pattern on screen, as a texture, keyed by the frame it came from.
    pub pattern: Option<(usize, egui::TextureHandle)>,
    /// The reveal's frame as a texture, and which moment it is of.
    pub reveal: Option<(f32, egui::TextureHandle)>,
    /// The beam dimming overlay mask, as a texture, keyed by the raster it came from.
    pub beam_tex: Option<(Arc<lumap_render::scene::BeamRaster>, egui::TextureHandle)>,
    /// Frames this window has been shown.
    pub frames: u32,
    /// Fullscreen has been asked for.
    pub fullscreen: bool,
    /// The frame it was asked for on.
    pub fullscreen_at: u32,
    /// What the window itself last said: `None` where a backend does not tell.
    pub is_fullscreen: Option<bool>,
    /// How many times fullscreen was asked for again because the window had not taken it.
    pub asked_again: u32,
    /// Target monitor index + OS name last applied via `ViewportCommand::SetMonitor`.
    pub applied_monitor: Option<(usize, String)>,
    /// Whether this window was last configured borderless/always-on-top (`spec.locked`).
    pub applied_locked: bool,
    /// Focus was restored back to the root window after entering fullscreen.
    pub focus_restored: bool,
    /// Rendered inside an embedded egui window rather than an OS viewport (`egui_kittest`).
    pub embedded: bool,
    /// The window of its own it was last drawn in; `None` before that and while embedded.
    pub window: Option<egui::ViewportId>,
    /// Files dragged over it.
    pub files: super::file_drop::WindowFiles,
}

impl Default for OutputUiState {
    fn default() -> Self {
        Self {
            handles: HandleState::default(),
            last_move: Instant::now(),
            last_pos: None,
            pattern: None,
            reveal: None,
            beam_tex: None,
            frames: 0,
            fullscreen: false,
            fullscreen_at: 0,
            is_fullscreen: None,
            asked_again: 0,
            applied_monitor: None,
            applied_locked: false,
            focus_restored: false,
            embedded: false,
            window: None,
            files: super::file_drop::WindowFiles::default(),
        }
    }
}

/// Frames a window gets to become fullscreen before it is asked again.
pub const FULLSCREEN_WITHIN: u32 = 60;

/// How many times a window is asked again before it is left as it is.
pub const FULLSCREEN_TRIES: u32 = 3;

impl OutputUiState {
    /// True when fullscreen was asked for a while ago and the window says it is not.
    pub fn lost_fullscreen(&self) -> bool {
        self.fullscreen
            && self.is_fullscreen == Some(false)
            && self.frames.saturating_sub(self.fullscreen_at) > FULLSCREEN_WITHIN
            && self.asked_again < FULLSCREEN_TRIES
    }

    /// True when the editor should say that a window meant to be fullscreen is not: it has
    /// been asked for again already, or has been open for long without being asked at all.
    pub fn falls_short(&self) -> bool {
        self.is_fullscreen == Some(false)
            && (self.asked_again > 0 || self.frames > 2 * FULLSCREEN_WITHIN)
    }
}

/// The state kept for window `id`, begun afresh when it is new or changes between a projector
/// window (`locked`) and a preview. A new one starts out as what it is: one that started as a
/// preview was begun afresh on every frame, never got past its first, and so was never sent
/// fullscreen.
pub fn window_state<'a>(
    ui_state: &'a mut HashMap<String, OutputUiState>,
    id: &str,
    locked: bool,
) -> &'a mut OutputUiState {
    if ui_state.get(id).is_some_and(|s| s.applied_locked != locked) {
        ui_state.remove(id);
    }
    ui_state
        .entry(id.to_string())
        .or_insert_with(|| OutputUiState {
            applied_locked: locked,
            ..OutputUiState::default()
        })
}

/// True when the pointer has not moved for [`CURSOR_HIDE_AFTER`].
pub fn cursor_idle(state: &mut OutputUiState, pos: Option<egui::Pos2>, now: Instant) -> bool {
    if pos != state.last_pos {
        state.last_pos = pos;
        state.last_move = now;
    }
    now.duration_since(state.last_move) >= CURSOR_HIDE_AFTER
}

/// True when `output` is bound to a named physical monitor that is not currently connected.
pub fn waiting_for_monitor(output: &lumap_core::project::Output, monitors: &[MonitorInfo]) -> bool {
    output
        .placement
        .as_ref()
        .is_some_and(|p| !p.monitor.is_empty())
        && super::displays::placed_on_index(output, monitors).is_none()
}

/// The largest part of `rect` with the shape of a `width` by `height` display, in its middle:
/// a display of another shape than the picture was made for shows it whole, with black around it.
fn in_bars(rect: egui::Rect, (width, height): (u32, u32)) -> egui::Rect {
    let size = egui::vec2(width.max(1) as f32, height.max(1) as f32);
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    egui::Rect::from_center_size(rect.center(), size * scale)
}

/// True when projector `id` is switched off (`/output/<id>/enabled` false, from a cue, a
/// controller or the menu) during a show: its window stays open, as taking a full-screen
/// window down and back up mid-show is not safe, and paints black with nothing over it.
pub fn dark_in_show(editor: &Editor, id: &str) -> bool {
    editor.show_mode && editor.project.output(id).is_some_and(|o| !o.enabled)
}

/// Shows every open output window.
///
/// Outside show mode the windows carry the same handles as the canvas when
/// `editor.edit_on_wall` is set, so a surface can be calibrated while looking at the wall.
#[allow(clippy::too_many_lines)]
pub fn show_output_windows(
    ctx: &egui::Context,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    format: wgpu::TextureFormat,
    ui_state: &mut HashMap<String, OutputUiState>,
    snap: bool,
    grid: u32,
) {
    let now = Instant::now();
    editor.settle_displays(monitors, now);
    let ids = editor.open_outputs.clone();
    ui_state.retain(|k, _| ids.contains(k));
    editor.windows_not_fullscreen.retain(|k| ids.contains(k));
    let identify = editor.identify_active(now);
    // A recording's sync flash lights every projector, over everything, bit by bit.
    let flash = editor.sync_flash.and_then(|at| {
        lumap_sources::recorder::multicam::flash_lit(now.saturating_duration_since(at))
    });
    for id in ids {
        let Some(output) = editor.project.output(&id).cloned() else {
            editor.open_outputs.retain(|o| *o != id);
            continue;
        };
        // Never dump an AlwaysOnTop borderless window onto the operator's screen when an
        // assigned physical projector is unplugged mid-show; wait to reattach when it returns.
        if waiting_for_monitor(&output, monitors) {
            if let Some(msg) =
                desk_behind::unplugged_notice(&desk_behind::load_state(ctx), &id, true)
            {
                editor.status = msg;
            }
            ui_state.remove(&id);
            continue;
        }
        let spec = window_spec(&output, monitors, ctx.zoom_factor());
        let target_mon = super::displays::placed_on_index(&output, monitors);
        let shape = target_mon.and_then(|(_, m)| shape_kept(&output, m));
        let root_ppp = ctx.pixels_per_point();
        let state_snapshot = ui_state.get(&id);
        let was_embedded = state_snapshot.is_some_and(|s| s.embedded);
        let already_fs = state_snapshot.is_some_and(|s| s.fullscreen && spec.fullscreen);
        let mut builder = egui::ViewportBuilder::default()
            .with_title(format!("lumap projector: {id}"))
            .with_inner_size(spec.size)
            .with_decorations(!spec.locked)
            .with_resizable(!spec.locked)
            .with_taskbar(!spec.locked)
            .with_active(false);
        if !already_fs {
            if let Some((_, m)) = target_mon {
                builder = builder.with_position(initial_pos_for_root_scale(m, root_ppp));
            } else if let Some(pos) = spec.pos {
                builder = builder.with_position(pos);
            }
        }
        if spec.locked {
            builder = builder.with_window_level(egui::WindowLevel::AlwaysOnTop);
        }
        // Fullscreen comes after the window has drawn a few frames: asked for while the window
        // is created, DirectX 12 refuses the swapchain and the app stops.
        let (go_monitor, exit_fullscreen, fill, need_fill_repaint, restore_root_focus) = {
            let state = window_state(ui_state, &id, spec.locked);
            state.frames = state.frames.saturating_add(1);
            if state.lost_fullscreen() {
                log::warn!("projector window {id} is not full screen yet; asking again");
                state.fullscreen = false;
                state.asked_again += 1;
            }
            if let Some((mon_idx, m)) = target_mon {
                let target_key = (mon_idx, m.name.clone());
                let due = state.frames > 2
                    && (!state.fullscreen || state.applied_monitor.as_ref() != Some(&target_key));
                if due {
                    state.fullscreen = true;
                    state.fullscreen_at = state.frames;
                    state.applied_monitor = Some(target_key);
                    state.applied_locked = true;
                    state.focus_restored = false;
                }
                let after = state.frames.saturating_sub(state.fullscreen_at);
                let fill = fills_the_display(state.fullscreen, due, after);
                let repaint = spec.fullscreen && (!state.fullscreen || after <= FILL_FRAMES + 1);
                let focus = state.fullscreen
                    && after >= 1
                    && !state.focus_restored
                    && !(editor.project.game.enabled
                        && editor.project.game.keep_game_focus
                        && !editor.builtin_game_active());
                if focus {
                    state.focus_restored = true;
                }
                (due.then_some(mon_idx), false, fill, repaint, focus)
            } else if !spec.fullscreen
                && (state.fullscreen || (state.applied_locked && !spec.locked))
            {
                state.fullscreen = false;
                state.applied_monitor = None;
                state.applied_locked = spec.locked;
                state.focus_restored = false;
                (None, true, false, false, false)
            } else {
                state.applied_locked = spec.locked;
                (None, false, false, false, false)
            }
        };
        // While a scan or optical controller beacon runs, projectors stay black / pattern-only.
        let beacon_running = matches!(
            editor.game.beacon_view,
            Some(super::scan::beacon::BeaconView::Running(_))
        );
        let scan = editor
            .scan_pattern
            .as_ref()
            .map(|(pid, f)| (*pid == id, Arc::clone(f)));
        // Blackout, or this projector switched off during the show: the wall is black.
        let off = dark_in_show(editor, &id);
        let blackout = editor.project.blackout || off;
        let scene = if scan.is_some() || beacon_running || off {
            None
        } else if editor.beams.contains_key(&id) {
            // `paint_beam` dims the entire window (scene + overlays) once by exact share.
            editor.undimmed_output_scene(&id)
        } else {
            editor.output_scene(&id)
        };
        // After a scan lands, its projectors play the room it found over the show. The frame is
        // not there yet while the reveal gets ready: the show stays until it is.
        let revealed = editor
            .reveal
            .as_ref()
            .filter(|r| !blackout && !editor.show_mode && scan.is_none() && r.covers(&id))
            .filter(|r| r.at(now).is_some())
            .map(|r| r.picture(&id));
        let hand = editor.hand_ring(&id);
        let held = held_ring(&editor.hands);
        let vp_tag = if spec.fullscreen && !was_embedded {
            "lumap-output-fs"
        } else {
            "lumap-output-float"
        };
        let viewport_id = egui::ViewportId::from_hash_of((vp_tag, &id));
        let mut close = false;
        let mut outer = None;
        let index = editor
            .project
            .outputs
            .iter()
            .position(|o| o.id == id)
            .unwrap_or(0);
        let state = ui_state.entry(id.clone()).or_default();
        state.handles.snap = snap;
        state.handles.grid = grid;
        state.handles.wall = editor.scans.get(&id);
        let editing =
            !blackout && editor.edit_on_wall_active() && scan.is_none() && revealed.is_none();
        let mut child_touched = false;
        let mut child_escape = false;
        let mut child_blackout = false;
        let mut child_go = false;
        let mut child_close_all = false;
        let mut child_skip = false;
        let mut child_game_input: Option<lumap_core::arcade::ArcadeInput> = None;
        let mut child_ppp = 1.0f32;
        ctx.show_viewport_immediate(viewport_id, builder, |ui, class| {
            if ui.input(super::idle::somebody_used) {
                editor.person_touched();
            }
            let rect = shape.map_or(ui.max_rect(), |shape| in_bars(ui.max_rect(), shape));
            // The whole window, not just the content area, so no light-grey strip shows on the
            // wall at an edge.
            ui.ctx()
                .layer_painter(egui::LayerId::background())
                .rect_filled(
                    ui.ctx().viewport_rect().expand(4.0),
                    0.0,
                    egui::Color32::BLACK,
                );
            ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
            if let Some(scene) = &scene {
                paint_scene(ui, rect, format!("output:{id}"), Arc::clone(scene), format);
            }
            // Under Blackout the pattern is not drawn either; the scan sees Blackout and stops.
            if let Some((true, frame)) = scan.as_ref().filter(|_| !blackout) {
                paint_pattern(ui, rect, &id, frame, &mut state.pattern);
                // A Set up card is drawn a pixel for a pixel of this window.
                let pixels = rect.size() * ui.ctx().pixels_per_point();
                editor.tool_window(&id, (pixels.x.round() as u32, pixels.y.round() as u32));
                // Tell the scan this pattern is on the wall, once the window fills its display
                // (a window still opening or going full screen shows it somewhere else).
                let filled =
                    !spec.fullscreen || ui.ctx().input(|i| i.viewport().fullscreen) == Some(true);
                if filled {
                    let generation = editor.scan_generation;
                    match &mut editor.scan_shown {
                        Some(s) if s.projector == id && s.generation == generation => {
                            s.frames = s.frames.saturating_add(1);
                        }
                        shown => {
                            log::trace!("projector {id} drew scan pattern {generation}");
                            *shown = Some(crate::editor::state::ScanShown {
                                projector: id.clone(),
                                generation,
                                frames: 1,
                            });
                        }
                    }
                    // Keep drawing so the count moves even when nothing else changes.
                    ui.ctx().request_repaint();
                }
            }
            if let Some(picture) = &revealed {
                if let Some(picture) = picture {
                    reveal::paint(ui.painter(), rect, &id, picture, &mut state.reveal);
                }
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            if !blackout {
                if let Some(p) = hand {
                    draw_hand_cursor(ui.painter(), rect, p, held);
                }
            }
            if !blackout && scan.is_none() && !beacon_running && revealed.is_none() {
                super::lamp_marks::ring_on_wall(ui, editor, rect, &id, now);
                if !editor.builtin_game_active() && super::lamp_marks::placing(editor).is_none() {
                    let paint_by_pad = editor.project.surfaces.iter().any(|s| {
                        s.output == id
                            && s.visible
                            && editor.project.source(&s.source).is_some_and(|src| {
                                matches!(
                                    src.kind,
                                    lumap_core::project::SourceKind::Paint {
                                        input: lumap_core::project::PaintInput::Controller,
                                        ..
                                    }
                                )
                            })
                    });
                    let mut drew_pad = false;
                    for pad in editor.controller_pointers() {
                        if paint_by_pad || editing || pad.trigger_down {
                            draw_pad_cursor(ui.painter(), rect, pad.pos, pad.rgb, pad.trigger_down);
                            drew_pad = true;
                        }
                    }
                    if drew_pad {
                        ui.ctx().request_repaint_after(Duration::from_millis(16));
                    }
                }
                for (bridge, mix) in super::light_bridge::active_for_output(editor, &id) {
                    super::light_bridge::paint(ui.painter(), rect, &bridge, mix);
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
                if let Some((rem, total, msg)) = editor.wall_countdown(editor.sources.time()) {
                    draw_countdown(ui.painter(), rect, rem, total, msg);
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                } else if let Some((side, dark)) = editor.party_code() {
                    super::party::paint_code(ui.painter(), rect, side, dark);
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                } else {
                    match editor.active_wall_toast_or_dot(now) {
                        lumap_session::state::notify::WallToastDisplay::Banner {
                            text,
                            accent,
                            alpha_byte,
                            light_byte,
                        } => {
                            draw_wall_toast(
                                ui.painter(),
                                rect,
                                &text,
                                accent,
                                f32::from(alpha_byte) / 255.0,
                                f32::from(light_byte) / 255.0,
                            );
                            ui.ctx().request_repaint_after(Duration::from_millis(16));
                        }
                        lumap_session::state::notify::WallToastDisplay::CalmDot(dot) => {
                            draw_wall_calm_dot(ui.painter(), rect, &dot);
                        }
                        lumap_session::state::notify::WallToastDisplay::Hidden => {}
                    }
                }
                for (quad, level) in editor.edge_glow_on(&id) {
                    paint_edge_glow(ui.painter(), rect, &quad, level);
                }
                // Keep frames flowing while rule flashes, clock chime pulses, or 400 ms crossfades animate.
                if !editor.rules.flashes.is_empty()
                    || !editor.active_chime_flashes().is_empty()
                    || editor.active_snapshot_crossfade().is_some()
                {
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
            }
            if editing {
                let response = ui.allocate_rect(rect, Sense::click_and_drag());
                let map = Mapping { rect };
                state.handles.grid = grid;
                handles::interact(ui, editor, &mut state.handles, &response, &map, &id);
            }
            if identify && scan.is_none() && !blackout {
                handles::draw_identify(ui.painter(), rect, &id, output.width, output.height, index);
            }
            if scan.is_none() && !off {
                super::batch7_sync::paint_picker_surface_outline(
                    ui,
                    editor,
                    &id,
                    &Mapping { rect },
                );
            }
            if let Some(lit) = flash.filter(|_| scan.is_none() && !blackout) {
                let colour = if lit {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::BLACK
                };
                ui.painter().rect_filled(rect, 0.0, colour);
                ui.ctx().request_repaint();
            }
            // Drawn inside the editor's own window, its files are the editor's.
            if class == egui::ViewportClass::Immediate {
                state.files.read(ui, rect);
                if scan.is_none() && !blackout {
                    state.files.light(ui.painter(), editor, rect);
                }
            }
            // Over everything the window draws on top of the scene (a reveal, a countdown, a
            // notice, a flash): none of it may light somebody in the beam either.
            if let Some(beam) = editor.beams.get(&id).filter(|_| scan.is_none()) {
                super::outputs_paint::paint_beam(ui, rect, &id, beam, &mut state.beam_tex);
            }
            let pos = ui.input(|i| i.pointer.hover_pos());
            if cursor_idle(state, pos, now) || editor.show_mode {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
            let info = ui.input(|i| i.viewport().clone());
            close = info.close_requested();
            state.is_fullscreen = info.fullscreen;
            state.embedded = class != egui::ViewportClass::Immediate;
            state.window = (!state.embedded).then_some(viewport_id);
            child_ppp = if state.embedded {
                1.0
            } else {
                ui.ctx().pixels_per_point()
            };
            let ask_open = super::panels::golive::game_show_ask(ui.ctx()).is_some()
                || super::panels::steps::arcade_banner::end_night_ask(ui.ctx()).is_some();
            ui.input_mut(|i| {
                child_touched = super::tool::by_hand(&i.raw.events);
                let shift_cmd = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
                if i.consume_key(shift_cmd, egui::Key::D) {
                    child_close_all = true;
                }
                // An embedded window shares the editor's input, which skips the reveal itself.
                if revealed.is_some() && !state.embedded {
                    child_skip = super::reveal_play::skips(i, false, true);
                }
                if super::shortcuts::consume_key_no_repeat(
                    i,
                    egui::Modifiers::NONE,
                    egui::Key::Escape,
                ) {
                    child_escape = true;
                }
                if super::shortcuts::consume_key_no_repeat(i, egui::Modifiers::NONE, egui::Key::B) {
                    child_blackout = true;
                }
                if ask_open {
                    i.events.retain(|ev| {
                        !matches!(
                            ev,
                            egui::Event::Key {
                                key: egui::Key::Space,
                                ..
                            }
                        )
                    });
                } else if let Some(game) = editor.builtin_game_kind() {
                    let up_launches = game.up_launches();
                    let launch = i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        || (up_launches
                            && (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                                || i.consume_key(egui::Modifiers::NONE, egui::Key::W)));
                    // Restart is a hold on Options/Start, never the R key (D3).
                    let restart = false;
                    let left = i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::A);
                    let right = i.key_down(egui::Key::ArrowRight) || i.key_down(egui::Key::D);
                    let up = i.key_down(egui::Key::ArrowUp) || i.key_down(egui::Key::W);
                    let down = i.key_down(egui::Key::ArrowDown) || i.key_down(egui::Key::S);
                    if launch || restart || left || right || up || down {
                        child_game_input = Some(lumap_core::arcade::ArcadeInput {
                            left,
                            right,
                            launch,
                            restart,
                            up,
                            down,
                            ..Default::default()
                        });
                    }
                } else if editor.show_mode
                    && super::shortcuts::consume_key_no_repeat(
                        i,
                        egui::Modifiers::NONE,
                        egui::Key::Space,
                    )
                {
                    child_go = true;
                }
            });
            // A backend without native viewports embeds the output as an egui window; its
            // rect inside the editor is still a useful "position" for the placement button.
            outer = if class == egui::ViewportClass::Immediate {
                info.outer_rect
            } else {
                Some(ui.max_rect())
            };
        });
        if restore_root_focus {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        }
        if child_close_all {
            close_all_projector_windows(editor);
        }
        if child_touched {
            editor.tool_touched(now);
        }
        if child_skip {
            editor.stop_reveal();
        }
        if child_escape {
            if super::panels::golive::game_show_ask(ctx).is_some() {
                super::panels::golive::cancel_game_show_ask(ctx);
            } else if super::panels::steps::arcade_banner::end_night_ask(ctx).is_some() {
                super::panels::steps::arcade_banner::cancel_end_night_ask(ctx);
            } else {
                // A Set up tool covers the game: it goes first.
                let game = editor.builtin_game_active() && !editor.tool_stage_active();
                if !editor.show_mode && game {
                    super::panels::steps::arcade_banner::request_escape_game(ctx, editor);
                } else {
                    editor.press_escape(now, Duration::from_secs(2));
                }
            }
        }
        if child_blackout {
            let clock = editor.sources.time();
            editor.toggle_blackout(clock);
        }
        if child_go {
            let clock = editor.sources.time();
            editor.cue_go_with_countdown(None, clock);
        }
        if let Some(gi) = child_game_input {
            // For the frame's one step of the game: stepping it here as well played it twice
            // as fast with a projector window in front.
            editor.queue_game_input(gi);
        }
        if scan.is_none() {
            state.pattern = None;
        }
        if revealed.is_none() {
            state.reveal = None;
        }
        if let Some(mon_idx) = go_monitor {
            ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Decorations(false));
            ctx.send_viewport_cmd_to(
                viewport_id,
                egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop),
            );
            ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::SetMonitor(mon_idx));
        } else if exit_fullscreen {
            ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Fullscreen(false));
            ctx.send_viewport_cmd_to(
                viewport_id,
                egui::ViewportCommand::Decorations(!spec.locked),
            );
            ctx.send_viewport_cmd_to(
                viewport_id,
                egui::ViewportCommand::WindowLevel(if spec.locked {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }),
            );
            ctx.send_viewport_cmd_to(
                viewport_id,
                egui::ViewportCommand::InnerSize(egui::vec2(spec.size[0], spec.size[1])),
            );
        }
        if fill {
            ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Decorations(false));
        }
        let desk_state = desk_behind::load_state(ctx);
        let desk_flags = desk_behind::viewport_flags(
            &desk_state,
            &id,
            blackout,
            editor.cover_screens.cover_all,
            spec.fullscreen,
        );
        desk_behind::apply_viewport_flags(ctx, viewport_id, &id, desk_flags);
        if need_fill_repaint {
            ctx.request_repaint();
        }
        if spec.fullscreen && state.falls_short() {
            editor.windows_not_fullscreen.insert(id.clone());
        } else {
            editor.windows_not_fullscreen.remove(&id);
        }
        if let Some(r) = outer {
            editor
                .window_positions
                .insert(id.clone(), (r.min.x * child_ppp, r.min.y * child_ppp));
        }
        if close && !editor.show_mode {
            editor.open_outputs.retain(|o| *o != id);
        }
    }
    super::panels::golive::show_game_show_ask(ctx, editor);
    super::panels::steps::arcade_banner::show_end_night_ask(ctx, editor);
}

/// Ctrl+Shift+D in a projector window: closes every projector window, as the editor's own key
/// does, but never in show mode, where the audience is looking at them (the window's own close
/// is refused there too). Returns true when it closed them.
pub(super) fn close_all_projector_windows(editor: &mut Editor) -> bool {
    if editor.show_mode {
        editor.status = SHOW_KEEPS_WINDOWS.into();
        return false;
    }
    editor.open_outputs.clear();
    editor.status = "Closed all projector windows (Ctrl+Shift+D).".into();
    true
}

/// What Ctrl+Shift+D in a projector window says in show mode.
pub(super) const SHOW_KEEPS_WINDOWS: &str =
    "The show is live, so the projector windows stay open. Leave show mode to close them.";

#[cfg(test)]
#[path = "outputs_tests.rs"]
mod tests;
