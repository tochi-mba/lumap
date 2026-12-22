//! Recording the show through the real UI: the Show step's card, the key, "record every
//! show", the go-live check's line, and what closing lumap or opening another show does to a
//! recording under way. The encoder is a fake and the folder a temporary one: no test writes
//! video or touches the machine's own folders.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::record::{Phase, Recorder};
use crate::settings::RecordPolicy;
use egui_kittest::kittest::NodeT;
use lumap_sources::live_input::camera::FakeCamera;
use lumap_sources::record::FakeEncoders;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The editor on Show with a camera that shows a lit room, a recorder that writes with fake
/// encoders, and a folder of the test's own for the recordings. Running cameras are shared
/// by name across the whole process, so each test names its own.
pub(super) fn show_step(
    camera: &str,
) -> (Harness<'static, LumapApp>, FakeEncoders, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut app = app(Editor::new(demo_project(), None));
    let cameras = Arc::new(FakeCamera::solid(camera, 64, 36, [90, 90, 90, 255]));
    app.camera = listed(CameraHub::new(cameras as Arc<_>));
    app.record = Recorder::new(Arc::new(fake.clone()));
    app.settings.record_policy = RecordPolicy::PlaylistOptIn;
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
    cue_list(&mut h);
    (h, fake, dir)
}

/// Runs frames until the recorder is in `phase`, for up to ten seconds: its writer is a
/// thread of its own on the real clock.
pub(super) fn until(h: &mut Harness<'static, LumapApp>, phase: Phase) {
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
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    assert!(h.state().on_air(), "nothing installs while it records");
    assert!(h.query_by_label("Record now").is_none());
    let pill = h.state().panels.record.pill().unwrap();
    assert!(pill.starts_with("REC 0:0"), "{pill}");
    // The pill is in the top bar and on the card.
    assert_eq!(h.query_all_by_label_contains("REC 0:0").count(), 2);
    // The mark that says the camera is on does not say that nothing is recorded.
    click(&mut h, "Camera on");
    assert!(h.query_by_label("Filming the show.").is_some());
    assert!(h
        .query_by_label("The film is kept on this computer.")
        .is_some());
    assert!(h
        .query_by_label(crate::editor::panels::camera_pill::NOT_RECORDED)
        .is_none());
    click(&mut h, "Camera on");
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
    click(&mut h, "Record now");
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
fn the_record_key_records_a_live_show_with_a_game_on_and_does_not_restart_the_game() {
    let (mut h, _fake, _dir) = show_step("camera for the record key in a game (ui test)");
    h.state_mut().editor.start_builtin_game();
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.state().editor.builtin_game_active());
    let sound = h.state().editor.project.ambient.sound;
    // Held: it starts, and does not stop again.
    super::live_safety_tests::hold_key(&mut h, Key::R, 21);
    assert!(!h.state().editor.status.contains("restarted"));
    until(&mut h, Phase::Recording);
    // M reaches the game's sounds too.
    h.key_press(Key::M);
    settle(&mut h);
    assert!(h.state().live.game_sfx.muted());
    assert_eq!(h.state().editor.project.ambient.sound, sound);
    h.key_press(Key::R);
    settle(&mut h);
    h.key_press(Key::R);
    settle(&mut h);
    until(&mut h, Phase::Off);
}

#[test]
fn record_every_show_starts_with_the_show_ends_with_it_and_is_in_the_check() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for every show (ui test)");
    click(&mut h, "Go live");
    assert!(h.query_by_label_contains("record the show").is_none());
    click(&mut h, "Not yet");
    click(&mut h, "Record every show by itself");
    click(&mut h, "Every live show");
    assert_eq!(
        h.state().settings.record_policy,
        RecordPolicy::EveryLiveShow
    );
    let saved = crate::settings::Settings::load_from(&config_dir().join("settings.toml")).unwrap();
    assert_eq!(saved.record_policy, RecordPolicy::EveryLiveShow);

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
    click(&mut h, "Record shows through the camera");
    click(&mut h, "Never");
    assert_eq!(h.state().settings.record_policy, RecordPolicy::Off);
    // Nothing is recorded on its own now, and the go-live check does not speak of it.
    h.state_mut().panels.settings_open = false;
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Off);
    h.state_mut().editor.exit_show_mode();
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    assert!(h.query_by_label("Recordings folder").is_some());
    h.state_mut().settings.record_policy = RecordPolicy::default();
    h.state().settings.save();
}

