#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
use super::tests::{
    editor_with, half, run_scan, run_scan_with, scan_through, session, CH, CW, STEADY_ERROR,
};
use super::*;
use crate::camera::fakes::{eventually, Slow};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FrameFn};
use lumap_vision::graycode::{Axis, DecodeSettings};

/// Where a phone's stream has got to, tick by tick, on a computer too busy to keep up with
/// it: a second behind at best, frozen for six seconds in every twenty (then rushing to catch
/// up), with four seconds of slow motion in between. Up to seven seconds behind in all.
fn stalling_feed(ticks: usize) -> Vec<usize> {
    let mut at = 0.0_f64;
    (0..ticks)
        .map(|n| {
            let speed = match n % 600 {
                200..380 => 0.0,
                450..570 => 0.5,
                _ => 3.0,
            };
            at = (at + speed).min((n as f64 - 30.0).max(at));
            at as usize
        })
        .collect()
}

#[test]
fn a_scan_through_a_camera_that_freezes_and_runs_seconds_behind_reads_every_stripe() {
    let feed = stalling_feed(40_000);
    let behind = feed.iter().enumerate().map(|(n, s)| n - s).max().unwrap();
    assert!(behind > 6 * 30, "the feed falls {behind} ticks behind");
    let (session, _editor, error, read) = scan_through("stalling phone (scan test)", 0, move |n| {
        feed[n.min(feed.len() - 1)]
    });
    // Every stripe the camera can resolve was seen to arrive before it was photographed, so
    // no photo shows the pattern before, and the map is as true as through a steady camera.
    assert_eq!(session.tally.missed, 0, "{:?}", session.tally);
    assert_eq!(session.tally.reshoots, 0, "{:?}", session.tally);
    assert!(
        error < STEADY_ERROR && read > 0.5,
        "error {error:.2} px over {read:.2} of the picture; {:?}",
        session.tally
    );
}

#[test]
fn a_camera_that_changes_its_picture_size_mid_scan_ends_that_scan_and_says_so() {
    // After white, black and a few stripes the camera's picture becomes half as big again:
    // the photos after cannot be read with the ones before.
    let dir = tempfile::tempdir().unwrap();
    let (session, editor) = run_scan("resizing phone (scan test)", 0, |n| n, 8, dir.path());
    let said = session_tick::camera_resized("p");
    assert!(
        session.problems().contains(&said),
        "{:?} {:?}",
        session.phase(),
        session.problems()
    );
    assert_eq!(session.phase(), &Phase::Failed(said));
    assert!(
        editor.scans.get("p").is_none(),
        "no scan was made from half the photos"
    );
    assert!(!dir
        .path()
        .join("show.scan")
        .join("p")
        .join("scan.toml")
        .exists());
}

#[test]
fn blackout_during_the_stripes_ends_the_scan_and_keeps_the_saved_one() {
    let dir = tempfile::tempdir().unwrap();
    let saved = dir.path().join("show.scan").join("p");
    std::fs::create_dir_all(&saved).unwrap();
    std::fs::write(saved.join("scan.toml"), "the scan that worked").unwrap();
    std::fs::write(saved.join("map.png"), b"its map").unwrap();
    let mut stripes = 0;
    let (session, editor) = run_scan_with(
        "blackout mid-scan (scan test)",
        0,
        |n| n,
        usize::MAX,
        dir.path(),
        |s, e| {
            // Past white, black and a few stripes, Blackout goes on.
            if s.frame >= 4 && s.phase() == &Phase::Showing {
                stripes = s.frame;
                e.project.blackout = true;
            }
        },
    );
    assert!(stripes >= 4, "the scan reached the stripes");
    assert_eq!(
        session.phase(),
        &Phase::Failed(session_tick::BLACKOUT_STOPPED.into())
    );
    assert!(editor.scan_pattern.is_none(), "the projector is given back");
    assert!(editor.scans.get("p").is_none(), "nothing was decoded");
    assert_eq!(
        std::fs::read_to_string(saved.join("scan.toml")).unwrap(),
        "the scan that worked"
    );
    assert_eq!(std::fs::read(saved.join("map.png")).unwrap(), b"its map");
    let left: Vec<_> = std::fs::read_dir(&saved).unwrap().collect();
    assert_eq!(left.len(), 2, "nothing else was written beside it");
}

