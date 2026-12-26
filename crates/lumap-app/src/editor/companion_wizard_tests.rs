use super::*;
use crate::editor::ui_tests::settings_guard;
use eframe::egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use lumap_core::project::demo_project;

struct WizardHarnessState {
    editor: Editor,
    panels: PanelState,
    actions: Actions,
    wizard: CompanionWizardState,
    themed: bool,
}

fn make_harness_with(
    mut configure: impl FnMut(&mut Editor),
) -> Harness<'static, WizardHarnessState> {
    let mut editor = Editor::new(demo_project(), None);
    editor.project.companion.speak_audio = false;
    configure(&mut editor);
    let state = WizardHarnessState {
        editor,
        panels: PanelState::default(),
        actions: Actions::default(),
        wizard: CompanionWizardState::default(),
        themed: false,
    };
    let mut h = Harness::builder()
        .with_size(Vec2::new(900.0, 900.0))
        .build_ui_state(
            |ui, s: &mut WizardHarnessState| {
                if !s.themed {
                    crate::theme::apply(ui.ctx());
                    s.themed = true;
                    return;
                }
                show(
                    ui,
                    &mut s.editor,
                    &mut s.panels,
                    &mut s.actions,
                    &mut s.wizard,
                );
            },
            state,
        );
    h.run_steps(2);
    h
}

fn make_harness() -> Harness<'static, WizardHarnessState> {
    make_harness_with(|_| {})
}

fn collect_visible_text(h: &Harness<'static, WizardHarnessState>) -> String {
    let mut parts = Vec::new();
    for node in h.query_all(egui_kittest::kittest::by()) {
        let ak = node.accesskit_node();
        if let Some(label) = ak.label() {
            parts.push(label.to_string());
        }
        if let Some(value) = ak.value() {
            parts.push(value.to_string());
        }
    }
    parts.join(" ")
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let target = needle.to_ascii_lowercase();
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w.to_ascii_lowercase() == target)
}

#[test]
fn zero_key_companion_on_wall_in_four_presses() {
    let _guard = settings_guard();
    let mut h = make_harness();
    assert!(!h.state().editor.project.companion.enabled);
    assert!(!h.state().editor.companion.tell.claude_key_present);

    let mut presses = 0;
    h.get_by_label("Glow").click();
    presses += 1;
    h.run_steps(2);

    h.get_by_label(SAY_HELLO_BUTTON).click();
    presses += 1;
    h.run_steps(2);

    assert!(presses <= 4, "took {presses} presses");
    assert!(h.state().editor.project.companion.enabled);
    assert_eq!(h.state().editor.project.companion.name, "Glow");
    assert_eq!(
        h.state().editor.project.companion.avatar_style,
        AvatarStyle::Orb
    );
    let bubble = h
        .state()
        .editor
        .companion
        .speech
        .as_ref()
        .map(|b| b.text.clone())
        .unwrap_or_default();
    assert!(bubble.contains(NO_BRAIN_LINE), "bubble was: {bubble}");
    assert!(h.query_by_label_contains(NO_BRAIN_LINE).is_some());

    // One-press off turns it off and persists hidden_until_called across restart.
    h.get_by_label(TURN_OFF_BUTTON).click();
    h.run_steps(2);
    assert!(!h.state().editor.project.companion.enabled);
    assert!(h.state().editor.project.companion.hidden_until_called);
    assert!(h.state().editor.companion_manners().is_hidden());
}

fn click_step(h: &mut Harness<'static, WizardHarnessState>, step: WizardStep) {
    h.get_by_label(&step.button_label()).click();
    h.run_steps(2);
}

#[test]
fn jargon_appears_only_on_step_six() {
    let _guard = settings_guard();
    let mut h = make_harness();
    let jargon = ["API", "MCP", "endpoint", "profile"];
    for step in [
        WizardStep::PickFriend,
        WizardStep::WhatMayItDo,
        WizardStep::HowItBehaves,
        WizardStep::ItsBrain,
        WizardStep::ItsLooks,
    ] {
        click_step(&mut h, step);
        let text = collect_visible_text(&h);
        for word in jargon {
            assert!(
                !contains_word(&text, word),
                "found jargon '{word}' on step {step:?}: {text}"
            );
        }
    }
    click_step(&mut h, WizardStep::ForDevelopers);
    let text6 = collect_visible_text(&h);
    for word in jargon {
        assert!(
            contains_word(&text6, word),
            "expected '{word}' on Step 6: {text6}"
        );
    }
}

#[test]
fn step_two_switches_start_off_and_refuse_while_off() {
    let _guard = settings_guard();
    // Note: allow_ambient_edits keeps its existing default (true) for compatibility with
    // ambient_ask_tests; all other wizard rights and hidden_until_called default to false.
    let defaults = lumap_core::companion::CompanionConfig::default();
    assert!(!defaults.mic.enabled);
    assert!(!defaults.allow_camera_view);
    assert!(!defaults.allow_make_things);
    assert!(!defaults.allow_speak_to_guests);
    assert!(!defaults.hidden_until_called);

    let mut h = make_harness_with(|e| {
        e.project.companion.allow_ambient_edits = false;
    });
    for right in WizardRight::ALL {
        assert!(!h.state().wizard.allows(right), "{right:?} started on");
    }
    click_step(&mut h, WizardStep::WhatMayItDo);
    for right in WizardRight::ALL {
        let node = h.get_by_role_and_label(Role::Button, right.label());
        assert_eq!(node.accesskit_node().toggled(), Some(Toggled::False));
    }

    let persisted_value = |editor: &Editor, right: WizardRight| -> bool {
        let c = &editor.project.companion;
        match right {
            WizardRight::TalkToMe => c.mic.enabled,
            WizardRight::LookThroughCamera => c.allow_camera_view,
            WizardRight::ChangeRoomLight => c.allow_ambient_edits,
            WizardRight::MakeThings => c.allow_make_things,
            WizardRight::SpeakToGuests => c.allow_speak_to_guests,
        }
    };

    for right in WizardRight::ALL {
        assert!(
            !persisted_value(&h.state().editor, right),
            "{right:?} persisted true while off"
        );
        h.get_by_role_and_label(Role::Button, right.label()).click();
        h.run_steps(2);
        assert!(h.state().wizard.allows(right), "{right:?} did not turn on");
        assert!(
            persisted_value(&h.state().editor, right),
            "{right:?} did not persist on"
        );
        h.get_by_role_and_label(Role::Button, right.label()).click();
        h.run_steps(2);
        assert!(
            !h.state().wizard.allows(right),
            "{right:?} did not turn off"
        );
        assert!(
            !persisted_value(&h.state().editor, right),
            "{right:?} stayed on after toggling off"
        );
    }
}

