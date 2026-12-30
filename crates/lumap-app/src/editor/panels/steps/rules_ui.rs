//! Automations: plain-sentence starter cards (at most four, matched to what this room can do
//! right now) with *Try it* (10 seconds, then put back cleanly) and *Keep it* (explains what
//! will happen and when next), plus kept rule cards whose `WHEN` / `AND IF` / `THEN DO` editor
//! sits behind *Change*.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::rules_actions::{recent_activity, webhook_guide_body};
use super::rules_lanes::edit_rule_body;
use super::rules_pickers::RulePickContext;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::rules::remap::RuleTargets;
use lumap_core::rules::suggest::{
    suggest_for_room, SuggestionCard, Suggestions, END_QUESTION, MAX_FEATURED_CARDS,
};
use lumap_core::rules::{trace, Notification, Rule, RuleAction, RuleCondition, RuleTrigger};
use lumap_session::state::rule_tries::NOT_IN_A_SHOW;
use std::time::{Duration, Instant};

/// Cooldown chips: `(label, seconds)`.
const COOLDOWNS: &[(&str, f64)] = &[
    ("0.5 s", 0.5),
    ("1.5 s", 1.5),
    ("5 s", 5.0),
    ("1 min", 60.0),
    ("5 min", 300.0),
];

/// Status pill shown in the `Automations` card header.
#[must_use]
pub fn pill(editor: &Editor) -> (String, bool) {
    let active = editor.project.rules.iter().filter(|r| r.enabled).count();
    if active > 0 {
        (format!("{active} active"), true)
    } else if !editor.project.rules.is_empty() {
        ("Muted".into(), false)
    } else {
        ("Off".into(), false)
    }
}

/// Body of the `Automations` card.
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    editor.tick_rule_tries(Instant::now());
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(
                "Pick a sentence to try it for 10 seconds, then keep the ones you want for this room.",
            )
            .weak()
            .small(),
        );
        super::super::dialogs::help_topics::card_help_button(
            ui,
            "?",
            super::super::dialogs::help_topics::CardHelp::Automations,
            editor.show_mode,
            !editor.open_outputs.is_empty(),
        );
    });
    ui.add_space(4.0);

    let kept_key = ui.scope_id().with("lumap-rules-kept-note");
    if let Some(note) = ui.data(|d| d.get_temp::<String>(kept_key)) {
        crate::theme::notice(ui, &note, crate::theme::SIGNAL);
        ui.add_space(4.0);
    }

    let caps = editor.room_capabilities();
    let suggestions = suggest_for_room(&editor.project, &caps);
    let targets = RuleTargets::of(&editor.project);

    if editor.project.rules.is_empty() {
        if let Some(kept_note) = suggestions_section(ui, editor, &suggestions, &targets) {
            ui.data_mut(|d| d.insert_temp(kept_key, kept_note));
        }
    } else {
        rules_list(ui, editor);
        ui.add_space(4.0);
        egui::CollapsingHeader::new("Add an automation")
            .id_salt("lumap-rules-add-more")
            .default_open(false)
            .show(ui, |ui| {
                if let Some(kept_note) = suggestions_section(ui, editor, &suggestions, &targets) {
                    ui.data_mut(|d| d.insert_temp(kept_key, kept_note));
                }
            });
    }

    ui.add_space(4.0);
    egui::CollapsingHeader::new("Connect other things")
        .id_salt("lumap-rules-connect-other")
        .default_open(false)
        .show(ui, |ui| {
            test_notification_bar(ui, editor);
            ui.add_space(4.0);
            webhook_guide_body(ui, editor, state, actions);
        });
    recent_activity(ui, editor);
}

fn blank_rule() -> Rule {
    Rule {
        id: "custom".into(),
        name: "Custom rule".into(),
        enabled: true,
        trigger: RuleTrigger::Notification {
            topic: String::new(),
        },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![RuleAction::Rumble {
            spec: "heartbeat".into(),
        }],
        cooldown_seconds: 1.5,
    }
}

