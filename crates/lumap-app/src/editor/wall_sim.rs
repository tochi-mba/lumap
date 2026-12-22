//! Offline Simulated Wall Mini-Window: Floating `PiP` + Detached Native OS Window so operators
//! can preview scanned rooms, test Midnight vs Daylight, play Room Breaker, rehearse Show Mode,
//! and test Room FX without a physical projector plugged in.

mod bar;

use super::canvas::{CanvasState, CanvasView};
use super::outputs::waiting_for_monitor;
use super::panels::steps::map_views::{view_norm_to_projector_norm_with, SeenFrom};
use super::panels::Actions;
use super::wall_sim_paint::{
    paint_contents, resolve_aspect, view_uv_to_projector_uv, CachedStaticScan,
};
use super::{Editor, LumapApp, MonitorInfo};
use crate::settings::{WallSimHost, WallSimModeSetting, WallSimSettings};
use crate::theme::{PANEL, SIGNAL};
use eframe::egui::{self, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumap_core::game::ControllerLocation;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// Viewpoint targeted inside the Offline Simulated Wall Mini-Window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WallSimView {
    /// Automatically follow the editor canvas projector or camera viewpoint.
    #[default]
    FollowCanvas,
    /// Unified Room Camera Space blending all scanned projectors onto the real room photo.
    AllProjectors(SeenFrom),
    /// Single projector-eye wall photo or raw projector output.
    SingleProjector(String),
}

/// Interactive offline camera/shadow simulator tool when dragging inside the mini-window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SimTouchMode {
    /// Normal inspection / Game Mode paddle / Split Wipe interaction.
    #[default]
    Off,
    /// Synthesize a soft person/hand shadow mask on drag (tests Snow, Bounce, `ShadowFill`).
    ShadowBlob,
    /// Synthesize a tracked light pen spot on drag (tests Paint Light mode).
    LightSpot,
}

impl SimTouchMode {
    const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::ShadowBlob => "Shadow",
            Self::LightSpot => "Spot",
        }
    }

    const fn next(self) -> Self {
        match self {
            Self::Off => Self::ShadowBlob,
            Self::ShadowBlob => Self::LightSpot,
            Self::LightSpot => Self::Off,
        }
    }
}

/// Person dimensions and position for the `SimTouchMode::ShadowBlob` drag simulator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimPerson {
    /// Person height in metres (`0.8..=2.1`).
    pub height_m: f32,
    /// Distance in front of the wall in metres (`0.15..=2.6`).
    pub distance_m: f32,
    /// Active normalized drag position `[u, v]` inside the simulated picture.
    pub pos_uv: Option<[f32; 2]>,
}

impl Default for SimPerson {
    fn default() -> Self {
        Self {
            height_m: 1.70,
            distance_m: 1.00,
            pos_uv: None,
        }
    }
}

/// Ephemeral runtime state for the Offline Simulated Wall Mini-Window.
pub struct WallSimState {
    /// True while the Mini-Window is visible.
    pub open: bool,
    /// True when Embedded `PiP` is collapsed to its compact title bar.
    pub collapsed: bool,
    /// Active camera or projector viewpoint inside the Mini-Window.
    pub view: WallSimView,
    /// Normalized split divider position (`0.05..=0.95`).
    pub split_x: f32,
    /// Vertical divider (`true`) vs horizontal divider (`false`).
    pub split_vertical: bool,
    /// Viewport zoom (`1.0..=8.0`).
    pub zoom: f32,
    /// Viewport pan offset in points.
    pub pan: Vec2,
    /// Offline shadow / spot pointer simulator tool.
    pub sim_touch_mode: SimTouchMode,
    /// Height, distance and drag position of the simulated person in the beam.
    pub sim_person: SimPerson,
    /// Current offline pointer payload forwarded to `room::Runtime` when dragging.
    pub sim_pointer: Option<(String, [f32; 2], bool)>,
    /// Prompt dismissal key (`Some("")` = untitled, `Some(path)` = project) for unplugged prompt.
    pub prompt_dismissed_for: Option<String>,
    /// Cached reveal edge glow texture for scan reveals inside the mini-window.
    pub(super) reveal_tex: Option<(usize, egui::TextureHandle)>,
    /// Static GPU source buffer cache keyed by scan pointers + viewpoint.
    pub(super) static_cache: Option<(u64, Arc<CachedStaticScan>)>,
    /// Dragging embedded `PiP` top-left position.
    pip_pos: Option<Pos2>,
    /// Current embedded `PiP` size.
    pip_size: Vec2,
    /// Height of the controls under the picture, measured last frame: they wrap onto more rows
    /// in a narrow window, and the picture gets what is left.
    bar_h: f32,
    /// Height of everything in the embedded `PiP` but the picture (title, controls, frame),
    /// measured last frame.
    chrome_h: f32,
}

