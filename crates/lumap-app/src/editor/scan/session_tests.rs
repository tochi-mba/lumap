//! Scan sessions against fake cameras: when a frame counts as a photo of the pattern that is up
//! (a camera that lags, one that settles, one that cannot see the projector), and a whole scan
//! through a camera that lags like a phone streamed as a webcam.

#![allow(clippy::unwrap_used)]

use super::sync::{difference, reshaped, FIRST_WAIT, THUMB};
use super::*;
use crate::editor::camera::fakes::{eventually, Slow};
use crate::editor::camera::CameraHub;
use lumap_core::project::{Output, Project};
use lumap_sources::live_input::camera::{
    CameraBackend, CameraInfo, CaptureSettings, FakeCamera, FrameFn,
};
use lumap_vision::studio::{self, CameraModel, Room};
use std::sync::Mutex;

/// A projector small enough to scan quickly in a debug build.
const PW: u32 = 64;
const PH: u32 = 36;
/// The camera watching it.
const CW: u32 = 128;
const CH: u32 = 72;

fn editor_with(id: &str) -> Editor {
    let mut project = Project::default();
    project.outputs.push(Output {
        id: id.into(),
        width: PW,
        height: PH,
        enabled: true,
        blend: lumap_core::blend::EdgeBlend::none(),
        color: lumap_core::project::ColorAdjust::default(),
        placement: None,
        overlay: None,
        scan: None,
    });
    Editor::new(project, None)
}

fn frame(v: u8) -> Arc<Frame> {
    Arc::new(Frame::solid(CW, CH, [v, v, v, 255]))
}

/// A frame lit on its left half (or its right half), at brightness `v`.
fn half(v: u8, left: bool) -> Arc<Frame> {
    Arc::new(Frame::from_fn(CW, CH, |x, _| {
        let lit = (x < CW / 2) == left;
        let l = if lit { v } else { v / 8 };
        [l, l, l, 255]
    }))
}

/// A half-pattern over fine room detail; `focused=false` models an autofocus pulse.
fn detailed_half(v: u8, left: bool, focused: bool) -> Arc<Frame> {
    Arc::new(Frame::from_fn(CW, CH, |x, y| {
        let lit = (x < CW / 2) == left;
        let base = if lit { v } else { v / 8 };
        let detail = if focused && (x / 2 + y / 2) % 2 == 0 {
            24
        } else {
            0
        };
        let l = base.saturating_add(detail);
        [l, l, l, 255]
    }))
}

fn session(now: Instant) -> ScanSession {
    let editor = editor_with("p");
    let dir = std::env::temp_dir().join("lumap-scan-tests");
    ScanSession::start(Kind::Full, &editor, &["p".into()], "cam", dir, now)
}

#[test]
fn thumbnails_compare_by_mean_brightness() {
    let dark = thumbnail(&frame(10));
    let light = thumbnail(&frame(30));
    assert_eq!(dark.len(), (THUMB.0 * THUMB.1) as usize);
    assert!((difference(&dark, &light) - 20.0).abs() < 1.0);
    assert_eq!(difference(&dark, &dark), 0.0);
    assert_eq!(difference(&dark, &[]), f64::MAX);
    // Shape: the same picture brighter is unchanged; the other half lit is a new pattern.
    let left = thumbnail(&half(200, true));
    assert!(reshaped(&left, &thumbnail(&half(100, true))) < 0.01);
    assert!(reshaped(&left, &thumbnail(&half(200, false))) > 1.5);
    // Flat pictures compare by brightness.
    assert!(reshaped(&dark, &light) > 0.5);
    assert!(reshaped(&dark, &dark) < 0.01);
    assert_eq!(reshaped(&dark, &[]), 1.0);
}

