//! The three lane editors inside an Automations card: `WHEN` (the trigger and its
//! settings), `AND IF` (the show guard and conditions, each with whether it holds right now),
//! and `THEN DO` (the actions, in `rules_actions.rs`).

use super::rules_actions::edit_actions;
use super::rules_pickers::{
    cue_picker, gesture_picker, inbound_hook_picker, song_picker, weekday_picker, zone_picker,
    RulePickContext,
};
use eframe::egui::{self, RichText};
use lumap_core::project::DAY_PARTS;
use lumap_core::rules::{
    trace, CatchUpPolicy, Rule, RuleCondition, RuleContext, RuleEnd, RuleEndEvent, RuleTrigger,
};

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

/// How many kinds of trigger there are.
pub const TRIGGER_KINDS: usize = 18;

/// Presence states a rule can wait for, as `(value, label)`.
const PRESENCE_STATES: &[(&str, &str)] = &[
    ("*", "Any change"),
    ("active", "Active"),
    ("greeting", "Greeting"),
    ("resting", "Resting"),
    ("dark", "Dark"),
];

/// Edits a whole rule; true when anything changed. `room` is the room now, for the live
/// pass or fail beside each `AND IF` check.
pub(super) fn edit_rule_body(
    ui: &mut egui::Ui,
    rule: &mut Rule,
    ctx: &RulePickContext,
    room: &RuleContext,
) -> bool {
    let before = rule.clone();
    ui.horizontal(|ui| {
        let lbl = ui.label("Rule name");
        let w = (ui.available_width() - 8.0).clamp(90.0, 180.0);
        ui.add(egui::TextEdit::singleline(&mut rule.name).desired_width(w))
            .labelled_by(lbl.id);
    });

    lane_heading(ui, "WHEN");
    edit_trigger(ui, &rule.id, &mut rule.trigger, ctx);
    lane_heading(ui, "AND IF");
    let checks = trace::checks(rule, room);
    edit_conditions(ui, rule, &checks);
    lane_heading(ui, "THEN DO");
    edit_actions(ui, &rule.id, &mut rule.actions, ctx);
    lane_heading(ui, "ENDS");
    edit_lifecycle(ui, rule);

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
    *rule != before
}

fn lane_heading(ui: &mut egui::Ui, word: &str) {
    ui.add_space(4.0);
    let accent = match word {
        "WHEN" => crate::theme::INFO,
        "AND IF" => crate::theme::WARNING,
        _ => crate::theme::SIGNAL,
    };
    crate::theme::notice(ui, word, accent);
}

/// The combo's position for a trigger.
#[must_use]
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
        RuleTrigger::Presence { .. } => 14,
        RuleTrigger::RoomActive => 15,
        RuleTrigger::GamepadShake => 16,
        RuleTrigger::InboundHook { .. } => 17,
    }
}

/// A new trigger of kind `idx` with sensible settings for this show.
#[must_use]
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
        14 => RuleTrigger::Presence {
            state: "resting".into(),
        },
        15 => RuleTrigger::RoomActive,
        16 => RuleTrigger::GamepadShake,
        17 => RuleTrigger::InboundHook {
            hook_id: ctx
                .inbound_hooks
                .first()
                .map_or_else(String::new, |(id, _)| id.clone()),
        },
        _ => RuleTrigger::Notification {
            topic: String::new(),
        },
    }
}

fn edit_trigger(
    ui: &mut egui::Ui,
    rule_id: &str,
    trigger: &mut RuleTrigger,
    ctx: &RulePickContext,
) {
    ui.horizontal_wrapped(|ui| {
        let mut kind = trigger_kind_index(trigger);
        egui::ComboBox::from_id_salt(("rule-trig-kind", rule_id))
            .selected_text(trigger.kind_label())
            .show_ui(ui, |ui| {
                for i in 0..TRIGGER_KINDS {
                    let label = default_trigger_for_index(i, ctx).kind_label();
                    ui.selectable_value(&mut kind, i, label);
                }
            })
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "When"));
        if kind != trigger_kind_index(trigger) {
            *trigger = default_trigger_for_index(kind, ctx);
        }
        edit_trigger_params(ui, rule_id, trigger, ctx);
    });
}

fn combo_of(
    ui: &mut egui::Ui,
    salt: (&str, &str),
    name: &'static str,
    value: &mut String,
    options: &[(&str, &str)],
) {
    let shown = options
        .iter()
        .find(|(v, _)| v.eq_ignore_ascii_case(value.trim()))
        .map_or(value.as_str(), |(_, l)| *l)
        .to_string();
    egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for &(v, l) in options {
                if ui
                    .selectable_label(value.eq_ignore_ascii_case(v), l)
                    .clicked()
                {
                    *value = v.to_string();
                }
            }
        })
        .response
        .widget_info(move || egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
}

