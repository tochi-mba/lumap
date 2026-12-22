//! A scan that keeps its photos is read again from them to the same readings, bit for bit; the
//! photos say which round, light and camera setting each belongs to; and a full, slow or crowded
//! disk costs the photos and never the scan. Whole scans of a drawn wall through a fake camera,
//! in folders inside the test sandbox.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::takes_tests::{files, folder, named, settle};
use super::super::tests::{editor_with, run_scan_as, CH, CW, PH, PW};
use super::*;
use crate::camera::CameraHub;
use crate::scan::tape::FOLDER;
use lumap_sources::live_input::camera::FakeCamera;
use lumap_sources::Frame;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A whole scan of `p` for the show in `dir`, set up by `prepare`, done and not taken in.
fn scan(
    camera: &str,
    dir: &Path,
    prepare: impl FnOnce(ScanSession) -> ScanSession,
) -> (ScanSession, Editor) {
    let late = |n: usize| n.saturating_sub(9);
    let (session, editor) = run_scan_as(camera, 0, late, usize::MAX, dir, prepare, |_, _| {});
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());
    (session, editor)
}

/// The same with its photos kept, taken into the show.
fn kept(camera: &str, dir: &Path) -> Editor {
    let (mut session, mut editor) = scan(camera, dir, |s| s.keeping_photos(true));
    assert_eq!(session.adopt(&mut editor), 1);
    let photos = |n: &String| n.contains("photos");
    assert!(!session.notes().iter().any(photos), "{:?}", session.notes());
    editor
}

/// Reads `p`'s photos again until that is done. No camera is there to help.
fn again(editor: &mut Editor) -> ScanSession {
    let none = FakeCamera::stepped(Vec::new(), Arc::new(|_| Frame::solid(1, 1, [0; 4])));
    let mut hub = CameraHub::new(Arc::new(none) as Arc<_>);
    let mut session = ScanSession::read_again(editor, "p", Instant::now()).unwrap();
    assert!(session.rereading());
    let until = Instant::now() + Duration::from_mins(2);
    while !session.finished() && Instant::now() < until {
        session.tick(editor, &mut hub, Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    session
}

/// A scan's readings, bit for bit.
fn bits(scan: &ScanData) -> (Vec<[u32; 2]>, Vec<u8>) {
    let proj = scan.corr.proj.iter().map(|p| p.map(f32::to_bits)).collect();
    (proj, scan.corr.confidence.clone())
}

#[test]
fn a_kept_scan_is_read_again_to_the_same_scan_bit_for_bit() {
    let dir = folder("tape-replay");
    let mut e = kept("keeps its photos (tape test)", &dir);
    let first = e.scans.get("p").unwrap();
    let old = named(&e, "p");
    let tape = Tape::open(&old).unwrap();
    assert_eq!(tape.head.projector_size, (PW, PH));
    assert_eq!(tape.end.read.len(), GrayCode::new(PW, PH).frames().len());
    assert!(tape.photos.iter().all(|p| p.light == 255 && p.frames > 0));

    // An open window and what is on the wall are left alone: nothing is shown.
    e.open_outputs = vec!["p".into()];
    let mut session = again(&mut e);
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());
    assert_eq!(e.open_outputs, ["p"]);
    let new = &session.scanned()[0];
    assert_eq!(bits(new), bits(&first));
    assert_eq!(new.photo, first.photo);
    assert_eq!(new.stats.taken, first.stats.taken, "it is the same scan");
    assert_eq!(new.found.len(), first.found.len());
    // The show has the scan it had until the new one is taken in.
    assert_eq!(named(&e, "p"), old);

    assert_eq!(session.adopt(&mut e), 1);
    let now = named(&e, "p");
    assert_ne!(now, old);
    // Every picture and map on the disk is the same, and so are the photos that came along.
    let (mut was, mut is) = (files(&old), files(&now));
    let info = Path::new("scan.toml");
    let (was_info, is_info) = (was.remove(info).unwrap(), is.remove(info).unwrap());
    assert!(
        was.keys().eq(is.keys()),
        "{:?} and {:?}",
        was.keys(),
        is.keys()
    );
    let differs = |(name, held): (&PathBuf, &Vec<u8>)| (is[name] != *held).then(|| name.clone());
    let other: Vec<PathBuf> = was.iter().filter_map(differs).collect();
    assert!(other.is_empty(), "read again otherwise: {other:?}");
    let without_time = |text: Vec<u8>| -> Vec<String> {
        let text = String::from_utf8(text).unwrap();
        let lines = text.lines().filter(|l| !l.starts_with("taken = "));
        lines.map(str::to_string).collect()
    };
    assert_eq!(without_time(was_info), without_time(is_info));
    // It can be read once more, and Undo goes back to the scan before.
    assert!(Tape::open(&now).is_ok());
    assert!(e.undo());
    assert_eq!(named(&e, "p"), old);
}

#[test]
fn a_reading_that_is_refused_changes_nothing() {
    let dir = folder("tape-refused");
    let mut e = kept("refused again (tape test)", &dir);
    let old = named(&e, "p");
    let before = files(&old);
    let mut session = again(&mut e);
    session.reject();
    assert_eq!(session.phase(), &Phase::Cancelled);
    drop(session);
    assert_eq!(named(&e, "p"), old);
    assert_eq!(files(&old), before);
    let beside = std::fs::read_dir(old.parent().unwrap()).unwrap().count();
    assert_eq!(beside, 1, "something was left beside the scan");
}

#[test]
fn photos_are_not_kept_unless_asked_for() {
    let dir = folder("tape-off");
    let (mut session, mut e) = scan("keeps none (tape test)", &dir, |s| s);
    assert_eq!(session.photos_kept(), None);
    assert!(!session.keeps_every_photo());
    assert_eq!(session.adopt(&mut e), 1);
    assert!(!named(&e, "p").join(FOLDER).exists());
    let why = ScanSession::read_again(&e, "p", Instant::now()).err();
    assert_eq!(why.as_deref(), Some(tape::NONE));
}

#[test]
fn a_scan_moved_with_its_camera_is_read_again_to_the_same_place() {
    let dir = folder("tape-moved");
    let mut e = kept("nudged (tape test)", &dir);
    assert_eq!(e.scans.shift_all(3.0, -2.0), 1);
    settle(&mut e);
    let moved = e.scans.get("p").unwrap();
    let session = again(&mut e);
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());
    assert_eq!(bits(&session.scanned()[0]), bits(&moved));
}

