//! Mote through an evening: company, an empty room, somebody back; and who wins over the room.

use super::*;
use crate::state::ambient_presence::PresenceReading;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;

/// A show with a Mote that follows the room, at nine in the evening, with a camera watching.
fn evening() -> (Editor, String) {
    let mut e = Editor::new(demo_project(), None);
    e.fixed_clock_secs = Some(21.0 * 3600.0);
    let presence = &mut e.project.ambient.presence;
    presence.enabled = true;
    presence.wake_secs = 0.0;
    presence.rest_after_secs = 20.0;
    presence.dark_after_secs = 40.0;
    // Nothing else in this show asks who is there.
    e.project.ambient.pieces.clear();
    let id = e.add_source(SourceKind::Pet(PetConfig::default()));
    let wall = e.project.surfaces.iter_mut().find(|s| s.visible).unwrap();
    wall.source.clone_from(&id);
    e.set_mote_follows_room(&id, true);
    (e, id)
}

#[test]
fn only_a_mote_on_the_wall_uses_the_camera_and_only_with_presence_switched_on() {
    let (mut e, id) = evening();
    assert!(e.presence_wants_camera());

    // The switch never turns the camera on by itself: Wake on camera motion is asked first.
    e.project.ambient.presence.enabled = false;
    assert!(!e.presence_wants_camera());
    e.project.ambient.presence.enabled = true;

    e.set_mote_follows_room(&id, false);
    assert!(!e.presence_wants_camera());
    e.set_mote_follows_room(&id, true);
    for s in &mut e.project.surfaces {
        s.visible = false;
    }
    assert!(!e.presence_wants_camera());
}

/// The seconds of `when`, with this much moving in the room.
fn pass(e: &mut Editor, when: std::ops::Range<u32>, motion: f64) {
    for second in when {
        let now = f64::from(second);
        e.sources.set_time(now);
        e.feed_presence(now, Some(PresenceReading { motion, at: None }));
        e.tick_show(now);
    }
}

/// What the picture of `id` was told to wear.
fn worn(e: &Editor, id: &str) -> Option<PetLook> {
    e.sources.last_light_room().pets.get(id).copied()
}

#[test]
fn over_an_evening_mote_curls_up_in_an_empty_room_and_sits_up_when_somebody_comes_in() {
    let (mut e, id) = evening();
    let own = e.project.source(&id).unwrap().kind.clone();

    pass(&mut e, 0..60, 0.5);
    assert_eq!(worn(&e, &id), Some((PetPose::Idle, PetMood::Curious)));

    pass(&mut e, 60..200, 0.0);
    let asleep = (PetPose::Sleep, PetMood::Sleepy);
    assert_eq!(worn(&e, &id), Some(asleep));
    assert_eq!(e.mote_set_by(&id), MoteSetBy::Room(Some(asleep)));

    pass(&mut e, 200..201, 0.5);
    assert_eq!(worn(&e, &id).unwrap().0, PetPose::Greet);
    pass(&mut e, 201..205, 0.5);
    assert_eq!(worn(&e, &id).unwrap().0, PetPose::Sit);
    pass(&mut e, 205..260, 0.5);
    assert_eq!(worn(&e, &id), Some((PetPose::Idle, PetMood::Curious)));

    // The show keeps the Mote it had, and the next time it is opened nothing follows.
    assert_eq!(e.project.source(&id).unwrap().kind, own);
    let again = Editor::new(e.project.clone(), None);
    assert_eq!(again.mote_set_by(&id), MoteSetBy::You);
}

#[test]
fn the_picture_of_mote_is_the_one_the_room_asks_for() {
    let (mut e, id) = evening();
    pass(&mut e, 0..200, 0.0);
    e.sources.poll_now();
    let following = e.sources.frame(&id).unwrap().rgba.clone();

    e.set_mote_follows_room(&id, false);
    e.tell_last_light();
    e.sources.poll_now();
    assert_ne!(e.sources.frame(&id).unwrap().rgba, following);
}

#[test]
fn a_pose_set_any_other_way_wins_and_mote_stops_following() {
    let (mut e, id) = evening();
    pass(&mut e, 0..200, 0.0);
    assert!(worn(&e, &id).is_some());

    assert!(e.set_param(
        &format!("/source/{id}/pose"),
        ParamValue::Text("sit".into())
    ));
    pass(&mut e, 200..260, 0.0);
    assert_eq!(worn(&e, &id), None);
    assert_eq!(e.mote_set_by(&id), MoteSetBy::You);
    let SourceKind::Pet(pet) = &e.project.source(&id).unwrap().kind else {
        panic!("the pet is a pet");
    };
    assert_eq!(pet.pose, PetPose::Sit);
}

#[test]
fn a_show_has_mote_until_it_gives_the_room_back() {
    let (mut e, id) = evening();
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    pass(&mut e, 0..100, 0.0);
    assert!(worn(&e, &id).is_some());

    assert!(e.cue_go(0, 100.0));
    pass(&mut e, 100..103, 0.0);
    assert_eq!(worn(&e, &id), None);
    assert_eq!(e.mote_set_by(&id), MoteSetBy::Show);

    assert!(e.cue_go(1, 103.0));
    pass(&mut e, 103..106, 0.0);
    assert!(worn(&e, &id).is_some());
}
