//! Keeping a scan's photos (see `lumap_session::scan::tape`): the choice beside the scan's own
//! options, what it means for the person's room, and what is kept, with a button that reads the
//! scan again from it and one that deletes it, once a question is answered.

use super::super::super::scan::tape::{self, Kept, Shelf};
use super::super::super::scan::ScanSession;
use super::super::super::Editor;
use super::super::confirm_delete::{Answer, ConfirmDelete};
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::words::count;
use lumap_session::scan::session::REREAD_IN_SHOW;
use lumap_session::scan::unused::size_words;

/// The choice, beside *Scan carefully*.
pub const KEEP: &str = "Keep this scan's photos";
/// The button that reads a scan again, when one projector has photos.
pub const READ: &str = "Read this scan again";
/// The button that deletes the photos, when one projector has them.
pub const DELETE: &str = "Delete the photos";
/// What keeping them means, said while the choice is on.
pub const PRIVATE: &str = "These are photos of your room. They stay on this computer, in this \
     show's scan folder, and are left out when you save the show under another name or export the \
     room. Usually 30 to 150 MB for each projector.";
/// Said when the photos may not be deleted.
const NOT_IN_SHOW: &str = "Leave show mode to delete these photos.";

/// Whether the next scan keeps its photos, and what is known of those kept before.
#[derive(Default)]
pub struct Tapes {
    /// The next scan keeps them. Off each time lumap starts.
    pub keep: bool,
    /// Why there is no room for them, when there is none, from when the choice was made.
    no_room: Option<String>,
    shelf: Shelf,
    /// The projector whose photos are to be deleted, and the question that waits for its answer.
    asking: Option<(String, ConfirmDelete)>,
}

impl Tapes {
    /// Looks up again what is kept: it changed.
    pub fn forget(&mut self) {
        self.shelf.forget();
    }
}

/// What the panels ask the app to do with the photos kept of a projector, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Read its scan again.
    Read(String),
    /// Delete every photo kept of it.
    Delete(String),
}

/// The choice, and while it is on what it means.
pub(in crate::editor::panels) fn choice(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
) {
    let tapes = &mut state.tapes;
    let changed = ui
        .checkbox(&mut tapes.keep, KEEP)
        .on_hover_text(
            "Keeps every photo the scan takes, so a later version of lumap can read the same \
             scan again, better, without the projector. Without this, a scan still keeps the few \
             photos it needs.",
        )
        .changed();
    if changed {
        tapes.no_room = tapes
            .keep
            .then(|| tape::too_little_room(&editor.scan_root()))
            .flatten();
    }
    if tapes.keep {
        ui.add(egui::Label::new(RichText::new(PRIVATE).weak().small()).wrap());
        if let Some(why) = &tapes.no_room {
            ui.add(egui::Label::new(RichText::new(why).color(crate::theme::LIVE).small()).wrap());
        }
    }
}

/// The photos kept with the show's scans, or with projector `only`'s, each with its buttons.
/// Nothing is drawn when there are none.
pub(in crate::editor::panels) fn kept(
    ui: &mut egui::Ui,
    editor: &Editor,
    only: Option<&str>,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let base = editor.base_dir();
    let shelf = &mut state.tapes.shelf;
    if shelf.look(&editor.project, &base) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    let rows: Vec<(&str, &Kept)> = editor
        .project
        .outputs
        .iter()
        .filter(|o| only.is_none_or(|id| id == o.id))
        .filter_map(|o| {
            let scan = tape::scan_of(&editor.project, &base, &o.id)?;
            Some((o.id.as_str(), shelf.of(&scan)?))
        })
        .collect();
    let named = editor.project.outputs.len() > 1;
    let mut asked = None;
    for (id, kept) in rows {
        if row(ui, id, kept, named, editor.show_mode, actions) {
            let title = format!("Delete the photos of {id}?");
            let what = format!(
                "{} of this scan, and any kept with its earlier scans",
                count(kept.photos, "photo")
            );
            asked = Some((id.to_string(), ConfirmDelete::new(title, what, kept.bytes)));
        }
    }
    if asked.is_some() {
        state.tapes.asking = asked;
    }
}

/// The question before the photos are deleted. Once a frame: the photos can be listed twice, on
/// the card and in the window over it.
pub(in crate::editor) fn ask_first(
    ctx: &egui::Context,
    tapes: &mut Tapes,
    show_mode: bool,
    actions: &mut Actions,
) {
    let Some((id, question)) = &mut tapes.asking else {
        return;
    };
    let Some(answer) = question.show(ctx, show_mode.then_some(NOT_IN_SHOW)) else {
        return;
    };
    if matches!(answer, Answer::Delete { .. }) {
        actions.tape = Some(Ask::Delete(id.clone()));
    }
    tapes.asking = None;
}

/// One projector's photos. True when they are to be deleted, which is asked about first.
fn row(
    ui: &mut egui::Ui,
    id: &str,
    kept: &Kept,
    named: bool,
    show_mode: bool,
    actions: &mut Actions,
) -> bool {
    let (said, read, delete) = if named {
        (
            format!("Photos kept of {id}: {}", kept.size()),
            format!("{READ}: {id}"),
            format!("{DELETE}: {id}"),
        )
    } else {
        (
            format!("Photos kept: {}", kept.size()),
            READ.to_string(),
            DELETE.to_string(),
        )
    };
    ui.add(egui::Label::new(RichText::new(said).small()).wrap());
    if let Some(why) = &kept.trouble {
        ui.add(egui::Label::new(RichText::new(why).color(crate::theme::LIVE).small()).wrap());
    }
    ui.horizontal_wrapped(|ui| {
        let why = if show_mode {
            Some(REREAD_IN_SHOW)
        } else {
            kept.trouble.as_deref()
        };
        if ui
            .add_enabled(why.is_none(), egui::Button::new(read).small())
            .on_hover_text(
                "Makes a new scan from these photos, with nothing on the wall. You see what it \
                 would move before anything changes, and Undo brings the old scan back.",
            )
            .on_disabled_hover_text(why.unwrap_or_default())
            .clicked()
        {
            actions.tape = Some(Ask::Read(id.to_string()));
        }
        ui.add_enabled(!show_mode, egui::Button::new(delete).small())
            .on_hover_text(format!(
                "Deletes every photo kept of {id} in this show, from earlier scans too. The scans \
                 stay as they are. This cannot be undone."
            ))
            .on_disabled_hover_text(NOT_IN_SHOW)
            .clicked()
    })
    .inner
}

/// While a scan runs: that its photos are being kept, or why they are not.
pub(super) fn pill(ui: &mut egui::Ui, session: &ScanSession) {
    let Some(keeping) = session.photos_kept() else {
        return;
    };
    if let Some(why) = keeping.lost {
        crate::theme::pill_tone(ui, "photos not kept", crate::theme::PillTone::Warning)
            .on_hover_text(why);
    } else {
        crate::theme::pill_tone(ui, "keeping the photos", crate::theme::PillTone::Neutral)
            .on_hover_text(format!(
                "{}, {} so far, on this computer only.",
                count(keeping.photos, "photo"),
                size_words(keeping.bytes)
            ));
    }
}
