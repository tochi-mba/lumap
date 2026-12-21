//! The wall loops follow the show and the room every frame: going live, the show's end, undo,
//! redo and a show taken in by the playlist are heard without an edit of the loops.
#![allow(clippy::unwrap_used)]

use super::super::soundboard::{write_soundboard_loops, WallSoundLoop};
use super::*;
use lumap_core::project::demo_project;
use lumap_sources::audio::mixer::ClipDecoder;

fn headless() -> Arc<MixedAudioOut> {
    let decoder: ClipDecoder = Arc::new(|_| Err("no files in this test".to_string()));
    Arc::new(MixedAudioOut::headless(decoder))
}

/// How loud `out` is once a level change has had time to ramp (a voice's volume moves over
/// 80 ms): the loudest sample of the last of ten blocks.
fn loudness(out: &MixedAudioOut) -> i32 {
    let mut last = Vec::new();
    for _ in 0..10 {
        last = out.render_block(BLOCK_FRAMES);
    }
    last.iter().map(|s| i32::from(*s).abs()).max().unwrap_or(0)
}

/// A show playing through `out`, with two cues to go live with.
fn show_on(out: &Arc<MixedAudioOut>) -> Editor {
    let mut show = Editor::new(demo_project(), None);
    show.use_room_mixer(Arc::clone(out));
    show.store_cue("Opening", 0.0);
    show.store_cue("Closing", 0.0);
    show
}

#[test]
fn a_loop_placed_before_going_live_is_quiet_while_the_show_has_the_room_and_comes_back() {
    let out = headless();
    let mut show = show_on(&out);
    let wall = show.project.surfaces[0].id.clone();
    show.place_soundboard_loop("rain", &wall, [0.5, 0.5], 0.2)
        .unwrap();
    show.tick_ambient(0.5);
    let before = loudness(&out);
    assert!(before > 100, "the loop is heard in the editor ({before})");

    // Go live: the show has the room, and its sound is the show's alone.
    show.enter_show_mode();
    show.cue_go(0, 1.0);
    show.tick_ambient(1.1);
    assert!(show.effective_audio_env().show_running);
    let live = loudness(&out);
    assert!(
        live * 10 < before,
        "the wall loop played through the show at its old level ({live} against {before})"
    );
    assert_eq!(show.active_soundboard_voice_count(), 1, "it waits, silent");

    // The show ends: the loop comes back.
    show.exit_show_mode();
    show.tick_ambient(2.0);
    let after = loudness(&out);
    assert!(
        after * 2 > before,
        "the loop did not come back after the show ({after} against {before})"
    );
}

#[test]
fn undo_of_placing_a_loop_stops_it_and_redo_starts_it_again() {
    let out = headless();
    let mut show = show_on(&out);
    let wall = show.project.surfaces[0].id.clone();
    show.place_soundboard_loop("rain", &wall, [0.5, 0.5], 0.2)
        .unwrap();
    show.tick_ambient(0.5);
    assert_eq!(show.active_soundboard_voice_count(), 1);

    assert!(show.undo());
    show.tick_ambient(1.0);
    assert!(show.soundboard_loops().is_empty());
    assert_eq!(
        show.active_soundboard_voice_count(),
        0,
        "the undone loop played on"
    );

    assert!(show.redo());
    show.tick_ambient(1.5);
    assert_eq!(show.soundboard_loops().len(), 1);
    assert_eq!(
        show.active_soundboard_voice_count(),
        1,
        "the redone loop stayed silent"
    );
    assert!(loudness(&out) > 100, "the redone loop is heard");
}

#[test]
fn a_show_the_playlist_takes_in_plays_its_saved_loops_without_an_edit() {
    let old_out = headless();
    let mut old = show_on(&old_out);
    old.enter_show_mode();

    // The next show on the list has a loop saved in its file.
    let next_out = headless();
    let mut next = show_on(&next_out);
    let wall = next.project.surfaces[0].id.clone();
    let saved = WallSoundLoop {
        id: "rain-1".into(),
        surface_id: wall,
        ..WallSoundLoop::default()
    };
    write_soundboard_loops(&mut next.project, &[saved]);
    assert_eq!(next.active_soundboard_voice_count(), 0, "not playing yet");

    // What the playlist does when the next show takes the wall (`play_next_show`).
    next.adopt_services(&mut old);
    next.show_mode = old.show_mode;
    let clock = next.sources.time();
    let _ = next.cue_go(0, clock);
    next.tick_show(clock);
    assert_eq!(
        next.active_soundboard_voice_count(),
        1,
        "the next show's saved loop never started"
    );
    let _ = next_out.render_block(BLOCK_FRAMES);
    assert_eq!(next_out.active_channels(), 1);

    // Its show over, the loop is heard.
    next.exit_show_mode();
    next.tick_show(clock + 1.0);
    assert!(loudness(&next_out) > 100, "the saved loop is heard");
}
