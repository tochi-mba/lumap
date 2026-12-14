//! Offline Simulated Wall Mini-Window: Floating `PiP` + Detached Native OS Window so operators
//! can preview scanned rooms, test Midnight vs Daylight, play Room Breaker, rehearse Show Mode,
//! and test Room FX without a physical projector plugged in.

use super::canvas::{CanvasState, CanvasView};
use super::outputs::waiting_for_monitor;
use super::panels::steps::map_views::{
    projector_norm_to_view_norm_with, view_norm_to_projector_norm_with, SeenFrom,
};
use super::panels::Actions;
use super::wall_sim_paint::{
    paint_contents, resolve_aspect, view_uv_to_projector_uv, CachedStaticScan,
};
use super::{Editor, LumapApp, MonitorInfo};
use crate::settings::{AmbientLightMode, WallSimHost, WallSimModeSetting, WallSimSettings};
use crate::theme::{INFO, PANEL, RAISED, SIGNAL, WARNING};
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
            sim_pointer: None,
            prompt_dismissed_for: None,
            reveal_tex: None,
            static_cache: None,
            pip_pos: None,
            pip_size: egui::vec2(460.0, 295.0),
        }
    }
}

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
            return;
        }
        self.wall_sim.sync_from_settings(&self.settings.wall_sim);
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
    let min_w = 240.0;
    let min_h = if state.collapsed { 30.0 } else { 150.0 };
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
            egui::Frame::new()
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
                    if !state.collapsed {
                        let canvas_h = (size.y - 82.0).max(80.0);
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
                        changed |= bottom_micro_bar(ui, editor, canvas, state, cfg);
                    }
                });
        });

    if !state.collapsed {
        changed |= embedded_resize_grip(
            ctx,
            editor,
            canvas,
            state,
            cfg,
            pos,
            size,
            (min_w, max_w, min_h, max_h),
        );
    }
    state.pip_pos = Some(pos);
    changed
}

#[allow(clippy::too_many_arguments)]
fn embedded_resize_grip(
    ctx: &egui::Context,
    editor: &Editor,
    canvas: &CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    pos: Pos2,
    mut size: Vec2,
    (min_w, max_w, min_h, max_h): (f32, f32, f32, f32),
) -> bool {
    let grip_rect = Rect::from_min_size(
        Pos2::new(pos.x + size.x - 16.0, pos.y + size.y - 16.0),
        egui::vec2(16.0, 16.0),
    );
    let grip_area = egui::Area::new(egui::Id::unique("lumap-wall-sim-grip"))
        .order(egui::Order::Foreground)
        .fixed_pos(grip_rect.min)
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_exact_size(grip_rect.size(), Sense::drag());
            ui.painter().line_segment(
                [
                    r.rect.min + egui::vec2(4.0, 13.0),
                    r.rect.min + egui::vec2(13.0, 4.0),
                ],
                Stroke::new(1.5, crate::theme::MUTED),
            );
            r
        })
        .inner;
    if !grip_area.dragged() {
        return false;
    }
    size += grip_area.drag_delta();
    if cfg.aspect_locked && !ctx.input(|i| i.modifiers.shift) {
        let aspect = resolve_aspect(editor, canvas, state);
        size.y = (size.x / aspect + 82.0).clamp(min_h, max_h);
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
        .with_title("lumap — Simulated Wall")
        .with_decorations(true)
        .with_resizable(true)
        .with_taskbar(true)
        .with_inner_size(cfg.detached_size)
        .with_min_inner_size([320.0, 200.0])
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
    let canvas_h = (ui.available_height() - 56.0).max(110.0);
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
    changed |= bottom_micro_bar(ui, editor, canvas, state, cfg);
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

    if let Some(pos) = resp.hover_pos().filter(|p| view_rect.contains(*p)) {
        let u = ((pos.x - view_rect.min.x) / view_rect.width().max(1.0)).clamp(0.0, 1.0);
        let v = ((pos.y - view_rect.min.y) / view_rect.height().max(1.0)).clamp(0.0, 1.0);

        if editor.builtin_game_active() {
            editor.game.pointer_x = Some(u);
            editor.game.last_manual_input = Some(now);
            // For the frame's one step of the game, not a second step of its own.
            editor.queue_game_input(lumap_core::arcade::ArcadeInput {
                launch: resp.clicked(),
                pointer_x: Some(u),
                ..Default::default()
            });
        } else if cfg.mode == WallSimModeSetting::SplitWipeCompare && resp.dragged() {
            let axis = if state.split_vertical { u } else { v };
            state.split_x = axis.clamp(0.05, 0.95);
        } else if state.sim_touch_mode != SimTouchMode::Off
            && (resp.dragged() || resp.is_pointer_button_down_on())
        {
            let is_spot = state.sim_touch_mode == SimTouchMode::LightSpot;
            state.sim_pointer = view_uv_to_projector_uv(editor, &eff, [u, v])
                .map(|(proj, puv)| (proj, puv, is_spot));
        } else {
            state.sim_pointer = None;
        }
    } else if !resp.is_pointer_button_down_on() {
        state.sim_pointer = None;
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
        changed |= context_menu_items(ui, editor, state, cfg, &eff, ctx_uv);
    });
    changed
}

