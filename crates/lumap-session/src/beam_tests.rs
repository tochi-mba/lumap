#![allow(clippy::unwrap_used)]

use super::*;
use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, CaptureSettings, FakeCamera};

const LAG: f64 = 0.2;

/// A side camera's view of the leaning test scan, its picture running 200 ms behind.
fn side() -> AuxScanView {
    let scan = crate::scan::leaning_scan("wall");
    let (cw, ch) = (scan.corr.cam_w, scan.corr.cam_h);
    AuxScanView {
        camera_id: "side".into(),
        camera_name: "Side".into(),
        role: lumap_core::project::CameraRole::SecondView,
        corr: scan.corr.clone(),
        map: scan.map.clone(),
        white: Gray::from_fn(cw, ch, |_, _| 200),
        black: Gray::from_fn(cw, ch, |_, _| 20),
        stats: scan.stats.clone(),
        lag_ms: (LAG * 1000.0) as u64,
    }
}

fn flat(v: u8) -> Gray {
    Gray::from_fn(RASTER.0, RASTER.1, |_, _| v)
}

/// The room as the camera sees it under `light` (0 to 255), with a person, 60 whatever the
/// light, in the middle of the picture when `somebody`.
fn room(light: u8, somebody: bool) -> Gray {
    let wall = 20 + (180 * u16::from(light) / 255) as u8;
    Gray::from_fn(160, 90, |x, y| {
        if somebody && (70..90).contains(&x) && (25..65).contains(&y) {
            60
        } else {
            wall
        }
    })
}

/// How much light gets through where the camera's pixel `(x, y)` looks.
fn pass(beam: &BeamRaster, x: u32, y: u32) -> f64 {
    let corr = side().corr;
    let p = corr.get(x, y).unwrap();
    beam.pass(p.x / f64::from(corr.proj_w), p.y / f64::from(corr.proj_h))
}

#[test]
fn the_light_is_off_behind_a_person_and_nowhere_else() {
    let mut judge = Judge::new(&side()).unwrap();
    judge.note(0.0, &flat(255));
    let beam = judge.look(5.0, &room(255, true)).unwrap();
    assert_eq!((beam.width, beam.height), RASTER);
    assert!(pass(&beam, 80, 45) < 1e-9);
    assert!(pass(&beam, 30, 20) > 0.999);
    // An empty room dims nothing.
    let mut judge = Judge::new(&side()).unwrap();
    judge.note(0.0, &flat(255));
    let beam = judge.look(5.0, &room(255, false)).unwrap();
    assert!(beam.data.iter().all(|v| *v == 0));
}

#[test]
fn what_cannot_be_judged_is_not_judged() {
    let mut judge = Judge::new(&side()).unwrap();
    assert!(
        judge.look(1.0, &room(255, false)).is_none(),
        "nothing known"
    );
    judge.note(1.0, &flat(255));
    assert!(
        judge.look(1.1, &room(255, false)).is_none(),
        "the picture may be older than what is known"
    );
    assert!(judge.look(3.0, &room(255, false)).is_some());
    assert!(judge.look(3.0, &Gray::new(4, 4)).is_none(), "another size");
    let mut broken = side();
    broken.black = Gray::new(3, 3);
    assert!(Judge::new(&broken).is_none());
    assert!(watched_share(&broken).abs() < 1e-12);
    let share = watched_share(&side());
    assert!((0.5..=1.0).contains(&share), "{share}");
}

#[test]
fn a_change_on_the_wall_is_not_a_person_while_the_camera_catches_up() {
    let mut judge = Judge::new(&side()).unwrap();
    judge.note(0.0, &flat(255));
    judge.note(5.0, &flat(0));
    // Still the old picture, then the new one, each inside the camera's lag and its slack.
    for (t, light) in [(5.05, 255), (5.2, 255), (5.2, 0), (5.5, 0)] {
        let beam = judge.look(t, &room(light, false)).unwrap();
        assert!(beam.data.iter().all(|v| *v == 0), "{t} {light}");
    }
    // Long after, the old picture is somebody (or something) in the way.
    assert!(judge
        .look(7.0, &room(255, false))
        .unwrap()
        .data
        .iter()
        .any(|v| *v > 0));
}

#[test]
fn light_comes_back_slowly_and_slower_to_somebody_who_stayed() {
    let mut hold = Hold::new(LAG);
    let n = RASTER.0 as usize * RASTER.1 as usize;
    let (somebody, nobody) = (vec![true; n], vec![false; n]);
    assert!(!hold.update(&nobody, 0.0)[0]);
    assert!(hold.update(&somebody, 10.0)[0]);
    assert!(hold.update(&nobody, 10.0 + HOLD - 0.1)[0], "still held");
    assert!(
        !hold.update(&nobody, 10.0 + HOLD + 0.1)[0],
        "light is tried"
    );
    // They are still there: the next wait is twice as long, and so on up to a limit.
    let mut t = 10.0 + HOLD + 0.3;
    let mut wait = HOLD * 2.0;
    for _ in 0..8 {
        assert!(hold.update(&somebody, t)[0]);
        assert!(hold.update(&nobody, t + wait - 0.1)[0], "held for {wait}");
        assert!(!hold.update(&nobody, t + wait + 0.1)[0]);
        t += wait + 0.3;
        wait = (wait * 2.0).min(HOLD_MAX);
    }
    // Somebody new much later waits the short time again.
    assert!(hold.update(&somebody, t + 100.0)[0]);
    assert!(!hold.update(&nobody, t + 100.0 + HOLD + 0.1)[0]);
}

