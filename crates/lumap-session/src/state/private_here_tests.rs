//! A show someone sent, opened on this computer: what it brings, what it may call, and what a
//! save writes. Every "nobody was called" is asked of a real socket on this computer.

use super::*;
use crate::this_computer::{FILE_NAME, LOCK_FILE};
use lumap_core::rules::{Notification, Rule, RuleAction};
use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;

const TOKEN: &str = "SECRET-TOKEN";
const HOME: &str = "http://homeassistant.local:8123";

/// A folder with a show in it, and this computer's settings folder.
struct Place {
    dir: tempfile::TempDir,
}

impl Place {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn show(&self) -> PathBuf {
        self.dir.path().join("sent.lumap.toml")
    }

    fn computer(&self) -> PathBuf {
        self.dir.path().join("computer")
    }

    fn write(&self, smart_home: &str) {
        std::fs::write(self.show(), format!("{START}{smart_home}")).unwrap();
    }

    fn open(&self) -> Editor {
        Editor::open_in(
            &self.show(),
            lumap_sources::live_input::camera::backend(),
            Some(self.computer()),
        )
        .unwrap()
    }

    fn file(&self) -> String {
        std::fs::read_to_string(self.show()).unwrap()
    }

    fn book(&self) -> ThisComputer {
        ThisComputer::load(&self.computer()).0
    }
}

const START: &str = r#"
schema_version = 2
name = "sent"

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "red"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]

[[surfaces]]
id = "s"
output = "o"
source = "red"
"#;

/// The part of a show's file that [`calls`] writes.
#[derive(serde::Serialize)]
struct Part {
    smart_home: lumap_core::smart_home::SmartHomeConfig,
    rules: Vec<Rule>,
}

/// A target `t` at `url` and a rule that calls it on every notification.
fn calls(url: &str, ha: bool, service: &str) -> String {
    calls_with(url, ha, service, "{}")
}

/// [`calls`], with `payload` sent.
fn calls_with(url: &str, ha: bool, service: &str, payload: &str) -> String {
    let p = Project {
        smart_home: lumap_core::smart_home::SmartHomeConfig {
            targets: vec![SmartHomeTarget {
                id: "t".into(),
                name: "Lamp".into(),
                url: url.into(),
                bearer_token: String::new(),
                is_home_assistant: ha,
            }],
            ..Default::default()
        },
        rules: vec![Rule {
            actions: vec![RuleAction::CallWebhook {
                target_id: "t".into(),
                service: service.into(),
                payload_json: payload.into(),
            }],
            ..rule(service)
        }],
        ..Project::default()
    };
    toml::to_string(&Part {
        smart_home: p.smart_home,
        rules: p.rules,
    })
    .unwrap()
}

fn rule(service: &str) -> Rule {
    Rule {
        id: "ring".into(),
        name: "Ring".into(),
        enabled: true,
        trigger: lumap_core::rules::RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![RuleAction::CallWebhook {
            target_id: "t".into(),
            service: service.into(),
            payload_json: "{}".into(),
        }],
        cooldown_seconds: 0.0,
    }
}

fn ring(e: &mut Editor, at: f64) {
    let n = Notification::new("bell", &format!("ring {at}"), "");
    assert_eq!(e.dispatch_notification(n, at), 1);
}

fn listener() -> (TcpListener, String) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    (l, url)
}

/// Nobody has called `l`.
fn quiet(l: &TcpListener) {
    l.set_nonblocking(true).unwrap();
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(l.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    l.set_nonblocking(false).unwrap();
}

/// Answers one call to `l` and gives what it said.
fn heard(l: &TcpListener) -> String {
    l.set_nonblocking(true).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    let (mut sock, _) = loop {
        match l.accept() {
            Ok(got) => break got,
            Err(e) => {
                assert_eq!(e.kind(), ErrorKind::WouldBlock);
                assert!(Instant::now() < until, "nobody called");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    };
    sock.set_nonblocking(false).unwrap();
    let mut raw = Vec::new();
    let mut chunk = [0u8; 512];
    // The whole head, then as many bytes as it says.
    let whole = |raw: &[u8]| {
        let text = String::from_utf8_lossy(raw).into_owned();
        text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
            let length = head.lines().find_map(|l| {
                let (name, value) = l.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse().ok())?
            });
            body.len() >= length.unwrap_or(0usize)
        })
    };
    while !whole(&raw) {
        let n = sock.read(&mut chunk).unwrap();
        assert!(n > 0, "unexpected end");
        raw.extend_from_slice(&chunk[..n]);
    }
    sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
        .unwrap();
    String::from_utf8(raw).unwrap()
}

