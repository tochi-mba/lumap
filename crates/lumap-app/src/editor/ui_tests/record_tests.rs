//! Recording the show through the real UI: the Show step's card, the key, "record every
//! show", the go-live check's line, and what closing lumap or opening another show does to a
//! recording under way. The encoder is a fake and the folder a temporary one: no test writes
//! video or touches the machine's own folders.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::record::{Phase, Recorder};
use lumap_sources::live_input::camera::FakeCamera;
use lumap_sources::record::FakeEncoders;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The editor on Show with a camera that shows a lit room, a recorder that writes with fake
/// encoders, and a folder of the test's own for the recordings. Running cameras are shared
/// by name across the whole process, so each test names its own.
fn show_step(camera: &str) -> (Harness<'static, LumapApp>, FakeEncoders, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut app = app(Editor::new(demo_project(), None));
    let cameras = Arc::new(FakeCamera::solid(camera, 64, 36, [90, 90, 90, 255]));
    app.camera = listed(CameraHub::new(cameras as Arc<_>));
    app.record = Recorder::new(Arc::new(fake.clone()));
    app.settings.record_shows = false;
    app.settings.record_folder = dir.path().display().to_string();
    app.panels.ffmpeg_ok = true;
    // A camera nobody measured gets two and a half seconds of film after the stop; this one
    // was found not to lag, so the tests wait one.
    app.live.camera_lag = Some(Duration::ZERO);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    workspace(&mut h, "Perform");
    (h, fake, dir)
}

/// Runs frames until the recorder is in `phase`, for up to ten seconds: its writer is a
/// thread of its own on the real clock.
fn until(h: &mut Harness<'static, LumapApp>, phase: Phase) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.state().panels.record.phase != phase {
        assert!(
            Instant::now() < deadline,
            "never {phase:?}: {:?}",
            h.state().panels.record
        );
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
}

#[test]
fn the_show_step_records_through_the_camera_and_says_how_it_went() {
    let (mut h, fake, dir) = show_step("camera for the recording card (ui test)");
    assert!(h
        .query_by_label_contains("Films the wall through the camera")
        .is_some());
    click(&mut h, "Record the show");
    until(&mut h, Phase::Recording);
    assert!(h.state().on_air(), "nothing installs while it records");
    assert!(h.query_by_label("Record the show").is_none());
    let pill = h.state().panels.record.pill().unwrap();
    assert!(pill.starts_with("REC 0:0"), "{pill}");
    // The pill is in the top bar and on the card.
    assert_eq!(h.query_all_by_label_contains("REC 0:0").count(), 2);
    assert_eq!(fake.starts().len(), 1);
    assert!(fake.starts()[0].starts_with(dir.path()));

    click(&mut h, "Stop recording");
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    assert!(h.query_by_label("Finishing the recording").is_some());
    until(&mut h, Phase::Off);
    settle(&mut h);
    let last = h.state().panels.record.last.clone().unwrap();
    assert_eq!(last.problem, None);
    assert_eq!(last.files.len(), 1);
    assert!(last.files[0].is_file() && last.files[0].starts_with(dir.path()));
    assert!(
        last.seconds >= 1.0,
        "the film runs on after the stop: {last:?}"
    );
    // On the card, and in the status that turns into a toast.
    assert!(h.query_all_by_label(&last.summary()).count() >= 1);
    assert!(h.query_by_label("Copy recordings folder").is_some());
    assert!(!h.state().on_air());

    // Opening another show ends the recording of this one.
    click(&mut h, "Record the show");
    until(&mut h, Phase::Recording);
    h.state_mut().perform(Pending::New);
    h.run_steps(1);
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    until(&mut h, Phase::Off);
    assert_eq!(fake.finished(), 2);
}

