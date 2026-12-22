//! The Stage view's dock: one card for every projector that is not on a display yet. The cards
//! scroll sideways, so none is cut off however many there are, and each one can be dragged onto
//! a display, or clicked and then placed with a click on the display.

use super::super::canvas::CanvasState;
use super::super::handles::Mapping;
use super::super::{focus_view, scene_for, trouble_marks, Editor, MonitorInfo, Selection};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::sync::Arc;

/// Size of one dock card in points.
const CARD: Vec2 = Vec2::new(112.0, 56.0);

/// The line above the cards: how many projectors wait there and the two ways to place one.
fn header(count: usize) -> String {
    let (waiting, which) = if count == 1 {
        ("1 projector is".to_owned(), "it")
    } else {
        (format!("{count} projectors are"), "one")
    };
    format!(
        "{waiting} not on a display yet. Drag {which} onto a display above, or click it and \
         then click a display."
    )
}

/// The id egui knows a projector's dock card by, so the stage can ask whether it is dragged.
fn card_id(output: &str) -> egui::Id {
    egui::Id::unique(("lumap-stage-dock-card", output))
}

/// The projector whose dock card is being dragged, if any.
pub(super) fn dragged_card(ctx: &egui::Context, unplaced: &[String]) -> Option<String> {
    unplaced
        .iter()
        .find(|id| ctx.is_being_dragged(card_id(id)))
        .cloned()
}

/// Draws the dock over `dock`: its header and a sideways-scrolling row of cards.
pub(super) fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    unplaced: &[String],
    dock: Rect,
    format: wgpu::TextureFormat,
) {
    let painter = ui.painter_at(dock);
    painter.rect_filled(dock, 0.0, crate::theme::PANEL);
    painter.line_segment(
        [dock.left_top(), dock.right_top()],
        Stroke::new(1.0, crate::theme::LINE),
    );
    let mut dock_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("lumap-stage-dock")
            .max_rect(dock.shrink2(Vec2::new(10.0, 5.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    dock_ui.set_clip_rect(dock);
    // The theme's solid bar (always shown while cards are out of sight) takes its own room
    // under the cards, so a press on a card's lower edge picks the card up rather than the bar;
    // and a mouse wheel scrolls the row sideways without Shift.
    dock_ui.spacing_mut().scroll = crate::theme::scroll_style();
    dock_ui.style_mut().always_scroll_the_only_direction = true;
    dock_ui.add(
        egui::Label::new(
            RichText::new(header(unplaced.len()))
                .small()
                .color(crate::theme::MUTED),
        )
        .selectable(false)
        .truncate(),
    );
    egui::ScrollArea::horizontal()
        .id_salt("lumap-stage-dock-cards")
        .auto_shrink([false, true])
        .show(&mut dock_ui, |ui| {
            ui.horizontal(|ui| {
                for id in unplaced {
                    card(ui, editor, state, monitors, id, format);
                }
            });
        });
}

/// One projector's card: a click selects it, a drag carries it to a display.
fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    id: &str,
    format: wgpu::TextureFormat,
) {
    let (_, rect) = ui.allocate_space(CARD);
    let response = ui
        .interact(rect, card_id(id), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(
            "Drag onto a display to put this projector there, or click it and then click a \
             display.",
        );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Unplaced projector {id}"))
    });
    if response.clicked() || response.drag_started() {
        editor.selection = Selection::Output(id.to_owned());
        state.output = Some(id.to_owned());
    }
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if response.drag_stopped() {
        drop_card(editor, state, monitors, id, response.interact_pointer_pos());
    }
    if ui.is_rect_visible(rect) {
        paint_card(ui, editor, state, id, rect, format);
    }
}

/// Puts a dragged card's projector on the display it was let go over; anywhere else it stays in
/// the dock and the status line says why.
fn drop_card(
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    id: &str,
    at: Option<Pos2>,
) {
    let display = at
        .and_then(|p| {
            state
                .stage_monitor_rects
                .iter()
                .rev()
                .find(|(_, r)| r.contains(p))
        })
        .and_then(|(idx, _)| monitors.get(*idx));
    if let Some(m) = display {
        editor.place_output(id, Some(m));
        editor.selection = Selection::Output(id.to_owned());
        state.output = Some(id.to_owned());
    } else {
        editor.status = format!(
            "Projector {id} is still not on a display: drop it on one of the displays above."
        );
    }
}

fn paint_card(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    id: &str,
    rect: Rect,
    format: wgpu::TextureFormat,
) {
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, Color32::BLACK);
    if let Some(scene) = scene_for(editor, id) {
        let scan = editor.scans.get(id);
        focus_view::paint_scene(
            ui,
            rect.shrink(3.0),
            format!("stage-dock:{id}"),
            Arc::clone(&scene),
            format,
            &mut state.focus,
            scan.as_ref(),
        );
    }
    // Not to be clicked by itself here: a click anywhere on the card picks the projector up.
    let clipped = painter.with_clip_rect(rect);
    let map = Mapping {
        rect: rect.shrink(3.0),
    };
    trouble_marks::on_projector(ui, &clipped, &map, editor, id);
    let selected = matches!(&editor.selection, Selection::Output(sel) if sel == id);
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected {
                crate::theme::SIGNAL
            } else {
                crate::theme::LINE
            },
        ),
        egui::StrokeKind::Inside,
    );
    painter.with_clip_rect(rect).text(
        rect.min + Vec2::new(5.0, 3.0),
        egui::Align2::LEFT_TOP,
        id,
        egui::FontId::proportional(11.0),
        Color32::WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_counts_the_projectors_and_says_how_to_place_one() {
        assert_eq!(
            header(1),
            "1 projector is not on a display yet. Drag it onto a display above, or click it \
             and then click a display."
        );
        assert_eq!(
            header(14),
            "14 projectors are not on a display yet. Drag one onto a display above, or click \
             it and then click a display."
        );
    }

    #[test]
    fn every_projector_has_its_own_card_id() {
        assert_eq!(card_id("left"), card_id("left"));
        assert_ne!(card_id("left"), card_id("right"));
    }
}
