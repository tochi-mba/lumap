//! "Remove unused scans..." in the Map toolbar's Tools menu: the show's scan folders that
//! nothing names (see `lumap_session::scan::unused`), each with its size, and the scans removed
//! more than 30 days ago. One button moves the first into the scan folder's `.lumap-removed`
//! folder; a separate one, shown only when there are old ones, deletes the second for good.
//! Keeping everything is the default: Enter and Escape both keep them.

use super::Actions;
use eframe::egui::{self, RichText};
use lumap_session::scan::unused::{self, Survey, KEPT_DAYS, REMOVED, UNSEEN};
use std::path::PathBuf;

/// The menu item.
pub const MENU_ITEM: &str = "Remove unused scans\u{2026}";
/// The window's heading.
pub const TITLE: &str = "Remove unused scans";
/// The button that moves the unused scans away, where they can be moved back.
pub const REMOVE: &str = "Move these scans away";
/// The button that deletes the scans removed more than 30 days ago, shown only when there are
/// some.
pub const DELETE_OLD: &str = "Delete the old scans for good";
/// The button that keeps them, and what Enter and Escape do.
pub const KEEP: &str = "Keep them";
/// The button that closes the window when there is nothing to ask.
pub const CLOSE: &str = "Close";
/// Said when every scan is in use.
pub const ALL_USED: &str = "Every scan in this show's scan folder is used by the show, by Undo \
     or Redo, by its autosave or by another show lumap knows of. There is nothing to remove.";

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
    /// Move these unused folders away, if they are still unused when looked at again.
    Remove(Vec<PathBuf>),
    /// Delete these removed scans for good, if they are still past their days when looked at
    /// again.
    DeleteOld(Vec<PathBuf>),
}

/// What the person answered.
enum Answer {
    Keep,
    Move,
    Delete,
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
                    if let Some(answer) = listed(ui, survey) {
                        actions.unused_scans = match answer {
                            Answer::Keep => None,
                            Answer::Move => Some(Do::Remove(survey.to_move())),
                            Answer::Delete => Some(Do::DeleteOld(survey.to_delete())),
                        };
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

/// The lists and the question, answered when a button is clicked.
fn listed(ui: &mut egui::Ui, survey: &Survey) -> Option<Answer> {
    let now = std::time::SystemTime::now();
    let secs = lumap_session::mappings::now_unix();
    egui::ScrollArea::vertical()
        .max_height(260.0)
        .show(ui, |ui| {
            if !survey.unused.is_empty() {
                ui.label(format!(
                    "Nothing names these folders in {}: not the show, not Undo or Redo, not its \
                     autosave and not another show lumap knows of. They are moved to {} and kept \
                     there for {KEPT_DAYS} days ({} in all). To bring one back, move its \
                     folder back by hand.",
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
                        "These were removed more than {KEPT_DAYS} days ago. {DELETE_OLD} \
                         deletes them and nothing else. This cannot be undone."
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
            answer = Some(Answer::Keep);
        }
        if !survey.unused.is_empty() && crate::theme::primary_button(ui, REMOVE).clicked() {
            answer = Some(Answer::Move);
        }
        if !survey.expired.is_empty() && crate::theme::danger_button(ui, DELETE_OLD).clicked() {
            answer = Some(Answer::Delete);
        }
    });
    answer
}

impl crate::editor::LumapApp {
    /// The show files lumap knows of besides the open one (see [`unused::known_shows`]): the
    /// recent list, the playlist open here and the setlist saved last.
    fn known_shows(&self) -> Result<Vec<PathBuf>, String> {
        let playlist = &self.panels.playlist.playlist.entries;
        let loaded: Vec<PathBuf> = playlist.iter().map(|e| PathBuf::from(&e.path)).collect();
        let (shows, note) = unused::known_shows(&self.settings, &loaded)?;
        if let Some(note) = note {
            log::info!("{note}");
        }
        Ok(shows)
    }

    /// Runs what the window asked for: looks at the scan folder, moves the unused scans away or
    /// deletes the old removed ones, whichever the person chose (each looked at again first). Refused while a scan runs or another
    /// lumap holds the one-lumap lock.
    pub(in crate::editor) fn run_unused_scans(&mut self, what: Do) {
        let scanning = self.scan.is_some();
        let alone = crate::one_lumap::alone().map_err(str::to_string);
        let ready = alone.and_then(|()| self.known_shows());
        match what {
            Do::Ask => {
                let looked =
                    ready.and_then(|others| unused::survey(&self.editor, scanning, others));
                self.panels.unused_scans = Some(match looked {
                    Ok(survey) => Ask::Listed(survey),
                    Err(why) => Ask::Refused(why),
                });
            }
            Do::Remove(chosen) | Do::DeleteOld(chosen) => {
                let done = ready
                    .and_then(|others| unused::remove(&self.editor, scanning, others, &chosen));
                match done {
                    Ok(moved) => self.editor.status = moved.said(),
                    Err(why) => self.panels.unused_scans = Some(Ask::Refused(why)),
                }
            }
        }
    }
}
