//! One test per road in (offline phrase, Claude run, outside AI over HTTP and MCP, the owner's
//! phone, a guest's phone): what it may do runs, what it asks first waits for a yes, what it
//! never does is refused with a plain sentence, and *Undo what it did tonight* lists who asked.

use super::*;
use crate::assistant::{AssistantState, PendingApproval};
use crate::assistant_bus::COMMAND_TOOL;
use crate::assistant_companion::companion_run_cost_cents;
use crate::assistant_loop::{ToolCall, ToolPreview, ToolResult};
use crate::assistant_native::ToolJob;
use crate::settings::AssistantSettings;
use lumap_control::web::{RemoteCommand, RemoteRole, RemoteState};
use lumap_core::companion::DeadZoneReason;
use lumap_core::project::demo_project;
use std::sync::mpsc::channel;

fn room() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.project.companion.speak_audio = false;
    e.set_surface_nicknames("logo", &["the shelf".into()])
        .unwrap();
    // 2026-12-18 21:14 local.
    e.bus.clock_override_local_secs = Some(1_797_628_440);
    e
}

/// What the phone-remote server would publish for this editor (enough for the companion API).
fn published(e: &Editor) -> RemoteState {
    RemoteState {
        companion_ambient: Some(e.ambient_listing_json(true)),
        ..RemoteState::default()
    }
}

/// A `POST` through the real route as `role`, from the remembered phone `phone` (none: a token
/// no phone was paired with): the commands the server would send the editor.
fn post(
    e: &Editor,
    role: RemoteRole,
    phone: Option<&str>,
    path: &str,
    body: &str,
) -> Vec<RemoteCommand> {
    let got = role.parse_request_from(phone, "POST", path, body, &published(e));
    assert_eq!(got.status, 200, "{path}: {}", got.body);
    got.commands
}

/// Runs every command, returning the last answer.
fn run_all(e: &mut Editor, commands: Vec<RemoteCommand>, now: f64) -> Result<bool, String> {
    let mut last = Ok(false);
    for c in commands {
        last = e.run_remote_command(c, now);
    }
    last
}

/// Who a command from the web remote is said to be from (`None`: bare, an outside AI's).
fn asker_of(c: &RemoteCommand) -> (Option<CompanionAsker>, Option<String>) {
    match c {
        RemoteCommand::Asked { asker, who, .. } => (Some(*asker), who.clone()),
        _ => (None, None),
    }
}

fn who_asked(e: &mut Editor) -> Vec<String> {
    e.tonight_entries_newest_first()
        .into_iter()
        .map(|t| t.asked_by)
        .collect()
}

fn logo_opacity(e: &Editor) -> f64 {
    e.project.surface("logo").unwrap().opacity
}

fn call(command: &serde_json::Value) -> ToolCall {
    ToolCall {
        id: "c1".into(),
        name: COMMAND_TOOL.into(),
        input: serde_json::json!({ "command": command }),
    }
}

fn preview(s: &mut AssistantState, e: &mut Editor, call: ToolCall, now: f64) -> ToolPreview {
    let (reply, rx) = channel();
    s.waiting.push_back(ToolJob::Preview { call, reply });
    let _ = s.service_tools(e, &AssistantSettings::default(), now, None);
    rx.recv().unwrap()
}

fn execute(s: &mut AssistantState, e: &mut Editor, call: ToolCall, now: f64) -> ToolResult {
    let (reply, rx) = channel();
    s.waiting.push_back(ToolJob::Execute { call, reply });
    let _ = s.service_tools(e, &AssistantSettings::default(), now, None);
    rx.recv().unwrap()
}

#[test]
fn offline_phrases_do_ask_first_and_list_who_asked() {
    let mut e = room();
    let level = e.project.ambient.level;

    // Does it: "dimmer" from the owner's box, kept for tonight as asked in lumap.
    assert_eq!(
        e.tell_companion_as("dimmer", TellFrom::Lumap, CompanionAsker::Owner, None, 1.0),
        Some(Listener::Local)
    );
    let dimmed = e.project.ambient.level;
    assert!(dimmed < level);
    assert_eq!(who_asked(&mut e), ["asked in lumap"]);

    // Asks first: "undo" changes nothing until a yes.
    e.tell_companion_as("undo", TellFrom::Lumap, CompanionAsker::Owner, None, 2.0);
    assert!(
        (e.project.ambient.level - dimmed).abs() < 1e-9,
        "nothing before a yes"
    );
    let ask = e.bus.companion_ask.clone().unwrap();
    assert_eq!(ask.says, "undo my last change");
    assert!(
        e.status
            .starts_with("Shall I undo my last change (asked in lumap)?"),
        "{}",
        e.status
    );

    // A guest's yes does not count; the owner's does.
    e.tell_companion_as(
        "yes",
        TellFrom::Phone,
        CompanionAsker::GuestPhone,
        None,
        3.0,
    );
    assert!(e.bus.companion_ask.is_some());
    assert_eq!(e.status, "Only the owner can say yes to that.");
    e.tell_companion_as("yes", TellFrom::Lumap, CompanionAsker::Owner, None, 4.0);
    assert!(e.bus.companion_ask.is_none());
    assert!(
        (e.project.ambient.level - level).abs() < 1e-9,
        "the yes undid it"
    );

    // A no leaves things alone.
    e.tell_companion_as("undo", TellFrom::Lumap, CompanionAsker::Owner, None, 5.0);
    assert!(e.bus.companion_ask.is_some());
    e.tell_companion_as("no", TellFrom::Lumap, CompanionAsker::Owner, None, 6.0);
    assert!(e.bus.companion_ask.is_none());
    assert_eq!(e.status, "Left it as it is.");
}

