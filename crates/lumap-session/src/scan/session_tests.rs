//! Scan sessions against fake cameras: when a frame counts as a photo of the pattern that is up
//! (a camera that lags, one that settles, one that cannot see the projector), and a whole scan
//! through a camera that lags like a phone streamed as a webcam.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::sync::{difference, reshaped, FIRST_WAIT, THUMB};
use super::*;
use crate::camera::fakes::eventually;
use crate::camera::CameraHub;
use lumap_core::project::{Output, Project};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FrameFn};
use lumap_vision::studio::{self, CameraModel, Room};
use std::sync::Mutex;

/// A projector small enough to scan quickly in a debug build.
pub(super) const PW: u32 = 64;
pub(super) const PH: u32 = 36;
/// The camera watching it.
pub(super) const CW: u32 = 128;
pub(super) const CH: u32 = 72;

pub(super) fn editor_with(id: &str) -> Editor {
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
        display: None,
    });
    Editor::new(project, None)
}

pub(super) fn frame(v: u8) -> Arc<Frame> {
    Arc::new(Frame::solid(CW, CH, [v, v, v, 255]))
}

/// A frame lit on its left half (or its right half), at brightness `v`.
pub(super) fn half(v: u8, left: bool) -> Arc<Frame> {
    Arc::new(Frame::from_fn(CW, CH, |x, _| {
        let lit = (x < CW / 2) == left;
        let l = if lit { v } else { v / 8 };
        [l, l, l, 255]
    }))
}

/// A half-pattern over fine room detail; `focused=false` models an autofocus pulse.
pub(super) fn detailed_half(v: u8, left: bool, focused: bool) -> Arc<Frame> {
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

pub(super) fn session(now: Instant) -> ScanSession {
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
pub(super) fn scan_through(
    name: &str,
    before: u8,
    source: impl Fn(usize) -> usize + Send + Sync + 'static,
) -> (ScanSession, Editor, f64, f64) {
    let room = Room::flat_wall(PW, PH, CW, CH);
    let to_camera = room.faces[0].to_camera;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut editor) = run_scan(name, before, source, usize::MAX, dir.path());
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

/// [`scan_through`]'s scan for a show saved as `dir/show.lumap.toml` (its scans are kept in
/// `dir/show.scan`), run until it ends however it ends. From the
/// `grow_after`th picture the projector showed, the camera photographs it half as big again.
pub(super) fn run_scan(
    name: &str,
    before: u8,
    source: impl Fn(usize) -> usize + Send + Sync + 'static,
    grow_after: usize,
    dir: &std::path::Path,
) -> (ScanSession, Editor) {
    run_scan_with(name, before, source, grow_after, dir, |_, _| {})
}

/// [`run_scan`], calling `between` before every tick, to change the editor mid-scan.
pub(super) fn run_scan_with(
    name: &str,
    before: u8,
    source: impl Fn(usize) -> usize + Send + Sync + 'static,
    grow_after: usize,
    dir: &std::path::Path,
    between: impl FnMut(&ScanSession, &mut Editor),
) -> (ScanSession, Editor) {
    run_scan_as(name, before, source, grow_after, dir, |s| s, between)
}

/// [`run_scan_with`], with `prepare` having the session before its first tick.
pub(super) fn run_scan_as(
    name: &str,
    before: u8,
    source: impl Fn(usize) -> usize + Send + Sync + 'static,
    grow_after: usize,
    dir: &std::path::Path,
    prepare: impl FnOnce(ScanSession) -> ScanSession,
    mut between: impl FnMut(&ScanSession, &mut Editor),
) -> (ScanSession, Editor) {
    let shown: Arc<Mutex<Vec<Option<Arc<Frame>>>>> = Arc::new(Mutex::new(Vec::new()));
    let room = Room::flat_wall(PW, PH, CW, CH);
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
        let grown = photos.len() >= grow_after;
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
            let img = studio::photograph_numbered(&room, &gray, &cam, n);
            if grown {
                // The camera switched to a bigger picture of the same view.
                let (w, h) = (img.width * 3 / 2, img.height * 3 / 2);
                return Frame::from_fn(w, h, |x, y| {
                    let i = ((y * 2 / 3 * img.width + x * 2 / 3) * 4) as usize;
                    [img.data[i], img.data[i + 1], img.data[i + 2], 255]
                });
            }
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
    editor.path = Some(dir.join("show.lumap.toml"));
    let start = Instant::now();
    // The camera opens on a thread of its own. Have it running before the clock starts, so
    // every run photographs the same frames.
    assert!(eventually(|| hub.ensure(name, start).is_some()));
    let root = editor.scan_root();
    let session = ScanSession::start(Kind::Full, &editor, &["p".into()], name, root, start);
    let mut session = prepare(session);
    let mut now = start;
    for _ in 0..40_000 {
        shown
            .lock()
            .unwrap()
            .push(editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f)));
        fake.advance();
        between(&session, &mut editor);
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
    (session, editor)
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
    // What it found out about itself outlives the scan, and it need not be done again.
    let checked = session.checked("p").unwrap();
    assert_eq!(checked.closing, None, "{checked:?}");
    assert!(checked.placed.is_some());
    let judged = crate::scan::verdict::judge(&scan, Some(checked));
    assert_ne!(
        judged.verdict,
        crate::scan::verdict::Verdict::Again,
        "{judged:?}"
    );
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
pub(super) const STEADY_ERROR: f64 = 1.0;
