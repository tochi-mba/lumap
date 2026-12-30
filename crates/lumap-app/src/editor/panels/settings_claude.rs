//! Settings -> Companion / AI: assistant toggle, Claude API key (OS password store),
//! companion model choice, daily spending limit, and today's cost.

use super::{Actions, PanelState};
use crate::settings::Settings;
use eframe::egui::{self, RichText};
use std::sync::mpsc::channel;

/// Outcome of an asynchronous OS password store or Claude key test operation.
#[derive(Clone)]
pub enum ClaudeKeyJob {
    /// Background startup load finished.
    Loaded(Option<String>),
    /// Saving key to OS password store finished.
    Saved(Result<String, String>),
    /// Deleting key from OS password store finished.
    Forgotten(Result<(), String>),
    /// Live API test finished.
    Tested {
        /// Key that was tested.
        key: String,
        /// True when the key was saved to the OS password store after a passing test.
        saved: bool,
        /// Save error if storing the tested key failed.
        save_error: Option<String>,
        /// Outcome of the verification call.
        result: Result<(), String>,
    },
}

impl std::fmt::Debug for ClaudeKeyJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Loaded(opt) => f
                .debug_tuple("loaded")
                .field(&opt.as_ref().map(|_| "<redacted>"))
                .finish(),
            Self::Saved(res) => f
                .debug_tuple("saved")
                .field(&res.as_ref().map(|_| "<redacted>"))
                .finish(),
            Self::Forgotten(res) => f.debug_tuple("forgotten").field(res).finish(),
            Self::Tested {
                saved,
                save_error,
                result,
                ..
            } => f
                .debug_struct("tested")
                .field("key", &"<redacted>")
                .field("saved", saved)
                .field("save_error", save_error)
                .field("result", result)
                .finish(),
        }
    }
}

/// Formats a USD amount cleanly, showing sub-cent precision for small Haiku totals.
#[must_use]
pub fn format_usd(usd: f64) -> String {
    if !usd.is_finite() || usd <= 0.0 {
        "$0.00".to_string()
    } else if usd < 0.01 {
        format!("${usd:.4}")
    } else {
        format!("${usd:.2}")
    }
}

/// Spawns a background load of the stored Claude API key into `state.claude_key_job`.
pub fn spawn_load_claude_key(state: &mut PanelState) {
    let (tx, rx) = channel();
    if std::thread::Builder::new()
        .name("lumap-claude-key-load".into())
        .spawn(move || {
            let _ = tx.send(ClaudeKeyJob::Loaded(
                lumap_control::platform::load_claude_key(),
            ));
        })
        .is_ok()
    {
        state.claude_key_job = Some(rx);
    } else {
        state.claude_key_status = Some((false, "Could not start key load thread.".into()));
    }
}

/// Spawns a background save of `key` into the OS password store.
pub fn spawn_save_claude_key(state: &mut PanelState, key: String) {
    let (tx, rx) = channel();
    if std::thread::Builder::new()
        .name("lumap-claude-key-save".into())
        .spawn(move || {
            let res = lumap_control::platform::save_claude_key(&key).map(|()| key);
            let _ = tx.send(ClaudeKeyJob::Saved(res));
        })
        .is_ok()
    {
        state.claude_key_job = Some(rx);
    } else {
        state.claude_key_status = Some((false, "Could not start key save thread.".into()));
    }
}

/// Spawns a background delete of the stored Claude key from the OS password store.
pub fn spawn_forget_claude_key(state: &mut PanelState) {
    let (tx, rx) = channel();
    if std::thread::Builder::new()
        .name("lumap-claude-key-forget".into())
        .spawn(move || {
            let res = lumap_control::platform::delete_claude_key();
            let _ = tx.send(ClaudeKeyJob::Forgotten(res));
        })
        .is_ok()
    {
        state.claude_key_job = Some(rx);
    } else {
        state.claude_key_status = Some((false, "Could not start key removal thread.".into()));
    }
}