fn suggestions_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    suggestions: &Suggestions,
    targets: &RuleTargets,
) -> Option<String> {
    let mut kept_note = None;
    for card_spec in suggestions.featured.iter().take(MAX_FEATURED_CARDS) {
        if let Some(note) = suggestion_card_ui(ui, editor, card_spec, targets) {
            kept_note = Some(note);
        }
        ui.add_space(4.0);
    }

    if !suggestions.more_ideas.is_empty() || !editor.project.rules.is_empty() {
        egui::CollapsingHeader::new("More ideas")
            .id_salt("lumap-rules-more-ideas")
            .default_open(false)
            .show(ui, |ui| {
                for idea in &suggestions.more_ideas {
                    if idea.is_ready() {
                        if let Some(note) = suggestion_card_ui(ui, editor, idea, targets) {
                            kept_note = Some(note);
                        }
                    } else {
                        unready_idea_row(ui, idea);
                    }
                    ui.add_space(3.0);
                }
                if ui
                    .small_button("+ Blank rule")
                    .on_hover_text("Start an empty rule to build with Change")
                    .clicked()
                {
                    editor.add_rule(blank_rule());
                }
            });
    }
    kept_note
}

#[allow(
    clippy::too_many_lines,
    reason = "renders suggestion card controls in one frame"
)]
fn suggestion_card_ui(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    card: &SuggestionCard,
    targets: &RuleTargets,
) -> Option<String> {
    let state_key = ui.make_persistent_id(("suggest-picks", &card.id));
    let (mut selected, mut selected_end): (Vec<usize>, usize) = ui
        .data(|d| d.get_temp(state_key))
        .unwrap_or_else(|| (vec![0; card.blanks.len()], 0));
    selected.resize(card.blanks.len(), 0);

    let mut kept_note = None;
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.push_id(("suggest-card", &card.id), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, seg) in card.segments.iter().enumerate() {
                        if !seg.is_empty() {
                            ui.label(RichText::new(seg));
                        }
                        if let Some(blank) = card.blanks.get(i) {
                            blank_combo(ui, &card.id, i, blank, &mut selected[i]);
                        }
                    }
                });

                if card.action_lasts(&selected) {
                    selected_end = card.normalized_end(selected_end);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(END_QUESTION).small().weak());
                        end_combo(ui, &card.id, &card.end_choices, &mut selected_end);
                    });
                }

                if card.id == lumap_core::bedside_dock::NIGHT_STANDUP_PRESET_ID {
                    ui.label(
                        RichText::new(lumap_core::bedside_dock::NIGHT_STANDUP_HONEST_NOTE)
                            .small()
                            .weak(),
                    );
                    if !editor.project.night_mode.movement_wakes_at_night {
                        ui.label(
                            RichText::new(
                                "This only fires when Movement wakes the room at night is on.",
                            )
                            .small()
                            .color(crate::theme::WARNING),
                        );
                        let mut wakes = editor.project.night_mode.movement_wakes_at_night;
                        if ui
                            .checkbox(&mut wakes, "Movement wakes the room at night")
                            .changed()
                        {
                            editor.edit_night_mode("Movement wakes the room at night", |cfg| {
                                cfg.movement_wakes_at_night = wakes;
                            });
                        }
                    }
                }

                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    let built = card.build_rule(&selected, selected_end, targets);
                    let try_key = format!("suggest:{}", card.id);
                    let now = Instant::now();
                    if let Some(left) = editor.active_try_remaining(&try_key, now) {
                        ui.ctx().request_repaint_after(Duration::from_millis(250));
                        let back = ui
                            .small_button("Put it back")
                            .on_hover_text("Put everything back right now");
                        if crate::theme::named(back, &format!("Put it back: {}", card.id)).clicked()
                        {
                            editor.put_back_rule(&try_key, now);
                        }
                        let secs = left.as_secs().max(1);
                        ui.label(
                            RichText::new(format!("Putting back in {secs} s"))
                                .small()
                                .weak(),
                        );
                    } else {
                        let try_btn = ui
                            .add_enabled(!editor.show_mode, egui::Button::new("Try it").small())
                            .on_hover_text(
                                "Runs this for real for 10 seconds, then puts everything back.",
                            )
                            .on_disabled_hover_text(NOT_IN_A_SHOW);
                        if crate::theme::named(try_btn, &format!("Try it: {}", card.id)).clicked() {
                            let now_s = editor.sources.time();
                            if let Err(why) = editor.try_preview_rule(&try_key, &built, now_s, now)
                            {
                                editor.problem(why);
                            }
                        }
                    }

                    let keep_btn = crate::theme::primary_button(ui, "Keep it")
                        .on_hover_text("Turn this automation on and save it to the room");
                    if crate::theme::named(keep_btn, &format!("Keep it: {}", card.id)).clicked() {
                        let (_, note) = editor.keep_suggested_rule(built);
                        kept_note = Some(note);
                    }
                });
            });
        });

    ui.data_mut(|d| d.insert_temp(state_key, (selected, selected_end)));
    kept_note
}

