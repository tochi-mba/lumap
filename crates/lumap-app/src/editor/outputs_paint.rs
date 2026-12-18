//! Wall rendering callbacks, test/scan pattern painting, countdowns, and wall toasts for outputs.

use super::scan::{reveal, ScanData};
use eframe::egui::{self};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use lumap_render::gpu::GpuRenderer;
use lumap_render::Scene;
use std::sync::Arc;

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
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(renderer) = resources.get_mut::<GpuRenderer>() {
            let [w, h] = self.size;
            if self.key.starts_with("output:") {
                renderer.prepare(&self.key, &self.scene, w, h, self.format);
            } else {
                renderer.prepare_preview(&self.key, &self.scene, w, h, self.format);
            }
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

/// The dark boxes of `beam`, as shares of the frame (left, top, right, bottom): each run of dark
/// pixels along a row, joined with the same run in the rows under it.
pub(super) fn beam_boxes(beam: &lumap_render::scene::BeamRaster) -> Vec<[f32; 4]> {
    let (w, h) = (beam.width as usize, beam.height as usize);
    let mut done: Vec<[usize; 4]> = Vec::new();
    let mut open: Vec<[usize; 4]> = Vec::new();
    for (y, row) in beam.data.chunks_exact(w.max(1)).enumerate() {
        let mut next = Vec::new();
        let mut x = 0;
        while x < w {
            if row[x] < 128 {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < w && row[x] >= 128 {
                x += 1;
            }
            let above = open.iter().position(|b| b[0] == x0 && b[2] == x);
            let top = above.map_or(y, |i| open.swap_remove(i)[1]);
            next.push([x0, top, x, y + 1]);
        }
        done.append(&mut open);
        open = next;
    }
    done.append(&mut open);
    let share = |v: usize, of: usize| v as f32 / of.max(1) as f32;
    done.into_iter()
        .map(|[l, t, r, b]| [share(l, w), share(t, h), share(r, w), share(b, h)])
        .collect()
}

/// Paints black where `beam` says the light must be off.
pub(super) fn paint_beam(
    painter: &egui::Painter,
    rect: egui::Rect,
    beam: &lumap_render::scene::BeamRaster,
) {
    for [l, t, r, b] in beam_boxes(beam) {
        painter.rect_filled(
            egui::Rect::from_min_max(
                rect.lerp_inside(egui::vec2(l, t)),
                rect.lerp_inside(egui::vec2(r, b)),
            ),
            0.0,
            egui::Color32::BLACK,
        );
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

/// How far past the light's place the glow fades out, as a share of the picture's height.
const GLOW_FADE: f32 = 0.018;

/// Makes `quad` (shares of the picture) glow at `level`, 0 to 1, fading out round it: where
/// light would go on the edge of the room that is pointed at in the library.
pub(super) fn paint_edge_glow(
    painter: &egui::Painter,
    rect: egui::Rect,
    quad: &[lumap_core::geom::Vec2; 4],
    level: f32,
) {
    painter.add(edge_glow_mesh(rect, quad, level));
}

fn edge_glow_mesh(rect: egui::Rect, quad: &[lumap_core::geom::Vec2; 4], level: f32) -> egui::Mesh {
    let at = quad.map(|p| rect.min + egui::vec2(p.x as f32, p.y as f32) * rect.size());
    let area: f32 = (0..4)
        .map(|i| {
            let (a, b) = (at[i], at[(i + 1) % 4]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let out = GLOW_FADE * rect.height() * area.signum();
    // Away from the side that starts at each corner.
    let away: [egui::Vec2; 4] = std::array::from_fn(|i| {
        let along = (at[(i + 1) % 4] - at[i]).normalized();
        egui::vec2(along.y, -along.x) * out
    });
    let mut mesh = egui::Mesh::default();
    let colour = crate::theme::SIGNAL.gamma_multiply(0.75 * level);
    for p in at {
        mesh.colored_vertex(p, colour);
    }
    for (i, p) in at.into_iter().enumerate() {
        mesh.colored_vertex(p + away[i] + away[(i + 3) % 4], egui::Color32::TRANSPARENT);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    for i in 0..4 {
        let j = (i + 1) % 4;
        mesh.add_triangle(i, j, 4 + i);
        mesh.add_triangle(j, 4 + j, 4 + i);
    }
    mesh
}

/// Draws a scan pattern pixel for pixel over the whole window.
pub(super) fn paint_pattern(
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

/// Draws a subtle pixel-for-pixel tool stage reticle and hint over `paint_pattern`.
pub(super) fn paint_tool_stage_cursor(
    painter: &egui::Painter,
    rect: egui::Rect,
    cursor: [f32; 2],
    label: &str,
) {
    let cx = rect.min.x + cursor[0].clamp(0.0, 1.0) * rect.width();
    let cy = rect.min.y + cursor[1].clamp(0.0, 1.0) * rect.height();
    let pos = egui::pos2(cx, cy);
    let r = (rect.height() * 0.022).clamp(10.0, 22.0);
    painter.circle_stroke(pos, r, egui::Stroke::new(2.0, crate::theme::SIGNAL));
    painter.line_segment(
        [
            pos - egui::vec2(r * 1.4, 0.0),
            pos + egui::vec2(r * 1.4, 0.0),
        ],
        egui::Stroke::new(1.5, crate::theme::SIGNAL),
    );
    painter.line_segment(
        [
            pos - egui::vec2(0.0, r * 1.4),
            pos + egui::vec2(0.0, r * 1.4),
        ],
        egui::Stroke::new(1.5, crate::theme::SIGNAL),
    );
    let pill = egui::Rect::from_min_size(
        rect.min + egui::vec2(14.0, 14.0),
        egui::vec2((rect.width() - 28.0).clamp(120.0, 440.0), 26.0),
    );
    painter.rect_filled(
        pill,
        egui::CornerRadius::same(8),
        egui::Color32::from_black_alpha(200),
    );
    painter.text(
        pill.left_center() + egui::vec2(10.0, 0.0),
        egui::Align2::LEFT_CENTER,
        format!("{label} -- Tool stage (Arrows/Pad move, Enter saves, click tile exits)"),
        egui::FontId::proportional(12.0),
        crate::theme::SIGNAL,
    );
}

/// Active Set up calibration session shown pixel-for-pixel over a running show.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveToolStage {
    /// Projector showing the tool pattern.
    pub projector: String,
    /// Calibration test pattern on the Tool stage.
    pub pattern: lumap_core::project::TestPattern,
    /// Normalized cursor (`0..=1`) steered by keyboard, controller, or phone remote.
    pub cursor: [f32; 2],
}

/// Renders the Library panel's active Tool stage bar and processes keyboard navigation.
pub(super) fn render_tool_stage_bar(
    ui: &mut egui::Ui,
    editor: &mut super::Editor,
    active_tool: &mut Option<ActiveToolStage>,
) {
    use lumap_session::state::tool_stage::{ToolButton, ToolKind};
    if !editor.tool_stage_active() {
        *active_tool = None;
        return;
    }
    let snap = editor.tool_stage_snapshot();
    if let (Some(ToolKind::Pattern(pattern)), Some(projector)) = (snap.kind, snap.projector.clone())
    {
        *active_tool = Some(ActiveToolStage {
            projector,
            pattern,
            cursor: snap.cursor,
        });
    }
    let Some(tool) = active_tool.clone() else {
        return;
    };
    let mut step = |key, btn| {
        if ui.input(|i| i.key_pressed(key)) {
            let _ = editor.tool_stage_button(btn);
        }
    };
    step(egui::Key::ArrowLeft, ToolButton::Left);
    step(egui::Key::ArrowRight, ToolButton::Right);
    step(egui::Key::ArrowUp, ToolButton::Up);
    step(egui::Key::ArrowDown, ToolButton::Down);
    let mut save = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut exit = ui.input(|i| i.key_pressed(egui::Key::Escape));
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(
            egui::RichText::new(format!("Tool stage active on {}", tool.projector))
                .color(crate::theme::SIGNAL)
                .small(),
        );
        ui.horizontal_wrapped(|ui| {
            save |= ui.small_button("Save point").clicked();
            exit |= ui.small_button("Exit tool").clicked();
        });
    });
    ui.add_space(4.0);
    if save {
        save_tool_stage_result(editor, active_tool);
    } else if exit {
        exit_set_up_tool(editor, active_tool);
    }
}

/// Persists the current Tool stage result as a single undo step and exits the Tool stage.
pub(super) fn save_tool_stage_result(
    editor: &mut super::Editor,
    active_tool: &mut Option<ActiveToolStage>,
) {
    if editor.tool_stage_button(lumap_session::state::tool_stage::ToolButton::Select) {
        *active_tool = None;
    }
}

/// Removes the Set up Tool stage without modifying the running show.
pub(super) fn exit_set_up_tool(
    editor: &mut super::Editor,
    active_tool: &mut Option<ActiveToolStage>,
) {
    let _ = editor.exit_tool_stage();
    *active_tool = None;
}

/// Toggles a Set up pattern tile pixel-for-pixel on the Tool stage without overwriting the show.
pub(super) fn toggle_set_up_tool(
    editor: &mut super::Editor,
    projector: Option<String>,
    active_tool: &mut Option<ActiveToolStage>,
    pattern: lumap_core::project::TestPattern,
) -> bool {
    let Some(projector) = projector else {
        editor.problem("Add a projector in Rig first.");
        return false;
    };
    let on = editor.toggle_tool_stage(
        &projector,
        lumap_session::state::tool_stage::ToolKind::Pattern(pattern),
    );
    *active_tool = if on {
        Some(ActiveToolStage {
            projector,
            pattern,
            cursor: editor.tool_stage_snapshot().cursor,
        })
    } else {
        None
    };
    on
}

/// Draws one moment of the reveal over the whole window: what this projector's scan found, on
/// the real wall it was found on.
pub(super) fn paint_reveal(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: &str,
    moment: reveal::Moment,
    scan: &Arc<ScanData>,
    lamps: &[[f32; 2]],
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
            lamps,
        );
    }
}

/// A ring where a tracked hand points, in normalised projector coordinates, with a filled
/// centre while it pinches.
pub(super) fn draw_hand_cursor(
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

/// Renders a dark-glass notification banner along the top edge of an active projector window.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn draw_wall_toast(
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
    // At most 72 % of the window, never wider than the window less its margins.
    let max_w = rect.width() - 24.0;
    let max_text_w = (rect.width() * 0.72 - pad.x * 2.0)
        .min(max_w - pad.x * 2.0)
        .max(40.0);
    let galley = painter.layout(
        text.to_string(),
        font,
        egui::Color32::from_rgba_unmultiplied(245, 245, 248, a),
        max_text_w,
    );
    let box_size = galley.size() + pad * 2.0;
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
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, a),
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

/// Renders a low-contrast calm indicator dot in the top-right corner during Focus Mode.
pub(super) fn draw_wall_calm_dot(
    painter: &egui::Painter,
    rect: egui::Rect,
    dot: &lumap_core::focus::SoftToastIndicator,
) {
    if rect.width() < 60.0 || rect.height() < 60.0 {
        return;
    }
    let center = egui::pos2(rect.max.x - 24.0, rect.min.y + 24.0);
    let color =
        egui::Color32::from_rgba_unmultiplied(dot.accent[0], dot.accent[1], dot.accent[2], 175);
    painter.circle_filled(center, 6.0, color);
    painter.circle_stroke(
        center,
        8.5,
        egui::Stroke::new(
            1.2,
            egui::Color32::from_rgba_unmultiplied(dot.accent[0], dot.accent[1], dot.accent[2], 80),
        ),
    );
    if dot.count > 1 {
        painter.text(
            center + egui::vec2(-12.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            format!("{}", dot.count),
            egui::FontId::proportional(11.0),
            egui::Color32::from_rgba_unmultiplied(230, 232, 238, 175),
        );
    }
}

/// Renders a dark-backdrop pre-show countdown ring + remaining seconds on projector outputs.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn draw_countdown(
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
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 230),
    );
    let c = rect.center();
    let r = (rect.height() * 0.16).clamp(24.0, 96.0);
    painter.circle_stroke(
        c,
        r,
        egui::Stroke::new((r * 0.11).max(3.0), crate::theme::LINE),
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
        // Wrapped to most of the window so a long message never runs off the wall.
        let galley = painter.layout(
            message.to_string(),
            egui::FontId::proportional((rect.height() * 0.038).clamp(14.0, 32.0)),
            crate::theme::SIGNAL,
            (rect.width() * 0.8).max(40.0),
        );
        let top = egui::pos2(
            c.x - galley.size().x * 0.5,
            c.y + r + (rect.height() * 0.05).max(18.0),
        );
        painter.galley(top, galley, crate::theme::SIGNAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::geom::Vec2;

    #[test]
    fn the_glow_covers_the_edge_and_fades_out_all_round_it() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 500.0));
        let turned = |mut q: [Vec2; 4]| {
            q.reverse();
            q
        };
        let edge = [
            Vec2::new(0.2, 0.5),
            Vec2::new(0.8, 0.5),
            Vec2::new(0.8, 0.52),
            Vec2::new(0.2, 0.52),
        ];
        for quad in [edge, turned(edge)] {
            let mesh = edge_glow_mesh(rect, &quad, 1.0);
            let on = egui::Rect::from_min_max(egui::pos2(200.0, 250.0), egui::pos2(800.0, 260.0));
            for (k, v) in mesh.vertices.iter().enumerate() {
                if k < 4 {
                    assert!(on.expand(0.01).contains(v.pos) && v.color.a() > 150);
                } else {
                    assert!(!on.contains(v.pos), "{:?}", v.pos);
                    assert!(on.expand(9.1).contains(v.pos), "{:?}", v.pos);
                    assert_eq!(v.color, egui::Color32::TRANSPARENT);
                }
            }
            assert_eq!(mesh.indices.len(), 30);
        }
        assert_eq!(edge_glow_mesh(rect, &edge, 0.0).vertices[0].color.a(), 0);
    }
}
