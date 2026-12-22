//! Smart Home & outbound/inbound webhook configuration panel inside Step 4 (Show).

use super::super::super::Editor;
use eframe::egui::{self, RichText};

#[derive(Clone)]
struct SmartHomeTestJob {
    state: std::sync::Arc<std::sync::Mutex<Option<Result<String, String>>>>,
}

pub(super) fn smart_home_card(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.label(
        RichText::new(
            "Connect Home Assistant or local webhooks on your home network to trigger lights, \
             scenes, and room automations.",
        )
        .weak()
        .small(),
    );
    smart_home_targets_section(ui, editor);
    super::smart_home_calls::section(ui, editor);
    smart_home_inbound_section(ui, editor);
    smart_home_advanced_section(ui, editor);
}

fn smart_home_targets_section(ui: &mut egui::Ui, editor: &mut Editor) {
    crate::theme::section_header(ui, "Home Assistant & outbound webhooks");
    let targets: Vec<_> = editor
        .project
        .smart_home
        .targets
        .iter()
        .filter_map(|t| editor.smart_home_target_here(&t.id))
        .collect();
    let allow_non_lan = editor.project.smart_home.allow_non_lan;
    if targets.is_empty() {
        crate::theme::empty_state(
            ui,
            "No smart home targets yet",
            "Connect Home Assistant (for example http://homeassistant.local:8123) or a local webhook receiver.",
        );
    }
    let mut updated = None;
    let mut commit_edit = false;
    let mut remove_id = None;
    for target in &targets {
        let mut edited = target.clone();
        let mut removed = false;
        let mut lost_focus = false;
        smart_home_target_row(
            ui,
            editor,
            &mut edited,
            allow_non_lan,
            &mut removed,
            &mut lost_focus,
        );
        if removed {
            remove_id = Some(target.id.clone());
        } else if edited != *target {
            updated = Some(edited);
            commit_edit |= lost_focus;
        } else if lost_focus {
            commit_edit = true;
        }
        ui.add_space(4.0);
    }
    if let Some(id) = remove_id {
        editor.remove_smart_home_target(&id);
    } else if let Some(target) = updated {
        super::smart_home_calls::edit_target(ui.ctx(), editor, commit_edit, target);
    } else if commit_edit {
        // The last key was typed on an earlier frame: what was typed is kept now.
        for target in targets {
            super::smart_home_calls::edit_target(ui.ctx(), editor, true, target);
        }
        editor.commit();
    }
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "+ Add Home Assistant")
            .on_hover_text("Add a local Home Assistant server")
            .clicked()
        {
            super::smart_home_calls::add_target(
                ui.ctx(),
                editor,
                lumap_core::smart_home::SmartHomeTarget {
                    id: "home_assistant".into(),
                    name: "Home Assistant".into(),
                    url: "http://homeassistant.local:8123".into(),
                    bearer_token: String::new(),
                    is_home_assistant: true,
                },
            );
        }
        if ui
            .button("+ Add webhook")
            .on_hover_text("Add a generic local JSON webhook destination")
            .clicked()
        {
            super::smart_home_calls::add_target(
                ui.ctx(),
                editor,
                lumap_core::smart_home::SmartHomeTarget {
                    id: "webhook".into(),
                    name: "Local webhook".into(),
                    url: "http://127.0.0.1:1880/lumap".into(),
                    bearer_token: String::new(),
                    is_home_assistant: false,
                },
            );
        }
    });
}

fn smart_home_target_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    target: &mut lumap_core::smart_home::SmartHomeTarget,
    allow_non_lan: bool,
    removed: &mut bool,
    commit: &mut bool,
) {
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let target_id = target.id.clone();
            ui.push_id(("smart-home-target", &target_id), |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(lumap_session::state::private_here::plain_name(
                            target.display_name(),
                        ))
                        .strong(),
                    );
                    crate::theme::pill_tone(
                        ui,
                        if target.is_home_assistant {
                            "Home Assistant"
                        } else {
                            "Webhook"
                        },
                        crate::theme::PillTone::Neutral,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let del = crate::theme::danger_button(ui, "Remove");
                        let del_label = format!("Remove smart home target {}", target.id);
                        del.widget_info(move || {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, del_label.clone())
                        });
                        if del.clicked() {
                            *removed = true;
                        }
                    });
                });
                if smart_home_target_fields(ui, target, allow_non_lan, commit) {
                    editor.typing_an_address();
                }
                super::smart_home_calls::token_row(ui, editor, target);
                smart_home_test_controls(ui, editor, target, allow_non_lan);
            });
        });
}