#[allow(clippy::too_many_lines)]
fn edit_trigger_params(
    ui: &mut egui::Ui,
    rule_id: &str,
    trigger: &mut RuleTrigger,
    ctx: &RulePickContext,
) {
    match trigger {
        RuleTrigger::Notification { topic } => {
            let lbl = ui.label("Alert name");
            let mut shown = if topic.trim() == "*" {
                String::new()
            } else {
                topic.clone()
            };
            if ui
                .add(
                    egui::TextEdit::singleline(&mut shown)
                        .desired_width(95.0)
                        .hint_text("Any alert"),
                )
                .labelled_by(lbl.id)
                .on_hover_text("Leave blank to match every incoming alert")
                .changed()
            {
                *topic = shown;
            }
        }
        RuleTrigger::CueGo { cue } => {
            cue_picker(ui, ("rule-trig-cue", rule_id), cue, ctx, "Any cue GO");
            ui.label(RichText::new(hint(trigger)).small().weak());
        }
        RuleTrigger::AmbientChanged { on } => {
            ui.checkbox(on, "When turning on");
        }
        RuleTrigger::CameraZone { zone } => zone_picker(ui, rule_id, zone, ctx),
        RuleTrigger::HandGesture { gesture } => gesture_picker(ui, rule_id, gesture),
        RuleTrigger::GamepadButton { button } => {
            combo_of(
                ui,
                ("rule-pad-btn", rule_id),
                "Controller button",
                button,
                &swap(PAD_BUTTONS),
            );
        }
        RuleTrigger::DayPart { part } => {
            let parts: Vec<(&str, &str)> = DAY_PARTS.iter().map(|d| (d.name, d.label)).collect();
            combo_of(
                ui,
                ("rule-day-part", rule_id),
                "Part of the day",
                part,
                &parts,
            );
        }
        RuleTrigger::SunEvent { event } => {
            let events = [("sunset", "Sunset"), ("sunrise", "Sunrise")];
            combo_of(ui, ("rule-sun-event", rule_id), "Sun event", event, &events);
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
        RuleTrigger::MusicChanged { playing, song } => {
            music_state(ui, rule_id, playing);
            song_picker(ui, rule_id, song, ctx);
        }
        RuleTrigger::Presence { state } => {
            combo_of(
                ui,
                ("rule-presence", rule_id),
                "Presence state",
                state,
                PRESENCE_STATES,
            );
        }
        RuleTrigger::WifiLost
        | RuleTrigger::ProjectorMoved
        | RuleTrigger::RoomActive
        | RuleTrigger::GamepadShake => {
            ui.label(RichText::new(hint(trigger)).small().weak());
        }
        RuleTrigger::InboundHook { hook_id } => {
            edit_inbound_hook_trigger(ui, rule_id, hook_id, ctx);
        }
    }
}

fn edit_inbound_hook_trigger(
    ui: &mut egui::Ui,
    rule_id: &str,
    hook_id: &mut String,
    ctx: &RulePickContext,
) {
    inbound_hook_picker(ui, rule_id, hook_id, ctx);
    let lbl = ui.label("Hook ID");
    let mut shown = if hook_id.trim() == "*" {
        String::new()
    } else {
        hook_id.clone()
    };
    if ui
        .add(
            egui::TextEdit::singleline(&mut shown)
                .desired_width(95.0)
                .hint_text("doorbell"),
        )
        .labelled_by(lbl.id)
        .on_hover_text("Matches /api/hook/<id> (leave blank for any configured hook)")
        .changed()
    {
        *hook_id = shown;
    }
}

/// `(label, value)` pairs as `(value, label)`.
fn swap<'a>(pairs: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    pairs.iter().map(|&(l, v)| (v, l)).collect()
}

/// Where a trigger with no settings comes from, said plainly.
#[must_use]
pub(super) const fn hint(trigger: &RuleTrigger) -> &'static str {
    match trigger {
        RuleTrigger::WifiLost => "When this computer's Wi-Fi drops.",
        RuleTrigger::CueGo { .. } => {
            "When a person, a phone or the cue list plays a cue. A cue that a rule plays does not \
             count, so rules never set each other off in a circle."
        }
        RuleTrigger::ProjectorMoved => "When the camera finds the rig no longer fits its scan.",
        RuleTrigger::RoomActive => "When the camera sees someone in a room empty a minute or more.",
        RuleTrigger::GamepadShake => {
            "When the show remote controller is shaken (a DualSense or DualShock 4: an Xbox \
             controller has no motion sensors)."
        }
        _ => "",
    }
}

