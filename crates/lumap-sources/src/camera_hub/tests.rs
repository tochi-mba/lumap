#![allow(clippy::unwrap_used)]
use super::fakes::{eventually, listed, Slow, SlowList};
use super::*;
use crate::live_input::camera::{CaptureSettings, FakeCamera, FIRST_RETRY, SLOWEST_RETRY};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Runs frames that ask `h` for `device` at `at` (ask, then tick) until `done`, or until
/// two seconds of real time have gone: cameras open on another thread. Returns the last
/// answer.
fn frames(
    h: &mut CameraHub,
    device: &str,
    at: Instant,
    done: impl Fn(&CameraHub) -> bool,
) -> Option<Arc<dyn CameraStream>> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let got = h.ensure(device, at);
        h.tick();
        if done(h) || Instant::now() > deadline {
            return got;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_hub_lists_resolves_opens_and_closes_when_the_frame_stops_using_it() {
    let name = "Fake cam";
    let mut h = listed(CameraHub::new(Arc::new(FakeCamera::solid(
        name,
        8,
        4,
        [10, 20, 30, 255],
    ))));
    assert_eq!(h.devices().len(), 1);
    assert_eq!(h.resolve("").as_deref(), Some(name));
    assert_eq!(h.resolve("Other").as_deref(), Some("Other"));
    // A show that names no camera keeps the one the last show chose, while it is there.
    assert_eq!(h.resolve_kept("").as_deref(), Some(name));
    assert_eq!(h.resolve_kept("Phone").as_deref(), Some("Phone"));
    assert_eq!(
        h.resolve_kept("").as_deref(),
        Some(name),
        "the phone is gone"
    );
    let two = ["Lid", "Phone"];
    assert_eq!(
        kept_or_first(Some("Phone"), two.into_iter()).as_deref(),
        Some("Phone")
    );
    assert_eq!(kept_or_first(None, two.into_iter()).as_deref(), Some("Lid"));
    assert_eq!(kept_or_first(Some("Phone"), [].into_iter()), None);
    assert_eq!(h.status(), CameraStatus::Off);
    let now = Instant::now();
    frames(&mut h, name, now, |h| h.current().is_some());
    let s = h.ensure(name, now).unwrap();
    assert_eq!(s.size(), (8, 4));
    assert_eq!(h.latest(name, now).unwrap().width, 8);
    assert!(matches!(h.status(), CameraStatus::On { .. }));
    h.tick();
    assert!(h.current().is_some(), "used in this frame");
    h.tick();
    assert!(h.current().is_none(), "closed on the first unused frame");
    assert_eq!(h.status(), CameraStatus::Off);
    h.refresh();
    assert_eq!(h.devices().len(), 1);
    h.ensure(name, now);
    h.close();
    assert_eq!(h.status(), CameraStatus::Off);
}

#[test]
fn listing_the_cameras_never_holds_up_the_frame_that_asks() {
    let name = "Camera slow to be listed (hub test)";
    let (system, list, mut h) = SlowList::hub(FakeCamera::solid(name, 8, 4, [10, 20, 30, 255]));
    let now = Instant::now();
    // Nothing lists the cameras until something asks for them.
    assert!(!h.looking());
    assert_eq!(h.look_again(now), None);
    assert_eq!(system.entered(), 0);
    // The frame that first asks has its answer at once, though the system has not given
    // the list: were it fetched on this thread, this call would never return.
    assert!(h.devices().is_empty());
    assert!(h.looking(), "empty means not known yet");
    assert_eq!(h.resolve(""), None, "the first camera is not known yet");
    assert_eq!(h.resolve(name).as_deref(), Some(name), "a chosen one is");
    assert_eq!(h.look_again(now), Some(LOOK), "frames keep coming");
    assert!(eventually(|| system.entered() == 1), "the list is coming");
    // Frames go by while it comes. None of them waits, and none asks the system again.
    for _ in 0..500 {
        assert!(h.devices().is_empty());
        h.tick();
    }
    assert_eq!(system.entered(), 1);
    // The list arrives, and is taken in by a frame that does not even ask for it.
    list.send(()).unwrap();
    assert!(eventually(|| {
        h.tick();
        !h.looking()
    }));
    assert_eq!(h.look_again(now), None);
    assert_eq!(h.resolve("").as_deref(), Some(name));
    assert_eq!(h.devices().len(), 1);
    assert_eq!(system.entered(), 1, "listed once");

    // Looking again keeps the list it has until the new one arrives.
    h.refresh();
    assert!(h.looking());
    assert!(eventually(|| system.entered() == 2));
    for _ in 0..100 {
        assert_eq!(h.devices().len(), 1);
        assert_eq!(h.resolve("").as_deref(), Some(name));
    }
    list.send(()).unwrap();
    assert!(eventually(|| {
        h.devices();
        !h.looking()
    }));
    assert_eq!(h.devices().len(), 1);
    assert_eq!(system.entered(), 2);
    // Opening its camera was never held up by the listing.
    assert!(frames(&mut h, name, now, |h| h.current().is_some()).is_some());
}

#[test]
fn opening_a_camera_never_holds_up_the_frame_that_asks() {
    let name = "Phone that takes its time";
    let (slow, open, mut h) = Slow::hub(FakeCamera::solid(name, 8, 4, [9, 9, 9, 255]));
    let start = Instant::now();
    // The frame that first asks has its answer at once, though the camera has not opened:
    // were the attempt made on this thread, this call would never return.
    assert!(h.ensure(name, start).is_none());
    assert!(h.starting(name));
    assert_eq!(h.status(), CameraStatus::Starting);
    assert_eq!(h.look_again(start), Some(LOOK));
    assert!(eventually(|| slow.entered() == 1), "the camera is opening");
    // Frames go by while it opens. None of them waits, and none starts a second attempt.
    for ms in 0..500 {
        assert!(h.ensure(name, start + Duration::from_millis(ms)).is_none());
        h.tick();
    }
    assert_eq!(slow.entered(), 1);
    assert!(h.starting(name));
    assert!(h.problem(name).is_none());
    // The camera opens: its stream is there on a frame soon after.
    open.send(()).unwrap();
    let later = start + Duration::from_secs(1);
    let stream = frames(&mut h, name, later, |h| h.current().is_some()).unwrap();
    assert_eq!(stream.size(), (8, 4));
    assert!(!h.starting(name));
    assert!(matches!(h.status(), CameraStatus::On { .. }));
    assert_eq!(h.look_again(later), None, "nothing left to look for");
    assert_eq!(slow.entered(), 1);
}

#[test]
fn a_camera_nobody_wants_any_more_is_closed_as_soon_as_it_opens() {
    let name = "Phone asked for and let go";
    let (slow, open, mut h) = Slow::hub(FakeCamera::solid(name, 8, 4, [9, 9, 9, 255]));
    let start = Instant::now();
    assert!(h.ensure(name, start).is_none());
    assert!(eventually(|| slow.entered() == 1));
    // The picture that asked for it is closed while the camera is still opening.
    h.tick();
    h.tick();
    assert_eq!(h.status(), CameraStatus::Off);
    assert_eq!(h.look_again(start), None);
    // It opens after all: nothing holds the stream, so the camera goes off again.
    open.send(()).unwrap();
    assert!(eventually(|| slow.inner.opens() == 1));
    assert!(eventually(|| slow.inner.advance() == 0), "left running");
    assert!(h.current().is_none());
    // Asked for again, it starts afresh.
    open.send(()).unwrap();
    assert!(frames(&mut h, name, start, |h| h.current().is_some()).is_some());
    assert_eq!(slow.inner.opens(), 2);
}

#[test]
fn two_cameras_wanted_in_the_same_frame_both_run() {
    let (wall, desk) = ("Wall camera (hub test)", "Desk webcam (hub test)");
    let fake = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(wall, wall), CameraInfo::new(desk, desk)],
        Arc::new(|_| Frame::solid(8, 4, [5, 5, 5, 255])),
    ));
    let mut h = CameraHub::new(Arc::clone(&fake) as Arc<dyn CameraBackend>);
    let now = Instant::now();
    // The tracker asks for the desk webcam and a preview for the wall camera, every frame.
    let both = |h: &mut CameraHub| {
        let got = (h.ensure(desk, now).is_some(), h.ensure(wall, now).is_some());
        h.tick();
        got
    };
    assert_eq!(both(&mut h), (false, false));
    assert!(eventually(|| fake.opens() == 2));
    for _ in 0..200 {
        assert_eq!(both(&mut h), (true, true));
    }
    // Each opened once: neither pushed the other out.
    assert_eq!(fake.opens(), 2);
    assert_eq!(fake.advance(), 2);
    assert!(matches!(h.status(), CameraStatus::On { .. }));
    // The preview closes: its camera goes off, the tracker's stays.
    for _ in 0..3 {
        assert!(h.ensure(desk, now).is_some());
        h.tick();
    }
    assert_eq!(fake.advance(), 1);
    assert_eq!(fake.opens(), 2);
}

