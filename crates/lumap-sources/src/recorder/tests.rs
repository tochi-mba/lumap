//! The recorder against a camera whose picture the test sets and encoders that note every
//! frame: the writer with a clock of the test's own, the recorder with its real thread.

#![allow(clippy::unwrap_used)]

use super::files::{Plan, Space, FLOOR, LOW};
use super::mark::FileMark;
use super::writer::{fitted, lock, Shared, Writer};
use super::*;
use crate::live_input::camera::{CameraBackend, CameraInfo, CaptureSettings, FakeCamera};
use crate::record::FakeEncoders;
use crate::Frame;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

const W: u32 = 64;
const H: u32 = 36;
pub(super) const ROOMY: u64 = 100 * 1024 * 1024 * 1024;

/// A lit room, `v` bright.
pub(super) fn room(v: u8) -> Frame {
    Frame::solid(W, H, [v, v, v, 255])
}

/// What a phone sends while it is locked or connecting: a small drawing on black.
fn sign() -> Frame {
    Frame::from_fn(W, H, |x, y| {
        if (28..36).contains(&x) && (16..20).contains(&y) {
            [255; 4]
        } else {
            [0, 0, 0, 255]
        }
    })
}

/// A camera whose picture the test sets.
pub(super) struct Cam {
    shown: Arc<Mutex<Frame>>,
    cameras: FakeCamera,
    pub(super) stream: Arc<dyn CameraStream>,
}

impl Cam {
    /// Running cameras are shared by name across the whole process: each test names its own.
    pub(super) fn new(name: &str) -> Self {
        let shown = Arc::new(Mutex::new(Frame::solid(W, H, [0, 0, 0, 255])));
        let source = Arc::clone(&shown);
        let cameras = FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(move |_| source.lock().unwrap().clone()),
        );
        let stream = cameras.open(name, &CaptureSettings::default()).unwrap();
        Self {
            shown,
            cameras,
            stream,
        }
    }

    /// The camera's next picture.
    pub(super) fn show(&self, picture: Frame) {
        *self.shown.lock().unwrap() = picture;
        self.cameras.advance();
    }
}

/// A plan that records into `folders`, on a disk with `free` bytes left.
pub(super) fn plan(folders: &[&Path], free: &Arc<AtomicU64>) -> Plan {
    let free = Arc::clone(free);
    let space: Space = Arc::new(move |_| Some(free.load(Ordering::Acquire)));
    Plan {
        show: "Dream".into(),
        folders: folders.iter().map(|f| f.to_path_buf()).collect(),
        space,
        crop: None,
    }
}

/// A writer with a clock of the test's own.
struct Rig {
    fake: FakeEncoders,
    shared: Arc<Shared>,
    writer: Writer,
    t0: Instant,
    clock_now: Arc<Mutex<Instant>>,
    /// The time of the last round, in milliseconds.
    now: u64,
    free: Arc<AtomicU64>,
}

impl Rig {
    fn new(folders: &[&Path]) -> Self {
        let fake = FakeEncoders::default();
        let shared = Arc::new(Shared::default());
        let free = Arc::new(AtomicU64::new(ROOMY));
        let t0 = Instant::now();
        let clock_now = Arc::new(Mutex::new(t0));
        let clock_ref = Arc::clone(&clock_now);
        let writer = Writer::with_clock(
            Arc::new(fake.clone()),
            plan(folders, &free),
            Arc::clone(&shared),
            Arc::new(move || *lock(&clock_ref)),
        );
        Self {
            fake,
            shared,
            writer,
            t0,
            clock_now,
            now: 0,
            free,
        }
    }

    fn at(&self, ms: u64) -> Instant {
        self.t0 + Duration::from_millis(ms)
    }

    /// The camera's stream as the app hands it over.
    fn feed(&self, stream: Option<&Arc<dyn CameraStream>>) {
        *lock(&self.shared.stream) = stream.cloned();
    }

    /// Rounds at `ms` until the writer has nothing more to do at that time. False once the
    /// recording is over.
    fn run(&mut self, ms: u64) -> bool {
        self.now = ms;
        let now = self.at(ms);
        *lock(&self.clock_now) = now;
        loop {
            match self.writer.step(now) {
                None => return false,
                Some(wait) if !wait.is_zero() => return true,
                Some(_) => {}
            }
        }
    }

