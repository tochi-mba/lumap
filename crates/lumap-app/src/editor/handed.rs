//! Shows handed over by a second start of lumap (see `crate::one_lumap` and
//! [`lumap_control::hand_over`]): opened like Menu > Open, and this window brought forward.

use super::{LumapApp, Pending};
use eframe::egui;
use lumap_control::hand_over::{Answer, Asked};

impl LumapApp {
    /// Opens each show a second start handed over through the same request Menu > Open makes,
    /// so unsaved work is asked about first, and brings this window forward. While a show is
    /// running or a projector window is open it opens nothing and says so to the second start.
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
            log::info!("opening {name}, handed over by a second start");
            self.request(Pending::Open(asked.path.clone()));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            asked.reply(Answer::Opened);
        }
    }

    /// Takes in what reached this lumap's hand-over listener since the last frame.
    pub(super) fn poll_handed(&mut self, ctx: &egui::Context) {
        let asked = crate::one_lumap::handed(ctx);
        if !asked.is_empty() {
            self.take_handed(ctx, asked);
        }
    }
}