/// An older show that holds a token and safety alert sources.
fn old_show(place: &Place) {
    place.write(&format!(
        r#"
[[smart_home.targets]]
id = "ha"
name = "Home"
url = "http://homeassistant.local:8123"
bearer_token = "{TOKEN}"
is_home_assistant = true

[focus]
safety_sources = ["Smoke alarm", "Messages"]
"#
    ));
}

#[test]
fn a_sent_shows_token_is_not_taken_without_a_yes_and_leaves_the_file_on_saving() {
    let place = Place::new();
    old_show(&place);
    let mut e = place.open();
    assert!(e.status.contains(TOKEN_IN_FILE), "{}", e.status);
    assert!(!e.status.contains(TOKEN));
    let asked = e.here_questions();
    assert_eq!(asked.tokens.len(), 1);
    assert_eq!(asked.tokens[0].name, "Home");
    assert_eq!(asked.tokens[0].address, HOME);
    assert!(!asked.tokens[0].replaces);
    assert!(!e
        .with_token_here(e.smart_home_target_here("ha").unwrap())
        .has_token());
    assert!(!e.project.to_toml().unwrap().contains(TOKEN));
    // No: nothing is kept, and it is not asked again even while the file still holds it.
    assert!(e.answer_token(&asked.tokens[0].key, false));
    assert!(place.book().tokens.is_empty());
    assert!(place.file().contains(TOKEN), "opening changes no file");
    drop(e);
    let mut e = place.open();
    assert!(e.here_questions().tokens.is_empty());
    e.save().unwrap();
    assert!(!place.file().contains(TOKEN));
}

#[test]
fn a_kept_token_is_this_computers_and_never_comes_back_into_a_file() {
    let place = Place::new();
    old_show(&place);
    let mut e = place.open();
    let key = e.here_questions().tokens[0].key.clone();
    assert!(e.answer_token(&key, true));
    assert_eq!(place.book().token(HOME), Some(TOKEN));
    // Every way the show is written after an edit, an undo and a redo.
    assert!(e.edit(|p| p.name = "mine".into()));
    e.autosave_now();
    e.flush_disk_writer();
    let auto = crate::autosave::autosave_path(&place.show());
    assert!(!std::fs::read_to_string(&auto).unwrap().contains(TOKEN));
    assert!(e.undo());
    assert!(e.redo());
    e.save().unwrap();
    assert!(!place.file().contains(TOKEN));
    let copy = place.dir.path().join("copy.lumap.toml");
    e.save_as(&copy).unwrap();
    assert!(!std::fs::read_to_string(&copy).unwrap().contains(TOKEN));
    assert!(e
        .with_token_here(e.smart_home_target_here("ha").unwrap())
        .has_token());
    // A draft an older lumap left holds one too: brought back, it stays out of the project.
    old_show(&place);
    std::fs::copy(place.show(), &auto).unwrap();
    let mut e = place.open();
    e.offer_recovery(auto);
    assert!(e.recover());
    assert!(e.status.contains(TOKEN_IN_FILE), "{}", e.status);
    e.save().unwrap();
    assert!(!place.file().contains(TOKEN));
}

#[test]
fn what_is_kept_live_takes_the_token_out_of_the_file_too() {
    let place = Place::new();
    old_show(&place);
    let mut e = place.open();
    e.show_mode = true;
    e.keep_rules_live();
    assert!(e.write_kept(f64::INFINITY));
    assert!(!place.file().contains(TOKEN));
}

#[test]
fn a_show_that_points_your_target_elsewhere_never_gets_your_token() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls(&url, true, "light.turn_on"));
    // This computer's own Home Assistant, under the same target id in another show.
    ThisComputer::change(&place.computer(), |c| {
        c.tokens
            .insert("http://homeassistant.local:8123".into(), TOKEN.into());
    })
    .unwrap();
    let mut e = place.open();
    let call = e.here_questions().calls[0].clone();
    assert!(e.allow_call(&call));
    ring(&mut e, 1.0);
    let said = heard(&l);
    assert!(said.starts_with("POST /api/services/light/turn_on "));
    assert!(!said.contains("Authorization") && !said.contains(TOKEN));
}

