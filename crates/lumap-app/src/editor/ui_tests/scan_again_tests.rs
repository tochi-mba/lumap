//! The room is scanned again after the projector moved, through the real UI: the review says
//! what would happen to every surface by name before anything changes, asks about what it is not
//! sure of, and one undo takes the whole of it back.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::scan::places::{
    CHANGE, COMPARING, DASHED, KEEP_PLACES, KEEP_SCAN, NO, SHOW_ON, TURN_OFF, USE, YES,
};
use lumap_core::cues::Cue;
use lumap_core::mask::Mask;
use lumap_core::midimap::{MidiKey, MidiMode};
use lumap_core::project::{Pin, Placement, Project};
use lumap_core::warp::{BezierMesh, Quad};
use lumap_session::scan::rematch::fixture::{wall_scan, Thing, PROJECTOR};

const DOOR: Thing = Thing {
    name: "door",
    kind: "door",
    at: [20.0, 15.0, 50.0, 75.0],
    colour: [160, 90, 50],
};
const SHELF: Thing = Thing {
    name: "shelf",
    kind: "shelf",
    at: [70.0, 50.0, 110.0, 62.0],
    colour: [60, 90, 150],
};
const POSTER: Thing = Thing {
    name: "poster",
    kind: "frame",
    at: [125.0, 15.0, 145.0, 40.0],
    colour: [170, 160, 60],
};
const LAMP: Thing = Thing {
    name: "round lamp",
    kind: "lamp",
    at: [60.0, 8.0, 70.0, 18.0],
    colour: [200, 200, 190],
};

/// How far the projector's picture moved, in its pixels.
fn moved() -> Vec2 {
    Vec2::new(16.0, 10.0)
}

/// The demo show with `left` scanned: a curved, cut-out, pinned surface with a fader and a cue
/// of its own on the door, one on the shelf, one on the poster and one on the bare wall.
fn show() -> Project {
    let mut p = demo_project();
    let left = &mut p.outputs[0];
    (left.width, left.height) = PROJECTOR;
    left.scan = Some("gala.scan/left".into());
    left.placement = Some(Placement {
        monitor: "DISPLAY2".into(),
        x: 1920,
        y: 0,
    });
    let plain = p.surfaces[0].clone();
    let quad = |corners| WarpKind::Quad(Quad { corners });
    let mut mesh = BezierMesh::flat(2, 1).unwrap();
    for c in &mut mesh.control_points {
        *c = Vec2::new(0.14 + 0.16 * c.x, 0.2 + 0.6 * c.y);
    }
    mesh.control_points[9].y += 0.02;
    let door = &mut p.surfaces[0];
    door.warp = WarpKind::Bezier(mesh);
    door.opacity = 0.6;
    door.masks = vec![Mask::hole(vec![
        Vec2::new(0.2, 0.2),
        Vec2::new(0.4, 0.2),
        Vec2::new(0.3, 0.5),
    ])];
    door.pins = vec![Pin {
        name: "keyhole".into(),
        at: Vec2::new(0.9, 0.5),
    }];
    let bare = Vec2::new(0.75, 0.8);
    let on_bare =
        [(0.0, 0.0), (0.15, 0.0), (0.15, 0.15), (0.0, 0.15)].map(|(x, y)| bare + Vec2::new(x, y));
    for (id, warp) in [
        ("shelf-light", quad(SHELF.corners(Vec2::ZERO))),
        ("poster-light", quad(POSTER.corners(Vec2::ZERO))),
        ("floater", quad(on_bare)),
    ] {
        let mut s = plain.clone();
        s.id = id.into();
        s.warp = warp;
        p.surfaces.push(s);
    }
    let fader = MidiKey::Cc {
        channel: 0,
        controller: 7,
    };
    p.midi
        .learn(fader, "/surface/wall-left/opacity", MidiMode::Fader);
    p.cues.push(Cue {
        id: "later".into(),
        name: "Later".into(),
        fade_seconds: 1.0,
        follow_seconds: None,
        wait_for_go: false,
        role: None,
        values: lumap_core::cues::capture(&p),
    });
    p
}

/// The review of a second scan of `dir`'s show: the projector has moved, the shelf was pushed
/// along, the poster is gone and a lamp has come.
fn reviewing(dir: &std::path::Path) -> Harness<'static, LumapApp> {
    let mut h = landed(dir);
    compared(&mut h);
    h
}

