//! A show's room sound ends with the show: New, Open and every other way one show replaces
//! another go through `Editor::adopt_services`. And a memory pin that is due rings, once.
#![allow(clippy::unwrap_used)]

use super::super::soundboard::write_soundboard_loops;
use super::*;
use lumap_core::project::{demo_project, parts_lost, Piece};
use lumap_core::room_clock::Zone;
use lumap_sources::audio::mixer::ClipDecoder;
use std::time::{Duration, Instant};

fn headless() -> Arc<MixedAudioOut> {
    let decoder: ClipDecoder = Arc::new(|_| Err("no files in this test".to_string()));
    Arc::new(MixedAudioOut::headless(decoder))
}

/// Renders `out` until it has no sound left (the last show's loops end on a thread of their
/// own, and fade out).
fn falls_silent(out: &MixedAudioOut) -> bool {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        let _ = out.render_block(BLOCK_FRAMES);
        if out.active_channels() == 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

/// A show with a rain loop on its first wall, playing through `out`.
fn show_with_a_loop(out: &Arc<MixedAudioOut>) -> Editor {
    let mut show = Editor::new(demo_project(), None);
    show.use_room_mixer(Arc::clone(out));
    let wall = show.project.surfaces[0].id.clone();
    show.place_soundboard_loop("rain", &wall, [0.5, 0.5], 0.2)
        .unwrap();
    assert_eq!(show.active_soundboard_voice_count(), 1);
    let _ = out.render_block(BLOCK_FRAMES);
    assert_eq!(out.active_channels(), 1, "the loop plays");
    show
}

#[test]
fn a_shows_wall_loop_stops_when_another_show_replaces_it() {
    let out = headless();
    let mut old = show_with_a_loop(&out);
    let mut next = Editor::new(Project::default(), None);
    next.adopt_services(&mut old);
    assert_eq!(old.active_soundboard_voice_count(), 0);
    assert!(falls_silent(&out), "the old show's loop played on");
}

#[test]
fn an_opened_show_plays_its_own_loops_and_the_last_ones_end() {
    let old_out = headless();
    let mut old = show_with_a_loop(&old_out);
    // The show being opened has a loop of its own, saved in its file.
    let mut opened = Editor::new(demo_project(), None);
    write_soundboard_loops(&mut opened.project, &old.soundboard_loops());
    let opened_out = headless();
    opened.use_room_mixer(Arc::clone(&opened_out));
    assert_eq!(opened.active_soundboard_voice_count(), 0, "not playing yet");
    // What the app does on Open.
    opened.adopt_services(&mut old);
    opened.preserve_room_ambient_from(&old);
    assert_eq!(opened.active_soundboard_voice_count(), 1);
    let _ = opened_out.render_block(BLOCK_FRAMES);
    assert_eq!(
        opened_out.active_channels(),
        1,
        "the opened show's loop plays"
    );
    assert!(falls_silent(&old_out), "the old show's loop played on");
}

/// *Memory-pin countdown chime* was a tick box that changed nothing. A show saved with it off
/// opens as it is, nothing in it is called lost, and its pins ring as they always did.
#[test]
fn a_pin_that_is_due_rings_once_whatever_an_older_show_says_of_its_chime() {
    let mut project = demo_project();
    let wall = project.surfaces[0].id.clone();
    let source = project.sources[0].id.clone();
    let mut piece = Piece::new("timer", &wall, &source);
    piece.audio.timer_cues.memory_pin_countdown_chime = false;
    project.ambient.put(piece);
    let file = project.to_toml().unwrap();
    assert!(
        file.contains("memory_pin_countdown_chime = false"),
        "{file}"
    );
    assert_eq!(parts_lost(&file), None);

    let out = headless();
    let mut show = Editor::new(Project::from_toml(&file).unwrap(), None);
    show.use_room_mixer(Arc::clone(&out));
    let due = 1_800_000_000_u64;
    show.add_memory_pin(&wall, [0.5, 0.5], "Tea", None, Some(due), None)
        .unwrap();
    let mut at = |after_due: f64| {
        let utc = due as f64 + after_due;
        show.tick_rule_clock_at(utc, Some(Zone::fixed(0)), 10.0 + after_due);
    };

    at(-1.0);
    let _ = out.render_block(BLOCK_FRAMES);
    assert_eq!(out.active_channels(), 0, "rang before it was due");
    at(0.0);
    let heard = out.render_block(BLOCK_FRAMES * 8);
    assert!(heard.iter().any(|s| *s != 0), "the pin was not heard");
    assert_eq!(out.active_channels(), 1);
    at(1.0);
    assert_eq!(out.active_channels(), 1, "rang a second time");
    assert!(falls_silent(&out));
}