impl Default for WallSimState {
    fn default() -> Self {
        Self {
            open: false,
            collapsed: false,
            view: WallSimView::FollowCanvas,
            split_x: 0.5,
            split_vertical: true,
            zoom: 1.0,
            pan: Vec2::ZERO,
            sim_touch_mode: SimTouchMode::Off,
            sim_person: SimPerson::default(),
            sim_pointer: None,
            prompt_dismissed_for: None,
            reveal_tex: None,
            static_cache: None,
            pip_pos: None,
            pip_size: egui::vec2(460.0, 350.0),
            bar_h: DEFAULT_BAR_H,
            chrome_h: DEFAULT_BAR_H + 40.0,
        }
    }
}

/// The controls' height before they have been measured: three rows of them.
const DEFAULT_BAR_H: f32 = 100.0;
/// The embedded `PiP` is never narrower than this: below it the controls take more rows than
/// the picture has height.
const MIN_PIP_W: f32 = 300.0;
/// The picture is never squeezed below this height in the embedded `PiP`.
const MIN_PIP_PICTURE_H: f32 = 80.0;
/// Side of the square resize grip in the embedded `PiP`'s corner.
const GRIP: f32 = 16.0;

impl WallSimState {
    /// Resolves `FollowCanvas` dynamically to `AllProjectors` or `SingleProjector`.
    #[must_use]
    pub fn effective_view(&self, editor: &Editor, canvas: &CanvasState) -> WallSimView {
        match &self.view {
            WallSimView::AllProjectors(_) | WallSimView::SingleProjector(_) => self.view.clone(),
            WallSimView::FollowCanvas => {
                let has_scans = !editor.scans.ready().is_empty();
                if canvas.view == CanvasView::WholeRoom && has_scans {
                    WallSimView::AllProjectors(canvas.seen_from.clone())
                } else {
                    let id = canvas
                        .output
                        .clone()
                        .filter(|id| editor.project.output(id).is_some())
                        .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
                        .unwrap_or_default();
                    if has_scans && editor.scans.get(&id).is_some() {
                        WallSimView::AllProjectors(SeenFrom::MainCamera)
                    } else {
                        WallSimView::SingleProjector(id)
                    }
                }
            }
        }
    }

    fn sync_from_settings(&mut self, cfg: &WallSimSettings) {
        if let Some([_, _, w, h]) = cfg.pip_rect {
            if w >= 240.0 && h >= 150.0 {
                self.pip_size = egui::vec2(w, h);
            }
        }
    }
}

/// Key identifying the active show path (empty string for untitled) for prompt dismissal.
#[must_use]
pub fn prompt_project_key(path: Option<&Path>) -> String {
    path.map_or_else(String::new, |p| p.to_string_lossy().into_owned())
}

/// True when a scanned project is open without connected projector displays and Wall Sim is closed.
#[must_use]
pub fn should_prompt_wall_sim(
    editor: &Editor,
    monitors: &[MonitorInfo],
    wall_sim: &WallSimState,
) -> bool {
    if wall_sim.open || editor.scans.ready().is_empty() {
        return false;
    }
    let key = prompt_project_key(editor.path.as_deref());
    if wall_sim.prompt_dismissed_for.as_deref() == Some(key.as_str()) {
        return false;
    }
    let enabled: Vec<_> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .collect();
    if enabled.is_empty() {
        return false;
    }
    monitors.len() <= 1
        || enabled.iter().any(|o| {
            waiting_for_monitor(o, monitors) || super::displays::placed_on(o, monitors).is_none()
        })
}

