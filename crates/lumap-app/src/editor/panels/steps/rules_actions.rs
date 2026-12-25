//! Automation rule `THEN DO` action-row editors, the webhook guide, the activity log, and UI
//! tests.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::rules_pickers::{
    atmosphere_picker, cue_picker, moment_picker, param_picker, pet_picker, piece_picker,
    pose_picker, rumble_picker, smart_home_target_picker, style_pack_picker, surface_picker,
    RulePickContext,
};
use eframe::egui::{self, RichText};
use lumap_core::haptics::LampMode;
use lumap_core::params::ParamValue;
use lumap_core::rules::RuleAction;
use lumap_core::words::count;

pub(super) fn edit_actions(
    ui: &mut egui::Ui,
    rule_id: &str,
    actions: &mut Vec<RuleAction>,
    ctx: &RulePickContext,
) {
    let mut del_idx: Option<usize> = None;
    for (i, action) in actions.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.push_id(("rule-action", rule_id, i), |ui| {
                edit_action_row(ui, rule_id, i, action, ctx);
                let del = ui
                    .add(
                        egui::Button::new("x")
                            .small()
                            .min_size(egui::vec2(18.0, 18.0)),
                    )
                    .on_hover_text("Remove this action");
                let name = format!("Remove action {rule_id} {}", i + 1);
                del.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if del.clicked() {
                    del_idx = Some(i);
                }
            });
        });
    }
    if let Some(i) = del_idx {
        actions.remove(i);
    }
    add_action_buttons(ui, actions, ctx);
}

fn add_action_buttons(ui: &mut egui::Ui, actions: &mut Vec<RuleAction>, ctx: &RulePickContext) {
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("+ Atmosphere").clicked() {
            actions.push(RuleAction::AmbientPreset {
                preset: "Warm room".into(),
            });
        }
        if ui.small_button("+ Style pack").clicked() {
            actions.push(RuleAction::StylePack {
                pack: lumap_core::style_pack::StylePack::Gallery,
            });
        }
        if ui.small_button("+ Show piece").clicked() {
            actions.push(RuleAction::AmbientPieceVisible {
                piece: ctx.pieces.first().cloned().unwrap_or_default(),
                visible: true,
            });
        }
        if ui.small_button("+ Pet acts").clicked() {
            actions.push(RuleAction::CreatureAct {
                creature: String::new(),
                pose: "greet".into(),
            });
        }
        if ui
            .small_button("+ Big moment")
            .on_hover_text("Ask a room effect for the thing that makes people look up")
            .clicked()
        {
            actions.push(RuleAction::EffectMoment {
                effect: String::new(),
            });
        }
    });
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
        if ui.small_button("+ Change setting").clicked() {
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
        if ui.small_button("+ Call Home Assistant / Webhook").clicked() {
            let first = ctx.smart_home_targets.first();
            actions.push(RuleAction::CallWebhook {
                target_id: first.map(|(id, _, _)| id.clone()).unwrap_or_default(),
                service: if first.is_none_or(|(_, _, ha)| *ha) {
                    "light.turn_off".into()
                } else {
                    String::new()
                },
                payload_json: "{}".into(),
            });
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
            edit_flash_controls(
                ui,
                "Flash colour",
                "Flash duration",
                rule_id,
                i,
                rgb,
                duration_ms,
            );
            ui.checkbox(blink, "Blink");
        }
        RuleAction::LampMode { .. }
        | RuleAction::CueGo { .. }
        | RuleAction::Ambient { .. }
        | RuleAction::WallToast { .. } => edit_display_action(ui, rule_id, i, action, ctx),
        RuleAction::Param { address, value } => {
            param_picker(ui, rule_id, i, address, ctx);
            param_value(ui, rule_id, i, value);
        }
        RuleAction::AmbientPreset { .. }
        | RuleAction::StylePack { .. }
        | RuleAction::AmbientPieceVisible { .. }
        | RuleAction::CreatureAct { .. }
        | RuleAction::EffectMoment { .. } => edit_ambient_action(ui, rule_id, i, action, ctx),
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
            edit_flash_controls(
                ui,
                "Flash surface colour",
                "Flash surface duration",
                rule_id,
                i,
                rgb,
                duration_ms,
            );
        }
        RuleAction::CallWebhook {
            target_id,
            service,
            payload_json,
        } => edit_webhook_action(ui, rule_id, i, target_id, service, payload_json, ctx),
        RuleAction::PathLight {
            duration_secs,
            max_luminance,
            ..
        } => {
            ui.label("Path light");
            let dur_lbl = ui.label("Seconds");
            ui.add(egui::Slider::new(duration_secs, 5.0..=600.0).fixed_decimals(0))
                .labelled_by(dur_lbl.id)
                .on_hover_text("How long the floor/doorframe glow stays up before fading out.");
            let mut pct = *max_luminance * 100.0;
            let pct_lbl = ui.label("Brightness (%)");
            if ui
                .add(egui::Slider::new(&mut pct, 1.0..=12.0).fixed_decimals(0))
                .labelled_by(pct_lbl.id)
                .on_hover_text("Low amber ceiling (up to 12%) so eyes adjust at night.")
                .changed()
            {
                *max_luminance = (pct * 0.01).clamp(0.01, 0.12);
            }
        }
    }
}

