//! Step 4, Show: Automations (`When -> Then` IFTTT rules) connecting notifications,
//! camera zones, controller buttons, and cues to controller vibration, lightbar flashes,
//! projector wall toasts, cues, and ambient scenes.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::rules_actions::{
    default_trigger_for_index, edit_actions, recent_activity, trigger_kind_index, webhook_guide,
};
use super::rules_pickers::{
    cue_picker, format_relative_fired, gesture_picker, song_picker, weekday_picker, zone_picker,
    RulePickContext,
};
use eframe::egui::{self, RichText, Stroke};
use lumap_core::project::DAY_PARTS;
use lumap_core::rules::{Notification, Rule, RuleAction, RuleCondition, RuleTrigger};
use std::time::Duration;

const PAD_BUTTONS: &[(&str, &str)] = &[
    ("Cross / A", "south"),
    ("Circle / B", "east"),
    ("Square / X", "west"),
    ("Triangle / Y", "north"),
    ("L1 / LB", "l1"),
    ("R1 / RB", "r1"),
    ("Options / Start", "options"),
    ("Share / Back", "share"),
];

/// Status pill shown in the `Automations (IFTTT)` card header.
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

/// Body of the `Automations (IFTTT)` card inside Step 4 (Show).
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    ui.label(
        RichText::new(
            "When a notification, button, camera zone, or cue happens: vibrate the controller, flash its lightbar, or trigger a scene.",
        )
        .weak()
        .small(),
    );
    ui.add_space(4.0);

    // Quick-test notification bar so anyone can feel controller vibration & LED flash in one click.
    test_notification_bar(ui, editor);
    ui.add_space(4.0);
    starter_recipes_bar(ui, editor);

    ui.add_space(6.0);
    if editor.project.rules.is_empty() {
        crate::theme::empty_state(
            ui,
            "No automations yet",
            "Click + Notify -> Rumble above to make incoming notifications vibrate and flash your controller.",
        );
    } else {
        rules_list(ui, editor);
    }

    ui.add_space(4.0);
    webhook_guide(ui, editor, state, actions);
    recent_activity(ui, editor);
}

fn starter_recipes_bar(ui: &mut egui::Ui, editor: &mut Editor) {
    let presets = |ui: &mut egui::Ui, editor: &mut Editor| {
        ui.horizontal_wrapped(|ui| {
            for (btn_label, preset_id) in [
                ("+ Sunset -> Evening", "sunset_evening"),
                ("+ Messages -> Hallway", "messages_hallway"),
                ("+ Battery -> Status", "battery_low_status"),
                ("+ Empty -> Blackout", "nobody_home_blackout"),
                ("+ Fri 9pm -> Mix", "friday_night_mix"),
                ("+ Notify -> Rumble", "notification_rumble"),
                ("+ Urgent Alert", "urgent_alert"),
                ("+ Doorbell", "doorbell"),
                ("+ Evening Lamp", "evening_lamp"),
            ] {
                if ui.small_button(btn_label).clicked() {
                    if let Some(preset) = Rule::preset(preset_id) {
                        editor.add_rule(preset);
                    }
                }
            }
        });
    };
    if editor.project.rules.is_empty() {
        presets(ui, editor);
        if ui.small_button("+ Blank rule").clicked() {
            editor.add_rule(Rule {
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
            });
        }
    } else {
        ui.horizontal(|ui| {
            if ui.small_button("+ Blank rule").clicked() {
                editor.add_rule(Rule {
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
                });
            }
        });
        egui::CollapsingHeader::new("Starter recipes")
            .id_salt("lumap-rules-starter-recipes")
            .default_open(false)
            .show(ui, |ui| presets(ui, editor));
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

#[allow(clippy::too_many_lines)]
fn rules_list(ui: &mut egui::Ui, editor: &mut Editor) {
    let pick_ctx = RulePickContext::from_project(&editor.project);
    let rules = editor.project.rules.clone();
    let now = std::time::Instant::now();
    let uptime_now = editor.sources.time();
    let mut toggle: Option<(String, bool)> = None;
    let mut remove: Option<String> = None;
    let mut test_id: Option<String> = None;
    let mut replace: Option<Rule> = None;

    for rule in rules {
        let just_fired = editor
            .rules
            .last_fired_ui
            .get(&rule.id)
            .is_some_and(|at| now.saturating_duration_since(*at) < Duration::from_millis(1600));
        if just_fired {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        egui::Frame::new()
            .fill(crate::theme::RAISED)
            .stroke(Stroke::new(
                1.0,
                if just_fired {
                    crate::theme::SIGNAL
                } else {
                    crate::theme::LINE
                },
            ))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let dot_color = if just_fired {
                        crate::theme::SIGNAL
                    } else if rule.enabled {
                        crate::theme::SIGNAL.linear_multiply(0.75)
                    } else {
                        crate::theme::MUTED
                    };
                    let (sw, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(sw.center(), 4.0, dot_color);

                    let mut enabled = rule.enabled;
                    if ui.checkbox(&mut enabled, &rule.name).changed() {
                        toggle = Some((rule.id.clone(), enabled));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.push_id(&rule.id, |ui| {
                            let del_btn = ui.small_button("Delete");
                            let del_label = format!("Delete rule {}", rule.id);
                            del_btn.widget_info(move || {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    del_label.clone(),
                                )
                            });
                            if del_btn.clicked() {
                                remove = Some(rule.id.clone());
                            }
                            if ui.small_button("Try it").clicked() {
                                test_id = Some(rule.id.clone());
                            }
                        });
                    });
                });

                let actions_summary: Vec<String> =
                    rule.actions.iter().map(RuleAction::summary).collect();
                let then_str = if actions_summary.is_empty() {
                    "No actions".to_string()
                } else {
                    actions_summary.join(" + ")
                };
                let if_str = if rule.conditions.is_empty() {
                    String::new()
                } else {
                    let parts: Vec<String> =
                        rule.conditions.iter().map(RuleCondition::summary).collect();
                    format!("  IF {}  ", parts.join(" & "))
                };
                let fired_str = format_relative_fired(
                    now,
                    editor.rules.last_fired_ui.get(&rule.id).copied(),
                    uptime_now,
                    editor.rules.engine.last_fired(&rule.id),
                );
                ui.label(
                    RichText::new(format!(
                        "WHEN {}  {if_str}->  THEN {then_str} ({fired_str})",
                        rule.trigger.summary()
                    ))
                    .weak()
                    .small(),
                );

                egui::CollapsingHeader::new(format!("Edit {}", rule.name))
                    .id_salt(("edit-rule", &rule.id))
                    .default_open(false)
                    .show(ui, |ui| {
                        let mut edited = rule.clone();
                        if edit_rule_body(ui, &mut edited, &pick_ctx) {
                            replace = Some(edited);
                        }
                    });
            });
        ui.add_space(4.0);
    }

    if let Some((id, en)) = toggle {
        editor.set_rule_enabled(&id, en);
    }
    if let Some(id) = test_id {
        let now_s = editor.sources.time();
        editor.test_rule(&id, now_s);
    }
    if let Some(edited) = replace {
        let target = edited.id.clone();
        if editor.show_mode {
            if let Some(slot) = editor.project.rules.iter_mut().find(|r| r.id == target) {
                *slot = edited;
                editor.dirty = true;
            }
        } else {
            editor.edit(move |p| {
                if let Some(slot) = p.rules.iter_mut().find(|r| r.id == target) {
                    *slot = edited;
                }
            });
        }
    }
    if let Some(id) = remove {
        editor.remove_rule(&id);
    }
}

