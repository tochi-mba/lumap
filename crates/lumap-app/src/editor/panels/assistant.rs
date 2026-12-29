//! Slide-over Lumap Co-Pilot drawer (`lumap-copilot-drawer`): Claude scan-review, prompt
//! input, streamed steps, interactive approvals, session cost/budget display, photo consent, and
//! one-click undo. Floats over the right edge without resizing the center canvas.

use crate::editor::assistant::AssistantState;
use crate::editor::panels::Actions;
use crate::editor::Editor;
use crate::settings::Settings;
use crate::theme::{INFO, LIVE, MUTED, SIGNAL, WARNING};
use eframe::egui::{self, RichText};
use lumap_core::words::count;
use lumap_session::assistant_notes as saved_notes;

/// Why the buttons that change the room are greyed out during a show.
const SHOW_IS_LIVE: &str = "The show is live: Claude cannot change the room until it ends.";

/// Renders the slide-over Lumap Co-Pilot drawer while [`AssistantState::open`] is true.
#[allow(clippy::too_many_lines)]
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
    let vp = ui.ctx().content_rect();
    let vp_w = vp.width();
    let vp_h = vp.height();
    let drawer_w = (vp_w * 0.28)
        .clamp(300.0, 420.0)
        .min((vp_w - 24.0).max(240.0));
    let max_h = (vp_h
        - crate::theme::TOKENS.top_bar_height
        - crate::theme::TOKENS.status_bar_height
        - 20.0)
        .max(240.0);
    egui::Area::new(egui::Id::NULL.with("lumap-copilot-drawer"))
        .order(egui::Order::Foreground)
        .anchor(
            egui::Align2::RIGHT_TOP,
            egui::vec2(-8.0, crate::theme::TOKENS.top_bar_height + 8.0),
        )
        .show(ui.ctx(), |ui| {
            crate::theme::modal_frame().show(ui, |ui| {
                ui.set_width(drawer_w);
                ui.set_max_height(max_h);
                drawer_header(ui, assistant, settings, live_read_only);
                ui.separator();
                model_picker(ui, settings, actions);

                if assistant.needs_api_key() {
                    missing_key_state(ui, actions);
                    return;
                }

                if !settings.assistant.allow_photos {
                    let mut allow = settings.assistant.allow_photos;
                    ui.label(
                        RichText::new(
                            "Lab proof-sheet camera images are withheld until you allow them below. Chat prompts do not attach room photos yet.",
                        )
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

                action_bar(ui, editor, assistant, settings, live_read_only, enter);

                egui::CollapsingHeader::new("Show notes")
                    .default_open(false)
                    .show(ui, |ui| {
                        #[derive(Clone)]
                        struct CachedNotes {
                            path: Option<std::path::PathBuf>,
                            at: f64,
                            text: String,
                            foreign: bool,
                        }
                        let t = ui.input(|i| i.time);
                        let p = editor.path.clone();
                        let cache_id = egui::Id::NULL.with("lumap-assistant-notes-cache");
                        let notes_file =
                            crate::editor::assistant_tools::notes_path(editor.path.as_deref());
                        let book = lumap_session::consents::default_dir();
                        let (notes, foreign) =
                            match ui.ctx().data(|d| d.get_temp::<CachedNotes>(cache_id)) {
                                Some(hit) if hit.path == p && (t - hit.at).abs() < 1.0 => {
                                    (hit.text, hit.foreign)
                                }
                                _ => {
                                    let text = crate::editor::assistant_tools::load_notes(
                                        editor.path.as_deref(),
                                    );
                                    let foreign =
                                        saved_notes::read(notes_file.as_deref(), book.as_deref())
                                            == saved_notes::Notes::Foreign;
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(
                                            cache_id,
                                            CachedNotes {
                                                path: p,
                                                at: t,
                                                text: text.clone(),
                                                foreign,
                                            },
                                        );
                                    });
                                    (text, foreign)
                                }
                            };
                        if foreign {
                            ui.label(
                                RichText::new(saved_notes::FOREIGN_SENTENCE)
                                    .small()
                                    .color(WARNING),
                            );
                            if let (Some(file), Some(book)) = (&notes_file, &book) {
                                if ui.button("Use these notes").clicked() {
                                    if let Err(e) = saved_notes::use_these_notes(file, book) {
                                        editor.status = format!("The notes could not be used: {e}");
                                    }
                                    ui.ctx().data_mut(|d| d.remove::<CachedNotes>(cache_id));
                                }
                            }
                        }
                        if notes.trim().is_empty() {
                            ui.label(
                                RichText::new("No per-show assistant notes yet.")
                                    .small()
                                    .color(MUTED),
                            );
                        } else {
                            ui.label(RichText::new(notes).small());
                        }
                    });

                if !settings.assistant.enabled {
                    ui.label(
                        RichText::new("Co-Pilot is disabled in Menu ▸ Settings.")
                            .small()
                            .color(MUTED),
                    );
                }
                if !assistant.queued_prompts.is_empty() {
                    ui.add_space(4.0);
                    let next = assistant
                        .queued_prompts
                        .front()
                        .map(String::as_str)
                        .unwrap_or_default();
                    ui.label(
                        RichText::new(format!(
                            "Queued ({}): \"{next}\"",
                            assistant.queued_prompts.len()
                        ))
                        .small()
                        .color(WARNING),
                    );
                }
                error_row(ui, editor, assistant, settings);
                design_cards(ui, editor, assistant, live_read_only);
                if let Some(summary) = &assistant.last_summary {
                    ui.add_space(4.0);
                    ui.label(RichText::new(summary).small().color(SIGNAL));
                }

                if let Some(pending) = assistant.pending_approval.clone() {
                    ui.add_space(6.0);
                    crate::theme::card_frame().show(ui, |ui| {
                        ui.strong(format!("Approval needed: {}", pending.action));
                        ui.label(RichText::new(&pending.summary).small());
                        approval_preview(ui, editor, &pending);
                        if pending.uses_photo && !settings.assistant.allow_photos {
                            ui.label(
                                RichText::new("Requires permission to include camera photos in lab proof sheets.")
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
                                    .on_disabled_hover_text(SHOW_IS_LIVE)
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
                                .on_disabled_hover_text(SHOW_IS_LIVE)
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

                streaming_reply(ui, assistant);
                ui.add_space(6.0);
                crate::theme::section_header(ui, "Steps");
                egui::ScrollArea::vertical()
                    .id_salt("assistant-steps-scroll")
                    .max_height((max_h - 220.0).max(120.0))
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
        });
}

/// Drawer header with run budget and Co-Pilot daily spending readout.
fn drawer_header(
    ui: &mut egui::Ui,
    assistant: &mut AssistantState,
    settings: &Settings,
    live_read_only: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.heading("Lumap Co-Pilot");
        if live_read_only {
            crate::theme::pill(ui, "Read-only (show live)", false);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Close Co-Pilot").clicked() {
                assistant.open = false;
            }
            let prefix =
                if lumap_session::assistant_prices::is_known_model(&settings.assistant.model) {
                    "about"
                } else {
                    "guess"
                };
            let run_label = format!(
                "{prefix} ${:.2} / ${:.2}",
                assistant.cost_usd, settings.assistant.max_budget_usd
            );
            ui.label(RichText::new(run_label).small().color(MUTED));
        });
    });
    if settings.assistant.copilot_day_limit_usd > 0.0 {
        ui.label(
            RichText::new(format!(
                "Today's Co-Pilot spend: ${:.2} / ${:.2}",
                assistant.copilot_today_cost_usd, settings.assistant.copilot_day_limit_usd
            ))
            .small()
            .color(MUTED),
        );
    }
}

/// First-use empty state when no Claude API key is saved yet.
fn missing_key_state(ui: &mut egui::Ui, actions: &mut Actions) {
    ui.add_space(6.0);
    crate::theme::card_frame().show(ui, |ui| {
        ui.strong("Claude key needed to start");
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Co-Pilot uses your own Anthropic API key. Most questions cost a few cents \
                 on your Anthropic bill, and lumap shows an estimate and enforces your daily limit.",
            )
            .small()
            .color(MUTED),
        );
        ui.add_space(4.0);
        ui.label(RichText::new("1. Create a key in the Anthropic Console.").small());
        ui.hyperlink_to(
            "Open Anthropic API keys",
            lumap_session::assistant_errors::CONSOLE_KEYS_URL,
        );
        ui.label(
            RichText::new("2. Open Settings > Companion / AI and paste it under Claude key.")
                .small(),
        );
        ui.label(RichText::new("3. Press Test, then come back here and ask.").small());
        ui.add_space(6.0);
        if ui.button("Open Settings").clicked() {
            actions.open_settings = true;
        }
    });
}