#[test]
fn the_record_key_starts_at_once_and_stops_a_live_show_only_when_pressed_twice() {
    let (mut h, fake, _dir) = show_step("camera for the record key (ui test)");
    h.key_press(Key::R);
    settle(&mut h);
    until(&mut h, Phase::Recording);
    // In the editor the key stops it too.
    h.key_press(Key::R);
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    until(&mut h, Phase::Off);

    // Live: one press starts, one more only arms, the second within two seconds stops.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    h.key_press(Key::R);
    settle(&mut h);
    until(&mut h, Phase::Recording);
    assert!(h.query_by_label_contains("press R twice to stop").is_some());
    h.key_press(Key::R);
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Recording);
    assert_eq!(h.state().editor.status, "press R again to stop recording");
    // Leaving the show does not end a recording someone started by hand.
    h.state_mut().editor.exit_show_mode();
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Recording);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    h.key_press(Key::R);
    settle(&mut h);
    h.key_press(Key::R);
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    until(&mut h, Phase::Off);
    assert_eq!((fake.starts().len(), fake.finished()), (2, 2));
}

#[test]
fn record_every_show_starts_with_the_show_ends_with_it_and_is_in_the_check() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for every show (ui test)");
    click(&mut h, "Go live");
    assert!(h.query_by_label_contains("record the show").is_none());
    click(&mut h, "Not yet");
    click(&mut h, "Record every show");
    assert!(h.state().settings.record_shows);
    let saved = crate::settings::Settings::load_from(&config_dir().join("settings.toml")).unwrap();
    assert!(saved.record_shows);

    // The check holds the camera open and says when it is ready.
    click(&mut h, "Go live");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !h.state().panels.record.camera_ready {
        assert!(
            Instant::now() < deadline,
            "the camera never showed the room"
        );
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    settle(&mut h);
    assert!(h
        .query_by_label("The camera is ready to record the show")
        .is_some());
    h.state_mut().panels.ffmpeg_ok = false;
    settle(&mut h);
    assert!(h
        .query_by_label("The show will not be recorded: lumap cannot find ffmpeg")
        .is_some());
    h.state_mut().panels.ffmpeg_ok = true;
    h.state_mut().panels.golive = false;

    // Going live starts the recording; leaving the show ends it.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    until(&mut h, Phase::Recording);
    h.state_mut().editor.exit_show_mode();
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    until(&mut h, Phase::Off);
    assert_eq!((fake.starts().len(), fake.finished()), (1, 1));

    // Switched off again in Settings, with the folder the recordings go to.
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    click(&mut h, "Record every show through the camera");
    assert!(!h.state().settings.record_shows);
    assert!(h.query_by_label("Recordings folder").is_some());
    h.state_mut().settings.record_shows = false;
    h.state().settings.save();
}

