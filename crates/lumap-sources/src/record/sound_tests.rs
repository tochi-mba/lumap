//! Sound under a film: the stand-in, and the real ffmpeg where there is one.

#![allow(clippy::unwrap_used, clippy::print_stderr)]

use super::*;

fn clip(file: &Path, at: f64, from: f64, to: f64) -> Clip {
    Clip {
        file: file.to_path_buf(),
        at,
        from,
        to,
        fade_in: 0.0,
        fade_out: 0.0,
        end: to,
    }
}

#[test]
fn fake_sound_is_the_film_and_a_mark_and_fails_or_stalls_on_request() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let film = dir.path().join("a.mp4");
    let out = dir.path().join("a.sound.tmp");
    std::fs::write(&film, b"film").unwrap();
    let clips = vec![clip(Path::new("one.flac"), 1.0, 0.0, 2.0)];
    fake.sound(&film, &clips, 5.0, &out, &Halt::default())
        .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), b"film+sound");
    assert_eq!(std::fs::read(&film).unwrap(), b"film", "the film is left");
    assert_eq!(
        fake.sounded(),
        vec![Sounded {
            film: film.clone(),
            clips: clips.clone(),
            seconds: 5.0,
            out: out.clone(),
        }]
    );
    // A full disk, in plain words.
    fake.sound_fails(true);
    let why = fake
        .sound(&film, &clips, 5.0, &out, &Halt::default())
        .unwrap_err();
    assert_eq!(why, "the disk is full");
    fake.sound_fails(false);
    // A film that is not there.
    let gone = dir.path().join("gone.mp4");
    assert!(fake
        .sound(&gone, &clips, 5.0, &out, &Halt::default())
        .is_err());
    // A run that does not come back is given up from another thread.
    fake.sound_stalls(true);
    let halt = Halt::default();
    let (theirs, encoders) = (halt.clone(), fake.clone());
    let run = std::thread::spawn(move || encoders.sound(&film, &clips, 5.0, &out, &theirs));
    std::thread::sleep(Duration::from_millis(20));
    assert!(!run.is_finished());
    halt.raise();
    assert_eq!(run.join().unwrap().unwrap_err(), HALTED);
    assert_eq!(fake.sounded().len(), 4);
}

/// Writes `seconds` of a `hz` tone at half level: 16-bit mono at 48 kHz.
fn tone(path: &Path, hz: f64, seconds: f64) {
    let rate = 48_000u32;
    let count = (seconds * f64::from(rate)) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + count * 2).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(count * 2).to_le_bytes());
    for n in 0..count {
        let t = f64::from(n) / f64::from(rate);
        let v = (t * hz * std::f64::consts::TAU).sin() * 0.5 * f64::from(i16::MAX);
        bytes.extend_from_slice(&(v as i16).to_le_bytes());
    }
    std::fs::write(path, bytes).unwrap();
}

/// How loud `samples` (at `rate`) are between two seconds, and how often they cross zero in a
/// second there (twice a tone's pitch).
fn heard(samples: &[f32], rate: u32, from: f64, to: f64) -> (f64, f64) {
    let at = |s: f64| ((s * f64::from(rate)) as usize).min(samples.len());
    let part = &samples[at(from)..at(to)];
    let power: f64 = part.iter().map(|v| f64::from(*v).powi(2)).sum();
    let crossings = part
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count();
    (
        (power / part.len().max(1) as f64).sqrt(),
        crossings as f64 / (to - from),
    )
}

