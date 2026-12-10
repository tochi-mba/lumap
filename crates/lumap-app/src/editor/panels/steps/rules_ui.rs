//! Step 4, Show: Automations (`When -> Then` IFTTT rules) connecting notifications,
//! camera zones, controller buttons, and cues to controller vibration, lightbar flashes,
//! projector wall toasts, cues, and ambient scenes.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::haptics::LampMode;
use lumap_core::params::ParamValue;
use lumap_core::project::DAY_PARTS;
use lumap_core::rules::{Notification, Rule, RuleAction, RuleCondition, RuleTrigger};
use std::time::Duration;

const RUMBLE_CHOICES: &[(&str, &str)] = &[
    ("Heartbeat", "heartbeat"),
    ("Doorbell / Double", "door"),
    ("Loud Buzz (12 Hz)", "1.0,1.0,900,12"),
    ("Portal Shimmer", "portal"),
    ("Brick Impact", "brick"),
    ("Gentle Tap", "tap"),
    ("Full Max", "max"),
];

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
#[allow(clippy::too_many_lines)]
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

    // One-click starter recipes.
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

    ui.add_space(6.0);
    if editor.project.rules.is_empty() {
        crate::theme::empty_state(
            ui,
            "No IFTTT rules yet",
            "Click + Notify -> Rumble above to make incoming notifications vibrate and flash your controller.",
        );
    } else {
        rules_list(ui, editor);
    }

    ui.add_space(4.0);
    webhook_guide(ui, editor, state, actions);
    recent_activity(ui, editor);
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

