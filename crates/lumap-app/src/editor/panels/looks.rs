//! Choosing a built-in look: chips on the welcome screen, and generators grouped by category in
//! the "+ source" menu.

use super::super::Editor;
use super::Actions;
use eframe::egui::{self};
use lumap_core::looks::{self, Look, FEATURED};
use lumap_core::project::{GeneratorCategory, GeneratorKind, SourceKind};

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
    if editor.edit(|p| {
        for s in &surfaces {
            look.apply(p, s);
        }
    }) {
        editor.yield_stage_for_content(look.name);
        editor.reload_sources();
        editor.status = format!("{} on every surface", look.name);
    }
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
                    editor.add_source(SourceKind::Generator {
                        pattern: g,
                        speed: 1.0,
                        color: [1.0; 4],
                        audio_reactive: false,
                        beats_per_cycle: None,
                        dial: None,
                        restart_token: 0,
                    });
                    ui.close();
                }
            }
        });
    }
}
