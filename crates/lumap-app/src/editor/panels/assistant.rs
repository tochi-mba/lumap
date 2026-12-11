//! Dockable Assistant panel (`assistant-panel`): Claude scan-review, prompt input, streamed
//! steps, interactive approvals, session cost/budget display, photo consent, and one-click undo.

use crate::editor::assistant::AssistantState;
use crate::editor::panels::Actions;
use crate::editor::Editor;
use crate::settings::Settings;
use crate::theme::{INFO, LIVE, MUTED, SIGNAL, WARNING};
use eframe::egui::{self, RichText};

/// Renders the dockable right-hand Claude Assistant panel while [`AssistantState::open`] is true.
pub fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    assistant: &mut AssistantState,
    settings: &mut Settings,
    actions: &mut Actions,
) {
    if !assistant.open {
        return;
    }
    let live_read_only = !editor.wall_can_be_borrowed();
    let vp_w = ui.ctx().content_rect().width();
    egui::Panel::right("lumap-assistant-panel")
        .default_size((vp_w * 0.24).clamp(240.0, 340.0))
        .size_range(220.0..=(vp_w * 0.42).max(260.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Assistant");
                if live_read_only {
                    crate::theme::pill(ui, "Read-only (show live)", false);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close assistant").clicked() {
                        assistant.open = false;
                    }
                    ui.label(
                        RichText::new(format!(
                            "${:.2} / ${:.2}",
                            assistant.cost_usd, settings.assistant.max_budget_usd
                        ))
                        .small()
                        .color(MUTED),
                    );
                });
            });
            ui.separator();

            if !settings.assistant.allow_photos {
                let mut allow = settings.assistant.allow_photos;
                ui.label(
                    RichText::new("Room photos are withheld until you grant consent below.")
                        .small()
                        .color(WARNING),
                );
                if ui
                    .checkbox(&mut allow, "Allow sending room photos to Claude")
                    .changed()
                {
                    let mut next = settings.assistant.clone();
                    next.allow_photos = allow;
                    actions.assistant_settings = Some(next);
                }
                ui.add_space(4.0);
            }

            let prompt_lbl = ui.label("Ask Claude");
            let resp = ui
                .add(
                    egui::TextEdit::singleline(&mut assistant.prompt)
                        .desired_width(ui.available_width())
                        .hint_text("Ask about this room, scan, or layout…"),
                )
                .labelled_by(prompt_lbl.id);
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            ui.horizontal_wrapped(|ui| {
                let can_ask = settings.assistant.enabled
                    && !assistant.running
                    && !assistant.prompt.trim().is_empty();
                if (ui.add_enabled(can_ask, egui::Button::new("Ask")).clicked()
                    || (can_ask && enter))
                    && settings.assistant.enabled
                {
                    let prompt = assistant.prompt.clone();
                    assistant.start_run(editor, &settings.assistant, prompt);
                }
                if assistant.running && ui.button(RichText::new("Stop").color(LIVE)).clicked() {
                    assistant.stop();
                }
                if ui
                    .add_enabled(
                        assistant.can_undo(editor) && !live_read_only,
                        egui::Button::new("Undo Claude's changes"),
                    )
                    .clicked()
                {
                    assistant.undo_changes(editor);
                }
            });

            if !settings.assistant.enabled {
                ui.label(
                    RichText::new("Assistant is disabled in Menu ▸ Settings.")
                        .small()
                        .color(MUTED),
                );
            }
            if let Some(err) = &assistant.last_error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).small().color(LIVE));
            }
            if let Some(summary) = &assistant.last_summary {
                ui.add_space(4.0);
                ui.label(RichText::new(summary).small().color(SIGNAL));
            }

            if let Some(pending) = assistant.pending_approval.clone() {
                ui.add_space(6.0);
                crate::theme::card_frame().show(ui, |ui| {
                    ui.strong(format!("Approval needed: {}", pending.action));
                    ui.label(RichText::new(&pending.summary).small());
                    if pending.uses_photo && !settings.assistant.allow_photos {
                        ui.label(
                            RichText::new("Requires permission to send a room photograph.")
                                .small()
                                .color(WARNING),
                        );
                    }
                    if live_read_only {
                        ui.label(
                            RichText::new("Show is live: assistant cannot modify the room.")
                                .small()
                                .color(WARNING),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        let need_photo_consent =
                            pending.uses_photo && !settings.assistant.allow_photos;
                        if need_photo_consent {
                            if ui
                                .add_enabled(
                                    !live_read_only,
                                    egui::Button::new("Allow photos & approve"),
                                )
                                .clicked()
                            {
                                let mut next = settings.assistant.clone();
                                next.allow_photos = true;
                                settings.assistant.allow_photos = true;
                                actions.assistant_settings = Some(next);
                                assistant.decide_approval(true, live_read_only);
                            }
                        } else if ui
                            .add_enabled(!live_read_only, egui::Button::new("Approve"))
                            .clicked()
                        {
                            assistant.decide_approval(true, live_read_only);
                        }
                        if ui.button("Deny").clicked() {
                            assistant.decide_approval(false, live_read_only);
                        }
                    });
                });
            }

            ui.add_space(6.0);
            ui.label(RichText::new("Steps").small().color(INFO));
            egui::ScrollArea::vertical()
                .id_salt("assistant-steps-scroll")
                .show(ui, |ui| {
                    if assistant.steps.is_empty() {
                        ui.label(
                            RichText::new("No assistant steps yet.")
                                .small()
                                .color(MUTED),
                        );
                    } else {
                        for (i, (title, detail)) in assistant.steps.iter().enumerate() {
                            ui.label(RichText::new(format!("{}. {title}", i + 1)).strong());
                            if !detail.trim().is_empty() {
                                ui.label(RichText::new(detail).small().color(MUTED));
                            }
                            ui.add_space(3.0);
                        }
                    }
                });
        });
}
