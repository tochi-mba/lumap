//! A film that takes long to finish and a disk that stopped answering, told apart: the recorder
//! with its real thread, encoders whose copy of the film can be held up, and a clock of the
//! test's own, so a minute of finishing takes no minute.

#![allow(clippy::unwrap_used)]

use super::alive::{room_for, Alive};
use super::finish::Keep;
use super::mark::FileMark;
use super::sound_tests::{filmed_by, music};
use super::tests::{eventually, plan, room, Cam, ROOMY};
use super::*;
use crate::record::{Clip, FakeEncoders, Sink, FAKE_SOUND};
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
use std::time::SystemTime;

/// Fake encoders whose [`Encoders::tidy`] can be held up, and made to write a byte more of its
/// copy while it is, as a slow disk lets ffmpeg.
#[derive(Clone, Default)]
struct SlowCopy {
    fake: FakeEncoders,
    /// Holds up only the films with this in their name.
    only: &'static str,
    held: Arc<AtomicBool>,
    entered: Arc<AtomicBool>,
    grow: Arc<AtomicBool>,
}

impl SlowCopy {
    fn held(only: &'static str) -> Self {
        let slow = Self {
            only,
            ..Self::default()
        };
        slow.held.store(true, Ordering::Release);
        slow
    }

    /// Waits until the copy is being made.
    fn is_copying(&self) -> bool {
        eventually(|| self.entered.load(Ordering::Acquire))
    }
}

impl Encoders for SlowCopy {
    fn start(&self, size: (u32, u32), title: &str, out: &Path) -> Result<Box<dyn Sink>, String> {
        self.fake.start(size, title, out)
    }

    fn tidy(&self, part: &Path, done: &Path) -> Result<(), String> {
        if part.to_string_lossy().contains(self.only) {
            self.entered.store(true, Ordering::Release);
            // Held for half a minute at most, so a test that goes wrong ends.
            let deadline = Instant::now() + Duration::from_secs(30);
            while self.held.load(Ordering::Acquire) && Instant::now() < deadline {
                if self.grow.swap(false, Ordering::AcqRel) {
                    let mut copy = std::fs::File::options().append(true).open(done).unwrap();
                    copy.write_all(&[0]).unwrap();
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        self.fake.tidy(part, done)
    }

    fn sound(
        &self,
        film: &Path,
        clips: &[Clip],
        seconds: f64,
        out: &Path,
        halt: &Halt,
    ) -> Result<(), String> {
        self.fake.sound(film, clips, seconds, out, halt)
    }

    fn trim(&self, film: &Path, from: f64, to: f64, out: &Path, halt: &Halt) -> Result<(), String> {
        self.fake.trim(film, from, to, out, halt)
    }

    fn join(&self, list: &Path, out: &Path, halt: &Halt) -> Result<(), String> {
        self.fake.join(list, out, halt)
    }
}

/// Every file in `dir`, by name, with what is in it (nothing for a mark: one that is held cannot
/// be read on Windows).
fn held_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let is_mark = name.ends_with(super::mark::MARK_SUFFIX);
            let bytes = if is_mark {
                Vec::new()
            } else {
                std::fs::read(&path).unwrap()
            };
            (name, bytes)
        })
        .collect()
}

/// Polls once a second from `start` until `seconds` later, or until the recording is over: only
/// time in which somebody looks counts as quiet.
fn poll_through(rec: &mut Recorder, start: Instant, seconds: u64) -> Option<Outcome> {
    (0..=seconds).find_map(|s| rec.poll_with(start + Duration::from_secs(s), music))
}

/// What the show's camera's writer shares with the recorder.
fn shared(rec: &Recorder) -> Arc<Shared> {
    Arc::clone(&rec.job.as_ref().unwrap().shared)
}