/// Draws frames until the new scan has been compared with the one before.
fn compared(h: &mut Harness<'static, LumapApp>) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(90);
    settle(h);
    while h.state().scan.as_ref().unwrap().comparing() {
        assert!(std::time::Instant::now() < until, "still comparing");
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    settle(h);
}

/// The same with the second scan just landed, and no frame drawn since.
fn landed(dir: &std::path::Path) -> Harness<'static, LumapApp> {
    let mut editor = Editor::new(show(), None);
    editor.path = Some(dir.join("gala.lumap.toml"));
    let first = wall_scan(
        "left",
        dir.join("gala.scan").join("left"),
        &[DOOR, SHELF, POSTER],
        Vec2::ZERO,
    );
    first.save(&first.camera_photo()).unwrap();
    editor.scans.put(first);
    let mut h = harness(editor);
    h.state_mut().settings.scan_closeups = false;
    let actions = crate::editor::panels::Actions {
        scan: Some((crate::editor::scan::Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut()
        .run_scan_action(&actions, std::time::Instant::now());
    h.run_steps(2);
    let shelf = Thing {
        at: [90.0, 50.0, 130.0, 62.0],
        ..SHELF
    };
    let again = wall_scan("left", dir.join("new"), &[DOOR, shelf, LAMP], moved());
    let session = h.state_mut().scan.as_mut().unwrap();
    session.land_for_test(again).unwrap();
    h
}

fn says(h: &Harness<'static, LumapApp>, words: &str) {
    assert!(h.query_by_label_contains(words).is_some(), "no {words:?}");
}

#[test]
fn a_moved_projector_is_scanned_again_and_one_undo_takes_it_back() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    let before = h.state().editor.project.clone();
    let steps = h.state().editor.history.undo_len();
    says(&h, "Nothing has changed yet.");
    says(&h, "To move: wall-left.");
    says(&h, "shelf-light: Is this the same shelf?");
    says(
        &h,
        "poster-light stays where it is: the thing it is on was not found in the new scan.",
    );
    says(
        &h,
        "floater stays where it is: it does not lie on one thing",
    );
    says(&h, "New in this scan: round lamp.");
    says(&h, "Where the surfaces of left would be");
    says(&h, "Before: what shelf-light is on, outlined");
    says(&h, "Now: what shelf-light is on, outlined");
    says(&h, "Answer each question above first.");
    // Not answered yet, so it cannot be used; and nothing has changed.
    click(&mut h, USE);
    assert_eq!(h.state().editor.project, before);
    click(&mut h, YES);
    assert!(h.query_by_label(YES).is_none());
    assert_eq!(h.state().editor.project, before);

    click(&mut h, USE);
    let now = h.state().editor.project.clone();
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert_ne!(now.outputs[0].scan, before.outputs[0].scan);
    // The curved surface went with the door, point by point, and only its place changed.
    let (was, is) = (&before.surfaces[0], &now.surfaces[0]);
    let by = Vec2::new(16.0 / 320.0, 10.0 / 180.0);
    assert!(matches!(is.warp, WarpKind::Bezier(_)));
    for (a, b) in was.warp.points().iter().zip(is.warp.points()) {
        assert!((*a + by).distance(b) < 0.01, "{a:?} went to {b:?}");
    }
    let mut same = is.clone();
    same.warp = was.warp.clone();
    assert_eq!(same, *was);
    let place = |p: &Project, id: &str| p.surface(id).unwrap().warp.clone();
    assert_ne!(place(&now, "shelf-light"), place(&before, "shelf-light"));
    for id in ["poster-light", "floater"] {
        assert_eq!(place(&now, id), place(&before, id));
        assert!(now.surface(id).unwrap().visible);
    }
    assert_eq!(now.surfaces.len(), before.surfaces.len());
    assert_eq!((&now.cues, &now.midi), (&before.cues, &before.midi));
    let status = &h.state().editor.status;
    assert!(status.contains("poster-light, floater"), "{status}");

    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project, before);
}

#[test]
fn a_running_show_and_escape_keep_the_scan_out() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    let before = h.state().editor.project.clone();
    click(&mut h, YES);
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    // The live screen says that it waits, and has none of its buttons.
    says(&h, SHOW_ON);
    for button in [USE, KEEP_PLACES, KEEP_SCAN] {
        assert!(h.query_by_label(button).is_none(), "{button}");
    }
    assert_eq!(h.state().editor.project, before);
    let waiting = h.state().scan.as_ref().unwrap();
    assert!(!waiting.proposals().is_empty(), "the scan is not lost");
    h.state_mut().editor.show_mode = false;
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().editor.project, before);
    let status = &h.state().editor.status;
    assert!(status.contains("The new scan was put away"), "{status}");
}

#[test]
fn realign_is_refused_while_a_review_waits_and_leaves_it_open() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    h.state_mut().ask_realign();
    let app = h.state();
    assert!(!app.live.put_back.busy(), "not kept for later");
    let said = app.live.put_back.said.clone().unwrap();
    assert!(said.contains("Review surface positions"), "{said}");
    assert!(app.review_open().is_some() && app.panels.scan_sheet);
}

