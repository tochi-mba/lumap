//! The sides of the light round a door (*Somebody's in there*), in its surface's panel: one
//! switch for each side, the same switch lumap turns off when the projector does not reach
//! that side, and the reason beside a side it turned off.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::behind_door::{self, sides};

/// The section's heading.
pub const HEADING: &str = "Sides of the light";

/// The switches for the light round the door that `id` is, or is the light of. Shows nothing
/// for any other surface.
pub(super) fn section(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let project = &editor.project;
    let door = match behind_door::door_of(project, id) {
        Some(door) => door.to_string(),
        None if project.surface(&behind_door::behind_id(id)).is_some() => id.to_string(),
        None => return,
    };
    crate::theme::section_header(ui, HEADING);
    let off = sides::off(project, &door);
    let reach = super::super::looks::reach(editor);
    let reached = sides::reached(&editor.project, &door, &reach).unwrap_or([true; 4]);
    for side in sides::Side::ALL {
        let mut on = !off[side.index()];
        if ui.checkbox(&mut on, side.label()).changed() {
            let door = door.clone();
            editor.edit_named(side.label(), move |p| {
                sides::set(p, &door, side, on);
            });
        }
        if !on && !reached[side.index()] {
            ui.label(
                RichText::new(sides::OUT_OF_REACH)
                    .small()
                    .color(crate::theme::MUTED),
            );
        }
    }
    ui.add_space(6.0);
}
