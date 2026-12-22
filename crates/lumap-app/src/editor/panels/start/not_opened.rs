//! The welcome page's card about the show lumap was started with and could not open: which
//! file, why in plain words, and what is left to open in its place. It offers only what there
//! is, and nothing on it changes the file.

use super::Actions;
use crate::editor::opening::{Choice, NotOpened};
use crate::theme;
use eframe::egui::{self, RichText};

/// The one word in the live colour, before the sentence that names the file.
pub const TITLE: &str = "Could not open";
/// Picks another show file.
pub const ANOTHER: &str = "Choose another show";
/// Starts an empty show.
pub const NEW: &str = "Start a new show";
/// Puts the card away, as Escape does (`shortcuts.rs`).
pub const CLOSE: &str = "Put this note away";
/// The fold with the parser's own words, for an expert.
pub const DETAILS: &str = "Details for an expert";
/// Copies them.
pub const COPY: &str = "Copy the details";
/// Said under the buttons, so nobody fears for the file.
pub const UNCHANGED: &str = "Nothing here changes or deletes the file.";

/// The card. What was chosen goes to `actions`.
pub fn show(ui: &mut egui::Ui, trouble: &NotOpened, actions: &mut Actions) {
    ui.label(
        RichText::new(TITLE)
            .color(theme::LIVE)
            .family(theme::strong_family()),
    );
    ui.label(RichText::new(trouble.headline()).size(16.0).strong())
        .on_hover_text(trouble.path.display().to_string());
    ui.label(trouble.why);
    ui.add_space(8.0);
    // The first way out has the keyboard, once: Tab and Enter work from the start.
    let focus_key = ui
        .scope_id()
        .with(("lumap-not-opened-focus", &trouble.path));
    let focused: bool = ui.data(|d| d.get_temp(focus_key)).unwrap_or(false);
    let mut first = !focused;
    let mut way_out = |ui: &mut egui::Ui, label: &str, hover: &str, bright: bool| {
        let r = if bright {
            theme::primary_button(ui, label)
        } else {
            ui.button(label)
        }
        .on_hover_text(hover);
        if std::mem::take(&mut first) {
            r.request_focus();
        }
        r.clicked()
    };
    ui.horizontal_wrapped(|ui| {
        let autosave = trouble.autosave_button();
        let earlier = trouble.earlier_button();
        let found = autosave.is_some() || earlier.is_some();
        if let Some(label) = autosave {
            let hover = "What lumap kept of this show by itself while it was being worked on. \
                         It opens as a show that is not saved yet.";
            if way_out(ui, &label, hover, true) {
                actions.not_opened = Some(Choice::Autosave);
            }
        }
        if let Some(label) = earlier {
            let hover = "The newest copy lumap kept when this show was saved or went live. It \
                         opens as a show that is not saved yet.";
            if way_out(ui, &label, hover, trouble.autosave.is_none()) {
                actions.not_opened = Some(Choice::Earlier);
            }
        }
        if way_out(ui, ANOTHER, "Pick another show file to open.", !found) {
            actions.not_opened = Some(Choice::Another);
        }
        if way_out(ui, NEW, "An empty show, with nothing of this one.", false) {
            actions.not_opened = Some(Choice::New);
        }
        if way_out(ui, CLOSE, "Escape does the same.", false) {
            actions.not_opened = Some(Choice::Close);
        }
    });
    ui.data_mut(|d| d.insert_temp(focus_key, true));
    ui.add_space(4.0);
    ui.label(RichText::new(UNCHANGED).weak().small());
    egui::CollapsingHeader::new(DETAILS)
        .id_salt("lumap-not-opened-details")
        .show(ui, |ui| {
            ui.label(RichText::new(&trouble.details).monospace().small());
            if ui.button(COPY).clicked() {
                ui.ctx().copy_text(trouble.details.clone());
            }
        });
}
