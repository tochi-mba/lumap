//! Unified `Talk to <name>` box in the AI Companion card (`todo/companion-one-box.md`).
//!
//! Desktop typing, speech STT, and the Phone Remote all route through
//! `Editor::tell_companion`, which parses everyday room commands offline first before falling
//! back to a connected external AI or Claude when configured.

use super::super::super::web_page_ui::{is_a_phone, PHONE_HANDS_ASK};
use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::companion::turn::says_yes;
use lumap_session::state::companion_tell::{TellFrom, TellSpeaker, TellTurn};

/// Says yes to what the companion asked first.
pub const ASK_YES_BUTTON: &str = "Yes, do it";
/// Says no to what the companion asked first.
pub const ASK_NO_BUTTON: &str = "No, leave it";

/// Primary send button in the unified Talk to `<name>` box.
pub const TALK_SEND_BUTTON: &str = "Send";
/// Hint shown inside the unified Talk to `<name>` field.
pub const TALK_HINT: &str = "put a globe on the shelf · timer 10 min · say: hello";

/// Where a typed message goes, shown on hover over the box and its button.
pub const TELL_PRIVACY: &str = "Everyday room requests run on this computer and are never written \
     to disk. When an outside AI or Claude is configured and you ask something broader, it goes \
     on the companion's event feed or to Anthropic's API.";

/// Companion display name, falling back to `"Companion"` when empty.
#[must_use]
pub fn companion_display_name(editor: &Editor) -> &str {
    let raw = editor.project.companion.name.trim();
    if raw.is_empty() {
        "Companion"
    } else {
        raw
    }
}

/// The unified Talk to `<name>` section: recent turns with inline Undo, one input box,
/// honest local-vs-Claude status line, and quick action buttons.
pub fn talk_section(ui: &mut egui::Ui, editor: &mut Editor) {
    let comp_name = companion_display_name(editor).to_string();
    ui.add_space(4.0);

    // The question waiting for a yes is drawn once, beside its Yes and No
    // (`render_pending_ask`): the companion's line that asked it stays out of the turns above
    // until it is answered, so the same sentence is never on screen twice.
    let waiting = editor
        .bus
        .companion_ask
        .as_ref()
        .map(lumap_session::state::companion_rights::CompanionAsk::question);
    let mut turns = editor.companion.tell.recent_turns(4);
    turns.retain(|t| {
        t.speaker != TellSpeaker::Companion || waiting.as_deref() != Some(t.text.as_str())
    });
    if !turns.is_empty() {
        render_recent_turns(ui, editor, &comp_name, &turns);
        ui.add_space(4.0);
    }

    let mut send = false;
    let prompt_label = format!("Talk to {comp_name}");
    let label = ui.strong(&prompt_label);
    ui.horizontal_wrapped(|ui| {
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut editor.companion.tell.draft)
                    .hint_text(TALK_HINT)
                    .desired_width(240.0),
            )
            .labelled_by(label.id)
            .on_hover_text(TELL_PRIVACY);
        note_who_typed(ui.ctx(), &editor.companion.tell.draft, field.changed());
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            send = true;
        }
        let has_text = !editor.companion.tell.draft.trim().is_empty();
        let send_resp = ui
            .add_enabled(has_text, egui::Button::new(TALK_SEND_BUTTON))
            .on_hover_text(TELL_PRIVACY)
            .on_disabled_hover_text("Type something to ask or tell the companion first.");
        send_resp.widget_info({
            let acc = format!("Send message to {comp_name}");
            move || egui::WidgetInfo::labeled(egui::Role::Button, has_text, acc.clone())
        });
        if send_resp.clicked() {
            send = true;
        }
    });
    if send {
        send_draft(ui.ctx(), editor);
    }

    ui.label(
        RichText::new(editor.companion_listener_line())
            .weak()
            .small(),
    );
    render_pending_ask(ui, editor);
    if !editor.companion.tell.for_copilot.is_empty() {
        let first = editor
            .companion
            .tell
            .for_copilot
            .first()
            .map(String::as_str)
            .unwrap_or_default();
        ui.label(
            RichText::new(format!(
                "Waiting in queue ({}): \"{first}\"",
                editor.companion.tell.for_copilot.len()
            ))
            .color(crate::theme::WARNING)
            .small(),
        );
    } else if editor.companion.tell.pending_outside_ai.is_some() {
        ui.label(
            RichText::new("Waiting for connected AI (falls back after 15 s)...")
                .weak()
                .small(),
        );
    }
    if editor.companion.tell.claude_ready() || editor.companion.tell.claude_today_usd > 0.0 {
        let today = crate::editor::panels::settings::settings_claude::format_usd(
            editor.companion.tell.claude_today_usd,
        );
        ui.label(
            RichText::new(format!(
                "Today's Claude cost: {today} / ${:.2}",
                editor.companion.tell.claude_day_limit_usd
            ))
            .weak()
            .small(),
        );
    }
    ui.add_space(3.0);
    render_quick_actions(ui, editor);
    render_tonight_list(ui, editor);
}