impl LumapApp {
    /// Renders the Offline Simulated Wall Mini-Window (Embedded `PiP` or Detached OS Viewport).
    pub(crate) fn show_wall_sim(
        &mut self,
        ctx: &egui::Context,
        now: Instant,
        actions: &mut Actions,
    ) {
        if !self.wall_sim.open {
            self.wall_sim.sim_pointer = None;
            self.wall_sim.sim_person.pos_uv = None;
            return;
        }
        self.wall_sim.sync_from_settings(&self.settings.wall_sim);
        // Let go of after the projector windows (see `texture_hold`).
        if self.settings.wall_sim.host == WallSimHost::DetachedViewport {
            self.textures.hold(ctx);
        }
        let settings_changed = match self.settings.wall_sim.host {
            WallSimHost::EmbeddedPip => show_embedded_pip(
                ctx,
                &mut self.editor,
                &mut self.canvas,
                &mut self.wall_sim,
                &mut self.settings.wall_sim,
                self.surface_format,
                now,
                actions,
            ),
            WallSimHost::DetachedViewport => show_detached_viewport(
                ctx,
                &mut self.editor,
                &mut self.canvas,
                &mut self.wall_sim,
                &mut self.settings.wall_sim,
                self.surface_format,
                now,
                actions,
            ),
        };
        if settings_changed {
            self.settings.save();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_embedded_pip(
    ctx: &egui::Context,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    surface_format: wgpu::TextureFormat,
    now: Instant,
    actions: &mut Actions,
) -> bool {
    let vp = ctx.content_rect();
    let top_pad = crate::theme::TOKENS.top_bar_height + 6.0;
    let bot_pad = 30.0;
    let min_w = MIN_PIP_W;
    let min_h = if state.collapsed {
        30.0
    } else {
        (state.chrome_h + MIN_PIP_PICTURE_H).max(150.0)
    };
    let max_w = (vp.width() * 0.85).max(min_w);
    let max_h = ((vp.height() - top_pad - bot_pad) * 0.85).max(min_h);

    let size = egui::vec2(
        state.pip_size.x.clamp(min_w, max_w),
        if state.collapsed {
            30.0
        } else {
            state.pip_size.y.clamp(min_h, max_h)
        },
    );
    let default_pos = Pos2::new(vp.max.x - size.x - 16.0, vp.max.y - size.y - bot_pad);
    let mut pos = state.pip_pos.unwrap_or(default_pos);
    pos.x = pos.x.clamp(
        vp.min.x + 8.0,
        (vp.max.x - size.x - 8.0).max(vp.min.x + 8.0),
    );
    pos.y = pos.y.clamp(
        vp.min.y + top_pad,
        (vp.max.y - size.y - bot_pad).max(vp.min.y + top_pad),
    );

    let mut changed = false;
    egui::Area::new(egui::Id::unique("lumap-wall-sim-pip"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.2, SIGNAL))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(size.x - 12.0);
                    let header_resp = header_strip(ui, editor, state, actions, true);
                    if header_resp.dragged() {
                        pos += header_resp.drag_delta();
                        // Corner magnetism within 14 px of canvas safe bounds.
                        if (pos.x - (vp.max.x - size.x - 12.0)).abs() < 14.0 {
                            pos.x = vp.max.x - size.x - 12.0;
                        }
                        if (pos.y - (vp.max.y - size.y - bot_pad)).abs() < 14.0 {
                            pos.y = vp.max.y - size.y - bot_pad;
                        }
                    }
                    if state.collapsed {
                        return None;
                    }
                    // The picture gets the height the title and the controls left last frame.
                    let canvas_h = (size.y - state.chrome_h).max(MIN_PIP_PICTURE_H);
                    let (sim_rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), canvas_h),
                        Sense::hover(),
                    );
                    changed |= render_and_interact(
                        ui,
                        sim_rect,
                        editor,
                        canvas,
                        state,
                        cfg,
                        surface_format,
                        now,
                    );
                    changed |= bar::bottom_micro_bar(ui, editor, canvas, state, cfg);
                    if state.sim_touch_mode == SimTouchMode::ShadowBlob {
                        sim_person_strip(ui, &mut state.sim_person);
                    }
                    Some(canvas_h)
                });
            // The grip is drawn in the window's own layer, last, so it stays on top of the
            // window's contents: a layer of its own would end up underneath as soon as the
            // window is clicked, because a click brings the clicked layer to the front.
            if let Some(canvas_h) = frame.inner {
                let outer = frame.response.rect;
                state.chrome_h = outer.height() - canvas_h;
                changed |= embedded_resize_grip(
                    ui,
                    outer,
                    editor,
                    canvas,
                    state,
                    cfg,
                    (pos, size),
                    (min_w, max_w, min_h, max_h),
                );
            }
        });
    state.pip_pos = Some(pos);
    changed
}

