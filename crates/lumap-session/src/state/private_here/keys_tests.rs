//! The keys of a show's links never reach a file: a show is saved with a webhook, a room
//! shortcut and a camera's password, and what was written is searched for each of them.

use super::*;
use crate::this_computer::{ThisComputer, FILE_NAME, LOCK_FILE};
use lumap_control::web::RemoteCommand;
use lumap_core::project::{demo_project, Source, SourceKind};
use lumap_core::shortcuts::ShortcutTarget;
use lumap_core::smart_home::InboundHookConfig;
use lumap_sources::live_input::camera::{CameraBackend, CameraCredentials, FakeCamera};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PASSWORD: &str = "made-up-pear-9";

/// A computer: a folder for shows and its settings folder.
struct Computer(tempfile::TempDir);

impl Computer {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn settings(&self) -> PathBuf {
        self.0.path().join("computer")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn open(&self, show: &Path) -> Editor {
        let cameras: Arc<dyn CameraBackend> =
            Arc::new(FakeCamera::solid("Desk Cam (keys test)", 8, 8, [1; 4]));
        Editor::open_in(show, cameras, Some(self.settings())).unwrap()
    }

    /// A new show at `name`, opened.
    fn new_show(&self, name: &str) -> Editor {
        let path = self.file(name);
        demo_project().save(&path).unwrap();
        self.open(&path)
    }

    fn kept(&self) -> String {
        std::fs::read_to_string(self.settings().join(FILE_NAME)).unwrap_or_default()
    }
}

/// Makes a webhook and a room shortcut in `e`; returns the hook's secret and the shortcut's key.
fn make_links(e: &mut Editor) -> (String, String) {
    let id = e
        .add_inbound_hook(InboundHookConfig {
            id: "doorbell".into(),
            name: "Doorbell".into(),
            secret: String::new(),
        })
        .unwrap();
    let secret = e.project.smart_home.inbound_hook(&id).unwrap().secret.clone();
    let shortcut = e
        .create_room_shortcut("Bedtime", &ShortcutTarget::ToggleFocus, None)
        .unwrap();
    assert!(secret.len() >= 32 && shortcut.secret_token.len() >= 32);
    (secret, shortcut.secret_token)
}

fn knock(e: &mut Editor, secret: &str) -> bool {
    let hook = RemoteCommand::InboundHook {
        hook_id: "doorbell".into(),
        secret: Some(secret.into()),
        payload_json: "{}".into(),
    };
    e.run_remote_command(hook, 1.0).is_ok()
}

#[test]
fn a_saved_show_holds_no_webhook_secret_shortcut_key_or_camera_password() {
    let pc = Computer::new();
    let mut e = pc.new_show("mine.lumap.toml");
    let (secret, key) = make_links(&mut e);
    // A camera whose password was typed here, and one whose address was pasted with it.
    let url = "http://127.0.0.1:9/shot.jpg";
    e.project.sources.push(Source {
        id: "Garden".into(),
        kind: SourceKind::Camera { device: url.into() },
    });
    let creds = CameraCredentials {
        username: "ann".into(),
        password: PASSWORD.into(),
    };
    e.type_camera_password(url, "Garden", creds, false);
    e.save().unwrap();
    e.autosave_now();

    let mut written = String::new();
    for entry in std::fs::read_dir(pc.0.path()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            written += &std::fs::read_to_string(&path).unwrap();
        }
    }
    assert!(written.contains("doorbell") && written.contains("Bedtime"));
    for gone in [secret.as_str(), key.as_str(), PASSWORD, "secret"] {
        assert!(!written.contains(gone), "{gone} is in a file of the show");
    }
    // They are this computer's, and the camera's password is not even there.
    let kept = pc.kept();
    assert!(kept.contains(&secret) && kept.contains(&key), "{kept}");
    assert!(!kept.contains(PASSWORD));
    assert!(!format!("{:?} {:?}", e.here.book, e.project.keys()).contains(&secret));
}

#[test]
fn the_links_still_open_after_lumap_starts_again_and_a_friend_gets_none() {
    let pc = Computer::new();
    let mut e = pc.new_show("mine.lumap.toml");
    let (secret, key) = make_links(&mut e);
    e.save().unwrap();
    drop(e);

    let show = pc.file("mine.lumap.toml");
    let mut again = pc.open(&show);
    assert!(!again.status.contains("no secret"), "{}", again.status);
    assert!(knock(&mut again, &secret));
    assert!(again.trigger_room_shortcut("bedtime", &key, 10_000).is_ok());
    // Saved under another name, the copy's links are this computer's too.
    again.save_as(&pc.file("copy.lumap.toml")).unwrap();
    assert!(knock(&mut pc.open(&pc.file("copy.lumap.toml")), &secret));

    // The file sent to a friend: the links are there, and open for nobody.
    let friend = Computer::new();
    let sent = friend.file("sent.lumap.toml");
    std::fs::copy(&show, &sent).unwrap();
    let mut theirs = friend.open(&sent);
    assert!(theirs.status.contains("no secret"), "{}", theirs.status);
    assert!(!knock(&mut theirs, &secret));
    assert!(theirs.trigger_room_shortcut("bedtime", &key, 10_000).is_err());
    assert!(friend.kept().is_empty());
}