/// The fields of a target. True while its address has the keyboard.
fn smart_home_target_fields(
    ui: &mut egui::Ui,
    target: &mut lumap_core::smart_home::SmartHomeTarget,
    allow_non_lan: bool,
    commit: &mut bool,
) -> bool {
    let mut typing = false;
    let field_w = (ui.available_width() - 12.0).clamp(120.0, 260.0);
    ui.horizontal_wrapped(|ui| {
        ui.label("Target name");
        let r = ui.add(egui::TextEdit::singleline(&mut target.name).desired_width(field_w));
        *commit |= r.lost_focus();
        let a11y = format!("Target name {}", target.id);
        r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::TextInput, true, a11y.clone()));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Home Assistant / hub address");
        let r = ui.add(
            egui::TextEdit::singleline(&mut target.url)
                .desired_width(field_w)
                .hint_text("http://homeassistant.local:8123"),
        );
        *commit |= r.lost_focus();
        typing |= r.has_focus();
        let a11y = format!("Home Assistant address {}", target.id);
        r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::TextInput, true, a11y.clone()));
    });
    if lumap_control::webhook::is_metadata_url(&target.url) {
        crate::theme::notice(
            ui,
            "Blocked: cloud metadata addresses are never allowed.",
            crate::theme::Notice::Wrong,
        );
    } else if !target.url.trim().is_empty()
        && !lumap_control::webhook::is_lan_url(&target.url, allow_non_lan)
    {
        crate::theme::notice(
            ui,
            "Blocked: only local network addresses are allowed unless you enable the override below.",
            crate::theme::Notice::Careful,
        );
    }
    let ha_r = crate::theme::toggle(
        ui,
        &mut target.is_home_assistant,
        "Home Assistant service call (/api/services)",
    );
    if ha_r.changed() {
        *commit = true;
    }
    typing
}

fn smart_home_test_controls(
    ui: &mut egui::Ui,
    editor: &Editor,
    target: &lumap_core::smart_home::SmartHomeTarget,
    allow_non_lan: bool,
) {
    let key = ui.make_persistent_id(("lumap-smart-home-test", &target.id));
    let job = ui.ctx().data(|d| d.get_temp::<SmartHomeTestJob>(key));
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Test connection")
            .on_hover_text("Checks this hub in the background without stalling your show")
            .clicked()
            // It calls the address with the token kept here.
            && !crate::editor::web_page_ui::refuse_all_but_a_person(ui.ctx())
        {
            let state = std::sync::Arc::new(std::sync::Mutex::new(None));
            let state_bg = std::sync::Arc::clone(&state);
            let cloned = editor.with_token_here(target.clone());
            let _ = std::thread::Builder::new()
                .name("lumap-smart-home-test".into())
                .spawn(move || {
                    let res = lumap_control::webhook::test_connection(&cloned, allow_non_lan);
                    if let Ok(mut guard) = state_bg.lock() {
                        *guard = Some(res);
                    }
                });
            ui.ctx()
                .data_mut(|d| d.insert_temp(key, SmartHomeTestJob { state }));
        }
        if let Some(active) = job {
            let snapshot = active.state.lock().ok().and_then(|g| g.clone());
            match snapshot {
                None => {
                    ui.spinner();
                    crate::theme::pill_tone(ui, "Testing...", crate::theme::PillTone::Neutral);
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(80));
                }
                Some(Ok(msg)) => {
                    crate::theme::pill_tone(ui, &msg, crate::theme::PillTone::Signal);
                }
                Some(Err(err)) => {
                    crate::theme::pill_tone(ui, "Failed", crate::theme::PillTone::Danger);
                    crate::theme::fault(ui, RichText::new(err).small());
                }
            }
        } else if let Some((ok, msg, _)) = editor.rules.webhook_status.get(&target.id) {
            crate::theme::pill_tone(
                ui,
                msg,
                if *ok {
                    crate::theme::PillTone::Signal
                } else {
                    crate::theme::PillTone::Danger
                },
            );
        }
    });
}

