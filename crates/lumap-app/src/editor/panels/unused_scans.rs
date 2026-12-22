//! "Remove unused scans..." in the Map toolbar's Tools menu: the show's scan folders that
//! nothing names (see `lumap_session::scan::unused`), each with its size, and the scans removed
//! more than 30 days ago. One button moves the first into the scan folder's `.lumap-removed`
//! folder; a separate one, shown only when there are old ones, deletes the second for good.
//! Every removed scan is listed too, also when nothing can be removed now, and has a button of
//! its own that puts it back. After each of these the window stays, with what happened and the
//! lists as they are now. Keeping everything is the default: Enter and Escape both keep them.

use super::Actions;
use eframe::egui::{self, RichText};
use lumap_session::scan::unused::{self, Away, Back, Removed, Survey, KEPT_DAYS, REMOVED, UNSEEN};
use lumap_session::versions;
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
     or Redo, by its autosave, by an earlier version or by another show lumap knows of. There is \
     nothing to remove.";

/// The heading over the removed scans.
pub const AWAY: &str = "Scans moved away";
/// The button that puts a removed scan back.
pub const PUT_BACK: &str = "Put back";
/// Said when no scan was moved away.
pub const NONE_AWAY: &str =
    "No scan of this show was moved away. One that is can be put back from here.";

/// What the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The scans nothing names, to ask about, or why nothing can be listed now.
    looked: Result<Survey, String>,
    /// The scans moved away before, or why they cannot be listed.
    away: Result<Away, String>,
    /// What the last button did, or why it did nothing.
    said: Option<Result<String, String>>,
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
    /// Put the removed scan in this folder back, under this name when its own is taken.
    PutBack(PathBuf, Option<String>),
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

/// What the button beside a removed scan is called for a screen reader.
pub fn put_back_name(name: &str) -> String {
    format!("{PUT_BACK} {name}")
}

/// The window, while there is something in `asked`.
pub fn sheet(ctx: &egui::Context, asked: &mut Option<Ask>, actions: &mut Actions) {
    let Some(ask) = asked.as_ref() else {
        return;
    };
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 520.0);
    let max_h = (ctx.content_rect().height() - 220.0).clamp(120.0, 360.0);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-unused-scans"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(TITLE);
            ui.add_space(4.0);
            match &ask.said {
                Some(Ok(done)) => {
                    crate::theme::notice(ui, done, crate::theme::SIGNAL);
                }
                Some(Err(why)) => {
                    crate::theme::notice(ui, why, crate::theme::DANGER);
                }
                None => {}
            }
            egui::ScrollArea::vertical()
                .max_height(max_h)
                .show(ui, |ui| {
                    match &ask.looked {
                        Err(why) => {
                            ui.label(why.as_str());
                        }
                        Ok(survey) if survey.is_empty() => {
                            ui.label(ALL_USED);
                        }
                        Ok(survey) => {
                            let away = ask.away.as_ref().map(|a| a.scans.as_slice());
                            listed(ui, survey, away.unwrap_or_default(), actions);
                        }
                    }
                    moved_away(ui, ask, actions);
                });
            close = buttons(ui, ask.looked.as_ref().ok(), actions);
        });
    if close || modal.should_close() {
        *asked = None;
    }
}

/// The scans nothing uses, and those of the removed ones in `away` that are past their days.
fn listed(ui: &mut egui::Ui, survey: &Survey, away: &[Removed], actions: &mut Actions) {
    if !survey.unused.is_empty() {
        let now = std::time::SystemTime::now();
        ui.label(format!(
            "Nothing names these folders in {}: not the show, not Undo or Redo, not its \
             autosave, not an earlier version and not another show lumap knows of. They are \
             moved to {} and kept there for {KEPT_DAYS} days ({} in all). Until they are deleted you can put each back from \
             this window.",
            survey.root.display(),
            survey.root.join(REMOVED).display(),
            unused::size_words(survey.bytes())
        ));
        for folder in &survey.unused {
            ui.label(RichText::new(folder.line(now)).monospace());
        }
    }
    if !survey.expired.is_empty() {
        let secs = lumap_session::mappings::now_unix();
        ui.add_space(4.0);
        ui.colored_label(
            crate::theme::LIVE,
            format!(
                "These were removed more than {KEPT_DAYS} days ago. {DELETE_OLD} deletes them \
                 and nothing else. This cannot be undone."
            ),
        );
        for old in &survey.expired {
            if let Some(scan) = away.iter().find(|scan| scan.hold == old.hold) {
                removed_row(ui, scan, actions);
            } else {
                ui.label(RichText::new(old.line(secs)).monospace());
            }
        }
    }
}

/// The scans moved away before, each with its way back. Those past their days are listed above.
fn moved_away(ui: &mut egui::Ui, ask: &Ask, actions: &mut Actions) {
    ui.add_space(8.0);
    ui.strong(AWAY);
    let away = match &ask.away {
        Ok(away) => away,
        Err(why) => {
            ui.label(why.as_str());
            return;
        }
    };
    if away.scans.is_empty() && away.unknown.is_empty() {
        ui.label(RichText::new(NONE_AWAY).weak());
    }
    let above = ask.looked.as_ref().map(|s| s.expired.as_slice());
    let above = above.unwrap_or_default();
    for scan in &away.scans {
        if !above.iter().any(|old| old.hold == scan.hold) {
            removed_row(ui, scan, actions);
        }
    }
    if let Some(folder) = away.unknown.first().and_then(|f| f.parent()) {
        let folders = lumap_core::words::count(away.unknown.len(), "folder");
        ui.label(
            RichText::new(format!(
                "lumap does not know {folders} in {}, and leaves what is there alone.",
                folder.display()
            ))
            .weak(),
        );
    }
}

