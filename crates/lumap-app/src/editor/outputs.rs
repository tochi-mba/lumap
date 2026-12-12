//! Output windows: one borderless, always-on-top viewport per open output.

use super::handles::{self, HandleState, Mapping};
use super::scan::{reveal, ScanData};
use super::{monitor_at, physical_to_points, scene_for, Editor, MonitorInfo};
use eframe::egui::{self, Sense};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use lumap_render::gpu::GpuRenderer;
use lumap_render::Scene;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Paints a scene into the current egui render pass through the shared [`GpuRenderer`].
pub struct ScenePaint {
    /// Composite key (`output:<id>` or `preview:<id>`).
    pub key: String,
    /// What to draw.
    pub scene: Arc<Scene>,
    /// Target size in physical pixels.
    pub size: [u32; 2],
    /// Surface format of the window being drawn into.
    pub format: wgpu::TextureFormat,
}

impl CallbackTrait for ScenePaint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(renderer) = resources.get_mut::<GpuRenderer>() {
            renderer.prepare(
                &self.key,
                &self.scene,
                self.size[0],
                self.size[1],
                self.format,
                encoder,
            );
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(renderer) = resources.get::<GpuRenderer>() {
            renderer.paint(&self.key, self.format, pass);
        }
    }
}

/// Adds a scene paint callback covering `rect`.
pub fn paint_scene(
    ui: &egui::Ui,
    rect: egui::Rect,
    key: String,
    scene: Arc<Scene>,
    format: wgpu::TextureFormat,
) {
    let ppp = ui.ctx().pixels_per_point();
    let max_w = scene.width.max(1);
    let max_h = scene.height.max(1);
    let bucket = |px: f32, max_v: u32| -> u32 {
        let v = (px.round().max(1.0) as u32).min(max_v);
        if key.starts_with("output:") {
            v
        } else {
            v.saturating_add(63)
                .checked_div(64)
                .unwrap_or(1)
                .saturating_mul(64)
                .clamp(1, max_v)
        }
    };
    let size = [
        bucket(rect.width() * ppp, max_w),
        bucket(rect.height() * ppp, max_h),
    ];
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
        rect,
        ScenePaint {
            key,
            scene,
            size,
            format,
        },
    ));
}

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