#[test]
fn an_old_show_with_keys_in_its_file_is_said_once_and_loses_them_on_the_first_save() {
    let pc = Computer::new();
    let show = pc.file("old.lumap.toml");
    let mut old = demo_project().to_toml().unwrap();
    old.push_str(
        "\n[[smart_home.inbound_hooks]]\nid = \"doorbell\"\nsecret = \"OLD-HOOK-SECRET\"\n\
         \n[[room_shortcuts]]\nid = \"bedtime\"\nlabel = \"Bedtime\"\n\
         secret_token = \"OLD-SHORTCUT-KEY\"\n\n[room_shortcuts.target]\nkind = \"toggle_focus\"\n",
    );
    std::fs::write(&show, &old).unwrap();

    let mut e = pc.open(&show);
    assert!(e.status.contains(KEYS_IN_FILE), "{}", e.status);
    assert!(!e.status.contains("OLD-"), "{}", e.status);
    assert!(knock(&mut e, "OLD-HOOK-SECRET"), "it works as it did");
    // Opening changes no file.
    assert_eq!(std::fs::read_to_string(&show).unwrap(), old);

    e.save().unwrap();
    let written = std::fs::read_to_string(&show).unwrap();
    assert!(!written.contains("OLD-") && written.contains("doorbell"), "{written}");
    let kept = pc.kept();
    assert!(kept.contains("OLD-HOOK-SECRET") && kept.contains("OLD-SHORTCUT-KEY"));
    drop(e);

    let mut again = pc.open(&show);
    assert!(!again.status.contains(KEYS_IN_FILE), "said once: {}", again.status);
    assert!(knock(&mut again, "OLD-HOOK-SECRET"));
    assert!(again
        .trigger_room_shortcut("bedtime", "OLD-SHORTCUT-KEY", 10_000)
        .is_ok());
}

#[test]
fn an_old_file_keeps_its_keys_while_this_computer_cannot_take_them() {
    let pc = Computer::new();
    let show = pc.file("old.lumap.toml");
    let mut old = demo_project().to_toml().unwrap();
    old.push_str("\n[[smart_home.inbound_hooks]]\nid = \"doorbell\"\nsecret = \"OLD-HOOK-SECRET\"\n");
    std::fs::write(&show, &old).unwrap();
    let mut e = pc.open(&show);
    std::fs::create_dir_all(pc.settings()).unwrap();
    let held = crate::folders::hold_lock(&pc.settings().join(LOCK_FILE)).unwrap();
    e.show_mode = true; // nothing waits for the file during a show
    assert!(e.save().is_err(), "the only copy of the key is not written over");
    assert_eq!(std::fs::read_to_string(&show).unwrap(), old);
    drop(held);
    e.show_mode = false;
    e.save().unwrap();
    assert!(!std::fs::read_to_string(&show).unwrap().contains("OLD-"));
    assert!(pc.kept().contains("OLD-HOOK-SECRET"));
}

#[test]
fn a_key_made_new_replaces_the_kept_one_and_a_removed_link_leaves_none() {
    let pc = Computer::new();
    let mut e = pc.new_show("mine.lumap.toml");
    let (secret, key) = make_links(&mut e);
    e.save().unwrap();
    let fresh = e.regenerate_room_shortcut_secret("bedtime").unwrap();
    assert_ne!(fresh, key);
    assert!(e.remove_inbound_hook("doorbell"));
    e.save().unwrap();
    let book = ThisComputer::load(&pc.settings()).0;
    let kept = book.shows.values().next().unwrap();
    assert!(kept.hook_keys.is_empty(), "{}", pc.kept());
    assert_eq!(kept.shortcut_keys["bedtime"], fresh);
    assert!(!pc.kept().contains(&secret) && !pc.kept().contains(&key));
    // Undo brings the webhook back with its key, which the next save keeps again.
    assert!(e.undo());
    assert!(knock(&mut e, &secret));
    e.save().unwrap();
    assert!(pc.kept().contains(&secret));
}

#[test]
fn a_recovered_draft_has_the_keys_of_the_show_it_is_of() {
    let pc = Computer::new();
    let mut e = pc.new_show("mine.lumap.toml");
    e.save().unwrap();
    let (secret, _) = make_links(&mut e);
    // Never saved: only the autosave beside the file has the webhook, without its key.
    e.autosave_now();
    let auto = crate::autosave::autosave_path(&pc.file("mine.lumap.toml"));
    let draft = std::fs::read_to_string(&auto).unwrap();
    assert!(draft.contains("doorbell") && !draft.contains(&secret));
    drop(e);
    let mut again = pc.open(&pc.file("mine.lumap.toml"));
    assert!(again.project.smart_home.inbound_hooks.is_empty());
    again.recovery = Some(auto);
    assert!(again.recover(), "{}", again.status);
    assert!(knock(&mut again, &secret));
}
