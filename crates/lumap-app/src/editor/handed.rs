//! Shows handed over by a second start of lumap (see `crate::one_lumap` and
//! [`lumap_control::hand_over`]): opened like Menu > Open, and this window brought forward.

use super::{LumapApp, Pending};
use eframe::egui;
use lumap_control::hand_over::{Answer, Asked};
use std::time::Instant;

impl LumapApp {
    /// Opens each show a second start handed over through the same request Menu > Open makes,
    /// so unsaved work is asked about first, and brings this window forward. While a show is
    /// running or a projector window is open it opens nothing and says so to the second start.
    /// While a question waits for the person (see [`Self::waiting_for_an_answer`]) it opens
    /// nothing either, as the request would take that question's place and the person's next
    /// click would answer it for the show handed over: it comes forward with its question and
    /// answers `Busy`.
    pub(super) fn take_handed(&mut self, ctx: &egui::Context, asked: Vec<Asked>) {
        for asked in asked {
            let name = asked
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if self.editor.show_mode || !self.editor.open_outputs.is_empty() {
                log::info!("a second start handed over {name}; not opened, as a show is running");
                asked.reply(Answer::ShowRunning);
                continue;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if self.waiting_for_an_answer(ctx) {
                log::info!("a second start handed over {name}; not opened, as a question is up");
                asked.reply(Answer::Busy);
                continue;
            }
            log::info!("opening {name}, handed over by a second start");
            self.request(Pending::Open(asked.path.clone()));
            asked.reply(Answer::Opened);
        }
    }

    /// True while the person has something to answer first: the unsaved-changes question, the
    /// autosave one, a file picker, or any other window that holds the editor until it is
    /// answered (an egui modal, as of the last frame).
    fn waiting_for_an_answer(&self, ctx: &egui::Context) -> bool {
        self.editor.pending.is_some()
            || self.editor.recovery.is_some()
            || self.panels.choosing.is_some()
            || ctx.memory(|m| m.top_modal_layer().is_some())
    }

    /// Takes in what reached this lumap's hand-over listener since the last frame, and tells it
    /// whether an installer run by hand may close lumap: by the same rule as lumap's own
    /// *Install and restart*.
    pub(super) fn poll_handed(&mut self, ctx: &egui::Context) {
        let moment = self.update_moment(Instant::now());
        let live = crate::update::flow::install_refusal(moment).is_some();
        let asked = crate::one_lumap::handed(ctx, live);
        if !asked.is_empty() {
            self.take_handed(ctx, asked);
        }
    }
}
