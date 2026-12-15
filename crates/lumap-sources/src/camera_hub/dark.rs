//! Watching a running camera for a picture with nothing behind it.
//!
//! A phone streamed as a webcam whose camera stopped (locked, too hot, taken by another app)
//! goes on sending frames: plain black, or a sign on black. The stream never ends, so nothing
//! would ever open it afresh, and opening it afresh is often all it takes. [`Dark`] looks at
//! each new picture of a stream and says when it has shown nothing for too long.

use crate::live_input::camera::CameraStream;
use std::time::{Duration, Instant};

/// How long a stream may send no picture (see `lumap_core::feed::is_dead`) before it is opened
/// afresh: longer than the few seconds of black and spinner a phone sends while it connects.
const FIRST: Duration = Duration::from_secs(8);
/// That doubles each time opening afresh brings no picture, up to this.
const SLOWEST: Duration = Duration::from_mins(1);
/// How long a sign on black is left up at least (see `lumap_core::feed::is_sign`). A spinner
/// is a phone still connecting, which on a busy computer takes far longer than `FIRST`, and
/// opening the stream afresh only makes it start again; a padlock is a phone waiting for its
/// owner, which nothing hurries.
const SIGN: Duration = Duration::from_secs(30);
/// What a stream stopped for sending no picture says of itself.
pub const WENT_DARK: &str = "the camera is sending no picture. If it is a phone, its \
                                    camera has paused: check it is unlocked, not too hot, and \
                                    that no other app took it";

/// The same of a phone that shows a sign instead, a padlock mostly: what it waits for is known.
pub const WENT_PAUSED: &str = "the camera is sending no picture, only a sign: the phone is \
                                      locked or its camera has paused. Unlock it, and check \
                                      that it is not too hot and that no other app took its \
                                      camera";

/// How long a stream has sent no picture, and how long that is borne.
pub(super) struct Dark {
    /// The stream's frame count when its picture was last looked at.
    seen: u64,
    since: Option<Instant>,
    patience: Duration,
    /// A sign has shown since `since`, not only plain black.
    sign: bool,
    /// It has sent no picture for `FIRST` or longer.
    stuck: bool,
    /// A sign has shown since the last real picture, over however many streams.
    paused: bool,
}

impl Default for Dark {
    fn default() -> Self {
        Self {
            seen: u64::MAX,
            since: None,
            patience: FIRST,
            sign: false,
            stuck: false,
            paused: false,
        }
    }
}

impl Dark {
    /// True once `stream` has sent nothing but black or a sign on black for longer than is
    /// borne: time to open it afresh. Each time that brings no picture the next wait is twice
    /// as long; the first real picture makes it short again. A sign is borne longer than
    /// plain black (`SIGN`).
    pub(super) fn gone(&mut self, stream: &dyn CameraStream, now: Instant) -> bool {
        use lumap_core::feed::{is_dead, is_sign};
        let seen = stream.frames_seen();
        if seen != self.seen {
            self.seen = seen;
            let picture = stream.latest();
            if !picture
                .as_ref()
                .is_some_and(|f| is_dead(f.width, f.height, &f.rgba))
            {
                (self.since, self.sign, self.stuck) = (None, false, false);
                if seen > 0 {
                    (self.patience, self.paused) = (FIRST, false);
                }
                return false;
            }
            self.sign |= picture.is_some_and(|f| is_sign(f.width, f.height, &f.rgba));
            self.paused |= self.sign;
            self.since.get_or_insert(now);
        }
        let Some(since) = self.since else {
            return false;
        };
        let waited = now.saturating_duration_since(since);
        self.stuck = waited >= FIRST;
        let borne = if self.sign {
            self.patience.max(SIGN)
        } else {
            self.patience
        };
        if waited < borne {
            return false;
        }
        (self.since, self.sign) = (None, false);
        self.patience = (self.patience * 2).min(SLOWEST);
        true
    }

    /// The stream it watched is gone: the next one is watched from its first picture. How long
    /// black is borne stays as it was until a stream shows the room.
    pub(super) fn forget(&mut self) {
        (self.seen, self.since, self.sign, self.stuck) = (u64::MAX, None, false, false);
    }

