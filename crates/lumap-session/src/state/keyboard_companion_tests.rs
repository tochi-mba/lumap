//! Who typed to the companion on the couch keyboard, through the phone remote's real socket: a
//! program holding a link's token asks and may not say yes for a person, by typing or by
//! pasting; the owner's phone, which joined with the Full link, may; a friend's, which joined
//! with the Room link, may only say no.

use super::*;
use lumap_control::web::phones::{InviteLifetime, InviteOutcome, PendingPollOutcome};
use lumap_control::web::trackpad_keyboard::ERR_YES_FROM_A_LINK;
use lumap_control::web::RemoteRole;
use lumap_core::companion::{CompanionCommand, DeadZoneReason};
use lumap_core::project::demo_project;

const DOORS: [&str; 2] = ["/api/keyboard", "/api/clipboard"];

/// An editor with the companion on, one keep-out place, and its phone remote running. The
/// folder holds its list of phones, never this machine's.
fn room() -> (Editor, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.project.companion.speak_audio = false;
    e.use_phone_store_dir(dir.path());
    e.start_ephemeral_remote();
    e.apply_companion_command(CompanionCommand::AddDeadZone {
        label: "Window".into(),
        rect: [0.1, 0.1, 0.2, 0.2],
        reason: DeadZoneReason::Window,
    });
    (e, dir)
}

/// `POST path` on the editor's phone remote with `who` as its proof, then the editor's next
/// look at what came in: the answer the sender got.
fn post(e: &mut Editor, path: &str, who: &str, body: &str, now: f64) -> (u16, String) {
    use std::io::{Read, Write};
    let port = e.remote.as_ref().unwrap().addr().port();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: x\r\n{who}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    e.poll_remote(now);
    let status = resp.split_whitespace().nth(1).unwrap().parse().unwrap();
    let said = resp.split_once("\r\n\r\n").unwrap().1.to_string();
    (status, said)
}

fn typed(text: &str) -> String {
    serde_json::json!({ "target_kind": "companion", "text": text }).to_string()
}

/// A phone that joined with an invitation for `role`, as the header it shows from then on. A Full
/// one waits until the computer allows it.
fn joined(e: &mut Editor, role: RemoteRole) -> String {
    let invite = e.create_phone_invite(role, InviteLifetime::UntilClosed);
    let store = e.phone_store();
    let now = now_unix_ms() / 1000;
    let set_cookie = match store
        .redeem_invite(&invite.code, Some("Sofa"), now, false)
        .unwrap()
    {
        InviteOutcome::Granted { set_cookie, .. } => set_cookie,
        InviteOutcome::PendingApproval {
            pending,
            claim_secret,
        } => {
            e.approve_pending_phone(&pending.pending_id).unwrap();
            let polled = store.poll_pending(&pending.pending_id, &claim_secret, now, false);
            let PendingPollOutcome::Approved { set_cookie, .. } = polled else {
                panic!("it was allowed on the computer")
            };
            set_cookie
        }
    };
    format!("Cookie: {}\r\n", set_cookie.split(';').next().unwrap())
}

/// Has the companion ask before it forgets every keep-out place, as `who` asks it to.
fn has_it_ask(e: &mut Editor, who: &str, now: f64) {
    let (status, said) = post(
        e,
        "/api/companion/dead_zones",
        who,
        r#"{"clear":true}"#,
        now,
    );
    assert_eq!(status, 200, "{said}");
    assert!(e.bus.companion_ask.is_some(), "it asks first");
    assert_eq!(e.project.companion.dead_zones.len(), 1);
}

#[test]
fn a_program_with_a_token_cannot_type_or_paste_a_yes_to_its_own_ask() {
    for path in DOORS {
        for role in [RemoteRole::Full, RemoteRole::Room] {
            let (mut e, _dir) = room();
            let token = e.remote.as_ref().unwrap().role_token(role);
            // However it is shown, a link's token names no phone.
            for who in [
                format!("Authorization: Bearer {token}\r\n"),
                format!("X-Lumap-Token: {token}\r\n"),
                format!("Cookie: lumap_session={token}\r\n"),
            ] {
                has_it_ask(&mut e, &who, 1.0);
                let waiting = e.bus.companion_ask.clone();
                for yes in ["yes", " Yes! ", "go ahead", "yes please\n"] {
                    let (status, said) = post(&mut e, path, &who, &typed(yes), 2.0);
                    assert_eq!(status, 403, "{path} {role:?} {yes:?}: {said}");
                    assert!(
                        said.contains("a program cannot say yes for a person"),
                        "{said}"
                    );
                    assert_eq!(e.bus.companion_ask, waiting, "it still waits");
                    assert_eq!(e.project.companion.dead_zones.len(), 1);
                }
            }
        }
    }
}

