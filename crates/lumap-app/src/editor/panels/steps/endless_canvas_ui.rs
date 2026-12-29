//! *Endless canvas* Wall app UI (`app-endless-canvas`): interactive tile-tree vector canvas
//! wired to [`lumap_core::endless_canvas`] inside Library -> **Wall apps**.
//!
//! Supports mouse drawing, scroll-wheel zoom about the pointer, right-drag panning, Blackout
//! guarding, *Undo stroke*, eased *Back to the start*, confirmed single-undo *Clear everything*,
//! off-screen nearest-stroke arrow, expert `"Depth N"` readout, and atomic JSON persistence.

use crate::editor::Editor;
use super::super::grid;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2};
use lumap_core::endless_canvas::{
    CanvasView, EndlessCanvas, TileKey, TwoHandZoomGate, CLEAR_CONFIRM_NO, CLEAR_CONFIRM_PROMPT,
    CLEAR_CONFIRM_YES, MAX_STROKE_CHANNEL, NO_CAMERA_LINE, RESET_EASE_SECS, TILE_TITLE, WALL_HINT,
    WALL_HINT_SECS,
};
use lumap_core::project::CameraRole;
use std::path::{Path, PathBuf};

/// Persisted canvas filename inside the show's folder.
pub const CANVAS_FILE: &str = "endless_canvas.json";
/// Status line when a camera is attached but no hand is seen yet.
pub const WAIT_HAND_LINE: &str = "Hold a hand up, flat, in the camera's view";
/// Card control label for stroke colour.
pub const COLOUR_LABEL: &str = "Colour";
/// Card control label for stroke line width.
pub const WIDTH_LABEL: &str = "Line width";
/// Card control label for undoing one stroke or clear.
pub const UNDO_LABEL: &str = "Undo stroke";
/// Card control label for easing back to depth 0.
pub const RESET_LABEL: &str = "Back to the start";
/// Card control label for requesting a full clear.
pub const CLEAR_LABEL: &str = "Clear everything";
/// Card control label for music glow breathing.
pub const MUSIC_LABEL: &str = "Breathe with music";

/// Persistent UI state for the *Endless canvas* card (stored in egui temp data or tests).
#[derive(Debug, Clone)]
pub struct EndlessCanvasUiState {
    /// Whether the card is unfolded under the *Endless canvas* tile.
    pub open: bool,
    /// Sparse vector canvas anchored in integer tiles.
    pub canvas: EndlessCanvas,
    /// Current anchor tile and fractional zoom octave.
    pub view: CanvasView,
    /// Selected stroke RGB colour (always clamped below full white).
    pub colour_rgb: [u8; 3],
    /// Selected line width relative to the current tile.
    pub line_width: f64,
    /// Whether stroke glow gently breathes with the music bar.
    pub music_breathe: bool,
    /// Whether the clear confirmation prompt is showing.
    pub confirm_clear: bool,
    /// In-progress mouse stroke `(tile, points)`.
    pub active_stroke: Option<(TileKey, Vec<[f64; 2]>)>,
    /// Remaining seconds for the eased *Back to the start* transition.
    pub reset_ease_left: f64,
    /// Remaining seconds for the opening hint on the dark canvas.
    pub hint_secs_left: f64,
    /// Two-hand 0.3 s zoom arming gate.
    pub zoom_gate: TwoHandZoomGate,
    loaded_dir: Option<PathBuf>,
}

impl Default for EndlessCanvasUiState {
    fn default() -> Self {
        Self {
            open: false,
            canvas: EndlessCanvas::new(),
            view: CanvasView::default(),
            colour_rgb: [120, 210, MAX_STROKE_CHANNEL],
            line_width: 0.012,
            music_breathe: true,
            confirm_clear: false,
            active_stroke: None,
            reset_ease_left: 0.0,
            hint_secs_left: 0.0,
            zoom_gate: TwoHandZoomGate::new(),
            loaded_dir: None,
        }
    }
}

impl EndlessCanvasUiState {
    /// Saves the canvas atomically to `<dir>/endless_canvas.json`.
    pub fn save_to_dir(&self, dir: &Path) -> Result<(), String> {
        let json = self
            .canvas
            .to_json()
            .map_err(|e| format!("Could not save endless canvas: {e}"))?;
        let final_path = dir.join(CANVAS_FILE);
        let tmp_path = dir.join(format!("{CANVAS_FILE}.tmp"));
        std::fs::write(&tmp_path, json)
            .map_err(|e| format!("Could not write endless canvas: {e}"))?;
        std::fs::rename(&tmp_path, &final_path)
            .map_err(|e| format!("Could not replace endless canvas: {e}"))
    }