fn bottom_micro_bar(
    ui: &mut egui::Ui,
    editor: &Editor,
    canvas: &CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
) -> bool {
    let mut changed = false;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        for mode in [
            WallSimModeSetting::SimulatedWall,
            WallSimModeSetting::RawProjector,
            WallSimModeSetting::SplitWipeCompare,
        ] {
            let lbl = match mode {
                WallSimModeSetting::SimulatedWall => "Simulated",
                WallSimModeSetting::RawProjector => "Raw",
                WallSimModeSetting::SplitWipeCompare => "Wipe",
            };
            if ui.selectable_label(cfg.mode == mode, lbl).clicked() {
                cfg.mode = mode;
                changed = true;
            }
        }
        ui.separator();
        ui.label(RichText::new("Dark").weak().small());
        ui.spacing_mut().slider_width = 72.0;
        let mut lvl = cfg.room_ambient;
        if ui
            .add(egui::Slider::new(&mut lvl, 0.0..=1.0).show_value(false))
            .on_hover_text(format!("Room light: {:.0}%", lvl * 100.0))
            .changed()
        {
            cfg.room_ambient = lvl;
            cfg.ambient_source = AmbientLightMode::CustomSlider;
            changed = true;
        }
        ui.label(RichText::new("Light").weak().small());
        let scan_on = cfg.ambient_source == AmbientLightMode::MeasuredFromScan;
        if ui
            .selectable_label(scan_on, "Scan")
            .on_hover_text("Use room darkness measured during scan")
            .clicked()
        {
            cfg.ambient_source = AmbientLightMode::MeasuredFromScan;
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        viewpoint_combo(ui, editor, canvas, state);
        if ui.selectable_label(cfg.optics_sim, "Optics").clicked() {
            cfg.optics_sim = !cfg.optics_sim;
            changed = true;
        }
        if ui
            .selectable_label(cfg.show_controller_glow, "Lamp")
            .clicked()
        {
            cfg.show_controller_glow = !cfg.show_controller_glow;
            changed = true;
        }
        if ui
            .small_button(format!("Sim: {}", state.sim_touch_mode.label()))
            .on_hover_text("Drag inside Simulated Wall to inject offline shadow / light spot")
            .clicked()
        {
            state.sim_touch_mode = state.sim_touch_mode.next();
            state.sim_pointer = None;
        }
    });
    changed
}

fn viewpoint_combo(
    ui: &mut egui::Ui,
    editor: &Editor,
    canvas: &CanvasState,
    state: &mut WallSimState,
) {
    let eff = state.effective_view(editor, canvas);
    let label = match &state.view {
        WallSimView::FollowCanvas => "View: Auto".to_string(),
        WallSimView::AllProjectors(s) => format!("View: {}", s.label()),
        WallSimView::SingleProjector(id) => format!("Proj: {id}"),
    };
    egui::ComboBox::from_id_salt("wall-sim-view-combo")
        .selected_text(label)
        .width(120.0)
        .show_ui(ui, |ui| {
            let _ = &eff;
            if ui
                .selectable_label(
                    matches!(state.view, WallSimView::FollowCanvas),
                    "Follow Canvas",
                )
                .clicked()
            {
                state.view = WallSimView::FollowCanvas;
            }
            if !editor.scans.ready().is_empty() {
                if ui
                    .selectable_label(
                        state.view == WallSimView::AllProjectors(SeenFrom::MainCamera),
                        "All Projectors (Main Camera)",
                    )
                    .clicked()
                {
                    state.view = WallSimView::AllProjectors(SeenFrom::MainCamera);
                }
                for vp in &editor.project.viewpoints {
                    let v = WallSimView::AllProjectors(SeenFrom::Audience(vp.id.clone()));
                    if ui
                        .selectable_label(state.view == v, format!("Audience: {}", vp.name))
                        .clicked()
                    {
                        state.view = v;
                    }
                }
            }
            for out in &editor.project.outputs {
                let v = WallSimView::SingleProjector(out.id.clone());
                if ui
                    .selectable_label(state.view == v, format!("Proj: {}", out.id))
                    .clicked()
                {
                    state.view = v;
                }
            }
        });
}

