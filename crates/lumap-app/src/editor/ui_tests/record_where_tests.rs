//! A recording says where its film is, why it could not start and what closing lumap waits for,
//! through the real UI. The encoder is a fake and every folder is the test's own.

#![allow(clippy::unwrap_used)]

use super::record_tests::{show_step, until, with_music};
use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::record::{Phase, Recorder, GETTING_READY, NO_PICTURE_YET, WAKE_THE_PHONE};
use crate::settings::RecordPolicy;
use lumap_sources::live_input::camera::FakeCamera;
use lumap_sources::record::FakeEncoders;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CLOSE_NOW: &str = "Close now, keep what there is";

/// Runs frames until `what` holds, for up to ten seconds.
fn wait(h: &mut Harness<'static, LumapApp>, what: impl Fn(&LumapApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !what(h.state()) {
        assert!(Instant::now() < deadline, "it never came about");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
}

/// Presses the window's X.
fn close(h: &mut Harness<'static, LumapApp>) {
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.run_steps(1);
}

/// A camera that is there and sends black: a phone that sleeps, or a webcam still starting.
fn dark_camera(h: &mut Harness<'static, LumapApp>, name: &str) {
    let camera = FakeCamera::solid(name, 64, 36, [0, 0, 0, 255]);
    h.state_mut().camera = listed(CameraHub::new(Arc::new(camera) as Arc<_>));
}

#[test]
fn only_a_phone_is_to_be_woken() {
    let (mut h, _fake, _dir) = show_step("first camera (where test)");
    dark_camera(&mut h, "HD Webcam C920 (where test)");
    click(&mut h, "Record now");
    settle(&mut h);
    assert_eq!(h.state().editor.status, GETTING_READY);
    assert_eq!(h.state().panels.record.phase, Phase::Waiting);
    assert!(h.query_by_label_contains(NO_PICTURE_YET).is_some());
    assert!(h.query_by_label_contains("your phone").is_none());
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);

    dark_camera(&mut h, "DroidCam Source (where test)");
    click(&mut h, "Record now");
    settle(&mut h);
    assert_eq!(h.state().editor.status, WAKE_THE_PHONE);
    let card = format!("{WAKE_THE_PHONE}; recording starts");
    assert!(h.query_by_label_contains(&card).is_some());
}

#[test]
fn trying_an_encoder_is_not_waiting_for_the_camera() {
    let (mut h, fake, _dir) = show_step("camera of a slow encoder (where test)");
    fake.start_stalls(true);
    click(&mut h, "Record now");
    wait(&mut h, |app| app.panels.record.preparing);
    settle(&mut h);
    assert!(h.query_all_by_label("REC getting ready").count() >= 1);
    assert!(h.query_all_by_label(GETTING_READY).count() >= 1);
    assert!(h
        .query_by_label_contains("waiting for the camera")
        .is_none());
    fake.start_stalls(false);
    until(&mut h, Phase::Recording);
    assert_eq!(h.state().editor.status, "Recording through the camera.");
}

#[test]
fn a_folder_that_cannot_be_written_is_said_and_another_is_one_press_away() {
    let _settings = settings_guard();
    let (mut h, fake, dir) = show_step("camera of a bad folder (where test)");
    std::fs::write(dir.path().join("a file"), b"x").unwrap();
    let bad = dir.path().join("a file").join("films");
    let other = dir.path().join("other films");
    h.state_mut().settings.record_folder = bad.display().to_string();
    // The film goes to the folder beside the show, never to the machine's own.
    h.state_mut().editor.path = Some(dir.path().join("dream.lumap.toml"));
    let beside = dir.path().join("recordings");
    let said = format!(
        "lumap cannot save films in {} (it is read-only or missing). This film went to {}.",
        bad.display(),
        beside.display()
    );
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    settle(&mut h);
    assert_eq!(h.state().editor.status, said);
    assert!(h.query_all_by_label(&said).count() >= 1);
    assert!(h.query_by_label("Choose another folder").is_some());
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    settle(&mut h);
    assert!(fake.starts()[0].starts_with(&beside));
    // It stays on the card after the film, until another folder is chosen.
    assert!(h.query_by_label(&said).is_some());
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        folder: Some(other.clone()),
        ..FakeDialogs::default()
    });
    click(&mut h, "Choose another folder");
    wait(&mut h, |app| {
        app.settings.record_folder == other.display().to_string()
    });
    settle(&mut h);
    assert!(h.query_by_label("Choose another folder").is_none());

    // The other way out: the folder beside the show, which is what an empty setting means.
    h.state_mut().settings.record_folder = bad.display().to_string();
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    settle(&mut h);
    click(&mut h, "Use the folder beside the show");
    settle(&mut h);
    assert_eq!(h.state().settings.record_folder, "");
    assert!(h.query_by_label("Choose another folder").is_none());
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
}

#[test]
fn closing_shows_how_far_the_film_is_and_can_be_let_through_at_once() {
    let (mut h, fake, _dir) = show_step("camera of a stuck close (where test)");
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    fake.stall(true);
    close(&mut h);
    settle(&mut h);
    assert!(h.query_by_label("Finishing your film: 0 %").is_some());
    assert!(h.query_by_label(CLOSE_NOW).is_some());
    // The window's X again changes nothing.
    close(&mut h);
    settle(&mut h);
    assert!(h.state().live.closing.is_some());
    assert!(h.query_by_label(CLOSE_NOW).is_some());

    click(&mut h, CLOSE_NOW);
    settle(&mut h);
    assert!(h.state().live.closing.is_none());
    assert!(h.query_by_label(CLOSE_NOW).is_none());
    // The close it asked for comes back as a request, and is not held again although the film
    // is still being finished.
    close(&mut h);
    assert!(h.state().record.active());
    assert!(h.state().live.closing.is_none());
    fake.stall(false);
    until(&mut h, Phase::Off);
    // The next recording is waited for again.
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    close(&mut h);
    assert!(h.state().live.closing.is_some());
}

