//! The Companion Studio: the AI Companion card's settings in four tabs, each a step further
//! (how it looks, where it goes, what it hears and sees, how an AI plugs in). The tab is kept
//! in `CompanionUiState` (the canvas state), so selecting something on the canvas never changes it.

use super::super::super::Editor;
use super::super::{missing, Actions, PanelState};
use eframe::egui::{self, RichText, Sense, Stroke, Vec2};
use lumap_core::companion::privacy::{effective_wake_word, EarsGate, VoiceModelStage};
use lumap_core::companion::PrivacyTier;
use lumap_session::state::companion_mic::{EarsSnapshot, VOICE_DOWNLOAD_TOTAL_MB};

/// The studio's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudioTab {
    /// Face, mood, size and the animated rig.
    #[default]
    Appearance,
    /// Where it stands, what it avoids, the surfaces it may use.
    Presence,
    /// Speech, the microphone, privacy and the AI's view.
    Voice,
    /// The API and MCP server, client set-up and the SDK.
    Connect,
}

impl StudioTab {
    /// Every tab, in order.
    pub const ALL: [Self; 4] = [Self::Appearance, Self::Presence, Self::Voice, Self::Connect];

    /// Tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance & Rig",
            Self::Presence => "Presence & Boundaries",
            Self::Voice => "Voice & Senses",
            Self::Connect => "Connect AI (MCP & SDK)",
        }
    }
}

/// The tab bar and the open tab.
pub fn studio(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui
            .small_button(
                crate::editor::panels::steps::companion_connect::companion_wizard::WIZARD_TITLE,
            )
            .on_hover_text("Step-by-step setup, from picking a friend to developer tools.")
            .clicked()
        {
            comp_ui.wizard_open = true;
        }
        for tab in StudioTab::ALL {
            if crate::theme::choice(ui, comp_ui.studio_tab == tab, tab.label()).clicked() {
                comp_ui.studio_tab = tab;
            }
        }
    });
    if comp_ui.wizard_open {
        let mut open = comp_ui.wizard_open;
        egui::Window::new(
            crate::editor::panels::steps::companion_connect::companion_wizard::WIZARD_TITLE,
        )
        .id(egui::Id::unique("lumap-companion-wizard-window"))
        .open(&mut open)
        .resizable(true)
        .default_width(520.0)
        .show(ui.ctx(), |ui| {
            crate::editor::panels::steps::companion_connect::companion_wizard::show(
                ui,
                editor,
                state,
                actions,
                &mut comp_ui.wizard,
            );
        });
        comp_ui.wizard_open = open;
    }
    ui.separator();
    match comp_ui.studio_tab {
        StudioTab::Appearance => {
            super::companion_ui::identity_and_avatar_section(ui, editor, actions);
            super::companion_ui::mood_and_size(ui, editor);
            super::companion_rig_ui::rig_section(ui, editor, actions);
        }
        StudioTab::Presence => {
            super::companion_ui::placement_and_moves(ui, editor);
            super::companion_ui::boundaries_section(ui, editor, comp_ui);
            super::companion_vision::surface_policy_section(ui, editor);
        }
        StudioTab::Voice => {
            super::companion_ui::voice_group(ui, editor);
            privacy_section(ui, editor);
            ears_section(ui, editor, comp_ui, actions);
            super::companion_vision::vision_section(ui, editor, comp_ui);
        }
        StudioTab::Connect => {
            egui::CollapsingHeader::new("Developers")
                .id_salt("lumap-companion-developers")
                .default_open(false)
                .show(ui, |ui| {
                    super::companion_connect::connect_tab(ui, editor, state, actions);
                });
        }
    }
}

/// The privacy tier picker's group.
pub const PRIVACY_GROUP: &str = "Privacy";
/// Shown when the settings match no tier.
pub const CUSTOM_TIER: &str = "Custom";
/// Offline voice input section heading.
pub const EARS_GROUP: &str = "Voice input (offline)";
/// Press-and-hold push-to-talk button label.
pub const HOLD_TO_TALK_BUTTON: &str = "Hold to talk";
/// Mode choice for push-to-talk capture.
pub const MODE_HOLD: &str = "Push-to-talk mode";
/// Mode choice for companion wake-name capture.
pub const MODE_WAKE: &str = "Wake-name mode";
/// Switch label for temporary microphone mute.
pub const MUTE_MIC_TOGGLE: &str = "Mute microphone";
/// Checkbox label enabling local microphone capture.
pub const LISTEN_MIC_CHECK: &str = "Listen through microphone";
/// Button label to download optional offline speech models.
pub const DOWNLOAD_VOICE_MODELS: &str = "Download offline voice models (~240 MB)";
/// Button label to stop an active offline speech model download.
pub const STOP_DOWNLOAD_BUTTON: &str = "Stop download";
/// Button label to retry a failed model download.
pub const RETRY_DOWNLOAD_BUTTON: &str = "Retry model download (~240 MB)";
/// Button label to dismiss a persistent ear error notice.
pub const DISMISS_EARS_ERROR: &str = "Dismiss";

