#![allow(clippy::unwrap_used)]

use super::*;
use crate::record::{FakeEncoders, FAKE_SOUND};
use crate::recorder::angles::Sync;
use crate::recorder::beats::{BeatMap, Span};
use crate::recorder::takes::Angle;
use std::time::{Duration, Instant};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn bar(start: f64, end: f64, energy: f32) -> BarEnergy {
    BarEnergy {
        start_secs: start,
        end_secs: end,
        energy,
    }
}

/// Six bars of two seconds: quiet, loud, loud, quiet, loud, quiet.
fn score() -> Vec<BarEnergy> {
    vec![
        bar(0.0, 2.0, 0.1),
        bar(2.0, 4.0, 0.8),
        bar(4.0, 6.0, 0.9),
        bar(6.0, 8.0, 0.2),
        bar(8.0, 10.0, 0.7),
        bar(10.0, 12.0, 0.1),
    ]
}

/// One camera's take in `folder`, its music starting 2.3 s into the film; `sound` when the
/// film has its music.
fn take(folder: &Path, sound: bool) -> Take {
    let file = folder.join("Dream - take 01.mp4");
    std::fs::write(&file, b"film").unwrap();
    Take {
        number: 1,
        folder: folder.to_path_buf(),
        angles: vec![Angle {
            label: "main".into(),
            file,
            wide: true,
            sync: None,
        }],
        cut: None,
        beats: Some(BeatMap {
            spans: vec![Span {
                music: 0.0,
                film: 2.3,
                seconds: 20.0,
            }],
            clips: vec![Clip {
                file: "song.flac".into(),
                at: 2.3,
                from: 0.0,
                to: 20.0,
                fade_in: 0.0,
                fade_out: 0.0,
                end: 20.0,
            }],
            sound,
            seconds: 23.0,
        }),
    }
}

fn loud_only() -> Choice {
    Choice {
        quiet: 0.35,
        leave_out_quiet: true,
    }
}

#[test]
fn a_one_camera_take_is_cut_to_its_loud_bars_on_whole_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let take = take(dir.path(), false);
    let cut = plan(&take, "Dream", &score(), loud_only()).unwrap();
    // The bars sit 2.3 s into the film; the loud ones are film 4.3..8.3 and 10.3..12.3, and
    // each cut moves to the keyframe nearest it.
    assert_eq!(cut.bars.len(), 6);
    assert!(near(cut.bars[0].start_secs, 2.3));
    assert_eq!(cut.pieces.len(), 2);
    assert!(near(cut.pieces[0].from, 4.0) && near(cut.pieces[0].to, 8.0));
    assert!(near(cut.pieces[0].at, 0.0));
    assert!(near(cut.pieces[1].from, 10.0) && near(cut.pieces[1].to, 12.0));
    assert!(near(cut.pieces[1].at, 4.0));
    assert_eq!(cut.cameras, vec![0, 0]);
    assert!(near(cut.seconds(), 6.0));
    let sum = cut.summary;
    assert_eq!((sum.bars, sum.quiet, sum.pieces, sum.cuts), (6, 3, 2, 1));
    assert!(near(sum.seconds, 6.0));
    assert_eq!(cut.out, dir.path().join("Dream - take 01 - cut.mp4"));
    // The film is silent: the song heard under each piece follows it into the cut.
    assert_eq!(cut.clips.len(), 2);
    assert!(near(cut.clips[0].at, 0.0) && near(cut.clips[0].from, 1.7));
    assert!(near(cut.clips[0].to, 5.7));
    assert!(near(cut.clips[1].at, 4.0) && near(cut.clips[1].from, 7.7));

    // Keeping the quiet bars, one camera is one piece from the first bar to the last.
    let whole = plan(&take, "Dream", &score(), Choice::default()).unwrap();
    assert_eq!(whole.pieces.len(), 1);
    assert!(near(whole.pieces[0].from, 2.0) && near(whole.pieces[0].to, 14.0));
    // A film with its music brings it along: nothing to lay under the cut.
    let sounded = plan(
        &self::take(dir.path(), true),
        "Dream",
        &score(),
        loud_only(),
    );
    assert!(sounded.unwrap().clips.is_empty());
}

