//! What a phone does with this computer's pointer and keyboard never says yes in lumap: each
//! control that takes one, through the remote's real server and the real buttons. The phone's
//! click or key comes to the window like a person's, so the test sends both: the phone's request
//! to the server, and the click or key it ends in.

use super::record_tests::{show_step, until};
use super::web_page_tests::{enabled, http, paired_phone, press_when_ready, wait, Ui};
use super::*;
use crate::editor::assistant::{AssistantEvent, FakeSidecar};
use crate::editor::panels::steps::companion_tell_ui::ASK_YES_BUTTON;
use crate::editor::record::Phase;
use crate::editor::web_page_ui::{PHONE_HANDS_ASK, PHONE_HANDS_PRESS};
use crate::update::flow::{Pending as Update, Stage};
use lumap_control::web::phones::{InviteLifetime, InviteOutcome};
use lumap_control::web::RemoteRole;
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::companion::CompanionCommand;
use lumap_sources::live_input::input_inject::OsInputInjector;
use lumap_sources::live_input::web_page::FakeDesktop;

const SAID: &str = "A phone used this computer a moment ago";

/// The owner's paired phone, allowed to move the pointer and to type.
struct Ann {
    key: String,
    taps: u32,
    _phones: tempfile::TempDir,
}

impl Ann {
    /// No real mouse: the helper that would move it is a fake one.
    fn joins(h: &mut Ui) -> Self {
        let editor = &mut h.state_mut().editor;
        editor.input_injector = OsInputInjector::with_helper(FakeDesktop::default().starter());
        editor.set_allow_phone_pointer(true);
        editor.couch_policy.allow_remote_keyboard = true;
        let phones = tempfile::tempdir().unwrap();
        let key = paired_phone(h, phones.path());
        Self {
            key,
            taps: 0,
            _phones: phones,
        }
    }

    /// Taps the trackpad. The click it makes is the test's to send.
    fn taps(&mut self, h: &Ui) {
        self.taps += 1;
        let tap = format!(
            r#"{{"client_id":"ann","seq":{},"tap_click":true}}"#,
            self.taps
        );
        self.sends(h, "/api/trackpad", &tap);
    }

