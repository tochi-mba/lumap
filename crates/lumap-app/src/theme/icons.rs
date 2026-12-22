//! Monochrome crisp painter-based vector icons for studio controls and badges.
//!
//! Icons paint cleanly inside any square [`Rect`] using normalized `(0.0..=1.0)` stroke and fill
//! geometry, tintable with any semantic token colour and crisp at any DPI without external
//! raster decoding.

use super::{LINE, RAISED, SIGNAL};
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Pos2, Rect, Response, Stroke, Ui};

/// Monochrome studio vector icons.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Collapsed disclosure chevron pointing right.
    ChevronRight,
    /// Expanded disclosure chevron pointing down.
    ChevronDown,
    /// Projection output device.
    Projector,
    /// Optical camera sensor.
    Camera,
    /// Play / start show triangle.
    Play,
    /// Stop / halt square.
    Stop,
    /// Record dot.
    Record,
    /// Ambient / AI / magic sparkles.
    Sparkles,
    /// Settings cog.
    Settings,
    /// Stacked surface layers.
    Layers,
    /// Horizontal adjustment sliders.
    Sliders,
    /// Dual-stick controller outline.
    Gamepad,
    /// Caution triangle with exclamation mark.
    Warning,
    /// Error badge with cross.
    Error,
    /// Something to know: an "i" in a circle.
    Info,
    /// Confirmation check mark.
    Check,
    /// Magnifier search icon.
    Search,
    /// Closed padlock.
    Lock,
    /// Open padlock.
    Unlock,
    /// Visible eye.
    Eye,
    /// Hidden eye with slash.
    EyeOff,
    /// Plus add mark.
    Plus,
    /// Delete bin.
    Trash,
    /// Circular refresh arrow.
    Refresh,
    /// Daytime solar icon.
    Sun,
    /// Nighttime crescent moon icon.
    Moon,
}

impl Icon {
    /// Every icon variant in declaration order (used by theme smoke tests).
    #[cfg(test)]
    pub const ALL: [Self; 26] = [
        Self::ChevronRight,
        Self::ChevronDown,
        Self::Projector,
        Self::Camera,
        Self::Play,
        Self::Stop,
        Self::Record,
        Self::Sparkles,
        Self::Settings,
        Self::Layers,
        Self::Sliders,
        Self::Gamepad,
        Self::Warning,
        Self::Error,
        Self::Info,
        Self::Check,
        Self::Search,
        Self::Lock,
        Self::Unlock,
        Self::Eye,
        Self::EyeOff,
        Self::Plus,
        Self::Trash,
        Self::Refresh,
        Self::Sun,
        Self::Moon,
    ];
}

fn pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