/// A camera that opens only while `works` is set, counting every attempt. Running cameras
/// are shared by name across the whole process, so each test names its own.
struct Flaky {
    name: &'static str,
    inner: FakeCamera,
    works: AtomicBool,
    attempts: AtomicUsize,
}

impl Flaky {
    fn hub(name: &'static str, works: bool) -> (Arc<Self>, CameraHub) {
        let flaky = Arc::new(Self {
            name,
            inner: FakeCamera::solid(name, 8, 4, [1, 2, 3, 255]),
            works: AtomicBool::new(works),
            attempts: AtomicUsize::new(0),
        });
        (Arc::clone(&flaky), CameraHub::new(flaky))
    }

    fn attempts(&self) -> usize {
        self.attempts.load(Ordering::Acquire)
    }

    /// Asks `h` for the camera as frames at `at` would, until this many attempts have been
    /// made and the hub has the last one's answer, or two seconds of real time have gone.
    fn frames(
        &self,
        h: &mut CameraHub,
        at: Instant,
        attempts: usize,
    ) -> Option<Arc<dyn CameraStream>> {
        frames(h, self.name, at, |h| {
            self.attempts() >= attempts && h.wanted.iter().all(|w| !w.camera.opening())
        })
    }
}

impl CameraBackend for Flaky {
    fn list(&self) -> Vec<CameraInfo> {
        self.inner.list()
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, crate::SourceError> {
        self.attempts.fetch_add(1, Ordering::AcqRel);
        if self.works.load(Ordering::Acquire) {
            self.inner.open(device, settings)
        } else {
            // A camera the fake does not have: its ordinary "cannot open" error.
            self.inner.open("locked", settings)
        }
    }
}

#[test]
fn a_camera_that_will_not_open_is_tried_again_ever_less_often_and_comes_back() {
    let (phone, mut h) = Flaky::hub("Locked phone", false);
    let start = Instant::now();
    // The first frame starts an attempt; a few frames later it has failed, and says why.
    assert!(h.ensure(phone.name, start).is_none());
    assert!(phone.frames(&mut h, start, 1).is_none());
    assert_eq!(phone.attempts(), 1);
    assert!(matches!(h.status(), CameraStatus::Failed(_)));
    assert!(h.problem(phone.name).is_some());
    assert!(!h.starting(phone.name), "it is not starting: it failed");
    // A thousand more frames inside the first pause try nothing.
    for ms in 0..1000 {
        assert!(h
            .ensure(phone.name, start + Duration::from_millis(ms))
            .is_none());
        h.tick();
    }
    assert_eq!(phone.attempts(), 1);
    assert!(!h.wanted[0].camera.opening());
    // With nothing else to draw a frame, the next look is when the pause ends.
    let half = start + FIRST_RETRY / 2;
    assert_eq!(h.look_again(half), Some(FIRST_RETRY / 2));
    // After the pause one attempt runs, off this thread, however many frames ask.
    let second = start + FIRST_RETRY;
    phone.frames(&mut h, second, 2);
    assert_eq!(phone.attempts(), 2);
    // The next pause is twice as long.
    for _ in 0..100 {
        phone.frames(&mut h, second + FIRST_RETRY, 2);
    }
    assert_eq!(phone.attempts(), 2);
    let third = second + FIRST_RETRY * 2;
    phone.frames(&mut h, third, 3);
    assert_eq!(phone.attempts(), 3);
    // It stops growing at the slowest.
    let mut at = third;
    for n in 4..8 {
        at += SLOWEST_RETRY;
        phone.frames(
            &mut h,
            at.checked_sub(Duration::from_millis(1)).unwrap(),
            n - 1,
        );
        assert_eq!(phone.attempts(), n - 1);
        phone.frames(&mut h, at, n);
        assert_eq!(phone.attempts(), n);
    }
    // The phone is unlocked: the next attempt brings the picture back by itself.
    phone.works.store(true, Ordering::Release);
    assert!(phone.frames(&mut h, at + SLOWEST_RETRY, 8).is_some());
    assert!(matches!(h.status(), CameraStatus::On { .. }));
    assert!(h.problem(phone.name).is_none());
}

#[test]
fn looking_again_or_choosing_another_camera_does_not_wait_out_the_pause() {
    let (phone, mut h) = Flaky::hub("Phone to look for again", false);
    let start = Instant::now();
    phone.frames(&mut h, start, 1);
    assert!(h.problem(phone.name).is_some());
    // Looking for cameras again tries it straight away.
    h.refresh();
    phone.frames(&mut h, start, 2);
    assert_eq!(phone.attempts(), 2);
    // Another camera is tried at once, whatever pause the first is in.
    assert!(h.ensure("Other (hub test)", start).is_none());
    assert!(eventually(|| phone.attempts() == 3));
    // Nothing asks for a camera any more: nothing tries one either.
    h.tick();
    h.tick();
    assert!(h.wanted.is_empty());
    assert_eq!(h.status(), CameraStatus::Off);
    // The search for cameras `refresh` started may still be running on a busy computer:
    // that is a reason to look again, not a pause. Once it is in, there is none.
    assert!(eventually(|| {
        h.take_list();
        !h.looking()
    }));
    assert_eq!(h.look_again(start), None);
    // Asked for again after being let go, the first is tried at once: its pause went
    // with it.
    phone.frames(&mut h, start, 4);
    assert_eq!(phone.attempts(), 4);
    h.close();
    assert!(h.wanted.is_empty());
}

#[test]
fn a_camera_that_stops_keeps_its_last_picture_and_starts_again_by_itself() {
    let (phone, mut h) = Flaky::hub("Phone that drops out", true);
    let start = Instant::now();
    let first = phone.frames(&mut h, start, 1).unwrap();
    // The phone locks: the stream ends with an error, and will not open again.
    phone.works.store(false, Ordering::Release);
    phone.inner.fail("the phone went away");
    let held = phone.frames(&mut h, start, 2).unwrap();
    assert_eq!(phone.attempts(), 2);
    assert!(std::ptr::addr_eq(Arc::as_ptr(&held), Arc::as_ptr(&first)));
    assert!(matches!(h.status(), CameraStatus::Failed(_)));
    assert!(!h.starting(phone.name), "it has a picture, if an old one");
    // It comes back: a new stream replaces the dead one without anyone asking.
    phone.works.store(true, Ordering::Release);
    let back = phone.frames(&mut h, start + FIRST_RETRY, 3).unwrap();
    assert!(back.error().is_none());
    assert!(!std::ptr::addr_eq(Arc::as_ptr(&back), Arc::as_ptr(&first)));
    assert!(matches!(h.status(), CameraStatus::On { .. }));
}

#[test]
fn a_camera_that_opens_then_drops_is_tried_ever_less_often_and_comes_back_by_itself() {
    let (phone, mut h) = Flaky::hub("Phone that opens and drops (hub test)", true);
    let start = Instant::now();
    assert!(phone.frames(&mut h, start, 1).is_some());
    // The Wi-Fi blinks: the first drop is opened again at once, as a camera that worked is.
    phone.inner.fail("the phone stopped sending");
    assert!(phone.frames(&mut h, start, 2).is_some());
    // It drops again straight after opening: now it waits like a camera that would not open,
    // and a thousand frames inside that pause open nothing.
    let drop = |at: Instant, n: usize, h: &mut CameraHub| {
        phone.inner.fail("the phone stopped sending");
        for ms in 0..1000 {
            h.ensure(phone.name, at + Duration::from_micros(ms));
            h.tick();
        }
        assert_eq!(phone.attempts(), n, "no attempt inside the pause");
        assert!(matches!(h.status(), CameraStatus::Failed(_)));
    };
    drop(start, 2, &mut h);
    let second = start + FIRST_RETRY;
    phone.frames(
        &mut h,
        second.checked_sub(Duration::from_millis(1)).unwrap(),
        2,
    );
    assert_eq!(phone.attempts(), 2);
    assert!(phone.frames(&mut h, second, 3).is_some());
    // Each quick drop in a row doubles the pause, up to the slowest.
    drop(second, 3, &mut h);
    let third = second + FIRST_RETRY * 2;
    phone.frames(
        &mut h,
        third.checked_sub(Duration::from_millis(1)).unwrap(),
        3,
    );
    assert_eq!(phone.attempts(), 3);
    assert!(phone.frames(&mut h, third, 4).is_some());
    let mut at = third;
    for n in 4..8 {
        drop(at, n, &mut h);
        at += SLOWEST_RETRY;
        phone.frames(&mut h, at.checked_sub(Duration::from_millis(1)).unwrap(), n);
        assert_eq!(phone.attempts(), n);
        assert!(phone.frames(&mut h, at, n + 1).is_some());
    }
    // The Wi-Fi settles: the picture is back by itself.
    assert!(matches!(h.status(), CameraStatus::On { .. }));
    assert!(h.problem(phone.name).is_none());
}

#[test]
fn an_action_camera_that_gave_its_picture_away_needs_a_restart_and_is_not_merely_late() {
    use crate::live_input::camera::ACTIONCAM_SPENT_ADVICE;
    let name = "Action camera that ends (hub test)";
    let camera = Arc::new(FakeCamera::solid(name, 8, 4, [90, 90, 90, 255]));
    let mut hub = CameraHub::new(Arc::clone(&camera) as Arc<dyn CameraBackend>);
    let until = Instant::now() + Duration::from_secs(5);
    while hub.ensure(name, Instant::now()).is_none() {
        assert!(Instant::now() < until, "it never opened");
        std::thread::sleep(Duration::from_millis(2));
    }
    camera.fail(&format!("The camera ended it. {ACTIONCAM_SPENT_ADVICE}"));
    assert!(
        matches!(hub.status_for(name), CameraStatus::NeedsRestart(why) if why.contains("battery"))
    );
    assert!(matches!(hub.status(), CameraStatus::NeedsRestart(_)));
}

#[test]
#[allow(clippy::float_cmp)]
fn failing_secondary_camera_backs_off_across_ticks_picks_working_one_and_resets() {
    use crate::live_input::camera::AUTH_REQUIRED_MSG;
    use lumap_core::camera_backoff::AUTH_REST_SECS;

    let name = "Secondary cam that refuses (hub test)";
    let mut h = CameraHub::new(Arc::new(FakeCamera::solid(name, 8, 4, [1, 2, 3, 255])));
    let candidates = vec![name.to_owned()];
    let mut attempts = 0_u32;

    // Simulate polling every 0.5 s over 10 s where hub.tick() forgets the failed backup stream.
    for step in 0..=20 {
        let now = f64::from(step) * 0.5;
        if let Some(cam) = h.pick_backup(&candidates, now).map(str::to_owned) {
            attempts += 1;
            let _ = h.record_backup_failure(&cam, now, "cannot open camera");
        }
        h.tick();
    }
    // Rest progression is 2 s (at t = 0), 4 s (at t = 2), 8 s (at t = 6) => 3 attempts total.
    assert_eq!(attempts, 3);
    assert!(h.is_resting(name, 10.0));
    assert_eq!(h.remaining_rest_secs(name, 10.0), 4.0);

    // Another working backup camera is chosen immediately while the failing one rests.
    let two = vec![name.to_owned(), "working-backup".to_owned()];
    assert_eq!(h.pick_backup(&two, 10.0), Some("working-backup"));

    // Success clears backoff immediately.
    h.record_backup_success(name);
    assert!(!h.is_resting(name, 10.0));
    assert_eq!(h.remaining_rest_secs(name, 10.0), 0.0);

    // Wrong password rests long enough to avoid locking the network camera account.
    let wait = h.record_backup_failure(name, 20.0, AUTH_REQUIRED_MSG);
    assert_eq!(wait, AUTH_REST_SECS);
    assert!(h.is_resting(name, 50.0));

    // Manual reset (e.g. password edited or retry pressed) clears rest immediately.
    h.reset_backoff(name);
    assert!(!h.is_resting(name, 50.0));

    // Handover line is announced once per outage even if the backup flaps.
    let first = h.announce_handover_once(name);
    assert!(first.is_some());
    assert_eq!(h.announce_handover_once(name), None);
    h.clear_outage();
    assert!(h.announce_handover_once(name).is_some());
}