#[test]
fn a_frame_counts_once_the_camera_shows_the_change_and_holds_still() {
    let t0 = Instant::now();
    let mut s = session(t0);
    s.shown_at = t0;
    s.reference = Some(thumbnail(&frame(20)));
    let at = |ms| t0 + Duration::from_millis(ms);
    s.reference = Some(thumbnail(&half(200, true)));
    // The camera still shows the old picture, only darker (auto-exposure): wait.
    assert_eq!(
        s.ready(&half(120, true), PatternFrame::Black, at(200)),
        Ready::Wait
    );
    // The new pattern arrives 400 ms later: that is the lag; one more frame to see it hold.
    assert_eq!(
        s.ready(&half(120, false), PatternFrame::Black, at(400)),
        Ready::Wait
    );
    assert_eq!(s.lag(), Some(Duration::from_millis(400)));
    // Auto-exposure still moving: wait; still frames too soon after the change (a phone fading
    // the pattern in): wait; still for two frames after the fade time: photograph.
    assert_eq!(
        s.ready(&half(150, false), PatternFrame::Black, at(433)),
        Ready::Wait
    );
    assert_eq!(
        s.ready(&half(151, false), PatternFrame::Black, at(466)),
        Ready::Wait
    );
    assert_eq!(
        s.ready(&half(151, false), PatternFrame::Black, at(500)),
        Ready::Wait
    );
    assert_eq!(
        s.ready(&half(151, false), PatternFrame::Black, at(850)),
        Ready::Collect
    );
    // Once collecting, another stable frame counts too.
    s.collected.push(half(151, false));
    assert_eq!(
        s.ready(&half(151, false), PatternFrame::Black, at(900)),
        Ready::Collect
    );
    // Later patterns: 300 ms, then one slow 2.5 s frame; the lag is the median, not the worst.
    for (start, seen_after) in [(1_000, 300), (5_000, 2_500)] {
        s.shown_at = at(start);
        s.changed_at = None;
        s.collected.clear();
        s.reference = Some(thumbnail(&half(200, true)));
        assert_eq!(
            s.ready(
                &half(200, false),
                PatternFrame::Black,
                at(start + seen_after)
            ),
            Ready::Wait
        );
    }
    // A change sooner than half the lag is the camera adjusting, not the pattern.
    s.shown_at = at(9_000);
    s.changed_at = None;
    s.reference = Some(thumbnail(&half(200, true)));
    assert_eq!(
        s.ready(&half(200, false), PatternFrame::Black, at(9_100)),
        Ready::Wait
    );
    assert!(s.changed_at.is_none());
    assert_eq!(s.lag(), Some(Duration::from_millis(400)));
}

#[test]
fn autofocus_neither_impersonates_a_pattern_nor_contaminates_the_median() {
    let t0 = Instant::now();
    let at = |ms| t0 + Duration::from_millis(ms);
    let mut s = session(t0);
    s.shown_at = t0;
    s.lag = Some(Duration::from_millis(300));
    s.reference = Some(thumbnail(&detailed_half(180, true, true)));

    // The same old pattern loses focus after the lag. Its broad structure did not move, so it
    // must not establish a false pattern-arrival time or alter the learned camera lag.
    assert_eq!(
        s.ready(
            &detailed_half(180, true, false),
            PatternFrame::Black,
            at(350)
        ),
        Ready::Wait
    );
    assert!(s.changed_at.is_none());
    assert_eq!(s.lag(), Some(Duration::from_millis(300)));

    // The real opposite-half pattern arrives while soft. Refocusing is not stable enough to
    // photograph; only two matching focused frames after the fade are accepted.
    assert_eq!(
        s.ready(
            &detailed_half(180, false, false),
            PatternFrame::Black,
            at(400)
        ),
        Ready::Wait
    );
    assert!(s.changed_at.is_some());
    assert_eq!(
        s.ready(
            &detailed_half(180, false, true),
            PatternFrame::Black,
            at(850)
        ),
        Ready::Wait
    );
    assert_eq!(
        s.ready(
            &detailed_half(180, false, true),
            PatternFrame::Black,
            at(900)
        ),
        Ready::Wait
    );
    assert_eq!(
        s.ready(
            &detailed_half(180, false, true),
            PatternFrame::Black,
            at(950)
        ),
        Ready::Collect
    );
}