    /// A round every fiftieth of a second from the last one to `ms`, the way the thread runs
    /// when nothing holds it up. False once the recording is over.
    fn walk(&mut self, ms: u64) -> bool {
        while self.now < ms {
            if !self.run((self.now + 20).min(ms)) {
                return false;
            }
        }
        true
    }

    fn stop_at(&self, ms: u64) {
        *lock(&self.shared.stop_at) = Some(self.at(ms));
    }

    fn outcome(&self) -> Outcome {
        lock(&self.shared.report).outcome.clone().unwrap()
    }
}

#[test]
fn the_film_starts_with_the_first_picture_of_the_room_and_runs_at_thirty_a_second() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera for the first picture (record test)");
    let mut rig = Rig::new(&[dir.path()]);
    // No camera yet, then a phone that is still connecting: nothing is written, no file made.
    assert!(rig.run(0));
    rig.feed(Some(&cam.stream));
    cam.show(sign());
    assert!(rig.run(500));
    cam.show(Frame::solid(W, H, [0, 0, 0, 255]));
    assert!(rig.run(900));
    assert!(rig.fake.starts().is_empty() && lock(&rig.shared.report).file.is_none());
    // The room: the film starts here, with this picture.
    cam.show(room(90));
    assert!(rig.run(1000));
    assert_eq!(rig.fake.frames(), 1);
    let part = dir.path().join("Dream - take 01.recording.mp4");
    assert_eq!(rig.fake.starts(), vec![part.clone()]);
    assert_eq!(
        lock(&rig.shared.report).file,
        Some(dir.path().join("Dream - take 01.mp4"))
    );
    // A slot every thirtieth of a second, whatever the camera's own pace: its newest picture,
    // repeated while it has nothing new.
    assert!(rig.run(1033));
    assert_eq!(rig.fake.frames(), 1);
    assert!(rig.run(1034));
    assert_eq!(rig.fake.frames(), 2);
    assert!(rig.run(2000));
    assert_eq!(rig.fake.frames(), 31);
    cam.show(room(200));
    assert!(rig.walk(11_000));
    let written = rig.fake.written();
    assert_eq!(written.len(), 301);
    assert_eq!((written[30].first[0], written[31].first[0]), (90, 200));
    assert!(written.iter().all(|f| f.size == (W, H) && f.out == part));
    assert_eq!(lock(&rig.shared.report).frames, 301);
}

#[test]
fn a_camera_that_drops_out_is_held_and_counted_and_the_one_that_comes_back_is_followed() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera that drops out (record test)");
    let mut rig = Rig::new(&[dir.path()]);
    rig.feed(Some(&cam.stream));
    cam.show(room(90));
    assert!(rig.run(0));
    assert!(rig.run(1000));
    // The camera is down for two seconds: the film runs on with the last picture.
    rig.feed(None);
    assert!(rig.run(3000));
    assert_eq!(rig.fake.frames(), 91);
    assert_eq!(rig.fake.written()[90].first[0], 90);
    // It comes back as a new stream, smaller: its picture is fitted into the film's size.
    let back = Cam::new("camera that came back (record test)");
    *back.shown.lock().unwrap() = Frame::solid(32, 18, [200, 200, 200, 255]);
    back.cameras.advance();
    rig.feed(Some(&back.stream));
    assert!(rig.run(4000));
    let last = rig.fake.written().pop().unwrap();
    assert_eq!((last.size, last.centre[0]), ((W, H), 200));
    // A phone that locks sends its sign: that is what the film shows, and it is counted too.
    back.show(sign());
    assert!(rig.run(5000));
    let last = rig.fake.written().pop().unwrap();
    assert_eq!((last.first[0], last.centre[0]), (0, 255));
    // A stream that has ended is no camera either.
    back.show(room(120));
    assert!(rig.run(5500));
    back.cameras.fail("unplugged");
    assert!(rig.run(6500));
    rig.stop_at(6500);
    assert!(!rig.run(6500));
    let outcome = rig.outcome();
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
    // Two seconds down, one of the sign, one ended: four of six and a half.
    assert!((outcome.seconds - 6.5).abs() < 0.1, "{outcome:?}");
    assert!((outcome.no_picture - 4.0).abs() < 0.2, "{outcome:?}");
    assert!(outcome.summary().contains("no picture for 0:04"));
}