#[test]
fn a_guest_phone_gets_one_change_in_twenty_seconds_and_the_owner_does_not() {
    let mut e = room();
    let guest = |who: &str, text: &str| {
        RemoteRole::Guest.asked(Some(who.into()), RemoteCommand::CompanionTell(text.into()))
    };
    let owner = |text: &str| {
        RemoteRole::Full.asked(
            Some("phone-o".into()),
            RemoteCommand::CompanionTell(text.into()),
        )
    };

    // Does it: the guest's first change runs.
    e.run_remote_command(guest("phone-g", "dimmer"), 10.0)
        .unwrap();
    let once = e.project.ambient.level;
    assert!(once < 1.0);

    // A question is not a change; the second change inside 20 s is refused, with the wait.
    e.run_remote_command(guest("phone-g", "what time is it"), 12.0)
        .unwrap();
    e.run_remote_command(guest("phone-g", "dimmer"), 15.0)
        .unwrap();
    assert!((e.project.ambient.level - once).abs() < 1e-9, "refused");
    assert_eq!(
        e.status,
        "Guests may ask for one change every 20 seconds (wait 15 s)."
    );

    // Another guest has their own 20 seconds; the first guest may again after 20 s.
    e.run_remote_command(guest("phone-h", "dimmer"), 16.0)
        .unwrap();
    let twice = e.project.ambient.level;
    assert!(twice < once);
    e.run_remote_command(guest("phone-g", "brighter"), 30.0)
        .unwrap();
    assert!(e.project.ambient.level > twice);

    // The owner's phone is never held back.
    let before = e.project.ambient.level;
    e.run_remote_command(owner("dimmer"), 31.0).unwrap();
    e.run_remote_command(owner("dimmer"), 32.0).unwrap();
    assert!(
        e.project.ambient.level < before - 0.2,
        "two changes, no wait"
    );

    // Asks first is not for guests, even past the web page's word list.
    e.run_remote_command(guest("phone-g", "undo"), 90.0)
        .unwrap();
    assert!(e.bus.companion_ask.is_none());
    assert_eq!(
        e.status,
        "Guests may only ask for everyday room and companion changes, not to undo my last change."
    );

    // Tonight's list says who asked.
    let who = who_asked(&mut e);
    assert!(
        who.iter().any(|w| w == "asked from a guest's phone"),
        "{who:?}"
    );
    assert!(who.iter().any(|w| w == "asked from a phone"), "{who:?}");

    // Guests on a link no phone was paired with share one 20 seconds, however many tabs.
    let mut shared = room();
    let unpaired =
        |text: &str| RemoteRole::Guest.asked(None, RemoteCommand::CompanionTell(text.into()));
    shared.run_remote_command(unpaired("dimmer"), 1.0).unwrap();
    shared.run_remote_command(unpaired("dimmer"), 2.0).unwrap();
    assert!(
        shared.status.starts_with("Guests may ask for one change"),
        "{}",
        shared.status
    );

    // A phone message that does not say who sent it is a guest's.
    let mut fresh = room();
    fresh
        .run_remote_command(RemoteCommand::CompanionTell("dimmer".into()), 1.0)
        .unwrap();
    fresh
        .run_remote_command(RemoteCommand::CompanionTell("dimmer".into()), 2.0)
        .unwrap();
    assert!(
        fresh.status.starts_with("Guests may ask for one change"),
        "{}",
        fresh.status
    );
}

#[test]
fn the_owners_phone_may_ask_for_more_but_never_for_the_camera() {
    let mut e = room();
    let phone = |cmd: CompanionCommand| {
        RemoteRole::Full.asked(Some("phone-o".into()), RemoteCommand::Companion(cmd))
    };

    // Does it: a mood, through the bus as the companion asked from a phone.
    assert_eq!(
        e.run_remote_command(phone(CompanionCommand::SetMood(CompanionMood::Happy)), 1.0),
        Ok(true)
    );
    assert_eq!(e.companion.mood, CompanionMood::Happy);

    // Asks first: turning it off waits for a yes, then runs.
    assert_eq!(
        e.run_remote_command(phone(CompanionCommand::SetEnabled(false)), 2.0),
        Ok(false)
    );
    assert!(e.project.companion.enabled, "nothing before a yes");
    assert!(
        e.status
            .contains("turn the companion off (asked from a phone)"),
        "{}",
        e.status
    );
    assert_eq!(e.approve_companion_ask(CompanionAsker::Phone, 3.0), Ok(()));
    assert!(!e.project.companion.enabled);

    // Never: what the camera lets it see.
    let never = e.run_remote_command(phone(CompanionCommand::SetVision(Box::default())), 4.0);
    assert_eq!(
        never,
        Err("The companion is never allowed to change what the camera lets it see.".into())
    );

    let who = who_asked(&mut e);
    assert_eq!(who, ["asked from a phone", "asked from a phone"], "{who:?}");
}

