//! Tests ensuring a spoken yes answers only an ask raised by voice or in lumap
//! (decision D12 / `todo/spoken-yes-answers-only-a-spoken-ask.md`).

use super::*;
use lumap_core::project::demo_project;

fn make_editor() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e
}

fn queue_turn_off_ask(e: &mut Editor, asker: CompanionAsker, now: f64) {
    // Seed directly when testing GuestPhone so we verify the approval road itself.
    let ask = CompanionAsk {
        id: 1,
        asked_at: now,
        says: "turn the companion off".into(),
        asker,
        who: None,
        action: AskedAction::Companion(CompanionCommand::SetEnabled(false)),
    };
    e.bus.next_ask_id = e.bus.next_ask_id.saturating_add(1);
    let mut seeded = ask;
    seeded.id = e.bus.next_ask_id;
    e.bus.companion_ask = Some(seeded);
}

#[test]
fn spoken_yes_approves_ask_raised_by_voice_or_owner() {
    for raiser in [CompanionAsker::Voice, CompanionAsker::Owner] {
        let mut e = make_editor();
        queue_turn_off_ask(&mut e, raiser, 1.0);
        let handled =
            e.answer_companion_ask_in_words("yes", TellFrom::Lumap, CompanionAsker::Voice, 2.0);
        assert!(handled, "spoken yes should be handled for {raiser:?}");
        assert!(
            e.bus.companion_ask.is_none(),
            "waiting ask from {raiser:?} should be cleared after spoken yes"
        );
        assert!(
            !e.project.companion.enabled,
            "ask from {raiser:?} should run after spoken yes"
        );
    }
}

#[test]
fn spoken_yes_does_not_approve_guest_phone_or_outside_ai_ask() {
    for raiser in [
        CompanionAsker::GuestPhone,
        CompanionAsker::OutsideAi,
        CompanionAsker::Phone,
        CompanionAsker::CoPilot,
    ] {
        let mut e = make_editor();
        queue_turn_off_ask(&mut e, raiser, 1.0);
        let before_id = e.bus.companion_ask.as_ref().unwrap().id;

        let handled =
            e.answer_companion_ask_in_words("yes", TellFrom::Lumap, CompanionAsker::Voice, 2.0);
        assert!(
            handled,
            "spoken yes should answer with a message for {raiser:?}"
        );
        assert!(
            e.project.companion.enabled,
            "spoken yes must NOT approve an ask raised by {raiser:?}"
        );
        assert_eq!(
            e.bus.companion_ask.as_ref().map(|a| a.id),
            Some(before_id),
            "waiting ask from {raiser:?} must remain open for a tap"
        );
        assert_eq!(e.status, SPOKEN_YES_NEEDS_TAP);

        // Tapping Allow in lumap (Owner) still approves the waiting ask.
        assert!(e
            .approve_companion_ask_for(CompanionAsker::Owner, Some(before_id), 3.0)
            .is_ok());
        assert!(e.bus.companion_ask.is_none());
        assert!(!e.project.companion.enabled);
    }
}

#[test]
fn spoken_yes_through_tell_companion_as_reads_says_yes() {
    let mut e = make_editor();
    queue_turn_off_ask(&mut e, CompanionAsker::OutsideAi, 1.0);
    let _ = e.tell_companion_as("yes", TellFrom::Lumap, CompanionAsker::Voice, None, 2.0);
    assert!(e.project.companion.enabled);
    assert!(e.bus.companion_ask.is_some());
    assert_eq!(e.status, SPOKEN_YES_NEEDS_TAP);

    let mut e2 = make_editor();
    queue_turn_off_ask(&mut e2, CompanionAsker::Voice, 1.0);
    let _ = e2.tell_companion_as(
        "yes please!",
        TellFrom::Lumap,
        CompanionAsker::Voice,
        None,
        2.0,
    );
    assert!(!e2.project.companion.enabled);
    assert!(e2.bus.companion_ask.is_none());
}
