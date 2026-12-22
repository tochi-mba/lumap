//! The recorder filming a take through several cameras at once: each camera's film written by
//! a thread of its own beside the show's camera's, and lined up with it by the sync flash.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::angles::Sync;
use super::tests::{by_hand, eventually, plan, room, Cam, ROOMY};
use super::*;
use crate::record::FakeEncoders;
use std::sync::atomic::AtomicU64;

/// Polls until the recording is over.
fn finish(rec: &mut Recorder) -> Outcome {
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll(Instant::now());
        outcome.is_some()
    }));
    outcome.unwrap()
}

#[test]
fn several_cameras_film_a_take_side_by_side_lined_up_by_the_flash() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let main = Cam::new("show camera of a multi-camera take (record test)");
    let side = Cam::new("side camera of a multi-camera take (record test)");
    let top = Cam::new("top camera of a multi-camera take (record test)");
    let streams = vec![
        ("Side".to_string(), Some(Arc::clone(&side.stream))),
        ("Top".to_string(), Some(Arc::clone(&top.stream))),
    ];
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), by_hand()));
    rec.ask_flash(Instant::now());
    // Nothing films until the show's camera has claimed the take.
    rec.feed_angles(&streams);
    assert!(!rec.rolling() && fake.starts().is_empty());
    assert!(!rec.flash_due(Instant::now()));
    rec.feed(Some(Arc::clone(&main.stream)));
    for cam in [&main, &side, &top] {
        cam.show(room(60));
    }
    assert!(eventually(|| {
        rec.feed_angles(&streams);
        rec.rolling()
    }));
    assert_eq!(rec.view().angles, 2);
    let mut starts = fake.starts();
    starts.sort();
    assert_eq!(
        starts,
        vec![
            dir.path().join("Dream - take 01 - Side.recording.mp4"),
            dir.path().join("Dream - take 01 - Top.recording.mp4"),
            dir.path().join("Dream - take 01.recording.mp4"),
        ]
    );
    // Every camera films: the flash is due, once.
    assert!(rec.flash_due(Instant::now()));
    assert!(!rec.flash_due(Instant::now()));
    std::thread::sleep(Duration::from_millis(100));
    // The projectors flash: the show's camera and the top one see it at once, the side one
    // a little later (it lags).
    main.show(room(230));
    top.show(room(230));
    std::thread::sleep(Duration::from_millis(250));
    side.show(room(230));
    std::thread::sleep(Duration::from_millis(200));
    for cam in [&main, &side, &top] {
        cam.show(room(60));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    rec.feed_angles(&streams);
    let outcome = finish(&mut rec);
    assert_eq!(outcome.problem, None);
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
    let cameras: Vec<&str> = outcome.angles.iter().map(|a| a.camera.as_str()).collect();
    assert_eq!(cameras, ["Side", "Top"]);
    let own = Sync::read(&outcome.files[0]).unwrap();
    assert!(own.offset.abs() < 1e-12);
    let main_flash = own.flash.expect("the show's camera saw the flash");
    for angle in &outcome.angles {
        assert_eq!(
            angle.file,
            dir.path()
                .join(format!("Dream - take 01 - {}.mp4", angle.camera))
        );
        assert!(angle.file.is_file());
        let flash = angle.sync.flash.expect("every camera saw the flash");
        assert!((angle.sync.offset - (flash - main_flash)).abs() < 1e-9);
        // Kept beside the film for the beat cut, to the precision the file holds.
        let kept = Sync::read(&angle.file).expect("the sync is kept beside the film");
        assert_eq!(kept.flash.is_some(), angle.sync.flash.is_some());
        assert!((kept.flash.unwrap_or(0.0) - flash).abs() < 1e-6);
        assert!((kept.offset - angle.sync.offset).abs() < 1e-6);
    }
    // The side camera saw it later than the top one, though it started no earlier.
    assert!(outcome.angles[0].sync.offset > outcome.angles[1].sync.offset);
    assert!(outcome.summary().contains("2 more cameras filmed it too."));
    assert_eq!(fake.finished(), 3);
    // The takes browser finds the take with its three films.
    let takes = takes::scan(&[dir.path().to_path_buf()], "Dream");
    assert_eq!(takes.len(), 1);
    assert_eq!(takes[0].name(), "Take 01 (3 cameras)");
}

#[test]
fn without_a_flash_the_films_line_up_by_when_they_started() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let main = Cam::new("show camera of a take with no flash (record test)");
    let side = Cam::new("side camera of a take with no flash (record test)");
    let streams = vec![("Side".to_string(), Some(Arc::clone(&side.stream)))];
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), by_hand()));
    rec.feed(Some(Arc::clone(&main.stream)));
    main.show(room(60));
    side.show(room(60));
    assert!(eventually(|| {
        rec.feed_angles(&streams);
        rec.rolling()
    }));
    // Nobody asked for a flash.
    assert!(!rec.flash_due(Instant::now() + FLASH_WAIT));
    assert!(eventually(|| fake.frames() >= 6));
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    let outcome = finish(&mut rec);
    assert_eq!(outcome.angles.len(), 1);
    let sync = outcome.angles[0].sync;
    assert_eq!(sync.flash, None);
    // The side camera started after the show's camera claimed the take: it is behind.
    assert!(sync.offset < 0.05 && sync.offset > -5.0, "{sync:?}");
    assert_eq!(Sync::read(&outcome.angles[0].file), Some(sync));
    assert_eq!(
        Sync::read(&outcome.files[0]),
        Some(Sync {
            flash: None,
            offset: 0.0
        })
    );
}

