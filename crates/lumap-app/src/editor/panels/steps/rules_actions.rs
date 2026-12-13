//! Automation rule action-row editors, webhook guide, activity log, trigger defaults, and UI tests.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::rules_pickers::{
    cue_picker, param_picker, rumble_picker, surface_picker, RulePickContext,
};
use eframe::egui::{self, RichText};
use lumap_core::haptics::LampMode;
use lumap_core::params::ParamValue;
use lumap_core::rules::{RuleAction, RuleTrigger};

pub(super) fn edit_actions(
    ui: &mut egui::Ui,
    rule_id: &str,
    actions: &mut Vec<RuleAction>,
    ctx: &RulePickContext,
) {
    let mut del_idx: Option<usize> = None;
    for (i, action) in actions.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            edit_action_row(ui, rule_id, i, action, ctx);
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
        actions.remove(i);
    }

    ui.horizontal_wrapped(|ui| {
        if ui.small_button("+ Rumble").clicked() {
            actions.push(RuleAction::Rumble {
                spec: "heartbeat".into(),
            });
        }
        if ui.small_button("+ Flash LED").clicked() {
            actions.push(RuleAction::LightbarFlash {
                rgb: [56, 189, 248],
                duration_ms: 2400,
                blink: true,
            });
        }
        if ui.small_button("+ Lamp mode").clicked() {
            actions.push(RuleAction::LampMode {
                mode: LampMode::Ambient,
            });
        }
        if ui.small_button("+ Wall toast").clicked() {
            actions.push(RuleAction::WallToast {
                text: String::new(),
                duration_ms: 4000,
            });
        }
        if ui.small_button("+ Cue GO").clicked() {
            actions.push(RuleAction::CueGo { cue: String::new() });
        }
        if ui.small_button("+ Set param").clicked() {
            actions.push(RuleAction::Param {
                address: "/show/master".into(),
                value: ParamValue::Number(0.5),
            });
        }
        if ui.small_button("+ Ambient").clicked() {
            actions.push(RuleAction::Ambient { on: true });
        }
        if ui.small_button("+ Show surface").clicked() {
            actions.push(RuleAction::ShowSurface {
                surface: ctx.default_surface(),
                visible: true,
            });
        }
        if ui.small_button("+ Flash surface").clicked() {
            actions.push(RuleAction::FlashSurface {
                surface: ctx.default_surface(),
                rgb: [56, 189, 248],
                duration_ms: 2500,
            });
        }
        if ui.small_button("+ Blackout").clicked() {
            actions.push(RuleAction::Blackout { on: true });
        }
    });
}

fn edit_action_row(
    ui: &mut egui::Ui,
    rule_id: &str,
    i: usize,
    action: &mut RuleAction,
    ctx: &RulePickContext,
) {
    match action {
        RuleAction::Rumble { spec } => {
            rumble_picker(ui, rule_id, i, spec);
            let lbl = ui.label("Spec");
            ui.add(egui::TextEdit::singleline(spec).desired_width(95.0))
                .labelled_by(lbl.id)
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
            )
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Flash duration")
            });
            ui.checkbox(blink, "Blink");
        }
        RuleAction::LampMode { mode } => {
            egui::ComboBox::from_id_salt(("rule-lamp-mode", rule_id, i))
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    for m in LampMode::ALL {
                        ui.selectable_value(mode, m, m.label());
                    }
                });
        }
        RuleAction::CueGo { cue } => {
            ui.label("Cue GO");
            cue_picker(ui, ("rule-act-cue", rule_id), cue, ctx, "Next cue");
        }
        RuleAction::Ambient { on } => {
            ui.checkbox(on, "Show ambient scene");
        }
        RuleAction::WallToast { text, duration_ms } => {
            let lbl = ui.label("Wall toast");
            ui.add(egui::TextEdit::singleline(text).desired_width(90.0))
                .labelled_by(lbl.id)
                .on_hover_text("Empty = notification title/body");
            ui.add(
                egui::DragValue::new(duration_ms)
                    .range(500..=15_000)
                    .speed(100.0)
                    .suffix(" ms"),
            )
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Toast duration")
            });
        }
        RuleAction::Param { address, value } => {
            param_picker(ui, rule_id, i, address, ctx);
            if let ParamValue::Number(v) = value {
                ui.add(egui::DragValue::new(v).speed(0.05)).widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Param value")
                });
            }
        }
        RuleAction::Blackout { on } => {
            ui.checkbox(on, "Blackout room");
        }
        RuleAction::ShowSurface { surface, visible } => {
            ui.checkbox(visible, "Show surface");
            surface_picker(ui, ("rule-show-surf", rule_id, i), surface, ctx);
        }
        RuleAction::FlashSurface {
            surface,
            rgb,
            duration_ms,
        } => {
            ui.label("Flash surface");
            surface_picker(ui, ("rule-flash-surf", rule_id, i), surface, ctx);
            ui.color_edit_button_srgb(rgb);
            ui.add(
                egui::DragValue::new(duration_ms)
                    .range(200..=15_000)
                    .speed(100.0)
                    .suffix(" ms"),
            )
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Flash duration")
            });
        }
    }
}

pub(super) fn webhook_guide(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let remote = editor.remote_base_url();
    let token = editor
        .remote
        .as_ref()
        .map(lumap_control::web::RemoteServer::token);
    egui::CollapsingHeader::new("Webhook & OSC notifications")
        .default_open(false)
        .show(ui, |ui| {
            if let Some(url) = &remote {
                let target = match token {
                    Some(t) => format!("POST {url}/api/notify?token={t}"),
                    None => format!("POST {url}/api/notify"),
                };
                ui.label(RichText::new(target).monospace().small());
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Start phone remote to accept HTTP webhooks:")
                            .weak()
                            .small(),
                    );
                    if ui.small_button("Start remote webhook").clicked() {
                        let port = if state.remote_port == 0 {
                            8080
                        } else {
                            state.remote_port
                        };
                        actions.remote_port = Some(port);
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

pub(super) fn recent_activity(ui: &mut egui::Ui, editor: &Editor) {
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
                    .color(crate::theme::INFO),
            );
            let line = if rec.body.is_empty() {
                rec.title.clone()
            } else {
                format!("{} — {}", rec.title, rec.body)
            };
            ui.label(RichText::new(line).small());
            crate::theme::pill_tone(
                ui,
                &format!("{} rule(s)", rec.fired_rules),
                if rec.fired_rules > 0 {
                    crate::theme::PillTone::Signal
                } else {
                    crate::theme::PillTone::Neutral
                },
            );
        });
    }
}

pub(super) const fn trigger_kind_index(t: &RuleTrigger) -> usize {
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

pub(super) fn default_trigger_for_index(idx: usize, ctx: &RulePickContext) -> RuleTrigger {
    match idx {
        1 => RuleTrigger::CueGo { cue: String::new() },
        2 => RuleTrigger::AmbientChanged { on: true },
        3 => RuleTrigger::CameraZone {
            zone: ctx.default_zone(),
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
    use super::super::rules_ui::card;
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
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(420.0, 720.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    card(ui, ed, st, ac);
                });
            h.run();
            h.get_by_label("+ Sunset -> Evening").click();
            h.run();
            h.get_by_label("Try it").click();
            h.run();
        }

        assert_eq!(editor.project.rules.len(), 1);
        assert!(editor.ambient.asked_for());
        assert!(editor
            .rules
            .engine
            .last_fired(&editor.project.rules[0].id)
            .is_some());
    }
}