#[test]
fn a_film_that_takes_a_minute_to_finish_gets_its_music_and_no_disk_is_blamed() {
    let dir = tempfile::tempdir().unwrap();
    let slow = SlowCopy::held("");
    let mut rec = filmed_by(
        Recorder::new(Arc::new(slow.clone())),
        dir.path(),
        &slow.fake,
        "camera for a long film (record test)",
    );
    assert!(slow.is_copying());
    let music = music();
    let start = Instant::now();
    assert!(rec.poll_with(start, || music.clone()).is_none());
    let alive = Arc::clone(&shared(&rec).alive);
    // A little more of the film is copied every ten seconds, for four times as long as a disk
    // that shows nothing is given.
    let mut now = start;
    for _ in 0..6 {
        let given = alive.given();
        // Again until it is seen: whoever looks at the copy may only just have begun.
        assert!(eventually(|| {
            slow.grow.store(true, Ordering::Release);
            alive.given() > given
        }));
        for _ in 0..10 {
            now += Duration::from_secs(1);
            assert!(rec.poll_with(now, || music.clone()).is_none());
        }
        assert_eq!(rec.phase(), Phase::Finishing);
        assert_eq!(rec.view().pill().as_deref(), Some("REC finishing"));
    }
    assert!(now >= start + HANG * 4);
    slow.held.store(false, Ordering::Release);
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll_with(now, || music.clone());
        outcome.is_some()
    }));
    let outcome = outcome.unwrap();
    assert_eq!(outcome.problem, None);
    assert_eq!(outcome.sound, Sound::Added);
    assert!(outcome.notes.is_empty(), "{:?}", outcome.notes);
    assert_eq!(slow.fake.kills(), 0);
    let film = dir.path().join("Dream - take 01.mp4");
    assert_eq!(outcome.files, vec![film.clone()]);
    assert!(std::fs::read(&film).unwrap().ends_with(FAKE_SOUND));
    // The film and its beat map: no part file and no mark.
    assert_eq!(held_in(dir.path()).len(), 2);
}

#[test]
fn a_disk_that_never_answers_again_is_said_once_and_nothing_is_touched_afterwards() {
    // When the disk answers after all, the copy has failed, or it is whole.
    for fails in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let slow = SlowCopy::held("");
        slow.fake.tidy_fails(fails);
        let kept = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&kept);
        let keep: Keep = Arc::new(move |_: &Path, _: &[u8]| {
            count.fetch_add(1, Ordering::AcqRel);
            Ok(())
        });
        let mut rec = filmed_by(
            Recorder::new(Arc::new(slow.clone())).with_keep(keep),
            dir.path(),
            &slow.fake,
            &format!("camera for a dead disk, fails {fails} (record test)"),
        );
        assert!(slow.is_copying());
        let music = music();
        let start = Instant::now();
        // A second short of it, it may still be a slow one.
        assert!(poll_through(&mut rec, start, HANG.as_secs() - 1).is_none());
        assert_eq!(rec.phase(), Phase::Finishing);
        let writer = shared(&rec);
        let before = held_in(dir.path());
        let part = "Dream - take 01.recording.mp4";
        assert!(!before[part].is_empty());

        let outcome = rec.poll_with(start + HANG, || music.clone()).unwrap();
        assert_eq!(
            outcome.problem.as_deref(),
            Some("its disk stopped answering before the film was finished")
        );
        // The film is named as it is on the disk, and said to play.
        assert_eq!(outcome.files, vec![dir.path().join(part)]);
        let summary = outcome.summary();
        assert!(summary.contains(part), "{summary}");
        assert!(summary.contains("plays as it is"), "{summary}");
        assert_eq!(
            outcome.sound,
            Sound::Failed("its disk stopped answering".into())
        );
        assert!(rec.poll_with(start + HANG * 9, || music.clone()).is_none());
        assert_eq!(rec.phase(), Phase::Off, "said once");
        assert_eq!(held_in(dir.path()), before);

        // The disk answers again. The writer's thread comes back and ends; it removes, renames
        // and writes nothing. Only the copy ffmpeg was making is there.
        slow.held.store(false, Ordering::Release);
        assert!(eventually(|| Arc::strong_count(&writer) == 1));
        let mut want = before.clone();
        if !fails {
            want.insert("Dream - take 01.mp4".into(), before[part].clone());
        }
        assert_eq!(held_in(dir.path()), want);
        assert!(slow.fake.sounded().is_empty());
        assert_eq!(kept.load(Ordering::Acquire), 0);
    }
}

#[test]
fn another_cameras_film_that_a_dead_disk_kept_from_being_finished_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let slow = SlowCopy::held("Side");
    let free = Arc::new(AtomicU64::new(ROOMY));
    let main = Cam::new("show camera beside a dead disk (record test)");
    let side = Cam::new("side camera on a dead disk (record test)");
    let streams = vec![("Side".to_string(), Some(Arc::clone(&side.stream)))];
    let mut rec = Recorder::new(Arc::new(slow.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), By::Hand));
    rec.feed(Some(Arc::clone(&main.stream)));
    main.show(room(60));
    side.show(room(60));
    let part = dir.path().join("Dream - take 01 - Side.recording.mp4");
    assert!(eventually(|| {
        rec.feed_angles(&streams);
        slow.fake.written().iter().any(|w| w.out == part)
    }));
    assert!(rec.stop(Duration::ZERO, Instant::now()));
    assert!(slow.is_copying());
    // The show's camera's own film is finished meanwhile.
    let own = shared(&rec);
    assert!(eventually(|| lock(&own.report).outcome.is_some()));
    let start = Instant::now();
    assert!(rec.poll_with(start, music).is_none());
    let outcome = poll_through(&mut rec, start, HANG.as_secs()).unwrap();
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
    assert_eq!(outcome.problem, None, "the show's camera's film is whole");
    assert!(outcome.angles.is_empty());
    let said = "The film of Side is not finished: its disk stopped answering before the film was \
                finished. It plays as it is, as Dream - take 01 - Side.recording.mp4.";
    assert!(
        outcome.notes.iter().any(|n| n == said),
        "{:?}",
        outcome.notes
    );
    assert_eq!(
        outcome.sound,
        Sound::Failed("its disk stopped answering".into())
    );
    assert!(slow.fake.sounded().is_empty() && part.is_file());
    slow.held.store(false, Ordering::Release);
}