/// The corner you drag to resize the embedded `PiP`: a resize cursor over it, a name for screen
/// readers, and a tooltip that says what Shift does.
#[allow(clippy::too_many_arguments)]
fn embedded_resize_grip(
    ui: &egui::Ui,
    outer: Rect,
    editor: &Editor,
    canvas: &CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    (pos, mut size): (Pos2, Vec2),
    (min_w, max_w, min_h, max_h): (f32, f32, f32, f32),
) -> bool {
    let grip_rect = Rect::from_min_max(outer.max - egui::vec2(GRIP, GRIP), outer.max);
    let grip = ui
        .interact(
            grip_rect,
            ui.make_persistent_id("wall-sim-resize-grip"),
            Sense::drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeNwSe)
        .on_hover_text(if cfg.aspect_locked {
            "Drag to resize. Hold Shift to change the shape too."
        } else {
            "Drag to resize."
        });
    grip.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, "Resize Simulated Wall")
    });
    let colour = if grip.hovered() || grip.dragged() {
        SIGNAL
    } else {
        crate::theme::MUTED
    };
    for inset in [4.0, 8.0] {
        ui.painter().line_segment(
            [
                grip_rect.max - egui::vec2(GRIP - inset, 3.0),
                grip_rect.max - egui::vec2(3.0, GRIP - inset),
            ],
            Stroke::new(1.5, colour),
        );
    }
    if !grip.dragged() {
        return false;
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
    size += grip.drag_delta();
    if cfg.aspect_locked && !ui.input(|i| i.modifiers.shift) {
        let aspect = resolve_aspect(editor, canvas, state);
        size.y = (size.x / aspect + state.chrome_h).clamp(min_h, max_h);
    }
    size.x = size.x.clamp(min_w, max_w);
    size.y = size.y.clamp(min_h, max_h);
    state.pip_size = size;
    cfg.pip_rect = Some([pos.x, pos.y, size.x, size.y]);
    true
}