/// Legacy group label preserved for existing test assertions.
#[cfg(test)]
pub const MIC_GROUP: &str = "Microphone";
/// Legacy toggle label preserved for existing test assertions.
#[cfg(test)]
pub const TALK_BUTTON: &str = "Talk now";

/// Three privacy tiers over the microphone, camera and vision settings.
fn privacy_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, PRIVACY_GROUP);
    let current = PrivacyTier::of(&editor.project.companion);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for tier in PrivacyTier::ALL {
            if crate::theme::choice(ui, current == Some(tier), tier.label())
                .on_hover_text(tier.says())
                .clicked()
                && current != Some(tier)
            {
                editor.by_consent_control(|e| e.companion_settings(|c| tier.apply(c)));
            }
        }
    });
    let says = current.map_or(
        "Your own mix of microphone, camera and view settings below.",
        PrivacyTier::says,
    );
    let name = current.map_or(CUSTOM_TIER, PrivacyTier::label);
    ui.label(RichText::new(format!("{name}: {says}")).weak().small());
}

fn ears_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    actions: &mut Actions,
) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, EARS_GROUP);
    let snap = editor.ears_snapshot();
    let cfg = editor.project.companion.clone();
    let in_private = PrivacyTier::of(&cfg) == Some(PrivacyTier::Private);

    ears_status_banner(ui, editor, &snap, &cfg);
    ears_controls(ui, editor, &cfg, in_private);
    hold_to_talk_button(ui, editor, comp_ui, actions, &snap, &cfg, in_private);
    if let Some(partial) = &snap.partial {
        ui.label(
            RichText::new(format!("Heard: \"{partial}\""))
                .weak()
                .italics()
                .small(),
        );
    }
    voice_models_section(ui, editor, &snap);
}