fn edit_display_action(
    ui: &mut egui::Ui,
    rule_id: &str,
    i: usize,
    action: &mut RuleAction,
    ctx: &RulePickContext,
) {
    match action {
        RuleAction::LampMode { mode } => {
            egui::ComboBox::from_id_salt(("rule-lamp-mode", rule_id, i))
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    for m in LampMode::ALL {
                        ui.selectable_value(mode, m, m.label());
                    }
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::ComboBox,
                        true,
                        format!("Lamp mode {rule_id} {i}"),
                    )
                });
        }
        RuleAction::CueGo { cue } => {
            ui.label("Cue GO");
            cue_picker(ui, ("rule-act-cue", rule_id, i), cue, ctx, "Next cue");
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
                egui::WidgetInfo::labeled(
                    egui::Role::SpinButton,
                    true,
                    format!("Toast duration {rule_id} {i}"),
                )
            });
        }
        _ => {}
    }
}

fn edit_flash_controls(
    ui: &mut egui::Ui,
    color_prefix: &str,
    duration_prefix: &str,
    rule_id: &str,
    i: usize,
    rgb: &mut [u8; 3],
    duration_ms: &mut u32,
) {
    ui.color_edit_button_srgb(rgb).widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ColorWell,
            true,
            format!("{color_prefix} {rule_id} {i}"),
        )
    });
    ui.add(
        egui::DragValue::new(duration_ms)
            .range(200..=15_000)
            .speed(100.0)
            .suffix(" ms"),
    )
    .widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::SpinButton,
            true,
            format!("{duration_prefix} {rule_id} {i}"),
        )
    });
}

