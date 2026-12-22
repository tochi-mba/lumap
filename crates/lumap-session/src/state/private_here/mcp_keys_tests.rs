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