#[test]
fn a_camera_that_never_sends_a_picture_films_nothing_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let main = Cam::new("show camera beside a dead one (record test)");
    let dead = Cam::new("camera that never shows the room (record test)");
    let streams = vec![("Dead".to_string(), Some(Arc::clone(&dead.stream)))];
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), by_hand()));
    rec.ask_flash(Instant::now());
    rec.feed(Some(Arc::clone(&main.stream)));
    main.show(room(60));
    assert!(eventually(|| {
        rec.feed_angles(&streams);
        rec.view().file.is_some() && fake.frames() >= 3
    }));
    // The flash waits for every camera, then is shown anyway.
    assert!(!rec.rolling());
    assert!(!rec.flash_due(Instant::now()));
    assert!(rec.flash_due(Instant::now() + FLASH_WAIT));
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    let outcome = finish(&mut rec);
    assert!(outcome.angles.is_empty());
    assert_eq!(outcome.files.len(), 1);
    assert!(
        outcome
            .notes
            .iter()
            .any(|n| n == "Dead sent no picture, so it filmed nothing."),
        "{:?}",
        outcome.notes
    );
    // A take filmed by one camera keeps no sync.
    assert_eq!(Sync::read(&outcome.files[0]), None);
}

#[test]
fn blackout_takes_back_a_flash_on_the_wall_and_the_films_are_not_lined_up_by_it() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let main = Cam::new("show camera of a take blacked out mid-flash (record test)");
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), by_hand()));
    // Nothing to take back before a flash is asked for.
    assert!(!rec.drop_flash(Instant::now()));
    rec.ask_flash(Instant::now());
    rec.feed(Some(Arc::clone(&main.stream)));
    main.show(room(60));
    assert!(eventually(|| rec.rolling()));
    let shown = Instant::now();
    assert!(rec.flash_due(shown));
    // Blackout goes on while the flash is on the wall: it is over, as if never shown.
    assert!(rec.drop_flash(shown + angles::FLASH / 2));
    assert_eq!(rec.job.as_ref().unwrap().flash, Flash::No);
    assert!(
        !rec.drop_flash(shown + angles::FLASH / 2),
        "taken back once"
    );
    assert!(!rec.flash_due(shown + FLASH_WAIT));
    assert!(eventually(|| fake.frames() >= 3));
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    let outcome = finish(&mut rec);
    assert_eq!(outcome.files.len(), 1);
}

#[test]
fn a_flash_already_over_is_kept_when_blackout_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let main = Cam::new("show camera of a take blacked out after its flash (record test)");
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), by_hand()));
    rec.ask_flash(Instant::now());
    rec.feed(Some(Arc::clone(&main.stream)));
    main.show(room(60));
    assert!(eventually(|| rec.rolling()));
    let shown = Instant::now();
    assert!(rec.flash_due(shown));
    assert!(!rec.drop_flash(shown + angles::FLASH));
    assert_eq!(rec.job.as_ref().unwrap().flash, Flash::Shown(shown));
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    finish(&mut rec);
}

#[test]
fn a_card_is_pulled_only_while_nothing_records_and_its_end_is_said_once() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    // Nothing answers on this port.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let mut rec = Recorder::new(Arc::new(fake.clone())).with_card_port(port);
    assert_eq!(rec.card_port(), port);
    let target = CardTarget {
        address: "actioncam://127.0.0.1:8080".into(),
        port: rec.card_port(),
        camera: "Side".into(),
        folder: dir.path().to_path_buf(),
        show: "Dream".into(),
        take: 1,
    };
    assert!(rec.start(plan(&[dir.path()], &free), by_hand()));
    assert_eq!(
        rec.pull_card(target.clone()),
        Err("a recording is under way".into())
    );
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    finish(&mut rec);
    assert_eq!(rec.poll_card(), None);
    assert_eq!(rec.card(), None);
    rec.pull_card(target.clone()).unwrap();
    assert_eq!(
        rec.pull_card(target),
        Err("another card is being pulled".into())
    );
    assert_eq!(rec.card().unwrap().0, "Side");
    let mut ended = None;
    assert!(eventually(|| {
        ended = rec.poll_card();
        ended.is_some()
    }));
    let ended = ended.unwrap();
    assert!(matches!(&ended, PullStage::Failed(why) if why.contains("Nothing answered")));
    assert_eq!(rec.poll_card(), None, "said once");
    assert_eq!(rec.card(), Some(("Side".to_string(), ended.clone())));
    assert_eq!(rec.view().card, Some(("Side".to_string(), ended)));
}