fn blank_combo(
    ui: &mut egui::Ui,
    card_id: &str,
    blank_idx: usize,
    blank: &lumap_core::rules::suggest::BlankSpec,
    pick: &mut usize,
) {
    if blank.options.is_empty() {
        return;
    }
    *pick = (*pick).min(blank.options.len() - 1);
    let shown = blank.options[*pick].label.clone();
    let acc_name = format!("{}: {card_id}", blank.accessible_label);
    let acc_val = shown.clone();
    egui::ComboBox::from_id_salt(("suggest-blank", card_id, blank_idx))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (idx, opt) in blank.options.iter().enumerate() {
                ui.selectable_value(pick, idx, opt.label.as_str());
            }
        })
        .response
        .widget_info(move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &acc_name);
            info.current_text_value = Some(acc_val.clone());
            info
        });
}

fn end_combo(
    ui: &mut egui::Ui,
    card_id: &str,
    choices: &[lumap_core::rules::suggest::EndChoice],
    pick: &mut usize,
) {
    if choices.is_empty() {
        return;
    }
    *pick = (*pick).min(choices.len() - 1);
    let shown = choices[*pick].label.clone();
    let acc_name = format!("{END_QUESTION}: {card_id}");
    let acc_val = shown.clone();
    egui::ComboBox::from_id_salt(("suggest-end", card_id))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (idx, ch) in choices.iter().enumerate() {
                ui.selectable_value(pick, idx, ch.label.as_str());
            }
        })
        .response
        .widget_info(move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &acc_name);
            info.current_text_value = Some(acc_val.clone());
            info
        });
}

fn unready_idea_row(ui: &mut egui::Ui, idea: &SuggestionCard) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let defaults = vec![0; idea.blanks.len()];
            ui.label(RichText::new(idea.sentence(&defaults)).small());
            if let Some(reason) = idea.missing_reason() {
                ui.label(RichText::new(reason).small().color(crate::theme::WARNING));
            }
        });
}

fn test_notification_bar(ui: &mut egui::Ui, editor: &mut Editor) {
    let key = ui.scope_id().with("lumap-ifttt-test");
    let (mut alert_kind, mut title): (String, String) = ui
        .data(|d| d.get_temp(key))
        .unwrap_or_else(|| ("alert".to_string(), "Doorbell".to_string()));
    ui.horizontal_wrapped(|ui| {
        let t_lbl = ui.label("Alert name");
        ui.add(egui::TextEdit::singleline(&mut alert_kind).desired_width(68.0))
            .labelled_by(t_lbl.id);
        let m_lbl = ui.label("Message");
        ui.add(egui::TextEdit::singleline(&mut title).desired_width(105.0))
            .labelled_by(m_lbl.id);
        if crate::theme::primary_button(ui, "Send test alert (for real)")
            .on_hover_text("Sends a real alert through your enabled automations right now")
            .clicked()
        {
            let now_s = editor.sources.time();
            editor.dispatch_notification(Notification::new(&alert_kind, &title, ""), now_s);
        }
    });
    ui.data_mut(|d| d.insert_temp(key, (alert_kind, title)));
}

/// What a card asks the editor to do once the list is drawn.
#[derive(Default)]
struct CardOps {
    toggle: Option<(String, bool)>,
    remove: Option<String>,
    test: Option<String>,
    put_back: Option<String>,
    replace: Option<Rule>,
    menu: Option<(String, super::rule_menu::Pick)>,
    answer: bool,
}