#[test]
fn a_sent_shows_webhook_is_held_until_a_yes_and_asked_again_when_it_moves() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls(&format!("{url}/hook?key=QUERY-SECRET"), false, ""));
    let mut e = place.open();
    ring(&mut e, 1.0);
    quiet(&l);
    let (ok, why, _) = e.rules.webhook_status["t"].clone();
    assert!(!ok && why.contains("nobody has said yes"), "{why}");
    assert!(why.contains("/hook") && !why.contains("QUERY-SECRET"));
    let asked = e.here_questions().calls;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].call, format!("{url}/hook"));
    assert_eq!(asked[0].from, ["Ring"]);
    assert!(e.allow_call(&asked[0]));
    // The held call is not sent late; the next one goes.
    quiet(&l);
    ring(&mut e, 2.0);
    assert!(heard(&l).starts_with("POST /hook HTTP/1.1"));
    drop(e);
    // Kept for this show on this computer.
    assert!(place.open().here_questions().is_empty());
    // The file changes the path: another yes.
    place.write(&calls(&format!("{url}/other"), false, ""));
    let mut e = place.open();
    assert_eq!(e.here_questions().calls[0].call, format!("{url}/other"));
    ring(&mut e, 3.0);
    quiet(&l);
}

#[test]
fn a_yes_to_one_home_assistant_service_is_not_a_yes_to_another() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls(&url, true, "light.turn_off"));
    let mut e = place.open();
    let light = e.here_questions().calls[0].clone();
    assert!(e.allow_call(&light));
    drop(e);
    place.write(&calls(&url, true, "lock.unlock"));
    let mut e = place.open();
    ring(&mut e, 1.0);
    quiet(&l);
    let door = e.here_questions().calls;
    assert_eq!(door.len(), 1);
    assert!(door[0].call.ends_with("/api/services/lock/unlock"));
    // No: not asked again, and said why.
    assert!(e.refuse_call(&door[0]));
    assert!(e.here_questions().is_empty());
    ring(&mut e, 2.0);
    quiet(&l);
    assert!(e.rules.webhook_status["t"].1.contains("you said no"));
}

#[test]
fn a_live_show_is_never_asked_over_and_the_status_line_says_the_call_was_held() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls(&url, false, ""));
    let mut e = place.open();
    e.show_mode = true;
    ring(&mut e, 1.0);
    quiet(&l);
    e.poll_webhooks();
    assert!(e.status.contains("Not sent"), "{}", e.status);
    assert!(e.here_questions().is_empty(), "nothing asked while live");
    e.show_mode = false;
    assert_eq!(e.here_questions().calls.len(), 1);
}

#[test]
fn a_wall_button_passes_the_same_gate() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls(&url, false, ""));
    let mut e = place.open();
    let action = rule("").actions[0].clone();
    let why = e.execute_wall_rule_action(&action, 1.0).unwrap_err();
    assert!(why.contains("Not sent"), "{why}");
    quiet(&l);
    let call = e.here_questions().calls[0].clone();
    assert!(e.allow_call(&call));
    e.execute_wall_rule_action(&action, 2.0).unwrap();
    assert!(heard(&l).starts_with("POST / "));
}

#[test]
fn an_address_typed_here_is_a_yes_and_a_change_of_name_is_not() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls("http://127.0.0.1:9/sent", false, ""));
    let mut e = place.open();
    let mut t = e.smart_home_target_here("t").unwrap();
    t.name = "My lamp".into();
    assert!(e.type_smart_home_target(true, t.clone()));
    assert_eq!(e.here_questions().calls.len(), 1, "only its name changed");
    t.url = format!("{url}/mine");
    assert!(e.type_smart_home_target(true, t));
    assert!(e.here_questions().is_empty());
    ring(&mut e, 1.0);
    assert!(heard(&l).starts_with("POST /mine "));
    // Kept: opened again after a save, it is still a yes.
    e.save().unwrap();
    drop(e);
    assert!(place.open().here_questions().is_empty());
}

#[test]
fn a_change_made_another_way_is_not_typed() {
    let place = Place::new();
    let (_l, url) = listener();
    place.write(&calls(&url, false, ""));
    let mut e = place.open();
    let call = e.here_questions().calls[0].clone();
    assert!(e.allow_call(&call));
    let mut moved = e.project.smart_home.targets[0].clone();
    moved.url = format!("{url}/elsewhere");
    assert!(e.update_smart_home_target(moved));
    assert_eq!(e.here_questions().calls.len(), 1);
    // A service someone picks in the rule editor counts, on an address already agreed to.
    let mut ha = e.project.smart_home.targets[0].clone();
    ha.url.clone_from(&url);
    ha.is_home_assistant = true;
    assert!(e.update_smart_home_target(ha));
    assert_eq!(e.here_questions().calls.len(), 0, "no service yet");
    let (before, after) = (rule(""), rule("light.turn_on"));
    assert!(e.replace_rule(after.clone()));
    assert_eq!(e.here_questions().calls.len(), 1, "not through the editor");
    e.typed_rule_calls(&before, &after);
    assert!(e.here_questions().is_empty());
}