#[test]
fn a_failed_visibility_proof_restarts_at_white_without_touching_saved_scans() {
    let now = Instant::now();
    let mut editor = editor_with("p");
    let mut s = session(now);
    s.code = Some(GrayCode::new(PW, PH));
    s.decoder = Some(Decoder::new(s.code.as_ref().unwrap(), CW, CH));
    s.frame = 1;
    s.shown = true;
    s.collected.push(frame(10));
    s.reference = Some(thumbnail(&frame(10)));
    s.changed_at = Some(now);
    s.still = 2;
    s.retry_visibility(&mut editor);
    assert!(s.code.is_none());
    assert!(s.decoder.is_none());
    assert_eq!(s.frame, 0);
    assert!(!s.shown);
    assert!(s.collected.is_empty());
    assert!(s.reference.is_none());
    assert!(s.changed_at.is_none());
    assert_eq!(s.still, 0);
    assert!(editor.scan_pattern.is_none());
}

#[test]
fn stripes_the_camera_cannot_see_count_after_the_lag_and_a_blind_camera_is_caught() {
    let t0 = Instant::now();
    let mut s = session(t0);
    // With no picture when the pattern went up, the first fresh one is the reference.
    s.shown_at = t0;
    assert_eq!(s.ready(&frame(50), PatternFrame::White, t0), Ready::Wait);
    assert!(s.reference.is_some());
    // White goes up after black, so it always shows. A picture that never changes, for far
    // longer than any phone runs behind, is a camera that cannot see the projector.
    assert_eq!(
        s.ready(&frame(50), PatternFrame::White, t0 + FIRST_WAIT),
        Ready::Wait
    );
    assert_eq!(
        s.ready(&frame(50), PatternFrame::White, t0 + WHITE_WAIT),
        Ready::Blind
    );
    // A camera twelve seconds behind still shows the white that was up before the scan. The
    // black before white arriving is a change, but light going out, not coming on: white is
    // looked for from there, and its lag is the real one.
    let mut behind = session(t0);
    behind.shown_at = t0;
    behind.reference = Some(thumbnail(&half(200, true)));
    let secs = |s| t0 + Duration::from_secs(s);
    assert_eq!(
        behind.ready(&frame(20), PatternFrame::White, secs(11)),
        Ready::Wait
    );
    assert!(behind.changed_at.is_none(), "black arriving is not white");
    assert_eq!(
        behind.ready(&half(200, true), PatternFrame::White, secs(12)),
        Ready::Wait
    );
    assert!(behind.changed_at.is_some(), "white was seen arriving");
    assert_eq!(behind.lag(), Some(Duration::from_secs(12)));
    // Black is then given twice that lag before the camera is called blind to it.
    behind.shown_at = secs(20);
    behind.changed_at = None;
    behind.reference = Some(thumbnail(&half(200, true)));
    assert_eq!(
        behind.ready(&half(200, true), PatternFrame::Black, secs(43)),
        Ready::Wait
    );
    assert_eq!(
        behind.ready(&half(200, true), PatternFrame::Black, secs(45)),
        Ready::Blind
    );
    // Going from white to black changes nothing: this camera cannot see the projector. It is
    // given far longer than a stripe first, because a phone over Wi-Fi can run seconds behind
    // and calling it blind fails the scan.
    let mut blind = session(t0);
    blind.shown_at = t0;
    blind.reference = Some(thumbnail(&frame(50)));
    assert_eq!(
        blind.ready(&frame(50), PatternFrame::Black, t0 + FIRST_WAIT),
        Ready::Wait
    );
    assert_eq!(
        blind.ready(&frame(50), PatternFrame::Black, t0 + BLIND_WAIT),
        Ready::Blind
    );
    // Black that shows up late, well past the first wait, is simply seen.
    let mut late = session(t0);
    late.shown_at = t0;
    late.reference = Some(thumbnail(&half(200, true)));
    let slow = t0 + FIRST_WAIT + Duration::from_millis(900);
    assert_eq!(
        late.ready(&half(200, true), PatternFrame::Black, slow),
        Ready::Wait
    );
    assert_eq!(
        late.ready(
            &frame(25),
            PatternFrame::Black,
            slow + Duration::from_millis(100)
        ),
        Ready::Wait
    );
    assert!(
        late.changed_at.is_some(),
        "the late black was seen arriving"
    );
    // Once the lag is known and has been measured often enough to know it is steady, an
    // unchanged picture counts after the lag and a margin.
    let mut fine = session(t0);
    fine.lag = Some(Duration::from_millis(300));
    fine.lags = vec![Duration::from_millis(300); 5];
    fine.shown_at = t0;
    fine.reference = Some(thumbnail(&frame(80)));
    let bit = PatternFrame::Bit {
        axis: lumap_vision::graycode::Axis::X,
        bit: 0,
        inverted: false,
    };
    assert_eq!(
        fine.ready(&frame(80), bit, t0 + Duration::from_millis(400)),
        Ready::Wait
    );
    assert_eq!(
        fine.ready(&frame(80), bit, t0 + Duration::from_millis(600)),
        Ready::Collect
    );
}

