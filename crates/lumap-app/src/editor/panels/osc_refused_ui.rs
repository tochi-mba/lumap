//! Status-bar / live-screen indicator and popup list for refused OSC messages.
//! Never rendered on projector windows.

use super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_session::state::osc_queue::refused_summary;

/// Shows the refused OSC count and last sentence when any OSC message has been refused.
/// Clicking toggles the recent list window. Returns `true` when something was drawn.
pub fn status(ui: &mut egui::Ui, editor: &Editor) -> bool {
    let count = editor.osc_refused_count();
    if count == 0 {
        return false;
    }
    let last = editor.osc_refused_last().unwrap_or("");
    let text = refused_summary(count, last);
    let open_id = egui::Id::unique("lumap-osc-refused-open");
    let button = ui
        .add(egui::Button::new(RichText::new(&text).small().color(crate::theme::LIVE)).frame(false))
        .on_hover_text("Click to inspect refused OSC messages");
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text.clone()));
    if button.clicked() {
        let cur = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
        ui.ctx().data_mut(|d| d.insert_temp(open_id, !cur));
    }
    true
}

/// Renders the refused OSC message history popup while open.
pub fn window(ctx: &egui::Context, editor: &mut Editor) {
    let open_id = egui::Id::unique("lumap-osc-refused-open");
    let mut open = ctx.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    if !open {
        return;
    }
    if editor.osc_refused_count() == 0 {
        ctx.data_mut(|d| d.insert_temp(open_id, false));
        return;
    }
    let vp = ctx.content_rect();
    let max_w = (vp.width() - 32.0).clamp(200.0, 420.0);
    let max_scroll_h = (vp.height() - 160.0).clamp(120.0, 240.0);
    let mut clear = false;
    egui::Window::new("Refused OSC messages")
        .id(egui::Id::unique("lumap-osc-refused-window"))
        .open(&mut open)
        .collapsible(false)
        .default_width(max_w)
        .max_width(max_w)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(max_scroll_h)
                .show(ui, |ui| {
                    for line in editor.osc_refused_recent().iter().rev() {
                        ui.label(RichText::new(line).small());
                    }
                });
            ui.add_space(6.0);
            if ui.button("Clear list").clicked() {
                clear = true;
            }
        });
    if clear {
        editor.clear_osc_refused();
        open = false;
    }
    ctx.data_mut(|d| d.insert_temp(open_id, open));
}