fn edit_rule_body(ui: &mut egui::Ui, rule: &mut Rule, ctx: &RulePickContext) -> bool {
    let before = rule.clone();
    ui.push_id(&rule.id, |ui| {
        ui.horizontal(|ui| {
            let lbl = ui.label("Rule name");
            let w = (ui.available_width() - 8.0).clamp(90.0, 180.0);
            ui.add(egui::TextEdit::singleline(&mut rule.name).desired_width(w))
                .labelled_by(lbl.id);
        });

        edit_trigger(ui, &rule.id, &mut rule.trigger, ctx);
        edit_conditions(
            ui,
            &rule.id,
            &mut rule.run_during_show,
            &mut rule.conditions,
        );
        edit_actions(ui, &rule.id, &mut rule.actions, ctx);

        ui.horizontal(|ui| {
            let lbl = ui.label("Cooldown");
            ui.add(
                egui::DragValue::new(&mut rule.cooldown_seconds)
                    .range(0.0..=3600.0)
                    .speed(0.1)
                    .suffix(" s"),
            )
            .labelled_by(lbl.id);
        });
    });

    *rule != before
}

fn edit_trigger(
    ui: &mut egui::Ui,
    rule_id: &str,
    trigger: &mut RuleTrigger,
    ctx: &RulePickContext,
) {
    ui.horizontal_wrapped(|ui| {
        let mut trig_kind = trigger_kind_index(trigger);
        egui::ComboBox::from_id_salt(("rule-trig-kind", rule_id))
            .selected_text(trigger.kind_label())
            .show_ui(ui, |ui| {
                for (i, label) in [
                    (0, "Notification"),
                    (1, "Cue GO"),
                    (2, "Ambient changes"),
                    (3, "Camera zone"),
                    (4, "Hand gesture"),
                    (5, "Controller button"),
                    (6, "Time of day"),
                    (7, "Sun event"),
                    (8, "Schedule"),
                    (9, "Battery low"),
                    (10, "Wi-Fi lost"),
                    (11, "Room empty"),
                    (12, "Music changes"),
                    (13, "Projector moved"),
                ] {
                    ui.selectable_value(&mut trig_kind, i, label);
                }
            });
        if trig_kind != trigger_kind_index(trigger) {
            *trigger = default_trigger_for_index(trig_kind, ctx);
        }
        edit_trigger_params(ui, rule_id, trigger, ctx);
    });
}