/// A whole scan of a flat wall through a fake camera which, at its tick `n` (30 a second),
/// shows what the projector showed at tick `source(n)`. Returns the finished session, the
/// editor it scanned for, and how far off the decoded map is from the wall's true shape: the
/// mean error in camera pixels, and the share of the camera's pixels it decoded. A tick no
/// frame was shown at (`usize::MAX`: before the scan) shows the projector all at `before`.
fn scan_through(
    name: &str,
    before: u8,
    source: impl Fn(usize) -> usize + Send + Sync + 'static,
) -> (ScanSession, Editor, f64, f64) {
    let shown: Arc<Mutex<Vec<Option<Arc<Frame>>>>> = Arc::new(Mutex::new(Vec::new()));
    let room = Room::flat_wall(PW, PH, CW, CH);
    let to_camera = room.faces[0].to_camera;
    let cam = CameraModel {
        width: CW,
        height: CH,
        ..CameraModel::default()
    };
    let history = Arc::clone(&shown);
    // The camera's photo of each pattern, taken once: the same pattern photographs the same.
    let photos: Mutex<std::collections::HashMap<usize, Frame>> = Mutex::default();
    let earlier = Arc::new(Frame::solid(PW, PH, [before, before, before, 255]));
    let frames: FrameFn = Arc::new(move |n| {
        let up = match source(n as usize) {
            usize::MAX => Some(Arc::clone(&earlier)),
            tick => history.lock().unwrap().get(tick).cloned().flatten(),
        };
        let key = up.as_ref().map_or(0, |f| Arc::as_ptr(f) as usize);
        let mut photos = photos.lock().unwrap();
        let photo = photos.entry(key).or_insert_with(|| {
            let gray = up.as_ref().map_or_else(
                || Gray::new(PW, PH),
                |f| {
                    Gray::from_rgba(&Rgba {
                        width: f.width,
                        height: f.height,
                        data: f.rgba.clone(),
                    })
                },
            );
            let img = studio::photograph(&room, &gray, &cam);
            Frame {
                width: img.width,
                height: img.height,
                rgba: img.data,
            }
        });
        photo.clone()
    });
    let fake = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        frames,
    ));
    let mut hub = CameraHub::new(Arc::clone(&fake) as Arc<_>);
    let mut editor = editor_with("p");
    let dir = tempfile::tempdir().unwrap();
    let start = Instant::now();
    // The camera opens on a thread of its own. Have it running before the clock starts, so
    // every run photographs the same frames.
    assert!(eventually(|| hub.ensure(name, start).is_some()));
    let mut session = ScanSession::start(
        Kind::Full,
        &editor,
        &["p".into()],
        name,
        dir.path().to_path_buf(),
        start,
    );
    let mut now = start;
    for _ in 0..40_000 {
        shown
            .lock()
            .unwrap()
            .push(editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f)));
        fake.advance();
        session.tick(&mut editor, &mut hub, now);
        if matches!(session.phase(), Phase::Adjust(_)) {
            session.accept();
        }
        now += Duration::from_millis(33);
        if session.finished() {
            break;
        }
        if *session.phase() == Phase::Decoding {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());
    assert_eq!(session.adopt(&mut editor), 1);
    assert!(editor.scan_pattern.is_none(), "the projector is given back");
    // Each decoded camera pixel says which projector pixel lights it; the wall says where
    // that projector pixel really lands.
    let corr = &editor.scans.get("p").unwrap().corr;
    let (mut off, mut read) = (0.0, 0_u32);
    for y in 0..CH {
        for x in 0..CW {
            let Some(lands) = corr.get(x, y).and_then(|p| to_camera.map(p)) else {
                continue;
            };
            off += (lands.x - (f64::from(x) + 0.5)).hypot(lands.y - (f64::from(y) + 0.5));
            read += 1;
        }
    }
    let error = off / f64::from(read.max(1));
    (session, editor, error, f64::from(read) / f64::from(CW * CH))
}

