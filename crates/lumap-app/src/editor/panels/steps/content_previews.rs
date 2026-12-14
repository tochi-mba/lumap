//! Cached preview textures and dark-themed procedural icons for Content library tiles.

use super::super::super::thumbs::{downscale, fit_rect};
use super::content::{LibraryState, Tile, PREVIEW_EVERY, TILE};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use lumap_core::looks::LOOKS;
use lumap_core::project::{GeneratorKind, PaintInput, RoomEffect, TestPattern};

/// A tile: aspect-preserving preview, wrapped/ellipsized name, hover text; click applies it,
/// dragging carries it to the canvas. Returns `(response, is_visible)`.
pub fn tile_response(
    ui: &mut egui::Ui,
    t: &Tile,
    name: &str,
    hint: &str,
    preview: impl FnOnce(&egui::Context) -> Option<(egui::TextureId, (u32, u32))>,
) -> (egui::Response, bool) {
    let size = egui::vec2(TILE, TILE * 9.0 / 16.0 + 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    if !ui.is_rect_visible(rect) {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        response.dnd_set_drag_payload(t.clone());
        return (response, false);
    }
    let tex = preview(ui.ctx());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let painter = ui.painter_at(rect);
    let hovered = response.hovered() || response.dragged();
    painter.rect_filled(rect, 8.0, crate::theme::RAISED);
    let img = Rect::from_min_size(
        rect.min + egui::vec2(4.0, 4.0),
        egui::vec2(TILE - 8.0, TILE * 9.0 / 16.0 - 8.0),
    );
    match tex {
        Some((id, (pw, ph))) => {
            painter.rect_filled(img, 4.0, crate::theme::INK);
            let fitted = fit_rect(img, pw, ph);
            painter.image(
                id,
                fitted,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            draw_fallback_preview(&painter, img, t);
        }
    }
    let mut job = egui::text::LayoutJob::single_section(
        name.to_string(),
        egui::TextFormat {
            font_id: egui::FontId::proportional(11.5),
            color: crate::theme::TEXT,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: TILE - 12.0,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.fonts_mut(|f| f.layout_job(job));
    let text_pos = egui::pos2(
        rect.min.x + 6.0,
        (rect.max.y - 5.0 - galley.size().y).max(img.bottom() + 2.0),
    );
    painter.galley(text_pos, galley, crate::theme::TEXT);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(
            1.0,
            if hovered {
                crate::theme::SIGNAL
            } else {
                crate::theme::LINE
            },
        ),
        egui::StrokeKind::Inside,
    );
    response.dnd_set_drag_payload(t.clone());
    (response.on_hover_text(hint), true)
}

/// Draws the fallback dark-themed icon preview when a tile has no uploaded bitmap texture yet.
pub fn draw_fallback_preview(painter: &egui::Painter, img: Rect, tile: &Tile) {
    match tile {
        Tile::White => {
            painter.rect_filled(img, 4.0, crate::theme::TEXT);
            painter.rect_stroke(
                img,
                4.0,
                Stroke::new(1.0, crate::theme::LINE),
                egui::StrokeKind::Inside,
            );
        }
        Tile::Room(effect) => draw_room_effect(painter, img, *effect),
        Tile::Paint(input) => draw_paint_input(painter, img, *input),
        Tile::Camera => draw_camera_preview(painter, img),
        Tile::Pet => draw_pet_preview(painter, img),
        Tile::Illusion(shape) => draw_illusion_preview(painter, img, *shape),
        Tile::Source(_) => draw_media_placeholder(painter, img),
        _ => {
            painter.rect_filled(img, 4.0, crate::theme::INK);
        }
    }
}

#[allow(clippy::too_many_lines)]
fn draw_room_effect(painter: &egui::Painter, img: Rect, effect: RoomEffect) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let c = img.center();
    let w = img.width();
    let h = img.height();
    match effect {
        RoomEffect::Trace => {
            let box_r = Rect::from_center_size(c, Vec2::new(w * 0.56, h * 0.58));
            painter.rect_stroke(
                box_r,
                2.0,
                Stroke::new(1.6, crate::theme::SIGNAL),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(img.left() + w * 0.12, img.bottom() - h * 0.22),
                    Pos2::new(img.right() - w * 0.12, img.bottom() - h * 0.22),
                ],
                Stroke::new(1.5, crate::theme::INFO),
            );
        }
        RoomEffect::Letters => {
            let font = egui::FontId::monospace(10.0);
            for (dx, dy, ch, col) in [
                (-0.22, -0.18, "A", crate::theme::SIGNAL),
                (0.0, -0.05, "L", crate::theme::TEXT),
                (0.22, 0.08, "M", crate::theme::INFO),
            ] {
                painter.text(
                    Pos2::new(c.x + w * dx, c.y + h * dy),
                    egui::Align2::CENTER_CENTER,
                    ch,
                    font.clone(),
                    col,
                );
            }
            painter.line_segment(
                [
                    Pos2::new(c.x - w * 0.28, img.bottom() - h * 0.18),
                    Pos2::new(c.x + w * 0.28, img.bottom() - h * 0.18),
                ],
                Stroke::new(2.0, crate::theme::MUTED),
            );
        }
        RoomEffect::ShadowFill => {
            painter.circle_filled(Pos2::new(c.x, c.y - h * 0.12), h * 0.16, crate::theme::INFO);
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x, c.y + h * 0.18),
                    Vec2::new(w * 0.28, h * 0.34),
                ),
                CornerRadius::same(4),
                crate::theme::SIGNAL.linear_multiply(0.8),
            );
        }
        RoomEffect::ShadowMonsters => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::new(w * 0.44, h * 0.62)),
                CornerRadius::same(8),
                crate::theme::RAISED,
            );
            painter.circle_filled(
                Pos2::new(c.x - w * 0.09, c.y - h * 0.08),
                2.5,
                crate::theme::SIGNAL,
            );
            painter.circle_filled(
                Pos2::new(c.x + w * 0.09, c.y - h * 0.08),
                2.5,
                crate::theme::SIGNAL,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w * 0.1, c.y + h * 0.12),
                    Pos2::new(c.x + w * 0.1, c.y + h * 0.12),
                ],
                Stroke::new(1.5, crate::theme::TEXT),
            );
        }
        RoomEffect::Snow => {
            for (dx, dy) in [
                (-0.28, -0.22),
                (-0.08, -0.10),
                (0.14, -0.25),
                (0.26, -0.04),
                (-0.18, 0.12),
                (0.06, 0.10),
            ] {
                painter.circle_filled(
                    Pos2::new(c.x + w * dx, c.y + h * dy),
                    1.6,
                    crate::theme::TEXT,
                );
            }
            painter.line_segment(
                [
                    Pos2::new(img.left() + 6.0, img.bottom() - 7.0),
                    Pos2::new(img.right() - 6.0, img.bottom() - 7.0),
                ],
                Stroke::new(2.2, crate::theme::INFO),
            );
        }
        RoomEffect::Bounce => {
            painter.line_segment(
                [
                    Pos2::new(img.left() + 8.0, img.bottom() - 8.0),
                    Pos2::new(c.x, c.y + 4.0),
                ],
                Stroke::new(1.2, crate::theme::MUTED),
            );
            painter.circle_filled(
                Pos2::new(c.x + w * 0.14, c.y - h * 0.16),
                4.5,
                crate::theme::SIGNAL,
            );
            painter.line_segment(
                [
                    Pos2::new(img.left() + 6.0, img.bottom() - 7.0),
                    Pos2::new(img.right() - 6.0, img.bottom() - 7.0),
                ],
                Stroke::new(1.8, crate::theme::INFO),
            );
        }
        RoomEffect::MarbleRun => {
            painter.line_segment(
                [
                    Pos2::new(img.left() + 6.0, img.top() + h * 0.30),
                    Pos2::new(img.right() - 8.0, img.top() + h * 0.56),
                ],
                Stroke::new(1.6, crate::theme::INFO),
            );
            painter.line_segment(
                [
                    Pos2::new(img.left() + 8.0, img.bottom() - h * 0.20),
                    Pos2::new(img.right() - 6.0, img.bottom() - h * 0.38),
                ],
                Stroke::new(1.6, crate::theme::MUTED),
            );
            painter.circle_filled(
                Pos2::new(c.x - w * 0.10, img.top() + h * 0.36),
                3.2,
                crate::theme::SIGNAL,
            );
            painter.circle_filled(
                Pos2::new(c.x + w * 0.16, img.bottom() - h * 0.34),
                3.2,
                crate::theme::TEXT,
            );
        }
        // Physics and nature: their tiles are drawn with the other next-generation effects.
        RoomEffect::Waterfall
        | RoomEffect::ShadowVines
        | RoomEffect::AcousticRipples
        | RoomEffect::Fireflies => {}
    }
}

