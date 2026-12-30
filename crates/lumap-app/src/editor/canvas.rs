//! The preview canvas: the selected output rendered live, with zoom, pan, grid and handles.

use super::handles::{self, HandleState, Mapping};
use super::panels::missing::{self, Step, Want};
use super::{screen_scene_for, Editor, Selection};
use eframe::egui::{self, Color32, Rect, Sense, Stroke, Vec2 as EVec2};
use std::sync::Arc;

/// Zoom limits.
pub const MIN_ZOOM: f32 = 0.25;
/// Zoom limits.
pub const MAX_ZOOM: f32 = 16.0;

/// Which view fills the central canvas area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasView {
    /// One projector's output with surface handles, photos, and overlays.
    #[default]
    Projector,
    /// Whole room as the camera sees it, lit by every scanned projector.
    WholeRoom,
    /// Virtual desktop stage view with every placed projector window.
    Stage,
}

/// The place a press would change, drawn on the canvas before anything is pressed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PressPreview {
    /// The projector whose picture it is in.
    pub output: String,
    /// The place, in shares of that picture.
    pub outline: Vec<lumap_core::geom::Vec2>,
    /// What to write beside it; nothing when empty.
    pub words: String,
}

/// Canvas state.
#[allow(clippy::struct_excessive_bools)]
pub struct CanvasState {
    /// Handle interaction.
    pub handles: HandleState,
    /// Show a magnifier beside the pointer while a corner or a side is dragged.
    pub magnifier: bool,
    /// Where the magnifier was drawn in the last frame.
    pub magnified: Option<handles::lens::Lens>,
    /// Which output the canvas shows; defaults to the selection's output or the first.
    pub output: Option<String>,
    /// Screen rect of the (zoomed) output during the last frame; tests aim the pointer here.
    pub last_rect: Option<Rect>,
    /// Fitted base rect (at zoom 1.0, pan 0) during the last frame; used by zoom-to-selection.
    pub base_rect: Option<Rect>,
    /// Zoom factor, 1 = fit.
    pub zoom: f32,
    /// Pan offset in points.
    pub pan: EVec2,
    /// Draw the grid.
    pub show_grid: bool,
    /// Grid divisions.
    pub grid_divisions: u32,
    /// Readout from the last frame (handle and output-pixel position).
    pub readout: Option<(handles::Handle, lumap_core::geom::Vec2)>,
    /// Which mutually exclusive view the canvas shows.
    pub view: CanvasView,
    /// Screen rects of the outputs drawn by the stage view last frame; tests aim here.
    pub stage_rects: Vec<(String, Rect)>,
    /// Screen rects of physical monitors drawn by the stage view last frame `(index, rect)`.
    pub stage_monitor_rects: Vec<(usize, Rect)>,
    /// Output being dragged on the stage and the desktop offset accumulated so far.
    pub stage_drag: Option<(String, egui::Vec2)>,
    /// Draw the projector's-eye photo from the scan over the canvas.
    pub wall_photo: bool,
    /// How strongly the wall photo shows.
    pub wall_opacity: f32,
    /// Show the surfaces the scan found.
    pub show_found: bool,
    /// Show the unreached-shadow overlay from the scan.
    pub show_unreached: bool,
    /// Show the room's edges the scan found, and its clutter.
    pub show_features: bool,
    /// What a press on the control pointed at would do, shown before it is pressed. Set anew
    /// every frame by whatever control is hovered or has the keyboard's focus.
    pub preview: Option<PressPreview>,
    /// Cached unreached-shadow overlay texture, keyed by scan instance pointer.
    pub unreached_tex: Option<(usize, egui::TextureHandle)>,
    /// What a click on the canvas does.
    pub tool: Tool,
    /// Colour tolerance (`4..=80`) used by the `Pick Surface` Magic Wand tool.
    pub wand_tolerance: f64,
    /// Edge expand/contract trim in projector pixels (`-10..=+10`) for `Pick Surface`.
    pub wand_trim_px: f64,
    /// Last seed pixel clicked by `Pick Surface` so slider tweaks re-grow live.
    pub wand_seed: Option<lumap_core::geom::Vec2>,
    /// The outline Pick Surface grew, waiting for a choice.
    pub picked: Option<lumap_vision::wand::Outline>,
    /// The wall photo's texture, keyed by the scan it came from.
    pub wall_tex: Option<(usize, egui::TextureHandle)>,
    /// Track hands so a pinch on the wall can grab a corner.
    pub hands_map: bool,
    /// Pull the sides of a new surface that run along a step back in the room in by
    /// [`super::wall::GUARD`] pixels, so its light does not spill past the object's front edge.
    pub guard_edges: bool,
    /// The whole-room view's picture.
    pub room_canvas: super::room_canvas::RoomCanvas,
    /// Which camera/projector viewpoint Step 2 (Map) renders & edits outlines in.
    pub seen_from: super::panels::steps::map_views::SeenFrom,
    /// The Focus map and Simulate room optics toggles.
    pub focus: super::focus_view::FocusView,
    /// UI-only toggles for displaying/drawing AI Companion dead zones and previews.
    pub companion: CompanionUiState,
    /// What the right-click menus remember: what was clicked, the copied surface.
    pub menu: super::canvas_menu::MenuState,
    /// The Co-Pilot's pending change, painted over the surfaces it touches.
    pub ghost: super::ghost_overlay::GhostOverlay,
}

