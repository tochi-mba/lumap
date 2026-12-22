//! Each link tries to answer a Co-Pilot card through the real route and the session's
//! `run_remote_command`: only the owner's own paired phone is taken; an outside AI (the full
//! link with no paired phone) is refused with a plain sentence, and a guest, game, show or room
//! link cannot send an answer at all.

use super::*;
use lumap_control::web::{RemoteRole, RemoteState};
use lumap_core::project::demo_project;

const YES: &str = r#"{"id":"card-1","allow":true}"#;
const NO: &str = r#"{"id":"card-1","allow":false}"#;

/// A `POST /remote/assistant/approve` through the real request parser as `role`, from the
/// remembered phone `phone` (none: a token no phone was paired with).
fn answer(role: RemoteRole, phone: Option<&str>, body: &str) -> (u16, Vec<RemoteCommand>) {
    let got = role.parse_request_from(
        phone,
        "POST",
        "/remote/assistant/approve",
        body,
        &RemoteState::default(),
    );
    (got.status, got.commands)
}

/// The card answers the frame would take from what is queued for the assistant.
fn taken(e: &Editor) -> Vec<(String, bool)> {
    e.pending_phone_assistant
        .iter()
        .filter_map(copilot_card_answer)
        .map(|(id, allow)| (id.to_string(), allow))
        .collect()
}

#[test]
fn only_the_owners_paired_phone_answers_a_copilot_card() {
    let mut e = Editor::new(demo_project(), None);

    // The owner's paired phone on the full link: its yes and its no are both taken.
    let (status, yes) = answer(RemoteRole::Full, Some("phone-o"), YES);
    assert_eq!(status, 200);
    assert_eq!(
        yes,
        vec![RemoteCommand::Asked {
            asker: CompanionAsker::Phone,
            who: Some("phone-o".into()),
            command: Box::new(RemoteCommand::AssistantApprove {
                id: "card-1".into(),
                allow: true,
            }),
        }]
    );
    for c in yes {
        assert_eq!(e.run_remote_command(c, 1.0), Ok(true));
    }
    let (_, no) = answer(RemoteRole::Full, Some("phone-o"), NO);
    for c in no {
        assert_eq!(e.run_remote_command(c, 2.0), Ok(true));
    }
    assert_eq!(
        taken(&e),
        [("card-1".to_string(), true), ("card-1".to_string(), false)]
    );
    e.pending_phone_assistant.clear();

    // The full link with no paired phone is any program holding the token: an outside AI. Its
    // yes (and its no) is refused in plain words and nothing reaches the assistant.
    for body in [YES, NO] {
        let (status, cmds) = answer(RemoteRole::Full, None, body);
        assert_eq!(status, 200);
        assert_eq!(cmds.len(), 1);
        for c in cmds {
            assert_eq!(
                e.run_remote_command(c, 3.0),
                Err(CARD_ANSWER_REFUSED.to_string())
            );
        }
    }
    assert_eq!(e.status, CARD_ANSWER_REFUSED);
    assert!(e.pending_phone_assistant.is_empty(), "nothing was queued");
    assert!(CARD_ANSWER_REFUSED.ends_with('.'));

    // A room, show, guest or game link may not answer at all, paired or not.
    for role in [
        RemoteRole::Room,
        RemoteRole::Show,
        RemoteRole::Guest,
        RemoteRole::Game,
    ] {
        for phone in [None, Some("phone-x")] {
            let (status, cmds) = answer(role, phone, YES);
            assert_eq!(status, 403, "{role:?} {phone:?}");
            assert!(cmds.is_empty(), "{role:?} {phone:?}");
        }
    }
    assert!(taken(&e).is_empty());
}

#[test]
fn a_bare_or_unattributed_card_answer_is_never_taken() {
    let approve = RemoteCommand::AssistantApprove {
        id: "card-1".into(),
        allow: true,
    };
    // Bare: it cannot say who sent it.
    assert_eq!(copilot_card_answer(&approve), None);
    for (asker, taken) in [
        (CompanionAsker::Owner, true),
        (CompanionAsker::Phone, true),
        (CompanionAsker::Voice, true),
        (CompanionAsker::RoomPhone, false),
        (CompanionAsker::GuestPhone, false),
        (CompanionAsker::OutsideAi, false),
        (CompanionAsker::CoPilot, false),
    ] {
        let wrapped = RemoteCommand::Asked {
            asker,
            who: None,
            command: Box::new(approve.clone()),
        };
        assert_eq!(copilot_card_answer(&wrapped).is_some(), taken, "{asker:?}");
    }
    // A wrapped companion message is not a card answer.
    let tell = RemoteCommand::Asked {
        asker: CompanionAsker::Phone,
        who: None,
        command: Box::new(RemoteCommand::CompanionTell("yes".into())),
    };
    assert_eq!(copilot_card_answer(&tell), None);

    // Through the session, every refused asker is told the same plain sentence.
    let mut e = Editor::new(demo_project(), None);
    for asker in [
        CompanionAsker::GuestPhone,
        CompanionAsker::OutsideAi,
        CompanionAsker::CoPilot,
    ] {
        let wrapped = RemoteCommand::Asked {
            asker,
            who: None,
            command: Box::new(approve.clone()),
        };
        assert_eq!(
            e.run_remote_command(wrapped, 1.0),
            Err(CARD_ANSWER_REFUSED.to_string()),
            "{asker:?}"
        );
    }
    assert!(e.pending_phone_assistant.is_empty());
}