fn ears_status_banner(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    snap: &EarsSnapshot,
    cfg: &lumap_core::companion::CompanionConfig,
) {
    if let Some(err) = &snap.error {
        ui.horizontal_wrapped(|ui| {
            crate::theme::notice(ui, err, crate::theme::DANGER);
            if ui.small_button(DISMISS_EARS_ERROR).clicked() {
                editor.clear_ears_error();
            }
        });
    }

    let wake = effective_wake_word(cfg);
    let mic_report = editor.ears_mic_status();
    let status = if mic_report.show_closing_indicator {
        mic_report.message.clone()
    } else if snap.gate != EarsGate::Allowed {
        snap.gate.status_note().to_string()
    } else if snap.listening_now && snap.mic_open {
        let dev = snap.device_name.as_deref().unwrap_or("microphone");
        format!("Listening on {dev}…")
    } else if snap.listening_now {
        if snap.helper_running {
            "Listening held - waiting for microphone to open…".into()
        } else {
            "Hold active - no microphone helper is running yet.".into()
        }
    } else if snap.follow_up_remaining_secs > 0.0 {
        format!(
            "Listening for reply ({:.0} s left)…",
            snap.follow_up_remaining_secs.ceil()
        )
    } else if snap.mic_open {
        if cfg.mic.push_to_talk {
            "Microphone ready - hold \"Hold to talk\" to speak.".into()
        } else {
            format!("Ready - say \"{wake}\" in your first three words.")
        }
    } else if snap.helper_available {
        "Local ear helper ready (microphone opens when listening).".into()
    } else {
        let name = super::companion_tell_ui::companion_display_name(editor);
        format!(
            "No local ear helper (lumap-ears) installed yet. Set LUMAP_STT_CMD or type in Talk to {name} above."
        )
    };

    ui.horizontal_wrapped(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        let c = dot_rect.center();
        if snap.mic_open && snap.listening_now {
            ui.painter().circle_filled(c, 5.0, crate::theme::SIGNAL);
        } else if snap.listening_now || snap.follow_up_remaining_secs > 0.0 {
            ui.painter()
                .circle_stroke(c, 5.0, Stroke::new(1.5, crate::theme::WARNING));
        } else {
            ui.painter()
                .circle_stroke(c, 4.5, Stroke::new(1.2, crate::theme::MUTED));
        }
        ui.label(RichText::new(status).small());
        let level = if snap.mic_open {
            snap.level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        ui.add(
            egui::ProgressBar::new(level)
                .desired_width(68.0)
                .desired_height(8.0),
        );
    });

    if let Some(warn) = mic_report.wrapper_warning {
        ui.label(RichText::new(warn).color(crate::theme::WARNING).small());
    }
    if mic_report.show_closing_indicator {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    if snap.listening_now || snap.follow_up_remaining_secs > 0.0 {
        ui.ctx().request_repaint();
    }
}

/// In the Private tier: what stops the microphone, and the smallest step out of it.
const LEAVE_PRIVATE: (&str, &str, &str) = (
    "Private keeps the microphone off.",
    "Switch to Ask first",
    "Listens only while you hold Talk. The AI then sees the simulated wall, never the camera.",
);

/// While the microphone is muted: the way to talk.
const UNMUTE: (&str, &str, &str) = (
    "The microphone is muted.",
    "Unmute the microphone",
    "Listens again, as you chose above.",
);

fn ears_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &lumap_core::companion::CompanionConfig,
    in_private: bool,
) {
    let mut next = cfg.mic.clone();
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled(
            !in_private,
            egui::Checkbox::new(&mut next.enabled, LISTEN_MIC_CHECK),
        )
        .on_disabled_hover_text("Choose Ask first or Open room to enable microphone input.")
        .on_hover_text("Everything stays on this computer; nothing is sent or written to disk");
        if in_private && missing::fix(ui, editor.show_mode, LEAVE_PRIVATE, "talk to it") {
            let ask = PrivacyTier::AskFirst;
            editor.by_consent_control(|e| e.companion_settings(|c| ask.apply(c)));
        }
    });

    if !in_private {
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(next.enabled, |ui| {
                crate::theme::toggle(ui, &mut next.muted, MUTE_MIC_TOGGLE)
                    .on_hover_text("Stops listening right away and closes the ear helper");
                if crate::theme::choice(ui, next.push_to_talk, MODE_HOLD)
                    .on_hover_text("Counts speech from 0.3 s before press to 0.5 s after release")
                    .clicked()
                {
                    next.push_to_talk = true;
                }
                if crate::theme::choice(ui, !next.push_to_talk, MODE_WAKE)
                    .on_hover_text("Listens for the companion's name in the first three words")
                    .clicked()
                {
                    next.push_to_talk = false;
                }
            })
            .response
            .on_disabled_hover_text("Tick Listen through microphone first.");
        });
        if next.enabled && !next.push_to_talk {
            let wake = effective_wake_word(cfg);
            ui.label(
                RichText::new(format!(
                    "Wake name: \"{wake}\" (change Assistant name in Appearance & Rig)."
                ))
                .weak()
                .small(),
            );
        }
    }

    if next != cfg.mic {
        // Every microphone setting but the Listen box, as any edit; ticking that box alone is
        // a consent control.
        let ticked = next.enabled && !cfg.mic.enabled;
        next.enabled = next.enabled && cfg.mic.enabled;
        editor.companion_settings(|c| c.mic = next);
        if ticked {
            editor.by_consent_control(|e| e.companion_settings(|c| c.mic.enabled = true));
        }
    }
}