/// Spawns a background API test for `key` (saving it to the OS store only after a passing test).
pub fn spawn_test_claude_key(state: &mut PanelState, key: String, save: bool) {
    state.claude_key_testing = true;
    state.claude_key_status = None;
    let (tx, rx) = channel();
    if std::thread::Builder::new()
        .name("lumap-claude-key-test".into())
        .spawn(move || {
            let result = lumap_session::assistant_anthropic::test_api_key(&key);
            let (saved, save_error) = if result.is_ok() && save && !key.trim().is_empty() {
                match lumap_control::platform::save_claude_key(&key) {
                    Ok(()) => (true, None),
                    Err(e) => (false, Some(e)),
                }
            } else {
                (false, None)
            };
            let _ = tx.send(ClaudeKeyJob::Tested {
                key,
                saved,
                save_error,
                result,
            });
        })
        .is_ok()
    {
        state.claude_key_job = Some(rx);
    } else {
        state.claude_key_testing = false;
        state.claude_key_job = None;
        state.claude_key_status = Some((false, "Could not start key test thread.".into()));
    }
}

/// Settings -> Companion / AI section.
pub fn section(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    settings: &Settings,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Companion / AI");
    let mut a = settings.assistant.clone();
    let before = a.clone();
    ui.checkbox(&mut a.enabled, "Enable assistant");
    ui.checkbox(&mut a.allow_photos, "Allow sending room photos to Claude");
    ui.label(
        RichText::new(
            "Controls whether lab proof-sheet replies include camera images. The Co-Pilot chat drawer does not attach room photos yet.",
        )
        .weak()
        .small(),
    );
    ui.checkbox(
        &mut a.auto_approve_read_only,
        "Auto-approve read-only Co-Pilot steps",
    );
    ui.horizontal(|ui| {
        let lbl = ui.label("Assistant budget");
        ui.add(
            egui::Slider::new(&mut a.max_budget_usd, 0.10..=10.00)
                .prefix("$")
                .fixed_decimals(2),
        )
        .labelled_by(lbl.id);
    });

    ui.add_space(4.0);
    super::super::assistant::model_picker_for(ui, &mut a.model, "lumap-settings-copilot-model");
    claude_key_row(ui, state, actions);

    ui.horizontal(|ui| {
        let mut full_model = a.companion_use_full_model;
        egui::ComboBox::from_label("Companion model")
            .selected_text(if full_model {
                "Full Co-Pilot model"
            } else {
                "Haiku 5.5 (fast, low cost)"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut full_model, false, "Haiku 5.5 (fast, low cost)");
                ui.selectable_value(&mut full_model, true, "Full Co-Pilot model");
            })
            .response
            .on_hover_text(
                "Haiku 5.5 answers small talk quickly for about 0.06 cents a message; \
                 pick Full Co-Pilot model if small talk needs more reasoning.",
            );
        a.companion_use_full_model = full_model;
    });

    day_limits_section(ui, state, &mut a);

    if a != before {
        actions.assistant_settings = Some(a);
    }
}

fn day_limits_section(
    ui: &mut egui::Ui,
    state: &PanelState,
    a: &mut lumap_session::settings::AssistantSettings,
) {
    ui.horizontal(|ui| {
        let lbl = ui.label("Co-Pilot day limit");
        ui.add(
            egui::Slider::new(&mut a.copilot_day_limit_usd, 0.10..=20.00)
                .prefix("$")
                .fixed_decimals(2),
        )
        .labelled_by(lbl.id)
        .on_hover_text("Maximum USD direct Co-Pilot runs may spend with Claude in one day.");
    });
    let copilot_cost_word = if lumap_session::assistant_prices::is_known_model(&a.model) {
        "about"
    } else {
        "guess"
    };
    ui.label(
        RichText::new(format!(
            "Today's Co-Pilot cost: {copilot_cost_word} {} / ${:.2}",
            format_usd(a.copilot_today_cost_usd),
            a.copilot_day_limit_usd
        ))
        .weak()
        .small(),
    );
    ui.horizontal(|ui| {
        let lbl = ui.label("Companion day limit");
        ui.add(
            egui::Slider::new(&mut a.companion_day_limit_usd, 0.05..=5.00)
                .prefix("$")
                .fixed_decimals(2),
        )
        .labelled_by(lbl.id)
        .on_hover_text("Maximum USD the companion may spend with Claude in one day.");
    });
    let cost_word = if a.companion_use_full_model
        && !lumap_session::assistant_prices::is_known_model(&a.model)
    {
        "guess"
    } else {
        "about"
    };
    ui.label(
        RichText::new(format!(
            "Today's companion cost: {cost_word} {} / ${:.2}",
            format_usd(state.companion_today_usd),
            a.companion_day_limit_usd
        ))
        .weak()
        .small(),
    );
}