    /// Loads `<dir>/endless_canvas.json` if present, keeping an empty canvas otherwise.
    pub fn load_from_dir(&mut self, dir: &Path) {
        let path = dir.join(CANVAS_FILE);
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(loaded) = EndlessCanvas::from_json(&text) {
                self.canvas = loaded;
            }
        }
        self.loaded_dir = Some(dir.to_path_buf());
    }

    fn sync_dir(&mut self, editor: &Editor) {
        let dir = editor.base_dir();
        let next = (!dir.as_os_str().is_empty()).then_some(dir);
        if next != self.loaded_dir {
            if let Some(d) = &next {
                self.load_from_dir(d);
            } else {
                self.loaded_dir = None;
            }
        }
    }

    /// Advances eased *Back to the start* and opening hint timers by `dt_secs`.
    pub fn step_timers(&mut self, dt_secs: f64) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.25)
        } else {
            0.0
        };
        if self.hint_secs_left > 0.0 {
            self.hint_secs_left = (self.hint_secs_left - dt).max(0.0);
        }
        if self.reset_ease_left > 0.0 {
            let frac = (dt / self.reset_ease_left).clamp(0.0, 1.0);
            let depth = self.view.depth_value();
            self.view.zoom_by(-depth * frac, dt);
            let target = CanvasView::default();
            let (cur_t, cur_l) = self.view.anchor.reexpress(self.view.local, 0);
            let dx = (target.anchor.tx - cur_t.tx) as f64 + (target.local[0] - cur_l[0]);
            let dy = (target.anchor.ty - cur_t.ty) as f64 + (target.local[1] - cur_l[1]);
            self.view.pan(dx * frac, dy * frac);
            self.reset_ease_left = (self.reset_ease_left - dt).max(0.0);
            if self.reset_ease_left == 0.0 {
                self.view = target;
            }
        }
    }

    /// Triggers an eased 2 s zoom back to depth 0.
    pub fn start_reset(&mut self) {
        self.reset_ease_left = RESET_EASE_SECS;
    }

    /// Begins, extends, or finishes a stroke unless Blackout is active.
    pub fn pointer_draw(&mut self, pos: Option<[f64; 2]>, blackout: bool) {
        if blackout {
            self.active_stroke = None;
            return;
        }
        match pos {
            Some(local) => {
                let Some((_, pts)) = self.active_stroke.as_mut() else {
                    self.active_stroke = Some((self.view.anchor, vec![local]));
                    return;
                };
                if pts.last().is_none_or(|p| {
                    let dx = p[0] - local[0];
                    let dy = p[1] - local[1];
                    dx * dx + dy * dy > 1e-6
                }) {
                    pts.push(local);
                }
            }
            None => {
                if let Some((tile, pts)) = self.active_stroke.take() {
                    let _ = self.canvas.add_stroke(
                        tile,
                        pts,
                        self.colour_rgb,
                        self.line_width,
                        false,
                    );
                }
            }
        }
    }
}

/// Draws the *Endless canvas* tile picture: a spiral getting smaller toward the centre on dark.
pub fn tile_shapes(img: Rect, out: &mut Vec<Shape>) {
    out.push(Shape::rect_filled(img, 4.0, crate::theme::INK));
    out.push(Shape::rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        StrokeKind::Inside,
    ));
    let center = img.center();
    let max_r = img.width().min(img.height()) * 0.40;
    let mut pts = Vec::with_capacity(40);
    for i in 0..40_u32 {
        let t = f32::from(i) / 39.0;
        let angle = t * std::f32::consts::TAU * 2.75;
        let r = max_r * (1.0 - t * 0.88);
        pts.push(Pos2::new(
            center.x + angle.cos() * r,
            center.y + angle.sin() * r,
        ));
    }
    let stroke = Stroke::new(1.5, Color32::from_rgb(120, 210, MAX_STROKE_CHANNEL));
    out.push(Shape::line(pts, stroke));
}