/// `ms` more of film, with a new picture every fiftieth of a second.
fn alive(rig: &mut Rig, cam: &Cam, ms: u64) {
    let until = rig.now + ms;
    while rig.now < until {
        cam.show(room(60 + (rig.now / 20 % 100) as u8));
        assert!(rig.run(rig.now + 20));
    }
}

#[test]
fn a_camera_that_freezes_for_five_seconds_is_told_of_while_it_does_and_afterwards() {
    // A phone's webcam app that froze repeats its picture; a stream that hangs sends no more.
    for repeats in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let cam = Cam::new(&format!(
            "camera that freezes, repeats {repeats} (record test)"
        ));
        let mut rig = Rig::new(&[dir.path()]);
        rig.feed(Some(&cam.stream));
        cam.show(room(200));
        assert!(rig.run(0));
        alive(&mut rig, &cam, 12_000);
        assert_eq!(lock(&rig.shared.report).trouble, None);
        cam.show(room(210));
        for _ in 0..250 {
            if repeats {
                cam.show(room(210));
            }
            assert!(rig.run(rig.now + 20));
        }
        // While it lasts: the pill has it from this.
        assert_eq!(lock(&rig.shared.report).trouble, Some(Trouble::Stuck));
        alive(&mut rig, &cam, 2000);
        assert_eq!(lock(&rig.shared.report).trouble, None);
        rig.stop_at(rig.now);
        assert!(!rig.run(rig.now));
        let outcome = rig.outcome();
        assert_eq!(outcome.marks.len(), 1, "{outcome:?}");
        assert!(outcome.no_picture < 0.1 && outcome.missing < 0.1);
        assert_eq!(
            outcome.summary(),
            "Recorded 0:19 to Dream - take 01.mp4. The picture was stuck for 0:05, at 0:12 in \
             the film."
        );
    }
}

#[test]
fn a_camera_that_is_known_not_to_see_the_wall_is_in_the_pill() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera turned to the door (record test)");
    let mut rig = Rig::new(&[dir.path()]);
    rig.feed(Some(&cam.stream));
    cam.show(room(200));
    assert!(rig.run(0));
    rig.shared.off_wall.store(true, Ordering::Relaxed);
    alive(&mut rig, &cam, 2000);
    let trouble = lock(&rig.shared.report).trouble;
    assert_eq!(trouble, Some(Trouble::NotWall));
    let view = View {
        phase: Phase::Recording,
        seconds: 724.0,
        trouble,
        ..View::default()
    };
    assert_eq!(view.pill().as_deref(), Some("REC 12:04, not the wall"));
    assert!(
        view.warns()
            && view
                .warning()
                .is_some_and(|w| w.contains("Turn it to the wall"))
    );
}

#[test]
fn falling_behind_costs_slots_that_are_counted_and_never_a_backlog() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera for a slow encoder (record test)");
    let mut rig = Rig::new(&[dir.path()]);
    rig.feed(Some(&cam.stream));
    cam.show(room(90));
    assert!(rig.run(0));
    // A short stall (half a second) is made up with repeats, a few a round.
    assert!(rig.writer.step(rig.at(500)).is_some_and(|w| w.is_zero()));
    assert_eq!(rig.fake.frames(), 5);
    assert!(rig.run(500));
    assert_eq!(rig.fake.frames(), 16);
    // Five seconds stuck in the encoder: the film skips to now instead of running behind.
    cam.show(room(200));
    assert!(rig.run(5500));
    assert_eq!(rig.fake.frames(), 17);
    assert_eq!(rig.fake.written().pop().unwrap().first[0], 200);
    assert!(rig.run(6500));
    assert_eq!(rig.fake.frames(), 47);
    rig.stop_at(6500);
    assert!(!rig.run(6500));
    let outcome = rig.outcome();
    assert!((outcome.missing - 149.0 / 30.0).abs() < 0.01, "{outcome:?}");
    assert!((outcome.seconds - 47.0 / 30.0).abs() < 0.01);
    assert!(outcome.summary().contains("0:05 is missing"));
    // The film knows when it began, how long it is and what it left out: the music is laid
    // under it by that.
    let takes = lock(&rig.shared.report).takes.clone();
    assert_eq!(takes.len(), 1);
    assert_eq!(takes[0].file, dir.path().join("Dream - take 01.mp4"));
    assert_eq!(takes[0].t0, rig.at(0));
    assert!((takes[0].seconds - 47.0 / 30.0).abs() < 1e-9);
    assert_eq!(takes[0].gaps.len(), 1);
    let (at, len) = takes[0].gaps[0];
    assert!((at - 16.0 / 30.0).abs() < 1e-9 && (len - 149.0 / 30.0).abs() < 1e-9);
}

