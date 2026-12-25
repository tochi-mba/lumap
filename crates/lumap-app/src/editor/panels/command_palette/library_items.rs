//! Library items (looks, widgets, lights, and user media) and wall-open action inside `Ctrl+K`.

use super::{fuzzy_score, CanvasState, CommandItem, CommandOp, Editor, PanelState};
use crate::editor::panels::describe;
use crate::editor::panels::steps::content::{
    apply_tile_to_surfaces, targets, Tile, WidgetPreset, NO_PROJECTOR,
};
use crate::editor::panels::steps::content_drop::apply_tile_on_new_surface;
use crate::editor::panels::steps::content_drop::FULL_FRAME;
use crate::editor::panels::steps::map::current_projector;
use crate::editor::panels::steps::room::target_projector;
use lumap_core::lamps::LightShape;
use lumap_core::looks::{occasions, LOOKS};
use lumap_core::project::{SourceKind, OWN_SOURCE};

/// Adds Library looks, widgets, lights, user media, and `"Put it on the wall"` to `items`.
pub(super) fn collect(editor: &Editor, state: &PanelState, items: &mut Vec<CommandItem>) {
    let no_out = editor
        .project
        .outputs
        .is_empty()
        .then(|| "Add a projector first".into());
    let no_placed = if editor.project.outputs.is_empty() {
        Some("Add a projector first".into())
    } else if !editor.project.outputs.iter().any(|o| o.placement.is_some()) {
        Some("No projector is plugged in".into())
    } else {
        None
    };

    items.push(
        CommandItem::new(
            "Action",
            "Put it on the wall",
            "put it on the wall open projector output light wall show reopen",
            CommandOp::PutOnWall,
        )
        .disabled_when(no_placed),
    );

    for (i, look) in LOOKS.iter().enumerate() {
        items.push(
            CommandItem::new(
                "Look",
                look.name,
                format!("look {} {}", look.category().label(), look.blurb),
                CommandOp::LibraryTile(Tile::Look(i)),
            )
            .disabled_when(no_out.clone()),
        );
    }

    for preset in WidgetPreset::ALL {
        items.push(
            CommandItem::new(
                "Widget",
                preset.label(),
                format!("widget {} {}", preset.label(), preset.blurb()),
                CommandOp::LibraryTile(Tile::Widget(preset)),
            )
            .disabled_when(no_out.clone()),
        );
    }

    for shape in LightShape::OFFERED {
        items.push(
            CommandItem::new(
                "Light",
                shape.label(),
                format!("light lamp {} {}", shape.label(), shape.blurb()),
                CommandOp::LibraryTile(Tile::Light(shape)),
            )
            .disabled_when(no_out.clone()),
        );
    }

    for s in editor.project.sources.iter().filter(|s| {
        !s.id.starts_with(OWN_SOURCE)
            && !s.id.starts_with("look-")
            && (state.show_made || !lumap_core::autoshow::is_made(&s.id))
            && !matches!(
                s.kind,
                SourceKind::TestPattern { .. } | SourceKind::Solid { .. }
            )
    }) {
        items.push(
            CommandItem::new(
                "Media",
                s.id.clone(),
                format!("media file {} {}", s.id, describe(&s.kind)),
                CommandOp::LibraryTile(Tile::Source(s.id.clone())),
            )
            .disabled_when(no_out.clone()),
        );
    }
}

/// Scores a command palette item by fuzzy text match, plus occasion matching for looks and
/// room effects so queries like `"halloween"`, `"christmas"`, or `"party"` find them.
pub(super) fn score(query: &str, item: &CommandItem) -> Option<i32> {
    let combined = format!("{} {} {}", item.category, item.label, item.keywords);
    let base = fuzzy_score(query, &combined);
    let q = query.trim();
    if q.is_empty() {
        return base;
    }
    match &item.op {
        CommandOp::LibraryTile(Tile::Look(i)) => {
            let look = LOOKS.get(*i)?;
            if occasions::matches(q, look) {
                Some(base.unwrap_or(0).max(180))
            } else {
                base
            }
        }
        CommandOp::ApplyRoomEffect(effect) => {
            if occasions::effect_matches(q, effect.label(), effect.blurb()) {
                Some(base.unwrap_or(0).max(180))
            } else {
                base
            }
        }
        _ => base,
    }
}

