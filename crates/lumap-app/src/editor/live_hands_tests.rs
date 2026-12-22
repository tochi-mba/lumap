#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]

use super::*;
use lumap_core::project::demo_project;
use lumap_session::vision::Seen;
use lumap_vision::fake_hand::{hand, Held as Shape};
use lumap_vision::gestures::GestureReading;

/// What the hand in one picture is doing: how it is held, where it is and what it reads.
type Doing = (Option<Shape>, Vec2, f64);

fn report(camera: &str, picture: f64, (held, at, value): Doing, gesture: Gesture) -> Seen {
    Seen {
        camera: camera.into(),
        hands: held.map(|h| hand(h, at, 10.0, 1)).into_iter().collect(),
        gestures: vec![GestureReading { gesture, value }],
        size: (160, 90),
        taken_secs: Some(picture),
        ..Seen::default()
    }
}

/// An editor whose left projector is scanned by `camera`, with Hands on, and a corner of a
/// surface near where a hand at (80, 45) in the picture points. Gives the surface too.
fn by_a_corner(camera: &str) -> (LumapApp, String) {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let mut scan = crate::editor::wall::tests::leaning_scan("left");
    scan.stats.camera = camera.into();
    app.editor.scans.put(scan);
    app.editor.edit_on_wall = true;
    app.canvas.hands_map = true;
    pinch(&mut app, camera, 0.0, (Some(Shape::Open), START, 0.0));
    let at = app.editor.hand_cursor["left"].0;
    let id = app.editor.project.surfaces_for_output("left")[0].id.clone();
    let Some(WarpKind::Quad(mut quad)) = app.editor.project.surface(&id).map(|s| s.warp.clone())
    else {
        panic!("the demo's left wall has four corners");
    };
    quad.set_corner(0, at + Vec2::new(0.02, -0.01));
    app.editor.set_warp(&id, WarpKind::Quad(quad));
    app.editor.commit();
    (app, id)
}

const START: Vec2 = Vec2::new(80.0, 45.0);

fn pinch(app: &mut LumapApp, camera: &str, picture: f64, doing: Doing) {
    app.hand_cursor(&report(camera, picture, doing, Gesture::Pinch));
}

fn corner(app: &LumapApp, id: &str) -> Vec2 {
    match &app.editor.project.surface(id).unwrap().warp {
        WarpKind::Quad(quad) => quad.corners[0],
        WarpKind::Bezier(_) => panic!("it became a curve"),
    }
}

#[test]
fn a_grabbed_corner_keeps_its_distance_and_one_drag_is_one_undo() {
    let camera = "Wall camera (grab test)";
    let (mut app, id) = by_a_corner(camera);
    let (before, steps) = (corner(&app, &id), app.editor.history.undo_len());
    let there = |at| (Some(Shape::Pinch), at, 1.0);
    // Held for a third of a second: it is taken hold of, and does not jump to the hand.
    for i in 1..=10 {
        pinch(&mut app, camera, 1.0 + f64::from(i) / 30.0, there(START));
    }
    let from = app.editor.hand_cursor["left"].0;
    assert_eq!(corner(&app, &id), before);
    assert_eq!(app.editor.history.undo_len(), steps);
    // Twenty pixels to the right in a second, and one picture on the way misses the hand.
    for i in 1..=30 {
        let at = START + Vec2::new(f64::from(i) * 20.0 / 30.0, 0.0);
        let picture = 1.4 + f64::from(i) / 30.0;
        if i == 15 {
            let held = corner(&app, &id);
            pinch(&mut app, camera, picture, (None, at, 1.0));
            assert_eq!(corner(&app, &id), held, "nothing moves unseen");
        } else {
            pinch(&mut app, camera, picture, there(at));
        }
    }
    let gone = app.editor.hand_cursor["left"].0 - from;
    assert!(gone.length() > 0.08, "{gone:?}");
    let moved = corner(&app, &id) - before;
    assert!(moved.distance(gone) < 1e-9, "{moved:?} for {gone:?}");
    // Let go, and moved away: the corner stays.
    let end = corner(&app, &id);
    for i in 1..=10 {
        let away = START + Vec2::new(-20.0, 10.0);
        let open = (Some(Shape::Open), away, 0.0);
        pinch(&mut app, camera, 2.5 + f64::from(i) / 30.0, open);
    }
    assert_eq!(corner(&app, &id), end);
    assert_eq!(app.editor.history.undo_len(), steps + 1);
    assert!(app.editor.undo());
    assert_eq!(corner(&app, &id), before);
}

#[test]
fn a_pinch_that_does_not_last_moves_no_corner() {
    let camera = "Wall camera (short pinch test)";
    let (mut app, id) = by_a_corner(camera);
    let before = corner(&app, &id);
    for i in 0..5 {
        let at = START + Vec2::new(f64::from(i) * 4.0, 0.0);
        let doing = (Some(Shape::Pinch), at, 1.0);
        pinch(&mut app, camera, 1.0 + f64::from(i) / 30.0, doing);
    }
    let open = (Some(Shape::Open), START, 0.0);
    pinch(&mut app, camera, 1.2, open);
    assert_eq!(corner(&app, &id), before);
}

