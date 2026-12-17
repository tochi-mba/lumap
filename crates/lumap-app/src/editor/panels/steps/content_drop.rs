//! Content library filters, the `+ Add` menu, canvas drag-and-drop, and tests. The tiles'
//! right-click menu is in `library_menu.rs`.

use super::super::super::canvas::CanvasState;
use super::super::super::handles::{contains, handles, Mapping};
use super::super::super::{Editor, Selection};
use super::super::Actions;
use super::content::{
    apply_tile, apply_tile_to_surfaces, Filter, Tile, ADVANCED, FEWER_LOOKS, MORE_LOOKS, SPOUT_FOLD,
};
use eframe::egui::{self, Stroke};
use lumap_core::project::SourceKind;
use std::sync::Arc;

pub(super) fn filters(ui: &mut egui::Ui, filter: &mut Filter) {
    ui.horizontal_wrapped(|ui| {
        for (which, text) in [
            (Filter::All, "All"),
            (Filter::Looks, "Looks"),
            (Filter::Widgets, "Widgets"),
            (Filter::RoomEffects, "Room FX"),
            (Filter::Creatures3d, "Creatures & 3D"),
            (Filter::Media, "Project Media"),
            (Filter::Patterns, "Patterns & Solids"),
        ] {
            if crate::theme::choice(ui, *filter == which, text).clicked() {
                *filter = which;
            }
        }
    });
}

/// The All view's fold: `n` more looks in the categories `names`, shown or hidden.
pub(super) fn more_looks_toggle(ui: &mut egui::Ui, more: &mut bool, n: usize, names: &str) {
    let (label, hint) = if *more {
        (
            FEWER_LOOKS,
            "Only the first category, as the library opens".to_string(),
        )
    } else {
        (MORE_LOOKS, format!("{n} more looks: {names}"))
    };
    if ui.button(label).on_hover_text(hint).clicked() {
        *more = !*more;
    }
    ui.add_space(6.0);
}

/// Where content made by `+ Add` goes: onto the selected surfaces (the Apply to target) when
/// there are any; otherwise nowhere yet, and the status line says how to place it.
pub(super) fn place_added(editor: &mut Editor, id: &str) {
    let selected = if matches!(editor.selection, Selection::Surface { .. }) {
        editor.selected_surfaces()
    } else {
        Vec::new()
    };
    editor.status = match selected.as_slice() {
        [] => format!("Added {id}: drag it onto a surface"),
        [one] => {
            apply_tile_to_surfaces(editor, &Tile::Source(id.to_string()), &selected);
            format!("Added {id} on {one}")
        }
        many => {
            let n = many.len();
            apply_tile_to_surfaces(editor, &Tile::Source(id.to_string()), &selected);
            format!("Added {id} on {n} surfaces")
        }
    };
}

/// Unified `+ Add` menu in the Library header: every creatable source type in one place, the
/// rarely needed ones (a frame folder, a Spout receiver) under Advanced. What it makes goes on
/// the Apply to target when a surface is selected (see [`place_added`]).
pub(super) fn header_add_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    spout_sender: &str,
    actions: &mut Actions,
) {
    use lumap_core::illusion::{IllusionConfig, IllusionShape};
    use lumap_core::pet::PetConfig;
    use lumap_core::project::{ClockFace, Source};
    let before = editor.project.sources.len();
    let surface_selected = matches!(editor.selection, Selection::Surface { .. });
    let add = ui.menu_button("+ Add", |ui| {
        if ui.button("Add media…").clicked() {
            actions.add_media = true;
            ui.close();
        }
        ui.separator();
        if ui.button("Clock").clicked() {
            let cid = editor.fresh_id("clock");
            let source = Source {
                id: cid.clone(),
                kind: SourceKind::Clock {
                    face: ClockFace::Analog,
                    seconds: true,
                    hours24: true,
                    color: [1.0; 4],
                    glow: 0.0,
                    wide: false,
                },
            };
            editor.edit(|p| p.sources.push(source));
            editor.open_new_sources();
            if !surface_selected {
                editor.selection = Selection::Source(cid);
            }
            ui.close();
        }
        ui.menu_button("Generator", |ui| {
            super::super::looks::generator_menu(ui, editor);
        });
        if ui.button("Mote Pet").clicked() {
            editor.add_source(SourceKind::Pet(PetConfig::default()));
            ui.close();
        }
        if ui.button("3D Illusion").clicked() {
            let viewpoint = editor
                .project
                .viewpoints
                .first()
                .map(|v| v.id.clone())
                .unwrap_or_default();
            editor.add_source(SourceKind::Illusion(IllusionConfig {
                shape: IllusionShape::Globe,
                viewpoint,
                ..IllusionConfig::default()
            }));
            ui.close();
        }
        ui.separator();
        ui.menu_button(ADVANCED, |ui| {
            if ui.button("Add frame folder…").clicked() {
                actions.add_folder = true;
                ui.close();
            }
            if ui
                .button("Spout receiver")
                .on_hover_text("Video another app on this PC shares through Spout")
                .clicked()
            {
                editor.add_source(SourceKind::Spout {
                    sender: spout_sender.trim().to_string(),
                });
                ui.close();
            }
        });
    });
    crate::editor::ghost_overlay::Destination::Selected.point(&add.response);
    if editor.project.sources.len() > before {
        if let Some(id) = editor.project.sources.last().map(|s| s.id.clone()) {
            place_added(editor, &id);
        }
    }
}