fn rules_list(ui: &mut egui::Ui, editor: &mut Editor) {
    let rules = editor.project.rules.clone();
    let now = std::time::Instant::now();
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
            ui.ctx().request_repaint();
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
                        crate::theme::LIVE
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
                            if ui
                                .small_button(format!("Delete rule {}", rule.id))
                                .clicked()
                            {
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
                let fired_str = editor.rules.engine.last_fired(&rule.id).map_or_else(
                    || "never fired".to_string(),
                    |t| format!("last fired at {t:.1}s"),
                );
                ui.label(
                    RichText::new(format!(
                        "WHEN {}  {if_str}->  THEN {then_str} ({fired_str})",
                        rule.trigger.summary()
                    ))
                    .weak()
                    .small(),
                );

                egui::CollapsingHeader::new(format!("Edit {}", rule.id))
                    .default_open(false)
                    .show(ui, |ui| {
                        let mut edited = rule.clone();
                        if edit_rule_body(ui, &mut edited) {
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

#[allow(clippy::too_many_lines)]
fn edit_rule_body(ui: &mut egui::Ui, rule: &mut Rule) -> bool {
    let before = rule.clone();
    ui.horizontal(|ui| {
        let lbl = ui.label(format!("Name ({})", rule.id));
        ui.add(egui::TextEdit::singleline(&mut rule.name).desired_width(180.0))
            .labelled_by(lbl.id);
    });

    // WHEN trigger editor
    ui.horizontal_wrapped(|ui| {
        let mut trig_kind = trigger_kind_index(&rule.trigger);
        egui::ComboBox::from_id_salt(("rule-trig-kind", &rule.id))
            .selected_text(rule.trigger.kind_label())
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
        if trig_kind != trigger_kind_index(&rule.trigger) {
            rule.trigger = default_trigger_for_index(trig_kind);
        }
        match &mut rule.trigger {
            RuleTrigger::Notification { topic } => {
                let lbl = ui.label(format!("Topic ({})", rule.id));
                ui.add(egui::TextEdit::singleline(topic).desired_width(95.0))
                    .labelled_by(lbl.id)
                    .on_hover_text("* matches every notification");
            }
            RuleTrigger::CueGo { cue } => {
                let lbl = ui.label(format!("Cue ({})", rule.id));
                ui.add(egui::TextEdit::singleline(cue).desired_width(95.0))
                    .labelled_by(lbl.id)
                    .on_hover_text("Leave empty to match any cue GO");
            }
            RuleTrigger::AmbientChanged { on } => {
                ui.checkbox(on, "When turning on");
            }
            RuleTrigger::CameraZone { zone } => {
                let lbl = ui.label(format!("Zone ({})", rule.id));
                ui.add(egui::TextEdit::singleline(zone).desired_width(95.0))
                    .labelled_by(lbl.id);
            }
            RuleTrigger::HandGesture { gesture } => {
                let lbl = ui.label(format!("Gesture ({})", rule.id));
                ui.add(egui::TextEdit::singleline(gesture).desired_width(95.0))
                    .labelled_by(lbl.id);
            }
            RuleTrigger::GamepadButton { button } => {
                let cur_label = PAD_BUTTONS
                    .iter()
                    .find(|(_, k)| k.eq_ignore_ascii_case(button))
                    .map_or(button.as_str(), |(l, _)| *l);
                egui::ComboBox::from_id_salt(("rule-pad-btn", &rule.id))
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
                egui::ComboBox::from_id_salt(("rule-day-part", &rule.id))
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
                egui::ComboBox::from_id_salt(("rule-sun-event", &rule.id))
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
                let mut day_text = weekday.clone().unwrap_or_default();
                let d_lbl = ui.label(format!("Weekday ({})", rule.id));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut day_text)
                            .desired_width(68.0)
                            .hint_text("Every day"),
                    )
                    .labelled_by(d_lbl.id)
                    .changed()
                {
                    *weekday = (!day_text.trim().is_empty()).then(|| day_text.trim().to_string());
                }
                ui.add(egui::DragValue::new(hour).range(0..=23).suffix(" h"));
                ui.add(egui::DragValue::new(minute).range(0..=59).suffix(" m"));
            }
            RuleTrigger::BatteryLow { threshold_pct } => {
                ui.add(
                    egui::DragValue::new(threshold_pct)
                        .range(1..=100)
                        .suffix(" %"),
                );
            }
            RuleTrigger::RoomEmpty { minutes } => {
                ui.add(egui::DragValue::new(minutes).range(1..=720).suffix(" min"));
            }
            RuleTrigger::MusicChanged { song, .. } => {
                let lbl = ui.label(format!("Song ({})", rule.id));
                ui.add(
                    egui::TextEdit::singleline(song)
                        .desired_width(90.0)
                        .hint_text("Any track"),
                )
                .labelled_by(lbl.id);
            }
            RuleTrigger::WifiLost | RuleTrigger::ProjectorMoved => {}
        }
    });

    // Optional IF conditions & show guard
    ui.checkbox(
        &mut rule.run_during_show,
        "Run during show (rules pause while a show plays unless checked)",
    );
    let mut del_cond: Option<usize> = None;
    for (i, cond) in rule.conditions.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("IF").small().weak());
            match cond {
                RuleCondition::TimeBetween {
                    start_hour,
                    end_hour,
                } => {
                    ui.add(egui::DragValue::new(start_hour).range(0..=23).suffix(":00"));
                    ui.label("to");
                    ui.add(egui::DragValue::new(end_hour).range(0..=23).suffix(":00"));
                }
                RuleCondition::AmbientIs { on } => {
                    ui.checkbox(on, "Ambient is on");
                }
                RuleCondition::ShowRunning { running } => {
                    ui.checkbox(running, "Show is running");
                }
            }
            ui.push_id(("cond-del", &rule.id, i), |ui| {
                if ui.small_button("x").clicked() {
                    del_cond = Some(i);
                }
            });
        });
    }
    if let Some(i) = del_cond {
        rule.conditions.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("+ If between hours").clicked() {
            rule.conditions.push(RuleCondition::TimeBetween {
                start_hour: 18,
                end_hour: 23,
            });
        }
        if ui.small_button("+ If ambient").clicked() {
            rule.conditions.push(RuleCondition::AmbientIs { on: true });
        }
    });

    // THEN actions list
    let mut del_idx: Option<usize> = None;
    for (i, action) in rule.actions.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            match action {
                RuleAction::Rumble { spec } => {
                    let chosen = RUMBLE_CHOICES
                        .iter()
                        .find(|(_, s)| *s == spec)
                        .map_or("Custom", |(l, _)| *l);
                    egui::ComboBox::from_id_salt(("rule-rumble", &rule.id, i))
                        .selected_text(chosen)
                        .show_ui(ui, |ui| {
                            for &(lbl, s) in RUMBLE_CHOICES {
                                if ui.selectable_label(spec == s, lbl).clicked() {
                                    *spec = s.to_string();
                                }
                            }
                        });
                    ui.add(egui::TextEdit::singleline(spec).desired_width(95.0))
                        .on_hover_text("Preset or l,r,ms,hz (e.g. 1.0,1.0,900,12)");
                }
                RuleAction::LightbarFlash {
                    rgb,
                    duration_ms,
                    blink,
                } => {
                    ui.label("Flash");
                    ui.color_edit_button_srgb(rgb);
                    ui.add(
                        egui::DragValue::new(duration_ms)
                            .range(200..=15_000)
                            .speed(100.0)
                            .suffix(" ms"),
                    );
                    ui.checkbox(blink, "Blink");
                }
                RuleAction::LampMode { mode } => {
                    egui::ComboBox::from_id_salt(("rule-lamp-mode", &rule.id, i))
                        .selected_text(mode.label())
                        .show_ui(ui, |ui| {
                            for m in LampMode::ALL {
                                ui.selectable_value(mode, m, m.label());
                            }
                        });
                }
                RuleAction::CueGo { cue } => {
                    ui.label("Cue GO");
                    ui.add(egui::TextEdit::singleline(cue).desired_width(85.0))
                        .on_hover_text("Empty = next cue");
                }
                RuleAction::Ambient { on } => {
                    ui.checkbox(on, "Show ambient scene");
                }
                RuleAction::WallToast { text, duration_ms } => {
                    ui.label("Wall toast");
                    ui.add(egui::TextEdit::singleline(text).desired_width(90.0))
                        .on_hover_text("Empty = notification title/body");
                    ui.add(
                        egui::DragValue::new(duration_ms)
                            .range(500..=15_000)
                            .speed(100.0)
                            .suffix(" ms"),
                    );
                }
                RuleAction::Param { address, value } => {
                    ui.label("Param");
                    ui.add(egui::TextEdit::singleline(address).desired_width(105.0));
                    if let ParamValue::Number(v) = value {
                        ui.add(egui::DragValue::new(v).speed(0.05));
                    }
                }
                RuleAction::Blackout { on } => {
                    ui.checkbox(on, "Blackout room");
                }
                RuleAction::ShowSurface { surface, visible } => {
                    ui.checkbox(visible, "Show surface");
                    ui.add(egui::TextEdit::singleline(surface).desired_width(90.0));
                }
                RuleAction::FlashSurface {
                    surface,
                    rgb,
                    duration_ms,
                } => {
                    ui.label("Flash surface");
                    ui.add(egui::TextEdit::singleline(surface).desired_width(80.0));
                    ui.color_edit_button_srgb(rgb);
                    ui.add(
                        egui::DragValue::new(duration_ms)
                            .range(200..=15_000)
                            .speed(100.0)
                            .suffix(" ms"),
                    );
                }
            }
            if ui
                .small_button("x")
                .on_hover_text("Remove this action")
                .clicked()
            {
                del_idx = Some(i);
            }
        });
    }
    if let Some(i) = del_idx {
        rule.actions.remove(i);
    }

    ui.horizontal_wrapped(|ui| {
        if ui.small_button("+ Rumble").clicked() {
            rule.actions.push(RuleAction::Rumble {
                spec: "heartbeat".into(),
            });
        }
        if ui.small_button("+ Flash LED").clicked() {
            rule.actions.push(RuleAction::LightbarFlash {
                rgb: [56, 189, 248],
                duration_ms: 2400,
                blink: true,
            });
        }
        if ui.small_button("+ Wall toast").clicked() {
            rule.actions.push(RuleAction::WallToast {
                text: String::new(),
                duration_ms: 4000,
            });
        }
        if ui.small_button("+ Cue GO").clicked() {
            rule.actions.push(RuleAction::CueGo { cue: String::new() });
        }
        if ui.small_button("+ Ambient").clicked() {
            rule.actions.push(RuleAction::Ambient { on: true });
        }
        if ui.small_button("+ Flash surface").clicked() {
            rule.actions.push(RuleAction::FlashSurface {
                surface: "hallway".into(),
                rgb: [56, 189, 248],
                duration_ms: 2500,
            });
        }
        if ui.small_button("+ Blackout").clicked() {
            rule.actions.push(RuleAction::Blackout { on: true });
        }
    });

    ui.horizontal(|ui| {
        let lbl = ui.label(format!("Cooldown ({})", rule.id));
        ui.add(
            egui::DragValue::new(&mut rule.cooldown_seconds)
                .range(0.0..=3600.0)
                .speed(0.1)
                .suffix(" s"),
        )
        .labelled_by(lbl.id);
    });

    *rule != before
}

