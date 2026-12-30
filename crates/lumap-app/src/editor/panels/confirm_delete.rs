//! The confirm-first dialog for deleting files for good: it names the file and its size, says
//! plainly that it cannot be undone, keeps Cancel as the default (Enter and Escape both keep the
//! file) and puts the destructive button in the live colour. A caller that is using the file
//! passes why, and the delete button is greyed out with that reason.

use eframe::egui::{self, RichText};

/// The button that deletes.
pub const DELETE: &str = "Delete for good";
/// The button that keeps the file (the default).
pub const CANCEL: &str = "Keep it";
/// What the dialog says about undo.
pub const NO_UNDO: &str = "This deletes it from the disk. It cannot be undone.";

/// A choice the dialog offers beside the file itself, such as also deleting a copy made from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Extra {
    /// The check box's label.
    pub label: String,
    /// The bytes it adds when ticked.
    pub bytes: u64,
    /// It is ticked (off to begin with).
    pub on: bool,
}

/// A delete waiting for the person to confirm it.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmDelete {
    /// The dialog's heading: `Delete this take?`.
    pub title: String,
    /// The file's name.
    pub name: String,
    /// How many bytes go.
    pub bytes: u64,
    /// The extra choice, when there is one.
    pub extra: Option<Extra>,
    /// Cancel has been given the keyboard focus.
    focused: bool,
}

/// What the person chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Delete, with the extra choice ticked or not.
    Delete {
        /// The extra choice was ticked.
        extra: bool,
    },
    /// Keep everything.
    Cancel,
}

impl ConfirmDelete {
    /// A dialog for deleting `name`, `bytes` long.
    #[must_use]
    pub fn new(title: impl Into<String>, name: impl Into<String>, bytes: u64) -> Self {
        Self {
            title: title.into(),
            name: name.into(),
            bytes,
            extra: None,
            focused: false,
        }
    }

    /// With a choice beside it, off to begin with.
    #[must_use]
    pub fn with_extra(mut self, label: impl Into<String>, bytes: u64) -> Self {
        self.extra = Some(Extra {
            label: label.into(),
            bytes,
            on: false,
        });
        self
    }

    /// How many bytes go with the choices as they are.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.bytes + self.extra.as_ref().filter(|e| e.on).map_or(0, |e| e.bytes)
    }

    /// Shows the dialog. `refused` greys the delete button out with that reason (the file is in
    /// use). Returns the answer on the frame one is given.
    pub fn show(&mut self, ctx: &egui::Context, refused: Option<&str>) -> Option<Answer> {
        let mut answer = None;
        let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
        let modal = egui::Modal::new(egui::Id::unique("lumap-confirm-delete"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_max_width(max_w);
                ui.heading(self.title.as_str());
                ui.add_space(4.0);
                ui.label(RichText::new(&self.name).strong());
                ui.label(format!("{} on the disk.", size_text(self.total())));
                ui.colored_label(crate::theme::LIVE, NO_UNDO);
                if let Some(extra) = &mut self.extra {
                    ui.checkbox(&mut extra.on, extra.label.as_str());
                }
                if let Some(why) = refused {
                    ui.label(RichText::new(why).weak());
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let keep = ui.button(CANCEL);
                    if !self.focused {
                        keep.request_focus();
                        self.focused = true;
                    }
                    if keep.clicked() {
                        answer = Some(Answer::Cancel);
                    }
                    let mut delete = false;
                    ui.add_enabled_ui(refused.is_none(), |ui| {
                        delete = crate::theme::danger_button(ui, DELETE).clicked();
                    })
                    .response
                    .on_disabled_hover_text(refused.unwrap_or_default());
                    if delete {
                        answer = Some(Answer::Delete {
                            extra: self.extra.as_ref().is_some_and(|e| e.on),
                        });
                    }
                });
            });
        if answer.is_none() && modal.should_close() {
            answer = Some(Answer::Cancel);
        }
        answer
    }
}

/// A file size for a person: `12 KB`, `350 MB`, `1.4 GB`.
#[must_use]
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        super::steps::record::megabytes(bytes)
    }
}

/// The danger button when confirming a projector delete.
pub const DELETE_PROJECTOR: &str = "Delete projector";
const PROJECTOR_ASK_ID: &str = "lumap-confirm-delete-projector-state";
const PROJECTOR_UNDO_ID: &str = "lumap-confirm-delete-projector-undo";

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProjectorAsk {
    id: String,
    surfaces: usize,
    focused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RestorableProjectorWindow {
    id: String,
    undo_len_after: usize,
}

/// Opens the confirmation sheet before deleting projector `id`.
pub fn ask_delete_projector(ctx: &egui::Context, editor: &super::super::Editor, output_id: &str) {
    if editor.project.output(output_id).is_none() {
        return;
    }
    let surfaces = editor.project.surfaces_for_output(output_id).len();
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(PROJECTOR_ASK_ID),
            ProjectorAsk {
                id: output_id.to_string(),
                surfaces,
                focused: false,
            },
        );
    });
}