#[test]
fn a_disk_that_fills_moves_the_recording_on_once_and_then_ends_it() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (dir.path().join("show"), dir.path().join("videos"));
    let cam = Cam::new("camera for a full disk (record test)");
    let mut rig = Rig::new(&[&first, &second]);
    rig.fake.doom(1, 10);
    rig.feed(Some(&cam.stream));
    cam.show(room(90));
    assert!(rig.run(0));
    // The tenth of a second it fails in, the film goes on in the next folder.
    assert!(rig.run(1000));
    let starts = rig.fake.starts();
    assert_eq!(starts.len(), 2);
    assert!(starts[0].starts_with(&first) && starts[1].starts_with(&second));
    assert!(first.join("Dream - take 01.mp4").is_file());
    assert_eq!(
        lock(&rig.shared.report).file,
        Some(second.join("Dream - take 01.mp4"))
    );
    assert!(rig.run(2000));
    // It fails there too: that is the end, with both files kept and the reason said.
    rig.fake.doom(1, 0);
    let more = Cam::new("camera for a full disk, later (record test)");
    more.show(room(90));
    let mut again = Rig::new(&[&first, &second]);
    again.fake.doom(2, 5);
    again.feed(Some(&more.stream));
    assert!(again.run(0));
    // It starts afresh in the second folder, and fails there five pictures later.
    assert!(again.run(1000));
    assert!(!again.run(2000));
    let outcome = again.outcome();
    assert_eq!(outcome.problem.as_deref(), Some("the disk is full"));
    assert_eq!(outcome.files.len(), 2);
    assert!(outcome.files.iter().all(|f| f.is_file()));
    assert!(outcome.notes[0].contains("videos") && outcome.notes[0].contains("disk is full"));
    let summary = outcome.summary();
    assert!(summary.contains("and 1 more file") && summary.contains("stopped early"));
    // The first recording was only asked to stop: no problem, one note about the move.
    rig.stop_at(2000);
    assert!(!rig.run(2000));
    let outcome = rig.outcome();
    assert_eq!((outcome.problem, outcome.files.len()), (None, 2));
    assert_eq!(outcome.notes.len(), 1);
}