/// Primary button row inside the Co-Pilot drawer.
fn action_bar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    assistant: &mut AssistantState,
    settings: &Settings,
    live_read_only: bool,
    enter: bool,
) {
    ui.horizontal_wrapped(|ui| {
        let can_ask =
            settings.assistant.enabled && !assistant.running && !assistant.prompt.trim().is_empty();
        let ask = ui
            .add_enabled(can_ask, egui::Button::new("Ask"))
            .on_disabled_hover_text(if !settings.assistant.enabled {
                "Co-Pilot is turned off in Menu > Settings."
            } else if assistant.running {
                "Claude is still working on the last question."
            } else {
                "Type a question first."
            });
        if (ask.clicked() || (can_ask && enter)) && settings.assistant.enabled {
            let prompt = assistant.prompt.clone();
            assistant.start_run(editor, &settings.assistant, prompt);
        }
        let has_chat = !assistant.conversation.is_empty() || !assistant.steps.is_empty();
        if ui
            .add_enabled(
                has_chat && !assistant.running,
                egui::Button::new("New chat").small(),
            )
            .on_hover_text("Clear this conversation and start fresh with no prior context.")
            .on_disabled_hover_text(if assistant.running {
                "Claude is still working on the last question."
            } else {
                "No conversation to clear yet."
            })
            .clicked()
        {
            assistant.new_chat();
        }
        if ui
            .small_button("Pre-flight check")
            .on_hover_text(
                "Looks for what would go wrong if you went live now, and lists it \
                 here. It changes nothing and does not ask Claude.",
            )
            .clicked()
        {
            let v = crate::editor::assistant_tools::preflight_check(editor, "");
            assistant.record_phone_event("preflight", "Pre-flight", &v.summary);
            assistant.steps.push(("Pre-flight check".into(), v.summary));
        }
        if ui
            .add_enabled(
                !live_read_only && !assistant.prompt.trim().is_empty(),
                egui::Button::new("Design from prompt").small(),
            )
            .on_disabled_hover_text(if live_read_only {
                SHOW_IS_LIVE
            } else {
                "Type what the room should look like first."
            })
            .clicked()
        {
            let p = assistant.prompt.clone();
            assistant.request_design(editor, &p);
        }
        if assistant.running && ui.button(RichText::new("Stop").color(LIVE)).clicked() {
            assistant.stop();
        }
        if ui
            .add_enabled(
                assistant.can_undo(editor) && !live_read_only,
                egui::Button::new("Undo Co-Pilot changes"),
            )
            .on_disabled_hover_text(if live_read_only {
                SHOW_IS_LIVE
            } else {
                "Claude has changed nothing in this show yet."
            })
            .clicked()
        {
            assistant.undo_changes(editor);
        }
    });
}

