//! Renaming a surface where it stands in the layer list: a double-click on its name or F2 turns
//! the name into a field. Enter or a click elsewhere keeps what was typed, Escape does not.

use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui;
use lumap_core::project::is_valid_id;

/// An empty name.
pub(in crate::editor) const EMPTY: &str = "A name needs at least one letter. The old name stays.";

/// Letters a name cannot have.
pub(in crate::editor) const LETTERS: &str =
    "A name is letters a to z, digits, - and _ only. The old name stays.";

/// Where the surface whose row is a field is kept.
fn key() -> egui::Id {
    egui::Id::unique("lumap-rename-in-list")
}

/// Turns the name of surface `id` in the list into a field.
pub(in crate::editor) fn begin(ctx: &egui::Context, state: &mut PanelState, id: &str) {
    state.rename = Some((id.to_string(), id.to_string()));
    ctx.data_mut(|d| d.insert_temp(key(), id.to_string()));
}

/// Whether the row of surface `id` is a field now.
pub(super) fn renaming(ctx: &egui::Context, state: &PanelState, id: &str) -> bool {
    state.rename.as_ref().is_some_and(|(of, _)| of == id)
        && ctx
            .data(|d| d.get_temp::<String>(key()))
            .is_some_and(|row| row == id)
}

/// The field, in place of the name.
pub(super) fn field(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, id: &str) {
    let Some((_, mut text)) = state.rename.clone() else {
        return;
    };
    let width = (ui.available_width() - 8.0).max(40.0);
    let r = ui
        .add(egui::TextEdit::singleline(&mut text).desired_width(width))
        .on_hover_text("Enter keeps the name, Escape leaves the old one");
    let r = crate::theme::named(r, &format!("New name of {id}"));
    if r.lost_focus() {
        state.rename = None;
        ui.data_mut(|d| d.remove::<String>(key()));
        keep(editor, id, &text);
        return;
    }
    if r.changed() {
        state.rename = Some((id.to_string(), text));
    }
    if !r.has_focus() {
        r.request_focus();
    }
}

/// Gives surface `id` the name `text`, or says why it keeps the old one.
fn keep(editor: &mut Editor, id: &str, text: &str) {
    let name = text.split_whitespace().collect::<Vec<_>>().join("-");
    if name.is_empty() {
        editor.problem(EMPTY);
    } else if !is_valid_id(&name) {
        editor.problem(LETTERS);
    } else if let Err(why) = editor.rename(id, &name) {
        editor.problem(format!("{id} keeps its name: {why}."));
    }
}
