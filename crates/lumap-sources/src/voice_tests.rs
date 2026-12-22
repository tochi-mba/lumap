#![allow(clippy::unwrap_used)]

use super::*;
use crate::audio::player::FakeOut;
use lumap_core::room_sound::NEAREST_HZ;
use std::sync::{Arc, Mutex};

#[test]
fn companion_voice_tracks_position_from_first_syllable_and_moves_mid_sentence() {
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("line.wav");
    write_test_wav(&wav, 16_000, &vec![4000; 16_000]).unwrap();
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    let speaker = FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log));

    let out = Arc::new(FakeOut::default());
    let mut player = VoicePlayer::new(Box::new(speaker), out.clone(), dir.path().to_path_buf());

    // Put companion on the far left wall before speaking starts -> syllable 1 already placed left.
    let (left_place, left_lp) = companion_voice_place(0.08, 0.0, false, true);
    assert!(left_place.round < -15.0);
    assert!((left_place.spread - SPEECH_SPREAD).abs() < 1e-6);
    assert!(left_lp >= SPEECH_MIN_LOWPASS_HZ);

    player.set_place(left_place, left_lp);
    player.say("Hello from the left wall");
    let _ = player.tick();
    assert_eq!(out.started().len(), 1);
    let initial_places = out.places();
    assert_eq!(initial_places.len(), 1);
    assert!((initial_places[0].round - left_place.round).abs() < 1e-6);

    // Glide companion to the right wall mid-sentence -> updates active voice without restarting playback.
    let (right_place, right_lp) = companion_voice_place(0.92, 0.4, false, true);
    assert!(right_place.round > 15.0);
    player.set_place(right_place, right_lp);
    assert_eq!(
        out.started().len(),
        1,
        "moving mid-utterance must not restart speech"
    );
    let updated_places = out.places();
    assert_eq!(updated_places.len(), 2);
    assert!((updated_places[1].round - right_place.round).abs() < 1e-6);
}

#[test]
fn hidden_or_disabled_spatial_voice_centers_cleanly_and_floors_lowpass() {
    let (hidden_place, hidden_lp) = companion_voice_place(0.05, 0.9, true, true);
    assert!((hidden_place.round).abs() < 1e-6);
    assert!((hidden_lp - NEAREST_HZ).abs() < 1e-6);

    let (off_place, off_lp) = companion_voice_place(0.95, 0.9, false, false);
    assert!((off_place.round).abs() < 1e-6);
    assert!((off_lp - NEAREST_HZ).abs() < 1e-6);

    let (_far_place, far_lp) = companion_voice_place(0.5, 1.0, false, true);
    assert!(far_lp >= SPEECH_MIN_LOWPASS_HZ);
}

#[test]
fn empty_say_stops_playback_and_windows_cancel_cleans_up_wav() {
    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    let out = Arc::new(FakeOut::new(0.0));
    let mut player = VoicePlayer::new(
        Box::new(FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log))),
        out.clone(),
        dir.path().to_path_buf(),
    );
    player.say("Hello there.");
    assert!(player.tick().speaking);
    player.say("   ");
    assert!(!player.is_speaking());
    assert_eq!(out.stopped(), 1);
    assert_eq!(log.lock().unwrap().stops, 1);

    let wav = dir.path().join("voice-99.wav");
    write_test_wav(&wav, 16_000, &vec![1000; 800]).unwrap();
    let pending = Arc::new(Mutex::new(std::collections::HashMap::new()));
    pending.lock().unwrap().insert(
        99,
        windows::PendingWav {
            path: wav.clone(),
            cancelled: true,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    windows::settle(99, Ok("99\n".into()), &pending, &tx);
    assert!(!wav.exists(), "cancelled wav must be removed");
    assert!(rx.try_recv().is_err(), "cancelled id must not emit error");
}

#[test]
fn companion_speech_plays_through_the_mixer_decoded_in_process() {
    // The decoder `VoicePlayer::system` gives its mixer: no `ffmpeg`, so no child to wait for.
    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    let mixer = Arc::new(MixedAudioOut::headless(Arc::new(decode_wav_file)));
    let mut player = VoicePlayer::new(
        Box::new(FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log))),
        mixer.clone(),
        dir.path().to_path_buf(),
    );
    player.say("Hello from the wall.");
    let tick = player.tick();
    assert!(tick.speaking);
    assert_eq!(
        player.status_warning(),
        None,
        "the fake speaker's WAV decodes"
    );
    assert!(player.ducking(), "songs duck under the voice as before");
    assert_eq!(mixer.active_channels(), 1);
    let heard = mixer.render_block(4_800);
    assert!(
        heard.iter().any(|&s| s.unsigned_abs() > 1_000),
        "the voice is heard"
    );
    player.say("");
    assert!(!player.is_speaking(), "hush still stops it at once");
}

#[test]
fn a_pcm_wav_decodes_to_48k_stereo_and_anything_else_is_refused_without_ffmpeg() {
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("line.wav");
    write_test_wav(&wav, 16_000, &vec![4_000; 1_600]).unwrap();
    let clip = decode_wav_file(&wav).unwrap();
    assert_eq!(clip.frames(), 4_800, "0.1 s at 16 kHz is 0.1 s at 48 kHz");
    let want = 4_000.0 / 32_768.0;
    assert!(clip.samples.iter().all(|&s| (s - want).abs() < 1e-4));

    let not_wav = dir.path().join("line.mp3");
    std::fs::write(
        &not_wav,
        b"ID3\x04\0\0\0\0\0\0 not a wave at all, padded out",
    )
    .unwrap();
    assert!(decode_wav_file(&not_wav).is_err());
    assert!(decode_wav_file(&dir.path().join("missing.wav")).is_err());
}

#[test]
fn keeping_only_alerts_cuts_any_other_line_and_a_joined_piece_is_no_alert() {
    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    let out = Arc::new(FakeOut::new(0.0));
    let mut player = VoicePlayer::new(
        Box::new(FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log))),
        out.clone(),
        dir.path().to_path_buf(),
    );
    let line = |text: &str, stream, alert| SpokenLine {
        text: text.into(),
        stream,
        alert,
    };
    // Still being made: cut before it ever sounds.
    player.say("Never heard.");
    player.keep_only_alerts();
    assert!(!player.is_speaking());
    assert!(!player.tick().speaking);
    assert!(out.started().is_empty());

    player.give(line("Smoke in the kitchen.", false, true));
    player.keep_only_alerts();
    assert!(player.tick().speaking);
    assert_eq!(out.started().len(), 1);
    player.give(line("Go outside", true, true));
    player.give(line("and here is a chat.", true, false));
    player.keep_only_alerts();
    out.set_now(0.6);
    assert!(!player.tick().speaking, "the joined line was dropped");
    assert_eq!(out.started().len(), 1);
}