/// Project Media's Spout row, folded away: most shows never take video from another app.
pub(super) fn spout_fold(ui: &mut egui::Ui, editor: &mut Editor, sender: &mut String) {
    egui::CollapsingHeader::new(SPOUT_FOLD)
        .id_salt("lumap-library-spout")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("New Spout sender");
                let w = (ui.available_width() - 12.0).clamp(90.0, 160.0);
                ui.add(egui::TextEdit::singleline(sender).desired_width(w))
                    .labelled_by(label.id)
                    .on_hover_text(
                        "The name another app (Resolume, TouchDesigner…) shares its video as",
                    );
                if ui.button("Add Spout receiver").clicked() {
                    let id = editor.add_source(SourceKind::Spout {
                        sender: sender.trim().to_string(),
                    });
                    if editor.project.source(&id).is_some() {
                        place_added(editor, &id);
                    }
                }
            });
        });
}

pub(super) fn grid(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        add(ui);
    });
    ui.add_space(6.0);
}

/// Outline the targets in the editor layer only. The show and projector frames are untouched.
fn show_targets(ctx: &egui::Context, editor: &Editor, canvas: &CanvasState) {
    use crate::editor::ghost_overlay::Destination;
    let Some(preview) = Destination::take(ctx) else {
        return;
    };
    if !editor.show_mode
        && !canvas.is_stage()
        && !canvas.is_room()
        && !egui::DragAndDrop::has_payload_of_type::<Tile>(ctx)
    {
        let Some(rect) = canvas.last_rect else {
            return;
        };
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Middle,
                egui::Id::unique("library-targets"),
            ))
            .with_clip_rect(rect.intersect(ctx.content_rect()));
        let map = Mapping { rect };
        let output = super::map::current_projector(editor, canvas);
        let Some(current) = output.as_deref() else {
            return;
        };
        let targets = super::content::targets(editor, canvas);
        if matches!(preview, Destination::Selected)
            && !matches!(editor.selection, Selection::Surface { .. })
        {
            return;
        }
        if targets.is_empty() || matches!(preview, Destination::New | Destination::Whole) {
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(2.0, crate::theme::SIGNAL),
                egui::StrokeKind::Inside,
            );
            let what = if matches!(preview, Destination::Whole) {
                "whole projector"
            } else {
                "new surface"
            };
            Destination::caption(&painter, rect.center(), &format!("{current} · {what}"));
            return;
        }
        for id in targets {
            if let Some(s) = editor
                .project
                .surface(&id)
                .filter(|s| Some(&s.output) == output.as_ref())
            {
                let mut bounds = egui::Rect::NOTHING;
                for (_, point) in handles(&s.warp, None) {
                    bounds.extend_with(map.to_screen(point));
                }
                if bounds.is_positive() {
                    Destination::caption(&painter, bounds.center(), &format!("{id} · goes here"));
                }
                crate::editor::handles_draw::draw_wireframe(
                    &painter,
                    &map,
                    &s.warp,
                    &[],
                    None,
                    crate::theme::SIGNAL,
                );
            }
        }
    }
}

/// While a tile is dragged over the canvas, lights up the surface under the pointer; on release,
/// puts the tile on it.
pub fn canvas_drop(ctx: &egui::Context, editor: &mut Editor, canvas: &CanvasState) {
    show_targets(ctx, editor, canvas);
    if canvas.is_stage() || !egui::DragAndDrop::has_payload_of_type::<Tile>(ctx) {
        return;
    }
    let Some(rect) = canvas.last_rect else {
        return;
    };
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    let payload_kind = egui::DragAndDrop::payload::<Tile>(ctx);
    if matches!(
        payload_kind.as_deref(),
        Some(Tile::Room(_) | Tile::Paint(_))
    ) {
        drop_whole_room_effect(ctx, editor, canvas, rect, pos);
        return;
    }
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
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("lumap-drop-target"),
            ))
            .with_clip_rect(rect);
        painter.add(egui::Shape::closed_line(
            outline.clone(),
            Stroke::new(6.0, egui::Color32::from_black_alpha(190)),
        ));
        painter.add(egui::Shape::closed_line(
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

fn drop_whole_room_effect(
    ctx: &egui::Context,
    editor: &mut Editor,
    canvas: &CanvasState,
    rect: egui::Rect,
    pos: egui::Pos2,
) {
    if !rect.contains(pos) {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("lumap-drop-target"),
    ));
    painter.rect_stroke(
        rect.shrink(2.0),
        0.0,
        Stroke::new(3.0, crate::theme::SIGNAL),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.left_top() + egui::vec2(12.0, 28.0),
        egui::Align2::LEFT_TOP,
        "WHOLE ROOM · drop to apply",
        egui::FontId::proportional(12.0),
        crate::theme::SIGNAL,
    );
    if ctx.input(|i| i.pointer.any_released()) {
        if let Some(tile) = egui::DragAndDrop::take_payload::<Tile>(ctx) {
            let preferred = super::map::current_projector(editor, canvas);
            if let Some(proj) = super::room::target_projector(editor, preferred.as_deref()) {
                match *tile {
                    Tile::Room(effect) => {
                        if let Err(e) = super::room::apply_room_effect(editor, &proj, effect) {
                            editor.problem(e);
                        }
                    }
                    Tile::Paint(input) => {
                        if let Err(e) = super::room::apply_paint_effect(editor, &proj, input) {
                            editor.problem(e);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::editor::panels::steps::content::{targets, LibraryState};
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
}
