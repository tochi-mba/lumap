//! Reading a scan again from the photos kept with it, and deleting them, when the panels ask
//! (see `lumap_session::scan::tape`).

use super::panels::scan::{tape_ui::Ask, ScanUi};
use super::panels::Actions;
use super::scan::{tape, unused::size_words, ScanSession};
use super::LumapApp;
use std::time::Instant;

/// Said when the photos are wanted while a scan runs.
const SCANNING: &str = "A scan is running: wait for it, or stop it, then try again.";
/// Said when they are to be deleted during a show.
const SHOW_RUNNING: &str = "Leave show mode first: photos are not deleted during a show.";

impl LumapApp {
    /// Does what the panels asked with the photos kept of a scan.
    pub(super) fn run_tape_action(&mut self, actions: &Actions, now: Instant) {
        let done = match &actions.tape {
            None => return,
            Some(Ask::Read(id)) => self.read_scan_again(id, now),
            Some(Ask::Delete(id)) => self.delete_scan_photos(id),
        };
        if let Err(why) = done {
            self.panels.error = Some(why);
        }
    }

    /// Why the photos cannot be touched now, in words.
    fn photos_busy(&self) -> Option<&'static str> {
        self.review_open()
            .or_else(|| self.scan_running().then_some(SCANNING))
    }

    /// Starts reading projector `id`'s scan again. What comes of it is asked about and taken in
    /// like a new scan's.
    fn read_scan_again(&mut self, id: &str, now: Instant) -> Result<(), String> {
        if let Some(why) = self.photos_busy() {
            return Err(why.into());
        }
        let session = ScanSession::read_again(&self.editor, id, now)?;
        self.panels.scan_ui = ScanUi::default();
        self.scan = Some(session);
        self.live.outcome = None;
        self.live.settled = false;
        self.live.lab_scan = false;
        self.live.warnings.clear();
        self.live.skipped.clear();
        self.panels.scan_sheet = true;
        Ok(())
    }

    /// Deletes every photo kept of projector `id` in this show.
    fn delete_scan_photos(&mut self, id: &str) -> Result<(), String> {
        if self.editor.show_mode {
            return Err(SHOW_RUNNING.into());
        }
        if let Some(why) = self.photos_busy() {
            return Err(why.into());
        }
        let scan = tape::scan_of(&self.editor.project, &self.editor.base_dir(), id);
        let gone = tape::delete(&self.editor.scan_root(), scan.as_deref(), id);
        self.panels.tapes.forget();
        self.editor.status = format!(
            "Deleted the photos kept of {id} ({}). Its scan stays.",
            size_words(gone?)
        );
        Ok(())
    }
}