fn rules_list(ui: &mut egui::Ui, editor: &mut Editor) {
    let pick_ctx = RulePickContext::from_project(&editor.project);
    let rules = editor.project.rules.clone();
    let mut ops = CardOps::default();
    for rule in &rules {
        rule_card(ui, editor, rule, &pick_ctx, &mut ops);
        ui.add_space(4.0);
    }
    if let Some((id, en)) = ops.toggle {
        editor.set_rule_enabled(&id, en);
    }
    if let Some(id) = ops.test {
        super::rule_menu::apply(editor, &id, super::rule_menu::Pick::Try);
    }
    if let Some(id) = ops.put_back {
        editor.put_back_rule(&id, Instant::now());
    }
    if let Some(edited) = ops.replace {
        let person = super::smart_home_calls::is_a_person(ui.ctx());
        if let Some(before) = rules.iter().find(|r| r.id == edited.id && person) {
            editor.typed_rule_calls(before, &edited);
        }
        editor.replace_rule(edited);
    }
    if ops.answer {
        editor.ask_here_now();
    }
    if let Some(id) = ops.remove {
        editor.remove_rule(&id);
    }
    if let Some((id, pick)) = ops.menu {
        super::rule_menu::apply(editor, &id, pick);
    }
}

fn rule_card(
    ui: &mut egui::Ui,
    editor: &Editor,
    rule: &Rule,
    pick_ctx: &RulePickContext,
    ops: &mut CardOps,
) {
    let now = Instant::now();
    let just_fired = editor
        .rules
        .last_fired_ui
        .get(&rule.id)
        .is_some_and(|at| now.saturating_duration_since(*at) < Duration::from_millis(1600));
    if just_fired {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
    let edge = if just_fired {
        crate::theme::SIGNAL
    } else {
        crate::theme::LINE
    };
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.push_id(&rule.id, |ui| {
                card_header(ui, editor, rule, just_fired, ops);
                sentence_lanes(ui, rule);
                ops.answer |= super::smart_home_calls::rule_notice(ui, editor, rule);
                trace_line(ui, editor, rule, ops);
                cooldown_chips(ui, rule, ops);

                let change_id = ui.make_persistent_id(("edit-rule", &rule.id));
                let mut cs = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    change_id,
                    false,
                );
                ui.horizontal(|ui| {
                    let btn = ui.selectable_label(cs.is_open(), "Change");
                    if crate::theme::named(btn, &format!("Change: {}", rule.name)).clicked() {
                        cs.toggle(ui);
                    }
                });
                cs.show_body_unindented(ui, |ui| {
                    let mut edited = rule.clone();
                    let ctx = editor.rule_context();
                    if edit_rule_body(ui, &mut edited, pick_ctx, &ctx) {
                        ops.replace = Some(edited);
                    }
                });
            });
        });
}

fn card_header(
    ui: &mut egui::Ui,
    editor: &Editor,
    rule: &Rule,
    just_fired: bool,
    ops: &mut CardOps,
) {
    ui.horizontal(|ui| {
        let dot = if just_fired {
            crate::theme::SIGNAL
        } else if rule.enabled {
            crate::theme::SIGNAL.linear_multiply(0.75)
        } else {
            crate::theme::MUTED
        };
        let (sw, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(sw.center(), 4.0, dot);
        let mut enabled = rule.enabled;
        let name = ui.checkbox(&mut enabled, &rule.name);
        if name.changed() {
            ops.toggle = Some((rule.id.clone(), enabled));
        }
        if let Some(pick) = super::rule_menu::attach(&name, editor, rule) {
            ops.menu = Some((rule.id.clone(), pick));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let del_btn = ui.small_button("Delete");
            let del_label = format!("Delete rule {}", rule.id);
            del_btn.widget_info(move || {
                egui::WidgetInfo::labeled(egui::Role::Button, true, del_label.clone())
            });
            if del_btn.clicked() {
                ops.remove = Some(rule.id.clone());
            }
            try_button(ui, editor, rule, ops);
        });
    });
}