#[test]
fn a_take_that_cannot_be_cut_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let mut silent = take(dir.path(), false);
    silent.beats = None;
    assert_eq!(
        plan(&silent, "Dream", &score(), loud_only()),
        Err(Uncuttable::NoBeatMap)
    );
    let take = take(dir.path(), false);
    assert_eq!(
        plan(&take, "Dream", &[], loud_only()),
        Err(Uncuttable::NoScore)
    );
    // Music the film never heard.
    let later = [bar(100.0, 102.0, 0.9)];
    assert_eq!(
        plan(&take, "Dream", &later, loud_only()),
        Err(Uncuttable::NoBars)
    );
    let choice = Choice {
        quiet: 0.95,
        leave_out_quiet: true,
    };
    assert_eq!(
        plan(&take, "Dream", &score(), choice),
        Err(Uncuttable::AllQuiet)
    );
    for why in [
        Uncuttable::NoBeatMap,
        Uncuttable::NoScore,
        Uncuttable::NoBars,
        Uncuttable::AllQuiet,
    ] {
        assert!(why.text().ends_with('.'));
    }
}

#[test]
fn snapping_drops_slivers_joins_what_meets_and_stops_at_the_film_s_end() {
    let seg = |angle: usize, a: f64, b: f64| CutSegment {
        angle_index: angle,
        path: PathBuf::from(format!("cam{angle}.mp4")),
        in_secs: a,
        out_secs: b,
    };
    let out = snap(
        &[
            seg(0, 0.2, 2.4),
            seg(0, 2.6, 2.9),
            seg(0, 3.1, 4.2),
            seg(1, 4.2, 9.9),
        ],
        1.0,
        9.5,
    );
    // 0..2, then the sliver 2.6..2.9 (3..3) goes, then 3..4 does not meet 0..2; camera 1
    // runs to the film's end.
    assert_eq!(out.len(), 3);
    assert!(near(out[0].in_secs, 0.0) && near(out[0].out_secs, 2.0));
    assert!(near(out[1].in_secs, 3.0) && near(out[1].out_secs, 4.0));
    assert!(near(out[2].in_secs, 4.0) && near(out[2].out_secs, 9.5));
    assert_eq!(out[2].angle_index, 1);
    // The same camera on both sides of a cut that snapped shut is one piece.
    let joined = snap(&[seg(0, 0.0, 2.2), seg(0, 1.8, 4.0)], 1.0, 0.0);
    assert_eq!(joined.len(), 1);
    assert!(near(joined[0].out_secs, 4.0));
}

#[test]
fn the_cut_is_copied_joined_given_its_music_and_named_after_the_take() {
    let dir = tempfile::tempdir().unwrap();
    let take = take(dir.path(), false);
    let plan = plan(&take, "Dream", &score(), loud_only()).unwrap();
    let fake = FakeEncoders::default();
    let progress = Mutex::new(Progress {
        of: 4,
        pieces: 2,
        ..Progress::default()
    });
    let (file, note) = run(&fake, &plan, &progress, &Halt::default()).unwrap();
    assert_eq!(file, dir.path().join("Dream - take 01 - cut.mp4"));
    assert_eq!(note, None);
    // Every piece was copied out of the take's film, where the plan said.
    let trims = fake.trims();
    assert_eq!(trims.len(), 2);
    assert_eq!(trims[0].film, take.angles[0].file);
    assert!(near(trims[0].from, 4.0) && near(trims[0].to, 8.0));
    assert!(near(trims[1].from, 10.0) && near(trims[1].to, 12.0));
    // Joined through one concat list naming the pieces in order.
    let joins = fake.joins();
    assert_eq!(joins.len(), 1);
    assert!(joins[0].ends_with("Dream - take 01 - cut.parts/list.txt"));
    // The songs were laid under the joined cut.
    let sounded = fake.sounded();
    assert_eq!(sounded.len(), 1);
    assert_eq!(sounded[0].clips, plan.clips);
    assert!(near(sounded[0].seconds, 6.0));
    let mut want = b"Dream - take 01.mp4 4.000-8.000\nDream - take 01.mp4 10.000-12.000\n".to_vec();
    want.extend_from_slice(FAKE_SOUND);
    assert_eq!(std::fs::read(&file).unwrap(), want);
    // Nothing else is left beside it.
    assert!(!dir.path().join("Dream - take 01 - cut.parts").exists());
    assert!(!dir.path().join("Dream - take 01 - cut.making.mp4").exists());
    let p = progress.lock().unwrap().clone();
    assert_eq!(p.stage, Stage::Done(file.clone(), None));
    assert_eq!(p.done, 4);
    assert!((p.share() - 1.0).abs() < 1e-6);
    assert_eq!(p.text(), "Made Dream - take 01 - cut.mp4.");
    // The take is listed with its cut now.
    let listed = takes_of(&[dir.path().to_path_buf()], "Dream");
    assert_eq!(listed[0].cut, Some(file));
}