fn smart_home_inbound_section(ui: &mut egui::Ui, editor: &mut Editor) {
    crate::theme::section_header(ui, "Inbound webhooks (/api/hook)");
    let hooks = editor.project.smart_home.inbound_hooks.clone();
    let base_url = editor.remote_plain_base_url();
    if hooks.is_empty() {
        crate::theme::empty_state(
            ui,
            "No inbound webhooks yet",
            "Add an inbound webhook so Home Assistant or scripts can trigger lumap rules via local POST.",
        );
    }
    let mut updated = None;
    let mut commit_edit = false;
    let mut remove_id = None;
    for hook in &hooks {
        let mut edited = hook.clone();
        let mut removed = false;
        let mut lost_focus = false;
        smart_home_inbound_row(
            ui,
            &mut edited,
            base_url.as_deref(),
            &mut removed,
            &mut lost_focus,
        );
        if removed {
            remove_id = Some(hook.id.clone());
        } else if edited != *hook {
            updated = Some(edited);
            commit_edit |= lost_focus;
        } else if lost_focus {
            commit_edit = true;
        }
        ui.add_space(4.0);
    }
    if let Some(id) = remove_id {
        editor.remove_inbound_hook(&id);
    } else if let Some(hook) = updated {
        editor.update_inbound_hook_live(commit_edit, hook);
    } else if commit_edit {
        editor.commit();
    }
    if ui
        .button("+ Add inbound webhook")
        .on_hover_text("Create a local /api/hook/<id> trigger endpoint with its own random secret")
        .clicked()
    {
        // The session gives the new hook a random secret; it is never left open.
        editor.add_inbound_hook(lumap_core::smart_home::InboundHookConfig {
            id: "doorbell".into(),
            name: "Doorbell".into(),
            secret: String::new(),
        });
    }
}

/// What a hook with no secret says on its card: it answers nobody until one is set.
const HOOK_OFF_WITHOUT_SECRET: &str = "No secret: off until you set one";

fn smart_home_inbound_row(
    ui: &mut egui::Ui,
    hook: &mut lumap_core::smart_home::InboundHookConfig,
    base_url: Option<&str>,
    removed: &mut bool,
    commit: &mut bool,
) {
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let hook_id = hook.id.clone();
            ui.push_id(("inbound-hook", &hook_id), |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(hook.display_name()).strong());
                    ui.label(
                        RichText::new(format!("/api/hook/{}", hook.id))
                            .monospace()
                            .small(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let del = crate::theme::danger_button(ui, "Remove");
                        let del_label = format!("Remove inbound webhook {}", hook.id);
                        del.widget_info(move || {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, del_label.clone())
                        });
                        if del.clicked() {
                            *removed = true;
                        }
                    });
                });
                let field_w = (ui.available_width() - 12.0).clamp(120.0, 240.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Hook name");
                    let r =
                        ui.add(egui::TextEdit::singleline(&mut hook.name).desired_width(field_w));
                    *commit |= r.lost_focus();
                    let a11y = format!("Hook name {}", hook.id);
                    r.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::TextInput, true, a11y.clone())
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Shared secret (kept private)");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut hook.secret)
                            .password(true)
                            .desired_width(field_w)
                            .hint_text("Required: Bearer / X-Webhook-Secret"),
                    );
                    *commit |= r.lost_focus();
                    let a11y = format!("Shared secret {}", hook.id);
                    r.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::PasswordInput, true, a11y.clone())
                    });
                    if hook.has_secret() {
                        crate::theme::pill_tone(
                            ui,
                            "Secret saved (hidden)",
                            crate::theme::PillTone::Signal,
                        );
                        copy_secret_button(ui, hook);
                    } else {
                        crate::theme::pill_tone(
                            ui,
                            HOOK_OFF_WITHOUT_SECRET,
                            crate::theme::PillTone::Warning,
                        );
                    }
                });
                if let Some(base) = base_url {
                    let url = format!("{base}/api/hook/{}", hook.id);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("POST {url}")).monospace().small());
                        let copy_r = ui
                            .small_button("Copy webhook URL")
                            .on_hover_text("Copies the webhook URL without any secret");
                        let a11y = format!("Copy webhook URL {}", hook.id);
                        copy_r.widget_info(move || {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, a11y.clone())
                        });
                        if copy_r.clicked() {
                            ui.ctx().copy_text(url);
                        }
                    });
                }
            });
        });
}