#[test]
fn a_show_that_starts_lets_go_of_the_corner() {
    let camera = "Wall camera (grab in a show test)";
    let (mut app, _) = by_a_corner(camera);
    let there = (Some(Shape::Pinch), START, 1.0);
    pinch(&mut app, camera, 1.0, there);
    assert!(app.live.hands.grab.is_some());
    app.editor.show_mode = true;
    pinch(&mut app, camera, 1.03, there);
    assert!(app.live.hands.grab.is_none());
}

/// An app whose show has paint `id` drawn by hand, with something on it.
fn painted(id: &str) -> LumapApp {
    let mut project = demo_project();
    project.sources.push(lumap_core::project::Source {
        id: id.into(),
        kind: SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::Hand,
            brush: lumap_core::project::Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        },
    });
    crate::editor::room::bring_paint_back(id);
    crate::editor::room::note_strokes(id, 2);
    crate::editor::ui_tests::app(Editor::new(project, None))
}

fn fist(app: &mut LumapApp, picture: f64, closed: bool) {
    let doing = if closed {
        (Some(Shape::Fist), START, 1.0)
    } else {
        (Some(Shape::Open), START, 0.0)
    };
    app.hold_fist(&report("", picture, doing, Gesture::Fist), Instant::now());
}

#[test]
fn a_fist_held_for_a_second_wipes_once_and_undo_brings_it_back() {
    let mut app = painted("paint-held-fist");
    // The sign counts from 0.18 s on, so 0.82 s more make the second.
    for i in 0..=8 {
        fist(&mut app, f64::from(i) * 0.1, true);
        let wiping = app.editor.hands.wiping.unwrap();
        assert!((wiping - (0.18 + f64::from(i) * 0.1)).abs() < 1e-9);
        assert!(!app.editor.can_bring_paint_back(), "picture {i}");
    }
    fist(&mut app, 0.9, true);
    assert!(app.editor.can_bring_paint_back());
    assert_eq!(app.editor.hands.wiping, None);
    assert!(app.editor.undo());
    // It stays closed: that is the same fist.
    for i in 10..30 {
        fist(&mut app, f64::from(i) * 0.1, true);
    }
    assert!(!app.editor.can_bring_paint_back());
}

#[test]
fn a_false_fist_and_half_a_second_of_one_wipe_nothing() {
    let mut app = painted("paint-false-fist");
    fist(&mut app, 0.0, true);
    fist(&mut app, 0.1, false);
    assert_eq!(app.editor.hands.wiping, None);
    for i in 2..=7 {
        fist(&mut app, f64::from(i) * 0.1, true);
    }
    fist(&mut app, 0.8, false);
    assert_eq!(app.editor.hands.wiping, None);
    assert!(!app.editor.can_bring_paint_back());
    // Two pictures five seconds apart are not a fist held for five seconds.
    fist(&mut app, 1.0, true);
    fist(&mut app, 6.0, true);
    assert!(!app.editor.can_bring_paint_back());
}

fn told(signs: &[CamEvent], gesture: Gesture) -> f64 {
    let key = CamKey::Gesture { gesture };
    signs.iter().find(|s| s.key == key).unwrap().value
}

#[test]
fn a_mapped_pinch_waits_and_swipes_are_the_person_s() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let now = Instant::now();
    let there = (Some(Shape::Pinch), START, 1.0);
    let at = |picture| report("", picture, there, Gesture::Pinch);
    assert!(told(&app.signs(&at(1.0), now), Gesture::Pinch) < 0.5);
    assert!(told(&app.signs(&at(1.1), now), Gesture::Pinch) < 0.5);
    assert!(told(&app.signs(&at(1.2), now), Gesture::Pinch) >= 0.5);

    let swipe = report("", 2.0, there, Gesture::SwipeLeft);
    assert_eq!(told(&app.signs(&swipe, now), Gesture::SwipeLeft), 1.0);
    app.editor.project.camera.looks_at = Some(LooksAt::People);
    assert_eq!(told(&app.signs(&swipe, now), Gesture::SwipeRight), 1.0);
}

#[test]
fn a_sign_held_when_hands_are_switched_off_is_let_go() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.camera_events(&report(
        "",
        1.0,
        (Some(Shape::Fist), START, 1.0),
        Gesture::Fist,
    ));
    let signs = app.signs(&Seen::default(), Instant::now());
    assert_eq!(told(&signs, Gesture::Fist), 0.0);
    app.camera_events(&Seen::default());
    assert!(app.live.previous.iter().all(|e| e.value == 0.0));
}
