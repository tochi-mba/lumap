//! Mote's path on the canvas: when a Mote is selected (or a surface that shows one), its walking
//! path is drawn on the wall through the surface that shows it, and each waypoint is a handle
//! to drag.

use super::super::super::{Editor, Selection};
use super::pet_ledge::PetView;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use lumap_core::project::SourceKind;

/// Accessible name of waypoint `i` (from 0) of the selected Mote.
#[must_use]
pub fn waypoint_label(i: usize) -> String {
    format!("Mote waypoint {}", i + 1)
}

/// The Mote whose path is shown: the selected one, or the one on the selected surface.
fn selected_pet(editor: &Editor) -> Option<String> {
    let id = match &editor.selection {
        Selection::Source(id) => id.clone(),
        Selection::Surface { id, .. } => editor.project.surface(id)?.source.clone(),
        _ => return None,
    };
    matches!(
        editor.project.source(&id).map(|s| &s.kind),
        Some(SourceKind::Pet(_))
    )
    .then_some(id)
}

/// Draws the selected Mote's path on `output_id`'s canvas `rect` and lets its waypoints be
/// dragged. Returns `true` while a waypoint is being dragged.
pub fn waypoint_overlay(
    ui: &mut egui::Ui,
    rect: Rect,
    clip: Rect,
    editor: &mut Editor,
    output_id: &str,
) -> bool {
    if editor.show_mode {
        return false;
    }
    let Some(id) = selected_pet(editor) else {
        return false;
    };
    let Some(view) = PetView::of(editor, &id).filter(|v| v.output == output_id) else {
        return false;
    };
    let Some(SourceKind::Pet(pet)) = editor.project.source(&id).map(|s| s.kind.clone()) else {
        return false;
    };
    let to_screen = |p: [f64; 2]| {
        Pos2::new(
            rect.min.x + p[0] as f32 * rect.width(),
            rect.min.y + p[1] as f32 * rect.height(),
        )
    };
    let waypoints = pet.waypoints();
    let painter = ui.painter_at(clip);
    let screen: Vec<Option<Pos2>> = waypoints
        .iter()
        .map(|w| view.to_projector(*w).map(to_screen))
        .collect();
    let line = Stroke::new(1.6, crate::theme::SIGNAL);
    // A gap between two ledges, which Mote leaps, is a faint line.
    let leap = Stroke::new(1.0, crate::theme::SIGNAL.gamma_multiply(0.4));
    let gaps = pet.waypoint_gaps();
    for (k, pair) in screen.windows(2).enumerate() {
        if let [Some(a), Some(b)] = pair {
            let stroke = if gaps.contains(&k) { leap } else { line };
            painter.line_segment([*a, *b], stroke);
        }
    }
    let mut moved: Option<(usize, [f64; 2])> = None;
    let mut dragging = false;
    let mut finished = false;
    for (i, at) in screen.iter().enumerate() {
        let Some(at) = *at else {
            continue;
        };
        let hit = Rect::from_center_size(at, Vec2::splat(14.0));
        let resp = ui.interact(
            hit,
            ui.make_persistent_id(("mote-waypoint", &id, i)),
            Sense::drag(),
        );
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, waypoint_label(i)));
        let hot = resp.hovered() || resp.dragged();
        painter.circle_filled(
            at,
            if hot { 6.0 } else { 4.5 },
            if hot {
                crate::theme::TEXT
            } else {
                crate::theme::SIGNAL
            },
        );
        if i == 0 {
            painter.text(
                at + Vec2::new(8.0, -8.0),
                Align2::LEFT_BOTTOM,
                format!("{id} path"),
                FontId::proportional(10.0),
                crate::theme::SIGNAL,
            );
        }
        if resp.dragged() {
            dragging = true;
            if let Some(p) = resp.interact_pointer_pos() {
                let norm = [
                    f64::from((p.x - rect.min.x) / rect.width().max(1.0)),
                    f64::from((p.y - rect.min.y) / rect.height().max(1.0)),
                ];
                if let Some(src) = view.to_source(norm) {
                    moved = Some((i, [src[0].clamp(0.0, 1.0), src[1].clamp(0.0, 1.0)]));
                }
            }
        }
        finished |= resp.drag_stopped();
    }
    if let Some((i, p)) = moved {
        let mut next = pet.clone();
        next.move_waypoint(i, p);
        if next != pet {
            editor.edit_source_live(&id, false, |k| *k = SourceKind::Pet(next));
        }
    }
    if finished {
        editor.commit();
    }
    dragging
}
