#![allow(clippy::unwrap_used)]

use super::*;
use lumap_sources::live_input::camera::{CameraBackend, CaptureSettings, FakeCamera};

#[test]
fn the_worker_reports_zones_and_stops_when_dropped() {
    let fake = FakeCamera::solid("cam", 32, 24, [40, 40, 40, 255]);
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let v = Vision::start("cam", stream, None);
    assert_eq!(v.camera(), "cam");
    v.want(Wants {
        zones: vec![(
            "door".into(),
            vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
            1.0,
        )],
        spot: true,
        presence: true,
        ..Wants::default()
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = v.seen();
    while seen.zones.is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        seen = v.seen();
    }
    assert_eq!(seen.zones.len(), 1);
    assert!(seen.zones[0].1 < 0.2, "a still picture has no motion");
    let room = seen.presence.unwrap();
    assert!(room.energy < 0.2 && room.centre.is_none(), "{room:?}");
    assert_eq!(seen.size, (32, 24));
    drop(v);
}

#[test]
fn the_spot_floor_is_the_brightest_any_projector_lights_each_pixel() {
    let flat = |v: u8| Arc::new(Gray::from_fn(4, 2, |_, _| v));
    let input = |projected: Gray| ShadowInput {
        projector: "p".into(),
        white: flat(200),
        black: flat(20),
        projected: Arc::new(projected),
        paint: Vec::new(),
    };
    // One projector lights the left half in full, the other the right at half.
    let left = input(Gray::from_fn(4, 2, |x, _| if x < 2 { 255 } else { 0 }));
    let right = input(Gray::from_fn(4, 2, |x, _| if x < 2 { 0 } else { 127 }));
    let floor = lit_floor(&[left.clone(), right], (4, 2)).unwrap();
    assert_eq!(floor.get(0, 0), 200);
    assert_eq!(floor.get(3, 1), 109);
    // A scan through a camera of another size says nothing about this one.
    assert!(lit_floor(&[left], (8, 4)).is_none());
    assert!(lit_floor(&[], (4, 2)).is_none());
}

/// A 128 by 64 camera looking square at a 128 by 64 paint canvas, a white band of paint
/// down columns 24 to 39 that saturates the camera there, and a torch, a 4 pixel square,
/// crossing it from left to right 3 pixels a frame.
fn painted_wall(n: u64) -> Frame {
    let x0 = 3 + 3 * n as u32;
    let mut f = Frame::solid(128, 64, [30, 30, 30, 255]);
    for y in 0..64u32 {
        for x in 0..128u32 {
            let band = (24..40).contains(&x);
            let torch = n > 0 && (x0..x0 + 4).contains(&x) && (30..34).contains(&y);
            if band || torch {
                let i = (y as usize * 128 + x as usize) * 4;
                f.rgba[i..i + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
    }
    // The torch disappears into the white stripe for several frames. Simulate a
    // one-level sensor variation so those frames are distinct camera samples.
    f.rgba[0] = 30 + (n % 2) as u8;
    f
}

#[test]
fn a_torch_crossing_bright_paint_draws_one_unbroken_stroke() {
    let fake = FakeCamera::stepped(
        vec![lumap_sources::live_input::camera::CameraInfo::new(
            "cam", "cam",
        )],
        Arc::new(painted_wall),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let v = Vision::start("cam", stream, None);
    // The paint source's canvas: the white band, nothing else.
    let mut canvas = Frame::solid(128, 64, [0, 0, 0, 0]);
    for y in 0..64usize {
        for x in 24..40usize {
            let i = (y * 128 + x) * 4;
            canvas.rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }
    let paint = PaintFloor {
        frame: Arc::new(Mutex::new(Some(Arc::new(canvas)))),
        canvas_px: Arc::new((0..128 * 64).collect()),
        canvas: (128, 64),
    };
    v.want(Wants {
        spot: true,
        lit: vec![ShadowInput {
            projector: "p".into(),
            white: Arc::new(Gray::from_fn(128, 64, |_, _| 255)),
            black: Arc::new(Gray::from_fn(128, 64, |_, _| 20)),
            // The coarse picture leaves the paint out: the canvas speaks for it.
            projected: Arc::new(Gray::new(128, 64)),
            paint: vec![paint],
        }],
        ..Wants::default()
    });
    let mut strokes = lumap_vision::paint::Canvas::new(128, 64);
    let mut at = None;
    let mut found = 0;
    for n in 0..19u64 {
        fake.advance();
        let deadline = Instant::now() + Duration::from_secs(5);
        let seen = loop {
            let seen = v.seen();
            if seen.at.is_some() && seen.at != at {
                break seen;
            }
            assert!(Instant::now() < deadline, "no report for frame {n}");
            std::thread::sleep(Duration::from_millis(2));
        };
        at = seen.at;
        if n == 0 {
            // The room before the torch comes on.
            continue;
        }
        assert!(seen.spot.is_some(), "the pen lifted at frame {n}");
        found += 1;
        strokes.pen(seen.spot.map(|(p, _)| p), n as f64 / 30.0);
    }
    assert_eq!(found, 18);
    assert_eq!(strokes.strokes(), 1, "one stroke across the paint");
    drop(v);
}

#[test]
fn missing_hand_tracking_is_said_in_words() {
    // No folder at all: a build without hand tracking says that, one with it asks for
    // the models.
    let none = hands_missing(None).unwrap();
    assert_eq!(none.contains("models"), cfg!(feature = "hands"), "{none}");
    // A folder without the models names the first one it misses.
    let dir = tempfile::tempdir().unwrap();
    let empty = hands_missing(Some(dir.path())).unwrap();
    assert_eq!(empty.contains(HAND_MODELS[0]), cfg!(feature = "hands"));
    // With both in place only a build without hand tracking still has something to say.
    for name in HAND_MODELS {
        std::fs::write(dir.path().join(name), b"model").unwrap();
    }
    let full = hands_missing(Some(dir.path()));
    assert_eq!(full.is_none(), cfg!(feature = "hands"), "{full:?}");
}

#[test]
fn hand_models_come_from_the_environment_first() {
    std::env::set_var("LUMAP_MODELS", "/somewhere/models");
    assert_eq!(
        models_dir(),
        Some(std::path::PathBuf::from("/somewhere/models"))
    );
    std::env::remove_var("LUMAP_MODELS");
}

/// A camera whose picture takes a second to be handed over.
struct Slow(Arc<dyn CameraStream>);

impl CameraStream for Slow {
    fn latest(&self) -> Option<Arc<Frame>> {
        std::thread::sleep(Duration::from_secs(1));
        self.0.latest()
    }
    fn frames_seen(&self) -> u64 {
        1
    }
    fn size(&self) -> (u32, u32) {
        self.0.size()
    }
    fn name(&self) -> &str {
        self.0.name()
    }
    fn error(&self) -> Option<String> {
        None
    }
    fn stop(&self, why: &str) {
        self.0.stop(why);
    }
}

#[test]
fn letting_a_worker_go_waits_for_nothing() {
    let camera = FakeCamera::solid("slow", 16, 9, [9, 9, 9, 255]);
    let stream = camera.open("slow", &CaptureSettings::default()).unwrap();
    let v = Vision::start("slow", Arc::new(Slow(stream)), None);
    std::thread::sleep(Duration::from_millis(50));
    let before = Instant::now();
    drop(v);
    let took = before.elapsed();
    assert!(took < Duration::from_millis(200), "{took:?}");
}

#[test]
fn equal_frames_are_skipped_and_let_the_camera_grow_old() {
    let fake = FakeCamera::stepped(
        vec![lumap_sources::live_input::camera::CameraInfo::new(
            "stuck", "stuck",
        )],
        Arc::new(|_| Frame::solid(32, 24, [50, 50, 50, 255])),
    );
    let stream = fake.open("stuck", &CaptureSettings::default()).unwrap();
    let v = Vision::start("stuck", stream, None);
    v.want(Wants {
        presence: true,
        ..Wants::default()
    });
    fake.advance();
    let deadline = Instant::now() + Duration::from_secs(5);
    let first = loop {
        let s = v.seen();
        if s.at.is_some() && s.presence.is_some() {
            break s;
        }
        assert!(Instant::now() < deadline, "no first report");
        std::thread::sleep(Duration::from_millis(5));
    };
    let first_at = first.at.unwrap();
    let first_changed = first.changed.unwrap();
    let first_taken = first.taken.unwrap();

    // Advance three identical pictures one by one: each must be skipped without refreshing
    // timestamps.
    for expected in 1..=3u64 {
        fake.advance();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let s = v.seen();
            if s.skipped_duplicates >= expected {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "duplicate {expected} not skipped: {s:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let after = v.seen();
    assert_eq!(after.at, Some(first_at));
    assert_eq!(after.changed, Some(first_changed));
    assert_eq!(after.taken, Some(first_taken));
    drop(v);
}

#[test]
fn vision_stamps_taken_time_from_delay_and_source() {
    let fake = FakeCamera::stepped(
        vec![lumap_sources::live_input::camera::CameraInfo::new(
            "cam", "cam",
        )],
        Arc::new(|n| Frame::solid(16, 12, [(n as u8).wrapping_mul(10), 20, 30, 255])),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let v = Vision::start("cam", stream, None);
    v.set_delay_with_source(Duration::from_millis(640), DelaySource::Proof);
    v.want(Wants {
        presence: true,
        ..Wants::default()
    });
    fake.advance();
    let deadline = Instant::now() + Duration::from_secs(5);
    let seen = loop {
        let s = v.seen();
        if s.taken.is_some() {
            break s;
        }
        assert!(Instant::now() < deadline, "no dated report");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(seen.delay_known);
    assert_eq!(seen.delay_source, DelaySource::Proof);
    assert!(seen.taken_spread.is_some());
    assert!(seen.taken_secs.is_some());
    let at = seen.at.unwrap();
    let taken = seen.taken.unwrap();
    // On systems where Instant cannot subtract before boot, taken clamps to arrived.
    if at.checked_sub(Duration::from_millis(640)).is_some() {
        assert_eq!(at.duration_since(taken), Duration::from_millis(640));
    }

    // Setting zero via set_delay clears the explicit source back to Unknown.
    v.set_delay(Duration::ZERO);
    fake.advance();
    let deadline = Instant::now() + Duration::from_secs(5);
    let unknown = loop {
        let s = v.seen();
        if s.at.is_some() && s.at != Some(at) {
            break s;
        }
        assert!(Instant::now() < deadline, "no second report");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(!unknown.delay_known);
    assert_eq!(unknown.delay_source, DelaySource::Unknown);
    drop(v);
}
