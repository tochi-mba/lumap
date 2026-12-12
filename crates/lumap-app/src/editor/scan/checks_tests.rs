//! What a scan does before a projector's first pattern, against a camera that shows whatever
//! the test gives it: the black the projector starts with, and a phone that sends a sign in
//! place of the room.

#![allow(clippy::unwrap_used)]

use super::super::tests::{editor_with, frame, session, CH, CW, PH, PW};
use super::super::*;
use lumap_sources::live_input::camera::{
    CameraBackend, CameraInfo, CameraStream, CaptureSettings, FakeCamera,
};
use std::sync::Mutex;

/// A camera whose picture the test sets.
struct Feed {
    shown: Arc<Mutex<Arc<Frame>>>,
    cameras: FakeCamera,
    stream: Arc<dyn CameraStream>,
}

impl Feed {
    /// Running cameras are shared by name across the whole process, so each test names its own.
    fn new(name: &str) -> Self {
        let shown = Arc::new(Mutex::new(frame(0)));
        let source = Arc::clone(&shown);
        let cameras = FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(move |_| (**source.lock().unwrap()).clone()),
        );
        let stream = cameras.open(name, &CaptureSettings::default()).unwrap();
        Self {
            shown,
            cameras,
            stream,
        }
    }

    /// The camera's next picture.
    fn show(&self, picture: Arc<Frame>) {
        *self.shown.lock().unwrap() = picture;
        self.cameras.advance();
    }
}

/// A wall the projector lights at `v` over the left third of the picture, in a lit room.
fn wall(v: u8) -> Arc<Frame> {
    Arc::new(Frame::from_fn(CW, CH, |x, _| {
        let l = if x < CW / 3 { v } else { 60 };
        [l, l, l, 255]
    }))
}

/// A white ring on black: what a phone sends while it connects. Its padlock and its
/// crossed-out phone are the same kind of picture.
fn sign() -> Arc<Frame> {
    Arc::new(Frame::from_fn(CW, CH, |x, y| {
        let (dx, dy) = (f64::from(x) - 64.0, f64::from(y) - 36.0);
        let r = (dx * dx + dy * dy).sqrt();
        if (7.0..9.5).contains(&r) {
            [255; 4]
        } else {
            [0, 0, 0, 255]
        }
    }))
}