#[test]
fn closing_lumap_waits_for_the_recording_to_be_finished() {
    let (mut h, fake, _dir) = show_step("camera for a close (ui test)");
    click(&mut h, "Record the show");
    until(&mut h, Phase::Recording);
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.run_steps(1);
    // The close is held, and the recording stops at once: no film after the stop.
    assert!(h.state().live.closing.is_some());
    assert_eq!(
        h.state().editor.status,
        "Finishing the recording, then closing."
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.state().live.closing.is_some() {
        assert!(Instant::now() < deadline, "the close was never let through");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    assert_eq!(h.state().panels.record.phase, Phase::Off);
    assert_eq!(fake.finished(), 1);
}

/// Gives the show one long song and a player that makes no sound of its own.
fn with_music(h: &mut Harness<'static, LumapApp>) {
    use lumap_core::soundtrack::Track;
    use lumap_session::jukebox::Jukebox;
    use lumap_sources::audio::player::FakeOut;
    let editor = &mut h.state_mut().editor;
    editor.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
    editor.project.soundtrack.tracks.push(Track {
        path: "songs/long.flac".into(),
        title: String::new(),
        seconds: 3600.0,
    });
}

#[test]
fn a_recording_of_a_show_with_music_is_saved_with_the_music() {
    let (mut h, fake, dir) = show_step("camera for a film with music (ui test)");
    with_music(&mut h);
    assert!(h
        .query_by_label_contains("The show's music is added when it stops")
        .is_some());
    click(&mut h, "Record the show");
    until(&mut h, Phase::Recording);
    assert_eq!(h.state().record_state()["adding_sound"], false);
    // Ensure the recorder's start timestamp strictly precedes toggle_music even on slow CI runners.
    std::thread::sleep(Duration::from_millis(50));
    h.run_steps(1);
    // The music starts while it records, and plays until after the stop.
    let clock = h.state().editor.sources.time();
    assert!(h.state_mut().editor.toggle_music(clock));
    std::thread::sleep(Duration::from_millis(300));
    h.run_steps(2);
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    settle(&mut h);
    let last = h.state().panels.record.last.clone().unwrap();
    assert_eq!(last.sound, crate::editor::record::Sound::Added, "{last:?}");
    assert!(h.query_all_by_label(&last.summary()).count() >= 1);
    // The file under the recording's name is the one with sound, and only its beat map (where
    // the music is in it, for a beat cut) is beside it.
    let film = std::fs::read(&last.files[0]).unwrap();
    assert!(film.ends_with(lumap_sources::record::FAKE_SOUND));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    let map = crate::editor::record::beats::BeatMap::read(&last.files[0]).unwrap();
    assert!(map.sound && !map.spans.is_empty());
    // What was laid under it: the song from its beginning, starting where the film was when
    // the music started.
    let sounded = fake.sounded();
    assert_eq!(sounded.len(), 1);
    let clip = &sounded[0].clips[0];
    assert!(clip.file.ends_with("long.flac"), "{clip:?}");
    assert!(clip.at > 0.0 && clip.from.abs() < 1e-6, "{clip:?}");
    assert!(clip.at + clip.seconds() <= sounded[0].seconds + 1e-6);
    // The lab's state says so.
    let state = h.state().record_state();
    assert_eq!(state["last"]["sound"], true);
    assert!(state["last"]["sound_problem"].is_null());
    assert_eq!(state["adding_sound"], false);
    assert!(
        h.state().editor.jukebox.heard(clock + 100.0).is_empty(),
        "nothing is noted once the film is written"
    );

    // The next one fails to get its music: the silent video is kept, and the reason is said.
    fake.sound_fails(true);
    click(&mut h, "Record the show");
    until(&mut h, Phase::Recording);
    std::thread::sleep(Duration::from_millis(100));
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    let state = h.state().record_state();
    assert_eq!(state["last"]["sound"], false);
    assert_eq!(state["last"]["sound_problem"], "the disk is full");
    assert!(h
        .state()
        .editor
        .status
        .ends_with("The music could not be added (the disk is full), so the video is silent."));
    let last = h.state().panels.record.last.clone().unwrap();
    assert!(!std::fs::read(&last.files[0])
        .unwrap()
        .ends_with(lumap_sources::record::FAKE_SOUND));
}

#[test]
fn closing_lumap_waits_for_the_music_to_be_laid_under_the_film() {
    let (mut h, fake, _dir) = show_step("camera for a close with music (ui test)");
    with_music(&mut h);
    click(&mut h, "Record the show");
    until(&mut h, Phase::Recording);
    let clock = h.state().editor.sources.time();
    assert!(h.state_mut().editor.toggle_music(clock));
    std::thread::sleep(Duration::from_millis(100));
    h.run_steps(2);
    fake.sound_stalls(true);
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.run_steps(1);
    // The film is written, and the close is still held for its music.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !h.state().panels.record.sounding {
        assert!(Instant::now() < deadline, "the music was never begun");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(3);
    assert!(h.state().live.closing.is_some());
    assert_eq!(
        h.state().editor.status,
        "Adding the music to the recording, then closing."
    );
    assert_eq!(h.state().record_state()["adding_sound"], true);
    assert!(h.query_all_by_label("REC adding the music").count() >= 1);
    // Asking to stop it now says what it is doing.
    h.key_press(Key::R);
    h.run_steps(1);
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    fake.sound_stalls(false);
    let deadline = Instant::now() + Duration::from_secs(10);
    while h.state().live.closing.is_some() {
        assert!(Instant::now() < deadline, "the close was never let through");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    let last = h.state().panels.record.last.clone().unwrap();
    assert_eq!(last.sound, crate::editor::record::Sound::Added);
}