/// Paints `icon` inside `rect` using `tint`.
#[allow(clippy::too_many_lines)]
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, tint: Color32) {
    let side = rect.width().min(rect.height()).max(4.0);
    let sq = Rect::from_center_size(rect.center(), vec2(side, side));
    let sw = (side * 0.095).clamp(1.1, 2.0);
    let stroke = Stroke::new(sw, tint);
    let p = |x: f32, y: f32| pt(sq, x, y);

    match icon {
        Icon::ChevronRight => {
            painter.line(vec![p(0.36, 0.24), p(0.66, 0.50), p(0.36, 0.76)], stroke);
        }
        Icon::ChevronDown => {
            painter.line(vec![p(0.24, 0.36), p(0.50, 0.66), p(0.76, 0.36)], stroke);
        }
        Icon::Projector => {
            let body = Rect::from_min_max(p(0.14, 0.34), p(0.72, 0.70));
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(p(0.32, 0.52), side * 0.09, stroke);
            painter.line_segment([p(0.74, 0.45), p(0.90, 0.35)], stroke);
            painter.line_segment([p(0.74, 0.59), p(0.90, 0.69)], stroke);
        }
        Icon::Camera => {
            let body = Rect::from_min_max(p(0.14, 0.30), p(0.86, 0.78));
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.36, 0.22), p(0.64, 0.22)], stroke);
            painter.circle_stroke(p(0.50, 0.54), side * 0.14, stroke);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.28, 0.20), p(0.80, 0.50), p(0.28, 0.80)],
                tint,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            let sq_stop = Rect::from_min_max(p(0.24, 0.24), p(0.76, 0.76));
            painter.rect_filled(sq_stop, CornerRadius::same(2), tint);
        }
        Icon::Record => {
            painter.circle_filled(p(0.50, 0.50), side * 0.28, tint);
        }
        Icon::Sparkles => {
            let star = vec![
                p(0.46, 0.16),
                p(0.54, 0.42),
                p(0.80, 0.50),
                p(0.54, 0.58),
                p(0.46, 0.84),
                p(0.38, 0.58),
                p(0.12, 0.50),
                p(0.38, 0.42),
            ];
            painter.add(egui::Shape::closed_line(star, stroke));
            painter.circle_filled(p(0.78, 0.22), side * 0.06, tint);
        }
        Icon::Settings => {
            painter.circle_stroke(p(0.50, 0.50), side * 0.18, stroke);
            for (x0, y0, x1, y1) in [
                (0.50, 0.14, 0.50, 0.26),
                (0.50, 0.74, 0.50, 0.86),
                (0.14, 0.50, 0.26, 0.50),
                (0.74, 0.50, 0.86, 0.50),
            ] {
                painter.line_segment([p(x0, y0), p(x1, y1)], stroke);
            }
        }
        Icon::Layers => {
            let top = vec![p(0.50, 0.18), p(0.84, 0.36), p(0.50, 0.54), p(0.16, 0.36)];
            painter.add(egui::Shape::closed_line(top, stroke));
            painter.line(vec![p(0.16, 0.56), p(0.50, 0.74), p(0.84, 0.56)], stroke);
        }
        Icon::Sliders => {
            for (y, kx) in [(0.28, 0.36), (0.50, 0.64), (0.72, 0.42)] {
                painter.line_segment([p(0.16, y), p(0.84, y)], stroke);
                painter.circle_filled(p(kx, y), side * 0.08, tint);
            }
        }
        Icon::Gamepad => {
            let shell = Rect::from_min_max(p(0.12, 0.30), p(0.88, 0.72));
            painter.rect_stroke(
                shell,
                CornerRadius::same(4),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.28, 0.42), p(0.28, 0.60)], stroke);
            painter.line_segment([p(0.20, 0.51), p(0.36, 0.51)], stroke);
            painter.circle_filled(p(0.68, 0.46), side * 0.05, tint);
            painter.circle_filled(p(0.74, 0.56), side * 0.05, tint);
        }
        Icon::Warning => {
            let tri = vec![p(0.50, 0.16), p(0.84, 0.80), p(0.16, 0.80)];
            painter.add(egui::Shape::closed_line(tri, stroke));
            painter.line_segment([p(0.50, 0.38), p(0.50, 0.58)], stroke);
            painter.circle_filled(p(0.50, 0.69), side * 0.05, tint);
        }
        Icon::Error => {
            painter.circle_stroke(p(0.50, 0.50), side * 0.34, stroke);
            painter.line_segment([p(0.36, 0.36), p(0.64, 0.64)], stroke);
            painter.line_segment([p(0.64, 0.36), p(0.36, 0.64)], stroke);
        }
        Icon::Info => {
            painter.circle_stroke(p(0.50, 0.50), side * 0.34, stroke);
            painter.circle_filled(p(0.50, 0.35), side * 0.05, tint);
            painter.line_segment([p(0.50, 0.47), p(0.50, 0.68)], stroke);
        }
        Icon::Check => {
            painter.line(vec![p(0.20, 0.52), p(0.42, 0.74), p(0.80, 0.28)], stroke);
        }
        Icon::Search => {
            painter.circle_stroke(p(0.42, 0.42), side * 0.22, stroke);
            painter.line_segment([p(0.58, 0.58), p(0.82, 0.82)], stroke);
        }
        Icon::Lock | Icon::Unlock => {
            let body = Rect::from_min_max(p(0.22, 0.46), p(0.78, 0.84));
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            if matches!(icon, Icon::Lock) {
                painter.line(
                    vec![p(0.34, 0.46), p(0.34, 0.26), p(0.66, 0.26), p(0.66, 0.46)],
                    stroke,
                );
            } else {
                painter.line(vec![p(0.34, 0.46), p(0.34, 0.24), p(0.66, 0.24)], stroke);
            }
        }
        Icon::Eye | Icon::EyeOff => {
            painter.line(vec![p(0.14, 0.50), p(0.50, 0.26), p(0.86, 0.50)], stroke);
            painter.line(vec![p(0.14, 0.50), p(0.50, 0.74), p(0.86, 0.50)], stroke);
            painter.circle_filled(p(0.50, 0.50), side * 0.10, tint);
            if matches!(icon, Icon::EyeOff) {
                painter.line_segment([p(0.20, 0.80), p(0.80, 0.20)], stroke);
            }
        }
        Icon::Plus => {
            painter.line_segment([p(0.50, 0.20), p(0.50, 0.80)], stroke);
            painter.line_segment([p(0.20, 0.50), p(0.80, 0.50)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([p(0.20, 0.28), p(0.80, 0.28)], stroke);
            painter.line_segment([p(0.40, 0.18), p(0.60, 0.18)], stroke);
            let bin = Rect::from_min_max(p(0.28, 0.34), p(0.72, 0.82));
            painter.rect_stroke(bin, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
        }
        Icon::Refresh => {
            painter.line(
                vec![
                    p(0.76, 0.34),
                    p(0.50, 0.20),
                    p(0.22, 0.42),
                    p(0.30, 0.72),
                    p(0.64, 0.78),
                ],
                stroke,
            );
            painter.line(vec![p(0.62, 0.22), p(0.78, 0.36), p(0.62, 0.44)], stroke);
        }
        Icon::Sun => {
            painter.circle_stroke(p(0.50, 0.50), side * 0.17, stroke);
            for (dx, dy) in [
                (0.0, -1.0),
                (0.0, 1.0),
                (-1.0, 0.0),
                (1.0, 0.0),
                (-0.7, -0.7),
                (0.7, 0.7),
                (-0.7, 0.7),
                (0.7, -0.7),
            ] {
                painter.line_segment(
                    [
                        p(0.50 + dx * 0.26, 0.50 + dy * 0.26),
                        p(0.50 + dx * 0.36, 0.50 + dy * 0.36),
                    ],
                    stroke,
                );
            }
        }
        Icon::Moon => {
            painter.line(
                vec![
                    p(0.64, 0.20),
                    p(0.32, 0.32),
                    p(0.26, 0.58),
                    p(0.46, 0.78),
                    p(0.74, 0.72),
                    p(0.52, 0.56),
                    p(0.54, 0.34),
                    p(0.64, 0.20),
                ],
                stroke,
            );
        }
    }
}

/// Interactive square icon button with hover fill and an explicit accessible button label.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    tint: Color32,
    accessible_label: &str,
) -> Response {
    let hit = size.max(super::switches::TARGET);
    let (rect, resp) = ui.allocate_exact_size(vec2(hit, hit), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, accessible_label));
    if ui.is_rect_visible(rect) {
        if resp.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), SIGNAL.linear_multiply(0.24));
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), RAISED);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, LINE),
                egui::StrokeKind::Inside,
            );
        }
        let icon_rect = Rect::from_center_size(rect.center(), vec2(size.min(hit), size.min(hit)));
        paint_icon(ui.painter(), icon_rect, icon, tint);
    }
    resp
}
