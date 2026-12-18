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
    let pending = Arc::new(Mutex::new(HashMap::new()));
    pending.lock().unwrap().insert(
        99,
        PendingWav {
            path: wav.clone(),
            cancelled: true,
        },
    );
    let (tx, rx) = channel();
    read_windows_stdout(std::io::Cursor::new(b"99\n"), &pending, &tx);
    assert!(!wav.exists(), "cancelled wav must be removed");
    assert!(rx.try_recv().is_err(), "cancelled id must not emit error");
}