fn edit_webhook_action(
    ui: &mut egui::Ui,
    rule_id: &str,
    i: usize,
    target_id: &mut String,
    service: &mut String,
    payload_json: &mut String,
    ctx: &RulePickContext,
) {
    smart_home_target_picker(ui, ("rule-webhook-target", rule_id, i), target_id, ctx);
    let is_ha = ctx
        .smart_home_targets
        .iter()
        .find(|(id, _, _)| id == target_id.trim())
        .is_none_or(|(_, _, ha)| *ha);
    if is_ha || !service.trim().is_empty() {
        let svc_lbl = ui.label("Service");
        ui.add(
            egui::TextEdit::singleline(service)
                .desired_width(105.0)
                .hint_text("light.turn_off"),
        )
        .labelled_by(svc_lbl.id)
        .on_hover_text("Home Assistant service as domain.service");
    }
    let body_lbl = ui.label("Extra data (JSON)");
    ui.add(
        egui::TextEdit::singleline(payload_json)
            .desired_width(135.0)
            .hint_text(r#"{"entity_id":"light.lamp"}"#),
    )
    .labelled_by(body_lbl.id)
    .on_hover_text("Optional JSON details sent with this action");
    if !payload_json.trim().is_empty()
        && serde_json::from_str::<serde_json::Value>(payload_json).is_err()
    {
        ui.label(
            RichText::new("Invalid JSON")
                .small()
                .color(crate::theme::DANGER_FG),
        );
    }
}

/// The Ambient studio's actions (an Atmosphere, a style pack, one piece, the pet) and a room
/// effect's big moment.
fn edit_ambient_action(
    ui: &mut egui::Ui,
    rule_id: &str,
    i: usize,
    action: &mut RuleAction,
    ctx: &RulePickContext,
) {
    match action {
        RuleAction::AmbientPreset { preset } => {
            atmosphere_picker(ui, ("rule-atmo", rule_id, i), preset);
        }
        RuleAction::StylePack { pack } => {
            style_pack_picker(ui, ("rule-pack", rule_id, i), pack);
        }
        RuleAction::AmbientPieceVisible { piece, visible } => {
            ui.checkbox(visible, "Show piece");
            piece_picker(ui, ("rule-piece", rule_id, i), piece, ctx);
        }
        RuleAction::CreatureAct { creature, pose } => {
            pet_picker(ui, ("rule-pet", rule_id, i), creature, ctx);
            pose_picker(ui, ("rule-pose", rule_id, i), pose);
        }
        RuleAction::EffectMoment { effect } => {
            ui.label("Big moment of");
            moment_picker(ui, ("rule-moment", rule_id, i), effect, ctx);
        }
        _ => {}
    }
}

/// The value a `Change setting` action sends: a number, on or off, or text, with its kind.
fn param_value(ui: &mut egui::Ui, rule_id: &str, i: usize, value: &mut ParamValue) {
    let kind = |v: &ParamValue| match v {
        ParamValue::Number(_) => "Number",
        ParamValue::Bool(_) => "On or off",
        ParamValue::Text(_) => "Text",
    };
    let mut chosen = kind(value);
    egui::ComboBox::from_id_salt(("rule-param-kind", rule_id, i))
        .selected_text(chosen)
        .width(80.0)
        .show_ui(ui, |ui| {
            for k in ["Number", "On or off", "Text"] {
                ui.selectable_value(&mut chosen, k, k);
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Setting type"));
    if chosen != kind(value) {
        *value = match chosen {
            "On or off" => ParamValue::Bool(value.as_bool().unwrap_or(true)),
            "Text" => ParamValue::Text(String::new()),
            _ => ParamValue::Number(value.as_f64().unwrap_or(0.0)),
        };
    }
    match value {
        ParamValue::Number(v) => {
            ui.add(egui::DragValue::new(v).speed(0.05))
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Value"));
        }
        ParamValue::Bool(b) => {
            ui.checkbox(b, "Turn on");
        }
        ParamValue::Text(t) => {
            let lbl = ui.label("Text");
            ui.add(egui::TextEdit::singleline(t).desired_width(90.0))
                .labelled_by(lbl.id);
        }
    }
}

pub(super) fn webhook_guide_body(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let remote = editor.remote_plain_base_url();
    let notify_token = editor
        .remote
        .as_ref()
        .map(lumap_control::web::RemoteServer::notify_token);
    if let Some(url) = &remote {
        ui.label(
            RichText::new(format!("POST {url}/api/notify"))
                .monospace()
                .small(),
        );
        ui.label(
            RichText::new("Send the notify-only key in Authorization: Bearer or X-Notify-Token:")
                .weak()
                .small(),
        );
        if let Some(tok) = notify_token {
            if ui
                .small_button("Copy notify key")
                .on_hover_text(
                    "Copies a key that can only send notifications, not control the room.",
                )
                .clicked()
            {
                ui.ctx().copy_text(tok);
            }
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Start phone remote to accept HTTP messages:")
                    .weak()
                    .small(),
            );
            if ui.small_button("Start remote address").clicked() {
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
        RichText::new(r#"{"kind":"alert","title":"Build ready","body":"Controller will vibrate"}"#)
            .monospace()
            .small()
            .color(crate::theme::MUTED),
    );
    ui.label(
        RichText::new("OSC: send any text to /notify/alert or /notify/doorbell")
            .weak()
            .small(),
    );
}

/// What a recent notification says after its app's name. An app that may show its name only
/// has that name for a title and no words: the name is said once, not twice in a row.
fn recent_line(topic: &str, title: &str, body: &str) -> Option<String> {
    match (title == topic || title.is_empty(), body.is_empty()) {
        (true, true) => None,
        (true, false) => Some(body.to_string()),
        (false, true) => Some(title.to_string()),
        (false, false) => Some(format!("{title} - {body}")),
    }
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
            if let Some(line) = recent_line(&rec.topic, &rec.title, &rec.body) {
                ui.label(RichText::new(line).small());
            }
            crate::theme::pill_tone(
                ui,
                &count(rec.fired_rules, "rule"),
                if rec.fired_rules > 0 {
                    crate::theme::PillTone::Signal
                } else {
                    crate::theme::PillTone::Neutral
                },
            );
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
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
                    egui::ScrollArea::vertical().show(ui, |ui| card(ui, ed, st, ac));
                });
            h.run();
            h.get_by_label("Keep it: sun_evening").click();
            h.run();
            h.get_by_label_contains("Try it: ").click();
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

    #[test]
    fn three_clicks_creates_sunset_automation_from_empty_card_and_try_it_restores_byte_for_byte() {
        use egui_kittest::kittest::NodeT;
        use lumap_core::rules::RuleTrigger;
        use lumap_session::state::rule_tries::{NOT_IN_A_SHOW, PUT_BACK_FOR};

        let mut editor = Editor::new(demo_project(), None);
        let before_toml = toml::to_string(&editor.project).unwrap();
        let mut state = PanelState::default();
        let mut actions = Actions::default();

        // Click 1 & 2: open empty card, check no jargon/arrows, and press Try it on the sunset card.
        {
            let ed = &mut editor;
            let st = &mut state;
            let ac = &mut actions;
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(460.0, 820.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| card(ui, ed, st, ac));
                });
            h.run();

            // At most 4 starter cards; no camera/battery cards; no arrows, "topic", or "*".
            let try_count = h.query_all_by_label_contains("Try it: ").count();
            assert!(
                (1..=4).contains(&try_count),
                "expected at most 4 starter cards, got {try_count}"
            );
            assert!(h.query_by_label("Try it: welcome_back").is_none());
            assert!(h.query_by_label("Try it: battery_low").is_none());
            for node in h.root().children_recursive() {
                if let Some(lbl) = node.accesskit_node().label() {
                    assert!(!lbl.contains("->"), "arrow in label {lbl:?}");
                    assert!(!lbl.contains('*'), "asterisk in label {lbl:?}");
                    assert!(
                        !lbl.to_ascii_lowercase().contains("topic"),
                        "jargon 'topic' in label {lbl:?}"
                    );
                }
            }
            assert!(h
                .query_by_label("And when does it end?: night_schedule")
                .is_some());
            assert!(h.query_by_label("More ideas").is_some());
            assert!(h.query_by_label("Connect other things").is_some());

            // Click 1: Try it on the sunset card.
            h.get_by_label("Try it: sun_evening").click();
            h.run();
            assert!(h.query_by_label("Put it back: sun_evening").is_some());
        }

        assert!(
            editor.ambient.asked_for(),
            "sunset scene turned on for real"
        );
        assert!(editor.project.rules.is_empty(), "not kept yet");

        // Ten seconds later, everything is put back byte-for-byte identical.
        let future = std::time::Instant::now() + PUT_BACK_FOR + std::time::Duration::from_secs(1);
        assert!(editor.tick_rule_tries(future));
        assert!(!editor.ambient.asked_for());
        assert_eq!(toml::to_string(&editor.project).unwrap(), before_toml);

        // Click 2: Keep it creates the enabled sunset automation and explains what & when next.
        {
            let ed = &mut editor;
            let st = &mut state;
            let ac = &mut actions;
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(460.0, 820.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| card(ui, ed, st, ac));
                });
            h.run();
            h.get_by_label("Keep it: sun_evening").click();
            h.run();
            assert!(h
                .query_all_by_label_contains("Kept: When the sun sets, put up the evening scene")
                .next()
                .is_some());
        }

        assert_eq!(editor.project.rules.len(), 1);
        let rule_id = editor.project.rules[0].id.clone();
        assert!(editor.project.rules[0].enabled);
        assert_eq!(
            editor.project.rules[0].trigger,
            RuleTrigger::SunEvent {
                event: "sunset".into()
            }
        );

        // In show mode, Try it is refused with a plain sentence.
        editor.enter_show_mode();
        assert_eq!(
            editor.try_rule(&rule_id, 1.0, std::time::Instant::now()),
            Err(NOT_IN_A_SHOW.into())
        );
    }

    #[test]
    fn the_card_reads_as_a_sentence_with_a_trace_and_edits_cooldown_and_conditions() {
        let mut editor = Editor::new(demo_project(), None);
        editor.add_starter_rule("sunset_evening");
        let mut state = PanelState::default();
        let mut actions = Actions::default();
        {
            let ed = &mut editor;
            let st = &mut state;
            let ac = &mut actions;
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(520.0, 900.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| card(ui, ed, st, ac));
                });
            h.run();
            assert!(h.query_by_label("WHEN").is_some());
            assert!(h.query_by_label("At sunset").is_some());
            assert!(h.query_by_label("THEN DO").is_some());
            assert!(h
                .query_by_label("Live trace: Waiting: not triggered yet")
                .is_some());
            h.get_by_label_contains("Try it: ").click();
            h.run();
            h.get_by_label("Cooldown 5 s for sunset_evening").click();
            h.run();
            h.get_by_label("Change: Sunset -> Evening scene").click();
            h.run();
            h.get_by_label("+ If after sunset").click();
            h.run();
        }
        let rule = &editor.project.rules[0];
        let trace = editor.rules.engine.trace(&rule.id).unwrap();
        assert!(trace.outcome.fired(), "{trace:?}");
        assert!(trace.line(0.0).starts_with("Fired just now"));
        assert!((rule.cooldown_seconds - 5.0).abs() < 1e-9);
        assert_eq!(
            rule.conditions,
            vec![lumap_core::rules::RuleCondition::SunIs { up: false }]
        );
    }

    #[test]
    fn a_recent_notification_names_its_app_once() {
        // An app that may show its name only: the tag before the line is all there is to say.
        assert_eq!(recent_line("Chatter", "Chatter", ""), None);
        assert_eq!(recent_line("Chatter", "", ""), None);
        assert_eq!(
            recent_line("Chatter", "Chatter", "See you there").as_deref(),
            Some("See you there")
        );
        assert_eq!(recent_line("Chatter", "Sam", "").as_deref(), Some("Sam"));
        assert_eq!(
            recent_line("Chatter", "Sam", "See you there").as_deref(),
            Some("Sam - See you there")
        );
    }

    #[test]
    fn every_trigger_kind_has_a_default_and_a_place_in_the_combo() {
        use super::super::rules_lanes::{
            default_trigger_for_index, hint, trigger_kind_index, TRIGGER_KINDS,
        };
        let ctx = RulePickContext::from_project(&demo_project());
        let mut labels = std::collections::HashSet::new();
        for i in 0..TRIGGER_KINDS {
            let t = default_trigger_for_index(i, &ctx);
            assert_eq!(trigger_kind_index(&t), i);
            assert!(labels.insert(t.kind_label()), "{} twice", t.kind_label());
        }
        assert!(!hint(&lumap_core::rules::RuleTrigger::RoomActive).is_empty());
        assert!(hint(&lumap_core::rules::RuleTrigger::WifiLost).contains("Wi-Fi"));
        assert!(hint(&lumap_core::rules::RuleTrigger::GamepadShake).contains("shaken"));
        let cue = lumap_core::rules::RuleTrigger::CueGo { cue: String::new() };
        assert!(hint(&cue).contains("does not count"));
    }
}