#[test]
fn a_scan_waits_for_its_camera_to_start() {
    let name = "phone that takes its time (scan test)";
    let still: FrameFn = Arc::new(|_| Frame::solid(CW, CH, [40, 40, 40, 255]));
    let (slow, open, mut hub) = Slow::hub(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        still,
    ));
    let mut editor = editor_with("p");
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let root = dir.path().to_path_buf();
    let mut s = ScanSession::start(Kind::Full, &editor, &["p".into()], name, root, t0);
    // The frame that starts the scan has no stream yet: the camera is opening on a thread of
    // its own. The scan waits for it; it used to stop here with "not available".
    s.tick(&mut editor, &mut hub, t0);
    assert_eq!(s.phase(), &Phase::Showing);
    assert!(s.camera_starting());
    assert!(s.camera_problem().is_none());
    assert!(
        editor.scan_pattern.is_none(),
        "nothing is shown to no camera"
    );
    assert!(eventually(|| slow.entered() == 1));
    // Sixteen seconds on it is still opening, and the scan still waits.
    let late = t0 + Duration::from_secs(16);
    s.tick(&mut editor, &mut hub, late);
    assert!(s.camera_starting());
    // It opens. The scan goes on, and gives the camera its full time to send a first picture:
    // the sixteen seconds it took to start are not held against it.
    open.send(()).unwrap();
    assert!(eventually(|| {
        s.tick(&mut editor, &mut hub, late);
        !s.camera_starting()
    }));
    assert_eq!(s.phase(), &Phase::Showing);
    s.tick(
        &mut editor,
        &mut hub,
        (late + STALL)
            .checked_sub(Duration::from_millis(1))
            .unwrap(),
    );
    assert_eq!(s.phase(), &Phase::Showing);
    // A camera that then sends nothing is still found out.
    s.tick(&mut editor, &mut hub, late + STALL + Duration::from_secs(1));
    assert!(matches!(s.phase(), Phase::Failed(why) if why.contains("stopped sending")));
}

#[test]
fn a_scan_whose_camera_never_starts_stops_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let scan = |camera: &str, at: Instant| {
        let editor = editor_with("p");
        let root = dir.path().to_path_buf();
        let s = ScanSession::start(Kind::Full, &editor, &["p".into()], camera, root, at);
        (editor, s)
    };
    let t0 = Instant::now();
    let almost = (t0 + CAMERA_START)
        .checked_sub(Duration::from_millis(1))
        .unwrap();

    // A camera that will not open: a phone that locked itself. The hub says why within a few
    // frames and keeps trying; the scan waits, with the reason on its sheet.
    let locked = "phone that is locked (scan test)";
    let other = FakeCamera::solid("another camera (scan test)", CW, CH, [0, 0, 0, 255]);
    let mut hub = CameraHub::new(Arc::new(other));
    let (mut editor, mut s) = scan(locked, t0);
    assert!(eventually(|| {
        s.tick(&mut editor, &mut hub, t0);
        s.camera_problem().is_some()
    }));
    assert!(s.camera_starting());
    s.tick(&mut editor, &mut hub, almost);
    assert_eq!(s.phase(), &Phase::Showing, "still inside the wait");
    // It never does: the scan stops, says what the camera said, and what to check.
    s.tick(&mut editor, &mut hub, t0 + CAMERA_START);
    let Phase::Failed(why) = s.phase().clone() else {
        panic!("the scan went on without a camera: {:?}", s.phase());
    };
    assert!(why.starts_with("The camera did not start ("), "{why}");
    assert!(why.contains("unlocked"), "{why}");
    assert!(!s.camera_starting());
    assert!(s.finished());

    // A camera that never answers at all: no reason to give, the same advice.
    let silent = "phone that never answers (scan test)";
    let (_slow, open, mut hub) = Slow::hub(FakeCamera::solid(silent, CW, CH, [0, 0, 0, 255]));
    let (mut editor, mut s) = scan(silent, t0);
    s.tick(&mut editor, &mut hub, t0);
    s.tick(&mut editor, &mut hub, almost);
    assert!(s.camera_starting());
    assert!(s.camera_problem().is_none());
    // It has not failed, so it may yet start: a phone on a busy computer is given longer.
    s.tick(&mut editor, &mut hub, t0 + CAMERA_START);
    s.tick(
        &mut editor,
        &mut hub,
        (t0 + CAMERA_SLOW)
            .checked_sub(Duration::from_millis(1))
            .unwrap(),
    );
    assert!(s.camera_starting());
    s.tick(&mut editor, &mut hub, t0 + CAMERA_SLOW);
    assert!(
        matches!(s.phase(), Phase::Failed(why) if why.contains("too long to start")),
        "{:?}",
        s.phase()
    );
    drop(open);
}