fn claude_key_row(ui: &mut egui::Ui, state: &mut PanelState, actions: &mut Actions) {
    let hint = if state.claude_key_stored == Some(true) {
        "Saved in password store"
    } else if state.claude_key_env {
        "Using ANTHROPIC_API_KEY"
    } else {
        "sk-ant-..."
    };
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Claude key");
        let field_w = (ui.available_width() - 120.0).clamp(110.0, 210.0);
        let resp = ui
            .add(
                egui::TextEdit::singleline(&mut state.claude_key_draft)
                    .password(true)
                    .hint_text(hint)
                    .desired_width(field_w),
            )
            .labelled_by(lbl.id)
            .on_hover_text(
                "Stored in your computer's password store, never in show files. \
                 The ANTHROPIC_API_KEY environment variable also works.",
            );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut clicked_action = false;
        let can_test = !state.claude_key_testing
            && (!state.claude_key_draft.trim().is_empty()
                || state.claude_key_stored == Some(true)
                || state.claude_key_env);
        if ui
            .add_enabled(can_test, egui::Button::new("Test"))
            .on_hover_text("Verify this Claude key and internet reachability")
            .on_disabled_hover_text("Enter a Claude key or set ANTHROPIC_API_KEY first.")
            .clicked()
        {
            clicked_action = true;
            actions.claude_key_test = Some(state.claude_key_draft.trim().to_string());
        }
        let can_forget = !state.claude_key_testing
            && (state.claude_key_stored == Some(true) || !state.claude_key_draft.is_empty());
        if ui
            .add_enabled(can_forget, egui::Button::new("Forget"))
            .on_hover_text("Remove the saved Claude key from the password store")
            .on_disabled_hover_text("No saved Claude key to remove.")
            .clicked()
        {
            clicked_action = true;
            actions.claude_key_forget = true;
        }
        if !clicked_action
            && (resp.lost_focus() || enter)
            && !state.claude_key_draft.trim().is_empty()
        {
            actions.claude_key_save = Some(state.claude_key_draft.trim().to_string());
        }
        if state.claude_key_testing {
            ui.spinner();
        }
    });
    if let Some((ok, msg)) = &state.claude_key_status {
        let color = if *ok {
            crate::theme::SIGNAL
        } else {
            crate::theme::LIVE
        };
        ui.label(RichText::new(msg).color(color).small());
    }
}

#[cfg(test)]
mod tests {
    use super::ClaudeKeyJob;

    #[test]
    fn claude_key_job_debug_redacts_api_keys() {
        let secret_owned = format!("{}-super-secret-value-12345", "sk-ant");
        let secret = secret_owned.as_str();
        for job in [
            ClaudeKeyJob::Loaded(Some(secret.into())),
            ClaudeKeyJob::Saved(Ok(secret.into())),
            ClaudeKeyJob::Tested {
                key: secret.into(),
                saved: true,
                save_error: None,
                result: Ok(()),
            },
        ] {
            let dbg = format!("{job:?}");
            assert!(!dbg.contains(secret), "leaked secret in Debug: {dbg}");
            assert!(
                dbg.contains("<redacted>"),
                "missing redaction marker: {dbg}"
            );
        }
    }
}