#[test]
fn a_playlist_follows_the_recording_policy() {
    use crate::editor::playlist::PlaylistAction;
    let _settings = settings_guard();
    let (mut h, fake, dir) = show_step("camera for a playlist (ui test)");
    let path = dir.path().join("ticked.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut entry = lumap_core::playlist::PlaylistEntry::new(path.display().to_string());
    entry.record = true;
    h.state_mut().panels.playlist.playlist.add_entry(entry);
    let play = |h: &mut Harness<'static, LumapApp>, action| {
        h.state_mut().run_playlist_action(action, Instant::now());
    };

    // Never: the tick is not followed.
    h.state_mut().settings.record_policy = RecordPolicy::Off;
    play(&mut h, PlaylistAction::PlayFrom(0));
    assert!(!h.state().record.active());
    play(&mut h, PlaylistAction::Stop);

    // Ticked in the playlist: the film begins and ends with the ticked show.
    h.state_mut().settings.record_policy = RecordPolicy::PlaylistOptIn;
    play(&mut h, PlaylistAction::PlayFrom(0));
    assert!(h.state().record.active());
    play(&mut h, PlaylistAction::Stop);
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    until(&mut h, Phase::Off);
    let before = fake.starts().len();

    // Every live show: one film from going live until the show is left, whatever is ticked.
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    until(&mut h, Phase::Recording);
    play(&mut h, PlaylistAction::PlayFrom(0));
    play(&mut h, PlaylistAction::Stop);
    assert_eq!(h.state().record.phase(), Phase::Recording, "it goes on");
    h.state_mut().editor.exit_show_mode();
    settle(&mut h);
    until(&mut h, Phase::Off);
    assert_eq!(fake.starts().len(), before + 1);
}

#[test]
fn two_ticked_shows_with_no_gap_get_a_film_each() {
    use crate::editor::playlist::PlaylistAction;
    let _settings = settings_guard();
    let (mut h, fake, dir) = show_step("camera for back to back shows (ui test)");
    for name in ["First", "Second", "Third"] {
        let mut show = demo_project();
        show.name = name.into();
        let path = dir.path().join(format!("{name}.lumap.toml"));
        show.save(&path).unwrap();
        let mut entry = lumap_core::playlist::PlaylistEntry::new(path.display().to_string());
        entry.record = true;
        h.state_mut().panels.playlist.playlist.add_entry(entry);
    }
    let play = |h: &mut Harness<'static, LumapApp>, action| {
        h.state_mut().run_playlist_action(action, Instant::now());
    };
    play(&mut h, PlaylistAction::PlayFrom(0));
    until(&mut h, Phase::Recording);
    // The second follows at once, while the first one's film is still being finished.
    // Read before a frame runs: the phase moves only when a frame looks at the writer, and on a
    // slow machine opening the show and one frame can outlast the one second of film after the
    // stop, so the first is already finished and the second waiting for the camera.
    play(&mut h, PlaylistAction::PlayFrom(1));
    assert_eq!(h.state().record.phase(), Phase::Finishing);
    assert!(h.state().live.record_next.is_some(), "the second waits");
    h.run_steps(1);
    until(&mut h, Phase::Recording);
    let starts = fake.starts();
    assert_eq!(starts.len(), 2);
    let file = |i: usize| {
        starts[i]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    assert!(file(0).starts_with("First"), "{}", file(0));
    assert!(file(1).starts_with("Second"), "{}", file(1));

    // One that is over before its turn came is not recorded, and that is said.
    play(&mut h, PlaylistAction::PlayFrom(2));
    assert_eq!(h.state().record.phase(), Phase::Finishing);
    play(&mut h, PlaylistAction::PlayFrom(0));
    let said = h.state().editor.status.clone();
    assert!(said.contains("Third was not recorded"), "{said}");
    play(&mut h, PlaylistAction::Stop);
    until(&mut h, Phase::Off);
    h.run_steps(3);
    assert_eq!(h.state().record.phase(), Phase::Off);
    assert_eq!(fake.starts().len(), 2);
}

#[test]
fn a_show_that_goes_live_while_the_last_film_is_finished_is_recorded_after_it() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for a show after a show (ui test)");
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.state_mut().editor.enter_show_mode();
    h.run_steps(1);
    until(&mut h, Phase::Recording);
    h.state_mut().editor.exit_show_mode();
    h.run_steps(1);
    assert_eq!(h.state().panels.record.phase, Phase::Finishing);
    h.state_mut().editor.enter_show_mode();
    h.run_steps(1);
    assert_eq!(
        h.state().editor.status,
        "The last recording is still being finished. This one starts right after it."
    );
    until(&mut h, Phase::Recording);
    assert_eq!(fake.starts().len(), 2);
    h.state_mut().editor.exit_show_mode();
    h.run_steps(1);
    until(&mut h, Phase::Off);
}