fn context_menu_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    eff: &WallSimView,
    ctx_uv: Option<[f32; 2]>,
) -> bool {
    let mut changed = false;
    for (mode, lbl) in [
        (WallSimModeSetting::SimulatedWall, "Simulated Real Wall"),
        (WallSimModeSetting::RawProjector, "Raw Projector Output"),
        (WallSimModeSetting::SplitWipeCompare, "Split Wipe Compare"),
    ] {
        if ui.selectable_label(cfg.mode == mode, lbl).clicked() {
            cfg.mode = mode;
            changed = true;
            ui.close();
        }
    }
    if cfg.mode == WallSimModeSetting::SplitWipeCompare && ui.button("Flip wipe axis").clicked() {
        state.split_vertical = !state.split_vertical;
        ui.close();
    }
    ui.separator();
    for (label, level, source) in [
        ("Midnight (0%)", 0.0, AmbientLightMode::CustomSlider),
        ("Dim Lamp (25%)", 0.25, AmbientLightMode::CustomSlider),
        (
            "Measured Scan Light",
            cfg.room_ambient,
            AmbientLightMode::MeasuredFromScan,
        ),
        ("Daylight (80%)", 0.80, AmbientLightMode::CustomSlider),
    ] {
        if ui.button(label).clicked() {
            cfg.room_ambient = level;
            cfg.ambient_source = source;
            changed = true;
            ui.close();
        }
    }
    ui.separator();
    if ui
        .checkbox(&mut cfg.optics_sim, "Blur and shadows")
        .changed()
    {
        changed = true;
    }
    if ui
        .checkbox(&mut cfg.show_controller_glow, "Virtual Controller Glow")
        .changed()
    {
        changed = true;
    }
    if ui
        .checkbox(&mut cfg.follow_hold_wall, "Respect Hold Wall")
        .changed()
    {
        changed = true;
    }
    if ui
        .checkbox(&mut cfg.always_on_top, "Always on Top (Detached)")
        .changed()
    {
        changed = true;
    }
    if ui
        .checkbox(&mut cfg.aspect_locked, "Lock Aspect Ratio")
        .changed()
    {
        changed = true;
    }
    ui.separator();
    if let Some(uv) = ctx_uv {
        if ui.button("Pin virtual controller here").clicked() {
            pin_virtual_controller(editor, eff, uv);
            ui.close();
        }
    }
    if editor.project.game.controller_location.is_some()
        && ui.button("Clear controller pin").clicked()
    {
        editor.edit(|p| p.game.controller_location = None);
        ui.close();
    }
    if ui.button("Reset zoom").clicked() {
        state.zoom = 1.0;
        state.pan = Vec2::ZERO;
        ui.close();
    }
    if ui.button("Close Mini-Window").clicked() {
        state.open = false;
        ui.close();
    }
    let _ = (INFO, RAISED, WARNING);
    changed
}

pub(super) fn pin_virtual_controller(editor: &mut Editor, view: &WallSimView, uv: [f32; 2]) {
    let pt = lumap_core::geom::Vec2::new(f64::from(uv[0]), f64::from(uv[1]));
    let loc = match view {
        WallSimView::AllProjectors(seen) => {
            let uv_pt = [f64::from(uv[0]), f64::from(uv[1])];
            let mut found = ControllerLocation {
                camera_pos: uv_pt,
                projector: None,
                projector_pos: None,
                stage_pos: uv_pt,
                surface_id: None,
                confidence: 1.0,
            };
            for o in editor.project.outputs.iter().filter(|o| o.enabled) {
                if let Some(scan) = editor.scans.get(&o.id) {
                    if let Some(p) = view_norm_to_projector_norm_with(
                        &scan,
                        seen,
                        pt,
                        &editor.project.viewpoints,
                    ) {
                        found.projector = Some(o.id.clone());
                        found.projector_pos = Some([p.x, p.y]);
                        if !matches!(seen, SeenFrom::MainCamera) {
                            if let Some(cam_pt) = projector_norm_to_view_norm_with(
                                &scan,
                                &SeenFrom::MainCamera,
                                p,
                                &editor.project.viewpoints,
                            ) {
                                found.camera_pos = [cam_pt.x, cam_pt.y];
                            }
                        }
                        break;
                    }
                }
            }
            found
        }
        WallSimView::SingleProjector(id) => {
            let cam_pos = editor.scans.get(id).and_then(|s| {
                projector_norm_to_view_norm_with(
                    &s,
                    &SeenFrom::MainCamera,
                    pt,
                    &editor.project.viewpoints,
                )
                .map(|c| [c.x, c.y])
            });
            let uv_pt = [f64::from(uv[0]), f64::from(uv[1])];
            ControllerLocation {
                camera_pos: cam_pos.unwrap_or(uv_pt),
                projector: Some(id.clone()),
                projector_pos: Some(uv_pt),
                stage_pos: uv_pt,
                surface_id: None,
                confidence: 1.0,
            }
        }
        WallSimView::FollowCanvas => return,
    };
    editor.edit(|p| p.game.controller_location = Some(loc));
}
