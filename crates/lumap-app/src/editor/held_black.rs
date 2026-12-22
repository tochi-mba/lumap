//! The wall held black after lumap stopped without being closed: the start that holds it, the
//! line on the laptop that says why and how to bring the light back, and the mark on this
//! computer (see `lumap_session::held_black`). Nothing of it is drawn on a projector.

use super::live::CloseOfShow;
use super::{LumapApp, Resumed};
use eframe::egui;
use lumap_session::held_black::{Held, Keeper, Mark};
use std::path::PathBuf;
use std::time::Instant;

/// The button that brings the light back.
pub const LIGHT: &str = "Bring the light back";
/// The answer to a black of more than a day ago that leaves the wall as it is.
pub const KEEP: &str = "Keep it black";
/// How, on a page that does not hear `B`.
const PRESS_THE_BUTTON: &str = "Press the button to bring the light back.";

/// The strip's own ground, as the party's.
fn strip_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(crate::theme::INK)
        .inner_margin(egui::Margin::symmetric(12, 6))
}

impl LumapApp {
    /// Holds the wall black when the mark at `mark` says lumap stopped in a live show or a
    /// Blackout, or `resumed` does. Called once, before the first frame.
    pub(super) fn wake_in_the_dark(&mut self, mark: Option<PathBuf>, resumed: Option<&Resumed>) {
        if mark.is_none() {
            log::warn!("no settings folder: a wall that was live cannot come back black");
        }
        let found = mark.as_deref().and_then(Mark::read);
        self.black_mark = Keeper::new(mark, found);
        let now = crate::recover::now_unix_secs();
        if let Some(held) = Held::at_start(found, resumed, now) {
            log::warn!("the wall is held black: {}", held.says("", now));
            let told = resumed.is_some_and(|r| r.blackout);
            self.editor.hold_black(held, told);
        }
    }

    /// Whose hands are on this computer, before any key or click of the frame is read, and the
    /// wall kept black while it is held.
    pub(super) fn whose_hands(&mut self, ctx: &egui::Context) {
        super::web_page_ui::say_whose_hands(ctx, &mut self.editor);
        let by_program = super::lab::plugin::is_the_lab(ctx) || super::web_page_ui::is_a_phone(ctx);
        self.editor.keep_held_black(by_program);
    }

    /// The lines across the top of whatever page is up: the party's, the held black's, and that
    /// the mark cannot be written.
    pub(super) fn strips(&mut self, ui: &mut egui::Ui) {
        self.party_strip(ui);
        if let Some(says) = self.black_mark.trouble() {
            egui::Panel::top("lumap-black-not-kept")
                .frame(strip_frame())
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(says).strong());
                });
        }
        self.held_black_strip(ui);
    }

    /// Why the wall is held black, while it is.
    fn held_black_strip(&mut self, ui: &mut egui::Ui) {
        let Some(held) = self.editor.held_black().copied() else {
            return;
        };
        let hears_b =
            self.editor.show_mode || !(self.panels.home || self.panels.first_light.is_some());
        let how = if hears_b {
            super::panels::LIGHT_BACK
        } else {
            PRESS_THE_BUTTON
        };
        let says = held.says(how, crate::recover::now_unix_secs());
        let (mut light, mut keep) = (false, false);
        egui::Panel::top("lumap-held-black")
            .frame(strip_frame())
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    crate::theme::pill(ui, "HELD BLACK", true);
                    ui.label(egui::RichText::new(says).strong());
                    light = crate::theme::primary_button(ui, LIGHT).clicked();
                    keep = held.asks && ui.button(KEEP).clicked();
                });
            });
        if light {
            self.editor.lift_held_black();
        } else if keep {
            self.editor.keep_it_black();
        }
    }

    /// Keeps the mark on this computer as the wall is about to be, before the projectors are
    /// drawn, and notes whether closing now leaves it. Windows says only that a close was asked
    /// for, not by whom, so one that no question of lumap's was answered for leaves it.
    pub(super) fn mark_the_black(&mut self, ctx: &egui::Context, now: Instant) {
        let want = self.editor.black_after_a_stop();
        // A yes that was taken back since (Cancel on the question about unsaved work) is none.
        self.closed_by_hand &=
            self.close_confirmed || matches!(self.live.close_of_show, CloseOfShow::Agreed);
        self.nothing_owed.set(want.is_none() || self.closed_by_hand);
        let unix = crate::recover::now_unix_secs();
        if let Some(soon) = self.black_mark.keep(want, now, unix) {
            ctx.request_repaint_after(soon);
        }
    }
}