#[test]
fn a_phone_showing_a_loading_or_paused_screen_makes_the_scan_wait() {
    let t0 = Instant::now();
    let at = |ms| t0 + Duration::from_millis(ms);
    let mut editor = editor_with("p");
    let mut s = session(t0);
    // A white ring on black: what a phone sends while it connects.
    let spinner = Frame::from_fn(640, 360, |x, y| {
        let (dx, dy) = (f64::from(x) - 320.0, f64::from(y) - 180.0);
        let r = (dx * dx + dy * dy).sqrt();
        if (18.0..22.0).contains(&r) {
            [255; 4]
        } else {
            [0, 0, 0, 255]
        }
    });
    let room = half(200, true);
    // White follows black, and until the camera shows it a dark room looks like any blank
    // picture: white's own wait deals with a camera that never shows it, and what the picture
    // is compared with stays as it was.
    s.shown_at = t0;
    s.reference = Some(thumbnail(&room));
    assert!(!s.waiting_out_blank(&mut editor, &spinner, PatternFrame::White, at(500)));
    assert!(!s.camera_blank());
    assert_eq!(s.shown_at, t0);
    assert!(s.reference.is_some());
    // That wait is worth a word to the user once it is long.
    s.shown = true;
    assert!(!s.light_overdue(at(4_000)));
    assert!(s.light_overdue(at(5_000)));
    s.shown = false;
    // With the projector black, a dark room is not a lost camera.
    assert!(!s.waiting_out_blank(&mut editor, &spinner, PatternFrame::Black, at(20_000)));
    // During the stripes a blank picture means the camera dropped out, but only when the
    // white photo showed the room in the first place.
    let bit = PatternFrame::Bit {
        axis: Axis::X,
        bit: 3,
        inverted: false,
    };
    assert!(!s.waiting_out_blank(&mut editor, &spinner, bit, at(21_000)));
    s.white_lively = true;
    assert!(s.waiting_out_blank(&mut editor, &spinner, bit, at(22_000)));
    assert_eq!(s.phase(), &Phase::Showing);
    assert_eq!(s.tally.blanks, 1);
    // It never comes back: the scan stops and says why.
    assert!(s.waiting_out_blank(&mut editor, &spinner, bit, at(22_000) + BLANK_DROP));
    assert!(matches!(s.phase(), Phase::Failed(why) if why.contains("went blank")));
    assert!(!s.camera_blank());
}