pub fn window_spec(output: &lumap_core::project::Output, monitors: &[MonitorInfo]) -> WindowSpec {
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
pub struct OutputUiState {
    /// Handle interaction on the wall.
    pub handles: HandleState,
    /// Last pointer movement seen on this window.
    pub last_move: Instant,
    /// Last pointer position seen.
    pub last_pos: Option<egui::Pos2>,
    /// The scan pattern on screen, as a texture, keyed by the frame it came from.
    pub pattern: Option<(usize, egui::TextureHandle)>,
    /// The room's edges for the reveal, as a texture, keyed by the scan they came from.
    pub reveal: Option<(usize, egui::TextureHandle)>,
    /// Frames this window has been shown.
    pub frames: u32,
    /// Fullscreen has been asked for.
    pub fullscreen: bool,
    /// The frame it was asked for on.
    pub fullscreen_at: u32,
    /// Target monitor index + OS name last applied via `ViewportCommand::SetMonitor`.
    pub applied_monitor: Option<(usize, String)>,
    /// Whether this window was last configured borderless/always-on-top (`spec.locked`).
    pub applied_locked: bool,
    /// Focus was restored back to the root window after entering fullscreen.
    pub focus_restored: bool,
    /// Rendered inside an embedded egui window rather than an OS viewport (`egui_kittest`).
    pub embedded: bool,
}

impl Default for OutputUiState {
    fn default() -> Self {
        Self {
            handles: HandleState::default(),
            last_move: Instant::now(),
            last_pos: None,
            pattern: None,
            reveal: None,
            frames: 0,
            fullscreen: false,
            fullscreen_at: 0,
            applied_monitor: None,
            applied_locked: false,
            focus_restored: false,
            embedded: false,
        }
    }
}

/// True when the pointer has not moved for [`CURSOR_HIDE_AFTER`].
pub fn cursor_idle(state: &mut OutputUiState, pos: Option<egui::Pos2>, now: Instant) -> bool {
    if pos != state.last_pos {
        state.last_pos = pos;
        state.last_move = now;
    }
    now.duration_since(state.last_move) >= CURSOR_HIDE_AFTER
}

/// Draws a scan pattern pixel for pixel over the whole window.
fn paint_pattern(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: &str,
    frame: &Arc<lumap_sources::Frame>,
    cache: &mut Option<(usize, egui::TextureHandle)>,
) {
    let key = Arc::as_ptr(frame) as usize;
    if cache.as_ref().is_none_or(|(k, _)| *k != key) {
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [frame.width as usize, frame.height as usize],
            &frame.rgba,
        );
        let tex = ui.ctx().load_texture(
            format!("scan-pattern:{id}"),
            image,
            egui::TextureOptions::NEAREST,
        );
        *cache = Some((key, tex));
    }
    if let Some((_, tex)) = cache {
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
}

/// Draws one moment of the reveal over the whole window: what this projector's scan found, on
/// the real wall it was found on.
fn paint_reveal(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: &str,
    moment: reveal::Moment,
    scan: &Arc<ScanData>,
    controller: Option<[f32; 2]>,
    cache: &mut Option<(usize, egui::TextureHandle)>,
) {
    let key = Arc::as_ptr(scan) as usize;
    if cache.as_ref().is_none_or(|(k, _)| *k != key) {
        let glow = reveal::glow(&scan.edges, 960);
        if glow.width == 0 || glow.height == 0 {
            return;
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [glow.width as usize, glow.height as usize],
            &glow.data,
        );
        let tex = ui.ctx().load_texture(
            format!("scan-reveal:{id}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        *cache = Some((key, tex));
    }
    if let Some((_, tex)) = cache {
        let size = (scan.photo.width, scan.photo.height);
        let found = &scan.found;
        reveal::paint(
            ui.painter(),
            rect,
            moment,
            tex.id(),
            found,
            size,
            1.0,
            controller,
        );
    }
}

/// A ring where a tracked hand points, in normalised projector coordinates, with a filled
/// centre while it pinches.
fn draw_hand_cursor(
    painter: &egui::Painter,
    rect: egui::Rect,
    cursor: (lumap_core::geom::Vec2, bool),
) {
    let (p, pinching) = cursor;
    let at = egui::pos2(
        rect.min.x + p.x as f32 * rect.width(),
        rect.min.y + p.y as f32 * rect.height(),
    );
    let r = rect.height() * 0.018;
    painter.circle_stroke(at, r, egui::Stroke::new(3.0, crate::theme::SIGNAL));
    if pinching {
        painter.circle_filled(at, r * 0.45, crate::theme::SIGNAL);
    }
}

/// True when `output` is bound to a named physical monitor that is not currently connected.
pub fn waiting_for_monitor(output: &lumap_core::project::Output, monitors: &[MonitorInfo]) -> bool {
    output
        .placement
        .as_ref()
        .is_some_and(|p| !p.monitor.is_empty())
        && super::displays::placed_on_index(output, monitors).is_none()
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
    let ids = editor.open_outputs.clone();
    ui_state.retain(|k, _| ids.contains(k));
    let now = Instant::now();
    let identify = editor.identify_active(now);
    for id in ids {
        let Some(output) = editor.project.output(&id).cloned() else {
            editor.open_outputs.retain(|o| *o != id);
            continue;
        };
        // Never dump an AlwaysOnTop borderless window onto the operator's screen when an
        // assigned physical projector is unplugged mid-show; wait to reattach when it returns.
        if waiting_for_monitor(&output, monitors) {
            ui_state.remove(&id);
            continue;
        }
        let spec = window_spec(&output, monitors);
        let target_mon = super::displays::placed_on_index(&output, monitors);
        let root_ppp = ctx.pixels_per_point();
        let state_snapshot = ui_state.get(&id);
        let was_embedded = state_snapshot.is_some_and(|s| s.embedded);
        let already_fs = state_snapshot.is_some_and(|s| s.fullscreen && spec.fullscreen);
        if state_snapshot.is_some_and(|s| s.applied_locked != spec.locked) {
            ui_state.remove(&id);
        }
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
            let state = ui_state.entry(id.clone()).or_default();
            state.frames = state.frames.saturating_add(1);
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
        let scene = if scan.is_some() || beacon_running {
            None
        } else {
            editor.output_scene(&id)
        };
        // After a scan lands, its projectors draw what it found over the show for a moment.
        let revealed = editor
            .reveal
            .as_ref()
            .filter(|r| !editor.project.blackout && scan.is_none() && r.covers(&id))
            .and_then(|r| r.at(now))
            .zip(editor.scans.get(&id));
        let reveal_controller = editor
            .project
            .game
            .controller_location
            .as_ref()
            .and_then(|loc| reveal::controller_on_projector(loc, &id));
        let hand = editor.hand_cursor.get(&id).copied();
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
        state.handles.grid = 0;
        let editing = !editor.project.blackout
            && !editor.show_mode
            && editor.edit_on_wall
            && scan.is_none()
            && revealed.is_none();
        let mut child_escape = false;
        let mut child_blackout = false;
        let mut child_go = false;
        let mut child_close_all = false;
        let mut child_game_input: Option<lumap_core::arcade::ArcadeInput> = None;
        let mut child_ppp = 1.0f32;
        ctx.show_viewport_immediate(viewport_id, builder, |ui, class| {
            let rect = ui.max_rect();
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
            if let Some((true, frame)) = &scan {
                paint_pattern(ui, rect, &id, frame, &mut state.pattern);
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
            if let Some((moment, found)) = &revealed {
                paint_reveal(
                    ui,
                    rect,
                    &id,
                    *moment,
                    found,
                    reveal_controller,
                    &mut state.reveal,
                );
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
            if !editor.project.blackout {
                if let Some(p) = hand {
                    draw_hand_cursor(ui.painter(), rect, p);
                }
            }
            if !editor.project.blackout && scan.is_none() && !beacon_running && revealed.is_none() {
                if let Some((bridge, mix)) = super::light_bridge::active_for_output(editor, &id) {
                    super::light_bridge::paint(ui.painter(), rect, &bridge, mix);
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(16));
                }
                if let Some((rem, total, msg)) = editor.countdown_remaining(editor.sources.time()) {
                    draw_countdown(ui.painter(), rect, rem, total, msg);
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(16));
                } else if let Some((msg, accent, alpha)) = editor.active_wall_toast(now) {
                    draw_wall_toast(ui.painter(), rect, msg, accent, alpha);
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(16));
                }
            }
            if editing {
                let response = ui.allocate_rect(rect, Sense::click_and_drag());
                let map = Mapping { rect };
                state.handles.grid = grid;
                handles::interact(ui, editor, &mut state.handles, &response, &map, &id);
            }
            if identify && scan.is_none() && !editor.project.blackout {
                handles::draw_identify(ui.painter(), rect, &id, output.width, output.height, index);
            }
            let pos = ui.input(|i| i.pointer.hover_pos());
            if cursor_idle(state, pos, now) || editor.show_mode {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
            let info = ui.input(|i| i.viewport().clone());
            close = info.close_requested();
            state.embedded = class != egui::ViewportClass::Immediate;
            child_ppp = if state.embedded {
                1.0
            } else {
                ui.ctx().pixels_per_point()
            };
            ui.input_mut(|i| {
                let shift_cmd = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
                if i.consume_key(shift_cmd, egui::Key::D) {
                    child_close_all = true;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                    child_escape = true;
                }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::B) {
                    child_blackout = true;
                }
                if editor.builtin_game_active() {
                    let launch = i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::W);
                    let restart = i.consume_key(egui::Modifiers::NONE, egui::Key::R);
                    let left = i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::A);
                    let right = i.key_down(egui::Key::ArrowRight) || i.key_down(egui::Key::D);
                    if launch || restart || left || right {
                        child_game_input = Some(lumap_core::arcade::ArcadeInput {
                            left,
                            right,
                            axis_x: 0.0,
                            launch,
                            restart,
                            pointer_x: None,
                        });
                    }
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Space) {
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
            editor.open_outputs.clear();
            editor.status = "Closed all projector windows (Ctrl+Shift+D).".into();
        }
        if child_escape {
            if !editor.show_mode && editor.builtin_game_active() {
                editor.stop_builtin_game();
            } else {
                editor.press_escape(now, Duration::from_secs(2));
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
            editor.tick_builtin_game(now, gi);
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
        if need_fill_repaint {
            ctx.request_repaint();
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
}

/// Renders a dark-glass notification banner along the top edge of an active projector window.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn draw_wall_toast(
    painter: &egui::Painter,
    rect: egui::Rect,
    text: &str,
    accent: [u8; 3],
    alpha: f32,
) {
    let a = (alpha.clamp(0.0, 1.0) * 235.0).round() as u8;
    if a == 0 || rect.width() < 80.0 {
        return;
    }
    let font = egui::FontId::proportional((rect.height() * 0.026).clamp(14.0, 26.0));
    let pad = egui::vec2(18.0, 10.0);
    let max_text_w = (rect.width() * 0.72 - pad.x * 2.0)
        .max(rect.width() - 60.0)
        .max(80.0);
    let galley = painter.layout(
        text.to_string(),
        font,
        egui::Color32::from_rgba_unmultiplied(245, 245, 248, a),
        max_text_w,
    );
    let box_size = galley.size() + pad * 2.0;
    let max_w = (rect.width() - 24.0).max(box_size.x.min(rect.width() * 0.78));
    let pill = egui::Rect::from_center_size(
        egui::pos2(
            rect.center().x,
            rect.min.y + rect.height() * 0.08 + box_size.y * 0.5,
        ),
        egui::vec2(box_size.x.min(max_w), box_size.y),
    );
    painter.rect_filled(
        pill,
        egui::CornerRadius::same(12),
        egui::Color32::from_rgba_unmultiplied(12, 12, 16, a),
    );
    painter.rect_stroke(
        pill,
        egui::CornerRadius::same(12),
        egui::Stroke::new(
            2.0,
            egui::Color32::from_rgba_unmultiplied(accent[0], accent[1], accent[2], a),
        ),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        pill.min + pad,
        galley,
        egui::Color32::from_rgba_unmultiplied(245, 245, 248, a),
    );
}

/// Renders a dark-backdrop pre-show countdown ring + remaining seconds on projector outputs.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn draw_countdown(
    painter: &egui::Painter,
    rect: egui::Rect,
    remaining_secs: f64,
    total_secs: f64,
    message: &str,
) {
    if rect.width() < 80.0 || rect.height() < 60.0 {
        return;
    }
    painter.rect_filled(
        rect,
        0.0,
        egui::Color32::from_rgba_unmultiplied(8, 10, 9, 210),
    );
    let c = rect.center();
    let r = (rect.height() * 0.16).clamp(24.0, 96.0);
    painter.circle_stroke(
        c,
        r,
        egui::Stroke::new((r * 0.11).max(3.0), egui::Color32::from_rgb(38, 44, 41)),
    );
    let frac = (remaining_secs / total_secs.max(0.1)).clamp(0.0, 1.0);
    let segs = 48usize;
    let lit_segs = ((frac * segs as f64).round() as usize).min(segs);
    if lit_segs > 0 {
        let pts: Vec<egui::Pos2> = (0..=lit_segs)
            .map(|i| {
                let a =
                    -std::f32::consts::FRAC_PI_2 + (i as f32 / segs as f32) * std::f32::consts::TAU;
                egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())
            })
            .collect();
        painter.add(egui::Shape::line(
            pts,
            egui::Stroke::new((r * 0.12).max(3.5), crate::theme::SIGNAL),
        ));
    }
    let digits = format!("{}", remaining_secs.ceil().max(0.0) as u32);
    painter.text(
        c,
        egui::Align2::CENTER_CENTER,
        digits,
        egui::FontId::proportional((r * 0.95).max(20.0)),
        egui::Color32::WHITE,
    );
    if !message.is_empty() {
        painter.text(
            egui::pos2(c.x, c.y + r + (rect.height() * 0.05).max(18.0)),
            egui::Align2::CENTER_TOP,
            message,
            egui::FontId::proportional((rect.height() * 0.038).clamp(14.0, 32.0)),
            crate::theme::SIGNAL,
        );
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::{Output, Placement};

    fn output(placement: Option<Placement>) -> Output {
        Output {
            id: "o".into(),
            width: 1920,
            height: 1080,
            enabled: true,
            blend: lumap_core::blend::EdgeBlend::none(),
            color: lumap_core::project::ColorAdjust::default(),
            placement,
            overlay: None,
            scan: None,
        }
    }

    #[test]
    fn a_fullscreen_window_is_told_it_has_no_frame_for_a_few_frames_after() {
        assert!(!fills_the_display(false, false, 5), "not fullscreen");
        assert!(
            !fills_the_display(true, true, 0),
            "the frame it is asked for"
        );
        assert!(fills_the_display(true, false, 1));
        assert!(fills_the_display(true, false, FILL_FRAMES));
        assert!(
            !fills_the_display(true, false, FILL_FRAMES + 1),
            "then left alone"
        );
    }

    #[test]
    fn cursor_hides_after_idle_and_returns_on_movement() {
        let mut s = OutputUiState::default();
        let t = Instant::now();
        assert!(!cursor_idle(&mut s, Some(egui::Pos2::new(1.0, 1.0)), t));
        assert!(cursor_idle(
            &mut s,
            Some(egui::Pos2::new(1.0, 1.0)),
            t + Duration::from_secs(3)
        ));
        assert!(!cursor_idle(
            &mut s,
            Some(egui::Pos2::new(2.0, 1.0)),
            t + Duration::from_secs(3)
        ));
        assert!(
            !cursor_idle(&mut s, None, t + Duration::from_secs(4)),
            "leaving the window counts as movement"
        );
    }

    #[test]
    fn placed_outputs_are_locked_full_size_windows() {
        let monitors = vec![MonitorInfo {
            name: "m".into(),
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 2.0,
        }];
        let spec = window_spec(
            &output(Some(Placement {
                monitor: "m".into(),
                x: 1920,
                y: 0,
            })),
            &monitors,
        );
        // On a connected display: fullscreen there, opened a quarter of the way in.
        assert_eq!(
            spec,
            WindowSpec {
                pos: Some([1200.0, 135.0]),
                size: [960.0, 540.0],
                locked: true,
                fullscreen: true,
            }
        );
        // Windows renumbered the display: the one that starts where it started is it.
        let renamed = window_spec(
            &output(Some(Placement {
                monitor: "renumbered".into(),
                x: 1920,
                y: 0,
            })),
            &monitors,
        );
        assert!(renamed.fullscreen, "{renamed:?}");
        // A display that is not connected: the window keeps the saved place and size.
        let spec = window_spec(
            &output(Some(Placement {
                monitor: "gone".into(),
                x: 3840,
                y: 0,
            })),
            &monitors,
        );
        assert!(spec.locked && !spec.fullscreen);
        // Placed by the first display's scale (2.0), as no display holds the point.
        assert_eq!(spec.pos, Some([1920.0, 0.0]));
        let spec = window_spec(
            &output(Some(Placement {
                monitor: String::new(),
                x: 10,
                y: 10,
            })),
            &[],
        );
        assert_eq!(spec.pos, Some([10.0, 10.0]));
        assert!(spec.locked);
    }

    #[test]
    fn unplaced_outputs_are_small_previews() {
        let spec = window_spec(&output(None), &[]);
        assert_eq!(
            spec,
            WindowSpec {
                pos: None,
                size: [480.0, 270.0],
                locked: false,
                fullscreen: false,
            }
        );
        let mut tall = output(None);
        tall.width = 100;
        tall.height = 1000;
        assert_eq!(window_spec(&tall, &[]).size[1], 4800.0);
    }

    fn mon(name: &str, x: i32, y: i32, width: u32, height: u32, scale: f64) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x,
            y,
            width,
            height,
            scale,
        }
    }

    #[test]
    fn initial_pos_for_root_scale_handles_mixed_dpi_and_negative_monitors() {
        let proj = mon(r"\\.\DISPLAY2", 1920, 0, 1920, 1080, 1.0);
        // Root window on 150% DPI laptop: physical 2400 = 1600 logical points.
        let p = initial_pos_for_root_scale(&proj, 1.5);
        assert!((p[0] - 1600.0).abs() < 1e-3 && (p[1] - 180.0).abs() < 1e-3);
        let left_of_primary = mon(r"\\.\DISPLAY3", -1280, -100, 1280, 720, 1.0);
        let p2 = initial_pos_for_root_scale(&left_of_primary, 1.25);
        assert!((p2[0] - (-960.0 / 1.25)).abs() < 1e-3 && (p2[1] - (80.0 / 1.25)).abs() < 1e-3);
    }

    #[test]
    fn waiting_for_monitor_detects_unplugged_named_display_without_triggering_floating() {
        let monitors = [mon(r"\\.\DISPLAY1", 0, 0, 1920, 1080, 1.5)];
        let unplugged = output(Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        }));
        assert!(waiting_for_monitor(&unplugged, &monitors));
        assert!(!waiting_for_monitor(&output(None), &monitors));
    }
}