/// Plain-English error notice with a **Try again** button when retrying makes sense.
fn error_row(
    ui: &mut egui::Ui,
    editor: &Editor,
    assistant: &mut AssistantState,
    settings: &Settings,
) {
    let Some(err) = assistant.last_error.clone() else {
        return;
    };
    ui.add_space(4.0);
    ui.label(RichText::new(&err).small().color(LIVE));
    let can_retry = lumap_session::assistant_errors::is_retryable_error(&err)
        && assistant.last_prompt.is_some()
        && !assistant.running
        && settings.assistant.enabled;
    if can_retry && ui.small_button("Try again").clicked() {
        assistant.retry_last(editor, &settings.assistant);
    }
}

/// Approval and Keep / Undo cards for **Design from prompt**.
fn design_cards(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    assistant: &mut AssistantState,
    live_read_only: bool,
) {
    if let Some(pending) = assistant.pending_design.clone() {
        ui.add_space(6.0);
        crate::theme::card_frame().show(ui, |ui| {
            ui.strong("Review design before applying");
            ui.label(
                RichText::new(format!(
                    "Theme \"{}\" on {}, adding {}.",
                    pending.theme,
                    count(pending.surfaces, "surface"),
                    count(pending.cues, "cue")
                ))
                .small(),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!live_read_only, egui::Button::new("Apply design"))
                    .on_disabled_hover_text(SHOW_IS_LIVE)
                    .clicked()
                {
                    let _ = assistant.apply_pending_design(editor);
                }
                if ui.button("Cancel").clicked() {
                    assistant.cancel_pending_design();
                }
            });
        });
    }
    if let Some(summary) = assistant.design_card.clone() {
        ui.add_space(6.0);
        crate::theme::card_frame().show(ui, |ui| {
            ui.strong("Design applied");
            ui.label(RichText::new(summary).small().color(SIGNAL));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Keep").clicked() {
                    assistant.keep_applied_design();
                }
                let undo_btn = ui
                    .add_enabled(
                        assistant.can_undo(editor) && !live_read_only,
                        egui::Button::new("Undo"),
                    )
                    .on_disabled_hover_text(SHOW_IS_LIVE);
                if crate::theme::named(undo_btn, "Undo design").clicked() {
                    assistant.undo_changes(editor);
                    assistant.keep_applied_design();
                }
            });
        });
    }
}

