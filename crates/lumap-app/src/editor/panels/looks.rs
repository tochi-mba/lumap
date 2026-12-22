//! Choosing a built-in look: chips on the welcome screen, and generators grouped by category in
//! the "+ source" menu.

use super::super::Editor;
use super::Actions;
use crate::editor::scan::ScanData;
use eframe::egui::{self};
use lumap_core::behind_door;
use lumap_core::geom::Vec2;
use lumap_core::looks::{self, Look, FEATURED};
use lumap_core::project::{GeneratorCategory, GeneratorKind, Project};
use std::collections::HashMap;
use std::sync::Arc;

/// Puts a look on every surface, creating a projector and full-frame surface first if empty so
/// the welcome chips work with one click.
pub fn apply_look_everywhere(editor: &mut Editor, look: &Look) {
    if editor.project.outputs.is_empty() {
        editor.add_output();
    }
    let output_ids: Vec<String> = editor
        .project
        .outputs
        .iter()
        .map(|o| o.id.clone())
        .collect();
    for out in &output_ids {
        if editor.project.surfaces_for_output(out).is_empty() {
            super::steps::room::ensure_surface_for_tile(editor, out);
        }
    }
    let surfaces: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    if surfaces.is_empty() {
        editor.problem("Add a projector and a surface first, then pick a look.");
        return;
    }
    put_on(
        editor,
        look,
        &surfaces,
        format!("{} on every surface", look.name),
    );
}

/// Where each projector's light reaches: inside its picture, and out of any shadow its scan
/// saw. Told a projector's id and a point of its picture (0 to 1).
pub fn reach(editor: &Editor) -> impl Fn(&str, Vec2) -> bool {
    let scans: HashMap<String, Arc<ScanData>> = editor
        .project
        .outputs
        .iter()
        .filter_map(|o| editor.scans.get(&o.id).map(|s| (o.id.clone(), s)))
        .collect();
    move |projector: &str, at: Vec2| {
        behind_door::in_picture(projector, at)
            && scans
                .get(projector)
                .is_none_or(|s| crate::editor::scan::surface::reaches(s, at))
    }
}

/// Puts `look` on surface `sid` of `p`; one that goes round a door only on the sides `reach`
/// says its projector lights. False when nothing was put on.
pub(super) fn lay(
    look: &Look,
    p: &mut Project,
    sid: &str,
    reach: &dyn Fn(&str, Vec2) -> bool,
) -> bool {
    if look.kind == GeneratorKind::SomebodysInThere {
        behind_door::place_with(look, p, sid, reach)
    } else {
        look.apply(p, sid)
    }
}

/// Puts `look` on `surfaces` in one undo step named `label`, a look that goes round a door
/// only on the sides `reach` says its projector lights. When it cannot go on any of them the
/// status line says why, in words a person can act on, and nothing changes. A look the show
/// already holds keeps the colour, speed and music it was given, and the status says so.
/// Returns whether anything changed.
pub fn put_on(editor: &mut Editor, look: &Look, surfaces: &[String], label: String) -> bool {
    let reach = reach(editor);
    let refusals: Vec<&str> = surfaces
        .iter()
        .filter_map(|sid| behind_door::refusal(look, &editor.project, sid, &reach))
        .collect();
    if let Some(why) = refusals
        .first()
        .filter(|_| refusals.len() == surfaces.len())
    {
        editor.problem(*why);
        return false;
    }
    let kept = editor
        .project
        .source(&look.source_id())
        .filter(|s| look.in_place_of(Some(&s.kind)) == s.kind)
        .is_some_and(|s| looks::reset(&s.kind) != Some(s.kind.clone()));
    let changed = editor.edit_named(label.clone(), |p| {
        for sid in surfaces {
            lay(look, p, sid, &reach);
        }
    });
    if changed {
        editor.yield_stage_for_content(look.name);
        editor.reload_sources();
        editor.status = if kept {
            format!("{label}, set as it already is in this show.")
        } else {
            label
        };
    }
    changed
}

/// The "Try a look" row on the welcome screen.
pub fn welcome_row(ui: &mut egui::Ui, actions: &mut Actions) {
    crate::theme::section_header(ui, "Try a look");
    ui.horizontal_wrapped(|ui| {
        for name in FEATURED {
            if ui
                .button(name)
                .on_hover_text(looks::find(name).map_or("", |l| l.blurb))
                .clicked()
            {
                actions.look = Some(name.to_string());
            }
        }
    });
}

/// The generators in the "+ source" menu, one submenu per category.
pub fn generator_menu(ui: &mut egui::Ui, editor: &mut Editor) {
    for category in GeneratorCategory::ALL {
        ui.menu_button(category.label(), |ui| {
            for g in GeneratorKind::ALL
                .into_iter()
                .filter(|g| g.category() == category)
            {
                let response = ui.button(format!("Generator: {}", g.label()));
                crate::editor::ghost_overlay::Destination::Selected.point(&response);
                if response.clicked() {
                    editor.add_source(looks::defaults_for(g));
                    ui.close();
                }
            }
        });
    }
}