#[test]
fn a_home_address_stays_here_and_comes_back_with_its_show() {
    let place = Place::new();
    place.write(&calls(
        "http://smith.example.org:8123",
        true,
        "light.turn_on",
    ));
    let mut e = place.open();
    assert!(e.set_smart_home_allow_non_lan(true));
    let call = e.here_questions().calls[0].clone();
    assert!(
        call.call.contains("smith.example.org"),
        "the window names it"
    );
    e.show_mode = true;
    ring(&mut e, 1.0);
    e.poll_webhooks();
    assert!(!e.status.contains("smith"), "the status line does not");
    assert!(e.status.contains("light.turn_on on Lamp"), "{}", e.status);
    e.show_mode = false;
    e.save().unwrap();
    assert!(!place.file().contains("smith.example.org"));
    drop(e);
    let e = place.open();
    assert_eq!(
        e.smart_home_target_here("t").unwrap().url,
        "http://smith.example.org:8123"
    );
}

#[test]
fn a_sent_show_cannot_list_an_app_as_a_safety_alert() {
    let place = Place::new();
    old_show(&place);
    let mut e = place.open();
    assert!(!e.focus_config().is_safety_source("Messages"));
    assert_eq!(e.here_questions().safety, ["Smoke alarm", "Messages"]);
    // Saved before anybody answered: the file loses the list, the question does not.
    e.save().unwrap();
    assert!(!place.file().contains("Messages"));
    drop(e);
    let mut e = place.open();
    assert_eq!(e.here_questions().safety, ["Smoke alarm", "Messages"]);
    assert!(e.answer_safety(true));
    assert!(e.focus_config().is_safety_source("smoke alarm"));
    assert_eq!(place.book().safety_sources, ["Smoke alarm", "Messages"]);
    // Undo and an edit of Focus never put the list in the show.
    assert!(e.edit_focus("Mute", |c| c.mute_piece_chimes = false));
    assert!(e.undo());
    assert!(e.focus_config().is_safety_source("smoke alarm"));
    e.save().unwrap();
    assert!(!place.file().contains("Smoke alarm"));
    // Answered: another version of the show is not asked about.
    old_show(&place);
    assert!(e.set_safety_sources(&[]));
    drop(e);
    let e = place.open();
    assert!(e.here_questions().safety.is_empty());
    assert!(!e.focus_config().is_safety_source("Messages"));
}

#[test]
fn an_answer_that_cannot_be_written_counts_until_the_show_is_closed_and_says_so() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls(&url, false, ""));
    let mut e = place.open();
    let call = e.here_questions().calls[0].clone();
    let held = hold(&place);
    assert!(!e.allow_call(&call));
    assert_eq!(e.status, ONLY_NOW);
    assert!(e.here_questions().is_empty());
    ring(&mut e, 1.0);
    heard(&l);
    // Taken back in the same way.
    assert!(!e.refuse_call(&call));
    ring(&mut e, 2.0);
    quiet(&l);
    assert!(!e.allow_call(&call));
    drop(held);
    assert!(!place.computer().join(FILE_NAME).exists());
    // Another opening knows nothing of it.
    assert_eq!(place.open().here_questions().calls.len(), 1);
    // Written after all with the next thing that can be.
    assert!(e.set_safety_sources(&["Bell".into()]));
    assert!(place.open().here_questions().is_empty());
}

#[test]
fn every_answer_of_the_window_counts_when_none_can_be_written() {
    for keep in [true, false] {
        let place = Place::new();
        old_show(&place);
        std::fs::create_dir_all(place.computer()).unwrap();
        let held = hold(&place);
        let mut e = place.open();
        let asked = e.here_questions();
        assert!(!asked.tokens.is_empty() && !asked.safety.is_empty());
        let yes = asked.tokens.iter().map(|t| t.key.clone());
        let yes = yes.chain([SAFETY.to_string()]).filter(|_| keep).collect();
        let start = Instant::now();
        assert!(!e.answer_here(&asked, &yes));
        assert!(
            start.elapsed() < crate::consents::LOCK_WAIT * 2,
            "one wait is enough"
        );
        assert_eq!(e.status, ONLY_NOW);
        assert!(e.here_questions().is_empty(), "the window closes");
        let target = e.with_token_here(e.smart_home_target_here("ha").unwrap());
        assert_eq!(target.has_token(), keep);
        assert_eq!(e.safety_sources().is_empty(), !keep);
        // The file is the only place that holds the token yet, so it is not written over.
        assert!(e.save().unwrap_err().contains("left as it was"));
        assert!(place.file().contains(TOKEN));
        drop(held);
        e.save().unwrap();
        assert!(!place.file().contains(TOKEN));
        assert_eq!(place.book().token(HOME), keep.then_some(TOKEN));
        assert!(place.open().here_questions().is_empty());
    }
}