#[test]
fn closing_lumap_waits_for_the_recording_to_be_finished() {
    let (mut h, fake, _dir) = show_step("camera for a close (ui test)");
    click(&mut h, "Record now");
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
    click(&mut h, "Record now");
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
    click(&mut h, "Record now");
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
fn a_film_of_a_muted_show_still_gets_the_music_and_the_console_says_so() {
    use super::super::panels::steps::bus::FILM_KEEPS_MUSIC;
    let (mut h, fake, _dir) = show_step("camera for a film of a muted show (ui test)");
    with_music(&mut h);
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label("Mute sound").is_some());
    assert!(h.query_by_label(FILM_KEEPS_MUSIC).is_none(), "no film yet");
    h.state_mut().editor.show_mode = false;
    settle(&mut h);
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    std::thread::sleep(Duration::from_millis(50));
    h.run_steps(1);
    h.state_mut().editor.show_mode = true;
    let clock = h.state().editor.sources.time();
    assert!(h.state_mut().editor.toggle_music(clock));
    h.state_mut().editor.toggle_show_mute();
    std::thread::sleep(Duration::from_millis(300));
    h.run_steps(2);
    assert!(h.state().editor.jukebox.muted());
    assert!(h.query_by_label(FILM_KEEPS_MUSIC).is_some());
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    settle(&mut h);
    assert!(h.query_by_label(FILM_KEEPS_MUSIC).is_none());
    let sounded = fake.sounded();
    assert_eq!(sounded.len(), 1);
    assert!(sounded[0].clips[0].file.ends_with("long.flac"));
}