fn edit_trigger_params(
    ui: &mut egui::Ui,
    rule_id: &str,
    trigger: &mut RuleTrigger,
    ctx: &RulePickContext,
) {
    match trigger {
        RuleTrigger::Notification { topic } => {
            let lbl = ui.label("Topic");
            ui.add(egui::TextEdit::singleline(topic).desired_width(95.0))
                .labelled_by(lbl.id)
                .on_hover_text("* matches every notification");
        }
        RuleTrigger::CueGo { cue } => {
            cue_picker(ui, ("rule-trig-cue", rule_id), cue, ctx, "Any cue GO");
        }
        RuleTrigger::AmbientChanged { on } => {
            ui.checkbox(on, "When turning on");
        }
        RuleTrigger::CameraZone { zone } => {
            zone_picker(ui, rule_id, zone, ctx);
        }
        RuleTrigger::HandGesture { gesture } => {
            gesture_picker(ui, rule_id, gesture);
        }
        RuleTrigger::GamepadButton { button } => {
            let cur_label = PAD_BUTTONS
                .iter()
                .find(|(_, k)| k.eq_ignore_ascii_case(button))
                .map_or(button.as_str(), |(l, _)| *l);
            egui::ComboBox::from_id_salt(("rule-pad-btn", rule_id))
                .selected_text(cur_label)
                .show_ui(ui, |ui| {
                    for &(lbl, key) in PAD_BUTTONS {
                        if ui.selectable_label(button == key, lbl).clicked() {
                            *button = key.to_string();
                        }
                    }
                });
        }
        RuleTrigger::DayPart { part } => {
            egui::ComboBox::from_id_salt(("rule-day-part", rule_id))
                .selected_text(part.as_str())
                .show_ui(ui, |ui| {
                    for dp in DAY_PARTS {
                        if ui.selectable_label(*part == dp.name, dp.name).clicked() {
                            *part = dp.name.to_string();
                        }
                    }
                });
        }
        RuleTrigger::SunEvent { event } => {
            egui::ComboBox::from_id_salt(("rule-sun-event", rule_id))
                .selected_text(event.as_str())
                .show_ui(ui, |ui| {
                    for ev in ["sunset", "sunrise"] {
                        if ui.selectable_label(event == ev, ev).clicked() {
                            *event = ev.to_string();
                        }
                    }
                });
        }
        RuleTrigger::Schedule {
            weekday,
            hour,
            minute,
        } => {
            weekday_picker(ui, rule_id, weekday);
            ui.add(egui::DragValue::new(hour).range(0..=23).suffix(" h"))
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Hour"));
            ui.add(egui::DragValue::new(minute).range(0..=59).suffix(" m"))
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Minute"));
        }
        RuleTrigger::BatteryLow { threshold_pct } => {
            ui.add(
                egui::DragValue::new(threshold_pct)
                    .range(1..=100)
                    .suffix(" %"),
            )
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Battery threshold")
            });
        }
        RuleTrigger::RoomEmpty { minutes } => {
            ui.add(egui::DragValue::new(minutes).range(1..=720).suffix(" min"))
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Empty minutes")
                });
        }
        RuleTrigger::MusicChanged { song, .. } => {
            song_picker(ui, rule_id, song, ctx);
        }
        RuleTrigger::WifiLost | RuleTrigger::ProjectorMoved => {}
    }
}

fn edit_conditions(
    ui: &mut egui::Ui,
    rule_id: &str,
    run_during_show: &mut bool,
    conditions: &mut Vec<RuleCondition>,
) {
    ui.checkbox(
        run_during_show,
        "Run during show (rules pause while a show plays unless checked)",
    );
    let mut del_cond: Option<usize> = None;
    for (i, cond) in conditions.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("IF").small().weak());
            match cond {
                RuleCondition::TimeBetween {
                    start_hour,
                    end_hour,
                } => {
                    ui.add(egui::DragValue::new(start_hour).range(0..=23).suffix(":00"))
                        .widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Start hour")
                        });
                    ui.label("to");
                    ui.add(egui::DragValue::new(end_hour).range(0..=23).suffix(":00"))
                        .widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "End hour")
                        });
                }
                RuleCondition::AmbientIs { on } => {
                    ui.checkbox(on, "Ambient is on");
                }
                RuleCondition::ShowRunning { running } => {
                    ui.checkbox(running, "Show is running");
                }
            }
            ui.push_id(("cond-del", rule_id, i), |ui| {
                if ui.small_button("x").clicked() {
                    del_cond = Some(i);
                }
            });
        });
    }
    if let Some(i) = del_cond {
        conditions.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("+ If between hours").clicked() {
            conditions.push(RuleCondition::TimeBetween {
                start_hour: 18,
                end_hour: 23,
            });
        }
        if ui.small_button("+ If ambient").clicked() {
            conditions.push(RuleCondition::AmbientIs { on: true });
        }
        if ui.small_button("+ If show running").clicked() {
            conditions.push(RuleCondition::ShowRunning { running: true });
        }
    });
}