fn webhook_guide(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let remote = editor.remote_url();
    egui::CollapsingHeader::new("Webhook & OSC notifications")
        .default_open(false)
        .show(ui, |ui| {
            if let Some(url) = &remote {
                ui.label(
                    RichText::new(format!("POST {url}/api/notify"))
                        .monospace()
                        .small(),
                );
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Start phone remote to accept HTTP webhooks:")
                            .weak()
                            .small(),
                    );
                    if ui.small_button("Start remote webhook").clicked() {
                        actions.remote_port = Some(state.remote_port.max(1));
                    }
                });
            }
            ui.label(
                RichText::new(
                    r#"{"topic":"alert","title":"Build ready","body":"Controller will vibrate"}"#,
                )
                .monospace()
                .small()
                .color(crate::theme::MUTED),
            );
            ui.label(
                RichText::new("OSC: send any text to /notify/alert or /notify/doorbell")
                    .weak()
                    .small(),
            );
        });
}

fn recent_activity(ui: &mut egui::Ui, editor: &Editor) {
    if editor.rules.recent.is_empty() {
        return;
    }
    ui.add_space(4.0);
    crate::theme::section_header(ui, "Recent notifications");
    for rec in editor.rules.recent.iter().take(4) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("[{}]", rec.topic))
                    .monospace()
                    .small()
                    .color(Color32::from_rgb(56, 189, 248)),
            );
            let line = if rec.body.is_empty() {
                rec.title.clone()
            } else {
                format!("{} — {}", rec.title, rec.body)
            };
            ui.label(RichText::new(line).small());
            crate::theme::pill(
                ui,
                &format!("{} rule(s)", rec.fired_rules),
                rec.fired_rules > 0,
            );
        });
    }
}