fn render_recent_turns(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_name: &str,
    turns: &[TellTurn],
) {
    let mut undo_turn_id = None;
    for turn in turns {
        ui.push_id(turn.id, |ui| {
            ui.horizontal_wrapped(|ui| {
                let speaker = match turn.speaker {
                    TellSpeaker::You => "You",
                    TellSpeaker::Companion => comp_name,
                };
                let color = match turn.speaker {
                    TellSpeaker::You => crate::theme::TEXT,
                    TellSpeaker::Companion => crate::theme::SIGNAL,
                };
                ui.label(
                    RichText::new(format!("{speaker}:"))
                        .strong()
                        .small()
                        .color(color),
                );
                ui.label(RichText::new(&turn.text).small());
                if turn.can_undo && !turn.undone {
                    let detail = turn.undo_label.as_deref().unwrap_or(&turn.text);
                    let accessible = format!("Undo {detail} (#{})", turn.id);
                    let btn = ui
                        .small_button("Undo")
                        .on_hover_text(format!("Undo: {detail}"));
                    btn.widget_info({
                        let acc = accessible.clone();
                        move || egui::WidgetInfo::labeled(egui::Role::Button, true, acc.clone())
                    });
                    if btn.clicked() {
                        undo_turn_id = Some(turn.id);
                    }
                } else if turn.undone {
                    ui.label(RichText::new("(undone)").weak().small());
                }
            });
        });
    }
    if let Some(id) = undo_turn_id {
        editor.undo_companion_turn(id);
    }
}

fn render_quick_actions(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.horizontal_wrapped(|ui| {
        let quiet = editor.companion.tell.is_quiet();
        let quiet_label = if quiet {
            "Wake up"
        } else {
            "Quiet for an hour"
        };
        if ui
            .small_button(quiet_label)
            .on_hover_text(if quiet {
                "Resume spoken replies from the companion"
            } else {
                "Silence companion spoken audio for one hour"
            })
            .clicked()
        {
            editor.tell_companion(
                if quiet {
                    "wake up"
                } else {
                    "quiet for an hour"
                },
                TellFrom::Lumap,
            );
        }

        let showing_room = editor.ambient.showing();
        let room_label = if showing_room { "Hide" } else { "Show room" };
        if ui
            .small_button(room_label)
            .on_hover_text(if showing_room {
                "Hide the ambient room pieces"
            } else {
                "Show the ambient room pieces again"
            })
            .clicked()
        {
            editor.tell_companion(
                if showing_room {
                    "hide"
                } else {
                    "show the room"
                },
                TellFrom::Lumap,
            );
        }

        let undo_count = editor.tonight_active_count();
        if undo_count > 0
            && ui
                .small_button(format!("Undo what it did tonight ({undo_count})"))
                .on_hover_text(
                    "Reverse all ticked companion changes from tonight, keeping your own edits",
                )
                .clicked()
        {
            editor.undo_what_companion_did_tonight();
        }
    });
}

/// The words in the talk box may be a phone's: some came while its hands were on this computer.
#[derive(Clone, Copy)]
struct PhoneTyped;

/// Remembers whether a phone may have typed any of `draft`, until the box is empty again: words
/// a phone left there are still its words when a person presses Enter later.
fn note_who_typed(ctx: &egui::Context, draft: &str, changed: bool) {
    let phone = changed && is_a_phone(ctx);
    ctx.data_mut(|d| {
        if draft.trim().is_empty() {
            d.remove::<PhoneTyped>(egui::Id::NULL);
        } else if phone {
            d.insert_temp(egui::Id::NULL, PhoneTyped);
        }
    });
}