#[test]
fn a_disk_that_is_almost_full_is_never_filled() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera for a nearly full disk (record test)");
    // No room to begin with: no file is made, and that is why.
    let mut none = Rig::new(&[dir.path()]);
    none.free.store(FLOOR - 1, Ordering::Release);
    none.feed(Some(&cam.stream));
    cam.show(room(90));
    assert!(!none.run(0));
    let outcome = none.outcome();
    assert!(outcome.files.is_empty());
    assert!(outcome
        .problem
        .as_deref()
        .is_some_and(|why| why.contains("almost full")));
    assert!(outcome.summary().starts_with("Could not record"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    // Room at first. As it runs out the recorder says so, then stops with the file whole.
    let mut rig = Rig::new(&[dir.path()]);
    rig.feed(Some(&cam.stream));
    assert!(rig.run(0));
    assert!(rig.run(2500));
    assert_eq!(lock(&rig.shared.report).low_space, None);
    rig.free.store(LOW - 1, Ordering::Release);
    assert!(rig.run(5000));
    assert_eq!(lock(&rig.shared.report).low_space, Some(LOW - 1));
    rig.free.store(FLOOR - 1, Ordering::Release);
    assert!(!rig.run(8000));
    let outcome = rig.outcome();
    assert_eq!(outcome.problem.as_deref(), Some("the disk is almost full"));
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
    assert!(outcome.files[0].is_file());
    assert_eq!(rig.fake.finished(), 1);
}

#[test]
fn stopping_finishes_the_file_and_stopping_before_any_picture_leaves_none() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera for a stop (record test)");
    let mut rig = Rig::new(&[dir.path()]);
    rig.feed(Some(&cam.stream));
    cam.show(room(90));
    assert!(rig.run(0));
    // Asked to stop two and a half seconds from now: it films until then.
    rig.stop_at(3500);
    assert!(rig.walk(1700));
    // The room moves: one picture for three seconds and more would be a stuck camera.
    cam.show(room(91));
    assert!(rig.walk(3400));
    assert!(!rig.run(3500));
    assert!(rig.writer.step(rig.at(9000)).is_none());
    let outcome = rig.outcome();
    let done = dir.path().join("Dream - take 01.mp4");
    assert_eq!(
        (outcome.files.clone(), outcome.problem.clone()),
        (vec![done.clone()], None)
    );
    assert!((outcome.seconds - 3.5).abs() < 0.1);
    assert!(done.is_file() && !dir.path().join("Dream - take 01.recording.mp4").exists());
    assert_eq!((rig.fake.finished(), rig.fake.kills()), (1, 0));
    assert_eq!(outcome.summary(), "Recorded 0:04 to Dream - take 01.mp4.");
    // A phone that never showed the room: nothing recorded, and it says so.
    let locked = Cam::new("camera that stays locked (record test)");
    let mut rig = Rig::new(&[dir.path()]);
    rig.feed(Some(&locked.stream));
    locked.show(sign());
    assert!(rig.run(0));
    assert!(rig.run(20_000));
    rig.stop_at(20_000);
    assert!(!rig.run(20_000));
    let outcome = rig.outcome();
    assert!(outcome.files.is_empty() && outcome.problem.is_none());
    assert_eq!(
        outcome.summary(),
        "Nothing was recorded: the camera sent no picture."
    );
    assert_eq!(rig.fake.starts().len(), 0);
}

#[test]
fn nowhere_to_record_and_nothing_to_record_with_are_said() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera with nowhere to record (record test)");
    cam.show(room(90));
    let mut rig = Rig::new(&[]);
    rig.feed(Some(&cam.stream));
    assert!(!rig.run(0));
    assert!(rig
        .outcome()
        .problem
        .is_some_and(|why| why.contains("no folder")));
    // A folder that cannot be made, then encoders that cannot start: the last reason is
    // given, and no empty file is left behind.
    std::fs::write(dir.path().join("a file"), b"x").unwrap();
    let (blocked, good) = (
        dir.path().join("a file").join("in"),
        dir.path().join("good"),
    );
    let mut rig = Rig::new(&[&blocked, &good]);
    rig.fake.refuse(1);
    rig.feed(Some(&cam.stream));
    assert!(!rig.run(0));
    let why = rig.outcome().problem.unwrap();
    assert!(
        why.contains("cannot write video") && why.contains("good"),
        "{why}"
    );
    assert_eq!(std::fs::read_dir(&good).unwrap().count(), 0);
}

/// Every file in `dir`, by name, with what is in it.
fn held_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            // A mark that is held cannot be read on Windows, and says nothing here.
            let bytes = if name.ends_with(".lumap-mark") {
                Vec::new()
            } else {
                std::fs::read(&p).unwrap()
            };
            (name, bytes)
        })
        .collect();
    files.sort();
    files
}

/// Makes every file of `dir` two hours old.
fn age(dir: &Path) {
    let then = SystemTime::now() - Duration::from_hours(2);
    for entry in std::fs::read_dir(dir).unwrap() {
        let file = std::fs::File::options()
            .write(true)
            .open(entry.unwrap().path())
            .unwrap();
        file.set_modified(then).unwrap();
    }
}

