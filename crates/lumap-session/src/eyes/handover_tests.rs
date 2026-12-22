#![allow(clippy::unwrap_used)]

use super::*;
use crate::scan::leaning_scan;
use crate::scan::multicam::AuxScanView;
use lumap_core::project::{demo_project, CameraKind, LooksAt};

const MAIN: &str = "Main camera (handover test)";

/// The demo show whose "left" was scanned through the main camera and, together with it, through
/// each camera of `seconds`.
fn show(seconds: &[&str]) -> Editor {
    let mut p = demo_project();
    p.camera.device = MAIN.into();
    let mut scan = leaning_scan("left");
    scan.stats.camera = MAIN.into();
    for name in seconds {
        p.camera.views.push(CameraSlot {
            id: (*name).into(),
            name: format!("The {name}"),
            kind: CameraKind::Device {
                device: (*name).into(),
            },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
        });
        let side = leaning_scan("left");
        let mut stats = side.stats.clone();
        stats.camera = (*name).into();
        scan.views.insert(
            (*name).into(),
            AuxScanView {
                camera_id: (*name).into(),
                camera_name: (*name).into(),
                role: CameraRole::SecondView,
                corr: side.corr.clone(),
                map: side.map.clone(),
                white: side.white.clone(),
                black: side.black.clone(),
                stats,
                lag_ms: 0,
            },
        );
    }
    let mut editor = Editor::new(p, None);
    editor.scans.put(scan);
    editor
}

fn well(_: &CameraSlot) -> CameraLiveStatus {
    CameraLiveStatus::default()
}

#[test]
fn a_scanned_second_camera_places_hands_only_on_the_projector_it_knows() {
    let editor = show(&["handover sofa"]);
    let second = second_camera(&editor, MAIN, None, well).unwrap();
    assert_eq!(second.key, "handover sofa");
    assert_eq!(second.name, "The handover sofa");
    assert_eq!(second.projectors, ["left"], "nothing was scanned on right");
}

#[test]
fn a_camera_the_table_refuses_never_stands_in() {
    let mut editor = show(&["handover shelf"]);
    let with = |live: CameraLiveStatus| second_camera(&editor, MAIN, None, |_| live.clone());
    assert!(with(CameraLiveStatus::default()).is_some());
    let moved = CameraLiveStatus {
        nudge_lost: true,
        ..CameraLiveStatus::default()
    };
    assert_eq!(with(moved), None);
    let dark = CameraLiveStatus {
        healthy: false,
        ..CameraLiveStatus::default()
    };
    assert_eq!(with(dark), None);
    let another_size = CameraLiveStatus {
        frame_size: Some((640, 480)),
        ..CameraLiveStatus::default()
    };
    assert_eq!(with(another_size), None);
    // It has a map, and somebody said that it is there for the people.
    editor.edit(|p| p.camera.set_looks_at("handover shelf", LooksAt::People));
    assert_eq!(second_camera(&editor, MAIN, None, well), None);
}

#[test]
fn the_second_camera_in_use_stays_and_one_that_keeps_light_from_eyes_comes_last() {
    let mut editor = show(&["handover door", "handover desk"]);
    let key = |editor: &Editor, using: Option<&str>| {
        second_camera(editor, MAIN, using, well).map(|s| s.key)
    };
    assert_eq!(key(&editor, None).as_deref(), Some("handover door"));
    assert_eq!(
        key(&editor, Some("handover desk")).as_deref(),
        Some("handover desk")
    );
    editor.edit(|p| p.camera.views[0].beam_dimming = true);
    assert_eq!(key(&editor, None).as_deref(), Some("handover desk"));
}

#[test]
fn a_camera_is_lost_after_half_a_second_and_back_once_after_two() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut feed = Feed::default();
    // One that is still starting is not lost.
    feed.tick(Some("a"), false, at(0));
    feed.tick(Some("a"), false, at(5000));
    assert!(!feed.lost("a"));
    feed.tick(Some("a"), true, at(5100));
    // A picture that is missing for a moment changes nothing.
    assert!(!feed.tick(Some("a"), false, at(5200)));
    assert!(!feed.tick(Some("a"), true, at(5600)));
    assert!(!feed.tick(Some("a"), false, at(5800)));
    assert!(!feed.lost("a"));
    assert!(feed.tick(Some("a"), false, at(6300)));
    assert!(feed.lost("a") && !feed.lost("b"));
    // It comes and goes: it stays lost until it has been there for two seconds on end.
    feed.tick(Some("a"), true, at(7000));
    feed.tick(Some("a"), false, at(8500));
    feed.tick(Some("a"), true, at(8600));
    assert!(!feed.tick(Some("a"), true, at(10_500)));
    assert!(feed.lost("a"));
    assert!(feed.tick(Some("a"), true, at(10_600)));
    assert!(!feed.lost("a"));
}

fn near(a: Vec2, x: f64) -> bool {
    (a.x - x).abs() < 1e-6
}

/// Where `swap` shows the hand that `camera` sees at `x`.
fn shown(swap: &mut HandSwap, (camera, second): (&str, bool), x: f64, now: Instant) -> Vec2 {
    let mut on = [("left".to_string(), Vec2::new(x, 0.5))];
    swap.place(camera, second, &mut on, true, now);
    on[0].1
}

#[test]
fn the_pointer_waits_and_then_glides_to_the_other_camera_and_back() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut swap = HandSwap::default();
    assert!(near(shown(&mut swap, ("main", false), 0.2, at(0)), 0.2));
    // The other camera has not found the hand yet: it waits, still pinching, for a second.
    let waits = swap.waits("second", true, at(400)).unwrap();
    assert_eq!(waits["left"], (Vec2::new(0.2, 0.5), true));
    assert!(swap.waits("second", true, at(1100)).is_none());
    assert!(
        swap.waits("main", false, at(400)).is_none(),
        "its own hand has gone"
    );
    // It starts where it was, is half way after half a second, and is there after one.
    assert!(near(shown(&mut swap, ("second", true), 0.6, at(500)), 0.2));
    assert!(near(shown(&mut swap, ("second", true), 0.6, at(1000)), 0.4));
    assert!(near(shown(&mut swap, ("second", true), 0.6, at(1500)), 0.6));
    // The way back is the same.
    assert!(near(shown(&mut swap, ("main", false), 0.2, at(1600)), 0.6));
    assert!(near(shown(&mut swap, ("main", false), 0.2, at(2600)), 0.2));
}

#[test]
fn a_hand_at_a_desk_is_another_hand_and_nothing_glides() {
    let t0 = Instant::now();
    let mut swap = HandSwap::default();
    shown(&mut swap, ("main", false), 0.2, t0);
    assert!(swap.waits("desk", false, t0).is_none());
    assert!(near(shown(&mut swap, ("desk", false), 0.7, t0), 0.7));
}
