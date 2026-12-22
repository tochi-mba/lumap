//! Cached preview textures and dark-themed procedural icons for Content library tiles.

use super::super::super::thumbs::{downscale, fit_rect};
use super::content::{LibraryState, Tile, PREVIEW_EVERY, TILE};
use crate::editor::ghost_overlay::Destination;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use lumap_core::looks::LOOKS;
use lumap_core::project::{GeneratorKind, PaintInput, RoomEffect, TestPattern};

/// Height of a tile's name strip: room for a name wrapped onto two lines.
const NAME_STRIP: f32 = 36.0;
/// The line a look that moves with the music adds to its tile's hover text, beside its badge.
pub const MOVES_WITH_MUSIC: &str = "Moves with the music.";

/// Whether `t` is a look whose generator moves with the music.
fn moves_with_music(t: &Tile) -> bool {
    matches!(t, Tile::Look(i) if LOOKS.get(*i).is_some_and(|l| l.audio_reactive))
}

/// A small signal-coloured note in the top right corner of a tile's picture: a look that moves
/// with the music. Drawn from shapes, so it needs no glyph.
fn draw_music_badge(painter: &egui::Painter, img: Rect) {
    let c = img.right_top() + egui::vec2(-11.0, 11.0);
    painter.circle_filled(c, 8.0, crate::theme::INK);
    let ink = crate::theme::SIGNAL;
    let head = c + egui::vec2(-1.8, 3.0);
    painter.circle_filled(head, 2.4, ink);
    let top = egui::pos2(head.x + 2.0, c.y - 5.0);
    painter.line_segment([egui::pos2(top.x, head.y), top], Stroke::new(1.3, ink));
    painter.line_segment([top, top + egui::vec2(3.2, 2.2)], Stroke::new(1.3, ink));
}

/// A tile: aspect-preserving preview, its name wrapped onto up to two lines (ellipsized past
/// that), hover text; click applies it, dragging carries it to the canvas. Returns
/// `(response, is_visible)`.
pub fn tile_response(
    ui: &mut egui::Ui,
    t: &Tile,
    name: &str,
    hint: &str,
    preview: impl FnOnce(&egui::Context) -> Option<(egui::TextureId, (u32, u32))>,
) -> (egui::Response, bool) {
    // Use the whole wrapped row, so a split view never leaves a half-empty column.
    let available = ui.max_rect().width();
    let gap = ui.spacing().item_spacing.x;
    let columns = ((available + gap) / (TILE + gap)).floor().max(1.0);
    let width = (((available + gap) / columns) - gap)
        .floor()
        .clamp(76.0, 156.0);
    let size = egui::vec2(width, width * 9.0 / 16.0 + NAME_STRIP);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    if !ui.is_rect_visible(rect) {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        response.dnd_set_drag_payload(t.clone());
        return (response, false);
    }
    let tex = preview(ui.ctx());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let painter = ui.painter_at(rect);
    let hovered = response.hovered() || response.has_focus() || response.dragged();
    if matches!(t, Tile::Room(_) | Tile::Paint(_)) {
        Destination::Whole.point(&response);
    } else {
        Destination::Library.point(&response);
    }
    painter.rect_filled(rect, 8.0, crate::theme::RAISED);
    let img = Rect::from_min_size(
        rect.min + egui::vec2(4.0, 4.0),
        egui::vec2(width - 8.0, width * 9.0 / 16.0 - 8.0),
    );
    let dances = moves_with_music(t);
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
    if dances {
        draw_music_badge(&painter, img);
    }
    let mut job = egui::text::LayoutJob::single_section(
        name.to_string(),
        egui::TextFormat {
            font_id: egui::FontId::proportional(12.0),
            color: crate::theme::TEXT,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: width - 12.0,
        max_rows: 2,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    let galley = painter.fonts_mut(|f| f.layout_job(job));
    let text_pos = egui::pos2(rect.min.x + 6.0, img.bottom() + 3.0);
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
    let hint = if dances {
        format!("{hint}\n{MOVES_WITH_MUSIC}")
    } else {
        hint.to_string()
    };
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
        Tile::Screen => super::screens_picker::draw_screen_preview(painter, img),
        Tile::FineGrid => super::fine_grid_ui::preview(painter, img),
        Tile::Pet => draw_pet_preview(painter, img),
        Tile::SnowDome => draw_snow_dome_preview(painter, img),
        Tile::Illusion(shape) => draw_illusion_preview(painter, img, *shape),
        Tile::Source(_) => draw_media_placeholder(painter, img),
        _ => {
            painter.rect_filled(img, 4.0, crate::theme::INK);
        }
    }
}

fn draw_room_effect(painter: &egui::Painter, img: Rect, effect: RoomEffect) {
    painter.extend(super::room_previews::shapes(img, effect));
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
        PaintInput::Controller => crate::theme::LIVE,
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
        PaintInput::Hand | PaintInput::Controller => crate::theme::SIGNAL,
    };
    if input == PaintInput::Controller {
        painter.circle_stroke(pts[3], 6.5, Stroke::new(1.4, crate::theme::LIVE));
    }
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

fn draw_snow_dome_preview(painter: &egui::Painter, img: Rect) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let c = img.center();
    let r = img.height() * 0.34;
    let base_y = c.y + r * 0.72;
    let pts: Vec<Pos2> = (0..=18)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 18.0);
            Pos2::new(c.x - a.cos() * r * 1.1, base_y - a.sin() * r * 1.45)
        })
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(1.4, crate::theme::INFO)));
    painter.line_segment(
        [
            Pos2::new(c.x - r * 1.15, base_y),
            Pos2::new(c.x + r * 1.15, base_y),
        ],
        Stroke::new(2.2, Color32::from_rgb(200, 128, 64)),
    );
    let mug = Rect::from_center_size(
        Pos2::new(c.x, base_y - r * 0.38),
        Vec2::new(r * 0.75, r * 0.68),
    );
    painter.rect_stroke(
        mug,
        2.0,
        Stroke::new(1.2, crate::theme::MUTED),
        egui::StrokeKind::Inside,
    );
    for (dx, dy) in [
        (-0.55, -0.8),
        (0.0, -1.05),
        (0.55, -0.7),
        (-0.2, -0.35),
        (0.35, -0.25),
    ] {
        painter.circle_filled(
            Pos2::new(c.x + r * dx, base_y + r * dy),
            1.4,
            crate::theme::TEXT,
        );
    }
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