fn music_state(ui: &mut egui::Ui, rule_id: &str, playing: &mut Option<bool>) {
    let label = |p: Option<bool>| match p {
        None => "Any change",
        Some(true) => "Starts",
        Some(false) => "Stops",
    };
    egui::ComboBox::from_id_salt(("rule-music-state", rule_id))
        .selected_text(label(*playing))
        .show_ui(ui, |ui| {
            for p in [None, Some(true), Some(false)] {
                ui.selectable_value(playing, p, label(p));
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Music state"));
}

fn mark(holds: bool) -> RichText {
    if holds {
        RichText::new("[ok]").small().color(crate::theme::SIGNAL)
    } else {
        RichText::new("[no]").small().weak()
    }
}

fn edit_conditions(ui: &mut egui::Ui, rule: &mut Rule, checks: &[(String, bool)]) {
    let rule_id = rule.id.clone();
    ui.horizontal_wrapped(|ui| {
        if !rule.run_during_show {
            if let Some((_, holds)) = checks.first() {
                ui.label(mark(*holds));
            }
        }
        ui.checkbox(
            &mut rule.run_during_show,
            "Run during show (rules pause while a show plays unless checked)",
        );
    });
    let offset = usize::from(!rule.run_during_show);
    let mut del_cond: Option<usize> = None;
    let mut gate_idx = 0usize;
    for (i, cond) in rule.conditions.iter_mut().enumerate() {
        if !cond.is_gate() {
            continue;
        }
        let check_slot = gate_idx + offset;
        gate_idx += 1;
        ui.horizontal_wrapped(|ui| {
            if let Some((_, holds)) = checks.get(check_slot) {
                ui.label(mark(*holds));
            }
            edit_condition(ui, cond);
            ui.push_id(("cond-del", &rule_id, i), |ui| {
                let del = ui
                    .add(
                        egui::Button::new("x")
                            .small()
                            .min_size(egui::vec2(18.0, 18.0)),
                    )
                    .on_hover_text("Remove this condition");
                let name = format!("Remove condition {rule_id} {}", i + 1);
                del.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if del.clicked() {
                    del_cond = Some(i);
                }
            });
        });
    }
    if let Some(i) = del_cond {
        rule.conditions.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        let adds = [
            (
                "+ If between hours",
                RuleCondition::TimeBetween {
                    start_hour: 18,
                    end_hour: 23,
                },
            ),
            ("+ If ambient", RuleCondition::AmbientIs { on: true }),
            (
                "+ If show running",
                RuleCondition::ShowRunning { running: true },
            ),
            ("+ If after sunset", RuleCondition::SunIs { up: false }),
        ];
        for (label, cond) in adds {
            if ui.small_button(label).clicked() {
                rule.conditions.push(cond);
            }
        }
    });
}

fn edit_condition(ui: &mut egui::Ui, cond: &mut RuleCondition) {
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
        RuleCondition::SunIs { up } => {
            ui.checkbox(up, "Sun is up (off: after sunset)");
        }
        RuleCondition::Until { .. } | RuleCondition::CatchUp { .. } => {}
    }
}

fn end_mode_label(end: &RuleEnd) -> &'static str {
    match end {
        RuleEnd::Never => "Keep changes",
        RuleEnd::While => "Revert when done",
        RuleEnd::ForMinutes { .. } => "After duration",
        RuleEnd::UntilEvent { .. } => "Until event",
    }
}