    /// Presses keys on the remote keyboard. The keys are the test's to send.
    fn types(&self, h: &Ui, keys: &str) {
        let body = format!(r#"{{{keys},"target_kind":"active_window"}}"#);
        self.sends(h, "/api/keyboard", &body);
    }

    fn sends(&self, h: &Ui, path: &str, body: &str) {
        let answer = http(h, Some(&self.key), "POST", path, body);
        assert!(answer.starts_with("HTTP/1.1 20"), "{path}: {answer}");
    }

    /// Clicks `label` through the trackpad: it must not count, and be greyed out.
    fn cannot_press(&mut self, h: &mut Ui, label: &str) {
        bring(h, label);
        assert!(enabled(h, label), "{label}: not ready for anybody");
        self.taps(h);
        h.get_by_label(label).click();
        h.step();
        h.step();
        assert!(
            h.query_by_label(label).is_some() && !enabled(h, label),
            "{label} took a phone's press"
        );
    }
}

/// Scrolls `label` into view and lets it come to rest.
fn bring(h: &mut Ui, label: &str) {
    for frames in [20, 6] {
        h.get_by_label(label).scroll_to_me();
        h.run_steps(frames);
    }
}

fn hands_off(h: &mut Ui) {
    wait(h, "the phone's hands off", |h| {
        !h.state().editor.phone_hands_on()
    });
}

fn says_so(h: &Ui) -> bool {
    h.query_all_by_label_contains(SAID).count() > 0
}

/// The companion's card, with an outside AI's question on it: to turn the companion off.
fn companion_asks() -> Ui {
    let mut h = harness(Editor::new(demo_project(), None));
    let editor = &mut h.state_mut().editor;
    editor.project.companion.speak_audio = false;
    editor.apply_companion_command(CompanionCommand::SetEnabled(true));
    let now = editor.sources.time();
    let asked = editor.companion_command_as(
        CompanionCommand::SetEnabled(false),
        CompanionAsker::OutsideAi,
        None,
        now,
        false,
    );
    assert_eq!(asked, Ok(false));
    workspace(&mut h, "Interactive");
    h
}

fn still_asks(h: &Ui) -> bool {
    let editor = &h.state().editor;
    editor.bus.companion_ask.is_some() && editor.project.companion.enabled
}

#[test]
fn a_phones_click_is_no_yes_to_the_companion() {
    let _settings = settings_guard();
    let mut h = companion_asks();
    let mut ann = Ann::joins(&mut h);
    ann.cannot_press(&mut h, ASK_YES_BUTTON);
    assert!(still_asks(&h));
    assert!(says_so(&h));
    assert!(enabled(&h, "No, leave it"), "anybody may stop it");

    // A person a moment later.
    press_when_ready(&mut h, ASK_YES_BUTTON);
    assert!(!h.state().editor.project.companion.enabled);
}

#[test]
fn a_press_where_a_phone_left_the_pointer_is_no_yes() {
    let _settings = settings_guard();
    let mut h = companion_asks();
    let mut ann = Ann::joins(&mut h);
    bring(&mut h, ASK_YES_BUTTON);
    let yes = h.get_by_label(ASK_YES_BUTTON).rect().center();
    // The phone moves the computer's one pointer onto the button and lets go of it.
    ann.taps(&h);
    h.hover_at(yes);
    h.step();
    hands_off(&mut h);
    h.step();
    assert!(enabled(&h, ASK_YES_BUTTON));
    // A person presses the mouse without having moved it.
    h.drag_at(yes);
    h.drop_at(yes);
    h.step();
    assert!(still_asks(&h));
    assert!(says_so(&h), "and is told why");

    // Once they have moved it, it is theirs.
    press_when_ready(&mut h, ASK_YES_BUTTON);
    assert!(!h.state().editor.project.companion.enabled);
}

#[test]
fn a_phone_gives_itself_and_others_nothing_more() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let ann = Ann::joins(&mut h);
    h.state_mut().editor.selection = Selection::None;
    workspace(&mut h, "Perform");
    h.get_by_role_and_label(Role::Button, "Control").click();
    settle(&mut h);
    let as_a_phone = |h: &mut Ui, label: &str| {
        bring(h, label);
        ann.types(h, r#""special_key":"tab""#);
        h.get_by_label(label).click();
        settle(h);
    };
    let person = |h: &mut Ui, label: &str| {
        hands_off(h);
        click(h, label);
    };

    as_a_phone(&mut h, "Make an invite link");
    assert!(h.state().editor.open_phone_invites().is_empty());
    as_a_phone(&mut h, "Make 10-minute PIN");
    assert!(h.query_by_label_contains(" PIN: ").is_none());
    person(&mut h, "Make an invite link");
    assert_eq!(h.state().editor.open_phone_invites().len(), 1);
    person(&mut h, "Make 10-minute PIN");
    assert!(h.query_by_label_contains(" PIN: ").is_some());

    // Each switch: a phone may turn it off, and not on again.
    let switches: [(&str, fn(&Ui) -> bool); 2] = [
        ("Let phones move the pointer", |h| {
            h.state().editor.couch_policy.allow_phone_pointer
        }),
        ("Allow remote keyboard", |h| {
            h.state().editor.couch_policy.allow_remote_keyboard
        }),
    ];
    for (switch, on) in switches {
        assert!(on(&h), "{switch}");
        as_a_phone(&mut h, switch);
        assert!(!on(&h), "{switch}: turning it off always works");
        assert!(h.state().editor.phone_hands_on());
        h.get_by_label(switch).click();
        settle(&mut h);
        assert!(!on(&h), "{switch}: a phone turned it on");
        person(&mut h, switch);
        assert!(on(&h), "{switch}: a person may");
    }
}

#[test]
fn a_phone_cannot_leave_the_yes_under_the_next_enter() {
    let _settings = settings_guard();
    let mut h = companion_asks();
    let ann = Ann::joins(&mut h);
    bring(&mut h, ASK_YES_BUTTON);
    // The phone's Tab puts the keyboard on the button.
    ann.types(&h, r#""special_key":"tab""#);
    h.get_by_label(ASK_YES_BUTTON).focus();
    h.step();
    h.step();
    hands_off(&mut h);
    // The next Enter is a person's own.
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(still_asks(&h));
}

#[test]
fn a_yes_a_phone_typed_in_the_talk_box_is_no_yes_even_when_a_person_sends_it() {
    let _settings = settings_guard();
    let mut h = companion_asks();
    let ann = Ann::joins(&mut h);
    let types_yes = |h: &mut Ui| {
        bring(h, "Talk to Nova");
        let field = h.get_by_label("Talk to Nova");
        field.click();
        field.type_text("yes");
        settle(h);
        assert_eq!(h.state().editor.companion.tell.draft, "yes");
    };
    ann.types(&h, r#""text":"yes""#);
    types_yes(&mut h);
    hands_off(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(still_asks(&h));
    assert_eq!(h.state().editor.status, PHONE_HANDS_ASK);
    assert!(h.state().editor.companion.tell.draft.is_empty());

    // A person types it, and the phone presses Enter.
    types_yes(&mut h);
    ann.types(&h, r#""special_key":"enter""#);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(still_asks(&h));

    // All of it a person's own.
    hands_off(&mut h);
    types_yes(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(!h.state().editor.project.companion.enabled);
}

#[test]
fn a_phones_click_does_not_approve_the_co_pilots_card() {
    let _settings = settings_guard();
    for (uses_photo, yes) in [(false, "Approve"), (true, "Allow photos & approve")] {
        let mut h = harness(Editor::new(demo_project(), None));
        h.state_mut().settings.assistant.allow_photos = false;
        let mut ann = Ann::joins(&mut h);
        menu(&mut h, "Menu", "Lumap Co-Pilot");
        let fake = FakeSidecar::scripted(
            vec![AssistantEvent::ApprovalNeeded {
                id: "req-1".into(),
                action: "move_surfaces".into(),
                summary: "Move both walls".into(),
                uses_photo,
                diff: Vec::new(),
                ghost: Vec::new(),
            }],
            vec![AssistantEvent::Done {
                summary: "Moved.".into(),
            }],
            Vec::new(),
        );
        let app = h.state_mut();
        app.live.assistant.set_sidecar(Box::new(fake));
        let settings = app.settings.assistant.clone();
        app.live
            .assistant
            .start_run(&app.editor, &settings, "Move the walls".into());
        settle(&mut h);

        ann.cannot_press(&mut h, yes);
        assert!(h.state().live.assistant.pending_approval.is_some());
        assert!(!h.state().settings.assistant.allow_photos);
        assert!(says_so(&h));
        assert!(enabled(&h, "Deny"));

        press_when_ready(&mut h, yes);
        let said = h.state().live.assistant.last_summary.clone();
        assert_eq!(said.as_deref(), Some("Moved."));
    }
}

#[test]
fn a_phones_click_lets_no_other_phone_in() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let mut ann = Ann::joins(&mut h);
    let editor = &mut h.state_mut().editor;
    let invite = editor.create_phone_invite(RemoteRole::Full, InviteLifetime::UntilClosed);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let waits = editor
        .phone_store()
        .redeem_invite(&invite.code, Some("Bo"), now, false);
    assert!(matches!(waits, Ok(InviteOutcome::PendingApproval { .. })));
    editor.selection = Selection::None;
    workspace(&mut h, "Perform");
    h.get_by_role_and_label(Role::Button, "Control").click();
    settle(&mut h);

    let bo_is_in = |h: &Ui| {
        h.state()
            .editor
            .phones_view()
            .0
            .iter()
            .any(|p| p.name == "Bo")
    };
    ann.cannot_press(&mut h, "Allow Bo");
    h.run_steps(2);
    assert!(!bo_is_in(&h));
    assert!(says_so(&h));
    assert!(enabled(&h, "Deny Bo"));

    press_when_ready(&mut h, "Allow Bo");
    assert!(bo_is_in(&h));
}

#[test]
fn a_phones_click_or_key_starts_no_recording() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for a phone's hands (ui test)");
    let mut ann = Ann::joins(&mut h);
    ann.cannot_press(&mut h, "Record now");
    assert_eq!(h.state().panels.record.phase, Phase::Off);

    // The key, typed through the remote keyboard.
    ann.types(&h, r#""text":"r""#);
    h.key_press(Key::R);
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Off);
    assert_eq!(h.state().editor.status, PHONE_HANDS_PRESS);

    // The button of a live show.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    hands_off(&mut h);
    h.step();
    ann.cannot_press(&mut h, "Record show");
    assert_eq!(h.state().panels.record.phase, Phase::Off);
    assert!(fake.starts().is_empty(), "it filmed");

    // A person's press starts it, and what a phone presses may still stop it.
    press_when_ready(&mut h, "Record show");
    until(&mut h, Phase::Recording);
    bring(&mut h, "Stop recording");
    ann.taps(&h);
    h.get_by_label("Stop recording").click();
    until(&mut h, Phase::Off);
    assert_eq!((fake.starts().len(), fake.finished()), (1, 1));
}

#[test]
fn a_phones_click_installs_no_update() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let mut ann = Ann::joins(&mut h);
    let at = "https://github.com/tochi-mba/lumap/releases/download/v0.9.0/lumap-Setup-0.9.0.exe";
    h.state_mut().settings.update.pending = Some(Update {
        version: "0.9.0".into(),
        installer_name: "lumap-Setup-0.9.0.exe".into(),
        installer_url: at.into(),
        checksum_url: format!("{at}.sha256"),
        size: 50 * 1_048_576,
        stage: Stage::Ready,
        ..Update::default()
    });
    // Unsaved changes: a press that counts asks about them first, and installs nothing here.
    h.state_mut().editor.dirty = true;
    settle(&mut h);
    let install = "Install and restart";
    ann.cannot_press(&mut h, install);
    assert_eq!(h.state().editor.pending, None, "from the status bar");
    assert!(enabled(&h, "Later"), "putting it off harms nothing");

    // The same button in the settings, which cover the status bar's.
    hands_off(&mut h);
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    let greyed = |h: &Ui| {
        use egui_kittest::kittest::NodeT;
        let buttons: Vec<_> = h.query_all_by_label(install).collect();
        assert!(!buttons.is_empty());
        buttons.iter().all(|b| b.accesskit_node().is_disabled())
    };
    assert!(!greyed(&h));
    ann.taps(&h);
    h.step();
    assert!(greyed(&h), "one of them takes a phone's press");
    h.state_mut().panels.settings_open = false;
    settle(&mut h);

    // A person's press asks, and the phone cannot answer that either.
    press_when_ready(&mut h, install);
    assert_eq!(h.state().editor.pending, Some(Pending::InstallUpdate));
    for yes in ["Install without saving", "Save and install"] {
        hands_off(&mut h);
        h.step();
        ann.cannot_press(&mut h, yes);
        assert_eq!(h.state().editor.pending, Some(Pending::InstallUpdate));
        assert!(!h.state().updater.closing);
    }
    press_when_ready(&mut h, "Cancel");
    assert_eq!(h.state().editor.pending, None);
}
