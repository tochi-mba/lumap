//! The question before a show made with a newer lumap is saved over: what would be lost, and
//! *Save as a copy*, which loses nothing.

use super::super::LumapApp;
use super::Actions;
use eframe::egui;
use lumap_session::state::newer_file::not_saved;

/// Keeps the first file and goes on in a new one.
pub const COPY: &str = "Save as a copy…";
/// Saves over the file, without the parts named.
pub const LOSE: &str = "Save and drop them";
/// The window's title.
pub const TITLE: &str = "Made with a newer lumap";

/// The question, while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// What this lumap would drop, in words.
    pub lost: String,
}

/// What the person chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Save under another name; the first file keeps everything.
    Copy,
    /// Save over the file and lose the parts named.
    Lose,
}

/// The window, while there is something in `asked`.
pub fn sheet(ctx: &egui::Context, asked: &mut Option<Ask>, actions: &mut Actions) {
    let Some(ask) = asked.as_ref() else {
        return;
    };
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 480.0);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-newer-file"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(TITLE);
            ui.add_space(4.0);
            ui.label(format!(
                "This show holds parts that this lumap does not know: {}. Saving over the file \
                 drops them for good.",
                ask.lost
            ));
            ui.add_space(4.0);
            ui.label(
                "A copy keeps the first file as it is. A newer lumap opens it with everything in \
                 it.",
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if crate::theme::primary_button(ui, COPY).clicked() {
                    actions.newer_file = Some(Answer::Copy);
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                if crate::theme::danger_button(ui, LOSE).clicked() {
                    actions.newer_file = Some(Answer::Lose);
                    close = true;
                }
            });
        });
    if close || modal.should_close() {
        *asked = None;
    }
}

impl LumapApp {
    /// True when the show's own file is not to be saved over before the person has decided:
    /// the question is open then. During a show nothing asks: the show goes on in a copy of its
    /// own, and the status line says so.
    pub(in crate::editor) fn ask_about_newer_file(&mut self) -> bool {
        let Some(lost) = self.editor.what_saving_loses() else {
            return false;
        };
        log::info!("{}", not_saved(&lost));
        if self.editor.show_mode {
            self.save_live();
        } else {
            self.panels.newer_file = Some(Ask { lost });
        }
        true
    }

    /// Does what the person chose, and then what the save was for (closing, opening another).
    pub(in crate::editor) fn answer_newer_file(&mut self, answer: Answer) {
        match answer {
            Answer::Copy => {
                let copy = self.editor.path.as_deref().map(|path| {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let stem = name.trim_end_matches(".toml").trim_end_matches(".lumap");
                    path.with_file_name(format!("{stem} copy.lumap.toml"))
                });
                self.choose(
                    move |dialogs| dialogs.save_project(copy.as_deref()),
                    |app, answer| app.save_as_reply(answer, true),
                );
            }
            Answer::Lose => {
                match self.editor.save_and_lose_parts() {
                    Ok(()) => self.note_recent(),
                    Err(e) => self.panels.error = Some(e),
                }
                self.finish_pending_after_save();
            }
        }
    }
}
