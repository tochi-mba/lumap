//! Game Mode switched whole, and a game's OSC refused with a reason, through the real ways in:
//! an OSC message on lumap's UDP port run by the frame's poll, and a command through the bus,
//! in edit mode and live.
#![allow(clippy::unwrap_used)]

use crate::state::Editor;
use lumap_control::feedback::OscFeedback;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use lumap_sources::audio::mixer::{ClipDecoder, MixedAudioOut};
use std::net::UdpSocket;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Pads `s` with a nul to a multiple of four bytes, as OSC wants.
fn pad(buf: &mut Vec<u8>, s: &[u8]) {
    buf.extend_from_slice(s);
    buf.push(0);
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

/// An OSC message of one float argument.
fn osc_number(address: &str, v: f32) -> Vec<u8> {
    let mut buf = Vec::new();
    pad(&mut buf, address.as_bytes());
    pad(&mut buf, b",f");
    buf.extend(v.to_be_bytes());
    buf
}

/// An OSC message of one string argument.
fn osc_text(address: &str, text: &str) -> Vec<u8> {
    let mut buf = Vec::new();
    pad(&mut buf, address.as_bytes());
    pad(&mut buf, b",s");
    pad(&mut buf, text.as_bytes());
    buf
}

/// An editor listening for OSC on a port of its own, with a socket to send from.
fn listening() -> (Editor, UdpSocket, u16) {
    let mut e = Editor::new(demo_project(), None);
    let port = e.start_ephemeral_osc();
    (e, UdpSocket::bind("127.0.0.1:0").unwrap(), port)
}

/// Sends `packet` to the editor and polls OSC as frames do until one message has run (or
/// was refused): the audit then holds its entry.
fn send(e: &mut Editor, from: &UdpSocket, port: u16, packet: &[u8]) {
    let last_sequence = |e: &Editor| e.bus.recent_audit().back().map(|entry| entry.seq);
    let before = last_sequence(e);
    from.send_to(packet, ("127.0.0.1", port)).unwrap();
    let start = Instant::now();
    while last_sequence(e) == before {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "the message never ran"
        );
        e.poll_osc();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The reason the bus kept for the last message, when it was refused.
fn last_refusal(e: &Editor) -> Option<String> {
    let last = e.bus.recent_audit().back().unwrap();
    (!last.accepted).then(|| last.reason.clone().unwrap_or_default())
}

fn bus(
    e: &mut Editor,
    by: Actor,
    enabled: bool,
) -> Result<lumap_core::command::CommandOutcome, String> {
    e.dispatch(
        CommandEnvelope::new(by, Command::ToggleGameMode { enabled }),
        1.0,
    )
}

/// Game Mode is on whole: the flag, the wall asked for, and the Spout receiver asked to open
/// for the show's sender (asked even on a computer without Spout, where it cannot open).
fn assert_on_whole(e: &Editor) {
    assert!(e.project.game.enabled);
    assert_eq!(
        e.game.bound_sender.as_deref(),
        Some(e.project.game.spout_sender.as_str()),
        "the Spout receiver was asked to open"
    );
    let Some(switch) = e.stage.last_switch.as_ref() else {
        panic!("the wall was asked for");
    };
    assert_eq!(switch.reason, "Game Mode (Spout)");
}

#[test]
fn osc_game_enabled_switches_game_mode_on_whole_in_edit_mode_and_live() {
    for live in [false, true] {
        let (mut e, from, port) = listening();
        if live {
            e.enter_show_mode();
        }
        send(&mut e, &from, port, &osc_number("/game/enabled", 1.0));
        assert_eq!(last_refusal(&e), None, "live: {live}");
        assert_on_whole(&e);
        assert!(e.status.starts_with("Game Mode is on"), "{}", e.status);
        assert_eq!(
            e.history.undo_len(),
            0,
            "a controller leaves no step in Undo"
        );
        send(&mut e, &from, port, &osc_number("/game/enabled", 0.0));
        assert!(!e.project.game.enabled, "live: {live}");
        assert_eq!(e.game.bound_sender, None, "the receiver is let go");
        assert_eq!(e.status, "Game Mode is off.");
    }
}

#[test]
fn a_rule_may_not_run_the_game_mode_command() {
    let mut e = Editor::new(demo_project(), None);
    let refused = bus(&mut e, Actor::Rule, true).unwrap_err();
    assert!(refused.contains("not authorized"), "{refused}");
    assert!(!e.project.game.enabled);
}

#[test]
fn the_bus_switches_game_mode_whole_in_edit_mode_and_live_and_says_so() {
    // A person's own switch is one step in Undo while editing; a controller's none; live, none.
    for (live, by, steps) in [
        (false, Actor::Palette, 1),
        (false, Actor::PhoneRemote, 0),
        (true, Actor::Palette, 0),
        (true, Actor::PhoneRemote, 0),
    ] {
        let mut e = Editor::new(demo_project(), None);
        if live {
            e.enter_show_mode();
        }
        let on = bus(&mut e, by, true).unwrap();
        assert!(on.changed, "live: {live} {by:?}");
        assert_on_whole(&e);
        let said = on.message.unwrap();
        assert!(said.starts_with("Game Mode is on"), "{said}");
        assert_eq!(said, e.status);
        assert_eq!(e.history.undo_len(), steps, "live: {live} {by:?}");
        if live {
            assert!(!e.dirty, "a switch during the show is not a change to it");
        }
        let off = bus(&mut e, by, false).unwrap();
        assert!(
            off.changed && !e.project.game.enabled,
            "live: {live} {by:?}"
        );
        assert_eq!(off.message.as_deref(), Some("Game Mode is off."));
    }
}

#[test]
fn osc_game_enabled_refuses_what_is_not_on_or_off_and_says_why_to_feedback() {
    let (mut e, from, port) = listening();
    let hears = UdpSocket::bind("127.0.0.1:0").unwrap();
    hears
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    e.feedback = Some(OscFeedback::new(hears.local_addr().unwrap()).unwrap());
    let said = "Game Mode takes 1 to switch it on or 0 to switch it off.";
    // OSC itself drops a float that is not finite; the text is what reaches lumap.
    for packet in [
        osc_text("/game/enabled", "maybe"),
        osc_text("/game/enabled", "nan"),
    ] {
        send(&mut e, &from, port, &packet);
        assert_eq!(last_refusal(&e).as_deref(), Some(said));
        assert_eq!(e.status, said);
        assert!(!e.project.game.enabled, "a refused message changes nothing");
        let mut buf = [0_u8; 512];
        let n = hears.recv(&mut buf).unwrap();
        let got = &buf[..n];
        assert!(got.starts_with(b"/lumap/refused\0"), "{got:?}");
        assert!(
            got.windows(said.len()).any(|w| w == said.as_bytes()),
            "the reason reaches the controller"
        );
    }
    // A number that is not one, through the bus as any controller's value comes.
    for actor in [Actor::Osc, Actor::Midi] {
        let refused = e.dispatch(
            CommandEnvelope::new(
                actor,
                Command::SetParam {
                    address: "/game/enabled".into(),
                    value: ParamValue::Number(f64::NAN),
                },
            ),
            1.0,
        );
        assert_eq!(refused.unwrap_err(), said, "{actor:?}");
        assert!(!e.project.game.enabled);
    }
}

#[test]
fn game_sound_numbers_that_are_not_numbers_are_refused_with_a_reason() {
    let (mut e, from, port) = listening();
    let surface = e.project.surfaces[0].id.clone();
    for (address, args, bad) in [
        ("/game/sound/place", "brick nan 0.5 1".to_string(), "nan"),
        ("/game/sound/place", "brick 0.2 0.5 inf".to_string(), "inf"),
        (
            "/lumap/stage/audio/sfx_at",
            format!("brick {surface} inf 0.5"),
            "inf",
        ),
        (
            "/lumap/stage/audio/sfx_at",
            format!("brick {surface} 0.5 0.5 NaN"),
            "NaN",
        ),
        (
            "/lumap/stage/audio/emitter_pos",
            "engine 1 nan 2".to_string(),
            "nan",
        ),
    ] {
        let osc_before = e.game.pending_game_osc.len();
        send(&mut e, &from, port, &osc_text(address, &args));
        let said = format!("{address} takes plain numbers, and \"{bad}\" is not one.");
        assert_eq!(last_refusal(&e), Some(said.clone()), "{address} {args}");
        assert_eq!(e.status, said);
        assert_eq!(
            e.game.pending_game_osc.len(),
            osc_before,
            "nothing is answered"
        );
    }
    assert!(e.take_game_sfx().is_empty(), "no sound was queued");
}

#[test]
fn placed_game_sounds_over_osc_play_on_the_rooms_one_mixer() {
    let (mut e, from, port) = listening();
    let decoder: ClipDecoder = Arc::new(|_| Err("no files in this test".to_string()));
    let mixer = Arc::new(MixedAudioOut::headless(decoder));
    e.use_room_mixer(Arc::clone(&mixer));
    send(
        &mut e,
        &from,
        port,
        &osc_text("/game/sound/place", "brick 0.2 0.5 1"),
    );
    assert_eq!(last_refusal(&e), None);
    assert_eq!(
        mixer.active_channels(),
        1,
        "the placed sound plays on the room's mixer"
    );
    let surface = e.project.surfaces[0].id.clone();
    send(
        &mut e,
        &from,
        port,
        &osc_text(
            "/lumap/stage/audio/sfx_at",
            &format!("brick {surface} 0.5 0.5"),
        ),
    );
    assert_eq!(last_refusal(&e), None);
    assert_eq!(
        mixer.active_channels(),
        2,
        "and so does a sound at a surface's point"
    );
}

#[test]
fn placed_game_sound_plays_once_while_builtin_game_runs() {
    let mut e = Editor::new(demo_project(), None);
    let decoder: ClipDecoder = Arc::new(|_| Err("no files in this test".to_string()));
    let mixer = Arc::new(MixedAudioOut::headless(decoder));
    e.use_room_mixer(Arc::clone(&mixer));
    e.start_builtin_game();
    let _ = e.take_game_sfx();
    e.dispatch_with_context(
        CommandEnvelope::new(
            Actor::Osc,
            Command::SetParam {
                address: "/game/sound/place".into(),
                value: ParamValue::Text("brick 0.2 0.5 1".into()),
            },
        ),
        lumap_core::recording_consent::ActorContext::local_osc(),
        1.0,
    )
    .unwrap();
    assert_eq!((mixer.active_channels(), e.take_game_sfx().len()), (1, 0));
}

#[test]
fn placed_game_sound_sent_before_builtin_game_starts_leaves_queue_empty() {
    let (mut e, from, port) = listening();
    let decoder: ClipDecoder = Arc::new(|_| Err("no files in this test".to_string()));
    let mixer = Arc::new(MixedAudioOut::headless(decoder));
    e.use_room_mixer(Arc::clone(&mixer));
    send(
        &mut e,
        &from,
        port,
        &osc_text("/game/sound/place", "brick 0.2 0.5 1"),
    );
    assert_eq!(last_refusal(&e), None);
    e.start_builtin_game();
    assert_eq!(mixer.active_channels(), 1);
    assert!(e.take_game_sfx().is_empty());
}

/// A show saved with Game Mode on, opened from its file with one cue, and the file's path.
fn game_show(dir: &std::path::Path) -> (Editor, std::path::PathBuf) {
    let path = dir.join("game.lumap.toml");
    let mut show = demo_project();
    show.game.enabled = true;
    show.save(&path).unwrap();
    let mut e = Editor::new(
        lumap_core::project::Project::load(&path).unwrap(),
        Some(path.clone()),
    );
    e.store_cue("Opening", 0.0);
    e.save().unwrap();
    assert!(!e.dirty);
    (e, path)
}

fn file_says_game_on(path: &std::path::Path) -> bool {
    lumap_core::project::Project::load(path)
        .unwrap()
        .game
        .enabled
}

#[test]
fn a_cue_go_live_leaves_a_game_the_show_has_on_and_the_show_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path) = game_show(dir.path());
    let port = e.start_ephemeral_osc();
    let from = UdpSocket::bind("127.0.0.1:0").unwrap();
    e.enter_show_mode();
    let bound = e.game.bound_sender.clone();
    // GO from a controller, and the GO a playlist's first cue and a resume make (`cue_go`).
    send(&mut e, &from, port, &osc_number("/cue/go", 1.0));
    assert!(e.cue_go(0, 2.0));
    assert!(e.project.game.enabled, "the game the show has on stays on");
    assert_eq!(
        e.game.bound_sender, bound,
        "and its picture is still listened for"
    );
    assert!(!e.dirty, "the show is not marked as changed");
    e.save().unwrap();
    assert!(file_says_game_on(&path));
}