#[allow(clippy::too_many_arguments)]
fn show_detached_viewport(
    ctx: &egui::Context,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    surface_format: wgpu::TextureFormat,
    now: Instant,
    actions: &mut Actions,
) -> bool {
    let mut changed = false;
    let mut builder = egui::ViewportBuilder::default()
        .with_title("lumap - Simulated Wall")
        .with_decorations(true)
        .with_resizable(true)
        .with_taskbar(true)
        .with_inner_size(cfg.detached_size)
        // Tall enough for the controls on four rows, which is what they take at this width.
        .with_min_inner_size([320.0, 280.0])
        .with_window_level(if cfg.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        });
    if let Some(p) = cfg.detached_pos {
        builder = builder.with_position(p);
    }
    let vp_id = egui::ViewportId::from_hash_of("lumap-wall-sim");
    ctx.show_viewport_immediate(vp_id, builder, |ui, class| {
        if ui.input(|i| i.viewport().close_requested()) {
            state.open = false;
            return;
        }
        if class != egui::ViewportClass::Immediate {
            let mut open = state.open;
            egui::Window::new("Simulated Wall")
                .id(egui::Id::unique("lumap-wall-sim-detached-fallback"))
                .open(&mut open)
                .default_size(cfg.detached_size)
                .resizable(true)
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    changed |= detached_contents(
                        ui,
                        editor,
                        canvas,
                        state,
                        cfg,
                        surface_format,
                        now,
                        actions,
                    );
                });
            if !open {
                state.open = false;
            }
            return;
        }
        // Its keys come here while it is in front, not to the editor.
        if editor.show_mode && ui.input_mut(super::shortcuts::take_blackout) {
            let clock = editor.sources.time();
            editor.toggle_blackout(clock);
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(PANEL)
                    .inner_margin(egui::Margin::same(6)),
            )
            .show(ui, |ui| {
                changed |=
                    detached_contents(ui, editor, canvas, state, cfg, surface_format, now, actions);
            });
    });
    changed
}

#[allow(clippy::too_many_arguments)]
fn detached_contents(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    surface_format: wgpu::TextureFormat,
    now: Instant,
    actions: &mut Actions,
) -> bool {
    let mut changed = false;
    header_strip(ui, editor, state, actions, false);
    // The picture gets the height the controls left last frame.
    let canvas_h = (ui.available_height() - state.bar_h).max(110.0);
    let (sim_rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), canvas_h), Sense::hover());
    changed |= render_and_interact(
        ui,
        sim_rect,
        editor,
        canvas,
        state,
        cfg,
        surface_format,
        now,
    );
    changed |= bar::bottom_micro_bar(ui, editor, canvas, state, cfg);
    if state.sim_touch_mode == SimTouchMode::ShadowBlob {
        sim_person_strip(ui, &mut state.sim_person);
    }
    state.bar_h = ui.min_rect().bottom() - sim_rect.bottom();
    changed
}

fn header_strip(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut WallSimState,
    actions: &mut Actions,
    embedded: bool,
) -> egui::Response {
    let mut title_rect = Rect::NOTHING;
    ui.horizontal(|ui| {
        let title_resp = ui.label(
            RichText::new("Simulated Wall")
                .strong()
                .small()
                .color(SIGNAL),
        );
        title_rect = title_resp.rect;
        if editor.stage.wall_held {
            crate::theme::pill_tone(ui, "HELD", crate::theme::PillTone::Warning);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Close").clicked() {
                actions.open_wall_sim = Some(false);
            }
            if embedded {
                if ui
                    .small_button("Pop out")
                    .on_hover_text("Detach into native OS window")
                    .clicked()
                {
                    actions.wall_sim_toggle_host = true;
                }
                if ui
                    .small_button(if state.collapsed { "Expand" } else { "Min" })
                    .clicked()
                {
                    state.collapsed = !state.collapsed;
                }
            } else if ui
                .small_button("Dock")
                .on_hover_text("Dock as floating editor PiP")
                .clicked()
            {
                actions.wall_sim_toggle_host = true;
            }
        });
    });
    ui.interact(
        title_rect,
        ui.make_persistent_id(("wall-sim-hdr", embedded)),
        Sense::drag(),
    )
}