fn hold_to_talk_button(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    actions: &mut Actions,
    snap: &EarsSnapshot,
    cfg: &lumap_core::companion::CompanionConfig,
    in_private: bool,
) {
    if in_private || !cfg.mic.enabled || !cfg.mic.push_to_talk {
        if comp_ui.push_to_talk {
            comp_ui.push_to_talk = false;
            actions.companion_push_to_talk = Some(false);
            editor.set_ears_ui_ptt(false);
        }
        return;
    }

    let can_hold = !cfg.mic.muted;
    let was = comp_ui.push_to_talk;
    let mut held_now = false;
    ui.horizontal_wrapped(|ui| {
        let (fill, border, fg) = if was && can_hold {
            (
                crate::theme::SIGNAL,
                crate::theme::SIGNAL,
                crate::theme::INK,
            )
        } else {
            (crate::theme::RAISED, crate::theme::LINE, crate::theme::TEXT)
        };
        let btn = egui::Button::new(RichText::new(HOLD_TO_TALK_BUTTON).color(fg))
            .fill(fill)
            .stroke(Stroke::new(1.0, border))
            .min_size(Vec2::new(136.0, crate::theme::TARGET))
            .sense(Sense::click_and_drag());
        let resp = ui
            .add_enabled(can_hold, btn)
            .on_hover_text("Press and hold while speaking (or hold F8 / controller Share)")
            .on_disabled_hover_text("Untick Mute microphone to talk.");
        resp.widget_info(move || {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                can_hold,
                was && can_hold,
                HOLD_TO_TALK_BUTTON,
            )
        });
        let key_hold = (resp.has_focus()
            && ui.input(|i| i.key_down(egui::Key::Space) || i.key_down(egui::Key::Enter)))
            || (!ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_down(egui::Key::F8)));
        held_now = can_hold && (resp.is_pointer_button_down_on() || key_hold);

        if cfg.mic.muted && !editor.ears_mic_status().show_closing_indicator {
            if missing::fix(ui, editor.show_mode, UNMUTE, "talk to it now") {
                editor.companion_settings(|c| c.mic.muted = false);
            }
        } else if !snap.helper_available && !snap.testing_fake {
            ui.label(
                RichText::new("Needs lumap-ears or LUMAP_STT_CMD to capture live mic audio.")
                    .weak()
                    .small(),
            );
        }
    });
    if can_hold && held_now && (snap.helper_available || snap.testing_fake) {
        ui.label(
            RichText::new("Release when finished - words still count for 0.5 s after.")
                .color(crate::theme::SIGNAL)
                .small(),
        );
    }

    if held_now != was {
        comp_ui.push_to_talk = held_now;
        actions.companion_push_to_talk = Some(held_now);
        editor.set_ears_ui_ptt(held_now);
    }
}