#[test]
fn a_switch_during_the_show_ends_with_it_and_is_never_saved() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path) = game_show(dir.path());
    let port = e.start_ephemeral_osc();
    let from = UdpSocket::bind("127.0.0.1:0").unwrap();
    e.enter_show_mode();
    send(&mut e, &from, port, &osc_number("/game/enabled", 0.0));
    assert!(!e.project.game.enabled, "off for the rest of the show");
    assert!(e.saved_game_flag(), "the show still says on");
    assert!(!e.dirty);
    // Saving during the show, and the autosave, keep what the show says.
    e.save().unwrap();
    assert!(file_says_game_on(&path));
    e.exit_show_mode();
    assert!(e.project.game.enabled, "leaving the show puts it back");
    assert_eq!(e.game.live_saved, None);
    assert!(!e.dirty, "and the show is not marked as changed");
    assert_eq!(
        e.game.bound_sender.as_deref(),
        Some(e.project.game.spout_sender.as_str())
    );
}

#[test]
fn undo_and_redo_of_game_mode_bring_the_wall_and_the_receiver_along() {
    let mut e = Editor::new(demo_project(), None);
    bus(&mut e, Actor::Palette, true).unwrap();
    assert_on_whole(&e);
    assert!(e.undo());
    assert!(!e.project.game.enabled);
    assert_eq!(e.game.bound_sender, None, "undo lets the receiver go");
    e.stage.last_switch = None;
    assert!(e.redo());
    assert_on_whole(&e);
}

#[test]
fn a_refusal_quotes_at_most_32_plain_characters_and_the_lab_hears_the_reason() {
    let (mut e, from, port) = listening();
    let long = format!("\u{7}{}", "9x".repeat(40));
    send(
        &mut e,
        &from,
        port,
        &osc_text("/game/sound/place", &format!("brick {long} 0.5 1")),
    );
    let said = format!(
        "/game/sound/place takes plain numbers, and \"{}\" is not one.",
        "9x".repeat(16)
    );
    assert_eq!(e.status, said);
    assert_eq!(last_refusal(&e), Some(said));
    // The lab's own edit of the value answers with the reason, and none is left behind.
    let refused = e.dispatch(
        CommandEnvelope::new(
            Actor::Lab,
            Command::SetParam {
                address: "/game/enabled".into(),
                value: ParamValue::Text("maybe".into()),
            },
        ),
        1.0,
    );
    assert_eq!(
        refused.unwrap_err(),
        "Game Mode takes 1 to switch it on or 0 to switch it off."
    );
    assert_eq!(e.game.dev.said_no, None);
}