const fn trigger_kind_index(t: &RuleTrigger) -> usize {
    match t {
        RuleTrigger::Notification { .. } => 0,
        RuleTrigger::CueGo { .. } => 1,
        RuleTrigger::AmbientChanged { .. } => 2,
        RuleTrigger::CameraZone { .. } => 3,
        RuleTrigger::HandGesture { .. } => 4,
        RuleTrigger::GamepadButton { .. } => 5,
        RuleTrigger::DayPart { .. } => 6,
        RuleTrigger::SunEvent { .. } => 7,
        RuleTrigger::Schedule { .. } => 8,
        RuleTrigger::BatteryLow { .. } => 9,
        RuleTrigger::WifiLost => 10,
        RuleTrigger::RoomEmpty { .. } => 11,
        RuleTrigger::MusicChanged { .. } => 12,
        RuleTrigger::ProjectorMoved => 13,
    }
}

fn default_trigger_for_index(idx: usize) -> RuleTrigger {
    match idx {
        1 => RuleTrigger::CueGo { cue: String::new() },
        2 => RuleTrigger::AmbientChanged { on: true },
        3 => RuleTrigger::CameraZone {
            zone: "zone-1".into(),
        },
        4 => RuleTrigger::HandGesture {
            gesture: "pinch".into(),
        },
        5 => RuleTrigger::GamepadButton {
            button: "north".into(),
        },
        6 => RuleTrigger::DayPart {
            part: "evening".into(),
        },
        7 => RuleTrigger::SunEvent {
            event: "sunset".into(),
        },
        8 => RuleTrigger::Schedule {
            weekday: Some("Friday".into()),
            hour: 21,
            minute: 0,
        },
        9 => RuleTrigger::BatteryLow { threshold_pct: 20 },
        10 => RuleTrigger::WifiLost,
        11 => RuleTrigger::RoomEmpty { minutes: 60 },
        12 => RuleTrigger::MusicChanged {
            playing: Some(true),
            song: String::new(),
        },
        13 => RuleTrigger::ProjectorMoved,
        _ => RuleTrigger::Notification { topic: "*".into() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;

    #[test]
    fn kittest_builds_and_tries_an_automation_rule() {
        let mut editor = Editor::new(demo_project(), None);
        let mut state = PanelState::default();
        let mut actions = Actions::default();

        {
            let ed = &mut editor;
            let st = &mut state;
            let ac = &mut actions;
            let mut h = Harness::new_ui(move |ui| {
                card(ui, ed, st, ac);
            });
            h.run();
            h.get_by_label("+ Sunset -> Evening").click();
            h.run();
            h.get_by_label("Try it").click();
            h.run();
        }

        assert_eq!(editor.project.rules.len(), 1);
        assert!(editor.ambient.showing());
        assert!(editor
            .rules
            .engine
            .last_fired(&editor.project.rules[0].id)
            .is_some());
    }
}
