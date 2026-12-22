//! The room's sounds never hold up the frame for the check that `ffplay` is there, and nothing
//! that should still be heard is lost to the moment before it has answered.
#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::demo_project;
use lumap_core::room_clock::Zone;
use lumap_sources::audio::mixer::ClipDecoder;

/// A show on a headless mixer whose player has not said yet whether it can play.
fn starting_up() -> (Editor, Arc<MixedAudioOut>) {
    let decoder: ClipDecoder = Arc::new(|_| Err("no files in this test".to_string()));
    let out = Arc::new(MixedAudioOut::headless(decoder));
    let show = Editor::new(demo_project(), None);
    show.use_room_mixer(Arc::clone(&out));
    answered(&show, false);
    (show, out)
}

fn answered(show: &Editor, yes: bool) {
    with_audio_rt_mut(show.session_id, |rt| rt.player_unanswered = !yes);
}

#[test]
fn a_rooms_sounds_never_ask_with_the_call_that_waits() {
    let waits = include_str!("room_audio.rs")
        .lines()
        .filter(|l| l.contains(".available()"))
        .count();
    assert_eq!(waits, 0, "use ready_mixer: this runs on the frame thread");
}

#[test]
fn a_sound_tried_before_the_player_answers_is_not_played_and_one_after_is_played_once() {
    let (mut show, out) = starting_up();
    let bell = synthesize_soundboard_sfx("chime");
    assert!(!show.preview_spatial_sfx(&bell, None));
    assert_eq!(out.active_channels(), 0);
    answered(&show, true);
    assert!(show.preview_spatial_sfx(&bell, None));
    assert_eq!(out.active_channels(), 1);
}

#[test]
fn a_wall_loop_set_before_the_player_answers_is_there_when_it_does() {
    let (mut show, out) = starting_up();
    let wall = show.project.surfaces[0].id.clone();
    show.place_soundboard_loop("rain", &wall, [0.5, 0.5], 0.2)
        .unwrap();
    // Nothing sets the voices again once the player answers, so the voice must be there now.
    assert_eq!(show.active_soundboard_voice_count(), 1);
    assert_eq!(out.active_channels(), 1);
}

#[test]
fn a_countdown_due_before_the_player_answers_rings_once_when_it_does() {
    let (mut show, out) = starting_up();
    let wall = show.project.surfaces[0].id.clone();
    show.add_memory_pin(&wall, [0.5, 0.5], "tea", None, Some(1_000), None)
        .unwrap();
    show.tick_rule_clock_at(1_001.0, Some(Zone::fixed(0)), 0.0);
    assert_eq!(out.active_channels(), 0, "nothing can be heard yet");
    answered(&show, true);
    show.tick_rule_clock_at(1_002.0, Some(Zone::fixed(0)), 1.0);
    assert_eq!(out.active_channels(), 1, "it rings");
    show.tick_rule_clock_at(1_003.0, Some(Zone::fixed(0)), 2.0);
    assert_eq!(out.active_channels(), 1, "and does not ring again");
}
