//! The black a start holds the wall in: only a person at this computer ends it.

use super::*;
use crate::jukebox::Jukebox;
use lumap_control::web::dock::DockAction;
use lumap_control::web::phones::PhoneStore;
use lumap_control::web::RemoteCommand;
use lumap_core::command::{Command, CommandEnvelope};
use lumap_core::project::demo_project;
use lumap_core::shortcuts::ShortcutTarget;
use lumap_sources::audio::player::FakeOut;
use std::sync::Arc;

fn held() -> Held {
    Held {
        why: Why::Blackout,
        stopped: 1_766_400_000,
        asks: false,
    }
}

/// The demo in a live show, held black before its first frame.
fn dark() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.enter_show_mode();
    e.hold_black(held(), false);
    e
}

/// The projector gets nothing to draw, asked before and after the frame's own look.
fn assert_black(e: &mut Editor, after: &str) {
    for _ in 0..2 {
        let scene = e.output_scene("left").unwrap();
        assert!(scene.draws.is_empty() && scene.post.blackout, "{after}");
        e.keep_held_black(false);
    }
    assert!(e.wall_held_black() && e.project.blackout, "{after}");
}

fn blackout_off() -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(BLACKOUT).unwrap(),
        value: ParamValue::Bool(false),
    }
}

#[test]
fn nothing_a_program_sends_lights_a_wall_held_black() {
    let mut e = dark();
    assert_black(&mut e, "at the start");
    assert!(!e.handle_control(&blackout_off(), 1.0));
    assert_eq!(e.status, REFUSED);
    assert_black(&mut e, "OSC, MIDI or a phone's fader");
    for actor in [
        Actor::Osc,
        Actor::Midi,
        Actor::PhoneRemote,
        Actor::Rule,
        Actor::Mcp,
        Actor::Assistant,
        Actor::Lab,
    ] {
        let toggle = CommandEnvelope::new(actor, Command::ToggleBlackout);
        assert!(e.dispatch(toggle, 2.0).is_err(), "{actor:?}");
        assert_black(&mut e, "a command");
    }
    // A cue that carries Blackout off, as one from an older file may.
    e.store_cue("lit", 0.0);
    e.project.cues[0]
        .values
        .insert(BLACKOUT.into(), ParamValue::Bool(false));
    e.cue_go(0, 3.0);
    e.tick_show(3.1);
    assert_black(&mut e, "a cue");
    // Whatever writes the show itself.
    e.project.blackout = false;
    assert_black(&mut e, "the show changed under it");
}

#[test]
fn a_shortcut_pressed_from_elsewhere_does_not_lift_it() {
    let mut e = Editor::new(demo_project(), None);
    let made = e
        .create_room_shortcut("Dark", &ShortcutTarget::ToggleBlackout, None)
        .unwrap();
    e.hold_black(held(), false);
    assert!(e
        .trigger_room_shortcut(&made.id, &made.secret_token, 1000)
        .is_err());
    assert_black(&mut e, "a shortcut");
}

#[test]
fn a_person_lifts_it_once_and_blackout_is_ordinary_again() {
    let mut e = dark();
    let dirty = e.dirty;
    // The lab's key, or that of a phone that has the pointer, arrives like a person's.
    e.keep_held_black(true);
    assert!(!e.toggle_blackout(1.0));
    assert_eq!(e.status, NOT_YOU);
    assert_black(&mut e, "a program's key");
    assert!(e.toggle_blackout(1.0));
    assert!(!e.wall_held_black() && !e.project.blackout);
    assert_eq!(e.dirty, dirty, "the restart's black is no edit");
    let scene = e.output_scene("left").unwrap();
    assert!(!scene.post.blackout && !scene.draws.is_empty());
    // From here a desk may press it and lift it as ever.
    e.toggle_blackout(2.0);
    assert!(e.project.blackout);
    assert!(e.handle_control(&blackout_off(), 3.0));
    assert!(!e.project.blackout);
}

#[test]
fn it_goes_on_over_the_next_show_and_into_no_file() {
    let mut old = dark();
    let mut next = Editor::new(demo_project(), None);
    next.adopt_services(&mut old);
    assert_black(&mut next, "another show");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sent.lumap.toml");
    next.save_as(&path).unwrap();
    assert!(!Project::load(&path).unwrap().blackout, "sent blacked out");
    assert_black(&mut next, "saving");
    // A show that is black in its own file stays so there.
    let mut own = Editor::new(demo_project(), None);
    own.project.blackout = true;
    own.hold_black(held(), false);
    own.save_as(&path).unwrap();
    assert!(Project::load(&path).unwrap().blackout);
    // Unless the restart put it on: then it is not the show's.
    let mut told = Editor::new(demo_project(), None);
    told.project.blackout = true;
    told.hold_black(held(), true);
    told.save_as(&path).unwrap();
    assert!(!Project::load(&path).unwrap().blackout);
}

#[test]
fn a_live_show_and_a_blackout_are_what_the_next_start_is_told() {
    let mut e = Editor::new(demo_project(), None);
    assert_eq!(e.black_after_a_stop(), None);
    e.enter_show_mode();
    assert_eq!(e.black_after_a_stop(), Some(Why::Show));
    e.toggle_blackout(1.0);
    assert_eq!(e.black_after_a_stop(), Some(Why::Blackout));
    e.toggle_blackout(2.0);
    e.exit_show_mode();
    assert_eq!(e.black_after_a_stop(), None);
    e.hold_black(held(), false);
    assert_eq!(e.black_after_a_stop(), Some(Why::Blackout), "stopped twice");
}

#[test]
fn undo_a_recovered_draft_and_the_dock_leave_it_black() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.set_param(BLACKOUT, ParamValue::Bool(true)));
    e.commit();
    e.hold_black(held(), false);
    assert!(e.undo());
    assert!(!e.project.blackout, "Undo took the show's own off");
    assert_black(&mut e, "Undo");

    let dir = tempfile::tempdir().unwrap();
    let draft = dir.path().join("draft.lumap.toml.autosave");
    demo_project().save(&draft).unwrap();
    e.recovery = Some(draft);
    assert!(e.recover());
    assert_black(&mut e, "a recovered draft");

    let off = RemoteCommand::Dock(DockAction::Blackout(false));
    assert_ne!(e.run_remote_command(off, 1.0), Ok(true));
    assert_black(&mut e, "the dock");
}

#[test]
fn a_party_begins_and_ends_black() {
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    e.set_phone_store(Arc::new(PhoneStore::new_in_memory()));
    e.hold_black(held(), false);
    let room = crate::party::room_of(&e.project, &e.base_dir()).unwrap();
    e.begin_party(room, &[]).unwrap();
    assert_black(&mut e, "a party");
    assert!(e.end_party());
    assert_black(&mut e, "the show after it");
}

#[test]
fn nothing_is_heard_while_it_is_held_whatever_blackout_does_to_music() {
    let mut e = dark();
    e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    // Not by the show's Blackout: by the held black alone.
    e.project.blackout = false;
    e.sync_music_mute();
    assert!(e.jukebox.muted());
    e.keep_held_black(false);
    assert!(e.toggle_blackout(1.0));
    assert!(!e.jukebox.muted());
}