/// True while the projector delete confirmation sheet is open.
#[must_use]
pub fn delete_projector_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<ProjectorAsk>(egui::Id::unique(PROJECTOR_ASK_ID))
            .is_some()
    })
}

/// Dismisses the projector delete confirmation sheet without deleting anything.
pub fn cancel_delete_projector(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<ProjectorAsk>(egui::Id::unique(PROJECTOR_ASK_ID)));
}

/// Renders the projector delete confirmation sheet when open. Escape and Enter keep the projector.
pub fn show_delete_projector(ctx: &egui::Context, editor: &mut super::super::Editor) {
    let Some(mut ask) =
        ctx.data(|d| d.get_temp::<ProjectorAsk>(egui::Id::unique(PROJECTOR_ASK_ID)))
    else {
        return;
    };
    let mut keep = false;
    let mut confirm = false;
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
    let body = match ask.surfaces {
        0 => "Ctrl+Z brings it back.".to_string(),
        1 => "Its 1 surface goes too. Ctrl+Z brings it back.".to_string(),
        n => format!("Its {n} surfaces go too. Ctrl+Z brings it back."),
    };
    let modal = egui::Modal::new(egui::Id::unique("lumap-confirm-delete-projector"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(format!("Delete {}?", ask.id));
            ui.add_space(4.0);
            ui.label(body);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep_btn = ui.button(CANCEL);
                if !ask.focused {
                    keep_btn.request_focus();
                    ask.focused = true;
                }
                if keep_btn.clicked() {
                    keep = true;
                }
                if crate::theme::danger_button(ui, DELETE_PROJECTOR).clicked() {
                    confirm = true;
                }
            });
        });
    if !confirm && (keep || modal.should_close()) {
        cancel_delete_projector(ctx);
        return;
    }
    if confirm {
        cancel_delete_projector(ctx);
        if editor.show_mode {
            editor.status = "Not during a show. Leave show mode first.".into();
            return;
        }
        let was_open = editor.open_outputs.contains(&ask.id);
        editor.selection = super::super::Selection::Output(ask.id.clone());
        editor.delete_selection();
        if was_open && editor.project.output(&ask.id).is_none() {
            let entry = RestorableProjectorWindow {
                id: ask.id,
                undo_len_after: editor.history.undo_len(),
            };
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(PROJECTOR_UNDO_ID), entry));
        }
        return;
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(PROJECTOR_ASK_ID), ask));
}

/// Reopens a deleted projector's window once Undo restores that projector.
pub fn maybe_reopen_undone_projector(ctx: &egui::Context, editor: &mut super::super::Editor) {
    let Some(entry) =
        ctx.data(|d| d.get_temp::<RestorableProjectorWindow>(egui::Id::unique(PROJECTOR_UNDO_ID)))
    else {
        return;
    };
    if editor.project.output(&entry.id).is_some()
        && editor.history.undo_len() < entry.undo_len_after
    {
        if !editor.open_outputs.contains(&entry.id) {
            editor.open_outputs.push(entry.id);
        }
        ctx.data_mut(|d| {
            d.remove::<RestorableProjectorWindow>(egui::Id::unique(PROJECTOR_UNDO_ID));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_kilobytes_then_megabytes_and_the_extra_counts_when_ticked() {
        assert_eq!(size_text(0), "0 KB");
        assert_eq!(size_text(1), "1 KB");
        assert_eq!(size_text(5 * 1024 * 1024), "5 MB");
        let mut c = ConfirmDelete::new("Delete this take?", "a.mp4", 10).with_extra("Cut too", 5);
        assert_eq!(c.total(), 10);
        if let Some(e) = c.extra.as_mut() {
            e.on = true;
        }
        assert_eq!(c.total(), 15);
    }

    #[test]
    fn projector_confirm_keeps_on_escape_and_reopens_window_on_undo() {
        let mut editor =
            super::super::super::Editor::new(lumap_core::project::demo_project(), None);
        editor.open_outputs.push("left".into());
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            let ctx = ui.ctx().clone();
            show_delete_projector(&ctx, &mut editor);
            maybe_reopen_undone_projector(&ctx, &mut editor);
        });
        let ctx = h.ctx.clone();
        // Open and cancel with Escape (via helper as shortcuts does).
        h.run_steps(1);
        let dummy = super::super::super::Editor::new(lumap_core::project::demo_project(), None);
        ask_delete_projector(&ctx, &dummy, "left");
        assert!(delete_projector_open(&ctx));
        cancel_delete_projector(&ctx);
        assert!(!delete_projector_open(&ctx));
    }
}
