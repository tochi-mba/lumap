//! Content library filters, source context menus, canvas drag-and-drop, and tests.

use super::super::super::canvas::CanvasState;
use super::super::super::handles::{contains, handles, Mapping};
use super::super::super::{Editor, Selection};
use super::content::{apply_tile, Filter, Tile};
use eframe::egui::{self, Stroke};
use std::sync::Arc;

pub(super) fn filters(ui: &mut egui::Ui, filter: &mut Filter) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(filter, Filter::All, "All");
        ui.selectable_value(filter, Filter::Looks, "Looks");
        ui.selectable_value(filter, Filter::Widgets, "Widgets");
        ui.selectable_value(filter, Filter::RoomEffects, "Room");
        ui.selectable_value(filter, Filter::Media, "Your media");
        ui.selectable_value(filter, Filter::Patterns, "Patterns");
    });
}

pub(super) fn grid(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        add(ui);
    });
    ui.add_space(6.0);
}

/// Settings or removal for content in the show (the tile's right-click menu).
pub(super) fn source_menu(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    if ui.button("Settings").clicked() {
        editor.selection = Selection::Source(id.to_string());
        editor.extra_selected.clear();
        ui.close();
    }
    let used = editor.project.source_in_use(id);
    if ui
        .add_enabled(!used, egui::Button::new("Remove"))
        .on_disabled_hover_text("A surface or a room view still shows it")
        .clicked()
    {
        let id = id.to_string();
        editor.edit(|p| p.sources.retain(|s| s.id != id));
        editor.reload_sources();
        ui.close();
    }
}

/// While a tile is dragged over the canvas, lights up the surface under the pointer; on release,
/// puts the tile on it.
pub fn canvas_drop(ctx: &egui::Context, editor: &mut Editor, canvas: &CanvasState) {
    if canvas.is_stage() || !egui::DragAndDrop::has_payload_of_type::<Tile>(ctx) {
        return;
    }
    let Some(rect) = canvas.last_rect else {
        return;
    };
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    let sid = if canvas.is_room() {
        let c = lumap_core::geom::Vec2::new(
            f64::from((pos.x - rect.min.x) / rect.width().max(1.0)),
            f64::from((pos.y - rect.min.y) / rect.height().max(1.0)),
        );
        let Some(sid) =
            crate::editor::room_canvas::surface_at_in_view(editor, &canvas.seen_from, c)
        else {
            return;
        };
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("lumap-drop-target"),
        ))
        .circle_stroke(pos, 16.0, Stroke::new(3.0, crate::theme::SIGNAL));
        sid
    } else {
        let Some(out) = super::map::current_projector(editor, canvas) else {
            return;
        };
        let map = Mapping { rect };
        let p = map.to_norm(pos);
        let target = editor
            .project
            .surfaces_for_output(&out)
            .iter()
            .rev()
            .find(|s| s.visible && contains(&s.warp, p))
            .map(|s| (s.id.clone(), s.warp.clone()));
        let Some((sid, warp)) = target else {
            return;
        };
        let outline: Vec<egui::Pos2> = match &warp {
            lumap_core::warp::WarpKind::Quad(_) => handles(&warp, None)
                .into_iter()
                .map(|(_, q)| map.to_screen(q))
                .collect(),
            lumap_core::warp::WarpKind::Bezier(b) => {
                let n = 8u32;
                let mut pts = Vec::with_capacity(n as usize * 4);
                pts.extend((0..n).map(|k| b.evaluate(f64::from(k) / f64::from(n), 0.0)));
                pts.extend((0..n).map(|k| b.evaluate(1.0, f64::from(k) / f64::from(n))));
                pts.extend((0..n).map(|k| b.evaluate(1.0 - f64::from(k) / f64::from(n), 1.0)));
                pts.extend((0..n).map(|k| b.evaluate(0.0, 1.0 - f64::from(k) / f64::from(n))));
                pts.into_iter().map(|q| map.to_screen(q)).collect()
            }
        };
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("lumap-drop-target"),
        ))
        .with_clip_rect(rect)
        .add(egui::Shape::closed_line(
            outline,
            Stroke::new(3.0, crate::theme::SIGNAL),
        ));
        sid
    };
    if ctx.input(|i| i.pointer.any_released()) {
        if let Some(tile) = egui::DragAndDrop::take_payload::<Tile>(ctx) {
            apply_tile(editor, &Arc::unwrap_or_clone(tile), &sid);
            editor.selection = Selection::Surface {
                id: sid,
                mask: None,
            };
            editor.extra_selected.clear();
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::editor::panels::steps::content::{targets, LibraryState};
    use crate::editor::panels::steps::content_features;
    use lumap_core::looks::LOOKS;
    use lumap_core::project::{demo_project, TestPattern};

    #[test]
    fn tiles_put_looks_media_patterns_and_white_on_a_surface() {
        let mut e = Editor::new(demo_project(), None);
        let anniversary = LOOKS
            .iter()
            .position(|l| l.name == "Anniversary")
            .unwrap_or_else(|| unreachable!());
        apply_tile(&mut e, &Tile::Look(anniversary), "wall-left");
        assert_eq!(
            e.project
                .surface("wall-left")
                .map(|s| s.source.clone())
                .as_deref(),
            Some("look-anniversary")
        );
        apply_tile(&mut e, &Tile::Source("bars".into()), "wall-left");
        assert_eq!(
            e.project
                .surface("wall-left")
                .map(|s| s.source.clone())
                .as_deref(),
            Some("bars")
        );
        let before = e.project.sources.len();
        apply_tile(&mut e, &Tile::Pattern(TestPattern::Grid), "wall-left");
        assert_eq!(e.project.sources.len(), before, "the demo's grid is reused");
        apply_tile(&mut e, &Tile::Pattern(TestPattern::Checker), "wall-left");
        assert_eq!(e.project.sources.len(), before + 1);
        apply_tile(&mut e, &Tile::White, "wall-right");
        apply_tile(&mut e, &Tile::White, "logo");
        assert_eq!(e.project.sources.len(), before + 2, "one white, shared");
        apply_tile(&mut e, &Tile::Look(usize::MAX), "wall-left");
        assert_eq!(Filter::default(), Filter::All);
        assert!(format!("{:?}", LibraryState::default()).contains("All"));
    }

    #[test]
    fn a_click_goes_to_the_selection_or_to_the_whole_projector() {
        let mut e = Editor::new(demo_project(), None);
        let canvas = CanvasState::default();
        assert_eq!(targets(&e, &canvas), ["wall-left"]);
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        e.extra_selected = vec!["wall-right".into()];
        assert_eq!(targets(&e, &canvas), ["logo", "wall-right"]);
        let empty = Editor::new(lumap_core::project::Project::default(), None);
        assert!(targets(&empty, &canvas).is_empty());
    }

    #[test]
    fn feature_quad_fits_bounding_box_when_contour_has_more_than_four_points() {
        use lumap_core::geom::Vec2;
        let outline = vec![
            Vec2::new(0.2, 0.2),
            Vec2::new(0.5, 0.15),
            Vec2::new(0.8, 0.25),
            Vec2::new(0.75, 0.6),
            Vec2::new(0.15, 0.55),
        ];
        let q = content_features::feature_quad(&outline).unwrap_or_else(|| unreachable!());
        assert_eq!(q[0], [0.15, 0.15]);
        assert_eq!(q[1], [0.8, 0.15]);
        assert_eq!(q[2], [0.8, 0.6]);
        assert_eq!(q[3], [0.15, 0.6]);
    }
}