/// UI-only toggles for rendering and editing the AI Companion overlay on the canvas.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct CompanionUiState {
    /// Visualize blur, shadow, and user dead zones on the editor canvas.
    pub show_dead_zones: bool,
    /// When true, dragging on empty canvas space creates a new companion dead zone.
    pub draw_dead_zone: bool,
    /// In-progress normalized `[x, y]` start corner when drawing a dead zone on canvas.
    pub dead_zone_drag_start: Option<[f32; 2]>,
    /// Show the collapsible live AI vision preview inside the Companion card.
    pub show_ai_view_preview: bool,
    /// The Companion Studio tab that is open (selection on the canvas never changes it).
    pub studio_tab: crate::editor::panels::steps::companion_studio::StudioTab,
    /// Studio thresholds (the blur limit and light floor) instead of the Simple strictness.
    pub studio_thresholds: bool,
    /// The studio's Talk now button is on: the push-to-talk microphone is open.
    pub push_to_talk: bool,
    /// Whether the **Meet your companion** guided setup wizard window is open.
    pub wizard_open: bool,
    /// State of the re-enterable **Meet your companion** wizard.
    pub wizard:
        crate::editor::panels::steps::companion_connect::companion_wizard::CompanionWizardState,
}

impl Default for CompanionUiState {
    fn default() -> Self {
        Self {
            show_dead_zones: true,
            draw_dead_zone: false,
            dead_zone_drag_start: None,
            show_ai_view_preview: false,
            studio_tab: crate::editor::panels::steps::companion_studio::StudioTab::default(),
            studio_thresholds: false,
            push_to_talk: false,
            wizard_open: false,
            wizard: crate::editor::panels::steps::companion_connect::companion_wizard::CompanionWizardState::default(),
        }
    }
}

/// What a click on the canvas does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// Select and drag handles.
    #[default]
    Edit,
    /// Grow an object's outline from the wall photo.
    Pick,
    /// Put a named pin on the selected surface.
    Pin,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            handles: HandleState {
                snap: true,
                ..HandleState::default()
            },
            magnifier: true,
            magnified: None,
            output: None,
            last_rect: None,
            base_rect: None,
            zoom: 1.0,
            pan: EVec2::ZERO,
            show_grid: false,
            grid_divisions: 10,
            readout: None,
            view: CanvasView::Projector,
            stage_rects: Vec::new(),
            stage_monitor_rects: Vec::new(),
            stage_drag: None,
            wall_photo: true,
            wall_opacity: 0.6,
            show_found: false,
            show_unreached: false,
            show_features: false,
            preview: None,
            unreached_tex: None,
            tool: Tool::Edit,
            wand_tolerance: 24.0,
            wand_trim_px: 0.0,
            wand_seed: None,
            picked: None,
            wall_tex: None,
            hands_map: false,
            guard_edges: true,
            room_canvas: super::room_canvas::RoomCanvas::default(),
            seen_from: super::panels::steps::map_views::SeenFrom::default(),
            focus: super::focus_view::FocusView::default(),
            companion: CompanionUiState::default(),
            menu: super::canvas_menu::MenuState::default(),
            ghost: super::ghost_overlay::GhostOverlay::default(),
        }
    }
}