/// *Try it*, and for ten seconds after it *Put it back* in the same place.
fn try_button(ui: &mut egui::Ui, editor: &Editor, rule: &Rule, ops: &mut CardOps) {
    let now = Instant::now();
    if let Some(left) = editor.active_try_remaining(&rule.id, now) {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        let secs = left.as_secs().max(1);
        let back = ui.small_button("Put it back").on_hover_text(format!(
            "Putting everything back in {secs} s (click to put back now)"
        ));
        if crate::theme::named(back, &format!("Put it back: {}", rule.name)).clicked() {
            ops.put_back = Some(rule.id.clone());
        }
        return;
    }
    let does: Vec<String> = rule.actions.iter().map(RuleAction::summary).collect();
    let r = ui
        .add_enabled(!editor.show_mode, egui::Button::new("Try it").small())
        .on_hover_text(format!(
            "Runs this for real for 10 seconds, then puts everything back: {}",
            does.join(", ")
        ))
        .on_disabled_hover_text(NOT_IN_A_SHOW);
    if crate::theme::named(r, &format!("Try it: {}", rule.name)).clicked() {
        ops.test = Some(rule.id.clone());
    }
}

/// The rule as one sentence in three lanes: `WHEN ...`, `AND IF ...`, `THEN DO ...`.
fn sentence_lanes(ui: &mut egui::Ui, rule: &Rule) {
    let conditions: Vec<String> = rule.conditions.iter().map(RuleCondition::summary).collect();
    let mut guard = if rule.run_during_show {
        Vec::new()
    } else {
        vec!["no show running".to_string()]
    };
    guard.extend(conditions);
    let if_text = if guard.is_empty() {
        "always".to_string()
    } else {
        guard.join(" and ")
    };
    let then_text = if rule.actions.is_empty() {
        "nothing yet".to_string()
    } else {
        rule.actions
            .iter()
            .map(RuleAction::summary)
            .collect::<Vec<_>>()
            .join(", then ")
    };
    ui.horizontal_wrapped(|ui| {
        lane(ui, "WHEN", &rule.trigger.summary());
        lane(ui, "AND IF", &if_text);
        lane(ui, "THEN DO", &then_text);
    });
}

fn lane(ui: &mut egui::Ui, word: &str, text: &str) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(word)
                        .small()
                        .strong()
                        .color(crate::theme::SIGNAL),
                );
                ui.label(RichText::new(text).small());
            });
        });
}

/// The Live Trace: what the rule did the last time its trigger came, and why. It carries the
/// rule's right-click menu too.
fn trace_line(ui: &mut egui::Ui, editor: &Editor, rule: &Rule, ops: &mut CardOps) {
    let last = editor.rules.engine.trace(&rule.id);
    let line = trace::line(last, editor.sources.time());
    let fired = last.is_some_and(|t| t.outcome.fired());
    let blocked = last.is_some_and(|t| {
        matches!(
            &t.outcome,
            trace::Outcome::Blocked(_) | trace::Outcome::PausedForShow | trace::Outcome::NoActions
        )
    });
    let text = RichText::new(format!("Live trace: {line}")).small();
    let r = ui.add(
        egui::Label::new(if fired {
            text.color(crate::theme::SIGNAL)
        } else if blocked {
            text.color(crate::theme::WARNING)
        } else {
            text.weak()
        })
        .sense(egui::Sense::click()),
    );
    if let Some(pick) = super::rule_menu::attach(&r, editor, rule) {
        ops.menu = Some((rule.id.clone(), pick));
    }
    let remedy = match last.map(|trace| &trace.outcome) {
        Some(trace::Outcome::Blocked(_)) => "Review AND IF in Change before retrying.",
        Some(trace::Outcome::PausedForShow) => {
            "Wait for the show to end, or allow the rule during a show in AND IF."
        }
        Some(trace::Outcome::NoActions) => "Open Change and add an action in THEN DO.",
        _ => return,
    };
    ui.label(RichText::new(remedy).weak().small());
}

fn cooldown_chips(ui: &mut egui::Ui, rule: &Rule, ops: &mut CardOps) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Cooldown").small().weak());
        for &(label, seconds) in COOLDOWNS {
            let on = (rule.cooldown_seconds - seconds).abs() < 1e-6;
            let chip = ui
                .selectable_label(on, RichText::new(label).small())
                .on_hover_text(format!("Fires at most once every {label}"));
            let name = format!("Cooldown {label} for {}", rule.id);
            chip.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            if chip.clicked() && !on {
                let mut edited = rule.clone();
                edited.cooldown_seconds = seconds;
                ops.replace = Some(edited);
            }
        }
    });
}
