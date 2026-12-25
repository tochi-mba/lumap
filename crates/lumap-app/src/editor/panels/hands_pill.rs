//! The LIVE LOCK bar's switch for hand signs ("Hands on" / "Hands off"), with a drawn hand
//! icon that is crossed out when off. Zones and Blackout keep working either way.

use super::super::Editor;
use crate::theme::{interactive_pill, PillTone};
use eframe::egui::{self, pos2, Stroke};

/// Label shown when hand signs are enabled.
pub const HANDS_ON: &str = "Hands on";
/// Label shown when hand signs are paused.
pub const HANDS_OFF: &str = "Hands off";

/// Draws the hand-signs switch beside the camera pill on the LIVE LOCK bar.
pub fn pill(ui: &mut egui::Ui, editor: &mut Editor, clock: f64) {
    let on = editor.hands_enabled();
    let label = if on { HANDS_ON } else { HANDS_OFF };
    let tone = if on {
        PillTone::Signal
    } else {
        PillTone::Neutral
    };
    let resp = ui
        .horizontal(|ui| {
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            paint_hand_icon(ui.painter(), icon_rect, on);
            interactive_pill(ui, label, tone)
        })
        .inner
        .on_hover_text(if on {
            "Hand signs are active. Click or press H to turn them off (zones and Blackout stay on)."
        } else {
            "Hand signs are off. Click or press H to turn them back on."
        });
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_label(if on {
            "Hands on (press H to turn off)"
        } else {
            "Hands off (press H to turn on)"
        });
    });
    if resp.clicked() {
        editor.toggle_hands(clock);
    }
}

/// Simple painted palm outline with a diagonal slash when hand signs are off.
fn paint_hand_icon(painter: &egui::Painter, rect: egui::Rect, on: bool) {
    let color = if on {
        crate::theme::SIGNAL
    } else {
        crate::theme::MUTED
    };
    let stroke = Stroke::new(1.3, color);
    let p = |x: f32, y: f32| {
        pos2(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };
    // Palm.
    painter.rect_stroke(
        egui::Rect::from_min_max(p(0.28, 0.45), p(0.76, 0.90)),
        2.0,
        stroke,
        egui::StrokeKind::Middle,
    );
    // Fingers.
    for (fx, top) in [(0.34, 0.20), (0.47, 0.12), (0.60, 0.16), (0.72, 0.26)] {
        painter.line_segment([p(fx, 0.46), p(fx, top)], stroke);
    }
    // Thumb.
    painter.line_segment([p(0.28, 0.68), p(0.12, 0.48)], stroke);
    if !on {
        painter.line_segment(
            [p(0.10, 0.12), p(0.90, 0.90)],
            Stroke::new(1.8, crate::theme::LIVE),
        );
    }
}