/// True when a phone may have typed what is in the talk box, or may be the one that sends it.
fn a_phone_typed(ctx: &egui::Context) -> bool {
    is_a_phone(ctx)
        || ctx
            .data(|d| d.get_temp::<PhoneTyped>(egui::Id::NULL))
            .is_some()
}

/// Sends what is in the talk box, except a yes to the waiting question that a phone may have
/// typed or sent through the remote keyboard.
fn send_draft(ctx: &egui::Context, editor: &mut Editor) {
    let a_yes = editor.bus.companion_ask.is_some() && says_yes(&editor.companion.tell.draft);
    if a_yes && a_phone_typed(ctx) {
        // The question goes on waiting. The words go, so the next ones are a person's own.
        editor.companion.tell.draft.clear();
        editor.status = PHONE_HANDS_ASK.into();
    } else {
        editor.send_companion_draft();
    }
}

/// What the companion asked first, with a Yes and a No the owner can tap.
fn render_pending_ask(ui: &mut egui::Ui, editor: &mut Editor) {
    // Yes and No answer the question they were drawn for, never one that replaced it since.
    let Some((id, question)) = editor
        .bus
        .companion_ask
        .as_ref()
        .map(|ask| (ask.id, ask.question()))
    else {
        return;
    };
    ui.label(RichText::new(question).color(crate::theme::WARNING).small());
    let phone = is_a_phone(ui.ctx());
    ui.horizontal(|ui| {
        // Greyed out it also gives up the keyboard focus, so a phone cannot leave it there for
        // the next Enter.
        let yes = ui
            .add_enabled(!phone, egui::Button::new(ASK_YES_BUTTON))
            .on_disabled_hover_text(PHONE_HANDS_ASK);
        if yes.clicked() {
            let now = editor.sources.time();
            if let Err(why) = editor.approve_companion_ask_for(CompanionAsker::Owner, Some(id), now)
            {
                editor.status = why;
            }
        }
        if ui.button(ASK_NO_BUTTON).clicked() {
            editor.decline_companion_ask_for(Some(id));
        }
    });
    // Below them, so that no button moves under a pointer.
    if phone {
        ui.label(RichText::new(PHONE_HANDS_ASK).weak().small());
    }
}