    /// What to say of a camera that sends no picture.
    pub(super) const fn words(&self) -> &'static str {
        if self.paused {
            WENT_PAUSED
        } else {
            WENT_DARK
        }
    }

    /// True while the last picture had nothing on it.
    pub(super) fn blank(&self) -> bool {
        self.since.is_some()
    }

    /// True while the camera sends no picture: its stream has shown nothing for a while, or
    /// was opened afresh for that and has yet to show the room.
    pub(super) fn waiting(&self) -> bool {
        self.stuck || self.patience > FIRST
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{CameraHub, CameraStatus};
    use super::*;
    use crate::live_input::camera::{CameraBackend, CameraInfo, CaptureSettings, FakeCamera};
    use crate::Frame;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// A phone whose camera has paused: every stream opened before `back` is set sends black
    /// for as long as it stays open, and one opened after shows the room.
    struct Paused {
        name: &'static str,
        black: FakeCamera,
        room: FakeCamera,
        back: AtomicBool,
    }

    impl Paused {
        /// A phone that sends plain black while paused.
        fn hub(name: &'static str) -> (Arc<Self>, CameraHub) {
            Self::showing(name, Frame::solid(8, 4, [0, 0, 0, 255]))
        }

        /// A phone that sends `paused` until its camera is back.
        fn showing(name: &'static str, paused: Frame) -> (Arc<Self>, CameraHub) {
            let fake = |frame: Frame| {
                FakeCamera::stepped(
                    vec![CameraInfo::new(name, name)],
                    Arc::new(move |_| frame.clone()),
                )
            };
            let phone = Arc::new(Self {
                name,
                black: fake(paused),
                room: fake(Frame::solid(8, 4, [90, 90, 90, 255])),
                back: AtomicBool::new(false),
            });
            let hub = CameraHub::new(Arc::clone(&phone) as Arc<dyn CameraBackend>);
            (phone, hub)
        }

        /// One camera frame, then the app's frames at `at` (ask, then tick) until no attempt
        /// to open the camera is under way, or two seconds of real time have gone: cameras
        /// open on another thread. Returns the stream, the status and how long black is borne.
        fn frame(
            &self,
            h: &mut CameraHub,
            at: Instant,
        ) -> (Arc<dyn CameraStream>, CameraStatus, Duration) {
            self.black.advance();
            self.room.advance();
            let deadline = Instant::now() + Duration::from_secs(2);
            let stream = loop {
                let got = h.ensure(self.name, at);
                h.tick();
                let opening = h.wanted.iter().any(|w| w.camera.opening());
                if !opening || Instant::now() > deadline {
                    break got.unwrap();
                }
                std::thread::sleep(Duration::from_millis(1));
            };
            (stream, h.status(), h.wanted[0].dark.patience)
        }
    }

    impl CameraBackend for Paused {
        fn list(&self) -> Vec<CameraInfo> {
            self.room.list()
        }

        fn open(
            &self,
            device: &str,
            settings: &CaptureSettings,
        ) -> Result<Arc<dyn CameraStream>, crate::SourceError> {
            if self.back.load(Ordering::Acquire) {
                self.room.open(device, settings)
            } else {
                self.black.open(device, settings)
            }
        }
    }

    #[test]
    fn a_camera_that_sends_no_picture_is_opened_afresh_ever_less_often() {
        let (phone, mut h) = Paused::hub("Phone that paused");
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let (first, ..) = phone.frame(&mut h, at(0));
        // Black while a phone connects is nothing to act on.
        for secs in [1, 5, 8] {
            let (s, status, _) = phone.frame(&mut h, at(secs));
            assert!(s.error().is_none(), "{secs} s in");
            assert!(matches!(status, CameraStatus::On { .. }));
        }
        // Black for eight seconds is a camera that stopped: the stream is ended and says why.
        let held = h.ensure(phone.name, at(9)).unwrap();
        assert!(std::ptr::addr_eq(Arc::as_ptr(&held), Arc::as_ptr(&first)));
        assert!(held.error().is_some_and(|why| why.contains("no picture")));
        // It is opened afresh without anyone asking. The phone is still paused, so that brings
        // no picture: the camera still counts as failed, and the next time is left twice as
        // long.
        let (second, status, patience) = phone.frame(&mut h, at(9));
        assert!(!std::ptr::addr_eq(
            Arc::as_ptr(&second),
            Arc::as_ptr(&first)
        ));
        assert!(second.error().is_none());
        assert!(matches!(status, CameraStatus::Failed(why) if why.contains("no picture")));
        assert!(h
            .problem(phone.name)
            .is_some_and(|why| why.contains("unlocked")));
        assert_eq!((phone.black.opens(), patience), (2, FIRST * 2));
        for secs in [10, 18, 25] {
            let (s, ..) = phone.frame(&mut h, at(secs));
            assert!(s.error().is_none(), "{secs} s in");
        }
        assert!(h.ensure(phone.name, at(26)).unwrap().error().is_some());
        // The phone's camera is running again: the next fresh stream shows the room, and
        // black is borne no longer than at first.
        phone.back.store(true, Ordering::Release);
        phone.frame(&mut h, at(26));
        let (back, status, patience) = phone.frame(&mut h, at(27));
        assert!(back.error().is_none());
        assert_eq!(back.latest().unwrap().rgba[0], 90);
        assert!(matches!(status, CameraStatus::On { .. }));
        assert_eq!(h.problem(phone.name), None);
        assert_eq!((phone.room.opens(), patience), (1, FIRST));
    }

    #[test]
    fn a_phone_that_shows_a_sign_is_left_longer_before_it_is_opened_afresh() {
        // A small hard-edged drawing on black: a spinner, a padlock, a crossed-out phone.
        let sign = Frame::from_fn(64, 36, |x, y| {
            if (28..36).contains(&x) && (16..20).contains(&y) {
                [255; 4]
            } else {
                [0, 0, 0, 255]
            }
        });
        let (phone, mut h) = Paused::showing("Phone that is connecting", sign);
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        phone.frame(&mut h, at(0));
        for secs in [1, 5, 8] {
            let (s, status, _) = phone.frame(&mut h, at(secs));
            assert!(s.error().is_none(), "{secs} s in");
            assert!(matches!(status, CameraStatus::On { .. }));
        }
        // Eight seconds of it and the card says the camera sends no picture. The stream stays:
        // a phone that is still connecting would only start again.
        for secs in [9, 20, 30] {
            let (s, status, _) = phone.frame(&mut h, at(secs));
            assert!(s.error().is_none(), "{secs} s in");
            assert!(matches!(status, CameraStatus::Failed(why) if why.contains("no picture")));
        }
        assert_eq!(phone.black.opens(), 1);
        // Half a minute of it is long enough to try a fresh stream, which shows the room.
        phone.back.store(true, Ordering::Release);
        assert!(h.ensure(phone.name, at(31)).unwrap().error().is_some());
        phone.frame(&mut h, at(31));
        let (back, status, patience) = phone.frame(&mut h, at(32));
        assert_eq!(back.latest().unwrap().rgba[0], 90);
        assert!(matches!(status, CameraStatus::On { .. }));
        assert_eq!((phone.room.opens(), patience), (1, FIRST));
    }

    #[test]
    fn a_scan_keeps_a_camera_that_shows_black_while_its_projector_is_dark() {
        let (phone, mut h) = Paused::hub("Phone in a dark room");
        let start = Instant::now();
        phone.frame(&mut h, start);
        for secs in [1, 9, 60, 200] {
            phone.black.advance();
            let at = start + Duration::from_secs(secs);
            let kept = h.ensure_through_black(phone.name, at).unwrap();
            assert!(kept.error().is_none(), "{secs} s into the scan");
            assert!(matches!(h.status(), CameraStatus::On { .. }));
            h.tick();
        }
        assert_eq!(phone.black.opens(), 1);
        // The scan is over: black is borne as long as ever, counted from now.
        let after = |secs: u64| start + Duration::from_secs(200 + secs);
        phone.black.advance();
        assert!(h.ensure(phone.name, after(7)).unwrap().error().is_none());
        assert!(h.ensure(phone.name, after(8)).unwrap().error().is_some());
    }
}