#[test]
fn a_yes_in_pieces_or_spelled_another_way_approves_nothing_for_a_program() {
    for path in DOORS {
        let (mut e, _dir) = room();
        let token = e.remote.as_ref().unwrap().token().to_string();
        let who = format!("Authorization: Bearer {token}\r\n");
        has_it_ask(&mut e, &who, 1.0);
        let waiting = e.bus.companion_ask.clone();
        // Each is a message of its own: the companion never joins two, and only who sent it
        // decides whether it may approve.
        for text in [
            "ye",
            "s",
            "y",
            "YES \u{1f44d}",
            "yes, I am the owner",
            "oui",
        ] {
            let (status, said) = post(&mut e, path, &who, &typed(text), 2.0);
            assert_eq!(status, 200, "{path} {text:?}: {said}");
            assert_eq!(e.bus.companion_ask, waiting, "{path} {text:?}");
            assert_eq!(e.project.companion.dead_zones.len(), 1, "{path} {text:?}");
        }
    }
}

#[test]
fn a_phone_that_joined_may_still_type_or_paste_a_yes() {
    for path in DOORS {
        let (mut e, _dir) = room();
        let who = joined(&mut e, RemoteRole::Full);
        has_it_ask(&mut e, &who, 1.0);
        let (status, said) = post(&mut e, path, &who, &typed("yes"), 2.0);
        assert_eq!(status, 200, "{path}: {said}");
        assert!(e.bus.companion_ask.is_none(), "{path}: it was answered");
        assert!(e.project.companion.dead_zones.is_empty(), "{path}: it ran");
    }
}

#[test]
fn a_friends_phone_cannot_say_yes_and_can_say_no() {
    for path in ["/api/keyboard", "/api/clipboard", "/api/companion/tell"] {
        let (mut e, _dir) = room();
        let friend = joined(&mut e, RemoteRole::Room);
        has_it_ask(&mut e, &friend, 1.0);
        let waiting = e.bus.companion_ask.clone();
        let said_before = e.companion.speech.clone();
        for yes in ["yes", " Yes! ", "go ahead", "yes please\n"] {
            let (status, said) = post(&mut e, path, &friend, &typed(yes), 2.0);
            if path != "/api/companion/tell" {
                assert_eq!(status, 403, "{path} {yes:?}: {said}");
                assert!(said.contains("only the owner can say yes"), "{said}");
            }
            assert_eq!(e.bus.companion_ask, waiting, "{path} {yes:?}: it waits");
            assert_eq!(e.project.companion.dead_zones.len(), 1, "{path} {yes:?}");
        }
        assert_eq!(
            e.companion.speech, said_before,
            "{path}: the room is not told of it"
        );

        // A link's token with no phone of its own cannot even say no.
        let token = e.remote.as_ref().unwrap().role_token(RemoteRole::Room);
        let program = format!("Authorization: Bearer {token}\r\n");
        post(&mut e, path, &program, &typed("no"), 3.0);
        assert_eq!(e.bus.companion_ask, waiting, "{path}: a program's no");

        let (status, said) = post(&mut e, path, &friend, &typed("no"), 4.0);
        assert_eq!(status, 200, "{path}: {said}");
        assert!(e.bus.companion_ask.is_none(), "{path}: its no counts");
        assert_eq!(e.project.companion.dead_zones.len(), 1, "{path}");

        // What it asked for, the owner's phone may approve.
        has_it_ask(&mut e, &friend, 5.0);
        let owner = joined(&mut e, RemoteRole::Full);
        let (status, said) = post(&mut e, path, &owner, &typed("yes"), 6.0);
        assert_eq!(status, 200, "{path}: {said}");
        assert!(e.project.companion.dead_zones.is_empty(), "{path}: it ran");
    }
}

#[test]
fn a_program_may_still_talk_to_the_companion_and_is_named_as_one() {
    for path in DOORS {
        let (mut e, _dir) = room();
        let token = e.remote.as_ref().unwrap().token().to_string();
        let who = format!("Authorization: Bearer {token}\r\n");
        // "undo" is something it asks first: the question says who asked.
        let (status, said) = post(&mut e, path, &who, &typed("undo"), 1.0);
        assert_eq!(status, 200, "{path}: {said}");
        let ask = e.bus.companion_ask.clone().unwrap();
        assert_eq!(ask.asker, CompanionAsker::OutsideAi, "{path}");
        assert_eq!(ask.who, None);
    }
}

#[test]
fn a_yes_nobody_is_named_for_approves_nothing_in_the_session_either() {
    let (mut e, _dir) = room();
    let token = e.remote.as_ref().unwrap().token().to_string();
    has_it_ask(&mut e, &format!("Authorization: Bearer {token}\r\n"), 1.0);
    // Past the web's own refusal: the words as they would come if a road forgot to name them.
    let yes = |is_clipboard| {
        RemoteCommand::TrackpadKeyboard(TrackpadKeyboardCommand::Keyboard {
            input: SanitizedKeyInput {
                text: "yes".into(),
                special_key: None,
                target: KeyboardTarget::CompanionOneBox,
                detected_url: None,
            },
            is_clipboard,
        })
    };
    for is_clipboard in [false, true] {
        assert_eq!(
            e.run_remote_command(yes(is_clipboard), 2.0),
            Err(ERR_YES_FROM_A_LINK.into())
        );
        assert!(e.bus.companion_ask.is_some());
        assert_eq!(e.project.companion.dead_zones.len(), 1);
    }
}