#[test]
fn a_new_recording_finishes_only_what_lumap_left_and_touches_nobody_elses_film() {
    let dir = tempfile::tempdir().unwrap();
    let cam = Cam::new("camera over a folder of films (record test)");
    cam.show(room(90));
    // lumap stops under a recording: its writer goes without finishing the film.
    let mut crashed = Rig::new(&[dir.path()]);
    crashed.feed(Some(&cam.stream));
    assert!(crashed.run(0));
    assert!(crashed.run(1000));
    let film = vec![1; crashed.fake.frames()];
    assert!(film.len() > 1);
    drop(crashed);
    let put = |name: &str| std::fs::write(dir.path().join(name), name).unwrap();
    // A person's own films, one of them named as an older lumap named a take it was filming.
    let own = [
        "something.recording.mp4",
        "something.sound.tmp",
        "Dream - take 02.recording.mp4",
        // Clips on their way off a camera's card, as they are named now and were before.
        "Dream - take 03 - Side card.card.tmp",
        "Dream - take 03 - Side card.recording.mp4",
    ];
    for name in own {
        put(name);
    }
    // The music was being laid under a film.
    put("Dream - take 04.mp4");
    put("Dream - take 04.sound.tmp");
    drop(FileMark::put(&dir.path().join("Dream - take 04.sound.tmp")).unwrap());
    // Another lumap films here, onto a disk that has not answered for two hours.
    let theirs = "Night - take 05.recording.mp4";
    put(theirs);
    let night = FileMark::put(&dir.path().join(theirs)).unwrap();
    age(dir.path());

    let mut rig = Rig::new(&[dir.path()]);
    rig.feed(Some(&cam.stream));
    assert!(rig.run(0));
    let said = |name: &str| (name.to_string(), name.as_bytes().to_vec());
    let mark = |name: &str| (format!("{name}.lumap-mark"), Vec::new());
    let mut want: Vec<_> = own.iter().map(|name| said(name)).collect();
    want.extend([
        ("Dream - take 01.mp4".to_string(), film),
        said("Dream - take 04.mp4"),
        said(theirs),
        mark(theirs),
        // The recording under way.
        ("Dream - take 05.recording.mp4".to_string(), vec![1]),
        mark("Dream - take 05.recording.mp4"),
    ]);
    want.sort();
    assert_eq!(held_in(dir.path()), want);

    // It ends: its film is there and its mark is gone, and the one film that looks like an
    // unfinished take of lumap's is told of.
    rig.stop_at(1000);
    assert!(!rig.run(1000));
    let outcome = rig.outcome();
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 05.mp4")]);
    assert_eq!(outcome.notes.len(), 1, "{outcome:?}");
    assert!(outcome.notes[0].contains("Dream - take 02.recording.mp4 in the folder alone"));
    let names: Vec<String> = held_in(dir.path()).into_iter().map(|(n, _)| n).collect();
    assert!(!names.iter().any(|n| n.starts_with("Dream - take 05.rec")));

    // The other lumap is gone: the next recording finishes its film, and still nothing else.
    drop(night);
    let mut next = Rig::new(&[dir.path()]);
    next.feed(Some(&cam.stream));
    assert!(next.run(0));
    let files = held_in(dir.path());
    let night = ("Night - take 05.mp4".to_string(), theirs.into());
    assert!(files.contains(&night), "{files:?}");
    assert!(!files.iter().any(|(name, _)| name.starts_with(theirs)));
    for name in own {
        assert!(files.contains(&said(name)), "{name}");
    }
}

#[test]
fn pictures_of_another_size_are_fitted_into_the_film() {
    // The same size is the same picture, not a copy.
    let same = Arc::new(room(7));
    assert!(Arc::ptr_eq(&fitted(Arc::clone(&same), (W, H)), &same));
    // An odd size loses its last row and column.
    let odd = Arc::new(Frame::from_fn(5, 3, |x, y| [x as u8, y as u8, 9, 255]));
    let cut = fitted(odd, (4, 2));
    assert_eq!((cut.width, cut.height), (4, 2));
    assert_eq!(
        (cut.pixel(3, 1), cut.pixel(0, 0)),
        ([3, 1, 9, 255], [0, 0, 9, 255])
    );
    // A wide picture keeps its shape, with black above and below.
    let wide = Arc::new(Frame::solid(8, 2, [200, 200, 200, 255]));
    let barred = fitted(wide, (4, 4));
    assert_eq!(barred.pixel(1, 0), [0, 0, 0, 255]);
    assert_eq!(barred.pixel(1, 1), [200, 200, 200, 255]);
    assert_eq!(barred.pixel(1, 3), [0, 0, 0, 255]);
    // A tall one gets its black at the sides.
    let tall = Arc::new(Frame::solid(2, 8, [100, 100, 100, 255]));
    let barred = fitted(tall, (8, 8));
    assert_eq!(barred.pixel(0, 4), [0, 0, 0, 255]);
    assert_eq!(barred.pixel(4, 4), [100, 100, 100, 255]);
    assert!(barred.is_consistent());
}

