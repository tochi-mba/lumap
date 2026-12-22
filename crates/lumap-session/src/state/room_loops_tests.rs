//! The wall loops follow the show and the room every frame: going live, the show's end, undo,
//! redo, a show taken in by the playlist, a surface moved and a custom sound decoded are heard
//! without an edit of the loops.
#![allow(clippy::unwrap_used)]

use super::super::soundboard::{write_soundboard_loops, WallSoundLoop};
use super::*;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{demo_project, Piece};
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::audio::mixer::ClipDecoder;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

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

/// The last of ten blocks `out` plays (a level or place change has ramped by then).
fn settled_block(out: &MixedAudioOut) -> Vec<i16> {
    let mut last = Vec::new();
    for _ in 0..10 {
        last = out.render_block(BLOCK_FRAMES);
    }
    last
}

/// A loop sound of its own: a steady level, nothing like the rain's noise.
fn steady_clip() -> PcmClip {
    PcmClip::from_stereo(vec![0.4; 4800 * 2])
}

/// A decoder that counts its calls and cannot finish until the test sends on the returned
/// sender (or 20 s pass, when it fails).
fn held_decoder(calls: &Arc<AtomicUsize>) -> (ClipDecoder, Sender<()>) {
    let (release, wait) = channel::<()>();
    let wait = Mutex::new(wait);
    let calls = Arc::clone(calls);
    let decoder: ClipDecoder = Arc::new(move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        wait.lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(20))
            .map_err(|e| e.to_string())?;
        Ok(steady_clip())
    });
    (decoder, release)
}

/// A show whose piece offers the loops the sound file `file` (not a WAV), its custom sounds
/// decoded by `decoder`; and the sound's clip id.
fn show_offering(out: &Arc<MixedAudioOut>, file: &str, decoder: ClipDecoder) -> (Editor, String) {
    let mut show = show_on(out);
    show.use_loop_decoder(decoder);
    let surface = show.project.surfaces[0].id.clone();
    let source = show.project.sources[0].id.clone();
    let mut piece = Piece::new("birds", &surface, &source);
    piece.sound = Some(PieceSound::new(file));
    // Hidden, so the piece makes no sound of its own: only the wall loops are heard.
    piece.visible = false;
    show.project.ambient.put(piece);
    (show, format!("custom:{file}"))
}

/// Runs frames until `look` is true (a decode lands on its own thread, in its own time).
fn frames_until(show: &mut Editor, what: &str, mut look: impl FnMut(&Editor) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut now = 10.0;
    while !look(show) {
        assert!(Instant::now() < deadline, "{what} never happened");
        now += 0.05;
        show.tick_ambient(now);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_custom_loop_in_any_format_plays_its_own_sound_once_decoded_and_nothing_before() {
    let out = headless();
    let calls = Arc::new(AtomicUsize::new(0));
    let (decoder, release) = held_decoder(&calls);
    let (mut show, clip) = show_offering(&out, "sounds/birds.ogg", decoder);
    let wall = show.project.surfaces[0].id.clone();
    show.place_soundboard_loop(&clip, &wall, [0.3, 0.5], 0.2)
        .unwrap();
    show.place_soundboard_loop(&clip, &wall, [0.7, 0.5], 0.2)
        .unwrap();
    show.tick_ambient(0.5);
    assert_eq!(
        show.active_soundboard_voice_count(),
        0,
        "a loop played before its sound was decoded"
    );
    assert_eq!(loudness(&out), 0, "something (rain?) played in its place");

    release.send(()).unwrap();
    frames_until(&mut show, "the decoded loops starting", |s| {
        s.active_soundboard_voice_count() == 2
    });
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "the file both loops play is decoded once"
    );
    // Its own steady sound, not the rain's noise.
    let block = settled_block(&out);
    let loudest = block.iter().map(|s| i32::from(*s).abs()).max().unwrap_or(0);
    assert!(loudest > 100, "the decoded loop is heard ({loudest})");
    for ch in 0..2 {
        let side: Vec<i32> = block
            .iter()
            .skip(ch)
            .step_by(2)
            .map(|s| i32::from(*s))
            .collect();
        let (lo, hi) = (side.iter().min().unwrap(), side.iter().max().unwrap());
        assert!(
            hi - lo <= loudest / 50 + 2,
            "channel {ch} is not the loop's own steady sound ({lo}..{hi})"
        );
    }
}

#[test]
fn the_frame_never_waits_for_a_loop_sound_being_decoded() {
    let out = headless();
    let calls = Arc::new(AtomicUsize::new(0));
    let (decoder, release) = held_decoder(&calls);
    let (mut show, clip) = show_offering(&out, "sounds/birds.flac", decoder);
    let wall = show.project.surfaces[0].id.clone();
    let started = Instant::now();
    show.place_soundboard_loop(&clip, &wall, [0.5, 0.5], 0.2)
        .unwrap();
    for i in 0..5 {
        show.tick_ambient(0.5 + f64::from(i) * 0.1);
    }
    // The held decoder gives up only after 20 s: a frame that waited for it took that long.
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "placing the loop or a frame waited for the decoder ({:?})",
        started.elapsed()
    );
    // The decode runs on a thread of its own, which may not have been given a turn yet: wait
    // for it to start (never for long), without running a frame meanwhile.
    let deadline = Instant::now() + Duration::from_secs(10);
    while calls.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1, "the decode started");
    assert_eq!(show.active_soundboard_voice_count(), 0);
    release.send(()).unwrap();
    frames_until(&mut show, "the loop starting", |s| {
        s.active_soundboard_voice_count() == 1
    });
}