#[test]
fn music_that_cannot_be_added_leaves_a_silent_cut_and_a_failed_copy_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let take = take(dir.path(), false);
    let plan = plan(&take, "Dream", &score(), loud_only()).unwrap();
    let fake = FakeEncoders::default();
    fake.sound_fails(true);
    let progress = Mutex::new(Progress::default());
    let (file, note) = run(&fake, &plan, &progress, &Halt::default()).unwrap();
    assert!(note.unwrap().contains("disk is full"));
    assert!(!std::fs::read(&file).unwrap().ends_with(FAKE_SOUND));
    std::fs::remove_file(&file).unwrap();

    fake.cut_fails(true);
    let why = run(&fake, &plan, &progress, &Halt::default()).unwrap_err();
    assert!(why.contains("disk is full"));
    assert!(!file.exists());
    assert!(!dir.path().join("Dream - take 01 - cut.parts").exists());
    assert!(!dir.path().join("Dream - take 01 - cut.making.mp4").exists());
    // Nothing to cut is said, not attempted.
    let empty = Plan::default();
    assert!(run(&fake, &empty, &progress, &Halt::default()).is_err());
}

/// Waits up to five seconds for `ready`.
fn wait(mut ready: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    ready()
}

#[test]
fn a_cut_on_its_thread_reports_progress_and_can_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let take = take(dir.path(), true);
    let plan = plan(&take, "Dream", &score(), loud_only()).unwrap();
    let fake = FakeEncoders::default();
    fake.cut_stalls(true);
    let montage = Montage::start(Arc::new(fake.clone()), plan.clone()).unwrap();
    assert_eq!(montage.out, plan.out);
    assert!(wait(|| !fake.trims().is_empty()));
    let p = montage.progress();
    // Two pieces and the join; the film has its music, so nothing is laid under it.
    assert_eq!((p.of, p.pieces, p.stage.clone()), (3, 2, Stage::Copying));
    assert_eq!(p.text(), "Copying piece 1 of 2.");
    assert!(!p.stage.over());
    montage.cancel();
    assert!(wait(|| montage.over()));
    assert!(wait(|| montage.progress().stage == Stage::Cancelled));
    assert_eq!(montage.progress().text(), "The cut was cancelled.");
    assert!(!plan.out.exists());
    assert!(!dir.path().join("Dream - take 01 - cut.parts").exists());

    // Not stalled, the same cut runs to the end on its thread.
    fake.cut_stalls(false);
    let montage = Montage::start(Arc::new(fake.clone()), plan.clone()).unwrap();
    assert!(wait(|| montage.progress().stage.over()));
    assert_eq!(
        montage.progress().stage,
        Stage::Done(plan.out.clone(), None)
    );
    assert!(plan.out.is_file());
}

#[test]
fn progress_reads_for_a_person() {
    let p = |stage| Progress {
        done: 2,
        of: 4,
        pieces: 2,
        stage,
    };
    assert_eq!(p(Stage::Waiting).text(), "Starting the cut.");
    assert_eq!(p(Stage::Joining).text(), "Joining the pieces.");
    assert_eq!(p(Stage::AddingMusic).text(), "Adding the music.");
    assert!((p(Stage::Joining).share() - 0.5).abs() < 1e-6);
    assert_eq!(
        p(Stage::Failed("the disk is full".into())).text(),
        "The cut could not be made: the disk is full."
    );
    assert_eq!(
        p(Stage::Done("a/x.mp4".into(), Some("no songs".into()))).text(),
        "Made x.mp4, without its music: no songs."
    );
    assert!(Progress::default().share().abs() < 1e-6);
    assert!(Stage::Cancelled.over() && !Stage::Waiting.over());
}

