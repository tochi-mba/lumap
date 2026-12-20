//! Guard spots kept with a scan, an older scan without them, and spots that went stale.

use super::*;
use crate::scan::ScanInfo;

/// A 160 by 90 camera seeing a 320 by 180 projector square on: projector pixel = 2 x camera.
fn square_on(shift_x: f32) -> Correspondence {
    let (cw, ch) = (160u32, 90u32);
    let mut proj = vec![[f32::NAN; 2]; (cw * ch) as usize];
    for y in 0..ch {
        for x in 0..cw {
            proj[(y * cw + x) as usize] =
                [(x as f32 + 0.5) * 2.0 + shift_x, (y as f32 + 0.5) * 2.0];
        }
    }
    Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: 320,
        proj_h: 180,
        proj,
        confidence: vec![240; (cw * ch) as usize],
        band: Vec::new(),
    }
}

fn photos() -> (Gray, Gray) {
    let wall = |x: u32, y: u32| ((x * 3 + y * 5) % 9) as u8;
    (
        Gray::from_fn(160, 90, |x, y| 150 + wall(x, y)),
        Gray::from_fn(160, 90, |x, y| 30 + wall(x, y)),
    )
}

#[test]
fn a_scan_keeps_its_guard_spots_in_scan_toml_and_an_older_scan_loads_without_them() {
    let corr = square_on(0.0);
    let (white, black) = photos();
    let kept = choose(&corr, &white, &black);
    assert_eq!(kept.len(), GUARD_COUNT);
    // Spread out: no two spots closer than 10 projector pixels on a 320 by 180 picture.
    for (i, a) in kept.iter().enumerate() {
        for b in &kept[i + 1..] {
            let d = (a.proj[0] - b.proj[0]).hypot(a.proj[1] - b.proj[1]);
            assert!(d > 10.0, "{a:?} {b:?}");
        }
    }
    let older = r#"
camera = "Phone"
projector_size = [320, 180]
camera_size = [160, 90]
valid_fraction = 0.9
coverage = 0.8
mean_contrast = 0.6
taken = 1700000000
"#;
    let mut info: ScanInfo = toml::from_str(older).unwrap();
    assert!(info.guards.is_empty(), "an older scan has no guard spots");
    // Written without them, it reads the same.
    assert!(!toml::to_string(&info).unwrap().contains("guards"));
    info.guards.clone_from(&kept);
    let text = toml::to_string(&info).unwrap();
    assert!(text.contains("[[guards]]"), "{text}");
    let back: ScanInfo = toml::from_str(&text).unwrap();
    assert_eq!(back.guards, kept);

    // The older scan's check chooses its spots from the scan's photos: the same ones.
    let (now, from) = spots_for_check(&[], &corr, &white, &black);
    assert_eq!(from, GuardSource::ChosenNow);
    let notes: Vec<GuardNote> = now.iter().map(GuardNote::of).collect();
    assert_eq!(notes, kept);
}

#[test]
fn kept_spots_are_used_while_they_agree_with_the_map_and_chosen_again_when_not() {
    let corr = square_on(0.0);
    let (white, black) = photos();
    let kept = choose(&corr, &white, &black);
    let (spots, from) = spots_for_check(&kept, &corr, &white, &black);
    assert_eq!(from, GuardSource::Kept);
    assert_eq!(spots.len(), kept.len());
    assert!(spots.iter().all(|s| s.face_id.is_none()));
    // The map moved 12 projector pixels (6 camera pixels) since: the tolerance is
    // 2 * 2 + 1 = 5 projector pixels, so none agree, and they are chosen afresh.
    let moved = square_on(12.0);
    let (again, from) = spots_for_check(&kept, &moved, &white, &black);
    assert_eq!(from, GuardSource::ChosenAgain);
    assert_eq!(again.len(), GUARD_COUNT);
    // A move inside the tolerance (4 projector pixels) keeps them.
    let (same, from) = spots_for_check(&kept, &square_on(4.0), &white, &black);
    assert_eq!((same.len(), from), (kept.len(), GuardSource::Kept));
}
