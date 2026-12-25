#![allow(clippy::unwrap_used)]

use super::*;
use crate::scan::leaning_scan;
use crate::scan::multicam::AuxScanView;
use crate::vision::{DelaySource, Vision, Wants};
use lumap_core::project::CameraRole;
use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, CaptureSettings, FakeCamera};
use lumap_sources::Frame;
use lumap_vision::correspondence::ProjectorMap;
use lumap_vision::gestures::HandPose;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const QUICK: &str = "cam";
const PHONE: &str = "Phone (room clock test)";
const SIZE: (u32, u32) = (160, 90);

/// A wall scanned through a webcam, and through a phone that sees it the other way round, so a
/// place read through the wrong camera's map is on the other side of the wall.
fn scan() -> ScanData {
    let mut scan = leaning_scan("wall");
    let side = leaning_scan("wall");
    let mut corr = side.corr.clone();
    for row in corr.proj.chunks_mut(corr.cam_w as usize) {
        row.reverse();
    }
    let mut stats = side.stats.clone();
    stats.camera = PHONE.into();
    scan.views.insert(
        "phone".into(),
        AuxScanView {
            camera_id: "phone".into(),
            camera_name: "Phone".into(),
            role: CameraRole::SecondView,
            map: corr.invert(),
            corr,
            white: side.white.clone(),
            black: side.black.clone(),
            stats,
            lag_ms: 1500,
        },
    );
    scan
}

/// Where somebody who walks to and fro at `speed` metres a second is at `t`, in metres.
fn walker(t: f64, speed: f64) -> Vec2 {
    let along = (t * speed).rem_euclid(3.6);
    Vec2::new(0.6 + if along <= 1.8 { along } else { 3.6 - along }, 0.8)
}

/// The pixel of the camera with `map` that sees `place` (metres) on the wall.
fn pixel(map: &ProjectorMap, place: Vec2) -> Vec2 {
    let scale = 320.0 / PICTURE_WIDTH_M;
    map.sample(Vec2::new(place.x * scale, place.y * scale))
        .unwrap()
}