/// Renders the *Endless canvas* tile and, when open, its interactive card inside **Wall apps**.
pub fn section(ui: &mut egui::Ui, editor: &Editor, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    let matches = q.is_empty()
        || TILE_TITLE.to_ascii_lowercase().contains(&q)
        || "zoom draw infinite spiral hands tile".contains(&q);
    if !matches {
        return false;
    }
    let state_id = ui.make_persistent_id("lumap-endless-canvas-ui");
    let mut state: EndlessCanvasUiState = ui.data(|d| d.get_temp(state_id)).unwrap_or_default();
    state.sync_dir(editor);
    let dt = f64::from(ui.input(|i| i.unstable_dt));
    state.step_timers(dt);

    let mut toggled = false;
    grid(ui, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(112.0, 92.0), Sense::click());
        let img = Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.width() * 9.0 / 16.0));
        let mut shapes = Vec::new();
        tile_shapes(img, &mut shapes);
        for s in shapes {
            ui.painter().add(s);
        }
        let label_pos = Pos2::new(rect.center().x, img.bottom() + 14.0);
        ui.painter().text(
            label_pos,
            egui::Align2::CENTER_CENTER,
            TILE_TITLE,
            egui::FontId::proportional(11.5),
            crate::theme::TEXT,
        );
        let resp = resp.on_hover_text(WALL_HINT);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, TILE_TITLE));
        if resp.clicked() {
            state.open = !state.open;
            if state.open {
                state.hint_secs_left = WALL_HINT_SECS;
            }
            toggled = true;
        }
    });

    if state.open {
        card(ui, editor, &mut state);
    }
    if toggled || state.reset_ease_left > 0.0 || state.hint_secs_left > 0.0 {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(state_id, state));
    true
}

fn card(ui: &mut egui::Ui, editor: &Editor, state: &mut EndlessCanvasUiState) {
    let has_camera = editor.project.camera.camera_for(CameraRole::Main).is_some();
    let status = if has_camera {
        WAIT_HAND_LINE
    } else {
        NO_CAMERA_LINE
    };
    crate::theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(TILE_TITLE).family(crate::theme::strong_family()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(state.view.depth_label()).weak().small());
            });
        });
        ui.label(RichText::new(status).weak().small());
        draw_pad(ui, editor, state);
        controls(ui, editor, state);
    });
}

fn draw_pad(ui: &mut egui::Ui, editor: &Editor, state: &mut EndlessCanvasUiState) {
    let width = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 132.0), Sense::drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::BLACK);
    let center = rect.center();
    let span = rect.width().min(rect.height()).max(1.0);
    let to_screen = |pt: [f64; 2]| {
        Pos2::new(
            center.x + (pt[0] * f64::from(span)) as f32,
            center.y + (pt[1] * f64::from(span)) as f32,
        )
    };
    let mut visible = 0usize;
    for s in state.canvas.visible_strokes(state.view) {
        let pts: Vec<Pos2> = s
            .points
            .iter()
            .map(|&p| to_screen(state.view.project_point(s.tile, p)))
            .collect();
        if pts.len() >= 2 {
            visible += 1;
            let [r, g, b] = s.color_rgb;
            let px_w = ((s.width * f64::from(span)) as f32).clamp(1.0, 10.0);
            painter.add(Shape::line(pts, Stroke::new(px_w, Color32::from_rgb(r, g, b))));
        }
    }
    if visible == 0 {
        if let Some(dir) = state.canvas.nearest_stroke_direction(state.view) {
            let (dx, dy) = (dir[0] as f32, dir[1] as f32);
            let tip = Pos2::new(center.x + dx * 26.0, center.y + dy * 26.0);
            let left = Pos2::new(tip.x - dx * 7.0 - dy * 5.0, tip.y - dy * 7.0 + dx * 5.0);
            let right = Pos2::new(tip.x - dx * 7.0 + dy * 5.0, tip.y - dy * 7.0 - dx * 5.0);
            let arrow_stroke = Stroke::new(1.5, crate::theme::SIGNAL);
            painter.line_segment([center, tip], arrow_stroke);
            painter.line_segment([tip, left], arrow_stroke);
            painter.line_segment([tip, right], arrow_stroke);
        }
    }
    if state.hint_secs_left > 0.0 && !editor.show_mode {
        painter.text(
            Pos2::new(center.x, rect.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
            WALL_HINT,
            egui::FontId::proportional(10.0),
            Color32::from_gray(150),
        );
    }
    if resp.hovered() {
        let scroll = ui.input(|i| f64::from(i.raw_scroll_delta.y));
        if scroll.abs() > 0.1 {
            let dt = f64::from(ui.input(|i| i.unstable_dt)).max(1.0 / 60.0);
            state.view.zoom_by(scroll * 0.01, dt);
        }
    }
    let right_drag = ui.input(|i| i.pointer.secondary_down());
    if resp.dragged() && right_drag {
        let delta = resp.drag_delta();
        let inv = 1.0 / f64::from(span) / state.view.frac_depth.exp2();
        state.view.pan(-f64::from(delta.x) * inv, -f64::from(delta.y) * inv);
    } else if resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let scale = state.view.frac_depth.exp2();
            let lx = state.view.local[0] + f64::from(pos.x - center.x) / f64::from(span) / scale;
            let ly = state.view.local[1] + f64::from(pos.y - center.y) / f64::from(span) / scale;
            state.pointer_draw(Some([lx, ly]), editor.project.blackout);
        }
    } else if resp.drag_stopped() {
        state.pointer_draw(None, editor.project.blackout);
        persist_if_open(editor, state);
    }
}