#[test]
fn a_damaged_file_says_that_cameras_are_asked_about_again() {
    let place = Place::new();
    place.write(&calls("http://127.0.0.1:9/sent", false, ""));
    std::fs::create_dir_all(place.computer()).unwrap();
    std::fs::write(place.computer().join(FILE_NAME), "tokens = [half").unwrap();
    let e = place.open();
    assert!(
        e.status.contains("every camera at an address"),
        "{}",
        e.status
    );
}

/// A second lumap holds this computer's file.
fn hold(place: &Place) -> crate::folders::Held {
    crate::folders::hold_lock(&place.computer().join(LOCK_FILE)).unwrap()
}

#[test]
fn a_token_nobody_answered_about_outlives_saving_and_closing() {
    let place = Place::new();
    old_show(&place);
    let mut e = place.open();
    e.ask_here_later();
    e.save().unwrap();
    assert!(!place.file().contains(TOKEN));
    drop(e);
    let mut e = place.open();
    let asked = e.here_questions().tokens;
    assert_eq!(asked.len(), 1, "still asked");
    let unused = e.with_token_here(e.smart_home_target_here("ha").unwrap());
    assert!(!unused.has_token(), "and not used before a yes");
    assert!(e.answer_token(&asked[0].key, true));
    assert_eq!(place.book().token(HOME), Some(TOKEN));
    assert!(place
        .book()
        .shows
        .values()
        .all(|s| s.tokens_offered.is_empty()));
}

#[test]
fn a_show_is_not_written_while_its_token_cannot_be_kept_here() {
    let place = Place::new();
    old_show(&place);
    std::fs::create_dir_all(place.computer()).unwrap();
    let held = hold(&place);
    let mut e = place.open();
    assert!(e.save().unwrap_err().contains("left as it was"));
    assert!(place.file().contains(TOKEN));
    // Straight into the show, and something changed live is to be written.
    e.start_up();
    e.keep_rules_live();
    assert!(!e.write_kept(f64::INFINITY));
    assert!(e.status.contains("left as it was"), "{}", e.status);
    assert!(place.file().contains(TOKEN));
    drop(held);
    // Tried again, now that it can be kept.
    assert!(e.write_kept(f64::INFINITY));
    assert!(!place.file().contains(TOKEN));
    drop(e);
    assert_eq!(place.open().here_questions().tokens.len(), 1);
}

#[test]
fn two_tokens_for_one_address_are_both_asked_about() {
    let place = Place::new();
    old_show(&place);
    let more = format!(
        "\n[[smart_home.targets]]\nid = \"b\"\nname = \"Second\"\nurl = \"{HOME}\"\n\
         bearer_token = \"OTHER\"\nis_home_assistant = true\n"
    );
    let text = place
        .file()
        .replace("\n[focus]", &format!("{more}\n[focus]"));
    std::fs::write(place.show(), text).unwrap();
    let mut e = place.open();
    let asked = e.here_questions();
    assert_eq!(asked.tokens.len(), 2);
    // Two yeses for one address: the first is kept and the other stays a question.
    let both = asked.tokens.iter().map(|t| t.key.clone()).collect();
    assert!(e.answer_here(&asked, &both));
    assert_eq!(place.book().token(HOME), Some(TOKEN));
    let left = e.here_questions().tokens;
    assert_eq!(left.len(), 1);
    assert!(left[0].replaces && left[0].name == "Second");
}