/// The answer as it streams in, until the step it belongs to lands.
fn streaming_reply(ui: &mut egui::Ui, assistant: &AssistantState) {
    if assistant.streaming.trim().is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Co-Pilot is writing").small().color(INFO));
    ui.label(RichText::new(assistant.streaming.trim()).small());
}

/// The structured diff and a ghost of each touched surface, drawn over the surface as it is now.
fn approval_preview(
    ui: &mut egui::Ui,
    editor: &Editor,
    pending: &crate::editor::assistant::PendingApproval,
) {
    use crate::editor::assistant::GhostKind;
    if !pending.diff.is_empty() {
        ui.label(RichText::new("Changes").small().color(INFO));
        for d in &pending.diff {
            ui.label(
                RichText::new(format!("{}: {} -> {}", d.path, d.before, d.after))
                    .small()
                    .monospace(),
            );
        }
    }
    let mut outputs: Vec<&str> = pending.ghost.iter().map(|g| g.output.as_str()).collect();
    outputs.dedup();
    for out_id in outputs {
        let aspect = editor
            .project
            .outputs
            .iter()
            .find(|o| o.id == out_id)
            .map_or(16.0 / 9.0, |o| {
                o.width.max(1) as f32 / o.height.max(1) as f32
            });
        let w = ui.available_width().min(260.0);
        let (resp, painter) =
            ui.allocate_painter(egui::vec2(w, w / aspect.max(0.1)), egui::Sense::hover());
        let rect = resp.rect;
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Image, true, format!("Ghost preview {out_id}"))
        });
        painter.rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, MUTED),
            egui::StrokeKind::Inside,
        );
        let to_screen =
            |p: [f32; 2]| rect.min + egui::vec2(p[0] * rect.width(), p[1] * rect.height());
        for s in editor
            .project
            .surfaces
            .iter()
            .filter(|s| s.output == out_id)
        {
            let now: Vec<egui::Pos2> = crate::editor::assistant_bus::outline(&s.warp)
                .into_iter()
                .map(to_screen)
                .collect();
            painter.add(egui::Shape::closed_line(now, egui::Stroke::new(1.0, MUTED)));
        }
        for g in pending.ghost.iter().filter(|g| g.output == out_id) {
            let pts: Vec<egui::Pos2> = g.points.iter().copied().map(to_screen).collect();
            let colour = if g.kind == GhostKind::Removed {
                LIVE
            } else {
                SIGNAL
            };
            painter.add(egui::Shape::convex_polygon(
                pts,
                colour.gamma_multiply(0.25),
                egui::Stroke::new(1.5, colour),
            ));
        }
    }
}

