//! "Remove unused scans..." in the Map toolbar's Tools menu: the show's scan folders that
//! nothing names (see `lumap_session::scan::unused`), each with its size, and the scans removed
//! more than 30 days ago, with the one question before the first are moved into the scan
//! folder's `.lumap-removed` folder and the second deleted for good. Keeping everything is the
//! default: Enter and Escape both keep them.

use super::Actions;
use eframe::egui::{self, RichText};
use lumap_session::scan::unused::{self, Survey, KEPT_DAYS, REMOVED};
use std::path::PathBuf;

/// The menu item.
pub const MENU_ITEM: &str = "Remove unused scans\u{2026}";
/// The window's heading.
pub const TITLE: &str = "Remove unused scans";
/// The button that moves the listed scans away (and deletes the old ones, when listed).
pub const REMOVE: &str = "Move these scans away";
/// [`REMOVE`] when scans past their days are listed too.
pub const REMOVE_AND_DELETE: &str = "Move and delete as listed";
/// The button that keeps them, and what Enter and Escape do.
pub const KEEP: &str = "Keep them";
/// The button that closes the window when there is nothing to ask.
pub const CLOSE: &str = "Close";
/// Said when every scan is in use.
pub const ALL_USED: &str = "Every scan in this show's scan folder is used by the show, by Undo \
     or Redo, by its autosave or by another show lumap knows of. There is nothing to remove.";
/// What lumap cannot see, said every time.
pub const UNSEEN: &str = "lumap cannot see a lumap started with another settings folder: close \
     any other lumap on this computer before you go on.";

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
    /// Move or delete these folders, if they are still as listed when looked at again.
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
                Ask::Listed(survey) if survey.is_empty() => {
                    ui.label(ALL_USED);
                    close = closing_button(ui);
                }
                Ask::Listed(survey) => {
                    if let Some(go) = listed(ui, survey) {
                        if go {
                            actions.unused_scans = Some(Do::Remove(survey.chosen()));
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

/// The lists and the question. `Some(true)` to go ahead, `Some(false)` to keep everything.
fn listed(ui: &mut egui::Ui, survey: &Survey) -> Option<bool> {
    let now = std::time::SystemTime::now();
    let secs = lumap_session::mappings::now_unix();
    egui::ScrollArea::vertical()
        .max_height(260.0)
        .show(ui, |ui| {
            if !survey.unused.is_empty() {
                ui.label(format!(
                    "Nothing names these folders in {}: not the show, not Undo or Redo, not its \
                     autosave and not another show lumap knows of. They are moved to {} and kept \
                     there for {KEPT_DAYS} days ({} in all).",
                    survey.root.display(),
                    survey.root.join(REMOVED).display(),
                    unused::size_words(survey.bytes())
                ));
                for folder in &survey.unused {
                    ui.label(RichText::new(folder.line(now)).monospace());
                }
            }
            if !survey.expired.is_empty() {
                ui.add_space(4.0);
                ui.colored_label(
                    crate::theme::LIVE,
                    format!(
                        "These were removed more than {KEPT_DAYS} days ago and are now deleted \
                         for good. This cannot be undone."
                    ),
                );
                for old in &survey.expired {
                    ui.label(RichText::new(old.line(secs)).monospace());
                }
            }
        });
    ui.label(RichText::new(UNSEEN).weak());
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
        let label = if survey.expired.is_empty() {
            REMOVE
        } else {
            REMOVE_AND_DELETE
        };
        if crate::theme::danger_button(ui, label).clicked() {
            answer = Some(true);
        }
    });
    answer
}

impl crate::editor::LumapApp {
    /// The show files lumap knows of besides the open one: the recent list and the playlist.
    fn known_shows(&self) -> Vec<PathBuf> {
        let mut shows = self.settings.recent.clone();
        let playlist = &self.panels.playlist.playlist.entries;
        shows.extend(playlist.iter().map(|e| PathBuf::from(&e.path)));
        shows
    }

    /// Runs what the window asked for: looks at the scan folder, or moves and deletes what the
    /// person agreed to (each looked at again first). Refused while a scan runs or another
    /// lumap holds the one-lumap lock.
    pub(in crate::editor) fn run_unused_scans(&mut self, what: Do) {
        let scanning = self.scan.is_some();
        let others = self.known_shows();
        let alone = crate::one_lumap::alone().map_err(str::to_string);
        match what {
            Do::Ask => {
                let looked = alone.and_then(|()| unused::survey(&self.editor, scanning, others));
                self.panels.unused_scans = Some(match looked {
                    Ok(survey) => Ask::Listed(survey),
                    Err(why) => Ask::Refused(why),
                });
            }
            Do::Remove(chosen) => {
                let done =
                    alone.and_then(|()| unused::remove(&self.editor, scanning, others, &chosen));
                match done {
                    Ok(moved) => self.editor.status = moved.said(),
                    Err(why) => self.panels.unused_scans = Some(Ask::Refused(why)),
                }
            }
        }
    }
}