impl CanvasState {
    /// Shows one projector's own picture.
    pub fn show_projector(&mut self) {
        self.view = CanvasView::Projector;
        self.seen_from = super::panels::steps::map_views::SeenFrom::Projector;
    }

    /// True when the Stage view is active.
    #[must_use]
    pub fn is_stage(&self) -> bool {
        self.view == CanvasView::Stage
    }

    /// True when the Whole-room view is active.
    #[must_use]
    pub fn is_room(&self) -> bool {
        self.view == CanvasView::WholeRoom
    }

    /// Fit the output in the view again.
    pub fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan = EVec2::ZERO;
    }

    /// Zooms and pans so the selected surfaces fill ~75% of the canvas viewport.
    pub fn zoom_to_selection(&mut self, editor: &Editor) {
        let Some(base) = self.base_rect else {
            return;
        };
        let target_output = self.output.clone().or_else(|| {
            editor
                .selected_surfaces()
                .first()
                .and_then(|id| editor.project.surface(id).map(|s| s.output.clone()))
        });
        let Some(out_id) = target_output else {
            return;
        };
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        let mut any = false;
        for id in editor.selected_surfaces() {
            let Some(surface) = editor.project.surface(&id) else {
                continue;
            };
            if surface.output != out_id {
                continue;
            }
            for p in surface.warp.points() {
                min_x = min_x.min(p.x);
                min_y = min_y.min(p.y);
                max_x = max_x.max(p.x);
                max_y = max_y.max(p.y);
                any = true;
            }
        }
        if !any {
            self.reset_view();
            return;
        }
        let nw = ((max_x - min_x) as f32).max(0.05);
        let nh = ((max_y - min_y) as f32).max(0.05);
        let cx = ((min_x + max_x) * 0.5) as f32;
        let cy = ((min_y + max_y) * 0.5) as f32;
        let zoom = (0.75 / nw).min(0.75 / nh).clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom = zoom;
        self.pan = -EVec2::new(
            (cx - 0.5) * base.width() * zoom,
            (cy - 0.5) * base.height() * zoom,
        );
    }

    /// Centres the view on point `at` of the picture (0 to 1), zoomed in at least twice.
    pub fn centre_on(&mut self, base: Rect, at: [f32; 2]) {
        let zoom = self.zoom.max(2.0).clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom = zoom;
        self.pan = -EVec2::new(
            (at[0] - 0.5) * base.width() * zoom,
            (at[1] - 0.5) * base.height() * zoom,
        );
    }

    /// Zooms by `factor` keeping `anchor` (a screen position) fixed, given the current rect.
    pub fn zoom_at(&mut self, factor: f32, anchor: egui::Pos2, base: Rect) {
        let old = self.zoom;
        let new = (old * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new - old).abs() < f32::EPSILON {
            return;
        }
        // Keep the point under the pointer still: pan += (anchor - centre - pan) * (1 - new/old)
        let centre = base.center().to_vec2();
        let offset = anchor.to_vec2() - centre - self.pan;
        self.pan += offset * (1.0 - new / old);
        self.zoom = new;
    }
}

/// Largest rect with `aspect` (w/h) centred in `avail`.
pub fn fit_rect(avail: Rect, aspect: f32) -> Rect {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        16.0 / 9.0
    };
    let (w, h) = if avail.width() / avail.height() > aspect {
        (avail.height() * aspect, avail.height())
    } else {
        (avail.width(), avail.width() / aspect)
    };
    Rect::from_center_size(avail.center(), EVec2::new(w, h))
}

/// Applies zoom and pan to the fitted rect.
pub fn view_rect(base: Rect, zoom: f32, pan: EVec2) -> Rect {
    Rect::from_center_size(base.center() + pan, base.size() * zoom)
}

/// What a handle is called in the readout: "Point 2", "Cut-out point 3", "Top side", "Whole
/// surface".
pub fn handle_name(h: handles::Handle) -> String {
    match h {
        handles::Handle::Warp(i) => format!("Point {}", i + 1),
        handles::Handle::Mask(i) => format!("Cut-out point {}", i + 1),
        handles::Handle::Side(i) => handles::sides::name(i).into(),
        handles::Handle::All => "Whole surface".into(),
    }
}