#[test]
fn a_stripe_pair_that_lost_its_contrast_is_photographed_again_once() {
    let mut s = session(Instant::now());
    let white = Gray::from_fn(CW, CH, |x, _| if x >= CW / 4 { 200 } else { 10 });
    let black = Gray::from_fn(CW, CH, |_, _| 10);
    s.framing = Some(lumap_vision::framing::check(&white, &black));
    s.white_gray = Some(white);
    s.black_gray = Some(black);
    let stripes = |width: u32, inverted: bool| {
        Gray::from_fn(CW, CH, |x, _| {
            if x >= CW / 4 && (x / width).is_multiple_of(2) != inverted {
                200
            } else {
                10
            }
        })
    };
    let inverse = |bit: u32| PatternFrame::Bit {
        axis: Axis::X,
        bit,
        inverted: true,
    };
    // Only a pair's inverse is judged, and only once white, black and the pattern are in.
    assert!(!s.late_pair("p", PatternFrame::White, &stripes(16, false)));
    assert!(!s.late_pair("p", inverse(5), &stripes(16, true)));
    // A clear coarse pair.
    s.last_pattern = Some(stripes(16, false));
    assert!(!s.late_pair("p", inverse(5), &stripes(16, true)));
    assert!(s.pair_contrast[0].is_some_and(|c| c > 0.9));
    // The next pair's inverse was photographed before the camera caught up: it shows the
    // pattern again. Photograph the pair again.
    s.last_pattern = Some(stripes(8, false));
    assert!(s.late_pair("p", inverse(4), &stripes(8, false)));
    assert!(s.reshot);
    assert_eq!(s.tally.reshoots, 1);
    // The second attempt is taken as it comes, so a scan can never loop on one pair.
    assert!(!s.late_pair("p", inverse(4), &stripes(8, false)));
    assert!(!s.reshot);
    // The other axis keeps its own record.
    assert!(s.pair_contrast[1].is_none());
}

#[test]
fn stripes_that_differ_by_more_than_white_and_black_did_mean_those_photos_are_wrong() {
    let mut s = session(Instant::now());
    let lit = |level: u8| Gray::from_fn(CW, CH, move |x, _| if x >= CW / 4 { level } else { 10 });
    let stripes = |inverted: bool| {
        Gray::from_fn(CW, CH, |x, _| {
            if x >= CW / 4 && (x / 16).is_multiple_of(2) != inverted {
                200
            } else {
                10
            }
        })
    };
    let inverse = PatternFrame::Bit {
        axis: Axis::X,
        bit: 5,
        inverted: true,
    };
    // The "black" photo was taken while a frozen camera still showed most of white, so the
    // first stripes swing nearly three times as far as white and black appear to.
    s.framing = Some(lumap_vision::framing::check(&lit(200), &lit(10)));
    s.white_gray = Some(lit(200));
    s.black_gray = Some(lit(130));
    s.last_pattern = Some(stripes(false));
    assert!(s.baseline_broken(inverse, &stripes(true)));
    // Against the real black the same stripes are as they should be, and auto-exposure
    // lifting them a little past white is not a broken baseline.
    s.black_gray = Some(lit(10));
    assert!(!s.baseline_broken(inverse, &stripes(true)));
    s.white_gray = Some(lit(170));
    assert!(!s.baseline_broken(inverse, &stripes(true)));
    // Only a pair's inverse can tell.
    assert!(!s.baseline_broken(PatternFrame::Black, &stripes(true)));
    // A change is waited for only where it is sure to show and the wait did not begin again
    // after a blank picture; twice proved wrong, the scan goes back to the clock.
    let (white, black) = (lit(200), lit(10));
    let footprint = lumap_vision::framing::check(&white, &black).footprint;
    s.detail = Detail::new(&white, &black, &footprint);
    assert!(s.detail.is_some());
    assert!(s.sure_to_show(inverse));
    assert!(!s.sure_to_show(PatternFrame::White));
    s.pair_contrast[0] = Some(0.1);
    assert!(!s.sure_to_show(inverse));
    s.pair_contrast[0] = Some(0.9);
    s.tally.missed = 2;
    assert!(!s.sure_to_show(inverse));
}

