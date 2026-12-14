//! A show's songs through the mixer, headless: where a song starts and stops, how it fades,
//! holding and moving it while it plays, how late it is heard, its level and the meter.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::feed::{Fed, PcmFeed};
use super::mixer::{MixedAudioOut, MixerEngine, PcmClip, CHANNELS};
use super::player::{AudioOut, Play};
use std::path::Path;
use std::sync::Arc;

/// A clip of `frames` frames, every one `(left, right)`.
fn steady(frames: usize, left: f32, right: f32) -> PcmClip {
    let mut samples = Vec::with_capacity(frames * CHANNELS);
    for _ in 0..frames {
        samples.extend([left, right]);
    }
    PcmClip {
        samples: Arc::new(samples),
    }
}

/// A mixer that plays songs, every file being `clip`.
fn songs(clip: PcmClip) -> MixedAudioOut {
    MixedAudioOut::headless_songs(Arc::new(move |_| Ok(clip.clone())))
}

fn play(from: f64, end: f64, fade_in: f64, fade_out: f64) -> Play {
    Play {
        from,
        end,
        fade_in,
        fade_out,
        looping: false,
        volume: 1.0,
    }
}

/// The left samples of interleaved stereo.
fn left(block: &[i16]) -> Vec<i16> {
    block.chunks_exact(CHANNELS).map(|c| c[0]).collect()
}

/// The biggest step from one sample to the next: a click is a big one.
fn biggest_step(samples: &[i16]) -> i32 {
    samples
        .windows(2)
        .map(|w| (i32::from(w[1]) - i32::from(w[0])).abs())
        .max()
        .unwrap_or(0)
}

#[test]
fn a_song_starts_where_it_is_asked_fades_by_its_place_and_stops_at_its_end() {
    // A second of sound at half scale, played from 0.25 s to 0.9 s: fading in over the file's
    // first half second (so it starts half way up) and out over its last 0.2 s.
    let out = songs(steady(48_000, 0.5, 0.5));
    let mut voice = out
        .start(Path::new("song.flac"), &play(0.25, 0.9, 0.5, 0.2))
        .unwrap();
    assert!(out.live());
    assert_eq!(voice.position(), None, "nothing of it is heard yet");
    assert!(!voice.finished());
    let a = left(&out.render_block(12_000));
    assert_eq!(a[0], 8192, "half scale, half way up the fade in");
    assert!(a[11_999] >= 16_382 && a[11_999] > a[6000] && a[6000] > a[0]);
    assert_eq!(voice.position(), Some(0.5));
    // Between the fades it plays as it is.
    let b = left(&out.render_block(4800));
    assert!(b.iter().all(|s| *s == 16_384), "{:?}", &b[..4]);
    assert_eq!(voice.position(), Some(0.6));
    // It fades out to its end and is gone; what is asked for past the end is silence.
    let c = left(&out.render_block(20_000));
    assert_eq!(c[4800], 16_384, "0.7 s: the fade out begins");
    assert!(c[4801] < 16_384);
    assert!((0..=2).contains(&c[14_399]), "{}", c[14_399]);
    assert!(c[14_400..].iter().all(|s| *s == 0));
    assert!(biggest_step(&c[..14_400]) < 20, "it ends without a click");
    assert!(voice.finished());
    assert_eq!(voice.position(), None);
    assert_eq!(out.active_channels(), 0);
}

#[test]
fn a_song_is_held_let_go_and_moved_while_it_plays_without_a_click() {
    let out = songs(steady(96_000, 0.5, 0.5));
    let mut voice = out
        .start(Path::new("song.flac"), &play(0.0, f64::INFINITY, 0.0, 0.0))
        .unwrap();
    let _ = out.render_block(4800);
    assert_eq!(voice.position(), Some(0.1));
    // Held: it comes to rest over 20 ms and then stays exactly where it is.
    assert!(voice.set_paused(true));
    let down = left(&out.render_block(960));
    assert_eq!(down[0], 16_384);
    assert!(down[959] <= 20, "{}", down[959]);
    assert!(biggest_step(&down) < 100);
    assert_eq!(voice.position(), Some(0.12));
    assert!(out.render_block(4800).iter().all(|s| *s == 0));
    assert_eq!(
        voice.position(),
        Some(0.12),
        "no frame is skipped while held"
    );
    assert!(!voice.finished());
    // Let go: it comes back as gently, from the same place.
    assert!(voice.set_paused(false));
    let up = left(&out.render_block(960));
    assert_eq!(up[0], 0);
    assert!(up[959] > 16_000);
    assert!(biggest_step(&up) < 100);
    assert_eq!(voice.position(), Some(0.14));
    // Moved: it plays on from the new place, coming up from nothing.
    assert!(voice.seek(1.0));
    assert_eq!(voice.position(), None, "the new place is not heard yet");
    let moved = left(&out.render_block(480));
    assert_eq!(moved[0], 0);
    assert_eq!(voice.position(), Some(1.01));
    // Moved while held: it waits at the new place.
    assert!(voice.set_paused(true));
    let _ = out.render_block(960);
    assert!(voice.seek(0.5));
    assert!(out.render_block(480).iter().all(|s| *s == 0));
    assert_eq!(voice.position(), None);
    assert!(voice.set_paused(false));
    let _ = out.render_block(480);
    assert_eq!(voice.position(), Some(0.51));
    // A place before the file's beginning is its beginning.
    assert!(voice.seek(-3.0));
    let _ = out.render_block(480);
    assert_eq!(voice.position(), Some(0.01));
}