#[test]
fn a_file_that_goes_bad_during_a_show_takes_no_yes_and_no_smoke_alarm_away() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls(&url, false, ""));
    let mut e = place.open();
    let call = e.here_questions().calls[0].clone();
    assert!(e.allow_call(&call));
    assert!(e.set_safety_sources(&["Smoke alarm".into()]));
    e.show_mode = true;
    // Damaged: what was read before is written back, and the person hears of it.
    let file = place.computer().join(FILE_NAME);
    std::fs::write(&file, "tokens = [half").unwrap();
    e.here.read_at = None;
    ring(&mut e, 1.0);
    assert!(heard(&l).starts_with("POST / "));
    assert!(e.focus_config().is_safety_source("Smoke alarm"));
    e.poll_webhooks();
    assert!(e.status.contains("this-computer.bad.toml"), "{}", e.status);
    assert_eq!(place.book().safety_sources, ["Smoke alarm"]);
    // There and not to be read: a folder stands in its place.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    e.here.read_at = None;
    ring(&mut e, 2.0);
    assert!(heard(&l).starts_with("POST / "));
    assert!(e.focus_config().is_safety_source("Smoke alarm"));
}

#[test]
fn the_room_files_safety_sources_outlive_the_room_file_being_rewritten() {
    use crate::state::ambient_room::RoomAmbient;
    let place = Place::new();
    place.write("");
    let room = place.dir.path().join("ambient-room.toml");
    RoomAmbient::default().save_to_path(&room).unwrap();
    let mut old: toml::Table = toml::from_str(&std::fs::read_to_string(&room).unwrap()).unwrap();
    let focus = old
        .entry("focus")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    focus
        .as_table_mut()
        .unwrap()
        .insert("safety_sources".into(), vec!["Smoke alarm"].into());
    let old = toml::to_string(&old).unwrap();
    std::fs::write(&room, &old).unwrap();
    // While it cannot be kept here the room file stays as it is.
    std::fs::create_dir_all(place.computer()).unwrap();
    let held = hold(&place);
    let mut e = place.open();
    e.use_room_file(room.clone());
    e.keep_room_ambient();
    e.flush_disk_writer();
    assert_eq!(std::fs::read_to_string(&room).unwrap(), old);
    drop(held);
    e.keep_room_ambient();
    e.flush_disk_writer();
    assert!(!std::fs::read_to_string(&room).unwrap().contains("Smoke"));
    drop(e);
    // Another start, with nothing left in the room file.
    let mut e = place.open();
    assert_eq!(e.here_questions().safety, ["Smoke alarm"]);
    assert!(e.answer_safety(true));
    assert!(e.focus_config().is_safety_source("Smoke alarm"));
    assert!(e.here_questions().safety.is_empty());
}

#[test]
fn a_yes_is_for_what_is_sent_and_another_device_is_asked_about_again() {
    let place = Place::new();
    let (l, url) = listener();
    let lock = |id: &str| {
        let sent = format!("{{\"entity_id\":\"{id}\"}}");
        calls_with(&url, true, "lock.unlock", &sent)
    };
    place.write(&lock("lock.shed"));
    let mut e = place.open();
    let shed = e.here_questions().calls[0].clone();
    assert_eq!(shed.acts_on, "Acts on lock.shed");
    assert!(!shed.uses_token);
    assert!(e.allow_call(&shed));
    // The same words every time: asked once, however often it fires.
    for at in [1.0, 2.0] {
        ring(&mut e, at);
        assert!(heard(&l).contains("lock.shed"));
    }
    assert!(e.here_questions().is_empty());
    assert!(e.keep_smart_home_token("t", TOKEN));
    assert!(e.show_calls()[0].uses_token);
    drop(e);
    place.write(&lock("lock.front_door"));
    let mut e = place.open();
    ring(&mut e, 3.0);
    quiet(&l);
    assert_eq!(
        e.here_questions().calls[0].acts_on,
        "Acts on lock.front_door"
    );
}

#[test]
fn an_address_half_typed_is_not_a_yes_and_opens_no_window() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls("http://127.0.0.1:9/sent", false, ""));
    let mut e = place.open();
    let mut t = e.smart_home_target_here("t").unwrap();
    t.url.clone_from(&url);
    assert!(e.type_smart_home_target(false, t.clone()));
    assert!(e.here_questions().is_empty());
    ring(&mut e, 1.0);
    quiet(&l);
    // Leaving the field makes it one, though its last letter came earlier.
    e.type_smart_home_target(true, t);
    ring(&mut e, 2.0);
    assert!(heard(&l).starts_with("POST / "));
}