fn draw_paint_input(painter: &egui::Painter, img: Rect, input: PaintInput) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let c = img.center();
    let w = img.width();
    let h = img.height();
    let stroke_col = match input {
        PaintInput::Light => crate::theme::SIGNAL,
        PaintInput::Hand => crate::theme::INFO,
    };
    let pts = [
        Pos2::new(c.x - w * 0.30, c.y + h * 0.18),
        Pos2::new(c.x - w * 0.10, c.y - h * 0.16),
        Pos2::new(c.x + w * 0.10, c.y + h * 0.14),
        Pos2::new(c.x + w * 0.28, c.y - h * 0.10),
    ];
    painter.add(egui::Shape::line(
        pts.to_vec(),
        Stroke::new(2.2, stroke_col),
    ));
    let dot_col = match input {
        PaintInput::Light => Color32::WHITE,
        PaintInput::Hand => crate::theme::SIGNAL,
    };
    painter.circle_filled(pts[3], 3.5, dot_col);
}

fn draw_camera_preview(painter: &egui::Painter, img: Rect) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let c = img.center();
    let r = img.height() * 0.26;
    painter.circle_stroke(c, r, Stroke::new(1.8, crate::theme::INFO));
    painter.circle_stroke(c, r * 0.45, Stroke::new(1.2, crate::theme::TEXT));
    painter.circle_filled(
        Pos2::new(img.right() - 10.0, img.top() + 8.0),
        3.0,
        crate::theme::LIVE,
    );
}

