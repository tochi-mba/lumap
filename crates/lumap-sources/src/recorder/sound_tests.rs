//! The recorder with music: the film is written by its real thread, the music is laid under it
//! by fake encoders, and the recording is not over until that is done.

#![allow(clippy::unwrap_used)]

use super::tests::{by_hand, eventually, plan, room, Cam, ROOMY};
use super::*;
use crate::jukebox::Heard;
use crate::record::{FakeEncoders, FAKE_SOUND, HALTED};
use lumap_core::soundtrack::Segment;
use std::path::Path;
use std::sync::atomic::AtomicU64;

/// One long song that has been playing for a quarter of an hour of a clock that reads 5000.
pub(super) fn music() -> Music {
    let song = Segment {
        track: 0,
        start: 0.0,
        end: 3600.0,
        fade_in: 0.0,
        fade_out: 0.0,
    };
    Music {
        heard: vec![Heard {
            origin: 4100.0,
            from: 0.0,
            until: 5000.0,
            songs: vec![("songs/long.flac".into(), song)],
        }],
        clock: 5000.0,
        lag: Duration::from_millis(400),
        lags: Vec::new(),
    }
}

/// A recorder that has filmed a few pictures into `dir` and was told to stop.
fn filmed(dir: &Path, fake: &FakeEncoders, camera: &str) -> Recorder {
    filmed_by(Recorder::new(Arc::new(fake.clone())), dir, fake, camera)
}

/// [`filmed`] by `rec`, a recorder made with `fake`.
pub(super) fn filmed_by(
    mut rec: Recorder,
    dir: &Path,
    fake: &FakeEncoders,
    camera: &str,
) -> Recorder {
    let free = Arc::new(AtomicU64::new(ROOMY));
    let cam = Cam::new(camera);
    let before = fake.frames();
    assert!(rec.start(plan(&[dir], &free), by_hand()));
    rec.feed(Some(Arc::clone(&cam.stream)));
    cam.show(room(90));
    assert!(eventually(|| fake.frames() >= before + 6));
    assert!(rec.wants_camera() && !rec.sounding());
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    rec
}

/// Polls with `music` until the recording is over.
fn finish(rec: &mut Recorder, music: &Music) -> Outcome {
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll_with(Instant::now(), || music.clone());
        outcome.is_some()
    }));
    outcome.unwrap()
}

#[test]
fn the_music_heard_meanwhile_is_laid_under_the_film_before_the_recording_is_over() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut rec = filmed(
        dir.path(),
        &fake,
        "camera for a film with music (record test)",
    );
    // The film is written; the music is on its way under it, and the recording goes on
    // finishing: the camera is let go, and nothing else may start.
    fake.sound_stalls(true);
    let music = music();
    assert!(eventually(|| {
        assert!(rec.poll_with(Instant::now(), || music.clone()).is_none());
        rec.sounding()
    }));
    let file = dir.path().join("Dream - take 01.mp4");
    assert!(file.is_file() && !std::fs::read(&file).unwrap().ends_with(FAKE_SOUND));
    assert!(rec.active() && !rec.wants_camera());
    assert_eq!(rec.phase(), Phase::Finishing);
    let view = rec.view();
    assert!(view.sounding && view.active());
    assert_eq!(view.pill().as_deref(), Some("REC adding the music"));
    assert!(!rec.start(
        plan(&[dir.path()], &Arc::new(AtomicU64::new(ROOMY))),
        by_hand()
    ));
    assert!(rec.poll(Instant::now()).is_none(), "still at it");
    // Done: the film under the same name has the sound, and the recording says so.
    fake.sound_stalls(false);
    let outcome = finish(&mut rec, &Music::default());
    assert_eq!(outcome.sound, Sound::Added);
    assert_eq!(outcome.files, vec![file.clone()]);
    assert!(outcome.summary().ends_with("The show's music is in it."));
    assert!(std::fs::read(&file).unwrap().ends_with(FAKE_SOUND));
    // Beside it only its beat map: the music's timeline in the film, for a beat cut. The film
    // began a quarter of an hour into the music, less the camera's lag.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    let map = beats::BeatMap::read(&file).unwrap();
    assert!(map.sound);
    assert_eq!(map.spans.len(), 1);
    assert!(map.spans[0].film.abs() < 1e-9);
    assert!(map.spans[0].music > 880.0 && map.spans[0].music < 900.0);
    assert_eq!(map.clips.len(), 1);
    assert_eq!((rec.phase(), rec.sounding()), (Phase::Off, false));
    assert_eq!(rec.last().map(|l| &l.sound), Some(&Sound::Added));
    // What was laid under it: the song from where it was when the film began (a quarter of
    // an hour in, less the camera's lag), for as long as the film is.
    let sounded = fake.sounded();
    assert_eq!(sounded.len(), 1);
    assert_eq!(sounded[0].film, file);
    assert!((sounded[0].seconds - outcome.seconds).abs() < 1e-9);
    let clips = &sounded[0].clips;
    assert_eq!(clips.len(), 1);
    assert_eq!(clips[0].file, Path::new("songs/long.flac"));
    assert!(clips[0].at.abs() < 1e-9, "{clips:?}");
    assert!((clips[0].to - clips[0].from - outcome.seconds).abs() < 1e-6);
    assert!(
        clips[0].from > 880.0 && clips[0].from < 900.0,
        "{}",
        clips[0].from
    );
}