#[allow(clippy::too_many_arguments)]
fn render_and_interact(
    ui: &mut egui::Ui,
    rect: Rect,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    surface_format: wgpu::TextureFormat,
    now: Instant,
) -> bool {
    let view_rect = paint_contents(ui, rect, editor, canvas, state, cfg, surface_format, now);
    let resp = ui.interact(
        rect,
        ui.make_persistent_id("wall-sim-viewport"),
        Sense::click_and_drag(),
    );
    let eff = state.effective_view(editor, canvas);
    // In Wipe a drag in the picture moves the divider, so the touch simulator would never see
    // one: it is switched off there, and its button says why.
    if !bar::touch_sim_available(cfg.mode) && state.sim_touch_mode != SimTouchMode::Off {
        state.sim_touch_mode = SimTouchMode::Off;
        state.sim_pointer = None;
        state.sim_person.pos_uv = None;
    }

    if let Some(pos) = resp.hover_pos().filter(|p| view_rect.contains(*p)) {
        let u = ((pos.x - view_rect.min.x) / view_rect.width().max(1.0)).clamp(0.0, 1.0);
        let v = ((pos.y - view_rect.min.y) / view_rect.height().max(1.0)).clamp(0.0, 1.0);

        if let Some(id) = super::lamp_marks::placing(editor) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if resp.clicked() {
                pin_virtual_controller(editor, &eff, [u, v], &id);
            }
        } else if editor.builtin_game_active() {
            editor.game.last_manual_input = Some(now);
            // For the frame's one step of the game, not a second step of its own.
            editor.queue_game_input(lumap_core::arcade::ArcadeInput {
                launch: resp.clicked(),
                pointer_x: Some(u),
                pointer_y: Some(v),
                ..Default::default()
            });
        } else if cfg.mode == WallSimModeSetting::SplitWipeCompare && resp.dragged() {
            let axis = if state.split_vertical { u } else { v };
            state.split_x = axis.clamp(0.05, 0.95);
        } else if state.sim_touch_mode != SimTouchMode::Off
            && (resp.dragged() || resp.is_pointer_button_down_on())
        {
            let is_spot = state.sim_touch_mode == SimTouchMode::LightSpot;
            state.sim_person.pos_uv = (!is_spot).then_some([u, v]);
            state.sim_pointer = view_uv_to_projector_uv(editor, &eff, [u, v])
                .map(|(proj, puv)| (proj, puv, is_spot));
        } else {
            state.sim_pointer = None;
            state.sim_person.pos_uv = None;
        }
    } else if !resp.is_pointer_button_down_on() {
        state.sim_pointer = None;
        state.sim_person.pos_uv = None;
    }

    if state.sim_touch_mode == SimTouchMode::ShadowBlob {
        if let Some(uv) = state.sim_person.pos_uv {
            paint_sim_person(
                &ui.painter_at(view_rect),
                view_rect,
                &eff,
                state.sim_person,
                uv,
            );
        }
    }

    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            state.zoom = (state.zoom * (1.0 + scroll * 0.002)).clamp(1.0, 8.0);
        }
    }
    if resp.dragged_by(egui::PointerButton::Middle) {
        state.pan += resp.drag_delta();
    }
    if resp.double_clicked() {
        state.zoom = 1.0;
        state.pan = Vec2::ZERO;
    }

    let mut changed = false;
    let ctx_uv = resp.hover_pos().map(|p| {
        [
            ((p.x - view_rect.min.x) / view_rect.width().max(1.0)).clamp(0.0, 1.0),
            ((p.y - view_rect.min.y) / view_rect.height().max(1.0)).clamp(0.0, 1.0),
        ]
    });
    resp.context_menu(|ui| {
        changed |= bar::context_menu_items(ui, editor, state, cfg, &eff, ctx_uv);
    });
    changed
}

/// Puts the lamp `id` (empty: the controller that does everything) where `uv` of the picture
/// is.
pub(super) fn pin_virtual_controller(
    editor: &mut Editor,
    view: &WallSimView,
    uv: [f32; 2],
    id: &str,
) {
    let pt = lumap_core::geom::Vec2::new(f64::from(uv[0]), f64::from(uv[1]));
    let loc = match view {
        WallSimView::AllProjectors(seen) => {
            let viewpoints = &editor.project.viewpoints;
            let on = editor
                .project
                .outputs
                .iter()
                .filter(|o| o.enabled)
                .find_map(|o| {
                    let scan = editor.scans.get(&o.id)?;
                    let p = view_norm_to_projector_norm_with(&scan, seen, pt, viewpoints)?;
                    Some((o.id.clone(), p))
                });
            on.map_or_else(
                || ControllerLocation {
                    camera_pos: [pt.x, pt.y],
                    projector: None,
                    projector_pos: None,
                    stage_pos: [pt.x, pt.y],
                    surface_id: None,
                    confidence: 1.0,
                    by_hand: true,
                },
                |(output, p)| super::lamp_marks::place_on(editor, &output, p),
            )
        }
        WallSimView::SingleProjector(output) => super::lamp_marks::place_on(editor, output, pt),
        WallSimView::FollowCanvas => return,
    };
    super::lamp_marks::put(editor, id, loc);
}

