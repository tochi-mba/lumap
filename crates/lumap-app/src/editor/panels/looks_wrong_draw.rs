//! Crisp vector drawings for the six symptom cards of "It looks wrong".

use super::Symptom;
use crate::theme::{INFO, INK, LINE, LIVE, MUTED, PANEL, RAISED, SIGNAL, TEXT, WARNING};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};

/// Draws the six small clean symptom cards in a 3x2 (or 2x3 when narrow) grid.
/// Returns the symptom clicked this frame, if any.
pub(super) fn six_cards_grid(ui: &mut egui::Ui, selected: Option<Symptom>) -> Option<Symptom> {
    let avail = ui.available_width().max(260.0);
    let cols = if avail >= 420.0 { 3 } else { 2 };
    let gap = 8.0;
    let card_w = ((avail - gap * (cols - 1) as f32) / cols as f32).clamp(112.0, 176.0);
    let card_h = 104.0;
    let mut picked = None;
    egui::Grid::new("lumap-looks-wrong-cards")
        .num_columns(cols)
        .spacing([gap, gap])
        .show(ui, |ui| {
            for (idx, &sym) in Symptom::ALL.iter().enumerate() {
                let active = selected == Some(sym);
                if symptom_card(ui, sym, active, Vec2::new(card_w, card_h)).clicked() {
                    picked = Some(sym);
                }
                if (idx + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
    picked
}

/// One clickable card with a small `Painter` drawing and plain-English label.
fn symptom_card(ui: &mut egui::Ui, symptom: Symptom, active: bool, size: Vec2) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, symptom.label())
    });
    let hovered = response.hovered();
    let fill = if active {
        crate::theme::SELECTED
    } else if hovered {
        crate::theme::HOVER
    } else {
        RAISED
    };
    let border = if active {
        Stroke::new(1.5, SIGNAL)
    } else if hovered {
        Stroke::new(1.0, MUTED)
    } else {
        Stroke::new(1.0, LINE)
    };
    let painter = ui.painter_at(rect);
    painter.rect(rect, 8.0, fill, border, egui::StrokeKind::Inside);

    let art = Rect::from_min_max(
        rect.min + Vec2::new(10.0, 8.0),
        Pos2::new(rect.max.x - 10.0, rect.max.y - 34.0),
    );
    painter.rect(
        art,
        5.0,
        INK,
        Stroke::new(1.0, LINE),
        egui::StrokeKind::Inside,
    );
    draw_symptom_art(&painter, art.shrink(6.0), symptom, active);

    let label_pos = Pos2::new(rect.center().x, rect.max.y - 17.0);
    let label_color = if active { SIGNAL } else { TEXT };
    let font = egui::FontId::new(12.5, crate::theme::strong_family());
    painter.text(
        label_pos,
        egui::Align2::CENTER_CENTER,
        symptom.label(),
        font,
        label_color,
    );
    let _ = RichText::new("");
    response.on_hover_text(symptom.hint())
}

/// Paints the small picture inside one card for `symptom`.
pub(super) fn draw_symptom_art(
    painter: &egui::Painter,
    area: Rect,
    symptom: Symptom,
    active: bool,
) {
    let accent = if active { SIGNAL } else { INFO };
    match symptom {
        Symptom::NothingThere => draw_nothing_there(painter, area),
        Symptom::SlidOff => draw_slid_off(painter, area, accent),
        Symptom::TooDark => draw_too_dark(painter, area),
        Symptom::Blurred => draw_blurred(painter, area, accent),
        Symptom::BrightSpot => draw_bright_spot(painter, area),
        Symptom::Frozen => draw_frozen(painter, area, accent),
    }
}

fn draw_dashed_rect(painter: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    for w in pts.windows(2) {
        painter.add(egui::Shape::dashed_line(&[w[0], w[1]], stroke, 4.0, 3.0));
    }
}

fn draw_nothing_there(painter: &egui::Painter, area: Rect) {
    let target = area.shrink2(Vec2::new(area.width() * 0.14, area.height() * 0.1));
    draw_dashed_rect(painter, target, Stroke::new(1.2, MUTED.gamma_multiply(0.7)));
    // Small projector lens triangle on left with a red cross showing no beam arrives.
    let c = area.center();
    let r = 8.0;
    painter.line_segment(
        [c - Vec2::new(r, r), c + Vec2::new(r, r)],
        Stroke::new(1.8, LIVE.gamma_multiply(0.85)),
    );
    painter.line_segment(
        [c + Vec2::new(-r, r), c + Vec2::new(r, -r)],
        Stroke::new(1.8, LIVE.gamma_multiply(0.85)),
    );
}