#[test]
fn a_waiting_review_leaves_the_keys_to_the_show_and_nothing_loses_it() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    says(&h, SHOW_ON);
    let waits = |h: &Harness<'static, LumapApp>| {
        let scan = h.state().scan.as_ref().unwrap();
        assert!(!scan.proposals().is_empty());
    };
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout, "B is the blackout");
    h.key_press(Key::B);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(h.state().editor.cues.current, Some(0), "Space is GO");
    // No way of closing it loses the scan during a show.
    h.state_mut().close_scan();
    h.state_mut().cancel_scan();
    waits(&h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().editor.show_mode, "once only asks");
    waits(&h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().editor.show_mode, "twice leaves the show");
    waits(&h);
    says(&h, "Nothing has changed yet.");
}

#[test]
fn an_answer_shows_where_it_leads_and_can_be_changed() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    h.state_mut().editor.edit(|p| {
        p.surface_mut("wall-left").unwrap().locked = true;
        p.surface_mut("shelf-light").unwrap().visible = false;
    });
    settle(&mut h);
    says(&h, DASHED);
    says(&h, "To move: wall-left (locked).");
    says(&h, "shelf-light (hidden): Is this the same shelf?");
    click(&mut h, NO);
    says(&h, "You said no.");
    assert!(h.query_by_label(DASHED).is_none());
    click(&mut h, CHANGE);
    click(&mut h, YES);
    says(&h, "You said yes.");
    says(&h, "To move: wall-left (locked), shelf-light (hidden).");
}

#[test]
fn what_was_not_found_is_turned_off_only_by_its_switch() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    click(&mut h, NO);
    says(&h, "shelf-light stays where it is: you said");
    click(&mut h, TURN_OFF);
    click(&mut h, USE);
    let p = &h.state().editor.project;
    for (id, shown) in [
        ("wall-left", true),
        ("shelf-light", false),
        ("poster-light", false),
        ("floater", true),
    ] {
        assert_eq!(p.surface(id).unwrap().visible, shown, "{id}");
    }
}

#[test]
fn the_new_scan_is_put_away_or_used_without_moving_a_surface() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    let before = h.state().editor.project.clone();
    click(&mut h, KEEP_SCAN);
    assert_eq!(h.state().editor.project, before);

    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    let before = h.state().editor.project.clone();
    click(&mut h, KEEP_PLACES);
    let now = &h.state().editor.project;
    assert_ne!(now.outputs[0].scan, before.outputs[0].scan);
    for (a, b) in before.surfaces.iter().zip(&now.surfaces) {
        assert_eq!((&a.warp, a.visible), (&b.warp, b.visible), "{}", a.id);
    }
}

#[test]
fn a_review_is_not_thrown_away_by_another_scan_or_by_the_lab() {
    use crate::editor::lab::act;
    use lumap_control::lab::Action;
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    let now = std::time::Instant::now();
    let kind = crate::editor::scan::Kind::Full;
    let why = h.state_mut().start_scan(kind, None, now).unwrap_err();
    assert!(why.contains("Review surface positions"), "{why}");
    for verb in ["start", "close", "cancel"] {
        let ask = Action::ScanControl { verb: verb.into() };
        let ctx = h.ctx.clone();
        let told = act::run(h.state_mut(), &ctx, &ask, now).to_string();
        assert!(told.contains("Review surface positions"), "{verb}: {told}");
    }
    settle(&mut h);
    let waiting = h.state().scan.as_ref().unwrap();
    assert!(!waiting.proposals().is_empty(), "the review is still there");
}

#[test]
fn comparing_says_so_and_has_a_way_out() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = landed(dir.path());
    let before = h.state().editor.project.clone();
    settle(&mut h);
    // A quick computer may be done already: then the review itself is up.
    if h.state().scan.as_ref().unwrap().comparing() {
        says(&h, COMPARING);
    }
    click(&mut h, KEEP_SCAN);
    assert!(!h.state().scan.as_ref().unwrap().reviewing());
    assert_eq!(h.state().editor.project, before);
}

#[test]
fn a_scan_the_lab_started_moves_nothing_marks_what_it_left_and_says_so() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = landed(dir.path());
    h.state_mut().live.lab_scan = true;
    let before = h.state().editor.project.clone();
    compared(&mut h);
    let told = h.state_mut().scan_outcome().unwrap().unwrap();
    let surfaces = told["surfaces"].as_str().unwrap();
    assert!(surfaces.contains("0 surfaces moved"), "{surfaces}");
    for id in ["wall-left", "shelf-light", "poster-light", "floater"] {
        assert!(surfaces.contains(id), "{surfaces}");
        let now = h.state().editor.project.surface(id).unwrap();
        assert_eq!(now.warp, before.surface(id).unwrap().warp, "{id}");
        assert!(now.is_left_behind(), "{id}");
    }
}

#[test]
fn a_projector_resized_during_the_review_ends_it_with_the_reason() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = reviewing(dir.path());
    click(&mut h, YES);
    h.state_mut().editor.edit(|p| p.outputs[0].width = 640);
    settle(&mut h);
    click(&mut h, USE);
    settle(&mut h);
    assert!(h.query_by_label(USE).is_none(), "the review is over");
    let status = &h.state().editor.status;
    assert!(status.contains("changed size"), "{status}");
}