#[test]
fn a_loop_removed_while_its_sound_decodes_never_starts() {
    let out = headless();
    let calls = Arc::new(AtomicUsize::new(0));
    let (decoder, release) = held_decoder(&calls);
    let (mut show, clip) = show_offering(&out, "sounds/birds.mp3", decoder);
    let wall = show.project.surfaces[0].id.clone();
    let placed = show
        .place_soundboard_loop(&clip, &wall, [0.5, 0.5], 0.2)
        .unwrap();
    show.tick_ambient(0.5);
    assert!(show.remove_soundboard_loop(&placed.id));
    show.tick_ambient(0.6);

    release.send(()).unwrap();
    frames_until(&mut show, "the decode landing", |s| {
        s.loop_decodes_landed() == 1
    });
    for i in 0..5 {
        show.tick_ambient(1000.0 + f64::from(i) * 0.1);
    }
    assert_eq!(
        show.active_soundboard_voice_count(),
        0,
        "the removed loop started when its sound arrived"
    );
    assert_eq!(loudness(&out), 0, "the removed loop is heard");
}

#[test]
fn a_loop_sound_that_cannot_be_decoded_is_said_once_and_stays_silent() {
    let out = headless();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let decoder: ClipDecoder = Arc::new(move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        Err("not a sound".to_string())
    });
    let (mut show, clip) = show_offering(&out, "sounds/broken.ogg", decoder);
    let wall = show.project.surfaces[0].id.clone();
    let placed = show
        .place_soundboard_loop(&clip, &wall, [0.5, 0.5], 0.2)
        .unwrap();
    frames_until(&mut show, "the failure being said", |s| {
        s.status.contains("broken.ogg")
    });
    assert!(
        show.status.contains("silent"),
        "the status line says the loop is silent: {}",
        show.status
    );
    assert_eq!(show.active_soundboard_voice_count(), 0);
    assert_eq!(
        loudness(&out),
        0,
        "another sound (rain?) played in its place"
    );

    // Said once: frames and a later edit of the loop neither say it again nor try again.
    show.status = "ready".into();
    show.set_soundboard_loop_volume(&placed.id, 0.5, true)
        .unwrap();
    for i in 0..5 {
        show.tick_ambient(1000.0 + f64::from(i) * 0.1);
    }
    assert!(
        !show.status.contains("broken.ogg"),
        "said again: {}",
        show.status
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1, "decoded again");
    assert_eq!(show.active_soundboard_voice_count(), 0);
    assert_eq!(loudness(&out), 0);
}

/// How much of `block` is on the right (odd samples of a stereo mix), 0 to 1.
fn right_share(block: &[i16]) -> f64 {
    let (mut left, mut right) = (0.0, 0.0);
    for pair in block.chunks_exact(2) {
        left += f64::from(pair[0]).abs();
        right += f64::from(pair[1]).abs();
    }
    right / (left + right).max(1.0)
}

fn quad_across(x0: f64, x1: f64) -> WarpKind {
    WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, 0.2),
            Vec2::new(x1, 0.2),
            Vec2::new(x1, 0.8),
            Vec2::new(x0, 0.8),
        ],
    })
}

#[test]
fn moving_a_loops_surface_moves_where_it_is_heard_without_a_loop_edit() {
    let out = headless();
    let mut show = show_on(&out);
    let wall = show.project.surfaces[0].id.clone();
    assert!(show.set_warp(&wall, quad_across(0.02, 0.12)));
    show.place_soundboard_loop("rain", &wall, [0.5, 0.5], 0.0)
        .unwrap();
    show.tick_ambient(0.5);
    let before = right_share(&settled_block(&out));

    // The surface is dragged to the other side; the loop itself is not touched.
    assert!(show.set_warp(&wall, quad_across(0.88, 0.98)));
    show.tick_ambient(1.0);
    let after = right_share(&settled_block(&out));
    assert!(
        after > before + 0.1,
        "the loop is still heard where its surface was ({before:.2} then {after:.2})"
    );
}

#[test]
fn room_sound_that_no_longer_reaches_the_speakers_is_said_once() {
    use lumap_sources::audio::player::{AudioOut, Play};
    use lumap_sources::audio::sink::SOUND_LOST;
    use std::path::Path;

    // A headless mixer has no speakers to lose, so its decoder says the sentence: it comes to
    // whoever asks the mixer for its trouble the same way.
    let decoder: ClipDecoder = Arc::new(|_| Err(SOUND_LOST.to_string()));
    let out = Arc::new(MixedAudioOut::headless(decoder).decoding_aside());
    let mut show = show_on(&out);
    let play = Play {
        from: 0.0,
        end: f64::INFINITY,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: true,
        volume: 1.0,
    };
    let mut voice = out.start(Path::new("sounds/lost.wav"), &play).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !voice.finished() {
        assert!(Instant::now() < deadline, "the decoder never answered");
        std::thread::yield_now();
    }

    show.tick_ambient(0.5);
    let said = format!("Room audio: {SOUND_LOST}");
    assert_eq!(show.problem.as_deref(), Some(said.as_str()));
    show.problem = None;
    show.tick_ambient(1.0);
    assert_eq!(show.problem, None, "said once");
}
