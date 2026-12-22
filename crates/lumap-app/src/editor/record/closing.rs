//! Closing lumap while it records: the window that says how far the film is, and the way out for
//! whoever will not wait.

use crate::editor::live::CloseOfShow;
use crate::editor::LumapApp;
use eframe::egui::{self, RichText};
use std::time::{Duration, Instant};

/// How long closing lumap waits for a recording's file to be finished.
const CLOSE_WAIT: Duration = Duration::from_secs(15);
/// How long it waits when the show's music is being laid under the film: that reads every
/// song that was heard, which a long show needs longer for.
const CLOSE_WAIT_SOUND: Duration = Duration::from_mins(2);
/// Closes without waiting for the film.
pub(crate) const CLOSE_NOW: &str = "Close now, keep what there is";

/// What was chosen in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// Close, whatever the film has got to.
    CloseNow,
    /// Do not close.
    Stay,
}

impl LumapApp {
    /// Ends the recording under way and closes lumap when its film is finished.
    pub(crate) fn close_after_recording(&mut self, now: Instant) {
        self.record.stop(Duration::ZERO, now);
        self.live.record_next = None;
        self.live.closing = Some(now);
        self.editor.status = "Finishing the recording, then closing.".into();
    }

    /// Closing lumap while it records: the close is held until the file is finished, for up
    /// to [`CLOSE_WAIT`], with a window that says so. After that lumap closes anyway; the file
    /// then plays up to its last two seconds and is finished the next time a recording starts in
    /// its folder. While the show's music is being laid under the film the close is held for up
    /// to [`CLOSE_WAIT_SOUND`]; after that the film stays silent.
    pub(crate) fn hold_close_for_recording(&mut self, ctx: &egui::Context, now: Instant) {
        let asked = ctx.input(|i| i.viewport().close_requested());
        let Some(since) = self.live.closing else {
            // A close that was let through comes back as a request of its own.
            if asked && self.record.active() && !self.panels.record_card.let_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.close_after_recording(now);
            }
            return;
        };
        let patience = if self.record.sounding() {
            self.editor.status = "Adding the music to the recording, then closing.".into();
            CLOSE_WAIT_SOUND
        } else {
            CLOSE_WAIT
        };
        let waited = now.saturating_duration_since(since);
        if !self.record.active() || waited >= patience {
            self.let_close(ctx);
            return;
        }
        match self.closing_window(ctx) {
            Some(Answer::CloseNow) => {
                self.let_close(ctx);
                return;
            }
            Some(Answer::Stay) => {
                self.live.closing = None;
                self.live.close_of_show = CloseOfShow::Running;
                self.editor.status = "lumap stays open. The film is being finished.".into();
            }
            None => {}
        }
        if asked {
            // The window's X again: the same as the first time.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    fn let_close(&mut self, ctx: &egui::Context) {
        self.record.give_up_sound();
        self.live.closing = None;
        self.panels.record_card.let_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// The window: how far the film is, and the two ways on.
    fn closing_window(&mut self, ctx: &egui::Context) -> Option<Answer> {
        let percent = self.record.progress();
        let doing = if self.record.sounding() {
            "Adding the music to your film"
        } else {
            "Finishing your film"
        };
        let mut answer = None;
        let width = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
        egui::Modal::new(egui::Id::unique("lumap-close-after-recording"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_max_width(width);
                let title = ui.heading(format!("{doing}: {percent} %"));
                ui.add_space(4.0);
                ui.add(egui::ProgressBar::new(f32::from(percent) / 100.0))
                    .labelled_by(title.id);
                ui.label(RichText::new("lumap closes by itself when it is done.").weak());
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(CLOSE_NOW)
                        .on_hover_text(
                            "The film plays, but may miss its music or its last two seconds. \
                             lumap tidies the file the next time you record into that folder.",
                        )
                        .clicked()
                    {
                        answer = Some(Answer::CloseNow);
                    }
                    if ui
                        .button("Cancel")
                        .on_hover_text("lumap stays open and finishes the film")
                        .clicked()
                    {
                        answer = Some(Answer::Stay);
                    }
                });
            });
        answer
    }
}