fn render_tonight_list(ui: &mut egui::Ui, editor: &mut Editor) {
    let entries = editor.tonight_entries_newest_first();
    if entries.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new("What it did tonight").weak().small());
    for entry in entries {
        ui.push_id(("tonight", entry.id), |ui| {
            if entry.undone {
                let note = if entry.kept_names.is_empty() {
                    format!("{} (undone)", entry.in_words())
                } else {
                    format!(
                        "{} (kept your edit to {})",
                        entry.in_words(),
                        entry.kept_names.join(", ")
                    )
                };
                ui.label(RichText::new(note).weak().small());
            } else if entry.too_old() {
                let note = format!("{} (too old to undo)", entry.in_words());
                ui.label(RichText::new(note).weak().small());
            } else {
                let mut ticked = entry.ticked;
                if ui.checkbox(&mut ticked, entry.in_words()).changed() {
                    editor.set_tonight_entry_ticked(entry.id, ticked);
                }
            }
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::panels::Actions;
    use crate::editor::panels::PanelState;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::companion::CompanionCommand;
    use lumap_core::project::demo_project;

    #[test]
    fn kittest_unified_talk_box_runs_local_commands_say_and_undo() {
        let mut editor = Editor::new(demo_project(), None);
        editor.apply_companion_command(CompanionCommand::SetEnabled(true));
        editor.companion_settings(|c| c.name = "Nova".into());
        editor
            .set_surface_nicknames("logo", &["the shelf".into()])
            .unwrap();
        editor.companion.tell.draft = "put a clock on the shelf".into();

        {
            let ed = &mut editor;
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(460.0, 520.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| talk_section(ui, ed));
                });
            h.run();

            assert!(h.query_by_label("Talk to Nova").is_some());
            assert!(h
                .query_by_label("Answers on this computer. Nothing is sent.")
                .is_some());
            h.get_by_label("Send message to Nova").click();
            h.run();

            assert!(h.query_by_label("Undo what it did tonight (1)").is_some());
            h.get_by_label("Quiet for an hour").click();
            h.run();
            assert!(h
                .query_by_label("Quiet mode on. Nothing is spoken aloud.")
                .is_some());
        }
        assert!(editor.companion.tell.draft.is_empty());
        assert_eq!(editor.companion.tell.recent_turns(4).len(), 4);
    }

    #[test]
    fn kittest_companion_card_hides_mic_and_puts_studio_under_more() {
        let mut editor = Editor::new(demo_project(), None);
        editor.apply_companion_command(CompanionCommand::SetEnabled(true));
        let mut state = PanelState::default();
        let mut comp_ui = crate::editor::canvas::CompanionUiState::default();
        let mut actions = Actions::default();

        let ed = &mut editor;
        let st = &mut state;
        let cu = &mut comp_ui;
        let ac = &mut actions;
        let mut themed = false;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(480.0, 760.0))
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::apply(ui.ctx());
                    themed = true;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    super::super::companion_ui::card(ui, ed, st, cu, ac);
                });
            });
        h.run();

        assert!(h.query_by_label("More").is_some());
        assert!(h.query_by_label("Talk to Nova").is_some());
        assert!(h.query_by_label("Microphone").is_none());
        assert!(h.query_by_label("Talk now").is_none());
    }

    #[test]
    fn kittest_yes_and_no_answer_what_the_companion_asked_first() {
        let mut editor = Editor::new(demo_project(), None);
        editor.apply_companion_command(CompanionCommand::SetEnabled(true));
        // An outside AI asks to turn the companion off: it asks first.
        assert_eq!(
            editor.companion_command_as(
                CompanionCommand::SetEnabled(false),
                CompanionAsker::OutsideAi,
                None,
                1.0,
                false
            ),
            Ok(false)
        );
        assert!(
            editor.project.companion.enabled,
            "nothing happens before a yes"
        );
        let question = editor.bus.companion_ask.as_ref().unwrap().question();
        assert!(question.contains("turn the companion off"), "{question}");
        {
            let ed = &mut editor;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(460.0, 520.0))
                .build_ui(move |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| talk_section(ui, ed));
                });
            h.run();
            assert!(h.query_by_label(question.as_str()).is_some());
            h.get_by_label(ASK_YES_BUTTON).click();
            h.run();
        }
        assert!(!editor.project.companion.enabled, "the yes turned it off");
        assert!(editor.bus.companion_ask.is_none());
    }

    #[test]
    fn kittest_tonight_list_shows_ticks_and_undoes_checked_entries() {
        use lumap_core::command::{Actor, Command, CommandEnvelope};
        use lumap_core::companion::ambient::PieceWhat;
        use lumap_core::companion::rights::CompanionAsker;

        let mut editor = Editor::new(demo_project(), None);
        editor.apply_companion_command(CompanionCommand::SetEnabled(true));
        editor
            .set_surface_nicknames("logo", &["the shelf".into()])
            .unwrap();
        editor.bus.clock_override_local_secs = Some(1_797_628_440);
        editor
            .dispatch(
                CommandEnvelope::new(
                    Actor::Companion(CompanionAsker::Phone),
                    Command::AmbientAddPiece {
                        what: PieceWhat {
                            illusion: Some("globe".into()),
                            ..PieceWhat::default()
                        },
                        place: "the shelf".into(),
                        zone: None,
                    },
                ),
                1.0,
            )
            .unwrap();
        editor.edit_named("Owner surface edit", |p| p.surfaces[0].opacity = 0.4);

        let expected_line = editor.tonight_entries_newest_first()[0].in_words();
        assert!(
            expected_line.contains("21:14, asked from a phone"),
            "{expected_line}"
        );

        {
            let ed = &mut editor;
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(460.0, 520.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| talk_section(ui, ed));
                });
            h.run();

            assert!(h.query_by_label("What it did tonight").is_some());
            assert!(h.query_by_label(expected_line.as_str()).is_some());
            h.get_by_label("Undo what it did tonight (1)").click();
            h.run();
        }
        assert!(editor.project.ambient.piece("globe").is_none());
        assert!((editor.project.surfaces[0].opacity - 0.4).abs() < 1e-6);
    }
}