#[test]
fn a_scan_is_not_read_again_in_a_show_or_for_another_size() {
    let dir = folder("tape-refusals");
    let mut e = kept("refusals (tape test)", &dir);
    let read = |e: &Editor| ScanSession::read_again(e, "p", Instant::now()).err();
    e.show_mode = true;
    assert_eq!(read(&e).as_deref(), Some(SHOW_RUNNING));
    e.show_mode = false;
    e.edit(|p| p.outputs[0].width = PW * 2);
    assert!(read(&e).unwrap().contains("p was 64x36"));
}

/// Runs a scan that keeps its photos on `disk`: the scan lands, and says why they are not kept.
fn lost_on(disk: Disk, test: &str) -> String {
    let dir = folder(test);
    let (mut session, mut e) = scan(test, &dir, |s| {
        let mut s = s.keeping_photos(true);
        s.taping.disk = disk;
        s
    });
    assert!(session.photos_kept().unwrap().lost.is_some());
    assert!(!session.keeps_every_photo(), "it still says it keeps them");
    assert_eq!(session.adopt(&mut e), 1, "{:?}", session.problems());
    assert!(named(&e, "p").join("scan.toml").is_file());
    assert!(
        !named(&e, "p").join(FOLDER).exists(),
        "half the photos stay"
    );
    let note = session.notes().iter().find(|n| n.contains("photos"));
    note.expect("the result says the photos were not kept")
        .clone()
}

#[test]
fn a_full_disk_costs_the_photos_and_not_the_scan() {
    let written = AtomicUsize::new(0);
    let disk = Disk {
        save: Arc::new(move |path: &Path, _: &Rgba| {
            if written.fetch_add(1, Ordering::SeqCst) == 5 {
                return Err("no space left on the disk".into());
            }
            std::fs::write(path, "a photo").map_err(|e| e.to_string())
        }),
        ..Disk::default()
    };
    let note = lost_on(disk, "tape-full");
    assert!(note.contains("no space left on the disk"), "{note}");
    assert!(note.contains("The scan itself is not affected"), "{note}");
}

#[test]
fn a_disk_with_too_little_room_is_not_begun_on() {
    let disk = Disk {
        space: Arc::new(|_| Some(1000)),
        save: Arc::new(|_: &Path, _: &Rgba| Err("written to a full disk".into())),
        ..Disk::default()
    };
    let note = lost_on(disk, "tape-no-room");
    assert!(note.contains("less than 500 MB free"), "{note}");
}

#[test]
fn a_slow_disk_never_holds_the_scan_up() {
    let disk = Disk {
        save: Arc::new(|_: &Path, _: &Rgba| {
            std::thread::sleep(Duration::from_secs(2));
            Ok(())
        }),
        waiting: (CW * CH * 4) as usize,
        ..Disk::default()
    };
    let note = lost_on(disk, "tape-slow");
    assert!(note.contains("as fast as they were taken"), "{note}");
}