fn sim_person_strip(ui: &mut egui::Ui, person: &mut SimPerson) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().slider_width = 64.0;
        ui.label(RichText::new("Height").weak().small());
        let h_slider = ui
            .add(egui::Slider::new(&mut person.height_m, 0.8..=2.1).suffix(" m"))
            .on_hover_text("Height of the simulated person standing in the beam.");
        h_slider.widget_info(|| {
            egui::WidgetInfo::slider(true, f64::from(person.height_m), "Simulated person height")
        });
        ui.label(RichText::new("Distance").weak().small());
        let d_slider = ui
            .add(egui::Slider::new(&mut person.distance_m, 0.15..=2.6).suffix(" m"))
            .on_hover_text("How far in front of the wall the simulated person stands.");
        d_slider.widget_info(|| {
            egui::WidgetInfo::slider(
                true,
                f64::from(person.distance_m),
                "Simulated person distance",
            )
        });
    });
}

fn paint_sim_person(
    painter: &egui::Painter,
    rect: Rect,
    view: &WallSimView,
    sim: SimPerson,
    uv: [f32; 2],
) {
    use lumap_vision::testroom::{DrawnRoom, Person};
    let room = DrawnRoom::bare(0.0);
    let z = f64::from(sim.distance_m);
    let h = f64::from(sim.height_m);
    let person = Person::new(
        1,
        h,
        0.5,
        vec![(0.0, [(f64::from(uv[0]) - 0.5) * 2.9, 0.45, z])],
    );
    let eye = match view {
        WallSimView::SingleProjector(_) => room.projector,
        WallSimView::AllProjectors(_) | WallSimView::FollowCanvas => room.camera,
    };
    let to_screen = |p3: [f64; 3], proj: &lumap_vision::testroom::Pinhole| -> Option<Pos2> {
        let px = proj.pixel(p3)?;
        Some(Pos2::new(
            rect.min.x + (px.x as f32 / proj.size.0 as f32) * rect.width(),
            rect.min.y + (px.y as f32 / proj.size.1 as f32) * rect.height(),
        ))
    };
    let wall_shadow = |c: [f64; 3]| -> [f64; 3] {
        let p = room.projector.at;
        let t = if (p[2] - c[2]).abs() > 1e-4 {
            p[2] / (p[2] - c[2])
        } else {
            1.0
        };
        [p[0] + (c[0] - p[0]) * t, p[1] + (c[1] - p[1]) * t, 0.0]
    };
    for e in person.ellipsoids_at(0.0) {
        if let Some(sp) = to_screen(wall_shadow(e.center), &eye) {
            let rx = (e.radii[0] as f32 / 2.9) * rect.width() * 1.15;
            let ry = (e.radii[1] as f32 / 1.65) * rect.height() * 1.15;
            painter.rect_filled(
                Rect::from_center_size(sp, egui::vec2(rx * 2.0, ry * 2.0)),
                rx.min(ry),
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        }
        if let Some(bp) = to_screen(e.center, &eye) {
            let rx = (e.radii[0] as f32 / 2.9) * rect.width();
            let ry = (e.radii[1] as f32 / 1.65) * rect.height();
            let fill = if e.is_face {
                egui::Color32::from_rgba_unmultiplied(235, 195, 165, 210)
            } else {
                egui::Color32::from_rgba_unmultiplied(120, 160, 210, 190)
            };
            painter.rect_filled(
                Rect::from_center_size(bp, egui::vec2(rx * 2.0, ry * 2.0)),
                rx.min(ry),
                fill,
            );
        }
    }
}