fn draw_pet_preview(painter: &egui::Painter, img: Rect) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let c = img.center();
    let r = img.height() * 0.30;
    painter.circle_filled(c, r, crate::theme::SIGNAL.linear_multiply(0.24));
    painter.circle_stroke(c, r, Stroke::new(1.6, crate::theme::SIGNAL));
    painter.circle_filled(
        Pos2::new(c.x - r * 0.35, c.y - r * 0.1),
        2.2,
        crate::theme::TEXT,
    );
    painter.circle_filled(
        Pos2::new(c.x + r * 0.35, c.y - r * 0.1),
        2.2,
        crate::theme::TEXT,
    );
}

fn draw_illusion_preview(
    painter: &egui::Painter,
    img: Rect,
    shape: lumap_core::illusion::IllusionShape,
) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let c = img.center();
    let r = img.height() * 0.32;
    match shape {
        lumap_core::illusion::IllusionShape::Globe => {
            painter.circle_stroke(c, r, Stroke::new(1.5, crate::theme::INFO));
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::new(r * 1.1, r * 2.0)),
                r * 0.55,
                Stroke::new(1.0, crate::theme::MUTED),
                egui::StrokeKind::Inside,
            );
        }
        lumap_core::illusion::IllusionShape::BoxHole => {
            let outer = Rect::from_center_size(c, Vec2::new(r * 2.2, r * 1.6));
            let inner = Rect::from_center_size(c, Vec2::new(r * 1.1, r * 0.8));
            painter.rect_stroke(
                outer,
                2.0,
                Stroke::new(1.5, crate::theme::SIGNAL),
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                inner,
                1.0,
                Stroke::new(1.2, crate::theme::INFO),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [outer.left_top(), inner.left_top()],
                Stroke::new(1.0, crate::theme::MUTED),
            );
            painter.line_segment(
                [outer.right_top(), inner.right_top()],
                Stroke::new(1.0, crate::theme::MUTED),
            );
            painter.line_segment(
                [outer.right_bottom(), inner.right_bottom()],
                Stroke::new(1.0, crate::theme::MUTED),
            );
            painter.line_segment(
                [outer.left_bottom(), inner.left_bottom()],
                Stroke::new(1.0, crate::theme::MUTED),
            );
        }
        lumap_core::illusion::IllusionShape::Sprite3d => {
            painter.circle_filled(c, r * 0.9, crate::theme::INFO.linear_multiply(0.28));
            painter.circle_filled(c, r * 0.42, crate::theme::TEXT);
        }
    }
}