#[test]
fn a_draft_keeps_its_home_address_on_this_computer() {
    let place = Place::new();
    place.write(&calls(
        "http://smith.example.org:8123",
        true,
        "light.turn_on",
    ));
    let mut e = place.open();
    // As a show never saved: it has no name yet.
    e.path = None;
    e.use_this_computer_in(&place.computer());
    let mut t = e.project.smart_home.targets[0].clone();
    t.url = "http://smith.example.org:8123".into();
    assert!(e.type_smart_home_target(true, t));
    assert!(e.settle_private().safe);
    let mut draft = Project::from_toml(&e.project.to_toml().unwrap()).unwrap();
    // Another start brings the draft back.
    e.use_this_computer_in(&place.computer());
    assert_eq!(e.smart_home_target_here("t").unwrap().url, "");
    e.take_in_private(&mut draft);
    let back = e.smart_home_target_here("t").unwrap().url;
    assert_eq!(back, "http://smith.example.org:8123");
}

/// Home Assistant targets with these ids and `more` in each.
fn homes(targets: &[(&str, &str)]) -> String {
    let one = |(id, more): &(&str, &str)| {
        format!(
            "\n[[smart_home.targets]]\nid = \"{id}\"\nname = \"{id}\"\nurl = \"{HOME}\"\n\
             is_home_assistant = true\n{more}"
        )
    };
    targets.iter().map(one).collect()
}

fn move_to(e: &mut Editor, id: &str, url: &str) {
    let mut t = e.smart_home_target_here(id).unwrap();
    t.url = url.into();
    assert!(e.type_smart_home_target(true, t));
}

#[test]
fn two_windows_on_one_show_keep_what_each_other_kept_in_either_order() {
    for one_first in [true, false] {
        let place = Place::new();
        place.write(&homes(&[("a", ""), ("b", "")]));
        let (mut one, mut two) = (place.open(), place.open());
        move_to(&mut one, "a", "http://one.example.org:8123");
        move_to(&mut two, "b", "http://two.example.org:8123");
        assert!(one.set_safety_sources(&["Smoke alarm".into()]));
        two.type_safety_sources(vec!["Leak".into()]);
        let both = [&mut one, &mut two];
        let order = if one_first { [0, 1] } else { [1, 0] };
        let mut both = both.map(Some);
        for at in order {
            both[at].take().unwrap().save().unwrap();
        }
        let book = place.book();
        let kept = book.shows.values().next().unwrap();
        assert_eq!(kept.homes["a"], "http://one.example.org:8123");
        assert_eq!(kept.homes["b"], "http://two.example.org:8123");
        assert_eq!(book.safety_sources, ["Smoke alarm", "Leak"]);
        // A target taken out goes with its address once the show is saved, and only it.
        assert!(one.remove_smart_home_target("a"));
        one.save().unwrap();
        let book = place.book();
        let homes = &book.shows.values().next().unwrap().homes;
        assert_eq!(homes.keys().collect::<Vec<_>>(), ["b"]);
    }
}

#[test]
fn a_token_another_window_found_is_still_asked_about_after_an_answer_here() {
    for keep in [true, false] {
        let place = Place::new();
        place.write(&homes(&[("a", "bearer_token = \"FIRST\"\n")]));
        let mut one = place.open();
        place.write(&homes(&[("a", "bearer_token = \"SECOND\"\n")]));
        let mut two = place.open();
        let first = one.here_questions().tokens[0].key.clone();
        assert!(one.answer_token(&first, keep));
        one.save().unwrap();
        two.save().unwrap();
        assert!(!place.file().contains("SECOND"));
        assert_eq!(place.book().token(HOME), keep.then_some("FIRST"));
        // The answered one does not come back with the other window's save.
        for e in [&two, &place.open()] {
            let asked = e.here_questions().tokens;
            assert_eq!(asked.len(), 1);
            assert_ne!(asked[0].key, first);
        }
        // Its own answer still finds it.
        let second = two.here_questions().tokens[0].key.clone();
        assert!(two.answer_token(&second, true));
        assert_eq!(place.book().token(HOME), Some("SECOND"));
    }
}

#[test]
fn a_yes_typed_here_and_taken_back_in_another_window_stays_taken_back() {
    let place = Place::new();
    let (l, url) = listener();
    place.write(&calls("http://127.0.0.1:9/sent", false, ""));
    let mut one = place.open();
    move_to(&mut one, "t", &url);
    one.save().unwrap();
    let mut two = place.open();
    let call = two.show_calls()[0].clone();
    assert_eq!(call.say, Say::Yes);
    assert!(two.refuse_call(&call));
    assert!(one.edit(|p| p.name = "mine".into()));
    one.save().unwrap();
    ring(&mut one, 1.0);
    quiet(&l);
    assert_eq!(place.open().show_calls()[0].say, Say::No);
}