fn voice_models_section(ui: &mut egui::Ui, editor: &mut Editor, snap: &EarsSnapshot) {
    ui.add_space(4.0);
    match &snap.models {
        VoiceModelStage::Ready { model_label, path } => {
            ui.label(
                RichText::new(format!(
                    "Offline speech models ready ({model_label}). Stays on this computer."
                ))
                .color(crate::theme::SIGNAL)
                .small(),
            )
            .on_hover_text(path.display().to_string());
        }
        VoiceModelStage::Missing { .. } => {
            ui.label(
                RichText::new(format!(
                    "Offline voice models not installed (~{VOICE_DOWNLOAD_TOTAL_MB} MB download: Silero VAD + Moonshine English, MIT licence)."
                ))
                .weak()
                .small(),
            );
            if ui
                .button(DOWNLOAD_VOICE_MODELS)
                .on_hover_text(
                    "Downloads once when you ask, checks SHA-256, and keeps all speech on this computer",
                )
                .clicked()
            {
                editor.start_voice_model_download();
            }
        }
        VoiceModelStage::Downloading { step, progress } => {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(step).small());
                ui.add(
                    egui::ProgressBar::new(progress.clamp(0.0, 1.0))
                        .desired_width(140.0)
                        .show_percentage(),
                );
                if ui.small_button(STOP_DOWNLOAD_BUTTON).clicked() {
                    editor.cancel_voice_model_download();
                }
            });
            ui.ctx().request_repaint();
        }
        VoiceModelStage::Failed { message } => {
            crate::theme::notice(ui, message, crate::theme::DANGER);
            ui.horizontal_wrapped(|ui| {
                if ui.button(RETRY_DOWNLOAD_BUTTON).clicked() {
                    editor.start_voice_model_download();
                }
                if ui.small_button(DISMISS_EARS_ERROR).clicked() {
                    editor.clear_ears_error();
                }
            });
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::ui_tests::{app, settings_guard};
    use crate::editor::LumapApp;
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::companion::CompanionCommand;
    use lumap_core::project::demo_project;

    fn voice_tab_harness() -> Harness<'static, LumapApp> {
        let mut editor = Editor::new(demo_project(), None);
        editor.apply_companion_command(CompanionCommand::SetEnabled(true));
        editor.project.companion.speak_audio = false;
        let mut h = Harness::builder()
            .with_size(Vec2::new(1400.0, 1800.0))
            .build_ui_state(|ui, a: &mut LumapApp| a.frame(ui), app(editor));
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        h.get_by_label("Interactive").click();
        h.run_steps(3);
        h.get_by_label("More").click();
        h.run_steps(3);
        h.get_by_label(StudioTab::Voice.label()).click();
        h.run_steps(3);
        h
    }

    #[test]
    fn voice_tab_respects_privacy_tiers_shows_honest_model_state_and_tracks_rename() {
        let _guard = settings_guard();
        let mut h = voice_tab_harness();
        assert!(h.query_by_label(EARS_GROUP).is_some());
        assert!(h.query_by_label(MIC_GROUP).is_none());
        assert!(h.query_by_label(TALK_BUTTON).is_none());

        // Private disables microphone controls and hides Hold to talk.
        h.get_by_label(PrivacyTier::Private.label()).click();
        h.run_steps(3);
        assert!(h.query_by_label(HOLD_TO_TALK_BUTTON).is_none());

        // The way out of it stands beside the greyed box: one press, and Hold to talk is there.
        h.get_by_label("Switch to Ask first, to talk to it").click();
        h.run_steps(3);
        assert!(h.query_by_label(HOLD_TO_TALK_BUTTON).is_some());
        let tier = PrivacyTier::of(&h.state().editor.project.companion);
        assert_eq!(tier, Some(PrivacyTier::AskFirst));

        // Muted, the same: the button under it, not a tick to go and look for.
        h.state_mut()
            .editor
            .companion_settings(|c| c.mic.muted = true);
        h.run_steps(3);
        h.get_by_label("Unmute the microphone, to talk to it now")
            .click();
        h.run_steps(3);
        assert!(!h.state().editor.project.companion.mic.muted);

        // Open room switches to wake-name mode using the companion's display name.
        h.state_mut().editor.project.companion.name = "Lumen".into();
        h.get_by_label(PrivacyTier::Open.label()).click();
        h.run_steps(3);
        assert!(h.query_by_label(HOLD_TO_TALK_BUTTON).is_none());
        assert!(h
            .query_by_label("Wake name: \"Lumen\" (change Assistant name in Appearance & Rig).")
            .is_some());
        let download_btn = h.query_by_label(DOWNLOAD_VOICE_MODELS);
        let ready_lbl = h.query_by_label_contains("Offline speech models ready");
        assert!(download_btn.is_some() || ready_lbl.is_some());
    }

    #[test]
    fn hold_to_talk_requires_pointer_down_and_resets_on_release() {
        let _guard = settings_guard();
        let mut h = voice_tab_harness();
        h.get_by_label(PrivacyTier::AskFirst.label()).click();
        h.run_steps(3);

        let btn = h.get_by_role_and_label(Role::Button, HOLD_TO_TALK_BUTTON);
        let pos = btn.rect().center();
        let input = h.input_mut();
        input.events.push(egui::Event::PointerMoved(pos));
        input.events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(3);
        assert!(h.state().canvas.companion.push_to_talk);
        assert!(h.state().live.companion_mic.push_to_talk_active);

        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(3);
        assert!(!h.state().canvas.companion.push_to_talk);
        assert!(!h.state().live.companion_mic.push_to_talk_active);
    }

    #[test]
    fn closing_mic_shows_closing_message_and_wizard_button_opens_window() {
        let _guard = settings_guard();
        let mut h = voice_tab_harness();
        h.get_by_label(PrivacyTier::AskFirst.label()).click();
        h.run_steps(2);
        h.state_mut()
            .editor
            .companion_settings(|c| c.mic.muted = true);
        // Drive the real closing state on `live.companion_mic` so per-frame polling keeps it.
        h.state_mut()
            .live
            .companion_mic
            .set_closing_for_test(Some(600));
        h.run_steps(3);
        assert!(h
            .query_by_label(lumap_session::state::companion_mic::CLOSING_MIC_MESSAGE)
            .is_some());
        assert!(h
            .query_by_label("Unmute the microphone, to talk to it now")
            .is_none());

        // Past the 20 s linger bound, the UI escalates to the lingering helper notice.
        h.state_mut()
            .live
            .companion_mic
            .set_closing_for_test(Some(lumap_session::state::companion_mic::LINGER_TIMEOUT_MS));
        h.run_steps(3);
        assert!(h
            .query_by_label(lumap_session::state::companion_mic::LINGERING_HELPER_MESSAGE)
            .is_some());

        // Clearing the closing helper restores the muted state and unmute button.
        h.state_mut().live.companion_mic.set_closing_for_test(None);
        h.run_steps(3);
        assert!(h
            .query_by_label(lumap_session::state::companion_mic::CLOSING_MIC_MESSAGE)
            .is_none());
        assert!(h
            .query_by_label("Unmute the microphone, to talk to it now")
            .is_some());

        h.get_by_label(
            crate::editor::panels::steps::companion_connect::companion_wizard::WIZARD_TITLE,
        )
        .click();
        h.run_steps(3);
        assert!(h.state().canvas.companion.wizard_open);
        assert!(h
            .query_by_label(
                crate::editor::panels::steps::companion_connect::companion_wizard::SAY_HELLO_BUTTON
            )
            .is_some());
    }
}
