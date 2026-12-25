//! Active modal precedence and Escape handling so open sheets consume Escape before
//! live-show unlock or editor actions.

use super::{panels, LumapApp, Pending};
use crate::editor::live::CloseOfShow;
use eframe::egui;

/// Active modal layer checked in strict top-to-bottom precedence for Esc & shortcut blocking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActiveModal {
    Recovery,
    PendingChanges,
    LiveClose,
    DeleteProjector,
    GameShowAsk,
    ConfirmDelete,
    NewerFile,
    Versions,
    UnusedScans,
    FilmKitExport,
    FilmKitImport,
    SmartHomeAsk,
    Palette,
    Help,
    Settings,
    SaveMapping,
    GoLive,
    Party,
    GameKit,
    DeleteRoom,
    Files,
    ScanSheet,
    MovedWizard,
}

/// True for confirmation and edit sheets where only `Blackout` (`B`) may bypass during a live
/// show (holding `Space`, `H`, `Delete`, `R`, `M`, `A`, `C`, `K`).
pub(super) fn is_confirmation_sheet(modal: ActiveModal) -> bool {
    matches!(
        modal,
        ActiveModal::DeleteProjector
            | ActiveModal::GameShowAsk
            | ActiveModal::ConfirmDelete
            | ActiveModal::NewerFile
            | ActiveModal::Versions
            | ActiveModal::UnusedScans
            | ActiveModal::FilmKitExport
            | ActiveModal::FilmKitImport
            | ActiveModal::SmartHomeAsk
    )
}

fn modal_layer_open(ctx: &egui::Context, id: &str) -> bool {
    let target = egui::Id::unique(id);
    ctx.memory(|m| {
        m.areas().visible_layer_ids().iter().any(|l| l.id == target)
            || m.top_modal_layer().is_some_and(|l| l.id == target)
    })
}

impl LumapApp {
    /// Returns the topmost open modal, or `None` when no blocking modal is active.
    pub(crate) fn active_modal(&self) -> Option<ActiveModal> {
        if self.editor.recovery.is_some() {
            Some(ActiveModal::Recovery)
        } else if self.editor.pending.is_some() {
            Some(ActiveModal::PendingChanges)
        } else if self.panels.live_close_open {
            Some(ActiveModal::LiveClose)
        } else if self.panels.cut.delete.is_some() {
            Some(ActiveModal::ConfirmDelete)
        } else if self.panels.newer_file.is_some() {
            Some(ActiveModal::NewerFile)
        } else if self.panels.versions.is_some() {
            Some(ActiveModal::Versions)
        } else if self.panels.unused_scans.is_some() {
            Some(ActiveModal::UnusedScans)
        } else if panels::steps::smart_home_calls::stands_open(
            &self.editor,
            self.panels.golive || self.panels.settings_open,
        ) {
            Some(ActiveModal::SmartHomeAsk)
        } else if self.panels.palette.open {
            Some(ActiveModal::Palette)
        } else if self.panels.help {
            Some(ActiveModal::Help)
        } else if self.panels.settings_open {
            Some(ActiveModal::Settings)
        } else if self.panels.save_mapping_open {
            Some(ActiveModal::SaveMapping)
        } else if self.panels.golive {
            Some(ActiveModal::GoLive)
        } else if self.party.asks() {
            Some(ActiveModal::Party)
        } else if self.panels.game_kit.is_some() {
            Some(ActiveModal::GameKit)
        } else if self.panels.ask_delete_room.is_some() {
            Some(ActiveModal::DeleteRoom)
        } else if self.files.ask.is_some() {
            Some(ActiveModal::Files)
        } else if self.panels.scan_sheet && !self.editor.show_mode {
            Some(ActiveModal::ScanSheet)
        } else if self
            .live
            .moved_alert
            .as_ref()
            .is_some_and(|a| a.wizard_open)
            || self
                .panels
                .moved_alert
                .as_ref()
                .is_some_and(|a| a.wizard_open)
        {
            Some(ActiveModal::MovedWizard)
        } else {
            None
        }
    }