/// **Copy secret**: the hidden secret onto the clipboard, so the owner can give it to whatever
/// calls the hook (a new hook's secret is made at random and never shown).
fn copy_secret_button(ui: &mut egui::Ui, hook: &lumap_core::smart_home::InboundHookConfig) {
    let r = ui
        .small_button("Copy secret")
        .on_hover_text("Copies this hook's secret to give to the device or service that calls it");
    let a11y = format!("Copy secret {}", hook.id);
    r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, a11y.clone()));
    if r.clicked() {
        ui.ctx().copy_text(hook.secret.clone());
    }
}

fn smart_home_advanced_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(4.0);
    egui::CollapsingHeader::new("Advanced network settings")
        .id_salt("lumap-smart-home-advanced")
        .default_open(editor.project.smart_home.allow_non_lan)
        .show(ui, |ui| {
            let mut allow = editor.project.smart_home.allow_non_lan;
            if crate::theme::toggle(
                ui,
                &mut allow,
                "Allow internet addresses outside my home network",
            )
            .changed()
            {
                editor.set_smart_home_allow_non_lan(allow);
            }
            crate::theme::notice(
                ui,
                "Only enable if you intentionally connect to a remote hub. Cloud metadata addresses remain blocked.",
                crate::theme::Notice::Careful,
            );
        });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod smart_home_ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;

    #[test]
    fn kittest_adds_edits_and_removes_smart_home_target() {
        let mut editor = Editor::new(demo_project(), None);
        {
            let ed = &mut editor;
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(460.0, 760.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| smart_home_card(ui, ed));
                });
            h.run();
            assert!(h.query_by_label("No smart home targets yet").is_some());
            h.get_by_label("+ Add Home Assistant").click();
            h.run();
            assert!(h.query_by_label("Test connection").is_some());
            h.get_by_label("Remove smart home target home_assistant")
                .click();
            h.run();
        }
        assert!(editor.project.smart_home.targets.is_empty());
        assert!(editor.undo());
        assert_eq!(editor.project.smart_home.targets.len(), 1);
    }
    #[test]
    fn a_new_inbound_hooks_secret_can_be_copied_to_give_to_the_sender() {
        let mut editor = Editor::new(demo_project(), None);
        let copied = {
            let ed = &mut editor;
            let mut themed = false;
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(460.0, 900.0))
                .build_ui(move |ui| {
                    if !themed {
                        crate::theme::apply(ui.ctx());
                        themed = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| smart_home_card(ui, ed));
                });
            h.run();
            h.get_by_label("+ Add inbound webhook").click();
            h.run();
            h.get_by_label("Copy secret doorbell").click();
            h.step();
            let copied = h
                .output()
                .platform_output
                .commands
                .iter()
                .find_map(|c| match c {
                    egui::OutputCommand::CopyText(t) => Some(t.clone()),
                    _ => None,
                });
            copied
        };
        let secret = editor.project.smart_home.inbound_hooks[0].secret.clone();
        assert!(!secret.is_empty());
        assert_eq!(copied.as_deref(), Some(secret.as_str()));
    }
}