/// Applies a Library tile picked from `Ctrl+K` onto the current targets (or a new surface when
/// the projector has none yet) in a single undo step.
pub(super) fn execute_tile(tile: &Tile, editor: &mut Editor, canvas: &CanvasState) {
    if editor.project.outputs.is_empty() {
        editor.problem(NO_PROJECTOR);
        return;
    }
    let surfaces = targets(editor, canvas);
    if !surfaces.is_empty() {
        apply_tile_to_surfaces(editor, tile, &surfaces);
        return;
    }
    let preferred = current_projector(editor, canvas);
    let Some(proj) = target_projector(editor, preferred.as_deref()) else {
        editor.problem(NO_PROJECTOR);
        return;
    };
    apply_tile_on_new_surface(editor, &proj, FULL_FRAME, tile);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::panels::command_palette::{collect_items, palette_modal};
    use crate::editor::panels::Actions;
    use crate::editor::Selection;
    use eframe::egui;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;
    use lumap_core::project::{demo_project, ClockFace, Placement, Source};

    #[test]
    fn palette_finds_looks_by_name_and_occasion_plus_widgets_lights_and_media() {
        let ctx = egui::Context::default();
        let mut project = demo_project();
        project.sources.push(Source {
            id: "party-clip".into(),
            kind: SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            },
        });
        let editor = Editor::new(project, None);
        let canvas = CanvasState::default();
        let state = PanelState::default();
        let items = collect_items(&ctx, &editor, &canvas, &state);

        assert!(items
            .iter()
            .any(|i| i.category == "Look" && i.label == "Northern lights"));
        assert!(items
            .iter()
            .any(|i| i.category == "Widget" && i.label == WidgetPreset::ALL[0].label()));
        assert!(items
            .iter()
            .any(|i| i.category == "Light" && i.label == LightShape::Lamplight.label()));
        assert!(items
            .iter()
            .any(|i| i.category == "Media" && i.label == "party-clip"));
        assert!(items.iter().any(|i| i.label == "Put it on the wall"));

        let occasion_hits: Vec<&str> = items
            .iter()
            .filter(|i| i.category == "Look" && score("halloween", i).is_some())
            .map(|i| i.label.as_str())
            .collect();
        assert!(
            occasion_hits.contains(&"Somebody's in there"),
            "{occasion_hits:?}"
        );
    }

    #[test]
    fn put_it_on_the_wall_command_sets_open_placed_outputs() {
        let mut project = demo_project();
        project.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        let ctx = egui::Context::default();
        let mut editor = Editor::new(project, None);
        let mut canvas = CanvasState::default();
        let mut state = PanelState::default();
        let mut actions = Actions::default();

        super::super::execute(
            &ctx,
            CommandOp::PutOnWall,
            &mut editor,
            &mut canvas,
            &mut state,
            &mut actions,
        );
        assert!(actions.open_placed_outputs);
    }

    struct PaletteRig {
        editor: Editor,
        canvas: CanvasState,
        state: PanelState,
        actions: Actions,
    }

    #[test]
    fn ctrl_k_applies_look_found_by_occasion_in_one_undo_step() {
        let mut project = demo_project();
        project.surfaces[0].source = "grid".into();
        let before = project.clone();
        let mut editor = Editor::new(project, None);
        editor.selection = Selection::Surface {
            id: "wall-left".into(),
            mask: None,
        };
        let mut state = PanelState::default();
        state.palette.open_fresh();
        state.palette.query = "christmas".into();
        let rig = PaletteRig {
            editor,
            canvas: CanvasState::default(),
            state,
            actions: Actions::default(),
        };

        let mut h = Harness::builder()
            .with_size(egui::vec2(960.0, 640.0))
            .build_ui_state(
                |ui, r: &mut PaletteRig| {
                    palette_modal(
                        ui.ctx(),
                        &mut r.editor,
                        &mut r.canvas,
                        &mut r.state,
                        &mut r.actions,
                    );
                },
                rig,
            );
        h.run_steps(3);
        h.get_by_label("Frost crystal").click();
        h.run_steps(2);

        assert!(!h.state().state.palette.open);
        assert_eq!(
            h.state()
                .editor
                .project
                .surface("wall-left")
                .map(|s| s.source.as_str()),
            Some("look-frost-crystal")
        );
        assert_eq!(h.state().editor.history.undo_len(), 1);
        assert!(h.state_mut().editor.undo());
        assert_eq!(h.state().editor.project, before);
    }
}