fn draw_media_placeholder(painter: &egui::Painter, img: Rect) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let inner = img.shrink2(Vec2::new(img.width() * 0.24, img.height() * 0.22));
    painter.rect_stroke(
        inner,
        3.0,
        Stroke::new(1.4, crate::theme::MUTED),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(inner.left() + 3.0, inner.bottom() - 4.0),
            Pos2::new(inner.center().x, inner.top() + inner.height() * 0.42),
        ],
        Stroke::new(1.4, crate::theme::INFO),
    );
    painter.line_segment(
        [
            Pos2::new(inner.center().x, inner.top() + inner.height() * 0.42),
            Pos2::new(inner.right() - 3.0, inner.bottom() - 4.0),
        ],
        Stroke::new(1.4, crate::theme::INFO),
    );
}

/// The pixels a look's preview is drawn at, `pixels_per_point` pixels to a point: the shape the
/// look takes in a tile's picture box (a tall photograph keeps its own shape, never squashed
/// square), as large as fits the box. Drawn at the size it is shown at, it needs no shrinking.
pub(super) fn preview_size(kind: GeneratorKind, pixels_per_point: f32) -> (u32, u32) {
    let ppp = f64::from(pixels_per_point.clamp(0.5, 4.0));
    let (bw, bh) = (
        f64::from(TILE - 8.0) * ppp,
        f64::from(TILE * 9.0 / 16.0 - 8.0) * ppp,
    );
    let (w, h) = lumap_sources::generator::size_for(kind, Some(bw / bh));
    let (w, h) = (f64::from(w), f64::from(h));
    let scale = (bw / w).min(bh / h);
    (
        (w * scale).round().max(2.0) as u32,
        (h * scale).round().max(2.0) as u32,
    )
}

/// A look's preview texture, moved on at most every `PREVIEW_EVERY` seconds, and held still
/// once drawn while Eco is on. Returns `None` on first miss once the per-frame render budget is
/// exhausted so opening Content never stalls, and says so in `lib.missing`.
pub fn look_preview(
    ctx: &egui::Context,
    lib: &mut LibraryState,
    i: usize,
    now: f64,
) -> Option<egui::TextureHandle> {
    if let Some((at, tex)) = lib.previews.get(&i) {
        if lib.paused || now - at < PREVIEW_EVERY || lib.budget == 0 {
            return Some(tex.clone());
        }
    } else if lib.budget == 0 {
        lib.missing = true;
        return None;
    }
    lib.budget = lib.budget.saturating_sub(1);
    let look = LOOKS[i];
    let (w, h) = preview_size(look.kind, ctx.pixels_per_point());
    let frame = lumap_sources::generator::render_sized(
        look.kind,
        now * f64::from(look.speed),
        look.color,
        w,
        h,
    );
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [frame.width as usize, frame.height as usize],
        &frame.rgba,
    );
    if let Some((at, tex)) = lib.previews.get_mut(&i) {
        tex.set(image, egui::TextureOptions::LINEAR);
        *at = now;
        return Some(tex.clone());
    }
    let tex = ctx.load_texture(
        format!("look-preview-{i}"),
        image,
        egui::TextureOptions::LINEAR,
    );
    lib.previews.insert(i, (now, tex.clone()));
    Some(tex)
}

/// A test pattern's cached static preview texture.
pub fn pattern_preview(
    ctx: &egui::Context,
    lib: &mut LibraryState,
    name: &'static str,
    p: TestPattern,
) -> egui::TextureHandle {
    lib.patterns
        .entry(name)
        .or_insert_with(|| {
            let frame = lumap_sources::pattern::generate(p, 96, 54);
            ctx.load_texture(
                format!("pattern-preview-{name}"),
                downscale(&frame, 96),
                egui::TextureOptions::LINEAR,
            )
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_preview_takes_the_shape_it_is_shown_in_and_a_tall_photograph_its_own() {
        for ppp in [1.0, 2.0] {
            let (bw, bh) = ((88.0 * ppp) as u32, (46.0 * ppp) as u32);
            // A pattern that takes any shape fills the 16:9-ish box.
            let (w, h) = preview_size(GeneratorKind::Plasma, ppp);
            assert!(w <= bw + 1 && h <= bh + 1, "{w}x{h} in {bw}x{bh}");
            assert!(w + 2 >= bw && h + 2 >= bh, "{w}x{h} fills {bw}x{bh}");
            // A tall photograph stays tall: as high as the box, far narrower than it.
            let (w, h) = preview_size(GeneratorKind::NeonSubway, ppp);
            assert_eq!(h, bh);
            assert!(w * 3 < h * 2, "{w}x{h} keeps its 9:16 shape");
        }
    }
}
