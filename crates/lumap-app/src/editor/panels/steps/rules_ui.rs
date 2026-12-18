//! Automations: `WHEN -> AND IF -> THEN DO` rules as self-explaining recipe cards, beside the
//! Ambient studio. Each card reads as one sentence in three lanes, says on one line what the
//! rule did last and why (the Live Trace), offers its cooldown as chips, and opens into the
//! three lane editors. New rules start from categorized blueprints fitted to this show.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::rules_actions::{recent_activity, webhook_guide};
use super::rules_lanes::edit_rule_body;
use super::rules_pickers::RulePickContext;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::rules::{trace, Notification, Rule, RuleAction, RuleCondition, RuleTrigger};
use std::time::Duration;

/// Blueprint categories: a heading and its recipes as `(button label, preset id)`.
pub const BLUEPRINTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Time and sun",
        &[
            ("+ Sunset -> Evening", "sunset_evening"),
            ("+ Evening Lamp", "evening_lamp"),
            ("+ Fri 9pm -> Mix", "friday_night_mix"),
        ],
    ),
    (
        "Room and presence",
        &[
            ("+ Empty -> Blackout", "nobody_home_blackout"),
            ("+ Someone comes in", "welcome_back"),
            ("+ Zone -> Cue", "zone_cue"),
        ],
    ),
    (
        "Notifications",
        &[
            ("+ Notify -> Rumble", "notification_rumble"),
            ("+ Urgent Alert", "urgent_alert"),
            ("+ Doorbell", "doorbell"),
            ("+ Messages -> Hallway", "messages_hallway"),
        ],
    ),
    (
        "Devices and controller",
        &[
            ("+ Battery -> Status", "battery_low_status"),
            ("+ Wi-Fi lost -> Notice", "wifi_lost_toast"),
            ("+ Triangle -> Ambient", "pad_ambient"),
        ],
    ),
];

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
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(
                "WHEN something happens (a notification, the sun, the clock, the room, the music), \
                 AND IF the room allows it, THEN DO something on the wall, the controller or the show.",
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

    // Quick-test notification bar so anyone can feel controller vibration & LED flash in one click.
    test_notification_bar(ui, editor);
    ui.add_space(4.0);
    blueprints_bar(ui, editor);

    ui.add_space(6.0);
    if editor.project.rules.is_empty() {
        crate::theme::empty_state(
            ui,
            "No automations yet",
            "Pick a blueprint above: it is fitted to this show's surfaces, cues and zones.",
        );
    } else {
        rules_list(ui, editor);
    }

    ui.add_space(4.0);
    webhook_guide(ui, editor, state, actions);
    recent_activity(ui, editor);
}

fn blank_rule() -> Rule {
    Rule {
        id: "custom".into(),
        name: "Custom rule".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![RuleAction::Rumble {
            spec: "heartbeat".into(),
        }],
        cooldown_seconds: 1.5,
    }
}

fn blueprints_bar(ui: &mut egui::Ui, editor: &mut Editor) {
    let blueprints = |ui: &mut egui::Ui, editor: &mut Editor| {
        for (heading, recipes) in BLUEPRINTS {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(*heading).small().strong());
                for (label, preset) in *recipes {
                    if ui
                        .small_button(*label)
                        .on_hover_text("Adds this recipe, fitted to this show")
                        .clicked()
                    {
                        editor.add_starter_rule(preset);
                    }
                }
            });
        }
    };
    if editor.project.rules.is_empty() {
        blueprints(ui, editor);
        if ui.small_button("+ Blank rule").clicked() {
            editor.add_rule(blank_rule());
        }
    } else {
        ui.horizontal(|ui| {
            if ui.small_button("+ Blank rule").clicked() {
                editor.add_rule(blank_rule());
            }
        });
        egui::CollapsingHeader::new("Starter recipes")
            .id_salt("lumap-rules-starter-recipes")
            .default_open(false)
            .show(ui, |ui| blueprints(ui, editor));
    }
}

fn test_notification_bar(ui: &mut egui::Ui, editor: &mut Editor) {
    let key = ui.scope_id().with("lumap-ifttt-test");
    let (mut topic, mut title): (String, String) = ui
        .data(|d| d.get_temp(key))
        .unwrap_or_else(|| ("alert".to_string(), "Doorbell".to_string()));
    ui.horizontal_wrapped(|ui| {
        let t_lbl = ui.label("Test topic");
        ui.add(egui::TextEdit::singleline(&mut topic).desired_width(68.0))
            .labelled_by(t_lbl.id);
        let m_lbl = ui.label("Test message");
        ui.add(egui::TextEdit::singleline(&mut title).desired_width(105.0))
            .labelled_by(m_lbl.id);
        if crate::theme::primary_button(ui, "Send test notification")
            .on_hover_text(
                "Dispatches a real notification through your enabled IFTTT rules right now",
            )
            .clicked()
        {
            let now_s = editor.sources.time();
            editor.dispatch_notification(Notification::new(&topic, &title, ""), now_s);
        }
    });
    ui.data_mut(|d| d.insert_temp(key, (topic, title)));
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
        editor.put_back_rule(&id, std::time::Instant::now());
    }
    if let Some(edited) = ops.replace {
        editor.replace_rule(edited);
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
    let now = std::time::Instant::now();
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
                trace_line(ui, editor, rule, ops);
                cooldown_chips(ui, rule, ops);
                egui::CollapsingHeader::new(format!("Edit {}", rule.name))
                    .id_salt(("edit-rule", &rule.id))
                    .default_open(false)
                    .show(ui, |ui| {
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

/// *Try it*, and for a few seconds after it *Put it back* in the same place.
fn try_button(ui: &mut egui::Ui, editor: &Editor, rule: &Rule, ops: &mut CardOps) {
    use lumap_session::state::rule_tries::NOT_IN_A_SHOW;
    if editor.can_put_back(&rule.id, std::time::Instant::now()) {
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        let back = ui
            .small_button("Put it back")
            .on_hover_text("The room as it was before you tried this");
        if crate::theme::named(back, &format!("Put it back: {}", rule.name)).clicked() {
            ops.put_back = Some(rule.id.clone());
        }
        return;
    }
    let does: Vec<String> = rule.actions.iter().map(RuleAction::summary).collect();
    let r = ui
        .add_enabled(!editor.show_mode, egui::Button::new("Try it").small())
        .on_hover_text(format!("Does this now, for real: {}", does.join(", ")))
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
        Some(trace::Outcome::Blocked(_)) => "Review AND IF in the rule editor before retrying.",
        Some(trace::Outcome::PausedForShow) => {
            "Wait for the show to end, or allow the rule during a show in AND IF."
        }
        Some(trace::Outcome::NoActions) => "Open the rule editor and add an action in THEN DO.",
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
