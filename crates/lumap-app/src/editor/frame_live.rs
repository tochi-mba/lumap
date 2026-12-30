//! Live-show frame rendering: top-bar notices, live-only `? / F1` key list, confirmation sheets,
//! and projector-delete confirmation.

use super::{panels, LumapApp};
use crate::editor::setlist::LastSetlist;
use crate::editor::shortcuts::live_keys;
use eframe::egui;
use std::time::Instant;

impl LumapApp {
    /// A live show: the Perform console, locked, with the windows a live show can still open.
    pub(super) fn live_frame(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        now: Instant,
        clock: f64,
    ) {
        let mut actions = panels::Actions::default();
        live_keys::live_top_notices(ui, ctx, self, now);
        panels::live_lock_screen(
            ui,
            &mut self.editor,
            &mut self.panels,
            &panels::LiveCtx {
                canvas: &self.canvas,
                hub: &self.camera,
                format: self.surface_format,
                monitors: &self.monitors,
                pace: &self.pace,
                now,
                clock,
            },
            &mut actions,
        );
        // System close confirmations and any open confirmation sheets render during show mode,
        // while `? / F1` uses the live-only table (`LIVE_KEYS`) instead of the full cheat sheet.
        let show_dialogs = self.editor.pending.is_some()
            || self.panels.live_close_open
            || self.panels.newer_file.is_some()
            || self.panels.versions.is_some()
            || self.panels.unused_scans.is_some();
        if show_dialogs {
            let help_was = std::mem::replace(&mut self.panels.help, false);
            panels::dialogs(ctx, &mut self.editor, &mut self.panels, &mut actions);
            self.panels.help = help_was;
        }
        live_keys::live_help_window(ctx, &mut self.panels.help);
        panels::confirm_delete::show_delete_projector(ctx, &mut self.editor);
        self.show_wall_sim(ctx, now, &mut actions);
        panels::shell::live_error(ctx, &mut self.editor, &mut self.panels);
        self.run_actions(actions, ctx);
    }

    /// What the panels show of the camera, the light and the last setlist, as they are now.
    pub(super) fn tell_the_panels(&mut self) {
        self.panels.camera_hold = self.live.camera_hold;
        self.panels.camera_busy = self.live.camera_busy;
        self.panels.game_hands_status = self.live.hands.auto_decision;
        self.panels.room_light = self.editor.room_light;
        self.panels.glare_reports = self.live.glare_reports.clone();
        self.panels.proof_summary = self.live.last_proof.clone();
        self.panels.moved_alert = self.live.moved_alert.clone();
        self.panels.scan_waits = self.review_waits();
        self.panels.light_notice.clone_from(&self.live.light_notice);
        // The last setlist is looked for on the disk only when its path changes.
        if self.panels.last_setlist.path != self.settings.last_setlist {
            self.panels.last_setlist = LastSetlist::of(self.settings.last_setlist.as_deref());
        }
    }
}