#[test]
fn darkness_wins_where_two_cameras_disagree() {
    let clear = BeamRaster::new(2, 1, vec![0, 0]).unwrap();
    let left = BeamRaster::new(2, 1, vec![255, 0]).unwrap();
    assert_eq!(both(&clear, &left).data, vec![255, 0]);
    let all = both(&left, &dark());
    assert_eq!((all.width, all.data), (2, vec![255, 255]));
}

#[test]
fn a_frozen_or_stopped_camera_stops_being_believed() {
    let mut scan = crate::scan::leaning_scan("wall");
    scan.views.insert("side".into(), side());
    let scan = Arc::new(scan);
    // The picture flickers by a level, as a camera's does, until frame 1000, then repeats.
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|n| Frame::solid(160, 90, [20 + (n.min(1000) % 2) as u8, 20, 20, 255])),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let view = lumap_core::camview::CameraView::default();
    let mut watch = BeamWatch::start("side", view, Arc::clone(&stream));
    assert!(watch.watches(&stream));
    assert_eq!(watch.view(), view);
    assert!(watch.due(Instant::now()));
    assert!(
        watch.judge("wall", &scan, Instant::now()).is_none(),
        "nothing yet"
    );
    let watched = Watched {
        projector: "wall".into(),
        scan: Arc::clone(&scan),
        scene: None,
    };
    let now = Instant::now();
    watch.watch(vec![watched], now);
    assert!(!watch.due(now) && watch.due(now + NOTE_EVERY));
    // The wall is black and the room looks it: nobody is there.
    let deadline = Instant::now() + Duration::from_secs(20);
    let clear = loop {
        fake.advance();
        std::thread::sleep(Duration::from_millis(5));
        if let Some(beam) = watch.judge("wall", &scan, Instant::now()) {
            break beam;
        }
        assert!(Instant::now() < deadline, "never judged");
    };
    assert!(clear.data.iter().all(|v| *v == 0));
    assert!(watch.judge("other", &scan, Instant::now()).is_none());
    // No new picture: the judgement runs out by itself.
    let later = Instant::now() + STALE + Duration::from_millis(1);
    assert!(watch.judge("wall", &scan, later).is_none());
    // Unplugged: not believed from that moment.
    fake.fail("unplugged");
    assert!(watch.judge("wall", &scan, Instant::now()).is_none());
}

#[test]
fn the_same_picture_again_is_no_news() {
    let mut scan = crate::scan::leaning_scan("wall");
    scan.views.insert("side".into(), side());
    let scan = Arc::new(scan);
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|_| Frame::solid(160, 90, [20, 20, 20, 255])),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let mut watch = BeamWatch::start("side", lumap_core::camview::CameraView::default(), stream);
    let watched = Watched {
        projector: "wall".into(),
        scan: Arc::clone(&scan),
        scene: None,
    };
    watch.watch(vec![watched], Instant::now());
    // One picture may be judged; the same one over and over may not keep the light on.
    let started = Instant::now();
    while started.elapsed() < STALE + Duration::from_millis(700) {
        fake.advance();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(watch.judge("wall", &scan, Instant::now()).is_none());
}

#[test]
fn a_held_worker_never_serves_a_stale_judgement_across_a_scan_or_view_change() {
    let mut scan1 = crate::scan::leaning_scan("wall");
    scan1.views.insert("side".into(), side());
    let scan1 = Arc::new(scan1);
    let mut scan2 = crate::scan::leaning_scan("wall");
    scan2.views.insert("side".into(), side());
    let scan2 = Arc::new(scan2);
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|n| Frame::solid(160, 90, [20 + (n % 2) as u8, 20, 20, 255])),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let hold = Arc::new(AtomicBool::new(false));
    let mut watch = BeamWatch::start_with_hold(
        "side",
        lumap_core::camview::CameraView::default(),
        Arc::clone(&stream),
        Arc::clone(&hold),
    );
    watch.watch(
        vec![Watched {
            projector: "wall".into(),
            scan: Arc::clone(&scan1),
            scene: None,
        }],
        Instant::now(),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        fake.advance();
        std::thread::sleep(Duration::from_millis(5));
        if watch.judge("wall", &scan1, Instant::now()).is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "never judged");
    }

    // Hold the worker back and swap the scan: the old judgement must not be returned.
    hold.store(true, Ordering::SeqCst);
    assert!(watch.watch_changed(&[("wall".into(), Arc::clone(&scan2))]));
    assert!(watch.judge("wall", &scan2, Instant::now()).is_none());
    watch.watch(
        vec![Watched {
            projector: "wall".into(),
            scan: Arc::clone(&scan2),
            scene: None,
        }],
        Instant::now(),
    );
    assert!(watch.judge("wall", &scan1, Instant::now()).is_none());
    assert!(watch.judge("wall", &scan2, Instant::now()).is_none());

    // Restarting for a turned view ignores the frame already seen before restart.
    let turned = lumap_core::camview::CameraView {
        mirror: true,
        ..lumap_core::camview::CameraView::default()
    };
    let mut restarted = BeamWatch::start("side", turned, Arc::clone(&stream));
    restarted.watch(
        vec![Watched {
            projector: "wall".into(),
            scan: Arc::clone(&scan2),
            scene: None,
        }],
        Instant::now(),
    );
    std::thread::sleep(Duration::from_millis(40));
    assert!(
        restarted.judge("wall", &scan2, Instant::now()).is_none(),
        "must wait for a frame captured after the view changed"
    );
}
