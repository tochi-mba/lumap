//! Slide-over Lumap Co-Pilot drawer (`lumap-copilot-drawer`): Claude scan-review, prompt
//! input, the chat so far and its streamed steps, interactive approvals, what it costs, photo
//! consent, and one-click undo. Floats over the right edge without resizing the center canvas.

use crate::editor::assistant::AssistantState;
use crate::editor::panels::Actions;
use crate::editor::Editor;
use crate::settings::Settings;
use crate::theme::{INFO, LIVE, MUTED, SIGNAL, WARNING};
use eframe::egui::{self, RichText};
use lumap_core::words::count;
use lumap_session::assistant_chat::trouble;
use lumap_session::assistant_notes as saved_notes;

/// Where a person makes a Claude key.
pub const KEYS_URL: &str = "https://platform.claude.com/settings/keys";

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
                ui.horizontal_wrapped(|ui| {
                    ui.heading("Lumap Co-Pilot");
                    if live_read_only {
                        crate::theme::pill(ui, "Read-only (show live)", false);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Close Co-Pilot").clicked() {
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

                let has_key = editor
                    .companion
                    .tell
                    .claude_key_override
                    .unwrap_or_else(|| assistant.has_api_key());
                if !has_key && settings.assistant.enabled && assistant.nothing_asked_yet() {
                    first_use(ui, editor, actions);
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
                        let prompt = std::mem::take(&mut assistant.prompt);
                        assistant.start_run(editor, &settings.assistant, prompt);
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
                        match crate::editor::assistant_tools::design_from_prompt(editor, &p) {
                            Ok(d) => {
                                let msg = format!(
                                    "{} on {surfaces}, {cues}.",
                                    d.theme,
                                    surfaces = count(d.surfaces, "surface"),
                                    cues = count(d.cues, "cue")
                                );
                                assistant.record_phone_event("design", "Design from prompt", &msg);
                                assistant.steps.push(("Design from prompt".into(), msg));
                            }
                            Err(why) => assistant.last_error = Some(why),
                        }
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
                    let busy = assistant.running || assistant.pending_approval.is_some();
                    if ui
                        .add_enabled(
                            !busy && !assistant.nothing_asked_yet(),
                            egui::Button::new("New chat").small(),
                        )
                        .on_hover_text(
                            "Forgets the questions and answers so far. Changes to the show stay.",
                        )
                        .on_disabled_hover_text(if busy {
                            "Claude is still working on the last question."
                        } else {
                            "This is a new chat: nothing has been asked yet."
                        })
                        .clicked()
                    {
                        assistant.new_chat();
                    }
                });
                cost_line(ui, assistant, settings);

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
                if let Some(err) = assistant.last_error.clone() {
                    ui.add_space(4.0);
                    failure(ui, &err, editor, assistant, settings, actions);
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
                        approval_preview(ui, editor, &pending);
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
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        chat_so_far(ui, assistant);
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

/// What a person without a Claude key does first: get one, put it in Settings, ask.
fn first_use(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
    crate::theme::card_frame().show(ui, |ui| {
        ui.strong("The Co-Pilot needs a Claude key");
        ui.label(
            RichText::new(
                "1. Get a key from Anthropic, the company that makes Claude. Questions are \
                 charged to your account there.",
            )
            .small(),
        );
        if ui
            .add_enabled(!editor.show_mode, egui::Button::new("Get a Claude key"))
            .on_hover_text("Opens platform.claude.com in your browser.")
            .on_disabled_hover_text("Web pages do not open while the show is live.")
            .clicked()
        {
            super::dialogs::help_topics::open_external_url(
                ui.ctx(),
                "Get a Claude key",
                KEYS_URL,
                editor.show_mode,
                !editor.open_outputs.is_empty(),
            );
        }
        ui.label(RichText::new("2. Paste it in Settings, under Companion / AI.").small());
        if ui.button("Open Settings").clicked() {
            actions.open_settings = true;
        }
        ui.label(RichText::new("3. Come back here and ask.").small());
    });
    ui.add_space(4.0);
}

/// What Claude has cost today, where the Co-Pilot stops, and the most one question may cost.
fn cost_line(ui: &mut egui::Ui, assistant: &AssistantState, settings: &Settings) {
    let a = &settings.assistant;
    let today =
        crate::editor::panels::settings::settings_claude::format_usd(assistant.today_cost_usd);
    let of = if a.copilot_day_limit_usd > 0.0 {
        format!(" of ${:.2}", a.copilot_day_limit_usd)
    } else {
        String::new()
    };
    ui.label(
        RichText::new(format!(
            "Claude today: {today}{of}. One question costs at most ${:.2}.",
            a.max_budget_usd
        ))
        .small()
        .color(MUTED),
    );
}

/// Why the last question failed, in plain words (what came back is in the hover text), with
/// what to do next.
fn failure(
    ui: &mut egui::Ui,
    err: &str,
    editor: &Editor,
    assistant: &mut AssistantState,
    settings: &Settings,
    actions: &mut Actions,
) {
    let told = trouble(err);
    let label = ui.label(RichText::new(&told.says).small().color(LIVE));
    if told.says != err {
        label.on_hover_text(format!("What came back: {err}"));
    }
    ui.horizontal_wrapped(|ui| {
        if told.in_settings && ui.button("Open Settings").clicked() {
            actions.open_settings = true;
        }
        if settings.assistant.enabled
            && assistant.can_try_again()
            && ui.button("Try again").clicked()
        {
            assistant.try_again(editor, &settings.assistant);
        }
    });
}

/// The chat before the current answer: each earlier question and answer, then the question the
/// steps below belong to.
fn chat_so_far(ui: &mut egui::Ui, assistant: &AssistantState) {
    for ex in assistant.chat.earlier() {
        ui.label(RichText::new(format!("You asked: {}", ex.user)).strong());
        ui.label(RichText::new(&ex.assistant).small());
        ui.add_space(3.0);
    }
    if let Some(asked) = assistant.chat.asked() {
        ui.label(RichText::new(format!("You asked: {asked}")).strong());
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
