//! What the expectation feed costs the draw thread: it runs every 50 ms for every scanned
//! projector, so whatever it copies there it copies twenty times a second.

#![allow(clippy::unwrap_used, clippy::print_stdout)]

use super::*;
use lumap_sources::live_input::camera::{CameraBackend, CaptureSettings, FakeCamera};

/// A scan of `projector` through a `cw` by `ch` camera: the small leaning one with its camera
/// pictures and map swapped for ones of that size.
fn scan_of(projector: &str, cw: u32, ch: u32) -> crate::scan::ScanData {
    let mut scan = crate::scan::leaning_scan(projector);
    let n = cw as usize * ch as usize;
    scan.corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: 1920,
        proj_h: 1080,
        proj: (0..n)
            .map(|i| {
                let (x, y) = (i % cw as usize, i / cw as usize);
                [x as f32 * 1920.0 / cw as f32, y as f32 * 1080.0 / ch as f32]
            })
            .collect(),
        confidence: vec![255; n],
        band: vec![0; n],
    };
    scan.white = Gray::from_fn(cw, ch, |_, _| 200);
    scan.black = Gray::from_fn(cw, ch, |_, _| 20);
    scan
}

/// The bytes of camera pictures and map one scan holds for the expectation.
fn bytes_of(scan: &crate::scan::ScanData) -> usize {
    scan.white.data.len()
        + scan.black.data.len()
        + scan.corr.proj.len() * 8
        + scan.corr.confidence.len()
        + scan.corr.band.len()
}

/// A `Vision` with nobody at the other end, so what it was fed stays in the queue.
fn unwatched() -> Vision {
    let fake = FakeCamera::solid("cam", 32, 24, [40, 40, 40, 255]);
    Vision {
        shared: Arc::new(Shared::default()),
        camera: "cam".into(),
        stream: fake.open("cam", &CaptureSettings::default()).unwrap(),
        started: Instant::now(),
    }
}

fn fed(v: &Vision) -> Vec<ShownUpdate> {
    v.shared.shown_queue.lock().unwrap().clone()
}

#[test]
fn feeding_a_scan_again_copies_none_of_it() {
    let mut editor = crate::Editor::new(lumap_core::project::demo_project(), None);
    let projector = editor.project.outputs[0].id.clone();
    editor.scans.put(scan_of(&projector, 192, 108));
    let v = unwatched();
    for _ in 0..3 {
        v.feed_expect_from(&mut editor, |_| Vec::new(), "cam", None);
    }
    let sent = fed(&v);
    assert_eq!(sent.len(), 3);
    let ready = editor.scans.ready();
    let scan = &ready[0];
    assert_eq!(sent[0].white.data, scan.white.data);
    assert_eq!(sent[0].black.data, scan.black.data);
    assert_eq!(sent[0].corr.proj, scan.corr.proj);
    for later in &sent[1..] {
        assert!(Arc::ptr_eq(&later.white, &sent[0].white));
        assert!(Arc::ptr_eq(&later.black, &sent[0].black));
        assert!(Arc::ptr_eq(&later.corr, &sent[0].corr));
    }
    // A new scan of the same projector is sent, not the one before.
    let mut new = scan_of(&projector, 192, 108);
    new.white = Gray::from_fn(192, 108, |_, _| 150);
    editor.scans.put(new);
    v.feed_expect_from(&mut editor, |_| Vec::new(), "cam", None);
    assert_eq!(fed(&v)[3].white.data[0], 150);
}

/// What `expect` takes the camera's delay for after 6.5 s of a bar going to and fro, seen `late`
/// seconds late, when it was `told` a delay and sent the scan as the feed sends it.
fn delay_after(mut expect: Expect, late: f64, told: Option<f64>) -> Option<f64> {
    let scan = scan_of("wall", 160, 90);
    let look = |t: f64| {
        Gray::from_fn(160, 90, |x, _| {
            let bar = ((t * 0.45).sin() * 0.5 + 0.5) * 160.0;
            (30.0 + (1.0 - ((f64::from(x) - bar).abs() / 28.0).min(1.0)) * 220.0) as u8
        })
    };
    for tick in 0..=130 {
        let t = f64::from(tick) * 0.05;
        expect.set_scan("wall", scan.share_eye("cam").unwrap(), told);
        expect.push_shown("wall", &look(t), t);
        let shown = look((t - late).max(0.0));
        let seen = Gray::from_fn(160, 90, |x, y| {
            let place = scan.corr.get(x, y).unwrap();
            let (px, py) = ((place.x / 12.0) as u32, (place.y / 12.0) as u32);
            (20 + 180 * u32::from(shown.get(px, py)) / 255) as u8
        });
        let _ = expect.observe(&seen, t);
    }
    expect.delay("wall")
}

/// A scan at another address is taken for a new scan, and what was seen of the one before is
/// forgotten: with a copy each feed there would never be enough to find a delay from.
#[test]
fn a_scan_sent_again_is_the_same_scan_to_the_expectation() {
    let found = delay_after(Expect::new(), 1.5, None).unwrap();
    assert!((found - 1.5).abs() < 0.06, "{found}");
}

/// The camera's worker keeps to the delay that was measured, now that its scan stays the same.
#[test]
fn an_expectation_that_is_only_told_keeps_the_measured_delay() {
    let only_told = || {
        let mut expect = Expect::new();
        expect.only_told = true;
        expect
    };
    assert_eq!(delay_after(only_told(), 1.5, Some(0.3)), Some(0.3));
    assert_eq!(delay_after(only_told(), 1.5, None), None);
}

/// Prints what one feed costs with a 1920 by 1080 camera. Run it with
/// `cargo nextest run -p lumap-session --run-ignored only -E 'test(/what_one_feed_costs/)' --no-capture`.
#[test]
#[ignore = "prints timings, asserts nothing"]
fn what_one_feed_costs_with_a_full_hd_camera() {
    let mut editor = crate::Editor::new(lumap_core::project::demo_project(), None);
    let projector = editor.project.outputs[0].id.clone();
    let scan = scan_of(&projector, 1920, 1080);
    let bytes = bytes_of(&scan);
    editor.scans.put(scan);
    let fake = FakeCamera::solid("cam", 32, 24, [40, 40, 40, 255]);
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let v = Vision::start("cam", stream, None);
    let mut took = Vec::new();
    for _ in 0..40 {
        let at = Instant::now();
        v.feed_expect_from(&mut editor, |_| Vec::new(), "cam", None);
        took.push(at.elapsed());
        std::thread::sleep(Duration::from_millis(50));
    }
    let first = took[0];
    took.sort();
    println!(
        "feed_expect_from, one projector, 1920x1080 camera: scan holds {:.1} MB; first {first:?}, \
         median {:?}, slowest {:?} a call",
        bytes as f64 / 1e6,
        took[took.len() / 2],
        took[took.len() - 1],
    );
}