/// A take of two cameras in `folder`: the show's camera (wide) and `Side`, whose film runs
/// `offset` seconds on from the show's camera's (lined up by the flash), the music starting
/// 2.3 s into the show's camera's film.
fn two_camera_take(folder: &Path, offset: f64) -> Take {
    let mut take = take(folder, false);
    let side = folder.join("Dream - take 01 - Side.mp4");
    std::fs::write(&side, b"side film").unwrap();
    take.angles.push(Angle {
        label: "Side".into(),
        file: side,
        wide: false,
        sync: Some(Sync {
            flash: Some(1.0 + offset),
            offset,
        }),
    });
    take.angles[0].sync = Some(Sync {
        flash: Some(1.0),
        offset: 0.0,
    });
    take
}

#[test]
fn two_cameras_are_cut_at_each_bar_plus_their_own_offset_on_their_own_keyframes() {
    let dir = tempfile::tempdir().unwrap();
    let take = two_camera_take(dir.path(), -0.4);
    let cut = plan(&take, "Dream", &score(), Choice::default()).unwrap();
    // The bars sit 2.3 s into the show's camera's film: quiet (wide), loud (side), loud and
    // quiet (wide), loud (side), quiet (wide).
    assert_eq!(cut.cameras, vec![0, 1, 0, 1, 0]);
    let froms: Vec<(f64, f64)> = cut.pieces.iter().map(|p| (p.from, p.to)).collect();
    let want = [
        (2.0, 4.4),
        // The side camera's bar starts at 4.3 on the show's camera's film: 3.9 on its own,
        // whose keyframe nearest that is 4.
        (4.0, 5.6),
        (6.0, 10.4),
        (10.0, 11.6),
        (12.0, 14.0),
    ];
    for ((from, to), (a, b)) in froms.iter().zip(want) {
        assert!(near(*from, a) && near(*to, b), "{froms:?}");
    }
    assert_eq!(cut.pieces[1].film, take.angles[1].file);
    // On the show's camera's film the pieces follow straight on: nothing twice, nothing
    // skipped at an angle change.
    let timeline = &cut.timeline;
    assert_eq!(timeline.len(), 5);
    assert!(near(timeline[0].0, 2.0) && near(timeline[4].1, 14.0));
    for pair in timeline.windows(2) {
        assert!(near(pair[0].1, pair[1].0), "{timeline:?}");
    }
    for (i, (piece, (from, _))) in cut.pieces.iter().zip(timeline).enumerate() {
        let offset = take.angles[cut.cameras[i]].offset();
        assert!(near(piece.from, from + offset));
        assert!(
            near(piece.from, piece.from.round()),
            "a keyframe: {piece:?}"
        );
    }
    assert!(near(cut.seconds(), 12.0));
    // The music under the side camera's piece is what the show's camera's film heard at the
    // same moment: the song runs on unbroken across the cuts.
    assert!(near(cut.clips[0].at, 0.3) && near(cut.clips[0].to, 2.1));
    assert!(near(cut.clips[1].at, 2.4) && near(cut.clips[1].from, 2.1));
    assert!(near(cut.clips[1].to, 3.7));
    for pair in cut.clips.windows(2) {
        assert!(near(pair[0].to, pair[1].from));
    }
    // Made: each piece is copied out of its own camera's film, where the plan says.
    let fake = FakeEncoders::default();
    run(
        &fake,
        &cut,
        &Mutex::new(Progress::default()),
        &Halt::default(),
    )
    .unwrap();
    let trims = fake.trims();
    assert_eq!(trims.len(), 5);
    assert_eq!(trims[1].film, take.angles[1].file);
    assert!(near(trims[1].from, 4.0) && near(trims[1].to, 5.6));
    assert!(near(trims[3].from, 10.0) && near(trims[3].to, 11.6));
}