#[test]
fn a_scan_through_a_camera_that_lags_like_a_phone_still_decodes() {
    // The camera shows what the projector showed nine ticks (about 300 ms) earlier.
    let (session, editor, error, read) =
        scan_through("lagging phone (scan test)", 0, |n| n.saturating_sub(9));
    let lag = session.lag().unwrap();
    assert!(lag >= Duration::from_millis(250), "measured lag {lag:?}");
    let scan = editor.scans.get("p").unwrap();
    assert!(scan.stats.coverage > 0.5, "{:?}", scan.stats);
    assert!(
        error < STEADY_ERROR && read > 0.5,
        "error {error:.2} px over {read:.2}"
    );
}

#[test]
fn a_scan_through_a_camera_twelve_seconds_behind_waits_for_it() {
    // A phone on a computer busy with a build: what the projector showed twelve seconds ago,
    // and a wall that was white before the scan began (the camera was being aimed).
    const BEHIND: usize = 12 * 30;
    let (session, _editor, error, read) =
        scan_through("phone twelve seconds behind (scan test)", 255, |n| {
            n.checked_sub(BEHIND).unwrap_or(usize::MAX)
        });
    let lag = session.lag().unwrap();
    assert!(
        (Duration::from_secs(11)..Duration::from_secs(14)).contains(&lag),
        "measured lag {lag:?}"
    );
    assert_eq!(session.tally.missed, 0, "{:?}", session.tally);
    assert!(
        error < STEADY_ERROR && read > 0.5,
        "error {error:.2} px over {read:.2} of the picture; {:?}",
        session.tally
    );
}

