//! The note about last night's show on a phone, through the phone remote's real socket: who reads
//! it, who may take it away with *Noted*, and that a note nobody has read stays.

use crate::resume_note::LastNightNote;
use crate::state::Editor;
use lumap_control::web::RemoteRole;
use lumap_core::project::demo_project;

const SAID: &str = "Projector left is off. Turn it on and the show comes up.";

/// An editor with the note up and its phone remote running, its list of phones in the folder.
fn room() -> (Editor, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    e.use_phone_store_dir(dir.path());
    e.start_ephemeral_remote();
    e.stage.last_night = Some(LastNightNote {
        show: "Garden".into(),
        said: SAID.into(),
        waiting: vec!["left".into()],
        ..LastNightNote::default()
    });
    e.poll_remote(1.0);
    (e, dir)
}

/// One request with `role`'s link, then the editor's next look at what came in.
fn ask(e: &mut Editor, role: RemoteRole, line: &str, body: &str, now: f64) -> (u16, String) {
    use std::io::{Read, Write};
    let remote = e.remote.as_ref().unwrap();
    let token = remote.role_token(role);
    let mut s = std::net::TcpStream::connect(("127.0.0.1", remote.addr().port())).unwrap();
    write!(
        s,
        "{line} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    e.poll_remote(now);
    let status = resp.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, resp)
}

fn noted(e: &mut Editor, role: RemoteRole, line: &str, now: f64) -> u16 {
    let body = serde_json::json!({ "address": "/show/last_night_noted", "value": line });
    ask(e, role, "POST /api/param", &body.to_string(), now).0
}

fn reads_it(e: &mut Editor, role: RemoteRole, now: f64) -> bool {
    let (status, said) = ask(e, role, "GET /api/state", "", now);
    assert_eq!(status, 200, "{role:?}");
    said.contains(SAID)
}

#[test]
fn a_phone_that_runs_the_show_reads_the_note_and_takes_it_away() {
    for role in [RemoteRole::Full, RemoteRole::Show] {
        let (mut e, _dir) = room();
        let line = e.stage.last_night.as_ref().unwrap().line();
        assert!(reads_it(&mut e, role, 2.0), "{role:?}");
        assert_eq!(noted(&mut e, role, &line, 3.0), 200, "{role:?}");
        assert!(e.stage.last_night.is_none(), "gone in the app at once");
        assert!(!reads_it(&mut e, role, 4.0), "and on the phone");
    }
}

#[test]
fn the_room_link_only_reads_it_and_a_guest_or_a_player_does_not_even_that() {
    let (mut e, _dir) = room();
    let line = e.stage.last_night.as_ref().unwrap().line();
    for (role, reads) in [
        (RemoteRole::Room, true),
        (RemoteRole::Guest, false),
        (RemoteRole::Game, false),
    ] {
        assert_eq!(reads_it(&mut e, role, 2.0), reads, "{role:?}");
        assert_eq!(noted(&mut e, role, &line, 3.0), 403, "{role:?}");
        assert!(e.stage.last_night.is_some(), "{role:?}");
    }
}

#[test]
fn noted_for_the_old_words_leaves_what_nobody_has_read() {
    let (mut e, _dir) = room();
    let old = e.stage.last_night.as_ref().unwrap().line();
    if let Some(note) = e.stage.last_night.as_mut() {
        note.displays_seen(&[]);
    }
    noted(&mut e, RemoteRole::Full, &old, 2.0);
    let note = e.stage.last_night.clone().unwrap();
    assert_ne!(note.line(), old);
    noted(&mut e, RemoteRole::Full, &note.line(), 3.0);
    assert!(e.stage.last_night.is_none());
}