fn draw_slid_off(painter: &egui::Painter, area: Rect, accent: Color32) {
    let target = Rect::from_center_size(
        area.center() - Vec2::new(area.width() * 0.11, area.height() * 0.08),
        Vec2::new(area.width() * 0.56, area.height() * 0.62),
    );
    draw_dashed_rect(painter, target, Stroke::new(1.2, MUTED));
    let shifted = target.translate(Vec2::new(area.width() * 0.22, area.height() * 0.16));
    painter.rect(
        shifted,
        2.0,
        accent.gamma_multiply(0.22),
        Stroke::new(1.6, WARNING),
        egui::StrokeKind::Inside,
    );
    // Crisp arrow indicating displacement.
    let start = target.center();
    let end = shifted.center();
    painter.line_segment([start, end], Stroke::new(1.5, TEXT));
    let dir = (end - start).normalized();
    let perp = Vec2::new(-dir.y, dir.x);
    painter.line_segment([end, end - dir * 5.0 + perp * 3.5], Stroke::new(1.5, TEXT));
    painter.line_segment([end, end - dir * 5.0 - perp * 3.5], Stroke::new(1.5, TEXT));
}

fn draw_too_dark(painter: &egui::Painter, area: Rect) {
    let box_r = area.shrink2(Vec2::new(area.width() * 0.1, area.height() * 0.1));
    painter.rect(
        box_r,
        3.0,
        PANEL,
        Stroke::new(1.0, LINE),
        egui::StrokeKind::Inside,
    );
    // Very dim crescent/sun and tiny dim level bar.
    let c = box_r.center() - Vec2::new(0.0, 4.0);
    painter.circle_filled(c, 9.0, MUTED.gamma_multiply(0.35));
    painter.circle_filled(c + Vec2::new(4.0, -2.0), 8.0, PANEL);
    let bar = Rect::from_min_size(
        Pos2::new(box_r.left() + 8.0, box_r.bottom() - 8.0),
        Vec2::new(box_r.width() - 16.0, 3.0),
    );
    painter.rect_filled(bar, 1.5, LINE);
    let dim_fill = Rect::from_min_size(bar.min, Vec2::new(bar.width() * 0.18, 3.0));
    painter.rect_filled(dim_fill, 1.5, MUTED);
}

fn draw_blurred(painter: &egui::Painter, area: Rect, accent: Color32) {
    let c = area.center();
    // Concentric soft rings suggesting out-of-focus halo.
    painter.circle_filled(c, 16.0, accent.gamma_multiply(0.12));
    painter.circle_filled(c, 11.0, accent.gamma_multiply(0.20));
    painter.circle_filled(c, 6.0, accent.gamma_multiply(0.35));
    // Doubled fuzzy horizontal bars.
    for dy in [-6.0, 0.0, 6.0] {
        let y = c.y + dy;
        painter.line_segment(
            [
                Pos2::new(area.left() + 10.0, y),
                Pos2::new(area.right() - 10.0, y),
            ],
            Stroke::new(3.0, TEXT.gamma_multiply(0.18)),
        );
    }
}

fn draw_bright_spot(painter: &egui::Painter, area: Rect) {
    let wall = area.shrink2(Vec2::new(area.width() * 0.1, area.height() * 0.1));
    painter.rect(
        wall,
        2.0,
        PANEL,
        Stroke::new(1.0, MUTED.gamma_multiply(0.5)),
        egui::StrokeKind::Inside,
    );
    let hot = Pos2::new(
        wall.right() - wall.width() * 0.28,
        wall.top() + wall.height() * 0.36,
    );
    painter.circle_filled(hot, 12.0, LIVE.gamma_multiply(0.25));
    painter.circle_filled(hot, 7.0, WARNING.gamma_multiply(0.65));
    painter.circle_filled(hot, 3.5, Color32::WHITE);
    for step in 0..8 {
        let ang = step as f32 * std::f32::consts::FRAC_PI_4;
        let dir = Vec2::new(ang.cos(), ang.sin());
        painter.line_segment(
            [hot + dir * 5.0, hot + dir * 13.0],
            Stroke::new(1.3, WARNING),
        );
    }
}

fn draw_frozen(painter: &egui::Painter, area: Rect, accent: Color32) {
    let c = area.center() - Vec2::new(0.0, 4.0);
    // Crisp pause bars inside a cold ring.
    painter.circle_stroke(c, 12.0, Stroke::new(1.4, accent.gamma_multiply(0.7)));
    let bar_h = 10.0;
    for dx in [-3.5, 3.5] {
        painter.line_segment(
            [
                Pos2::new(c.x + dx, c.y - bar_h * 0.5),
                Pos2::new(c.x + dx, c.y + bar_h * 0.5),
            ],
            Stroke::new(2.6, TEXT),
        );
    }
    // Stalled progress strip underneath.
    let strip = Rect::from_min_size(
        Pos2::new(area.left() + 12.0, area.bottom() - 7.0),
        Vec2::new(area.width() - 24.0, 3.0),
    );
    painter.rect_filled(strip, 1.5, LINE);
    let stalled = Rect::from_min_size(strip.min, Vec2::new(strip.width() * 0.45, 3.0));
    painter.rect_filled(stalled, 1.5, accent);
}