#[test]
fn times_and_endings_read_plainly() {
    assert_eq!(clock(0.0), "0:00");
    assert_eq!(clock(7.4), "0:07");
    assert_eq!(clock(750.0), "12:30");
    assert_eq!(clock(3723.0), "1:02:03");
    assert_eq!(tail(None), TAIL);
    assert_eq!(
        tail(Some(Duration::from_millis(566))),
        Duration::from_millis(1566)
    );
    assert_eq!(tail(Some(Duration::from_secs(24))), LONGEST_TAIL);
    let view = |phase, seconds| View {
        phase,
        seconds,
        ..View::default()
    };
    assert_eq!(view(Phase::Off, 0.0).pill(), None);
    assert!(!view(Phase::Off, 0.0).active());
    assert_eq!(
        view(Phase::Waiting, 0.0).pill().as_deref(),
        Some("REC waiting for the camera")
    );
    assert_eq!(
        view(Phase::Recording, 83.0).pill().as_deref(),
        Some("REC 1:23")
    );
    assert_eq!(
        view(Phase::Finishing, 83.0).pill().as_deref(),
        Some("REC finishing")
    );
    let adding = View {
        sounding: true,
        ..view(Phase::Finishing, 83.0)
    };
    assert_eq!(adding.pill().as_deref(), Some("REC adding the music"));
    let stuck = View {
        trouble: Some(Trouble::Stuck),
        ..view(Phase::Recording, 724.0)
    };
    assert_eq!(stuck.pill().as_deref(), Some("REC 12:04, picture stuck"));
    assert!(stuck.warns() && !view(Phase::Recording, 83.0).warns());
    let waits = View {
        wanted: true,
        ..View::default()
    };
    assert_eq!(waits.pill().as_deref(), Some("REC waiting: no camera"));
    assert!(waits.warns() && !waits.active());
    let late = Outcome {
        files: vec!["takes/Dream - take 01.mp4".into()],
        seconds: 83.0,
        late: Some((20.2, Late::Camera)),
        ..Outcome::default()
    };
    assert_eq!(
        late.summary(),
        "Recorded 1:23 to Dream - take 01.mp4. The first 0:20 of the show is not in it: the \
         camera came late."
    );
    let failed = Outcome {
        problem: Some("the disk is almost full".into()),
        ..Outcome::default()
    };
    assert_eq!(
        failed.summary(),
        "Could not record: the disk is almost full."
    );
    let film = |sound| Outcome {
        files: vec!["takes/Dream - take 01.mp4".into()],
        seconds: 83.0,
        sound,
        ..Outcome::default()
    };
    assert_eq!(
        film(Sound::None).summary(),
        "Recorded 1:23 to Dream - take 01.mp4."
    );
    assert_eq!(
        film(Sound::Added).summary(),
        "Recorded 1:23 to Dream - take 01.mp4. The show's music is in it."
    );
    let failed = film(Sound::Failed("the disk is full".into())).summary();
    assert!(failed.starts_with("Recorded 1:23 to Dream - take 01.mp4. The music could not"));
    assert!(failed.ends_with("be added (the disk is full), so the video is silent."));
}