#[test]
fn an_outside_ai_over_http_and_mcp_follows_the_same_table_and_cannot_say_yes() {
    let mut e = room();
    e.project.companion.allow_ambient_edits = true;
    // The full token with no paired phone, through the real routes: an outside AI.
    let full = |e: &Editor, path: &str, body: &str| post(e, RemoteRole::Full, None, path, body);

    // Does it: an ambient piece and a keep-out place, kept for tonight as an outside AI's.
    let put = full(
        &e,
        "/api/companion/ambient",
        r#"{"op":"put","what":{"illusion":"globe"},"place":"the shelf"}"#,
    );
    assert!(
        matches!(put.as_slice(), [RemoteCommand::CompanionAmbient(_)]),
        "{put:?}"
    );
    assert_eq!(run_all(&mut e, put, 1.0), Ok(true));
    assert!(e.project.ambient.piece("globe").is_some());
    let zone = full(
        &e,
        "/api/companion/dead_zones",
        r#"{"label":"Window","rect":[0.1,0.1,0.2,0.2],"reason":"window"}"#,
    );
    assert_eq!(
        asker_of(&zone[0]),
        (Some(CompanionAsker::OutsideAi), None),
        "a full token without a phone is an outside AI"
    );
    assert_eq!(run_all(&mut e, zone, 2.0), Ok(true));
    assert_eq!(e.project.companion.dead_zones.len(), 1);

    // Asks first: deleting every keep-out place waits; the outside AI cannot approve it, not
    // with a "yes" on the tell route and not by calling approve.
    let clear = full(&e, "/api/companion/dead_zones", r#"{"clear":true}"#);
    assert_eq!(run_all(&mut e, clear, 3.0), Ok(false));
    assert_eq!(
        e.project.companion.dead_zones.len(),
        1,
        "nothing before a yes"
    );
    let yes = full(&e, "/api/companion/tell", r#"{"text":"yes"}"#);
    assert_eq!(asker_of(&yes[0]).0, Some(CompanionAsker::OutsideAi));
    run_all(&mut e, yes, 3.5).unwrap();
    assert!(e.bus.companion_ask.is_some(), "its yes counts for nothing");
    assert_eq!(e.project.companion.dead_zones.len(), 1);
    assert_eq!(e.status, "Only the owner can say yes to that.");
    assert_eq!(
        e.approve_companion_ask(CompanionAsker::OutsideAi, 4.0),
        Err("Only the owner can say yes to that.".into())
    );
    assert_eq!(e.approve_companion_ask(CompanionAsker::Owner, 5.0), Ok(()));
    assert!(e.project.companion.dead_zones.is_empty());

    // Never: which surfaces it may use, over HTTP and over MCP (a bare companion request); the
    // refusal says where the owner changes it.
    let refusal = owner_setting_sentence(
        "The companion is never allowed to change which surfaces it may use.",
    );
    let surfaces = full(&e, "/api/companion/surfaces", r#"{"clear":true}"#);
    assert_eq!(run_all(&mut e, surfaces, 6.0), Err(refusal.clone()));
    let never = e.run_remote_command(
        RemoteCommand::Companion(CompanionCommand::SetSurfacePolicy {
            allow: None,
            block: None,
            clear: true,
        }),
        6.0,
    );
    assert_eq!(never, Err(refusal));

    let who = who_asked(&mut e);
    assert_eq!(who.len(), 3, "{who:?}");
    assert!(who.iter().all(|w| w == "asked by an outside AI"), "{who:?}");

    // Undo tonight takes all three back.
    let report = e.undo_what_companion_did_tonight();
    assert_eq!(report.reverted, 3, "{report:?}");
    assert!(e.project.ambient.piece("globe").is_none());
}

/// The question every page is told, as the phone's page gets it.
fn question_on_the_page(e: &Editor) -> serde_json::Value {
    e.companion_api_json()["question"].clone()
}

#[test]
fn a_yes_from_a_page_answers_only_the_question_that_was_on_it() {
    let mut e = room();
    let keep_out = |label: &str| CompanionCommand::AddDeadZone {
        label: label.into(),
        rect: [0.1, 0.1, 0.2, 0.2],
        reason: DeadZoneReason::Window,
    };
    e.apply_companion_command(keep_out("Window"));
    let phone =
        |e: &Editor, path: &str, body: &str| post(e, RemoteRole::Full, Some("phone-o"), path, body);
    let say = |e: &Editor, text: &str, on_page: &serde_json::Value| {
        let id = on_page["id"].as_u64().unwrap_or(0);
        let body = serde_json::json!({ "text": text, "question": id }).to_string();
        phone(e, "/api/companion/tell", &body)
    };
    assert_eq!(question_on_the_page(&e), serde_json::Value::Null);

    // A question is on the phone, and another takes its place before the thumb is down.
    let clear = phone(&e, "/api/companion/dead_zones", r#"{"clear":true}"#);
    assert_eq!(run_all(&mut e, clear.clone(), 1.0), Ok(false));
    let first = question_on_the_page(&e);
    let text = first["text"].as_str().unwrap();
    assert!(
        text.starts_with("Shall I ") && text.ends_with(")?"),
        "{text}"
    );
    assert_eq!(run_all(&mut e, clear, 2.0), Ok(false));
    let second = question_on_the_page(&e);
    assert_ne!(first["id"], second["id"]);

    for text in ["yes", "no", "Go ahead."] {
        let late = say(&e, text, &first);
        assert_eq!(run_all(&mut e, late, 3.0), Err(STALE_ANSWER.into()));
        assert_eq!(question_on_the_page(&e), second, "{text}: it still waits");
        assert_eq!(e.project.companion.dead_zones.len(), 1);
    }
    // Nor does a "yes" typed on a page that showed no question yet.
    let blind = say(&e, "yes", &serde_json::Value::Null);
    assert_eq!(run_all(&mut e, blind, 3.0), Err(STALE_ANSWER.into()));

    // Who may say yes is as it was: a guest's phone and an outside AI may not, with the right id.
    let id = second["id"].as_u64().unwrap();
    let body = serde_json::json!({ "text": "yes", "question": id }).to_string();
    for (role, who) in [
        (RemoteRole::Guest, Some("phone-g")),
        (RemoteRole::Full, None),
    ] {
        let sent = post(&e, role, who, "/api/companion/tell", &body);
        assert_eq!(run_all(&mut e, sent, 3.0), Ok(true), "{role:?} is heard");
        assert_eq!(e.status, "Only the owner can say yes to that.", "{role:?}");
        assert_eq!(e.project.companion.dead_zones.len(), 1, "{role:?}");
    }

    let yes = say(&e, "yes", &second);
    assert_eq!(run_all(&mut e, yes.clone(), 4.0), Ok(true));
    assert!(e.project.companion.dead_zones.is_empty(), "its own yes");
    assert_eq!(question_on_the_page(&e), serde_json::Value::Null);
    assert_eq!(run_all(&mut e, yes, 5.0), Err(NO_LONGER_ASKED.into()));

    // Late: the question lapsed, and a page that asks nothing talks as before.
    e.apply_companion_command(keep_out("Door"));
    let clear = phone(&e, "/api/companion/dead_zones", r#"{"clear":true}"#);
    assert_eq!(run_all(&mut e, clear, 10.0), Ok(false));
    let third = question_on_the_page(&e);
    let late = say(&e, "yes", &third);
    assert_eq!(
        run_all(&mut e, late, 11.0 + ASK_LAPSES_AFTER_SECS),
        Err(LAPSED.into())
    );
    assert_eq!(e.project.companion.dead_zones.len(), 1);
    let chat = say(&e, "dimmer", &serde_json::Value::Null);
    assert_eq!(run_all(&mut e, chat, 90.0), Ok(true));
}

#[test]
fn a_question_of_the_next_show_never_has_the_number_of_the_last_ones() {
    let mut old = room();
    let clear = |e: &mut Editor| {
        let sent = post(
            e,
            RemoteRole::Room,
            Some("phone-r"),
            "/api/companion/dead_zones",
            r#"{"clear":true}"#,
        );
        assert_eq!(run_all(e, sent, 1.0), Ok(false));
        question_on_the_page(e)["id"].as_u64().unwrap()
    };
    let before = clear(&mut old);
    let mut next = room();
    next.adopt_services(&mut old);
    assert!(clear(&mut next) > before, "the page may still show the old");
}

#[test]
fn a_paired_room_phone_on_the_real_route_is_a_room_phone_and_may_only_say_no() {
    let mut e = room();
    e.project.companion.allow_ambient_edits = true;
    e.apply_companion_command(CompanionCommand::AddDeadZone {
        label: "Window".into(),
        rect: [0.1, 0.1, 0.2, 0.2],
        reason: DeadZoneReason::Window,
    });
    let phone =
        |e: &Editor, path: &str, body: &str| post(e, RemoteRole::Room, Some("phone-r"), path, body);

    let clear = phone(&e, "/api/companion/dead_zones", r#"{"clear":true}"#);
    assert_eq!(
        asker_of(&clear[0]),
        (Some(CompanionAsker::RoomPhone), Some("phone-r".into()))
    );
    assert_eq!(run_all(&mut e, clear, 1.0), Ok(false));
    assert_eq!(e.project.companion.dead_zones.len(), 1, "it asks first");
    // The button of its page, and the same word with no question named: both are told why.
    let id = question_on_the_page(&e)["id"].clone();
    let button = format!(r#"{{"text":"yes","question":{id}}}"#);
    for yes in [button.as_str(), r#"{"text":"yes"}"#] {
        let yes = phone(&e, "/api/companion/tell", yes);
        assert_eq!(run_all(&mut e, yes, 2.0), Err(YES_IS_THE_OWNERS.into()));
        assert!(e.bus.companion_ask.is_some(), "it goes on waiting");
        assert_eq!(e.project.companion.dead_zones.len(), 1);
    }
    let no = format!(r#"{{"text":"no","question":{id}}}"#);
    let no = phone(&e, "/api/companion/tell", &no);
    assert_eq!(run_all(&mut e, no, 3.0), Ok(true));
    assert!(e.bus.companion_ask.is_none(), "its no counts");
    assert_eq!(e.project.companion.dead_zones.len(), 1);

    // Its ambient change goes through the gate as the phone, and tonight's list says so.
    let put = phone(
        &e,
        "/api/companion/ambient",
        r#"{"op":"put","what":{"illusion":"globe"},"place":"the shelf"}"#,
    );
    assert_eq!(
        asker_of(&put[0]),
        (Some(CompanionAsker::RoomPhone), Some("phone-r".into()))
    );
    assert_eq!(run_all(&mut e, put, 4.0), Ok(true));
    assert!(e.project.ambient.piece("globe").is_some());
    assert_eq!(who_asked(&mut e), ["asked from a phone on the Room link"]);
}

#[test]
fn a_claude_run_for_the_companion_runs_as_whoever_asked() {
    let mut e = room();
    let mut s = AssistantState::default();
    s.companion.active = true;
    s.companion.asker = CompanionAsker::Phone;
    s.companion.who = Some("phone-o".into());

    // Does it: a mood, no card.
    let mood = call(&serde_json::json!({"cmd": "companion_mood", "mood": "happy"}));
    assert!(!preview(&mut s, &mut e, mood.clone(), 1.0).needs_approval);
    assert!(!execute(&mut s, &mut e, mood, 1.0).is_error);
    assert_eq!(e.companion.mood, CompanionMood::Happy);

    // Asks first: a card, nothing changes until it is approved, then it runs.
    let before = logo_opacity(&e);
    let dim = call(&serde_json::json!({
        "cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.2
    }));
    let card = preview(&mut s, &mut e, dim.clone(), 2.0);
    assert!(card.needs_approval && card.refused.is_none(), "{card:?}");
    assert!((logo_opacity(&e) - before).abs() < 1e-6);
    // A step run with no yes on its card (a run that skipped the card) changes nothing.
    let early = execute(&mut s, &mut e, dim.clone(), 2.0);
    assert!(early.is_error, "{}", early.content);
    assert!(
        early.content.starts_with("Needs your OK first"),
        "{}",
        early.content
    );
    assert!(
        (logo_opacity(&e) - before).abs() < 1e-6,
        "nothing before a yes"
    );
    // The owner says yes on the card: now it runs.
    approve_card(&mut s, &mut e, dim.clone(), 2.0);
    let done = execute(&mut s, &mut e, dim, 2.0);
    assert!(!done.is_error, "{}", done.content);
    assert!((logo_opacity(&e) - 0.2).abs() < 1e-6);

    // Never: refused outright with a plain sentence, not offered as a card.
    let scan = call(&serde_json::json!({"cmd": "scan_all"}));
    let sentence = "The companion is never allowed to scan every projector.";
    assert_eq!(
        preview(&mut s, &mut e, scan.clone(), 3.0)
            .refused
            .as_deref(),
        Some(sentence)
    );
    let refused = execute(&mut s, &mut e, scan, 3.0);
    assert!(refused.is_error);
    assert_eq!(refused.content, sentence);

    // Both changes are in tonight's list, once each, as asked from a phone.
    assert_eq!(
        who_asked(&mut e),
        ["asked from a phone", "asked from a phone"]
    );

    // A guest's run gets one change in 20 seconds.
    s.companion.asker = CompanionAsker::GuestPhone;
    s.companion.who = Some("phone-g".into());
    let sad = call(&serde_json::json!({"cmd": "companion_mood", "mood": "sleepy"}));
    assert!(!execute(&mut s, &mut e, sad.clone(), 10.0).is_error);
    let held = execute(&mut s, &mut e, sad.clone(), 14.0);
    assert!(held.is_error);
    assert_eq!(
        held.content,
        "Guests may ask for one change every 20 seconds (wait 16 s)."
    );
    let p = preview(&mut s, &mut e, sad, 14.0);
    assert!(p.refused.unwrap_or_default().contains("wait 16 s"));
}

/// Shows the card for `call` and has the owner tap yes on it, the way the Co-Pilot panel does.
fn approve_card(s: &mut AssistantState, e: &mut Editor, call: ToolCall, now: f64) {
    let card = preview(s, e, call.clone(), now);
    assert!(card.needs_approval, "{card:?}");
    s.pending_approval = Some(PendingApproval {
        id: call.id,
        action: call.name,
        summary: card.summary,
        uses_photo: false,
        diff: Vec::new(),
        ghost: Vec::new(),
    });
    s.decide_approval(true, false);
}

#[test]
fn a_claude_run_step_that_aims_light_at_a_person_waits_for_the_owner() {
    let mut e = room();
    let mut s = AssistantState::default();
    s.companion.active = true;
    s.companion.asker = CompanionAsker::Owner;
    // On its own the light bar is an everyday change; aimed at a person it asks first.
    let spot = call(&serde_json::json!({
        "cmd": "set_param", "address": "/lightbar/spotlight", "value": 1.0
    }));
    assert!(
        !s.companion.may_skip_approval(&e, &spot),
        "a light on a person never skips its card"
    );
    let card = preview(&mut s, &mut e, spot.clone(), 1.0);
    assert!(card.needs_approval && card.refused.is_none(), "{card:?}");
    let ran = execute(&mut s, &mut e, spot.clone(), 1.0);
    assert!(ran.is_error, "{}", ran.content);
    assert!(
        ran.content.starts_with("Needs your OK first"),
        "{}",
        ran.content
    );
    assert!(who_asked(&mut e).is_empty(), "nothing ran");
    // A no on the card leaves the step without a yes.
    let _ = preview(&mut s, &mut e, spot.clone(), 2.0);
    s.pending_approval = Some(PendingApproval {
        id: spot.id.clone(),
        action: spot.name.clone(),
        summary: String::new(),
        uses_photo: false,
        diff: Vec::new(),
        ghost: Vec::new(),
    });
    s.decide_approval(false, false);
    assert!(execute(&mut s, &mut e, spot, 2.0).is_error);
}

#[test]
fn a_claude_run_over_a_cent_asks_first() {
    // The price model: the small companion model stays within a cent, the full model does not.
    assert_eq!(
        companion_run_cost_cents("claude-haiku-5-5", 20_000, 0.01),
        1
    );
    assert_eq!(companion_run_cost_cents("claude-sonnet-5", 20_000, 0.05), 5);
    assert_eq!(companion_run_cost_cents("claude-sonnet-5", 20_000, 0.0), 6);
    let e = room();
    let s = AssistantState::default();
    let small = AssistantSettings::default();
    assert!(s.companion_run_estimate_cents(&e, &small, "hello") <= 1);
    let full = AssistantSettings {
        companion_use_full_model: true,
        ..AssistantSettings::default()
    };
    assert!(s.companion_run_estimate_cents(&e, &full, "hello") > 1);

    // The owner's message: over a cent asks first; the yes puts it back, already approved.
    let mut e = room();
    e.queue_for_copilot("tell me a story", CompanionAsker::Owner, None, false);
    let msg = e.take_companion_message_asked().unwrap();
    assert!(!msg.cost_approved);
    assert!(
        e.companion_may_spend(&msg, 1, 1.0),
        "a cent or less just runs"
    );
    assert!(!e.companion_may_spend(&msg, 3, 1.0));
    assert!(
        e.status.contains("spend about 3 cents on Claude"),
        "{}",
        e.status
    );
    assert!(e.companion.tell.for_copilot.is_empty());
    assert_eq!(e.approve_companion_ask(CompanionAsker::Owner, 2.0), Ok(()));
    let again = e.take_companion_message_asked().unwrap();
    assert_eq!(again.text, "tell me a story");
    assert!(again.cost_approved);
    assert!(e.companion_may_spend(&again, 3, 2.0));

    // A guest may not spend over a cent at all.
    e.queue_for_copilot("tell me a story", CompanionAsker::GuestPhone, None, false);
    let guest = e.take_companion_message_asked().unwrap();
    assert!(!e.companion_may_spend(&guest, 3, 3.0));
    assert!(e.bus.companion_ask.is_none());
    assert!(e.status.starts_with("Guests may only ask"), "{}", e.status);

    // Nor a cent, nor nothing: a guest never starts a Claude run on the owner's key.
    for cents in [1, 0] {
        e.status.clear();
        assert!(!e.companion_may_spend(&guest, cents, 3.0), "{cents} cents");
        assert!(e.bus.companion_ask.is_none());
        assert!(e.status.starts_with("Guests may only ask"), "{}", e.status);
    }

    // A queue that lost track of who sent what is read as a guest's (fail closed).
    e.companion.tell.for_copilot.push("hi".into());
    let lost = e.take_companion_message_asked().unwrap();
    assert_eq!(lost.asker, CompanionAsker::GuestPhone);
}

#[test]
fn a_guests_message_never_reaches_claude_and_their_stop_leaves_the_owners_run_alone() {
    let mut e = room();
    e.companion.tell.copilot_ready = true;
    e.companion.tell.claude_key_override = Some(true);
    e.companion.tell.claude_last_try_ok = true;

    // What the companion cannot do itself: the owner's goes to Claude, a guest's does not.
    assert_eq!(
        e.tell_companion_as(
            "write a poem about rain",
            TellFrom::Phone,
            CompanionAsker::GuestPhone,
            Some("phone-g"),
            1.0,
        ),
        Some(Listener::Nobody)
    );
    assert!(
        e.companion.tell.for_copilot.is_empty(),
        "a guest never queues a run"
    );
    assert!(e.companion.tell.pending_outside_ai.is_none());
    // An outside AI listening does not change that.
    e.mark_companion_feed_read();
    assert_eq!(
        e.tell_companion_as(
            "write a poem about rain",
            TellFrom::Phone,
            CompanionAsker::GuestPhone,
            Some("phone-g"),
            2.0,
        ),
        Some(Listener::Nobody)
    );
    assert!(e.companion.tell.pending_outside_ai.is_none());
    e.companion.tell.feed_read_at = None;
    assert_eq!(
        e.tell_companion_as(
            "write a poem about rain",
            TellFrom::Lumap,
            CompanionAsker::Owner,
            None,
            3.0,
        ),
        Some(Listener::CoPilot)
    );
    assert_eq!(e.companion.tell.for_copilot.len(), 1);

    // A guest's "stop" hushes the companion; the owner's run and its queue go on.
    e.tell_companion_as(
        "stop",
        TellFrom::Phone,
        CompanionAsker::GuestPhone,
        Some("phone-g"),
        4.0,
    );
    assert!(!e.companion.tell.stop_requested, "the run is not cancelled");
    assert_eq!(e.companion.tell.for_copilot.len(), 1, "the queue is kept");
    assert_eq!(e.status, "Stopped talking.");
    // The owner's "stop" stops everything.
    e.tell_companion_as("stop", TellFrom::Lumap, CompanionAsker::Owner, None, 5.0);
    assert!(e.companion.tell.stop_requested);
    assert!(e.companion.tell.for_copilot.is_empty());
}

#[test]
fn a_question_lapses_keeps_its_place_and_a_yes_answers_the_one_it_was_for() {
    let mut e = room();
    let level = e.project.ambient.level;
    e.tell_companion_as("dimmer", TellFrom::Lumap, CompanionAsker::Owner, None, 1.0);
    e.tell_companion_as("undo", TellFrom::Lumap, CompanionAsker::Owner, None, 2.0);
    let first = e.bus.companion_ask.clone().unwrap();
    assert!((first.asked_at - 2.0).abs() < 1e-9);

    // An outside AI cannot swap its own question in while the owner's waits.
    assert_eq!(
        e.companion_command_as(
            CompanionCommand::SetEnabled(false),
            CompanionAsker::OutsideAi,
            None,
            3.0,
            false
        ),
        Err(ask_busy_sentence("undo my last change"))
    );
    // Nor can the Co-Pilot, with a run over a cent.
    let costly = CopilotMessage {
        text: "tell me a story".into(),
        asker: CompanionAsker::CoPilot,
        who: None,
        cost_approved: false,
    };
    assert!(!e.companion_may_spend(&costly, 3, 3.0));
    assert_eq!(e.bus.companion_ask.as_ref().unwrap().id, first.id);
    // So the owner's yes runs the owner's undo, and the companion stays on.
    e.tell_companion_as("yes", TellFrom::Lumap, CompanionAsker::Owner, None, 4.0);
    assert!(e.bus.companion_ask.is_none());
    assert!(
        (e.project.ambient.level - level).abs() < 1e-9,
        "the undo ran"
    );
    assert!(e.project.companion.enabled);

    // A phone may ask something new instead, and the companion says which question now waits.
    e.tell_companion_as("undo", TellFrom::Lumap, CompanionAsker::Owner, None, 10.0);
    let old = e.bus.companion_ask.as_ref().unwrap().id;
    assert_eq!(
        e.companion_command_as(
            CompanionCommand::SetEnabled(false),
            CompanionAsker::Phone,
            Some("phone-o".into()),
            11.0,
            false
        ),
        Ok(false)
    );
    assert!(
        e.status.starts_with(
            "No longer asking to undo my last change. Shall I turn the companion off (asked from a phone)?"
        ),
        "{}",
        e.status
    );
    // Yes or No drawn for the old question answer nothing.
    assert_eq!(
        e.approve_companion_ask_for(CompanionAsker::Owner, Some(old), 12.0),
        Err(STALE_ANSWER.into())
    );
    e.decline_companion_ask_for(Some(old));
    assert!(
        e.bus.companion_ask.is_some(),
        "the new question still waits"
    );
    assert!(e.project.companion.enabled);

    // Nobody answers for a minute: it lapses, and a late "sure" does nothing.
    e.tell_companion_as("sure", TellFrom::Lumap, CompanionAsker::Owner, None, 72.0);
    assert!(e.bus.companion_ask.is_none());
    assert!(e.project.companion.enabled, "a late yes runs nothing");
    assert_eq!(e.status, ask_lapsed_sentence("turn the companion off"));
    // A lapsed question is dropped by the frame too, with nobody typing.
    e.tell_companion_as("undo", TellFrom::Lumap, CompanionAsker::Owner, None, 100.0);
    assert!(e.bus.companion_ask.is_some());
    assert!(
        !e.expire_companion_ask(160.0),
        "a minute to the second still waits"
    );
    e.tick_companion(std::time::Instant::now(), 160.5, None);
    assert!(e.bus.companion_ask.is_none());

    // Show mode starting or stopping drops a waiting question.
    e.tell_companion_as("undo", TellFrom::Lumap, CompanionAsker::Owner, None, 200.0);
    assert!(e.bus.companion_ask.is_some());
    e.enter_show_mode();
    assert!(e.bus.companion_ask.is_none());
    let _ = e.companion_command_as(
        CompanionCommand::SetEnabled(false),
        CompanionAsker::Phone,
        Some("phone-o".into()),
        201.0,
        false,
    );
    assert!(e.bus.companion_ask.is_some());
    e.exit_show_mode();
    assert!(e.bus.companion_ask.is_none());

    // A new show starts with nothing waiting.
    e.tell_companion_as("undo", TellFrom::Lumap, CompanionAsker::Owner, None, 300.0);
    let mut fresh = room();
    fresh.adopt_services(&mut e);
    assert!(fresh.bus.companion_ask.is_none());
}

/// The real way a yes reaches one of lumap's own controls: Claude, answering the companion, asks
/// to open a projector window. The card is shown (the preview is no longer refused as not
/// authorized), nothing runs before the owner's yes, and after it the window opens. Going live
/// is never the companion's: refused outright with a plain sentence, and no card.
#[test]
fn a_claude_run_step_on_lumaps_own_controls_runs_after_the_owners_yes() {
    let mut e = room();
    let mut s = AssistantState::default();
    s.companion.active = true;
    s.companion.asker = CompanionAsker::Phone;
    s.companion.who = Some("phone-o".into());

    let open = call(&serde_json::json!({"cmd": "open_window", "output": "left"}));
    let card = preview(&mut s, &mut e, open.clone(), 1.0);
    assert!(card.needs_approval && card.refused.is_none(), "{card:?}");
    let early = execute(&mut s, &mut e, open.clone(), 1.0);
    assert!(early.is_error, "{}", early.content);
    assert!(
        !e.open_outputs.contains(&"left".to_string()),
        "nothing before a yes"
    );

    approve_card(&mut s, &mut e, open.clone(), 2.0);
    let done = execute(&mut s, &mut e, open.clone(), 2.0);
    assert!(!done.is_error, "{}", done.content);
    assert!(
        e.open_outputs.contains(&"left".to_string()),
        "the yes opened it"
    );

    // The yes was for that one step, once: the same step again has none.
    e.open_outputs.clear();
    assert!(execute(&mut s, &mut e, open, 3.0).is_error);
    assert!(e.open_outputs.is_empty());

    let live = call(&serde_json::json!({"cmd": "go_live"}));
    let sentence = "The companion is never allowed to go live.";
    assert_eq!(
        preview(&mut s, &mut e, live.clone(), 4.0)
            .refused
            .as_deref(),
        Some(sentence)
    );
    let refused = execute(&mut s, &mut e, live, 4.0);
    assert!(refused.is_error);
    assert_eq!(refused.content, sentence);
    assert!(!e.show_mode);
}

/// Shows the card for `call` and has an owner's paired phone tap yes on it, the way
/// `answer_phone_assistant` in the app does.
fn phone_yes_on_card(
    s: &mut AssistantState,
    e: &mut Editor,
    call: &ToolCall,
    now: f64,
) -> Result<(), String> {
    let card = preview(s, e, call.clone(), now);
    assert!(card.needs_approval && card.refused.is_none(), "{card:?}");
    s.pending_approval = Some(PendingApproval {
        id: call.id.clone(),
        action: call.name.clone(),
        summary: card.summary,
        uses_photo: false,
        diff: Vec::new(),
        ghost: Vec::new(),
    });
    s.decide_approval_from(true, false, YesFrom::Away)
}

/// One of lumap's own controls needs a yes at the computer: a paired phone's yes on the card to
/// open a projector window opens nothing, says why in a plain sentence, and leaves the card up;
/// the same card answered at the computer opens it. A phone's yes on a step that is not one of
/// lumap's own controls still runs it.
#[test]
fn a_phones_yes_never_opens_lumaps_own_controls_and_the_computers_does() {
    use crate::state::copilot_card::NEEDS_YES_AT_COMPUTER;
    let mut e = room();
    let mut s = AssistantState::default();
    s.companion.active = true;
    s.companion.asker = CompanionAsker::Phone;
    s.companion.who = Some("phone-o".into());

    let open = call(&serde_json::json!({"cmd": "open_window", "output": "left"}));
    let err = phone_yes_on_card(&mut s, &mut e, &open, 1.0).unwrap_err();
    assert_eq!(err, NEEDS_YES_AT_COMPUTER);
    assert!(
        s.pending_approval.as_ref().is_some_and(|p| p.id == open.id),
        "the card stays up for the computer"
    );
    let ran = execute(&mut s, &mut e, open.clone(), 1.0);
    assert!(ran.is_error, "{}", ran.content);
    assert!(e.open_outputs.is_empty(), "the phone's yes opened nothing");

    // Answered at the computer, the same card opens it.
    approve_card(&mut s, &mut e, open.clone(), 2.0);
    let done = execute(&mut s, &mut e, open, 2.0);
    assert!(!done.is_error, "{}", done.content);
    assert_eq!(e.open_outputs, vec!["left".to_string()]);

    // A phone's yes on a show change that is not one of lumap's own controls still runs.
    let dim = call(&serde_json::json!({
        "cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.2
    }));
    phone_yes_on_card(&mut s, &mut e, &dim, 3.0).unwrap();
    let done = execute(&mut s, &mut e, dim, 3.0);
    assert!(!done.is_error, "{}", done.content);
    assert!((logo_opacity(&e) - 0.2).abs() < 1e-6);
}