/// What the status line says when the whole-room view was asked for and no projector has a
/// scan to draw it from.
pub const NO_ROOM_YET: &str =
    "The whole room needs a scan to draw from: showing the projector's picture. Scan in Rig.";

/// The line of muted text in the canvas's top-left corner: which picture this is, in plain
/// words, then its size and the zoom.
#[must_use]
pub fn header_text(output_id: &str, width: u32, height: u32, zoom: f32) -> String {
    format!(
        "Projector picture · {output_id}  {width}×{height}  {:.0}%",
        zoom * 100.0
    )
}

/// Draws and runs the canvas for one frame.
#[allow(clippy::too_many_lines)]
pub fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    format: wgpu::TextureFormat,
    actions: &mut super::panels::Actions,
) {
    state.magnified = None;
    let selected_output = match &editor.selection {
        Selection::Output(id) => Some(id.clone()),
        Selection::Surface { id, .. } => editor.project.surface(id).map(|s| s.output.clone()),
        Selection::None | Selection::Source(_) => None,
    };
    if let Some(o) = selected_output {
        if state.output.as_ref() != Some(&o) {
            state.output = Some(o);
        }
    }
    if state
        .output
        .as_ref()
        .is_none_or(|o| editor.project.output(o).is_none())
    {
        state.output = editor.project.outputs.first().map(|o| o.id.clone());
    }
    if state.view == CanvasView::WholeRoom {
        let avail = ui.available_rect_before_wrap();
        if super::room_canvas::show(ui, editor, state, avail, actions) {
            paint_room_trouble_marks(ui, editor, state, avail, actions);
            return;
        }
        // The room is drawn from a scan and there is none (any more). Say so, and put the view
        // switcher back on what the canvas really shows, instead of quietly showing the
        // projector under a switcher that still says the room.
        state.show_projector();
        editor.status = NO_ROOM_YET.into();
    }
    let Some(output_id) = state.output.clone() else {
        state.last_rect = None;
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.5 - 30.0).max(0.0));
            ui.label("Add a projector to start mapping (or drop an image here).");
            let wants = vec![Want::AddSurface];
            missing::row_button(ui, editor, Step::AddProjector, "start mapping", wants);
        });
        return;
    };
    let Some(output) = editor.project.output(&output_id).cloned() else {
        return;
    };

    let avail = ui.available_rect_before_wrap().shrink(12.0);
    let base = fit_rect(avail, output.width as f32 / output.height.max(1) as f32);
    state.base_rect = Some(base);
    if std::mem::take(&mut state.menu.zoom_pending) {
        state.zoom_to_selection(editor);
    }
    if let Some(at) = super::panels::steps::mask_pin_menu::take_jump(ui.ctx(), &output_id) {
        state.centre_on(base, at);
    }
    let rect = view_rect(base, state.zoom, state.pan);
    state.last_rect = Some(rect);
    state.handles.grid = if state.show_grid {
        state.grid_divisions
    } else {
        0
    };

    // The whole available area takes input so zoom and pan work outside the output too.
    let response = ui.allocate_rect(avail, Sense::click_and_drag());
    let painter = ui.painter_at(avail);
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    let scan = editor.scans.get(&output_id);
    if let Some(scene) = screen_scene_for(editor, &output_id) {
        ui.set_clip_rect(avail);
        super::focus_view::paint_scene(
            ui,
            rect,
            format!("preview:{output_id}"),
            Arc::clone(&scene),
            format,
            &mut state.focus,
            scan.as_ref(),
        );
    }
    if let Some(scan) = &scan {
        super::wall::backdrop(ui, rect, scan, state);
        super::focus_view::overlay(ui, rect, avail, &mut state.focus, scan);
        draw_unreached(ui, rect, avail, scan, state);
        draw_features(&painter, rect, scan, state);
    }
    let companion_consumed =
        super::panels::steps::companion_ui::canvas_overlay(
            ui,
            rect,
            avail,
            editor,
            &mut state.companion,
            &output_id,
        ) | super::panels::steps::pet_canvas::waypoint_overlay(ui, rect, avail, editor, &output_id);
    state.handles.wall.clone_from(&scan);
    state.ghost.paint_canvas(&painter, rect, &output_id);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Outside,
    );

    let pan_active = handle_canvas_pan_zoom(ui, editor, state, &response, base);
    if !pan_active {
        let map = Mapping { rect };
        if super::lamp_marks::on_canvas(ui, editor, &response, &map, &output_id) {
            // The click is the lamp's place.
        } else if editor.builtin_game_active() {
            super::canvas_arcade::play(ui, editor, &response, rect, &output_id);
        } else if !companion_consumed {
            let consumed = super::wall::tools(
                ui,
                editor,
                state,
                &response,
                &map,
                &output_id,
                scan.as_ref(),
            );
            // In the Ambient workspace a click on an ambient piece picks the piece.
            let picked = !consumed
                && super::panels::steps::ambient::canvas_pick(
                    ui,
                    editor,
                    &response,
                    |p| map.to_norm(p),
                    &output_id,
                );
            if !consumed && !picked && state.tool == Tool::Edit {
                state.readout =
                    handles::interact(ui, editor, &mut state.handles, &response, &map, &output_id);
                handles::lens::show(ui, editor, state, &map, avail, &output_id, format);
            }
        }
    }
    if response.double_clicked_by(egui::PointerButton::Middle) {
        state.reset_view();
    }
    super::trouble_marks::on_canvas(&painter, &Mapping { rect }, editor, &output_id);
    attach_projector_trouble_marks(
        ui,
        &painter,
        &Mapping { rect },
        editor,
        actions,
        &output_id,
        avail,
    );
    if !editor.show_mode && !editor.builtin_game_active() && !companion_consumed {
        let map = Mapping { rect };
        super::canvas_menu::projector(
            ui,
            editor,
            state,
            actions,
            &response,
            &map,
            &output_id,
            scan.as_ref(),
        );
    }

    // Identify flash and labels.
    let now = std::time::Instant::now();
    if editor.identify_active(now) {
        let index = editor
            .project
            .outputs
            .iter()
            .position(|o| o.id == output_id)
            .unwrap_or(0);
        handles::draw_identify(
            &painter,
            rect.intersect(avail),
            &output_id,
            output.width,
            output.height,
            index,
        );
    }
    painter.text(
        avail.min + EVec2::new(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        header_text(&output_id, output.width, output.height, state.zoom),
        egui::FontId::proportional(12.0),
        crate::theme::MUTED,
    );
    if let Some((h, p)) = state.readout {
        painter.text(
            avail.left_bottom() + EVec2::new(6.0, -4.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{} · {:.1}, {:.1} px", handle_name(h), p.x, p.y),
            egui::FontId::monospace(12.0),
            Color32::from_white_alpha(180),
        );
    }
    if let Selection::Surface { id, .. } = &editor.selection {
        if editor.is_locked(id) {
            let font = egui::FontId::proportional(12.0);
            let galley = painter.layout_no_wrap("locked".into(), font, crate::theme::TEXT);
            let text_pos =
                avail.right_bottom() - EVec2::new(10.0 + galley.size().x, 8.0 + galley.size().y);
            let pill = Rect::from_min_size(text_pos, galley.size()).expand2(EVec2::new(5.0, 2.0));
            painter.rect_filled(pill, 4.0, crate::theme::INK.gamma_multiply(0.88));
            painter.rect_stroke(
                pill,
                4.0,
                Stroke::new(1.0, crate::theme::LINE),
                egui::StrokeKind::Inside,
            );
            painter.galley(text_pos, galley, crate::theme::MUTED);
        }
    }
    draw_status_legend(&painter, avail, editor, state, &output_id, scan.as_ref());
    super::canvas_dock::show(ui, editor, state, avail, &output_id, scan.as_ref());
    if let Some(req) = super::ghost_overlay::PreviewRequest::take(ui.ctx()) {
        if !editor.show_mode {
            if req.on_wall && req.preview.outline.len() == 4 {
                editor.glow_at(
                    &req.preview.output,
                    [
                        req.preview.outline[0],
                        req.preview.outline[1],
                        req.preview.outline[2],
                        req.preview.outline[3],
                    ],
                );
            }
            if state.preview.is_none() {
                state.preview = Some(req.preview);
            }
        }
    }
    if let Some(preview) = &state.preview {
        state
            .ghost
            .paint_press_preview(&painter, rect, &output_id, editor.show_mode, preview);
    }
}

fn draw_unreached(
    ui: &egui::Ui,
    rect: Rect,
    clip: Rect,
    scan: &Arc<super::scan::ScanData>,
    state: &mut CanvasState,
) {
    if !state.show_unreached {
        return;
    }
    let key = Arc::as_ptr(scan) as usize;
    if state.unreached_tex.as_ref().is_none_or(|(k, _)| *k != key) {
        let c = crate::theme::OVERLAY_SHADOW;
        let tex = scan.unreached_heat(240, [c.r(), c.g(), c.b()]).map(|img| {
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [img.width as usize, img.height as usize],
                &img.data,
            );
            ui.ctx()
                .load_texture("canvas-unreached", ci, egui::TextureOptions::LINEAR)
        });
        if let Some(t) = tex {
            state.unreached_tex = Some((key, t));
        }
    }
    if let Some((k, tex)) = &state.unreached_tex {
        if *k == key {
            ui.painter_at(clip).image(
                tex.id(),
                rect,
                Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}

/// The edges the scan found, when asked for, each with its name.
fn draw_features(
    painter: &egui::Painter,
    rect: Rect,
    scan: &Arc<super::scan::ScanData>,
    state: &CanvasState,
) {
    let on_screen = |points: &[lumap_core::geom::Vec2]| -> Vec<egui::Pos2> {
        points
            .iter()
            .map(|p| rect.min + EVec2::new(p.x as f32, p.y as f32) * rect.size())
            .collect()
    };
    let shown = scan
        .features
        .iter()
        .filter(|f| state.show_features && f.outline.len() >= 3 && (f.sure || f.keep_dark));
    for feat in shown {
        let col = if feat.keep_dark {
            crate::theme::OVERLAY_CLUTTER
        } else {
            crate::theme::INFO
        };
        let pts = on_screen(&feat.outline);
        let at = pts[0] + EVec2::new(3.0, 2.0);
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5, col)));
        let font = egui::FontId::proportional(10.0);
        painter.text(at, egui::Align2::LEFT_TOP, &feat.name, font, col);
    }
}

