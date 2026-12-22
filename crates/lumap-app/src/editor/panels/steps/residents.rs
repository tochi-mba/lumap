//! Interactive: Wall Residents. The characters that live on the wall in one place: the room's
//! creatures (Mote the pet and the 3D illusions) here, the AI Companion in the card below it.
//! A creature is added, put on a surface and set up without leaving Interactive, and picking
//! one selects it, so its path can be dragged on the canvas.

use super::super::super::{Editor, Selection};
use eframe::egui::{self, RichText};
use lumap_core::companion::CellState;
use lumap_core::illusion::{IllusionConfig, IllusionShape};
use lumap_core::pet::{PetConfig, PetKind};
use lumap_core::project::SourceKind;

/// The Interactive workspace heading.
pub const HEADING: &str = "Wall Residents";
/// The creatures card.
pub const CREATURES: &str = "Creatures";
/// Adds a Mote.
pub const ADD_PET: &str = "Add Mote Pet";
/// Adds a 3D illusion.
pub const ADD_ILLUSION: &str = "Add 3D illusion";
/// The surface picker.
pub const SHOW_ON: &str = "Show creature on";
/// Nowhere, in the surface picker.
pub const NOWHERE: &str = "Nowhere yet";

/// True for the kinds that live on the wall as creatures.
fn is_creature(kind: &SourceKind) -> bool {
    matches!(kind, SourceKind::Pet(_) | SourceKind::Illusion(_))
}

/// Ids of the project's creatures, in project order.
fn creatures(editor: &Editor) -> Vec<String> {
    editor
        .project
        .sources
        .iter()
        .filter(|s| is_creature(&s.kind))
        .map(|s| s.id.clone())
        .collect()
}

/// The creature being set up: the selected one, else the first.
fn current(editor: &Editor, ids: &[String]) -> Option<String> {
    if let Selection::Source(id) = &editor.selection {
        if ids.contains(id) {
            return Some(id.clone());
        }
    }
    ids.first().cloned()
}

/// Pill text: how many creatures are on the wall.
#[must_use]
pub fn pill(editor: &Editor) -> (String, bool) {
    let ids = creatures(editor);
    let shown = ids
        .iter()
        .filter(|id| editor.project.surfaces.iter().any(|s| &s.source == *id))
        .count();
    if ids.is_empty() {
        ("None".into(), false)
    } else {
        (format!("{shown} of {} on the wall", ids.len()), shown > 0)
    }
}

/// The creatures card body.
pub fn card(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.label(
        RichText::new(
            "Mote walks your ledges by itself; 3D illusions float out of the wall. Pick one to \
             set it up, and drag Mote's path on the canvas.",
        )
        .weak()
        .small(),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button(ADD_PET).clicked() {
            add(editor, SourceKind::Pet(PetConfig::of_kind(PetKind::Mote)));
        }
        if ui.button(ADD_ILLUSION).clicked() {
            let viewpoint = editor
                .project
                .viewpoints
                .first()
                .map(|v| v.id.clone())
                .unwrap_or_default();
            add(
                editor,
                SourceKind::Illusion(IllusionConfig {
                    shape: IllusionShape::Globe,
                    viewpoint,
                    ..IllusionConfig::default()
                }),
            );
        }
    });
    let ids = creatures(editor);
    let Some(id) = current(editor, &ids) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for other in &ids {
            let text = editor.project.source(other).map_or_else(
                || other.clone(),
                |s| format!("{other}: {}", super::super::describe(&s.kind)),
            );
            if ui.selectable_label(*other == id, text).clicked() {
                editor.selection = Selection::Source(other.clone());
            }
        }
    });
    show_on(ui, editor, &id);
    if let Some(kind) = editor.project.source(&id).map(|s| s.kind.clone()) {
        super::ambient_inspectors::pet_or_illusion_controls(ui, editor, &id, &kind);
        if matches!(kind, SourceKind::Pet(_)) {
            dead_zone_note(ui, editor, &id);
        }
    }
}

/// Adds a creature, puts it on the first surface with nothing on it, and selects it.
fn add(editor: &mut Editor, kind: SourceKind) {
    let id = editor.add_source(kind);
    let empty = editor
        .project
        .surfaces
        .iter()
        .find(|s| s.visible && editor.project.source(&s.source).is_none())
        .map(|s| s.id.clone());
    if let Some(sid) = empty {
        put_on(editor, &id, &sid);
    }
    editor.selection = Selection::Source(id);
}

/// Shows creature `id` on surface `sid`.
fn put_on(editor: &mut Editor, id: &str, sid: &str) {
    let (id, sid) = (id.to_string(), sid.to_string());
    editor.edit_named(format!("Show {id} on {sid}"), |p| {
        if let Some(s) = p.surface_mut(&sid) {
            s.source = id;
        }
    });
}

/// The surface picker for creature `id`.
fn show_on(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let on = editor
        .project
        .surfaces
        .iter()
        .find(|s| s.source == id)
        .map(|s| s.id.clone());
    let surfaces: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let mut picked = on.clone();
    egui::ComboBox::from_label(SHOW_ON)
        .selected_text(picked.clone().unwrap_or_else(|| NOWHERE.into()))
        .show_ui(ui, |ui| {
            for sid in &surfaces {
                ui.selectable_value(&mut picked, Some(sid.clone()), sid.as_str());
            }
        });
    if picked != on {
        if let Some(sid) = picked {
            put_on(editor, id, &sid);
        }
    }
}

/// How many of the points along Mote's path fall where the companion keeps out.
#[must_use]
pub fn path_points_in_dead_zones(editor: &Editor, id: &str) -> usize {
    let Some(SourceKind::Pet(pet)) = editor.project.source(id).map(|s| &s.kind) else {
        return 0;
    };
    let (Some(map), Some(view)) = (
        editor.companion.safe_map.as_ref(),
        super::pet_ledge::PetView::of(editor, id),
    ) else {
        return 0;
    };
    if editor.companion_projector().as_deref() != Some(view.output.as_str()) {
        return 0;
    }
    (0..=20)
        .filter_map(|i| view.to_projector(pet.point_at(f64::from(i) / 20.0)))
        .filter(|p| {
            matches!(
                map.cell_at(p[0] as f32, p[1] as f32),
                CellState::UserDeadZone | CellState::AutoClutter
            )
        })
        .count()
}

/// A note when Mote's path goes where the companion's keep-out zones are (a window, a private
/// corner): the same places should usually be clear of Mote too.
fn dead_zone_note(ui: &mut egui::Ui, editor: &Editor, id: &str) {
    if !editor.project.companion.enabled {
        return;
    }
    let n = path_points_in_dead_zones(editor, id);
    if n > 0 {
        ui.label(
            RichText::new(format!(
                "Mote's path crosses the companion's keep-out zones ({n} of 21 points): drag its \
                 waypoints clear on the canvas."
            ))
            .color(crate::theme::LIVE)
            .small(),
        );
    }
}
