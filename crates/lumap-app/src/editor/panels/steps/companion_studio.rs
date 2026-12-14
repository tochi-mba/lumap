//! The Companion Studio: the AI Companion card's settings in four tabs, each a step further
//! (how it looks, where it goes, what it hears and sees, how an AI plugs in). The tab is kept
//! in `CompanionUiState` (the canvas state), so selecting something on
//! the canvas never changes it.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::companion::PrivacyTier;

/// The studio's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudioTab {
    /// Face, mood, size and the animated rig.
    #[default]
    Appearance,
    /// Where it stands, what it avoids, the surfaces it may use.
    Presence,
    /// Speech, the Tell box, the microphone, privacy and the AI's view.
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
        for tab in StudioTab::ALL {
            if ui
                .selectable_label(comp_ui.studio_tab == tab, tab.label())
                .clicked()
            {
                comp_ui.studio_tab = tab;
            }
        }
    });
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
            super::companion_ui::speech_box(ui, editor);
            super::companion_tell_ui::tell_section(ui, editor);
            super::companion_ui::voice_group(ui, editor);
            privacy_section(ui, editor);
            microphone_section(ui, editor, comp_ui, actions);
            super::companion_vision::vision_section(ui, editor, comp_ui);
        }
        StudioTab::Connect => super::companion_connect::connect_tab(ui, editor, state, actions),
    }
}

/// The privacy tier picker's group.
pub const PRIVACY_GROUP: &str = "Privacy";
/// Shown when the settings match no tier.
pub const CUSTOM_TIER: &str = "Custom";

/// Three privacy tiers over the microphone, camera and vision settings.
fn privacy_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, PRIVACY_GROUP);
    let current = PrivacyTier::of(&editor.project.companion);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for tier in PrivacyTier::ALL {
            if ui
                .selectable_label(current == Some(tier), tier.label())
                .on_hover_text(tier.says())
                .clicked()
                && current != Some(tier)
            {
                editor.companion_settings(|c| tier.apply(c));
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

/// The microphone group.
pub const MIC_GROUP: &str = "Microphone";
/// The push-to-talk button.
pub const TALK_BUTTON: &str = "Talk now";

/// The microphone: on, push to talk or wake word, mute, and the Talk button.
fn microphone_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    actions: &mut Actions,
) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, MIC_GROUP);
    let mic = editor.project.companion.mic.clone();
    let mut next = mic.clone();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut next.enabled, "Listen through the microphone")
            .on_hover_text(
                "What you say goes to the AI as user_speech events. Needs a speech-to-text \
                 helper (LUMAP_STT_CMD).",
            );
        ui.add_enabled_ui(next.enabled, |ui| {
            ui.checkbox(&mut next.push_to_talk, "Push to talk")
                .on_hover_text("Only while Talk now is on; otherwise it waits for the wake word");
            ui.checkbox(&mut next.muted, "Mute microphone");
        })
        .response
        .on_disabled_hover_text("Turn on Listen through the microphone first.");
    });
    let mut wake_done = false;
    if next.enabled && !next.push_to_talk {
        ui.horizontal_wrapped(|ui| {
            let lbl = ui.label("Wake word");
            let r = ui
                .add(egui::TextEdit::singleline(&mut next.wake_word).desired_width(110.0))
                .labelled_by(lbl.id);
            wake_done = r.lost_focus();
        });
    }
    if next != mic {
        let typing = next.wake_word != mic.wake_word;
        editor.companion_settings_live(!typing || wake_done, |c| c.mic = next.clone());
    } else if wake_done {
        editor.commit();
    }
    if next.enabled && next.push_to_talk {
        let was = comp_ui.push_to_talk;
        ui.add_enabled_ui(!next.muted, |ui| {
            ui.toggle_value(&mut comp_ui.push_to_talk, TALK_BUTTON)
                .on_hover_text("Click to open the microphone, click again to close it");
        })
        .response
        .on_disabled_hover_text("The microphone is muted: untick Mute microphone to talk.");
        if next.muted {
            comp_ui.push_to_talk = false;
        }
        if comp_ui.push_to_talk != was {
            actions.companion_push_to_talk = Some(comp_ui.push_to_talk);
        }
    } else if comp_ui.push_to_talk {
        comp_ui.push_to_talk = false;
        actions.companion_push_to_talk = Some(false);
    }
}