#[test]
fn a_close_that_is_cancelled_leaves_lumap_open_and_finishes_the_film() {
    let (mut h, fake, _dir) = show_step("camera of a cancelled close (where test)");
    with_music(&mut h);
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    let clock = h.state().editor.sources.time();
    assert!(h.state_mut().editor.toggle_music(clock));
    std::thread::sleep(Duration::from_millis(100));
    h.run_steps(2);
    fake.sound_stalls(true);
    // Work that is not saved is asked about after the film, not on top of its window.
    h.state_mut().editor.dirty = true;
    close(&mut h);
    assert!(h.state().editor.pending.is_none());
    wait(&mut h, |app| app.panels.record.sounding);
    settle(&mut h);
    assert!(h
        .query_by_label("Adding the music to your film: 0 %")
        .is_some());
    click(&mut h, "Cancel");
    settle(&mut h);
    assert!(h.state().live.closing.is_none());
    assert!(h.query_by_label(CLOSE_NOW).is_none());
    fake.sound_stalls(false);
    until(&mut h, Phase::Off);
    settle(&mut h);
    let last = h.state().panels.record.last.clone().unwrap();
    assert_eq!(last.sound, crate::editor::record::Sound::Added);
    assert!(h.state().editor.pending.is_none(), "nothing closes by now");
}

#[test]
fn a_show_that_was_not_recorded_is_said_until_somebody_has_read_it() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera of a missed show (where test)");
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    // No encoder starts: the film of the show fails by itself.
    fake.refuse(9);
    h.state_mut().editor.enter_show_mode();
    wait(&mut h, |app| app.panels.record.missed.is_some());
    h.state_mut().editor.exit_show_mode();
    settle(&mut h);
    assert_eq!(h.state().panels.record.phase, Phase::Off);
    assert!(h.query_all_by_label("Show not recorded").count() >= 1);
    assert!(h
        .query_by_label_contains("Tonight's show was not recorded: this ffmpeg cannot write video")
        .is_some());
    // It outlives a recording that works.
    fake.refuse(0);
    click(&mut h, "Record now");
    until(&mut h, Phase::Recording);
    click(&mut h, "Stop recording");
    until(&mut h, Phase::Off);
    settle(&mut h);
    click(&mut h, "What to do");
    settle(&mut h);
    assert!(h.query_by_label_contains("Press Test shot to see").is_some());
    click(&mut h, "I have read it");
    settle(&mut h);
    assert!(h
        .query_by_label_contains("Tonight's show was not recorded")
        .is_none());
    assert!(h.query_by_label("Show not recorded").is_none());

    // One that could not even be asked for, without ffmpeg, is missed all the same.
    h.state_mut().panels.ffmpeg_ok = false;
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let missed = h.state().panels.record.missed.clone().unwrap();
    assert!(missed.contains("cannot find ffmpeg"), "{missed}");
    h.state_mut().editor.exit_show_mode();
    h.run_steps(1);
}

#[test]
fn a_recording_pressed_by_hand_that_fails_is_no_missed_show() {
    let (mut h, _fake, _dir) = show_step("camera of a failed film (where test)");
    let fake = FakeEncoders::default();
    fake.refuse(9);
    h.state_mut().record = Recorder::new(Arc::new(fake));
    click(&mut h, "Record now");
    wait(&mut h, |app| app.panels.record.last.is_some());
    settle(&mut h);
    assert!(h.state().panels.record.missed.is_none());
    assert!(h.state().editor.status.starts_with("Could not record"));
}

#[test]
fn the_check_before_a_show_counts_the_setlist_and_says_how_much_film_fits() {
    let (mut h, _fake, dir) = show_step("camera of a ticked setlist (where test)");
    let films = |h: &Harness<'static, LumapApp>| h.query_by_label_contains("of film").is_some();
    click(&mut h, "Go live");
    settle(&mut h);
    assert!(!films(&h), "nothing is recorded by itself");
    click(&mut h, "Not yet");

    let mut entry = lumap_core::playlist::PlaylistEntry::new("ticked.lumap.toml");
    entry.record = true;
    h.state_mut().panels.playlist.playlist.add_entry(entry);
    click(&mut h, "Go live");
    wait(&mut h, |app| app.panels.record.room.is_some());
    settle(&mut h);
    assert!(films(&h));
    wait(&mut h, |app| app.panels.record.camera_ready);
    settle(&mut h);
    assert!(h
        .query_by_label("The camera is ready to record the show")
        .is_some());
    click(&mut h, "Not yet");

    // A folder that cannot be made is said before the show, not after it.
    std::fs::write(dir.path().join("a file"), b"x").unwrap();
    let bad = dir.path().join("a file").join("films");
    h.state_mut().settings.record_folder = bad.display().to_string();
    h.state_mut().editor.path = Some(dir.path().join("dream.lumap.toml"));
    settle(&mut h);
    click(&mut h, "Go live");
    wait(&mut h, |app| app.panels.record.room.is_some());
    settle(&mut h);
    let said = format!("lumap cannot save films in {}", bad.display());
    assert!(h.query_by_label_contains(&said).is_some());
}