#[test]
fn real_ffmpeg_lays_the_music_where_it_was_heard_and_copies_the_pictures() {
    use crate::video::probe;
    let tools = Tools::from_env();
    if !tools.available() {
        assert!(
            std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
            "LUMAP_REQUIRE_FFMPEG set but ffmpeg is missing"
        );
        eprintln!("skipping: ffmpeg not available");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let ffmpeg = Ffmpeg::new(tools.clone());
    // Four seconds of film, silent.
    let part = dir.path().join(format!("take{PART_SUFFIX}"));
    let mut sink = ffmpeg.start((320, 240), "a test", &part).unwrap();
    let frame = Frame::solid(320, 240, [40, 90, 200, 255]);
    for _ in 0..FPS * 4 {
        sink.write(&frame).unwrap();
    }
    sink.finish(Duration::from_secs(30)).unwrap();
    let film = dir.path().join("take.mp4");
    ffmpeg.tidy(&part, &film).unwrap();
    let silent = std::fs::read(&film).unwrap();
    // A low song heard from the film's first second to its third, joined half a second in and
    // fading out over its last second, while a high one fades in from the second second and
    // plays on to three and a half.
    let (low, high) = (dir.path().join("low.wav"), dir.path().join("high.wav"));
    tone(&low, 440.0, 3.0);
    tone(&high, 1000.0, 3.0);
    let clips = [
        Clip {
            fade_out: 1.0,
            ..clip(&low, 1.0, 0.5, 2.5)
        },
        Clip {
            fade_in: 1.0,
            end: 3.0,
            ..clip(&high, 2.0, 0.0, 1.5)
        },
    ];
    let out = dir.path().join("take.sound.tmp");
    ffmpeg
        .sound(&film, &clips, 4.0, &out, &Halt::default())
        .unwrap();
    assert_eq!(std::fs::read(&film).unwrap(), silent, "the film is left");
    // The pictures are what they were.
    let (was, is) = (probe(&tools, &film).unwrap(), probe(&tools, &out).unwrap());
    assert_eq!((is.width, is.height), (was.width, was.height));
    assert!((is.fps - f64::from(FPS)).abs() < 0.01, "{}", is.fps);
    assert!(
        is.duration.is_some_and(|d| (d - 4.0).abs() < 0.25),
        "{is:?}"
    );
    // The sound is as long as the film: silence, the low song, both, the high song, silence.
    let rate = 8000;
    let samples = crate::audio::decode(&tools, &out, rate).unwrap();
    let seconds = samples.len() as f64 / f64::from(rate);
    assert!((seconds - 4.0).abs() < 0.15, "{seconds} s of sound");
    let (level, _) = heard(&samples, rate, 0.1, 0.9);
    assert!(level < 0.01, "sound before the music: {level}");
    let (level, pitch) = heard(&samples, rate, 1.1, 1.9);
    assert!(level > 0.25, "the low song is missing: {level}");
    assert!((pitch - 880.0).abs() < 40.0, "{pitch} crossings a second");
    let (level, pitch) = heard(&samples, rate, 3.05, 3.45);
    assert!(level > 0.25, "the high song is missing: {level}");
    assert!((pitch - 2000.0).abs() < 80.0, "{pitch} crossings a second");
    let (level, _) = heard(&samples, rate, 3.6, 3.95);
    assert!(level < 0.01, "sound after the music: {level}");
    // The low song fades: quieter towards three seconds than at one.
    let (early, _) = heard(&samples, rate, 2.0, 2.2);
    let (late, _) = heard(&samples, rate, 2.8, 2.95);
    assert!(late < early, "no crossfade: {early} then {late}");
    // A song that has gone: said, the film kept, nothing left behind.
    let none = dir.path().join("none.tmp");
    let gone = [clip(&dir.path().join("gone.wav"), 0.0, 0.0, 1.0)];
    assert!(ffmpeg
        .sound(&film, &gone, 4.0, &none, &Halt::default())
        .is_err());
    assert!(!none.exists() && std::fs::read(&film).unwrap() == silent);
    // Given up (lumap is closing): the same.
    let halt = Halt::default();
    halt.raise();
    let why = ffmpeg.sound(&film, &clips, 4.0, &none, &halt).unwrap_err();
    assert_eq!(why, HALTED);
    assert!(!none.exists());
    // Nothing to be heard is no run.
    assert!(ffmpeg
        .sound(&film, &[], 4.0, &none, &Halt::default())
        .is_err());
}