/// The mean error, in camera pixels, of a scan through a camera that keeps to its lag. A
/// camera that does not must do no worse.
const STEADY_ERROR: f64 = 1.0;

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
        late + STALL - Duration::from_millis(1),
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
    let almost = t0 + CAMERA_START - Duration::from_millis(1);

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
        t0 + CAMERA_SLOW - Duration::from_millis(1),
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
fn the_black_before_white_stays_until_white_can_be_seen_arriving() {
    let name = "camera for the black before white (scan test)";
    let shown = Arc::new(Mutex::new(frame(0)));
    let source = Arc::clone(&shown);
    let cameras = FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(move |_| (**source.lock().unwrap()).clone()),
    );
    let stream = cameras.open(name, &CaptureSettings::default()).unwrap();
    let show = |f: Arc<Frame>| {
        *shown.lock().unwrap() = f;
        cameras.advance();
    };
    // A wall the projector lights over the left third of the picture, in a lit room.
    let wall = |v: u8| {
        Arc::new(Frame::from_fn(CW, CH, |x, _| {
            let l = if x < CW / 3 { v } else { 60 };
            [l, l, l, 255]
        }))
    };
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut editor = editor_with("p");
    let mut lead = |s: &mut ScanSession, ms: u64| {
        s.leading(&mut editor, stream.as_ref(), "p", (PW, PH), at(ms))
    };

    // Black goes up at once, before the camera has sent anything, and stays while a phone
    // sends its loading screen: that turning into the room is not light coming on.
    let mut s = session(t0);
    assert!(lead(&mut s, 0));
    assert!(lead(&mut s, 100));
    s.live_since = Some(at(200));
    show(frame(0));
    assert!(lead(&mut s, 5_000));
    // The room appears. Black stays a little longer, so white goes up over a real picture.
    show(wall(220));
    assert!(lead(&mut s, 5_100));
    assert!(lead(&mut s, 6_499));
    assert!(!lead(&mut s, 6_500));
    assert_eq!(s.phase(), &Phase::Showing);

    // A room too dark to show anything is not taken for a loading screen for ever.
    let mut s = session(t0);
    s.live_since = Some(t0);
    show(frame(0));
    assert!(lead(&mut s, 0));
    assert!(lead(&mut s, 11_000));
    assert!(lead(&mut s, 12_000));
    assert!(!lead(&mut s, 12_600));

    // A camera that shows the light going out has black in its picture: no need to wait.
    let mut s = session(t0);
    s.live_since = Some(t0);
    show(wall(220));
    assert!(lead(&mut s, 0));
    assert!(lead(&mut s, 100));
    show(wall(10));
    assert!(!lead(&mut s, 200));

    // After a white the camera never showed, black is held until it does show that...
    let mut s = session(t0);
    (s.live_since, s.lead_sure) = (Some(t0), true);
    show(wall(220));
    assert!(lead(&mut s, 0));
    assert!(lead(&mut s, 100));
    assert!(lead(&mut s, 20_000));
    show(wall(10));
    assert!(!lead(&mut s, 20_100));
    assert!(s.problems().is_empty());
    // ...and a camera that shows neither sees nothing of this projector.
    let mut s = session(t0);
    (s.live_since, s.lead_sure) = (Some(t0), true);
    show(wall(220));
    assert!(lead(&mut s, 0));
    let almost = u64::try_from(WHITE_WAIT.as_millis()).unwrap() - 1;
    assert!(lead(&mut s, almost));
    assert!(s.problems().is_empty());
    assert!(lead(&mut s, almost + 1));
    assert!(
        s.problems()[0].contains("go on and off"),
        "{:?}",
        s.problems()
    );
    assert_eq!(s.phase(), &Phase::Decoding);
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
    let dir = std::path::PathBuf::from(std::env::var("LUMAP_CAPTURES").unwrap());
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
    let t = std::time::Instant::now();
    let grey = Gray::from_rgba(&eye);
    let _ = lumap_vision::features::canny(&lumap_vision::features::blur(&grey, 1.2), 25.0, 70.0);
    eprintln!("edges {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let found = lumap_vision::find::find_surfaces(
        &eye,
        Some(&inverse.cam),
        &lumap_vision::find::FindSettings::default(),
    );
    eprintln!("find {:?} ({} found)", t.elapsed(), found.len());
    let t = std::time::Instant::now();
    let _ = lumap_vision::snap::SnapIndex::build(&eye);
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
    let dir = std::path::PathBuf::from(std::env::var("LUMAP_SCAN_FOLDER").unwrap());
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