/// Where the overlay tags sit, from the top of the canvas: the top-right corner, or under the
/// Focus map's key when that is drawn there, so neither hides the other.
fn status_tags_top(avail: Rect, focus_key: bool) -> f32 {
    if focus_key {
        super::focus_view::legend_rect(avail).bottom() + 6.0
    } else {
        avail.top() + 8.0
    }
}

/// Names the overlays that are on in a small pill in the canvas's top-right corner. The active
/// tool and the room simulation have their own strips, docked top-left (`canvas_dock`), where
/// no overlay's key can cover them.
fn draw_status_legend(
    painter: &egui::Painter,
    avail: Rect,
    editor: &Editor,
    state: &CanvasState,
    output_id: &str,
    scan: Option<&Arc<super::scan::ScanData>>,
) {
    let mut tags: Vec<(&str, Color32)> = Vec::new();
    if scan.is_some() && state.show_unreached {
        tags.push(("Shadows", crate::theme::OVERLAY_SHADOW));
    }
    if scan.is_some() && state.show_features {
        tags.push(("Room edges", crate::theme::INFO));
    }
    if scan.is_some() && state.show_found {
        tags.push(("Found surfaces", crate::theme::SIGNAL));
    }
    if editor.project.companion.enabled
        && state.companion.show_dead_zones
        && super::panels::steps::companion_ui::companion_targets_output(editor, output_id)
    {
        tags.push(("AI zones", crate::theme::LIVE));
    }
    if tags.is_empty() {
        return;
    }
    let summary = tags
        .iter()
        .map(|(label, _)| *label)
        .collect::<Vec<_>>()
        .join(" · ");
    let col = tags[0].1;
    let font = egui::FontId::proportional(11.0);
    let max_text_w = (avail.width() - 28.0).max(80.0);
    let galley = painter.layout(summary, font, col, max_text_w);
    let pill_w = galley.size().x;
    let x = (avail.right() - pill_w - 12.0).max(avail.left() + 8.0);
    // The Focus map draws its key in this corner: go under it instead of vanishing.
    let focus_key = scan.is_some() && state.focus.map;
    let pos = egui::Pos2::new(x, status_tags_top(avail, focus_key));
    let pill_rect = Rect::from_min_size(pos, galley.size()).expand2(EVec2::new(6.0, 3.0));
    painter.rect_filled(pill_rect, 6.0, crate::theme::RAISED.gamma_multiply(0.92));
    painter.rect_stroke(
        pill_rect,
        6.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    painter.galley(pos, galley, col);
}

fn handle_canvas_pan_zoom(
    ui: &egui::Ui,
    editor: &Editor,
    state: &mut CanvasState,
    response: &egui::Response,
    base: Rect,
) -> bool {
    let wants_kb = ui.ctx().egui_wants_keyboard_input();
    let (scroll, zoom_gesture, pointer, middle_down, ctrl, space_down) = ui.input(|i| {
        let mut scroll = EVec2::ZERO;
        let mut zoom = 1.0_f32;
        for e in &i.raw.events {
            match e {
                egui::Event::MouseWheel { delta, unit, .. } => {
                    let scale = match unit {
                        egui::MouseWheelUnit::Point => 1.0,
                        egui::MouseWheelUnit::Line => 40.0,
                        egui::MouseWheelUnit::Page => 400.0,
                    };
                    scroll += *delta * scale;
                }
                egui::Event::Zoom(factor) => zoom *= *factor,
                _ => {}
            }
        }
        (
            scroll,
            zoom,
            i.pointer.hover_pos(),
            i.pointer.middle_down(),
            i.modifiers.ctrl || i.modifiers.command,
            !wants_kb
                && !editor.show_mode
                && !editor.builtin_game_active()
                && i.key_down(egui::Key::Space),
        )
    });
    if (zoom_gesture - 1.0).abs() > f32::EPSILON && response.hovered() {
        if let Some(p) = pointer {
            state.zoom_at(zoom_gesture, p, base);
        }
    }
    if scroll != EVec2::ZERO && response.hovered() {
        if scroll.x.abs() > 0.01 && !ctrl {
            state.pan += scroll;
        } else if scroll.y != 0.0 {
            if let Some(p) = pointer {
                state.zoom_at((scroll.y / 200.0).exp(), p, base);
            }
        }
    }
    let pan_drag = response.dragged() && (middle_down || ctrl || space_down);
    if pan_drag {
        state.pan += response.drag_delta();
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if space_down && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    pan_drag || (space_down && (response.dragged() || response.clicked()))
}

fn attach_projector_trouble_marks(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    map: &Mapping,
    editor: &mut Editor,
    actions: &mut super::panels::Actions,
    output_id: &str,
    clip: Rect,
) {
    let troubled: Vec<_> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.output == output_id && s.visible)
        .filter_map(|s| {
            Some((
                s.id.clone(),
                s.warp.clone(),
                editor.trouble_with(&s.source)?,
            ))
        })
        .collect();
    for (surface, warp, trouble) in troubled {
        let mut bounds = Rect::NOTHING;
        for p in warp.points() {
            bounds.extend_with(map.to_screen(p));
        }
        if bounds.is_finite() {
            let place = super::stage::TroublePlace {
                scope: "projector",
                surface: &surface,
                bounds,
                clip,
                draw: false,
            };
            super::stage::paint_trouble_mark(ui, painter, editor, actions, &trouble, &place);
        }
    }
}

fn paint_room_trouble_marks(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &CanvasState,
    avail: Rect,
    actions: &mut super::panels::Actions,
) {
    let Some(rect) = state.last_rect else {
        return;
    };
    let active_view = match &state.seen_from {
        super::panels::steps::map_views::SeenFrom::Projector => {
            super::panels::steps::map_views::SeenFrom::MainCamera
        }
        other => other.clone(),
    };
    let painter = ui.painter_at(avail);
    let to_screen = |c: lumap_core::geom::Vec2| {
        egui::Pos2::new(
            rect.min.x + c.x as f32 * rect.width(),
            rect.min.y + c.y as f32 * rect.height(),
        )
    };
    let outputs: Vec<String> = editor
        .project
        .outputs
        .iter()
        .map(|o| o.id.clone())
        .collect();
    for out_id in outputs {
        let Some(scan) = editor.scans.get(&out_id) else {
            continue;
        };
        let Some((corr, map, _, _)) = super::panels::steps::map_views::camera_view_for(
            &scan,
            &active_view,
            &editor.project.viewpoints,
        ) else {
            continue;
        };
        let (pw, ph) = (f64::from(map.proj_w), f64::from(map.proj_h));
        let (cw, ch) = (f64::from(corr.cam_w.max(1)), f64::from(corr.cam_h.max(1)));
        let project = |p: lumap_core::geom::Vec2| {
            let c = map.sample(lumap_core::geom::Vec2::new(p.x * pw, p.y * ph))?;
            Some(lumap_core::geom::Vec2::new(c.x / cw, c.y / ch))
        };
        let troubled: Vec<_> = editor
            .project
            .surfaces_for_output(&out_id)
            .into_iter()
            .filter(|s| s.visible)
            .filter_map(|s| {
                Some((
                    s.id.clone(),
                    s.warp.clone(),
                    editor.trouble_with(&s.source)?,
                ))
            })
            .collect();
        for (surface, warp, trouble) in troubled {
            let mut bounds = Rect::NOTHING;
            for (a, b) in super::room_canvas::outline(&warp) {
                let (Some(a), Some(b)) = (project(a), project(b)) else {
                    continue;
                };
                if a.distance(b) <= 0.05 {
                    let (sa, sb) = (to_screen(a), to_screen(b));
                    painter.line_segment([sa, sb], Stroke::new(1.5, crate::theme::LIVE));
                    bounds.extend_with(sa);
                    bounds.extend_with(sb);
                }
            }
            if bounds.is_finite() {
                let place = super::stage::TroublePlace {
                    scope: "room",
                    surface: &surface,
                    bounds,
                    clip: avail,
                    draw: true,
                };
                super::stage::paint_trouble_mark(ui, &painter, editor, actions, &trouble, &place);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;

    #[test]
    fn fit_rect_keeps_aspect() {
        let avail = Rect::from_min_size(Pos2::ZERO, EVec2::new(400.0, 400.0));
        let r = fit_rect(avail, 2.0);
        assert_eq!(r.size(), EVec2::new(400.0, 200.0));
        assert_eq!(r.center(), avail.center());
        let r = fit_rect(avail, 0.5);
        assert_eq!(r.size(), EVec2::new(200.0, 400.0));
        let nan = fit_rect(avail, f32::NAN);
        assert!((nan.size().x / nan.size().y - 16.0 / 9.0).abs() < 1e-5);
    }

    #[test]
    fn zoom_keeps_the_anchor_still() {
        let base = Rect::from_min_size(Pos2::ZERO, EVec2::new(400.0, 200.0));
        let mut s = CanvasState::default();
        let anchor = Pos2::new(100.0, 50.0);
        let before = view_rect(base, s.zoom, s.pan);
        let norm = (
            (anchor.x - before.min.x) / before.width(),
            (anchor.y - before.min.y) / before.height(),
        );
        s.zoom_at(2.0, anchor, base);
        let after = view_rect(base, s.zoom, s.pan);
        let x = after.min.x + norm.0 * after.width();
        let y = after.min.y + norm.1 * after.height();
        assert!((x - anchor.x).abs() < 1e-3 && (y - anchor.y).abs() < 1e-3);
        s.zoom_at(1000.0, anchor, base);
        assert_eq!(s.zoom, MAX_ZOOM);
        s.zoom_at(0.0001, anchor, base);
        assert_eq!(s.zoom, MIN_ZOOM);
        let pan = s.pan;
        s.zoom_at(1.0, anchor, base);
        assert_eq!(s.pan, pan, "no-op zoom leaves the pan alone");
        s.reset_view();
        assert_eq!((s.zoom, s.pan), (1.0, EVec2::ZERO));
    }

    #[test]
    fn the_header_says_what_the_picture_is_in_plain_words() {
        let text = header_text("left", 1920, 1080, 1.5);
        assert_eq!(text, "Projector picture · left  1920×1080  150%");
        assert!(!text.contains("Space"), "no jargon: {text}");
        assert!(NO_ROOM_YET.is_ascii() && NO_ROOM_YET.contains("scan"));
    }

    #[test]
    fn the_overlay_tags_go_under_the_focus_key_instead_of_vanishing() {
        let avail = Rect::from_min_size(Pos2::new(40.0, 20.0), EVec2::new(900.0, 700.0));
        assert_eq!(status_tags_top(avail, false), 28.0);
        let key = super::super::focus_view::legend_rect(avail);
        let under = status_tags_top(avail, true);
        assert_eq!(under, key.bottom() + 6.0);
        assert!(under > key.top() && under < avail.bottom());
    }
}
