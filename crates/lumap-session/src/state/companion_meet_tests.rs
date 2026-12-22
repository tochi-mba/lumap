//! Meeting the companion, and each thing it may do: refused while its switch is off, on every
//! road that could ask for it, and done once the owner turned it on.

use super::*;
use crate::state::ambient_ask::NOT_ALLOWED;
use crate::state::companion_view::companion_view_allowed;
use crate::state::copilot_card::YesFrom;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;

fn met() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.meet_companion(Some(&FRIENDS[1])));
    e
}

#[test]
fn a_first_hello_needs_no_key_and_starts_with_everything_off() {
    let e = met();
    let cfg = &e.project.companion;
    assert!(cfg.enabled);
    assert_eq!(
        (cfg.name.as_str(), cfg.avatar_style),
        ("Ember", AvatarStyle::Orb)
    );
    assert_eq!(Friend::of(cfg), Some(&FRIENDS[1]));
    for what in CompanionMay::ALL {
        assert!(!what.on(cfg), "{what:?} is on before anybody chose it");
    }
    assert!(!cfg.mic.enabled);
    let speech = e.companion.speech.as_ref().expect("it says hello");
    assert!(speech.text.contains("I am Ember"), "{}", speech.text);
    assert!(
        speech.text.contains("once I have a brain"),
        "{}",
        speech.text
    );
    assert!(!speech.speaking, "written, not spoken, until it may talk");
}

#[test]
fn a_later_hello_changes_the_friend_and_keeps_what_the_owner_chose() {
    let mut e = met();
    assert!(e.let_companion(CompanionMay::ChangeLight, true));
    e.apply_companion_command(CompanionCommand::SetEnabled(false));
    assert!(e.meet_companion(Some(&FRIENDS[3])));
    let cfg = &e.project.companion;
    assert_eq!(cfg.name, "Pixel");
    assert!(cfg.allow_ambient_edits && !cfg.speak_audio && !cfg.allow_camera_view);

    // Set to just what a new show has, it is still the owner's choice and not a first hello.
    assert!(e.meet_companion(Some(&FRIENDS[0])));
    assert!(e.let_companion(CompanionMay::Talk, true));
    e.apply_companion_command(CompanionCommand::SetEnabled(false));
    assert!(e.meet_companion(None));
    let cfg = &e.project.companion;
    assert!(cfg.speak_audio && cfg.allow_ambient_edits);

    // One of the person's own is greeted as it is.
    e.companion_settings(|c| c.name = "Lumen".into());
    assert_eq!(Friend::of(&e.project.companion), None);
    assert!(e.meet_companion(None));
    assert_eq!(e.project.companion.name, "Lumen");
}

#[test]
fn a_hello_during_a_show_puts_nobody_on_the_wall() {
    let mut e = Editor::new(demo_project(), None);
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.enter_show_mode();
    e.cue_go(0, 1.0);
    assert!(!e.wall_can_be_borrowed(), "the show has the wall");
    assert!(!e.meet_companion(Some(&FRIENDS[0])));
    assert!(!e.project.companion.enabled);
    assert_eq!(e.status, WALL_TAKEN);
}

#[test]
fn talking_aloud_is_refused_while_off_even_when_an_ai_asks_for_it() {
    let mut e = met();
    let say = |e: &mut Editor| {
        e.companion_command_as(
            CompanionCommand::Say {
                text: "Out loud".into(),
                mood: None,
                duration: Some(10.0),
                speak: Some(true),
            },
            CompanionAsker::OutsideAi,
            None,
            1.0,
            false,
        )
        .expect("the words are shown either way");
        e.companion.speech.as_ref().expect("a bubble").speaking
    };
    assert!(!say(&mut e));
    assert!(e.let_companion(CompanionMay::Talk, true));
    assert!(say(&mut e));
}

#[test]
fn looking_is_refused_while_off_whatever_the_view_is_set_to() {
    let mut e = met();
    e.companion_settings(|c| c.vision.mode = CompanionViewMode::LiveCamera);
    assert!(!companion_view_allowed(&e.project.companion));
    // Nobody but the owner's own switch turns it on: an AI is refused.
    let ask = CompanionCommand::SetVision(Box::default());
    assert!(e
        .companion_command_as(ask, CompanionAsker::OutsideAi, None, 1.0, true)
        .is_err());

    assert!(e.let_companion(CompanionMay::Look, true));
    let cfg = &e.project.companion;
    assert!(cfg.allow_camera_view && companion_view_allowed(cfg));
    assert_eq!(cfg.vision.mode, CompanionViewMode::LiveCamera);

    assert!(e.let_companion(CompanionMay::Look, false));
    let cfg = &e.project.companion;
    assert!(!cfg.allow_camera_view);
    assert_eq!(cfg.vision.mode, CompanionViewMode::SimulatedWall);
}

#[test]
fn the_rooms_light_is_refused_while_off_on_every_road() {
    let mut e = met();
    let level = e.project.ambient.level;
    let dim = || Command::SetParam {
        address: "/ambient/level".into(),
        value: ParamValue::Number(0.3),
    };
    // Typed, spoken and from a phone.
    for (from, asker) in [
        (TellFrom::Lumap, CompanionAsker::Owner),
        (TellFrom::Speech, CompanionAsker::Voice),
        (TellFrom::Phone, CompanionAsker::GuestPhone),
    ] {
        e.tell_companion_as("dimmer", from, asker, None, 1.0);
        assert_eq!(e.status, NOT_ALLOWED, "{asker:?}");
    }
    // A step of an AI's run, which shows no card for something the companion just does.
    for asker in [CompanionAsker::OutsideAi, CompanionAsker::CoPilot] {
        let step = CommandEnvelope::new(Actor::Companion(asker), dim());
        assert_eq!(e.dispatch(step, 2.0).unwrap_err(), NOT_ALLOWED, "{asker:?}");
    }
    assert_eq!(e.project.ambient.level.to_bits(), level.to_bits());

    // The owner's yes to that one step runs it, and a guest's never does.
    let step = |asker| CommandEnvelope::new(Actor::Companion(asker), dim());
    let guest = step(CompanionAsker::GuestPhone);
    assert!(e.dispatch_approved(guest, 3.0, YesFrom::Computer).is_err());
    let owner = step(CompanionAsker::Owner);
    assert!(e.dispatch_approved(owner, 3.0, YesFrom::Computer).is_ok());
    let approved = e.project.ambient.level;
    assert!((approved - 0.3).abs() < 1e-6);
    assert!(
        e.dispatch(step(CompanionAsker::Owner), 4.0).is_err(),
        "once"
    );

    assert!(e.let_companion(CompanionMay::ChangeLight, true));
    e.tell_companion_as("dimmer", TellFrom::Lumap, CompanionAsker::Owner, None, 5.0);
    assert!(e.project.ambient.level < approved);
}