/// Decodes a folder of photos saved by a scan with `LUMAP_SCAN_DEBUG` (`LUMAP_CAPTURES`, plus
/// `LUMAP_PROJECTOR=WxH`), and writes `map.png` and the numbers beside them: for tuning the
/// decoder against a real room without running the scan again.
#[test]
#[ignore = "needs a folder of real captures"]
#[allow(clippy::print_stderr)] // It reports what it decoded for a person to read.
fn decode_saved_captures() {
    let dir = PathBuf::from(std::env::var("LUMAP_CAPTURES").unwrap());
    let size = std::env::var("LUMAP_PROJECTOR").unwrap_or_else(|_| "1920x1080".into());
    let (w, h) = size.split_once('x').unwrap();
    let code = GrayCode::new(w.parse().unwrap(), h.parse().unwrap());
    let mut decoder = None;
    for i in 0..code.frames().len() {
        let img = image::open(dir.join(format!("{i:02}.png")))
            .unwrap()
            .into_luma8();
        let d = decoder.get_or_insert_with(|| Decoder::new(&code, img.width(), img.height()));
        d.add(
            i,
            &Gray {
                width: img.width(),
                height: img.height(),
                data: img.into_raw(),
            },
        );
    }
    let scan = decoder.unwrap().finish(&DecodeSettings::default());
    let c = &scan.correspondence;
    let pixels: Vec<u8> = (0..c.cam_h)
        .flat_map(|y| (0..c.cam_w).map(move |x| (x, y)))
        .flat_map(|(x, y)| match c.get(x, y) {
            Some(p) => [
                (p.x / f64::from(c.proj_w) * 255.0) as u8,
                (p.y / f64::from(c.proj_h) * 255.0) as u8,
                96,
                255,
            ],
            None => [0, 0, 0, 255],
        })
        .collect();
    image::RgbaImage::from_raw(c.cam_w, c.cam_h, pixels)
        .unwrap()
        .save(dir.join("map.png"))
        .unwrap();
    let inverse = c.invert();
    let color = image::open(dir.join("00.png")).unwrap().into_rgba8();
    let color = Rgba {
        width: color.width(),
        height: color.height(),
        data: color.into_raw(),
    };
    let eye = lumap_vision::photo::projector_eye(&inverse, &color);
    // How long each step after decoding takes on a real scan.
    let t = Instant::now();
    let grey = Gray::from_rgba(&eye);
    let _ = lumap_vision::features::canny(&lumap_vision::features::blur(&grey, 1.2), 25.0, 70.0);
    eprintln!("edges {:?}", t.elapsed());
    let t = Instant::now();
    let found = lumap_vision::find::find_surfaces(
        &eye,
        Some(&inverse.cam),
        &lumap_vision::find::FindSettings::default(),
    );
    eprintln!("find {:?} ({} found)", t.elapsed(), found.len());
    let t = Instant::now();
    let _ = lumap_vision::snap::SnapIndex::build(&eye, None);
    eprintln!("snap {:?}", t.elapsed());
    image::RgbaImage::from_raw(eye.width, eye.height, eye.data)
        .unwrap()
        .save(dir.join("photo.png"))
        .unwrap();
    eprintln!(
        "valid {:.3} coverage {:.3} contrast {:.1}",
        scan.stats.valid_fraction,
        inverse.coverage(),
        scan.stats.mean_contrast
    );
}

/// Finds the wall and the straight screen in a saved scan folder (`LUMAP_SCAN_FOLDER`), and
/// prints the wall cell by cell: `#` on the wall, a digit for how far off it a cell reads (in
/// tens of projector pixels, `+` beyond ninety), a space where nothing was read. For tuning
/// against a real room.
#[test]
#[ignore = "needs a saved scan folder"]
#[allow(clippy::print_stderr)]
fn straight_screen_on_a_saved_scan() {
    let dir = PathBuf::from(std::env::var("LUMAP_SCAN_FOLDER").unwrap());
    let scan = ScanData::load("p", &dir).unwrap();
    let wall = lumap_vision::screen::wall(&scan.corr).unwrap();
    let (gw, gh) = wall.size;
    for y in 0..gh {
        let row: String = (0..gw)
            .map(|x| match (wall.cells[y * gw + x], wall.off[y * gw + x]) {
                (lumap_vision::screen::Cell::Wall, _) => '#',
                (_, None) => ' ',
                (_, Some(d)) if d >= 90.0 => '+',
                (_, Some(d)) => char::from(b'0' + (d / 10.0) as u8),
            })
            .collect();
        eprintln!("{row}");
    }
    let aspect = f64::from(scan.corr.proj_w) / f64::from(scan.corr.proj_h);
    for cover in [
        lumap_vision::screen::Cover::Picture,
        lumap_vision::screen::Cover::ClearWall,
    ] {
        let screen = lumap_vision::screen::straight(&scan.corr, aspect, cover);
        eprintln!("{cover:?}: {:?}", screen.map(|s| s.in_camera));
    }
}