/// Waits for something another thread brings about, for up to ten seconds.
pub(super) fn eventually(mut what: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

#[test]
fn a_recording_runs_on_a_thread_of_its_own_until_it_is_told_to_stop() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let cam = Cam::new("camera for the recorder (record test)");
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert_eq!(
        (rec.phase(), rec.active(), rec.by()),
        (Phase::Off, false, None)
    );
    assert!(!rec.stop(Duration::ZERO, Instant::now()));
    assert!(rec.start(plan(&[dir.path()], &free), By::Show));
    // One recording at a time.
    assert!(!rec.start(plan(&[dir.path()], &free), By::Hand));
    assert_eq!((rec.phase(), rec.by()), (Phase::Waiting, Some(By::Show)));
    assert!(rec.wants_camera() && rec.poll(Instant::now()).is_none());
    // The camera's first picture starts the film.
    rec.feed(Some(Arc::clone(&cam.stream)));
    cam.show(room(90));
    assert!(eventually(
        || rec.phase() == Phase::Recording && fake.frames() >= 3
    ));
    let view = rec.view();
    assert_eq!(view.file, Some(dir.path().join("Dream - take 01.mp4")));
    assert!(view.seconds > 0.0 && view.pill().is_some_and(|p| p.starts_with("REC 0:0")));
    // Told to stop a moment from now: it finishes the file by itself.
    assert!(rec.stop(Duration::from_millis(40), Instant::now()));
    assert_eq!(rec.phase(), Phase::Finishing);
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll(Instant::now());
        outcome.is_some()
    }));
    let outcome = outcome.unwrap();
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
    assert!(outcome.problem.is_none() && outcome.files[0].is_file());
    assert_eq!((rec.phase(), rec.last()), (Phase::Off, Some(&outcome)));
    assert_eq!(rec.view().last, Some(outcome));
    // The next recording is the next take.
    assert!(rec.start(plan(&[dir.path()], &free), By::Hand));
    rec.feed(Some(Arc::clone(&cam.stream)));
    assert!(eventually(
        || rec.view().file == Some(dir.path().join("Dream - take 02.mp4"))
    ));
    drop(rec);
    assert!(eventually(|| dir
        .path()
        .join("Dream - take 02.mp4")
        .is_file()));
}

#[test]
fn a_recording_stuck_in_its_encoder_is_ended_by_force_and_keeps_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let cam = Cam::new("camera for a stuck recording (record test)");
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), By::Hand));
    rec.feed(Some(Arc::clone(&cam.stream)));
    cam.show(room(90));
    assert!(eventually(|| fake.frames() >= 2));
    // The disk stops answering: the writer is stuck in a write and cannot hear the stop.
    fake.stall(true);
    std::thread::sleep(Duration::from_millis(150));
    let now = Instant::now();
    assert!(rec.stop(Duration::ZERO, now));
    assert!(rec
        .poll((now + HANG).checked_sub(Duration::from_secs(1)).unwrap())
        .is_none());
    assert_eq!(fake.kills(), 0);
    // Fifteen seconds on, its encoder is ended, which frees it.
    assert!(rec.poll(now + HANG).is_none() || fake.kills() == 1);
    let mut outcome = None;
    assert!(eventually(|| {
        outcome = rec.poll(now + HANG);
        outcome.is_some()
    }));
    let outcome = outcome.unwrap();
    assert_eq!(fake.kills(), 1);
    assert_eq!(outcome.files, vec![dir.path().join("Dream - take 01.mp4")]);
    assert!(outcome
        .problem
        .as_deref()
        .is_some_and(|why| why.contains("stopped answering")));
}

#[test]
fn recording_waits_with_no_file_for_dead_frames_then_starts_on_first_real_room_frame() {
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let free = Arc::new(AtomicU64::new(ROOMY));
    let cam = Cam::new("camera sleeping before record (record test)");
    let mut rec = Recorder::new(Arc::new(fake.clone()));
    assert!(rec.start(plan(&[dir.path()], &free), By::Hand));
    rec.feed(Some(Arc::clone(&cam.stream)));
    // Black & padlock sign frames keep recorder waiting with zero files created.
    cam.show(Frame::solid(W, H, [0, 0, 0, 255]));
    cam.show(sign());
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(rec.phase(), Phase::Waiting);
    assert_eq!(fake.frames(), 0);
    // Waking the phone with a real room frame transitions automatically into Recording.
    cam.show(room(120));
    assert!(eventually(
        || rec.phase() == Phase::Recording && fake.frames() >= 1
    ));
}