#[test]
fn a_recording_made_with_no_music_stays_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut rec = filmed(dir.path(), &fake, "camera for a silent film (record test)");
    let outcome = finish(&mut rec, &Music::default());
    assert_eq!(outcome.sound, Sound::None);
    assert!(fake.sounded().is_empty(), "no extra work");
    let file = dir.path().join("Dream - take 01.mp4");
    assert!(!std::fs::read(&file).unwrap().ends_with(FAKE_SOUND));
    assert!(!outcome.summary().contains("music"));
    // Music that was over long before the film began is none either.
    let mut rec = filmed(dir.path(), &fake, "camera for old music (record test)");
    let mut over = music();
    over.heard[0].until = 4200.0;
    assert_eq!(finish(&mut rec, &over).sound, Sound::None);
    assert!(fake.sounded().is_empty());
}

#[test]
fn when_the_music_cannot_be_added_the_silent_film_is_kept_and_the_reason_said() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    fake.sound_fails(true);
    let mut rec = filmed(dir.path(), &fake, "camera for a full disk (record test)");
    let outcome = finish(&mut rec, &music());
    assert_eq!(outcome.sound, Sound::Failed("the disk is full".into()));
    assert_eq!(outcome.problem, None, "the film itself is whole");
    let file = dir.path().join("Dream - take 01.mp4");
    assert_eq!(outcome.files, vec![file.clone()]);
    assert!(file.is_file() && !std::fs::read(&file).unwrap().ends_with(FAKE_SOUND));
    // Its beat map says the film is silent, so a beat cut lays the songs under itself.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    let map = beats::BeatMap::read(&file).unwrap();
    assert!(!map.sound && !map.clips.is_empty());
    assert!(outcome
        .summary()
        .ends_with("The music could not be added (the disk is full), so the video is silent."));
}

#[test]
fn closing_gives_the_music_up_and_keeps_the_silent_film() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut rec = filmed(
        dir.path(),
        &fake,
        "camera for a close with music (record test)",
    );
    rec.give_up_sound();
    fake.sound_stalls(true);
    let music = music();
    assert!(eventually(|| {
        assert!(rec.poll_with(Instant::now(), || music.clone()).is_none());
        rec.sounding()
    }));
    assert!(eventually(|| fake.sounded().len() == 1));
    std::thread::sleep(Duration::from_millis(20));
    assert!(rec.poll(Instant::now()).is_none(), "it does not come back");
    // lumap has waited long enough.
    rec.give_up_sound();
    let outcome = finish(&mut rec, &Music::default());
    assert_eq!(outcome.sound, Sound::Failed(HALTED.into()));
    let file = dir.path().join("Dream - take 01.mp4");
    assert!(file.is_file() && !std::fs::read(&file).unwrap().ends_with(FAKE_SOUND));
    // Dropping the recorder gives it up as well: the thread ends.
    let mut rec = filmed(
        dir.path(),
        &fake,
        "camera for a drop with music (record test)",
    );
    assert!(eventually(|| {
        assert!(rec.poll_with(Instant::now(), || music.clone()).is_none());
        rec.sounding()
    }));
    assert!(eventually(|| fake.sounded().len() == 2));
    drop(rec);
    fake.sound_stalls(false);
    assert!(dir.path().join("Dream - take 02.mp4").is_file());
}