#[test]
fn the_black_before_white_stays_until_white_can_be_seen_arriving() {
    let feed = Feed::new("camera for the black before white (scan test)");
    let show = |f: Arc<Frame>| feed.show(f);
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut editor = editor_with("p");
    let mut lead = |s: &mut ScanSession, ms: u64| {
        s.leading(&mut editor, feed.stream.as_ref(), "p", (PW, PH), at(ms))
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
    assert!(!s.camera_blank());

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
fn a_phone_that_shows_a_sign_is_waited_for_and_the_scan_carries_on_when_the_room_is_back() {
    let feed = Feed::new("camera that shows a sign (scan test)");
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut editor = editor_with("p");
    let mut lead = |s: &mut ScanSession, ms: u64| {
        s.leading(&mut editor, feed.stream.as_ref(), "p", (PW, PH), at(ms))
    };

    // A locked phone: its sign is still up long after any loading screen would have gone. No
    // room looks like it, so the scan lights nothing and waits, and the sheet says why.
    let mut s = session(t0);
    s.live_since = Some(t0);
    feed.show(sign());
    assert!(lead(&mut s, 0));
    assert!(lead(&mut s, 100));
    assert!(s.camera_blank());
    assert!(lead(&mut s, 20_000));
    assert_eq!((s.phase(), s.tally.blanks), (&Phase::Showing, 1));
    // A spinner between two turns is plain black: still the sign.
    feed.show(frame(0));
    assert!(lead(&mut s, 21_000));
    assert!(s.camera_blank());
    // The phone is unlocked and the room appears: black stays its usual while, then white.
    feed.show(wall(220));
    assert!(lead(&mut s, 21_500));
    assert!(!s.camera_blank());
    assert!(lead(&mut s, 22_499));
    assert!(!lead(&mut s, 22_500));
    assert_eq!(s.phase(), &Phase::Showing);

    // Plain black long after a sign is a dark room again, not that sign: the sheet stops
    // asking for the phone, and black is held no longer than for any room too dark to tell.
    let mut s = session(t0);
    s.live_since = Some(t0);
    feed.show(sign());
    assert!(lead(&mut s, 0));
    assert!(lead(&mut s, 100));
    feed.show(frame(0));
    assert!(lead(&mut s, 5_000));
    assert!(!s.camera_blank());
    assert!(!lead(&mut s, 13_000));

    // A sign that stays: the scan stops and says what to do with the phone.
    let mut s = session(t0);
    s.live_since = Some(t0);
    feed.show(sign());
    assert!(lead(&mut s, 0));
    assert!(lead(&mut s, 100));
    let last = 100 + u64::try_from(BLANK_DROP.as_millis()).unwrap();
    assert!(lead(&mut s, last - 1));
    assert_eq!(s.phase(), &Phase::Showing);
    assert!(lead(&mut s, last));
    assert!(matches!(s.phase(), Phase::Failed(why) if why.contains("a sign, not the room")));
    assert!(s.problems().is_empty());
}

#[test]
fn a_camera_that_sends_plain_black_is_given_one_white_not_two() {
    let name = "phone that sends black (scan test)";
    let cameras = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|_| Frame::solid(CW, CH, [0, 0, 0, 255])),
    ));
    let mut hub = crate::editor::camera::fakes::listed(CameraHub::new(
        Arc::clone(&cameras) as Arc<dyn CameraBackend>
    ));
    let mut editor = editor_with("p");
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let root = dir.path().to_path_buf();
    let mut s = ScanSession::start(Kind::Full, &editor, &["p".into()], name, root, t0);
    // A frame of the app and one of the camera every tenth of a second of scan time, which
    // only runs once the camera has opened (that happens on a thread of its own).
    let (mut at, real) = (t0, Instant::now());
    while s.problems().is_empty() && at < t0 + Duration::from_secs(120) {
        assert!(
            real.elapsed() < Duration::from_secs(60),
            "the camera never opened"
        );
        cameras.advance();
        s.tick(&mut editor, &mut hub, at);
        if s.camera_starting() {
            std::thread::sleep(Duration::from_millis(1));
        } else {
            at += Duration::from_millis(100);
        }
    }
    // Plain black may be a dark room, so the wall is lit and white is waited for. A picture
    // still black through and through after that has no camera behind it: the scan says so
    // then, and does not light the wall a second time for a camera that cannot show it.
    assert!(
        s.problems()[0].contains("blank picture"),
        "{:?}",
        s.problems()
    );
    let took = at.duration_since(t0);
    assert!(
        took > WHITE_WAIT && took < WHITE_WAIT + Duration::from_secs(20),
        "{took:?}"
    );
}

#[test]
fn waiting_for_camera_tracks_sleeping_camera_then_starts_scan_on_real_frame() {
    let feed = Feed::new("camera waiting-for-real-frame scan test");
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut editor = editor_with("p");
    let mut s = session(t0);
    s.live_since = Some(t0);
    // Start lead-in and feed a sleeping phone sign: waiting_for_camera() stays true.
    assert!(s.leading(&mut editor, feed.stream.as_ref(), "p", (PW, PH), at(0)));
    feed.show(sign());
    assert!(s.leading(&mut editor, feed.stream.as_ref(), "p", (PW, PH), at(200)));
    assert!(s.waiting_for_camera());
    // Real room picture arrives: waiting_for_camera() clears and scan advances cleanly.
    feed.show(wall(220));
    assert!(s.leading(&mut editor, feed.stream.as_ref(), "p", (PW, PH), at(500)));
    assert!(!s.waiting_for_camera());
    assert!(!s.leading(&mut editor, feed.stream.as_ref(), "p", (PW, PH), at(2100)));
}