    /// Like [`Self::active_modal`], plus modal sheets whose open flag lives in `ctx` temp state.
    pub(crate) fn active_modal_in(&self, ctx: &egui::Context) -> Option<ActiveModal> {
        if panels::confirm_delete::delete_projector_open(ctx) {
            return Some(ActiveModal::DeleteProjector);
        }
        if panels::golive::game_show_ask(ctx).is_some() {
            return Some(ActiveModal::GameShowAsk);
        }
        if let Some(m) = self.active_modal() {
            return Some(m);
        }
        if modal_layer_open(ctx, "lumap-film-kit-export") {
            Some(ActiveModal::FilmKitExport)
        } else if modal_layer_open(ctx, "lumap-film-kit-import") {
            Some(ActiveModal::FilmKitImport)
        } else {
            None
        }
    }

    /// Handles `Escape` against any open sheet/popover before falling through to tool or show
    /// unlock handling. Returns `true` when `Escape` was consumed.
    #[allow(clippy::too_many_lines)]
    pub(super) fn handle_modal_escape(
        &mut self,
        ctx: &egui::Context,
        active_modal: Option<ActiveModal>,
        prev_modal_key: egui::Id,
    ) -> bool {
        let restore_focus = |ctx: &egui::Context| {
            ctx.data_mut(|d| d.insert_temp(prev_modal_key, true));
            ctx.request_repaint();
        };
        if panels::dialogs::help_topics::is_sheet_open(ctx) {
            panels::dialogs::help_topics::close_sheet(ctx);
            restore_focus(ctx);
            return true;
        }
        match active_modal {
            Some(ActiveModal::DeleteProjector) => {
                panels::confirm_delete::cancel_delete_projector(ctx);
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::GameShowAsk) => {
                panels::golive::cancel_game_show_ask(ctx);
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::ConfirmDelete) => {
                self.panels.cut.delete = None;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::NewerFile) => {
                self.panels.newer_file = None;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::Versions) => {
                self.panels.versions = None;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::UnusedScans) => {
                self.panels.unused_scans = None;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::SmartHomeAsk) => {
                self.editor.ask_here_later();
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::FilmKitExport | ActiveModal::FilmKitImport) => {
                // Hand Escape back so the modal's own `should_close` closes it this frame.
                ctx.input_mut(|i| {
                    i.events.push(egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: Some(egui::Key::Escape),
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                });
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::Help) => {
                self.panels.help = false;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::Settings) => {
                self.panels.settings_open = false;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::PendingChanges) => {
                if self.editor.pending == Some(Pending::Close) && self.editor.show_mode {
                    self.live.close_of_show = CloseOfShow::Running;
                }
                self.editor.pending = None;
                self.panels.leave_home_after_pending = false;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::LiveClose) => {
                self.panels.live_close_open = false;
                self.panels.live_close_dont_ask = false;
                self.live.close_of_show = CloseOfShow::Running;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::GoLive) => {
                self.panels.golive = false;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::Party) => {
                self.party.open = false;
                panels::steps::controllers::party_over::forget(ctx);
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::GameKit) => {
                self.panels.game_kit = None;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::DeleteRoom) => {
                self.panels.ask_delete_room = None;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::Files) => {
                self.files.ask = None;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::SaveMapping) => {
                self.panels.save_mapping_open = false;
                self.panels.mapping_focus_pending = false;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::Palette) => {
                self.panels.palette.open = false;
                self.panels.palette.focus_pending = false;
                restore_focus(ctx);
                true
            }
            Some(ActiveModal::MovedWizard) => {
                if let Some(alert) = &mut self.live.moved_alert {
                    alert.wizard_open = false;
                }
                if let Some(alert) = &mut self.panels.moved_alert {
                    alert.wizard_open = false;
                }
                true
            }
            Some(ActiveModal::ScanSheet) => {
                if self
                    .scan
                    .as_ref()
                    .is_none_or(lumap_session::scan::ScanSession::finished)
                    && !self.live.closer.busy()
                {
                    self.close_scan();
                }
                true
            }
            Some(ActiveModal::Recovery) => true,
            None => {
                if self.panels.output_popover_open || self.panels.lab.popover_open {
                    self.panels.output_popover_open = false;
                    self.panels.lab.popover_open = false;
                    return true;
                }
                if self.live.assistant.open {
                    self.live.assistant.open = false;
                    return true;
                }
                false
            }
        }
    }
}