#[test]
fn a_song_is_where_it_is_heard_and_the_meter_and_the_level_follow_it() {
    // Louder on the left than on the right.
    let out = songs(steady(144_000, 0.5, -0.25));
    assert_eq!(out.levels(), Some([0.0, 0.0]));
    // The sink plays a tenth of a second late.
    out.set_latency(0.1);
    let mut voice = out
        .start(Path::new("song.flac"), &play(2.0, f64::INFINITY, 0.0, 0.0))
        .unwrap();
    let _ = out.render_block(2400);
    assert_eq!(voice.position(), None, "mixed, and not out of the sink yet");
    let _ = out.render_block(2400);
    assert_eq!(voice.position(), Some(2.0), "its first frame is heard now");
    let _ = out.render_block(4800);
    assert_eq!(voice.position(), Some(2.1));
    assert_eq!(out.levels(), Some([0.5, 0.25]));
    // The level changes while it plays, over a moment, and the meter shows it.
    assert!(voice.set_volume(0.5));
    let _ = out.render_block(4800);
    let _ = out.render_block(480);
    assert_eq!(out.levels(), Some([0.25, 0.125]));
    assert_eq!(voice.position(), Some(2.21), "and it never stopped");
    // A ramp to nothing: the mute of a blackout.
    assert!(voice.set_volume_over(0.0, 0.05));
    let ramp = left(&out.render_block(2400));
    assert!(ramp[0] > 8000 && ramp[2399] <= 4, "{}", ramp[2399]);
    assert!(biggest_step(&ramp) < 20);
    let _ = out.render_block(480);
    let _ = out.render_block(480);
    assert_eq!(out.levels(), Some([0.0, 0.0]));
    assert!(!voice.finished(), "muted, it plays on");
    let mut mix = MixerEngine::default();
    mix.set_latency(4800);
    assert_eq!(mix.latency(), 0.1);
}

/// A feed that never has a frame and never ends: a decoder that hangs.
struct Starved;
impl PcmFeed for Starved {
    fn read(&mut self, _: &mut [f32]) -> Fed {
        Fed {
            frames: 0,
            ended: false,
        }
    }
}

#[test]
fn songs_that_cannot_play_end_and_voices_let_go_of_leave_the_mix() {
    // A file that cannot be opened does not start.
    let broken = MixedAudioOut::headless_songs(Arc::new(|_| Err("cannot decode".to_string())));
    let why = broken
        .start(Path::new("notes.txt"), &play(0.0, 60.0, 0.0, 0.0))
        .err();
    assert_eq!(why.as_deref(), Some("cannot decode"));
    // A file shorter than it was said to be is over where it ends.
    let out = songs(steady(4800, 0.5, 0.5));
    let mut short = out
        .start(Path::new("short.flac"), &play(0.0, 60.0, 0.0, 0.0))
        .unwrap();
    let _ = out.render_block(9600);
    assert!(short.finished());
    assert_eq!(out.active_channels(), 0);
    // A held song that is let go of leaves at once: there is nothing to fade.
    let out = songs(steady(48_000, 0.5, 0.5));
    let mut held = out
        .start(Path::new("song.flac"), &play(0.0, 60.0, 0.0, 0.0))
        .unwrap();
    let _ = out.render_block(480);
    assert!(held.set_paused(true));
    let _ = out.render_block(960);
    drop(held);
    assert_eq!(out.active_channels(), 1);
    let _ = out.render_block(480);
    assert_eq!(out.active_channels(), 0);
    // So does one whose decoder never delivered.
    let mut mix = MixerEngine::default();
    let id = mix.add_song(Box::new(Starved), &play(0.0, 60.0, 0.0, 0.0));
    let mut block = Vec::new();
    mix.render_frames(480, &mut block);
    assert_eq!(mix.active_count(), 1, "it may yet deliver");
    assert_eq!(mix.position(id), None);
    mix.fade_out(id, 0.04);
    mix.render_frames(480, &mut block);
    assert_eq!(mix.active_count(), 0);
    assert!(!mix.set_paused(id, true), "it is gone");
    assert!(!mix.move_song(id, Box::new(Starved), 1.0));
    // A loop is a clip even on a mixer that plays songs, and a clip is neither held nor moved.
    let out = songs(steady(4800, 0.5, 0.5));
    let mut looped = out
        .start(
            Path::new("rain.wav"),
            &Play {
                looping: true,
                ..play(0.0, f64::INFINITY, 0.0, 0.0)
            },
        )
        .unwrap();
    assert_eq!(looped.position(), Some(0.0));
    assert!(!looped.set_paused(true) && !looped.seek(1.0));
    let _ = out.render_block(9600);
    assert!(!looped.finished(), "it goes round");
    // And a mixer that does not play songs decodes what is not a loop whole, as it always did.
    let plain = MixedAudioOut::headless(Arc::new(|_| Ok(steady(4800, 0.5, 0.5))));
    let mut clip = plain
        .start(Path::new("ding.wav"), &play(0.0, 0.1, 0.0, 0.0))
        .unwrap();
    assert_eq!(clip.position(), Some(0.0));
    assert!(!clip.seek(0.05));
    let _ = plain.render_block(9600);
    assert!(clip.finished());
}
