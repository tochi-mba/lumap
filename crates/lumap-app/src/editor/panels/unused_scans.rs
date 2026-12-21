//! "Remove unused scans..." in the Map toolbar's Tools menu: the show's scan folders that
//! nothing names (see `lumap_session::scan::unused`), each with its size, and the question
//! before they are moved into the scan folder's `deleted` folder. Keeping them is the default:
//! Enter and Escape both keep them.

use super::Actions;
use eframe::egui::{self, RichText};
use lumap_session::scan::unused::{self, Survey, DELETED, KEPT_DAYS};
use std::path::PathBuf;

/// The menu item.
pub const MENU_ITEM: &str = "Remove unused scans\u{2026}";
/// The window's heading.
pub const TITLE: &str = "Remove unused scans";
/// The button that moves the listed scans away.
pub const REMOVE: &str = "Move these scans away";
/// The button that keeps them, and what Enter and Escape do.
pub const KEEP: &str = "Keep them";
/// The button that closes the window when there is nothing to ask.
pub const CLOSE: &str = "Close";
/// Said when every scan is in use.
pub const ALL_USED: &str = "Every scan in this show's scan folder is used by the show, by Undo \
     or Redo, by its autosave or by another show file beside it. There is nothing to remove.";

/// What the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// The scans nothing names, to ask about.
    Listed(Survey),
    /// Why nothing can be listed now.
    Refused(String),
}

/// What the panels ask the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Look at the scan folder and open the window.
    Ask,
    /// Move these folders away, if they are still unused when looked at again.
    Remove(Vec<PathBuf>),
}

/// The menu item, for the Tools menu. Sets `actions` when clicked.
pub fn menu_item(ui: &mut egui::Ui, actions: &mut Actions) {
    if ui
        .button(MENU_ITEM)
        .on_hover_text(
            "List the room scans in this show's scan folder that nothing uses any more, with \
             their sizes, and move them away if you say so",
        )
        .clicked()
    {
        actions.unused_scans = Some(Do::Ask);
        ui.close();
    }
}

/// The window, while there is something in `asked`.
pub fn sheet(ctx: &egui::Context, asked: &mut Option<Ask>, actions: &mut Actions) {
    let Some(ask) = asked.as_ref() else {
        return;
    };
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 520.0);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-unused-scans"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(TITLE);
            ui.add_space(4.0);
            match ask {
                Ask::Refused(why) => {
                    ui.label(why.as_str());
                    close = closing_button(ui);
                }
                Ask::Listed(survey) if survey.unused.is_empty() => {
                    ui.label(ALL_USED);
                    close = closing_button(ui);
                }
                Ask::Listed(survey) => {
                    if let Some(remove) = listed(ui, survey) {
                        if remove {
                            let folders = survey.unused.iter().map(|u| u.folder.clone());
                            actions.unused_scans = Some(Do::Remove(folders.collect()));
                        }
                        close = true;
                    }
                }
            }
        });
    if close || modal.should_close() {
        *asked = None;
    }
}

fn closing_button(ui: &mut egui::Ui) -> bool {
    ui.add_space(10.0);
    let button = ui.button(CLOSE);
    if ui.memory(|m| m.focused().is_none()) {
        button.request_focus();
    }
    button.clicked()
}

/// The list and the question. `Some(true)` to move them away, `Some(false)` to keep them.
fn listed(ui: &mut egui::Ui, survey: &Survey) -> Option<bool> {
    ui.label(format!(
        "Nothing names these folders in {}: not the show, not Undo or Redo, not its autosave \
         and not another show file beside it.",
        survey.root.display()
    ));
    ui.add_space(4.0);
    let now = std::time::SystemTime::now();
    egui::ScrollArea::vertical()
        .max_height(220.0)
        .show(ui, |ui| {
            for folder in &survey.unused {
                ui.label(RichText::new(folder.line(now)).monospace());
            }
        });
    ui.label(format!(
        "{} in all. They are moved to {} and kept there for {KEPT_DAYS} days, then deleted for \
         good.",
        unused::size_words(survey.bytes()),
        survey.root.join(DELETED).display()
    ));
    ui.add_space(10.0);
    let mut answer = None;
    ui.horizontal(|ui| {
        let keep = ui.button(KEEP);
        if ui.memory(|m| m.focused().is_none()) {
            keep.request_focus();
        }
        if keep.clicked() {
            answer = Some(false);
        }
        if crate::theme::danger_button(ui, REMOVE).clicked() {
            answer = Some(true);
        }
    });
    answer
}

impl crate::editor::LumapApp {
    /// Runs what the window asked for: looks at the scan folder, or moves the scans the person
    /// agreed to (each looked at again first). Refused while a scan runs.
    pub(in crate::editor) fn run_unused_scans(&mut self, what: Do) {
        let scanning = self.scan.is_some();
        match what {
            Do::Ask => {
                self.panels.unused_scans = Some(match unused::survey(&self.editor, scanning) {
                    Ok(survey) => Ask::Listed(survey),
                    Err(why) => Ask::Refused(why),
                });
            }
            Do::Remove(chosen) => match unused::remove(&self.editor, scanning, &chosen) {
                Ok(moved) => self.editor.status = moved.said(),
                Err(why) => self.panels.unused_scans = Some(Ask::Refused(why)),
            },
        }
    }
}