fn edit_lifecycle(ui: &mut egui::Ui, rule: &mut Rule) {
    let mut end = rule.end_policy();
    let before_end = end.clone();
    let end_name = format!("Ends for {}", rule.id);
    ui.horizontal_wrapped(|ui| {
        ui.label("Ends");
        let mut mode = match end {
            RuleEnd::Never => 0,
            RuleEnd::While => 1,
            RuleEnd::ForMinutes { .. } => 2,
            RuleEnd::UntilEvent { .. } => 3,
        };
        let prev_mode = mode;
        let selected_label = end_mode_label(&end).to_string();
        egui::ComboBox::from_id_salt(("rule-end-mode", &rule.id))
            .selected_text(&selected_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut mode, 0, "Keep changes");
                ui.selectable_value(&mut mode, 1, "Revert when done");
                ui.selectable_value(&mut mode, 2, "After duration");
                ui.selectable_value(&mut mode, 3, "Until event");
            })
            .response
            .on_hover_text(
                "Choose whether this automation keeps its changes or reverts prior values when done.",
            )
            .widget_info({
                let n = end_name.clone();
                let val = selected_label.clone();
                move || {
                    let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &n);
                    info.current_text_value = Some(val.clone());
                    info
                }
            });
        if mode != prev_mode {
            end = match mode {
                1 => RuleEnd::While,
                2 => RuleEnd::ForMinutes { minutes: 15 },
                3 => RuleEnd::UntilEvent {
                    event: RuleEndEvent::RoomActive,
                },
                _ => RuleEnd::Never,
            };
        }
        match &mut end {
            RuleEnd::ForMinutes { minutes } => {
                let dur_name = format!("End duration for {}", rule.id);
                let dur_val = *minutes;
                ui.add(
                    egui::DragValue::new(minutes)
                        .range(1..=1440)
                        .suffix(" min"),
                )
                .on_hover_text("Minutes before reverting the changes made by this rule.")
                .widget_info(move || {
                    egui::WidgetInfo::slider(true, f64::from(dur_val), &dur_name)
                });
            }
            RuleEnd::UntilEvent { event } => {
                edit_end_event(ui, &rule.id, event);
            }
            RuleEnd::Never | RuleEnd::While => {}
        }
    });
    if end != before_end {
        rule.set_end_policy(end);
    }
    ui.label(RichText::new(rule.end_summary()).small().weak());

    let supported = lumap_core::rules::held::trigger_supports_catch_up(&rule.trigger)
        || lumap_core::rules::held::has_window_condition(&rule.conditions);
    let mut catch_up = supported && rule.catch_up_policy() == CatchUpPolicy::OnStartAndWake;
    let cu_name = format!("Catch up on start/wake ({})", rule.id);
    let resp = ui
        .add_enabled(
            supported,
            egui::Checkbox::new(&mut catch_up, "Catch up on start/wake"),
        )
        .on_hover_text(
            "Evaluate this rule once on startup or wake if its active window or state holds now.",
        )
        .on_disabled_hover_text(
            "Instant triggers (buttons, notifications, webhooks) wait for the next live event.",
        );
    let cu_checked = catch_up;
    resp.widget_info(move || {
        egui::WidgetInfo::selected(egui::Role::CheckBox, supported, cu_checked, &cu_name)
    });
    if resp.changed() && supported {
        rule.set_catch_up_policy(if catch_up {
            CatchUpPolicy::OnStartAndWake
        } else {
            CatchUpPolicy::Never
        });
    }
}

fn edit_end_event(ui: &mut egui::Ui, rule_id: &str, event: &mut RuleEndEvent) {
    let options: [(&str, RuleEndEvent); 10] = [
        ("Someone comes in", RuleEndEvent::RoomActive),
        (
            "At sunrise",
            RuleEndEvent::SunEvent {
                event: "sunrise".into(),
            },
        ),
        (
            "At sunset",
            RuleEndEvent::SunEvent {
                event: "sunset".into(),
            },
        ),
        (
            "Clock hits morning",
            RuleEndEvent::DayPart {
                part: "morning".into(),
            },
        ),
        (
            "Clock hits evening",
            RuleEndEvent::DayPart {
                part: "evening".into(),
            },
        ),
        (
            "Room turns active",
            RuleEndEvent::Presence {
                state: "active".into(),
            },
        ),
        ("Music stops", RuleEndEvent::MusicStops),
        ("Battery recovers", RuleEndEvent::BatteryOk),
        (
            "Ambient turns off",
            RuleEndEvent::AmbientChanged { on: false },
        ),
        ("Show starts", RuleEndEvent::ShowStarts),
    ];
    let current = options.iter().position(|(_, ev)| ev == event).unwrap_or(0);
    let mut next = current;
    let ev_name = format!("End event for {rule_id}");
    let selected_ev = options[current].0;
    egui::ComboBox::from_id_salt(("rule-end-event", rule_id))
        .selected_text(selected_ev)
        .show_ui(ui, |ui| {
            for (i, (label, _)) in options.iter().enumerate() {
                ui.selectable_value(&mut next, i, *label);
            }
        })
        .response
        .on_hover_text("Room event that ends this rule and restores prior values.")
        .widget_info(move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &ev_name);
            info.current_text_value = Some(selected_ev.to_string());
            info
        });
    if next != current {
        *event = options[next].1.clone();
    }
}