#[test]
fn a_stopped_scan_takes_its_photos_with_it() {
    let dir = folder("tape-stopped");
    let mut e = editor_with("p");
    e.path = Some(dir.join("show.lumap.toml"));
    let now = Instant::now();
    let root = e.scan_root();
    let mut s = ScanSession::start(Kind::Full, &e, &["p".into()], "cam", root.clone(), now)
        .keeping_photos(true);
    s.tape_round("p", (PW, PH));
    let pixels = Arc::new(Rgba::from_fn(CW, CH, |_, _| [9, 9, 9, 255]));
    s.tape_photo(PatternFrame::White, &pixels, now);
    let written = || s.photos_kept().is_some_and(|k| k.photos == 1);
    assert!(crate::camera::fakes::eventually(written));
    s.cancel(&mut e);
    let empty = || std::fs::read_dir(&root).map_or(0, Iterator::count) == 0;
    assert!(crate::camera::fakes::eventually(empty), "photos stay");
}

#[test]
fn each_photo_says_its_round_and_light_and_the_last_ones_are_read() {
    let dir = folder("tape-rounds");
    let e = editor_with("p");
    let now = Instant::now();
    let root = dir.join("show.scan");
    let mut s =
        ScanSession::start(Kind::Full, &e, &["p".into()], "cam", root, now).keeping_photos(true);
    let code = GrayCode::new(PW, PH);
    s.code = Some(code.clone());
    let pixels = Arc::new(Rgba::from_fn(CW, CH, |x, _| [x as u8, 7, 9, 255]));
    let take = |s: &mut ScanSession, pattern: PatternFrame| {
        s.tape_photo(pattern, &pixels, now);
    };
    // The white wall is burnt: the light goes down and the scan starts over.
    s.tape_round("p", (PW, PH));
    take(&mut s, PatternFrame::White);
    s.tape_read(PatternFrame::White);
    assert!(s.dimming.judge(Some(0.9), false));
    let light = s.dimming.level();
    s.tape_round("p", (PW, PH));
    for pattern in code.frames() {
        take(&mut s, *pattern);
        s.tape_read(*pattern);
    }
    // Black and white once more part-way, as when the daylight changes; then a last look.
    take(&mut s, PatternFrame::Black);
    take(&mut s, PatternFrame::White);
    s.tape_read(PatternFrame::White);
    s.tape_read(PatternFrame::Black);
    s.story.verify.closing_wb = Some(0);
    take(&mut s, PatternFrame::Black);
    let (taken, scan) = s.tape_taken().unwrap();
    taken.keep(false);

    let tape = Tape::open(&scan).unwrap();
    let n = code.frames().len();
    assert_eq!(tape.photos.len(), 1 + n + 3);
    assert_eq!((tape.photos[0].round, tape.photos[0].light), (1, 255));
    let second = &tape.photos[1..];
    assert!(light < 255 && second.iter().all(|p| (p.round, p.light) == (2, light)));
    assert!(tape.photos.last().unwrap().after);
    let read = &tape.end.read;
    assert_eq!(
        read[0],
        tape::photo_name(1 + n + 2),
        "the white taken again"
    );
    assert_eq!(read[1], tape::photo_name(1 + n + 1), "the black before it");
    assert_eq!(read[2], tape::photo_name(4));
    assert_eq!(tape.load(&tape.photos[0]).unwrap(), *pixels);
}

#[test]
fn a_scan_that_read_too_little_says_it_cannot_tell_where_the_light_ends() {
    let dir = folder("light-end");
    let (mut session, mut e) = scan("light end (tape test)", &dir, |s| s);
    let ends = |s: &ScanSession| s.notes().iter().any(|n| n.contains("light ends"));
    assert!(!ends(&session), "{:?}", session.notes());
    // All but a speck in the middle was not read.
    let mut data = session.scans.remove(0);
    assert!(!data.light_end_unknown());
    for (i, p) in data.corr.proj.iter_mut().enumerate() {
        let (x, y) = (i as u32 % CW, i as u32 / CW);
        if x.abs_diff(CW / 2) > 1 || y.abs_diff(CH / 2) > 1 {
            *p = [f32::NAN; 2];
        }
    }
    data.map = data.corr.invert();
    let (tx, rx) = channel();
    assert!(tx.send(Ok(landed(data))).is_ok());
    session.workers.push(rx);
    session.phase = Phase::Decoding;
    session.collect_workers(&mut e);
    assert_eq!(session.phase(), &Phase::Done);
    assert!(ends(&session), "{:?}", session.notes());
}