fn controls(ui: &mut egui::Ui, editor: &Editor, state: &mut EndlessCanvasUiState) {
    let mut rgb = state.colour_rgb;
    if ui.horizontal(|ui| {
        ui.label(COLOUR_LABEL);
        ui.color_edit_button_srgb(&mut rgb).changed()
    })
    .inner
    {
        state.colour_rgb = rgb.map(|c| c.min(MAX_STROKE_CHANNEL));
    }
    ui.horizontal(|ui| {
        ui.label(WIDTH_LABEL);
        ui.add(egui::Slider::new(&mut state.line_width, 0.002..=0.08).show_value(true));
    });
    ui.checkbox(&mut state.music_breathe, MUSIC_LABEL);
    ui.horizontal_wrapped(|ui| {
        if ui.button(UNDO_LABEL).clicked() {
            if state.canvas.undo() {
                persist_if_open(editor, state);
            }
        }
        if ui.button(RESET_LABEL).clicked() {
            state.start_reset();
        }
        if ui.button(CLEAR_LABEL).clicked() {
            state.confirm_clear = true;
        }
    });
    if state.confirm_clear {
        ui.horizontal_wrapped(|ui| {
            ui.label(CLEAR_CONFIRM_PROMPT);
            if ui.button(CLEAR_CONFIRM_YES).clicked() {
                state.canvas.clear_all();
                state.confirm_clear = false;
                persist_if_open(editor, state);
            }
            if ui.button(CLEAR_CONFIRM_NO).clicked() {
                state.confirm_clear = false;
            }
        });
    }
}

fn persist_if_open(editor: &Editor, state: &EndlessCanvasUiState) {
    let dir = editor.base_dir();
    if !dir.as_os_str().is_empty() {
        let _ = state.save_to_dir(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_tile_picture_stays_inside_its_bounds() {
        let img = Rect::from_min_size(Pos2::new(8.0, 12.0), Vec2::new(112.0, 63.0));
        let mut shapes = Vec::new();
        tile_shapes(img, &mut shapes);
        assert!(shapes.len() >= 3);
        let bounds = img.expand(2.0);
        for s in &shapes {
            assert!(bounds.contains_rect(s.visual_bounding_rect()));
        }
    }

    #[test]
    fn drawing_blackout_clear_undo_and_disk_round_trip() {
        let mut state = EndlessCanvasUiState::default();
        // Blackout suppresses drawing cleanly.
        state.pointer_draw(Some([0.2, 0.2]), true);
        state.pointer_draw(Some([0.6, 0.6]), true);
        state.pointer_draw(None, true);
        assert_eq!(state.canvas.stroke_count(), 0);

        // Normal draw creates a stroke and survives save/reload byte-for-byte.
        state.colour_rgb = [255, 255, 255];
        state.pointer_draw(Some([0.2, 0.2]), false);
        state.pointer_draw(Some([0.6, 0.6]), false);
        state.pointer_draw(None, false);
        assert_eq!(state.canvas.stroke_count(), 1);

        let tmp = std::env::temp_dir().join(format!("lumap_endless_ui_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap_or_else(|e| panic!("{e}"));
        state.save_to_dir(&tmp).unwrap_or_else(|e| panic!("{e}"));
        let before =
            std::fs::read(tmp.join(CANVAS_FILE)).unwrap_or_else(|e| panic!("{e}"));

        let mut reloaded = EndlessCanvasUiState::default();
        reloaded.load_from_dir(&tmp);
        assert_eq!(reloaded.canvas.stroke_count(), 1);
        reloaded
            .save_to_dir(&tmp)
            .unwrap_or_else(|e| panic!("{e}"));
        let after =
            std::fs::read(tmp.join(CANVAS_FILE)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(before, after);

        // Clear + single undo restores the stroke.
        reloaded.canvas.clear_all();
        assert_eq!(reloaded.canvas.stroke_count(), 0);
        assert!(reloaded.canvas.undo());
        assert_eq!(reloaded.canvas.stroke_count(), 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn reset_eases_back_to_depth_zero_and_zoom_gate_needs_hold() {
        let mut state = EndlessCanvasUiState::default();
        state.view.zoom_by(1.0, 1.0);
        assert!(state.view.depth_value() > 0.5);
        state.start_reset();
        for _ in 0..20 {
            state.step_timers(0.15);
        }
        assert!(state.view.depth_value().abs() < 1e-6);
        assert!(!state.zoom_gate.update(true, 0.05));
    }
}