fn off(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// A worker's report of a light at `spot`, from a picture that arrived at `at`.
fn report(camera: &str, at: Instant, delay: f64, spot: Vec2) -> Seen {
    Seen {
        camera: camera.into(),
        size: SIZE,
        spot: Some((spot, 1.0)),
        at: Some(at),
        taken: at.checked_sub(Duration::from_secs_f64(delay)),
        taken_spread: Some(Duration::from_millis(50)),
        delay_known: true,
        delay_source: DelaySource::Scan,
        ..Seen::default()
    }
}

#[test]
fn ten_minutes_with_a_quick_webcam_and_a_slow_phone_are_never_two_people() {
    let scan = scan();
    let phone = &scan.views["phone"].map;
    let mut clock = RoomClock::default();
    // Far enough on that a delay can be taken off, however lately this computer was started.
    let start = Instant::now() + Duration::from_secs(10);
    let mut together = 0;
    for i in 20..=6000u32 {
        let now = f64::from(i) * 0.1;
        let at = start + Duration::from_secs_f64(now);
        let quick = pixel(&scan.map, walker(now - 0.1, 1.2));
        let slow = pixel(phone, walker(now - 1.5, 1.2));
        assert!(clock.take(&report(QUICK, at, 0.1, quick), &scan));
        assert!(clock.take(&report(PHONE, at, 1.5, slow), &scan));
        let tracks = clock.lights(at);
        assert_eq!(tracks.len(), 1, "{} people at {now:.1} s", tracks.len());
        let one = &tracks[0];
        assert_eq!(one.id, 1, "another person at {now:.1} s");
        assert_eq!(one.steering_camera.as_deref(), Some(QUICK));
        assert_eq!(one.cameras.len(), 2);
        // Carried on over a turn, a guess overshoots by twice the 0.1 s step at 1.2 m/s.
        let wrong = off(one.sharp, walker(now, 1.2));
        assert!(wrong < 0.3, "{wrong:.2} m off at {now:.1} s");
        together += usize::from(off(walker(now - 0.1, 1.2), walker(now - 1.5, 1.2)) > 0.5);
    }
    // The walk does tell them apart: by when they came, they are mostly too far apart to join.
    assert!(together > 3000, "{together}");
}

#[test]
fn a_camera_the_scan_does_not_know_or_whose_delay_is_not_known_places_nobody() {
    let scan = scan();
    let mut clock = RoomClock::default();
    let at = Instant::now();
    let middle = Vec2::new(80.0, 45.0);
    assert!(!clock.take(&report("Another webcam", at, 0.0, middle), &scan));
    assert!(!clock.take(&Seen::default(), &scan), "no picture yet");
    assert!(clock.lights(at).is_empty());
    let mut undated = report(QUICK, at, 0.0, middle);
    undated.delay_known = false;
    assert!(clock.take(&undated, &scan));
    let tracks = clock.lights(at);
    assert_eq!(tracks.len(), 1);
    assert!(tracks[0].count_only && tracks[0].steering_camera.is_none());
}

#[test]
fn hands_are_kept_apart_from_lights_and_a_carried_hand_is_no_news() {
    let scan = scan();
    let mut clock = RoomClock::default();
    let at = Instant::now();
    let hand = |x: f64, carried| HandPose {
        landmarks: [Vec2::new(x, 45.0); 21],
        handedness: 0.0,
        score: 1.0,
        track: 1,
        carried,
    };
    let mut seen = report(QUICK, at, 0.0, Vec2::new(60.0, 45.0));
    seen.hands = vec![hand(60.0, false), hand(120.0, true)];
    assert!(clock.take(&seen, &scan));
    assert_eq!(clock.hands(at).len(), 1);
    assert_eq!(clock.lights(at).len(), 1);
}

/// A camera whose picture is `delay` seconds old, of a torch that walks along the wall. While
/// `stuck` holds a moment, it goes on sending the picture of that moment.
fn torch_camera(
    name: &str,
    (map, delay): (ProjectorMap, f64),
    began: Instant,
    stuck: &Arc<Mutex<Option<f64>>>,
) -> FakeCamera {
    let stuck = Arc::clone(stuck);
    let draw = move |n: u64| {
        let mut f = Frame::solid(SIZE.0, SIZE.1, [30, 30, 30, 255]);
        if n < 2 {
            // The room before the torch comes on.
            return f;
        }
        let now = stuck
            .lock()
            .unwrap()
            .unwrap_or(began.elapsed().as_secs_f64());
        let p = pixel(&map, walker(now - delay, 0.9));
        for y in (p.y as u32 - 1)..(p.y as u32 + 3) {
            for x in (p.x as u32 - 1)..(p.x as u32 + 3) {
                let i = (y * SIZE.0 + x) as usize * 4;
                f.rgba[i..i + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
        f
    };
    FakeCamera::stepped(vec![CameraInfo::new(name, name)], Arc::new(draw))
}

fn watch(camera: &FakeCamera, name: &str, delay: f64) -> Vision {
    let stream = camera.open(name, &CaptureSettings::default()).unwrap();
    let v = Vision::start(name, stream, None);
    v.set_delay(Duration::from_secs_f64(delay));
    v.want(Wants {
        spot: true,
        ..Wants::default()
    });
    v
}

/// The real way in: pictures go through two cameras' workers, which date them, and what the
/// workers report goes onto the clock.
#[test]
fn two_cameras_workers_come_out_on_one_clock_and_a_stuck_one_stops_steering() {
    let scan = scan();
    let began = Instant::now();
    let (quick_stuck, never) = (Arc::new(Mutex::new(None)), Arc::new(Mutex::new(None)));
    let quick = torch_camera(QUICK, (scan.map.clone(), 0.1), began, &quick_stuck);
    let side = scan.views["phone"].map.clone();
    let phone = torch_camera(PHONE, (side, 0.9), began, &never);
    let (a, b) = (watch(&quick, QUICK, 0.1), watch(&phone, PHONE, 0.9));

    let mut clock = RoomClock::default();
    let mut ids = std::collections::BTreeSet::new();
    let mut run = |secs: f64, clock: &mut RoomClock| {
        let until = Instant::now() + Duration::from_secs_f64(secs);
        let mut last = Vec::new();
        while Instant::now() < until {
            quick.advance();
            phone.advance();
            std::thread::sleep(Duration::from_millis(40));
            clock.take(&a.seen(), &scan);
            clock.take(&b.seen(), &scan);
            last = clock.lights(Instant::now());
            assert!(last.len() <= 1, "two people: {last:?}");
            ids.extend(last.iter().map(|t| t.id));
        }
        last
    };

    let both = run(3.0, &mut clock);
    assert_eq!(both[0].cameras, [PHONE, QUICK]);
    assert_eq!(both[0].steering_camera.as_deref(), Some(QUICK));

    // The webcam's picture stops and is sent again and again.
    *quick_stuck.lock().unwrap() = Some(began.elapsed().as_secs_f64());
    let left = run(2.5, &mut clock);
    assert_eq!(
        left[0].cameras,
        [PHONE],
        "the stuck camera is still believed"
    );
    assert_eq!(left[0].steering_camera.as_deref(), Some(PHONE));
    assert!(a.seen().skipped_duplicates > 0);
    assert_eq!(ids.len(), 1, "one person, one number: {ids:?}");
}