/// One removed scan: its name, size and age, and its way back or why there is none.
fn removed_row(ui: &mut egui::Ui, scan: &Removed, actions: &mut Actions) {
    let line = RichText::new(scan.line(lumap_session::mappings::now_unix())).monospace();
    match &scan.back {
        Back::AsItWas => {
            ui.horizontal_wrapped(|ui| {
                ui.label(line);
                put_back_button(ui, scan, None, actions);
            });
        }
        Back::Renamed(free) => {
            ui.label(line);
            ui.label(format!(
                "There is a scan called {} now, and lumap never writes over one.",
                scan.name
            ));
            put_back_button(ui, scan, Some(free), actions);
        }
        Back::No(why) => {
            ui.label(line);
            ui.label(format!(
                "It cannot be put back: {why}. What is left of it stays in {}.",
                scan.hold.display()
            ));
        }
    }
}

/// The button that puts `scan` back, as `free` when its own name is taken.
fn put_back_button(
    ui: &mut egui::Ui,
    scan: &Removed,
    free: Option<&String>,
    actions: &mut Actions,
) {
    let renamed = free.map_or_else(String::new, |f| format!(" as {f}"));
    let text = format!("{PUT_BACK}{renamed}");
    let label = format!("{}{renamed}", put_back_name(&scan.name));
    let button = ui
        .button(text)
        .on_hover_text("Move it back into the show's scan folder, whole. Nothing is deleted.");
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.as_str()));
    if button.clicked() {
        actions.unused_scans = Some(Do::PutBack(scan.hold.clone(), free.cloned()));
    }
}

/// The buttons under the lists. True when the window is to close.
fn buttons(ui: &mut egui::Ui, survey: Option<&Survey>, actions: &mut Actions) -> bool {
    let asks = survey.filter(|s| !s.is_empty());
    if asks.is_some() {
        ui.label(RichText::new(UNSEEN).weak());
    }
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        let keep = ui.button(if asks.is_some() { KEEP } else { CLOSE });
        if ui.memory(|m| m.focused().is_none()) {
            keep.request_focus();
        }
        if let Some(survey) = asks {
            if !survey.unused.is_empty() && crate::theme::primary_button(ui, REMOVE).clicked() {
                actions.unused_scans = Some(Do::Remove(survey.to_move()));
            }
            if !survey.expired.is_empty() && crate::theme::danger_button(ui, DELETE_OLD).clicked() {
                actions.unused_scans = Some(Do::DeleteOld(survey.to_delete()));
            }
        }
        keep.clicked()
    })
    .inner
}

impl crate::editor::LumapApp {
    /// The show files lumap knows of besides the open one (see [`unused::known_shows`]): the
    /// recent list, the playlist open here and the setlist saved last.
    fn known_shows(&self) -> Result<Vec<PathBuf>, String> {
        let playlist = &self.panels.playlist.playlist.entries;
        let loaded: Vec<PathBuf> = playlist.iter().map(|e| PathBuf::from(&e.path)).collect();
        let (mut shows, note) = unused::known_shows(&self.settings, &loaded)?;
        // An earlier version still finds the scan it was made with.
        shows.extend(versions::beside(&self.editor.base_dir()));
        if let Some(note) = note {
            log::info!("{note}");
        }
        Ok(shows)
    }

    /// Runs what the window asked for: looks at the scan folder, moves the unused scans away,
    /// deletes the old removed ones or puts one back, whichever the person chose (each looked at
    /// again first), and shows the lists as they are after it. Nothing is removed while a scan
    /// runs or another lumap holds the one-lumap lock.
    pub(in crate::editor) fn run_unused_scans(&mut self, what: Do) {
        let scanning = self.scan.is_some();
        let alone = crate::one_lumap::alone().map_err(str::to_string);
        let ready = alone.and_then(|()| self.known_shows());
        let said = match what {
            Do::Ask => None,
            Do::Remove(chosen) | Do::DeleteOld(chosen) => Some(
                ready
                    .clone()
                    .and_then(|others| unused::remove(&self.editor, scanning, others, &chosen))
                    .map(|moved| moved.said()),
            ),
            Do::PutBack(hold, called) => Some(
                unused::put_back(&mut self.editor, scanning, &hold, called.as_deref())
                    .map(|back| back.said()),
            ),
        };
        if let Some(Ok(done)) = &said {
            self.editor.status.clone_from(done);
        }
        let looked = ready.and_then(|others| unused::survey(&self.editor, scanning, others));
        // A reason that stands under the heading anyway is not said twice.
        let twice = matches!((&said, &looked), (Some(Err(a)), Err(b)) if a == b);
        self.panels.unused_scans = Some(Ask {
            looked,
            away: unused::away_of(&self.editor),
            said: said.filter(|_| !twice),
        });
    }
}