#[test]
fn closing_lumap_waits_for_the_music_to_be_laid_under_the_film() {
    let (mut h, fake, _dir) = show_step("camera for a close with music (ui test)");
    with_music(&mut h);
    click(&mut h, "Record now");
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

/// The editor on Show with two cameras on a rig: the show's camera, `main`, and `side`, a
/// slot that films only (`Side`). The recorder writes with fake encoders into a folder of the
/// test's own.
fn two_cameras(
    main: &str,
    side: &str,
) -> (Harness<'static, LumapApp>, FakeEncoders, tempfile::TempDir) {
    use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
    use lumap_sources::live_input::camera::FakeRig;
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut editor = Editor::new(demo_project(), None);
    editor.project.camera.views.push(CameraSlot {
        id: "side".into(),
        name: "Side".into(),
        kind: CameraKind::Device {
            device: side.into(),
        },
        role: CameraRole::FilmOnly,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
    });
    let mut app = app(editor);
    let rig = Arc::new(FakeRig::new(vec![
        FakeCamera::solid(main, 64, 36, [90, 90, 90, 255]),
        FakeCamera::solid(side, 64, 36, [120, 120, 120, 255]),
    ]));
    app.editor.cameras = Arc::clone(&rig) as Arc<_>;
    app.camera = listed(CameraHub::new(rig as Arc<_>));
    app.record = Recorder::new(Arc::new(fake.clone()));
    app.settings.record_policy = RecordPolicy::PlaylistOptIn;
    app.settings.record_cameras = Vec::new();
    app.settings.record_flash = false;
    app.settings.record_folder = dir.path().display().to_string();
    app.panels.ffmpeg_ok = true;
    app.live.camera_lag = Some(Duration::ZERO);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    cue_list(&mut h);
    (h, fake, dir)
}

#[test]
fn another_camera_chosen_on_the_card_films_the_take_beside_the_show_s_camera() {
    let _settings = settings_guard();
    let (mut h, fake, dir) = two_cameras(
        "show camera of a two-camera take (ui test)",
        "side camera of a two-camera take (ui test)",
    );
    click(&mut h, "Film with Side");
    assert_eq!(h.state().settings.record_cameras, vec!["side".to_string()]);
    click(&mut h, "Flash the projectors to line the cameras up");
    assert!(h.state().settings.record_flash);
    let saved = crate::settings::Settings::load_from(&config_dir().join("settings.toml")).unwrap();
    assert_eq!(saved.record_cameras, vec!["side".to_string()]);
    assert!(saved.record_flash);

    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    // The side camera joins once the take is claimed, and then the projectors flash.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut flashed = false;
    while h.state().panels.record.angles < 1 || !flashed {
        assert!(
            Instant::now() < deadline,
            "the side camera never filmed, or nothing flashed: {:?}",
            h.state().panels.record
        );
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
        flashed |= h.state().editor.sync_flash.is_some();
    }
    settle(&mut h);
    assert!(h.query_by_label("One more camera films it too.").is_some());
    assert_eq!(h.state().record_state()["angles"], 1);
    // While it records, which cameras film is not changed.
    assert!(h
        .get_by_label("Film with Side")
        .accesskit_node()
        .is_disabled());
    std::thread::sleep(Duration::from_millis(100));
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    settle(&mut h);
    assert!(h.state().editor.sync_flash.is_none(), "the flash is over");
    let last = h.state().panels.record.last.clone().unwrap();
    assert_eq!(last.problem, None);
    assert_eq!(last.angles.len(), 1, "{last:?}");
    let show = crate::editor::record::files::clean_name(&h.state().editor.project.name);
    let side = &last.angles[0];
    assert_eq!(side.camera, "Side");
    assert_eq!(
        side.file,
        dir.path().join(format!("{show} - take 01 - Side.mp4"))
    );
    assert!(side.file.is_file() && last.files[0].is_file());
    // The fake cameras never see the projectors: lined up by when each started.
    assert_eq!(side.sync.flash, None);
    assert_eq!(
        crate::editor::record::angles::Sync::read(&side.file),
        Some(side.sync)
    );
    assert!(last.summary().contains("One more camera filmed it too."));
    assert_eq!(
        h.state().record_state()["last"]["angles"][0]["camera"],
        "Side"
    );
    assert_eq!(fake.finished(), 2);

    // Switched off again, the next take is the show's camera's alone.
    click(&mut h, "Film with Side");
    assert!(h.state().settings.record_cameras.is_empty());
    click(&mut h, "Flash the projectors to line the cameras up");
    assert!(!h.state().settings.record_flash);
    h.state().settings.save();
}

#[test]
fn an_action_camera_s_own_clip_is_pulled_off_its_card_beside_the_last_take() {
    use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
    use lumap_sources::live_input::camera::actioncam::GP_FILE_DATA;
    use lumap_sources::live_input::camera::actioncam_fake::{FakeControl, FakeFile};
    let (mut h, fake, dir) = show_step("camera beside an action camera (ui test)");
    let camera = FakeControl::start(vec![
        FakeFile::film(1, b"older"),
        FakeFile::film(2, b"1080p clip"),
    ])
    .unwrap();
    h.state_mut().record = Recorder::new(Arc::new(fake.clone())).with_card_port(camera.port);
    h.state_mut().editor.project.camera.views.push(CameraSlot {
        id: "action".into(),
        name: "Action".into(),
        kind: CameraKind::ActionCam {
            address: "127.0.0.1".into(),
            adapter: None,
            exposure: None,
        },
        role: CameraRole::FilmOnly,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
    });
    // Its address came with the show, and this computer has said nothing of it.
    let computer = dir.path().join("computer");
    h.state_mut().editor.use_this_computer_in(&computer);
    h.state_mut().editor.ask_here_later();
    settle(&mut h);
    // Nothing to pull beside until there is a take.
    assert!(h
        .query_by_label("Pull 1080p SD card clip from Action")
        .is_none());
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    settle(&mut h);
    assert!(h
        .query_by_label(
            "Pulling a clip off the card ends that camera's live picture until its battery has \
             been taken out and put back. Pull it when you are done filming."
        )
        .is_some());
    // Its card is not read before somebody here says yes.
    click(&mut h, "Pull 1080p SD card clip from Action");
    let said = &h.state().editor.status;
    assert!(said.starts_with("Action was not called"), "{said}");
    assert!(h.state().panels.record.card.is_none());
    std::thread::sleep(Duration::from_millis(200));
    assert!(camera.asked().is_empty(), "{:?}", camera.asked());
    let asked = h.state().editor.show_addresses();
    assert_eq!(asked.len(), 1);
    assert!(h.state_mut().editor.allow_address(&asked[0]));

    click(&mut h, "Pull 1080p SD card clip from Action");
    assert!(
        h.state()
            .editor
            .status
            .starts_with("Pulling the clip off Action's card")
            || h.state().panels.record.card.is_some(),
        "{}",
        h.state().editor.status
    );
    // It runs on a thread: the editor goes on drawing meanwhile.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !h
        .state()
        .panels
        .record
        .card
        .as_ref()
        .is_some_and(|(_, stage)| stage.over())
    {
        assert!(Instant::now() < deadline, "the card pull never ended");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    settle(&mut h);
    // The newest film, by its number on the card.
    assert!(camera.asked().contains(&(GP_FILE_DATA, vec![2, 0])));
    let (camera, stage) = h.state().panels.record.card.clone().unwrap();
    assert_eq!(camera, "Action");
    let crate::editor::record::PullStage::Done(file, sync) = &stage else {
        panic!("{stage:?}");
    };
    let show = crate::editor::record::files::clean_name(&h.state().editor.project.name);
    assert_eq!(
        *file,
        dir.path()
            .join(format!("{show} - take 01 - Action card.mp4"))
    );
    assert_eq!(std::fs::read(file).unwrap(), b"1080p clip");
    assert_eq!(sync.flash, None);
    assert!(h.query_all_by_label(&stage.text()).count() >= 1);
    assert_eq!(h.state().record_state()["card"]["over"], true);
}