#[test]
fn a_pair_taken_again_tells_the_person_why_until_it_is_accepted() {
    use super::story::RepeatReason;
    let mut s = session(Instant::now());
    let white = Gray::from_fn(CW, CH, |x, _| if x >= CW / 4 { 200 } else { 10 });
    let black = Gray::from_fn(CW, CH, |_, _| 10);
    s.framing = Some(lumap_vision::framing::check(&white, &black));
    s.white_gray = Some(white);
    s.black_gray = Some(black);
    let stripes = |width: u32, inverted: bool| {
        Gray::from_fn(CW, CH, |x, _| {
            if x >= CW / 4 && (x / width).is_multiple_of(2) != inverted {
                200
            } else {
                10
            }
        })
    };
    let inverse = |bit: u32| PatternFrame::Bit {
        axis: Axis::X,
        bit,
        inverted: true,
    };
    assert_eq!(s.retaking(), None);
    s.last_pattern = Some(stripes(16, false));
    assert!(!s.late_pair("p", inverse(5), &stripes(16, true)));
    assert_eq!(s.retaking(), None);
    assert_eq!(s.pairs()[0].repeat_reason, None);
    // The inverse came out the same as the pattern: a late frame. The sheet says so at once.
    s.last_pattern = Some(stripes(8, false));
    assert!(s.late_pair("p", inverse(4), &stripes(8, false)));
    assert_eq!(s.retaking(), Some(RepeatReason::Late));
    let note = RepeatReason::Late.retake_note();
    assert!(
        note.starts_with("Taking photos again: a late camera frame."),
        "{note}"
    );
    assert!(note.is_ascii() && !note.contains("--"), "{note}");
    // The retake is accepted: the note goes, and the pair remembers why it was taken twice.
    assert!(!s.late_pair("p", inverse(4), &stripes(8, false)));
    assert_eq!(s.retaking(), None);
    let last = s.pairs().last().unwrap();
    assert!(last.reshot);
    assert_eq!(last.repeat_reason, Some(RepeatReason::Late));
}

#[test]
fn every_reason_to_take_photos_again_says_what_to_do_in_plain_words() {
    use super::story::RepeatReason;
    for why in [
        RepeatReason::Late,
        RepeatReason::MovedObject,
        RepeatReason::CameraMoved,
        RepeatReason::Daylight,
    ] {
        let note = why.retake_note();
        assert!(note.is_ascii(), "{note}");
        assert!(note.contains(why.advice()), "{note}");
        assert!(note.ends_with('.'), "{note}");
        assert!(!note.contains('\u{2014}') && !note.contains("--"), "{note}");
    }
    // Starting the stripes over (the camera moved more than 4 px) keeps the reason on the
    // sheet until the next pair is accepted; everything else about the projector starts over.
    let mut s = session(Instant::now());
    s.story.retake = Some(RepeatReason::CameraMoved);
    s.keep_checked("before");
    s.story.reset();
    assert_eq!(s.retaking(), Some(RepeatReason::CameraMoved));
    assert!(s.pairs().is_empty());
    assert!(s.checked("before").is_some(), "kept for its verdict");
    assert_eq!(
        RepeatReason::MovedObject.retake_note(),
        "Taking photos again: something moved in the light. Stay out of the light until the \
         scan is done."
    );
}
