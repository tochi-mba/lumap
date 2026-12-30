//! The LIVE LOCK bar's switch for hand signs ("Hands on" / "Hands off"), with a drawn hand
//! icon that is crossed out when off. Zones and Blackout keep working either way.

use super::super::Editor;
use crate::theme::{interactive_pill, PillTone};
use eframe::egui::{self, pos2, RichText, Stroke};

/// Label shown when hand signs are enabled.
pub const HANDS_ON: &str = "Hands on";
/// Label shown when hand signs are paused.
pub const HANDS_OFF: &str = "Hands off";
/// Words shown beside the live Hands switch when hand tracking is running slowly.
pub const SLOW_NOTE: &str = "Hands are slow: signs may come late";

/// Temp `egui::Context` key read by [`pill`] to show [`SLOW_NOTE`] when hands are slow.
pub fn slow_key() -> egui::Id {
    egui::Id::NULL.with("lumap-hands-slow")
}

/// Draws the hand-signs switch beside the camera pill on the LIVE LOCK bar.
pub fn pill(ui: &mut egui::Ui, editor: &mut Editor, clock: f64) {
    let on = editor.hands_enabled();
    let slow = on
        && ui
            .ctx()
            .data(|d| d.get_temp::<bool>(slow_key()))
            .unwrap_or(false);
    let label = if on { HANDS_ON } else { HANDS_OFF };
    let tone = if !on {
        PillTone::Neutral
    } else if slow {
        PillTone::Warning
    } else {
        PillTone::Signal
    };
    let hover = if !on {
        "Hand signs are off. Click or press H to turn them back on."
    } else if slow {
        "Hands are slow: signs may come late. Click or press H to turn hand signs off."
    } else {
        "Hand signs are active. Click or press H to turn them off (zones and Blackout stay on)."
    };
    let resp = ui
        .horizontal(|ui| {
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            paint_hand_icon(ui.painter(), icon_rect, on);
            interactive_pill(ui, label, tone)
        })
        .inner
        .on_hover_text(hover);
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_label(if !on {
            "Hands off (press H to turn on)"
        } else if slow {
            "Hands on, hands are slow: signs may come late (press H to turn off)"
        } else {
            "Hands on (press H to turn off)"
        });
    });
    if resp.clicked() {
        editor.toggle_hands(clock);
    }
}

/// Renders [`SLOW_NOTE`] on its own non-jittering row beneath the lock bar controls when hands
/// are active and slow, keeping the live status visible to screen readers and tests.
pub fn slow_banner(ui: &mut egui::Ui, editor: &Editor) {
    let slow = editor.hands_enabled()
        && ui
            .ctx()
            .data(|d| d.get_temp::<bool>(slow_key()))
            .unwrap_or(false);
    if !slow {
        return;
    }
    let note = ui.label(
        RichText::new(SLOW_NOTE)
            .color(crate::theme::WARNING)
            .small(),
    );
    ui.ctx().accesskit_node_builder(note.id, |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(SLOW_NOTE);
    });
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