#[test]
fn a_camera_that_started_first_is_cut_later_in_its_own_film_and_never_before_its_start() {
    let dir = tempfile::tempdir().unwrap();
    // The side camera was filming 1.6 s before the show's camera.
    let take = two_camera_take(dir.path(), 1.6);
    let cut = plan(&take, "Dream", &score(), Choice::default()).unwrap();
    // Its first bar (4.3 on the show's camera's film) is 5.9 on its own: from 6.
    assert!(near(cut.pieces[1].from, 6.0), "{:?}", cut.pieces);
    assert!(near(cut.timeline[1].0, 4.4));
    // Pieces planned before a film begins start at its first picture.
    let seg = |angle: usize, a: f64, b: f64| CutSegment {
        angle_index: angle,
        path: PathBuf::from(format!("cam{angle}.mp4")),
        in_secs: a,
        out_secs: b,
    };
    let out = snap_angles(&[seg(1, 0.0, 3.0)], &[0.0, -2.2], 1.0, 10.0);
    assert_eq!(out.len(), 1);
    assert!(near(out[0].0.in_secs, 0.0) && near(out[0].0.out_secs, 1.0));
    assert!(near((out[0].1).0, 2.2) && near((out[0].1).1, 3.2));
    // A film that ends sooner ends its piece there; a piece past the end of every film (of a
    // camera missing from the offsets, which has none) is dropped.
    let out = snap_angles(
        &[seg(1, 6.0, 12.0), seg(3, 12.0, 14.0)],
        &[0.0, -2.0],
        1.0,
        10.0,
    );
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(near(out[0].0.in_secs, 4.0) && near(out[0].0.out_secs, 8.0));
    assert!(near((out[0].1).0, 6.0) && near((out[0].1).1, 10.0));
}

#[test]
fn several_cameras_recorded_together_are_found_by_their_flash_and_cut_across() {
    use crate::recorder::tests::{by_hand, eventually, plan as record_plan, room, Cam, ROOMY};
    use crate::recorder::Recorder;
    use std::sync::atomic::AtomicU64;
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let main = Cam::new("show camera of a take to cut (montage test)");
    let side = Cam::new("side camera of a take to cut (montage test)");
    let streams = vec![("Side".to_string(), Some(Arc::clone(&side.stream)))];
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(record_plan(&[dir.path()], &free), by_hand()));
    rec.ask_flash(Instant::now());
    rec.feed(Some(Arc::clone(&main.stream)));
    main.show(room(50));
    side.show(room(50));
    assert!(eventually(|| {
        rec.feed_angles(&streams);
        rec.rolling()
    }));
    assert!(rec.flash_due(Instant::now()));
    std::thread::sleep(Duration::from_millis(100));
    main.show(room(240));
    std::thread::sleep(Duration::from_millis(200));
    side.show(room(240));
    std::thread::sleep(Duration::from_millis(200));
    main.show(room(50));
    side.show(room(50));
    std::thread::sleep(Duration::from_millis(300));
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll(Instant::now());
        outcome.is_some()
    }));
    let outcome = outcome.unwrap();
    let film = outcome.files[0].clone();
    // The music sat in the show's camera's film from its start.
    BeatMap {
        spans: vec![Span {
            music: 0.0,
            film: 0.0,
            seconds: 60.0,
        }],
        clips: Vec::new(),
        sound: true,
        seconds: 60.0,
    }
    .write(&film)
    .unwrap();
    let take = takes_of(&[dir.path().to_path_buf()], "Dream").remove(0);
    assert_eq!(take.name(), "Take 01 (2 cameras)");
    let main_sync = take.angles[0].sync.unwrap();
    let side_sync = take.angles[1].sync.unwrap();
    assert_eq!(take.angles[1].label, "Side");
    assert!(main_sync.flash.is_some() && side_sync.flash.is_some());
    // The side camera saw the flash later than the show's camera did.
    assert!(side_sync.offset > main_sync.offset - 0.25, "{side_sync:?}");
    let cut = plan(&take, "Dream", &score(), Choice::default()).unwrap();
    assert!(cut.cameras.contains(&1), "{:?}", cut.cameras);
    for (i, piece) in cut.pieces.iter().enumerate() {
        let offset = take.angles[cut.cameras[i]].offset();
        // Trimmed at the bar plus its camera's offset, on a keyframe of its own film.
        assert!(near(piece.from, cut.timeline[i].0 + offset), "{piece:?}");
        assert!(near(piece.from, piece.from.round()), "{piece:?}");
        assert_eq!(piece.film, take.angles[cut.cameras[i]].file);
    }
    let made = FakeEncoders::default();
    run(
        &made,
        &cut,
        &Mutex::new(Progress::default()),
        &Halt::default(),
    )
    .unwrap();
    let side_trims: Vec<_> = made
        .trims()
        .into_iter()
        .filter(|t| t.film == take.angles[1].file)
        .collect();
    assert!(!side_trims.is_empty());
}