#[test]
fn a_computer_that_slept_while_a_film_was_finished_blames_no_disk() {
    let dir = tempfile::tempdir().unwrap();
    let slow = SlowCopy::held("");
    let mut rec = filmed_by(
        Recorder::new(Arc::new(slow.clone())),
        dir.path(),
        &slow.fake,
        "camera for a computer that sleeps (record test)",
    );
    assert!(slow.is_copying());
    let start = Instant::now();
    assert!(poll_through(&mut rec, start, 2).is_none());
    // Its lid was shut for the night. The writer slept too, and has shown no sign since.
    let woke = start + Duration::from_hours(8);
    assert!(rec.poll_with(woke, music).is_none());
    slow.held.store(false, Ordering::Release);
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll_with(woke, music);
        outcome.is_some()
    }));
    let outcome = outcome.unwrap();
    assert_eq!(outcome.problem, None);
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
}

#[test]
fn an_encoder_started_long_after_the_stop_gets_its_time_and_one_not_freed_is_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let sink = fake.start((2, 2), "Dream", &dir.path().join("a")).unwrap();
    let shared = Shared::default();
    let mut vital = Vital::default();
    let stop = Instant::now();
    *lock(&shared.stop_at) = Some(stop);
    // Told to stop while it finished an earlier film: its own file is open only now.
    let opened = stop + HANG * 2;
    *lock(&shared.killer) = Some((opened, sink.killer()));
    assert!(shared.alive.step());
    vital.look(&shared, opened + Duration::from_secs(1));
    assert!(!vital.killed() && fake.kills() == 0);
    vital.look(&shared, opened + HANG);
    assert!(vital.killed() && !vital.dead());
    // Ending the encoder does not free it: it is ended once, and given up as long after.
    for s in 1..HANG.as_secs() {
        vital.look(&shared, opened + HANG + Duration::from_secs(s));
        assert!(!vital.dead());
    }
    vital.look(&shared, opened + HANG * 2);
    assert!(vital.dead() && shared.alive.given_up());
    assert_eq!(fake.kills(), 1);
    assert!(!shared.alive.step(), "it takes no further step");
}

#[test]
fn a_copy_that_is_all_there_gets_the_time_to_be_put_in_order_and_no_more() {
    let whole = 40_000_000;
    assert_eq!(room_for(whole, whole / 2), Duration::ZERO);
    let room = room_for(whole, whole - 1_000_000);
    assert_eq!(room, Duration::from_secs(20));
    let alive = Alive::default();
    assert!(alive.step());
    alive.wrote(1, room);
    let given = alive.given();
    assert!(!alive.give_up(given, HANG + Duration::from_secs(19)));
    // A sign given since the recorder looked counts.
    assert!(!alive.give_up(given - 1, HANG * 9));
    assert!(alive.give_up(given, HANG + room));
    // A copy that is seen to grow afterwards does not bring it back.
    alive.wrote(1, room);
    assert!(alive.given_up() && !alive.step());
}

#[test]
fn a_writer_that_was_given_up_finishes_no_earlier_film_either() {
    let dir = tempfile::tempdir().unwrap();
    super::mark::needs_made_times(dir.path());
    let part = dir.path().join("Dream - take 01.recording.mp4");
    std::fs::write(&part, b"film").unwrap();
    drop(FileMark::put(&part).unwrap());
    let before = held_in(dir.path());
    let fake = FakeEncoders::default();
    let later = SystemTime::now() + Duration::from_mins(2);
    let alive = Arc::new(Alive::default());
    assert!(alive.give_up(0, HANG));
    let left = files::leftovers(&fake, &alive, dir.path(), later);
    assert_eq!(left, files::Leftovers::default());
    let done = dir.path().join("Dream - take 01.mp4");
    assert_eq!(files::finish(&fake, &alive, &part, &done), None);
    assert_eq!(held_in(dir.path()), before);
    // One that was not finishes it.
    let left = files::leftovers(&fake, &Arc::default(), dir.path(), later);
    assert_eq!(left.finished, 1);
}