#[test]
fn a_show_saved_after_the_settings_file_went_loses_nothing() {
    for answered in [true, false] {
        let place = Place::new();
        old_show(&place);
        let mut e = place.open();
        assert!(e.set_safety_sources(&["Bell".into()]));
        if answered {
            let key = e.here_questions().tokens[0].key.clone();
            assert!(e.answer_token(&key, true));
        }
        std::fs::remove_file(place.computer().join(FILE_NAME)).unwrap();
        e.save().unwrap();
        assert!(!place.file().contains(TOKEN));
        assert_eq!(place.book().safety_sources, ["Bell"]);
        assert_eq!(place.book().token(HOME), answered.then_some(TOKEN));
        drop(e);
        let asked = place.open().here_questions().tokens.len();
        assert_eq!(asked, usize::from(!answered));
    }
}

#[test]
fn a_show_saved_under_a_new_name_live_never_waits_and_takes_its_token_along() {
    let place = Place::new();
    old_show(&place);
    let mut e = place.open();
    let held = hold(&place);
    e.show_mode = true;
    let copy = place.dir.path().join("copy.lumap.toml");
    let start = Instant::now();
    // All of it is on the disk under the old name, so the file may be written.
    e.save_as(&copy).unwrap();
    assert!(start.elapsed() < crate::consents::LOCK_WAIT);
    assert!(e.status.contains(crate::this_computer::NOT_NOW));
    let key = crate::consents::show_key(&copy);
    assert!(!place.book().shows.contains_key(&key));
    assert_eq!(e.unanswered().tokens.len(), 1);
    drop(held);
    // Tried again by itself, a few seconds later.
    e.here.read_at = None;
    e.poll_webhooks();
    assert_eq!(place.book().shows[&key].tokens_offered.len(), 1);
}

#[test]
fn an_address_changed_another_way_while_somebody_types_is_not_typed() {
    let place = Place::new();
    place.write(&calls("http://127.0.0.1:9/sent", false, ""));
    let mut e = place.open();
    let mut t = e.smart_home_target_here("t").unwrap();
    t.url = "http://127.0.0.1:9/mi".into();
    assert!(e.type_smart_home_target(false, t.clone()));
    t.url = "http://127.0.0.1:9/theirs".into();
    assert!(e.update_smart_home_target_live(false, t.clone()));
    // The person leaves the field.
    e.type_smart_home_target(true, t);
    e.here.typing_at = None;
    let asked = e.here_questions().calls;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].call, "http://127.0.0.1:9/theirs");
}

#[test]
fn undo_brings_back_a_home_address_that_was_typed_over() {
    let place = Place::new();
    place.write(&homes(&[("a", "")]));
    let mut e = place.open();
    move_to(&mut e, "a", "http://smith.example.org:8123");
    move_to(&mut e, "a", HOME);
    assert!(e.undo());
    let back = e.smart_home_target_here("a").unwrap().url;
    assert_eq!(back, "http://smith.example.org:8123");
}

#[test]
fn a_show_that_starts_live_says_what_waits_and_the_check_before_it_does_too() {
    let place = Place::new();
    place.write(&calls("http://127.0.0.1:9/sent", false, ""));
    let mut e = place.open();
    let line = e.preflight_here().unwrap();
    assert!(!line.ok && line.text.contains("1 thing:"), "{}", line.text);
    assert_eq!(line.fix, Some(Fix::AnswerNow));
    e.tell_what_waits_live();
    assert_ne!(e.problem.as_deref(), Some(WAITS_LIVE), "asked instead");
    e.start_up();
    e.tell_what_waits_live();
    assert_eq!(e.problem.as_deref(), Some(WAITS_LIVE));
    drop(e);
    let mut e = place.open();
    let call = e.here_questions().calls[0].clone();
    assert!(e.allow_call(&call));
    e.start_up();
    e.tell_what_waits_live();
    assert_ne!(e.problem.as_deref(), Some(WAITS_LIVE));
    assert!(e.preflight_here().is_none());
}

#[test]
fn a_token_that_would_leave_the_home_in_the_clear_is_said_to() {
    let place = Place::new();
    place.write(&calls(
        "http://smith.example.org:8123",
        true,
        "light.turn_on",
    ));
    let mut e = place.open();
    assert!(e.set_smart_home_allow_non_lan(true));
    assert!(!e.show_calls()[0].in_clear, "no token goes with it");
    assert!(e.keep_smart_home_token("t", TOKEN));
    assert!(e.show_calls()[0].in_clear);
    move_to(&mut e, "t", HOME);
    assert!(e.keep_smart_home_token("t", TOKEN));
    let home = e.show_calls()[0].clone();
    assert!(home.uses_token && !home.in_clear);
}
