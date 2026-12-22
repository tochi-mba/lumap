//! An outside AI's key outlives a restart and ends when it is revoked, and it stands in this
//! computer's settings and nowhere else.

use super::*;
use crate::this_computer::{ThisComputer, FILE_NAME, LOCK_FILE};
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::{CameraBackend, FakeCamera};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PROFILES: [McpProfile; 3] = [McpProfile::Companion, McpProfile::Show, McpProfile::Studio];

/// A computer with a show saved on it.
struct Computer {
    dir: tempfile::TempDir,
}

impl Computer {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        demo_project()
            .save(&dir.path().join("mine.lumap.toml"))
            .unwrap();
        Self { dir }
    }

    fn settings(&self) -> PathBuf {
        self.dir.path().join("computer")
    }

    fn show(&self) -> PathBuf {
        self.dir.path().join("mine.lumap.toml")
    }

    /// lumap started here, its remote on.
    fn start(&self) -> Editor {
        let desk = FakeCamera::solid("Desk Cam (keys test)", 8, 8, [1, 2, 3, 255]);
        let cameras: Arc<dyn CameraBackend> = Arc::new(desk);
        let mut e = Editor::open_in(&self.show(), cameras, Some(self.settings())).unwrap();
        e.set_remote_port_in(free_port(), None).unwrap();
        e
    }
}

fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    l.local_addr().unwrap().port()
}

fn keys(e: &Editor) -> Vec<String> {
    let remote = e.remote.as_ref().unwrap();
    PROFILES.iter().map(|&p| remote.mcp_token(p)).collect()
}

fn text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

#[test]
fn a_key_is_the_same_after_a_restart_and_is_in_no_show() {
    let pc = Computer::new();
    let mut e = pc.start();
    let first = keys(&e);
    e.save().unwrap();
    let file = text(&pc.settings().join(FILE_NAME));
    for key in &first {
        assert!(
            file.contains(key.as_str()),
            "kept in this computer's own file"
        );
        assert!(
            !text(&pc.show()).contains(key.as_str()),
            "the show holds a key"
        );
    }
    let printed = format!("{:?}", ThisComputer::load(&pc.settings()).0);
    assert!(first.iter().all(|k| !printed.contains(k.as_str())));
    // The remote off and on again, and then lumap itself.
    e.set_remote_port_in(0, None).unwrap();
    e.set_remote_port_in(free_port(), None).unwrap();
    assert_eq!(keys(&e), first);
    drop(e);
    assert_eq!(keys(&pc.start()), first);
}

#[test]
fn a_revoked_key_stays_dead_after_a_restart_and_the_others_live() {
    let pc = Computer::new();
    let mut e = pc.start();
    let first = keys(&e);
    assert!(e.revoke_mcp_key(McpProfile::Studio));
    assert_eq!(e.status, REVOKED);
    let now = keys(&e);
    assert_eq!(now[..2], first[..2]);
    assert_ne!(now[2], first[2]);
    assert!(!e.status.contains(&now[2]) && !e.status.contains(&first[2]));
    drop(e);
    assert_eq!(keys(&pc.start()), now);
    assert!(!text(&pc.settings().join(FILE_NAME)).contains(&first[2]));
}

/// Without the answer being held on to, turning the remote off and on brought the old key back.
#[test]
fn a_revoked_key_stays_dead_when_it_cannot_be_written_and_is_written_later() {
    let pc = Computer::new();
    let mut e = pc.start();
    let first = keys(&e);
    let held = crate::folders::hold_lock(&pc.settings().join(LOCK_FILE)).unwrap();
    assert!(!e.revoke_mcp_key(McpProfile::Studio));
    assert_eq!(e.status, KEY_NOT_KEPT);
    let now = keys(&e);
    assert_ne!(now[2], first[2]);
    e.set_remote_port_in(0, None).unwrap();
    e.set_remote_port_in(free_port(), None).unwrap();
    assert_eq!(keys(&e), now, "the old key is not back");
    drop(held);
    assert!(e.revoke_mcp_key(McpProfile::Companion));
    let now = keys(&e);
    drop(e);
    assert_eq!(keys(&pc.start()), now);
    assert!(!text(&pc.settings().join(FILE_NAME)).contains(&first[2]));
}

#[test]
fn a_damaged_or_shared_key_in_the_file_is_never_used() {
    let pc = Computer::new();
    let same = "0123456789abcdef0123456789abcdef";
    ThisComputer::change(&pc.settings(), |c| {
        c.mcp_keys.insert("companion".into(), String::new());
        c.mcp_keys.insert("show".into(), same.into());
        c.mcp_keys.insert("studio".into(), same.into());
    })
    .unwrap();
    let now = keys(&pc.start());
    assert!(now.iter().all(|k| k.len() == 32 && k != same), "{now:?}");
    assert_eq!(keys(&pc.start()), now, "the new ones are kept instead");
}

/// What a tool call that would change something is answered over the real socket.
fn say_something(e: &Editor) -> String {
    use std::io::{Read, Write};
    let remote = e.remote.as_ref().unwrap();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], remote.addr().port()));
    let key = remote.mcp_token(McpProfile::Studio);
    let call = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"companion_say","arguments":{"text":"hello"}}}"#;
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
    write!(
        s,
        "POST /api/companion/mcp HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {key}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{call}",
        call.len()
    )
    .unwrap();
    let mut raw = String::new();
    s.read_to_string(&mut raw).unwrap();
    raw
}

/// Without the note beside the keys an AI paused yesterday is let in again by a restart, before
/// anybody pressed Resume.
#[test]
fn a_pause_outlives_a_restart_and_an_ai_is_refused_from_the_start() {
    let pc = Computer::new();
    let mut e = pc.start();
    assert_eq!(e.programs_start_paused(), None);
    assert!(e.keep_pause(true, true));
    drop(e);

    let mut e = pc.start();
    assert_eq!(e.programs_start_paused(), Some(STARTS_AS_LEFT));
    let said = say_something(&e);
    assert!(said.contains("Paused at the editor"), "{said}");
    assert!(e.remote.as_ref().unwrap().drain().is_empty());
    // The remote off and on: still paused.
    e.set_remote_port_in(0, None).unwrap();
    e.set_remote_port_in(free_port(), None).unwrap();
    assert!(say_something(&e).contains("Paused at the editor"));
    assert!(e.keep_pause(false, true));
    drop(e);

    let mut e = pc.start();
    assert_eq!(e.programs_start_paused(), None);
    assert!(!say_something(&e).contains("Paused at the editor"));
}

#[test]
fn a_file_that_cannot_be_read_or_made_no_sense_starts_paused() {
    let pc = Computer::new();
    std::fs::create_dir_all(pc.settings().join(FILE_NAME)).unwrap();
    let mut e = pc.start();
    assert_eq!(e.programs_start_paused(), Some(STARTS_UNREAD));
    assert!(say_something(&e).contains("Paused at the editor"));
    assert!(!e.keep_pause(true, false), "it cannot be written either");
    drop(e);

    std::fs::remove_dir(pc.settings().join(FILE_NAME)).unwrap();
    std::fs::write(pc.settings().join(FILE_NAME), "programs_paused = tr").unwrap();
    let mut e = pc.start();
    assert_eq!(e.programs_start_paused(), Some(STARTS_UNREAD));
    assert!(e.keep_pause(false, true));
    assert_eq!(e.programs_start_paused(), None);
}
