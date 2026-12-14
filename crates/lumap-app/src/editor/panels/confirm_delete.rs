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
}