#[test]
fn wizard_hydrates_saved_state_and_persists_hidden_across_restart() {
    let _guard = settings_guard();
    let mut h = make_harness_with(|e| {
        let c = &mut e.project.companion;
        c.enabled = true;
        c.name = "Byte".into();
        c.avatar_style = AvatarStyle::Retro;
        c.mic.enabled = true;
        c.allow_camera_view = true;
        c.allow_ambient_edits = false;
        c.allow_make_things = true;
        c.allow_speak_to_guests = true;
        c.hidden_until_called = false;
        e.companion.tell.claude_key_present = true;
    });

    assert!(h.state().wizard.hydrated);
    assert_eq!(h.state().wizard.selected_preset().name, "Byte");
    assert!(h.state().wizard.said_hello);
    assert_eq!(h.state().wizard.brain, BrainChoice::ClaudeKey);
    assert!(h.state().wizard.allows(WizardRight::TalkToMe));
    assert!(h.state().wizard.allows(WizardRight::LookThroughCamera));
    assert!(!h.state().wizard.allows(WizardRight::ChangeRoomLight));
    assert!(h.state().wizard.allows(WizardRight::MakeThings));
    assert!(h.state().wizard.allows(WizardRight::SpeakToGuests));

    // Legacy TOML missing the new fields still loads with all three defaulting to false.
    let legacy: lumap_core::companion::CompanionConfig =
        toml::from_str("enabled = true\nname = \"Nova\"\n").unwrap();
    assert!(!legacy.allow_make_things);
    assert!(!legacy.allow_speak_to_guests);
    assert!(!legacy.hidden_until_called);

    // Turn companion off, round-trip the project through TOML, and reopen in a fresh Editor.
    h.get_by_label(TURN_OFF_BUTTON).click();
    h.run_steps(2);
    assert!(h.state().editor.project.companion.hidden_until_called);
    let saved_toml = toml::to_string(&h.state().editor.project.companion).unwrap();
    let reloaded_cfg: lumap_core::companion::CompanionConfig = toml::from_str(&saved_toml).unwrap();
    assert!(reloaded_cfg.allow_make_things);
    assert!(reloaded_cfg.allow_speak_to_guests);
    assert!(reloaded_cfg.hidden_until_called);

    let mut restarted_project = demo_project();
    restarted_project.companion = reloaded_cfg;
    let mut restarted = Editor::new(restarted_project, None);
    restarted.set_companion_talk_policy(TalkPolicy::NowAndThen);
    assert!(restarted.companion_manners().is_hidden());
    assert!(!restarted.companion_speak_first(
        lumap_core::companion::manners::UnpromptedReason::OwnerTimer,
        "Hello?",
        5.0,
    ));

    // Reopening the wizard reflects the persisted hidden state (said_hello == false).
    let reopened_wizard = CompanionWizardState::from_editor(&restarted);
    assert!(!reopened_wizard.said_hello);
    assert!(reopened_wizard.allows(WizardRight::MakeThings));
    assert!(reopened_wizard.allows(WizardRight::SpeakToGuests));

    // Calling the companion back via Say hello clears hidden_until_called.
    let mut w = reopened_wizard;
    w.say_hello(&mut restarted);
    assert!(!restarted.project.companion.hidden_until_called);
    assert!(!restarted.companion_manners().is_hidden());
}

#[test]
fn steps_are_reenterable_and_wire_behavior_brain_and_looks() {
    let _guard = settings_guard();
    let mut h = make_harness();
    click_step(&mut h, WizardStep::HowItBehaves);
    h.get_by_label(TalkPolicy::NeverSpeaks.label()).click();
    h.run_steps(2);
    assert_eq!(
        h.state().editor.companion_manners().talk_policy,
        TalkPolicy::NeverSpeaks
    );
    click_step(&mut h, WizardStep::ItsBrain);
    h.get_by_label(BrainChoice::LocalModel.label()).click();
    h.run_steps(2);
    assert_eq!(h.state().wizard.brain, BrainChoice::LocalModel);
    click_step(&mut h, WizardStep::ItsLooks);
    h.get_by_label("Sprite sheet").click();
    h.run_steps(2);
    assert!(matches!(
        h.state().editor.project.companion.avatar_rig,
        Some(AvatarRig::SpriteSheet(_))
    ));
    h.get_by_label("Separate layers").click();
    h.run_steps(2);
    assert!(matches!(
        h.state().editor.project.companion.avatar_rig,
        Some(AvatarRig::Layered(_))
    ));
    h.get_by_label("Back to drawn face").click();
    h.run_steps(2);
    assert!(h.state().editor.project.companion.avatar_rig.is_none());
    click_step(&mut h, WizardStep::PickFriend);
    assert_eq!(h.state().wizard.step, WizardStep::PickFriend);
}