/// Curated Claude model choices shown in the Co-Pilot drawer picker.
const MODEL_CHOICES: [(&str, &str, &str); 4] = [
    (
        "claude-opus-5-6",
        "Opus 5.6 (Recommended)",
        "Best judgment for tricky rooms and layouts. About $4/$20 per 1M tokens.",
    ),
    (
        "claude-sonnet-5-6",
        "Sonnet 5.6",
        "Strong everyday help at half the cost. About $2/$10 per 1M tokens.",
    ),
    (
        "claude-haiku-5-5",
        "Haiku 5.5",
        "Fast and cheapest for quick questions. About $0.10/$0.50 per 1M (higher past 100k).",
    ),
    (
        "claude-fable-5-2",
        "Fable 5.2",
        "Highest-end reasoning for complex scenes. About $8/$40 per 1M tokens.",
    ),
];

/// Display label and short blurb for a model id.
fn model_choice_copy(model: &str) -> (&str, Option<&'static str>) {
    MODEL_CHOICES
        .iter()
        .find(|(id, _, _)| *id == model)
        .map_or((model, None), |(_, label, blurb)| (*label, Some(*blurb)))
}

/// Plain-English model picker shared by the Co-Pilot drawer and Settings.
/// Returns `true` when the user picked a different model.
pub(super) fn model_picker_for(ui: &mut egui::Ui, model: &mut String, id_salt: &str) -> bool {
    let (current_label, current_blurb) = model_choice_copy(model);
    let current_label = current_label.to_owned();
    let is_known = lumap_session::assistant_prices::is_known_model(model);
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label(RichText::new("Model").small().color(MUTED));
        let combo = egui::ComboBox::from_id_salt(id_salt)
            .selected_text(&current_label)
            .show_ui(ui, |ui| {
                for (id, label, blurb) in MODEL_CHOICES {
                    let selected = model == id;
                    let resp = ui.selectable_label(selected, label).on_hover_text(blurb);
                    if resp.clicked() && !selected {
                        id.clone_into(model);
                        changed = true;
                    }
                }
            });
        let combo_resp = combo.response.labelled_by(lbl.id);
        let selected_value = current_label.clone();
        combo_resp.widget_info(move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Model");
            info.current_text_value = Some(selected_value.clone());
            info
        });
    });
    if !is_known {
        ui.label(
            RichText::new(
                "Unknown model: the cost estimate is a guess based on Sonnet 4.6 pricing.",
            )
            .small()
            .color(WARNING),
        );
    } else if let Some(blurb) = current_blurb {
        ui.label(RichText::new(blurb).small().color(MUTED));
    }
    ui.add_space(4.0);
    changed
}

/// Plain-English model picker with cost readout and unknown-model guess notice.
fn model_picker(ui: &mut egui::Ui, settings: &mut Settings, actions: &mut Actions) {
    if model_picker_for(ui, &mut settings.assistant.model, "lumap-copilot-model") {
        actions.assistant_settings = Some(settings.assistant.clone());
    }
}

#[cfg(test)]
mod model_picker_tests {
    use super::{model_choice_copy, MODEL_CHOICES};

    #[test]
    fn model_picker_lists_current_models_and_flags_unknown_as_guess() {
        assert_eq!(MODEL_CHOICES[0].0, "claude-opus-5-6");
        assert!(MODEL_CHOICES[0].1.contains("Recommended"));
        for (id, _, _) in MODEL_CHOICES {
            assert!(lumap_session::assistant_prices::is_known_model(id));
            assert!(model_choice_copy(id).1.is_some());
        }
        assert!(!lumap_session::assistant_prices::is_known_model(
            "claude-mystery-9"
        ));
        assert_eq!(
            model_choice_copy("claude-mystery-9"),
            ("claude-mystery-9", None)
        );
    }
}
