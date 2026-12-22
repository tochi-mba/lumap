//! Modal prompts.

use super::super::{Editor, Pending};
use super::missing::{self, Step, Want};
use super::{Actions, LiveCloseAnswer, PanelState, PendingChoice, SHORTCUTS};
use crate::editor::web_page_ui::{is_a_phone, PHONE_HANDS_PRESS};
use eframe::egui::{self, RichText};

#[path = "../help_topics.rs"]
pub mod help_topics;

/// Why "Include camera scans" is greyed out in the Save spot dialog.
pub const NO_SCAN_TO_INCLUDE: &str =
    "No projector has been scanned yet, so there are no scans to include.";

/// Why "Save spot" is greyed out.
pub const SPOT_NEEDS_A_NAME: &str = "Give the spot a name first.";

/// Modal prompts: autosave recovery, unsaved changes and the cheat sheet.
#[allow(clippy::too_many_lines)]
pub fn dialogs(
    ctx: &egui::Context,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    help_topics::sync_projector_guard(ctx, editor);
    help_topics::sheet(ctx);
    super::steps::game_kit::dialog(ctx, editor, state, actions);
    super::delete_room::sheet(ctx, &mut state.ask_delete_room, actions);
    super::unused_scans::sheet(ctx, &mut state.unused_scans, actions);
    super::versions::sheet(ctx, editor, &mut state.versions, actions);
    super::newer_file::sheet(ctx, &mut state.newer_file, actions);
    super::steps::smart_home_calls::ask(ctx, editor, state.golive || state.settings_open);
    if state.live_close_open && editor.pending.is_none() {
        live_close_modal(ctx, state, actions);
    }
    // The earlier versions, opened from this question, stand in its place until they are closed.
    let asks = state.versions.is_none();
    if let Some(auto) = editor.recovery.clone().filter(|_| asks) {
        #[derive(Clone)]
        struct CachedAge {
            path: std::path::PathBuf,
            at: f64,
            note: String,
        }
        let t = ctx.input(|i| i.time);
        let age_id = egui::Id::NULL.with("lumap-recover-age-cache");
        let modified_note = match ctx.data(|d| d.get_temp::<CachedAge>(age_id)) {
            Some(hit) if hit.path == auto && (t - hit.at).abs() < 1.0 => hit.note,
            _ => {
                let note = std::fs::metadata(&auto)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|mt| mt.elapsed().ok())
                    .map_or_else(String::new, |age| {
                        let s = age.as_secs();
                        let count = |n: u64, unit: &str| {
                            format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
                        };
                        let when = match s {
                            0..60 => "less than a minute ago".to_string(),
                            60..3600 => count(s / 60, "minute"),
                            3600..86_400 => count(s / 3600, "hour"),
                            _ => count(s / 86_400, "day"),
                        };
                        format!("lumap kept a copy {when}.")
                    });
                ctx.data_mut(|d| {
                    d.insert_temp(
                        age_id,
                        CachedAge {
                            path: auto.clone(),
                            at: t,
                            note: note.clone(),
                        },
                    );
                });
                note
            }
        };
        let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
        egui::Modal::new(egui::Id::unique("lumap-recover-autosave"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_max_width(max_w);
                ui.heading("Recover autosave?");
                ui.add_space(4.0);
                let replaced = editor
                    .path
                    .as_deref()
                    .is_some_and(|p| crate::autosave::is_replaced(p, &auto));
                let other = editor
                    .path
                    .as_deref()
                    .is_some_and(|p| crate::autosave::is_other(p, &auto));
                ui.label(match editor.path.as_deref().and_then(|p| p.file_name()) {
                    Some(name) if replaced => format!(
                        "Another show was saved over {}. This is the unsaved work of the show \
                         that file held before. {modified_note}",
                        name.to_string_lossy()
                    ),
                    Some(name) if other => format!(
                        "{} was open in another lumap window that had not saved its changes \
                         when this show was saved. This is that window's unsaved work. \
                         {modified_note}",
                        name.to_string_lossy()
                    ),
                    Some(name) => format!(
                        "lumap closed before the last changes to {} were saved. {modified_note}",
                        name.to_string_lossy()
                    ),
                    None => format!("lumap closed before a new show was saved. {modified_note}"),
                });
                ui.add_space(4.0);
                ui.label(if replaced {
                    "Recover puts that older show in place of the one open now, for you to save \
                     under another name. Discard deletes it for good."
                } else {
                    "Recover brings the unsaved work back, for you to save. Discard deletes it \
                     for good."
                });
                ui.add_space(4.0);
                ui.label(RichText::new(auto.display().to_string()).weak().small());
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if crate::theme::primary_button(ui, "Recover").clicked() {
                        editor.recover();
                    }
                    if crate::theme::danger_button(ui, "Discard").clicked() {
                        editor.discard_recovery();
                    }
                    if editor.path.is_some() {
                        super::versions::way_in(ui, actions);
                    }
                });
            });
    }
    // The question about a newer file came from this one's Save: one window at a time.
    let pending = editor.pending.clone();
    if let Some(pending) = pending.filter(|_| state.newer_file.is_none()) {
        let (description, save_label, discard_label) = match &pending {
            Pending::Close => (
                "Save your show before quitting? Unsaved changes will be lost.",
                "Save and quit",
                "Quit without saving",
            ),
            Pending::InstallUpdate => (
                "The update will restart lumap. Save your show before installing?",
                "Save and install",
                "Install without saving",
            ),
            Pending::New | Pending::NewKeepOutputs | Pending::NewForDisplays => (
                "Save your current show before starting a new one?",
                "Save and create",
                "Create without saving",
            ),
            Pending::Open(_) | Pending::ContinueLastNight(_) => (
                "Save your current show before opening another?",
                "Save and open",
                "Open without saving",
            ),
            Pending::StartFromSpot(_) => (
                "Save your current show before starting a new one in this room?",
                "Save and start",
                "Start without saving",
            ),
            Pending::Demo(_) => (
                "Save your current show before opening the demo?",
                "Save and open",
                "Open without saving",
            ),
            Pending::FirstLight => (
                "Save your current show before starting a new one?",
                "Save and start",
                "Start without saving",
            ),
            Pending::Playlist(_) => (
                "Save your current show before the playlist opens its own?",
                "Save and play",
                "Play without saving",
            ),
        };
        let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
        let modal = egui::Modal::new(egui::Id::unique("lumap-unsaved-changes"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_max_width(max_w);
                ui.heading("Unsaved changes");
                ui.label(description);
                ui.add_space(10.0);
                // Both answers but Cancel install: neither is a phone's to press.
                let phone = pending == Pending::InstallUpdate && is_a_phone(ui.ctx());
                let greyed = |ui: &mut egui::Ui, label: &str| {
                    ui.add_enabled(false, egui::Button::new(label))
                        .on_disabled_hover_text(PHONE_HANDS_PRESS)
                };
                ui.horizontal_wrapped(|ui| {
                    let save = if phone {
                        greyed(ui, save_label)
                    } else {
                        crate::theme::primary_button(ui, save_label)
                    };
                    if save.clicked() {
                        actions.resolve_pending = Some(PendingChoice::Save);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.resolve_pending = Some(PendingChoice::Cancel);
                    }
                    let discard = if phone {
                        greyed(ui, discard_label)
                    } else {
                        crate::theme::danger_button(ui, discard_label)
                    };
                    if discard.clicked() {
                        actions.resolve_pending = Some(PendingChoice::Discard);
                    }
                });
            });
        if modal.should_close() {
            actions.resolve_pending = Some(PendingChoice::Cancel);
        }
    }
    if state.help {
        let vp = ctx.content_rect();
        egui::Window::new("Keyboard shortcuts")
            .collapsible(false)
            .resizable(false)
            .default_width((vp.width() - 48.0).clamp(300.0, 520.0))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .min_scrolled_height((vp.height() - 200.0).clamp(180.0, 420.0))
                    .max_height((vp.height() - 160.0).clamp(180.0, 460.0))
                    .show(ui, |ui| {
                        for (group, keys) in SHORTCUTS {
                            crate::theme::section_header(ui, group);
                            egui::Grid::new(("shortcuts", *group))
                                .num_columns(2)
                                .min_col_width(160.0)
                                .spacing([24.0, 4.0])
                                .show(ui, |ui| {
                                    for (k, what) in *keys {
                                        crate::theme::keycap(ui, k);
                                        ui.label(*what);
                                        ui.end_row();
                                    }
                                });
                        }
                    });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Close").clicked() {
                        state.help = false;
                    }
                    let outputs_open = !editor.open_outputs.is_empty();
                    help_topics::help_link_button(
                        ui,
                        "Open the documentation",
                        "Documentation",
                        help_topics::DOCUMENTATION_TARGET,
                        editor.show_mode,
                        outputs_open,
                    );
                    help_topics::help_link_button(
                        ui,
                        "Troubleshooting",
                        "Troubleshooting",
                        help_topics::TROUBLESHOOTING_TARGET,
                        editor.show_mode,
                        outputs_open,
                    );
                });
            });
    }
    if state.save_mapping_open {
        let mut close = false;
        let vp = ctx.content_rect();
        let max_w = (vp.width() - 48.0).clamp(280.0, 420.0);
        let max_scroll_h = (vp.height() - 180.0).clamp(160.0, 420.0);
        let mut submit_mapping = false;
        let modal = egui::Modal::new(egui::Id::unique("lumap-save-mapping"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_width(max_w);
                ui.heading("Save room spot");
                egui::ScrollArea::vertical()
                    .id_salt("lumap-save-mapping-scroll")
                    .auto_shrink([false, true])
                    .max_height(max_scroll_h)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(
                                "Remember your projectors, surface shapes, masks and camera scans so you can \
                                 move the projector elsewhere and restore this exact mapping later.",
                            )
                            .weak(),
                        );
                        ui.add_space(8.0);
                        let field_w = (ui.available_width() - 8.0).clamp(160.0, 320.0);
                        let name_lbl = ui.label("Spot name");
                        let name_resp = ui
                            .add(
                                egui::TextEdit::singleline(&mut state.mapping_name)
                                    .desired_width(field_w)
                                    .hint_text("Desk shelf"),
                            )
                            .labelled_by(name_lbl.id);
                        if state.mapping_focus_pending {
                            name_resp.request_focus();
                            state.mapping_focus_pending = false;
                        }
                        ui.add_space(4.0);
                        let note_lbl = ui.label("Placement reminder (optional)");
                        let note_resp = ui
                            .add(
                                egui::TextEdit::singleline(&mut state.mapping_note)
                                    .desired_width(field_w)
                                    .hint_text("Right bookshelf, aimed at hallway door"),
                            )
                            .labelled_by(note_lbl.id);
                        ui.add_space(4.0);
                        let has_scan = !editor.project.outputs.iter().all(|o| o.scan.is_none());
                        ui.add_enabled(
                            has_scan,
                            egui::Checkbox::new(
                                &mut state.mapping_include_scans,
                                "Include camera scans (wall photos & optical alignment maps)",
                            ),
                        )
                        .on_disabled_hover_text(NO_SCAN_TO_INCLUDE);
                        if !has_scan {
                            let step = Step::for_scan(editor, None);
                            let wants = vec![Want::SaveSpot];
                            // The scan needs the window, and the dialog is offered again after
                            // it. A projector is added behind the dialog, which then asks for
                            // the scan.
                            let scans = step != Step::AddProjector;
                            let pressed = missing::row(ui, editor, step, "save it too", wants);
                            close |= pressed && scans;
                        }
                        submit_mapping = (name_resp.has_focus() || note_resp.has_focus())
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    });
                ui.add_space(10.0);
                let has_scan = !editor.project.outputs.iter().all(|o| o.scan.is_none());
                let valid = !state.mapping_name.trim().is_empty();
                let enter_submit = valid && submit_mapping;
                ui.horizontal(|ui| {
                    if crate::theme::primary_button_enabled(
                        ui,
                        valid,
                        "Save spot",
                        SPOT_NEEDS_A_NAME,
                    )
                    .clicked()
                        || enter_submit
                    {
                        actions.save_mapping = Some((
                            state.mapping_name.trim().to_string(),
                            state.mapping_note.trim().to_string(),
                            state.mapping_include_scans && has_scan,
                        ));
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            state.save_mapping_open = false;
            state.mapping_focus_pending = false;
        }
    }
}

/// Modal shown when closing the window during a live show and `allow_close_during_show` is off.
fn live_close_modal(ctx: &egui::Context, state: &mut PanelState, actions: &mut Actions) {
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
    let modal = egui::Modal::new(egui::Id::unique("lumap-live-show-close"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading("A show is running");
            ui.add_space(4.0);
            ui.label(
                "Closing lumap will stop the live show. You can also press close again within \
                 3 seconds to exit right away.",
            );
            ui.add_space(6.0);
            ui.checkbox(
                &mut state.live_close_dont_ask,
                "Don't ask again while a show is running",
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if crate::theme::danger_button(ui, "Stop show & close").clicked() {
                    actions.live_close_answer = Some(LiveCloseAnswer::StopAndClose {
                        dont_ask_again: state.live_close_dont_ask,
                    });
                }
                if ui.button("Keep running").clicked() {
                    actions.live_close_answer = Some(LiveCloseAnswer::KeepRunning);
                }
            });
        });
    if modal.should_close() {
        actions.live_close_answer = Some(LiveCloseAnswer::KeepRunning);
    }
}
