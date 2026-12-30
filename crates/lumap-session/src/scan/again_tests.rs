//! Scanning a room again: what taking the second scan in does to the surfaces that were made on
//! the first. The projector has moved, a poster is gone and a shelf was moved along the wall;
//! the camera stands where it did.

#![allow(clippy::unwrap_used)]

use super::tests::editor_with;
use super::*;
use crate::scan::rematch::fixture::{wall_scan, Thing, PROJECTOR};
use crate::scan::rematch::{SurfaceAction, WhyStay};
use lumap_core::geom::Vec2;
use lumap_core::haptics::ControllerLocation;
use lumap_core::warp::{Quad, WarpKind};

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

/// How far the projector's picture moved between the scans, in its pixels.
fn moved() -> Vec2 {
    Vec2::new(16.0, 10.0)
}

fn quad(corners: [Vec2; 4]) -> WarpKind {
    WarpKind::Quad(Quad { corners })
}

/// A show in `name`'s own folder with the wall scanned and a surface on the door, the shelf and
/// the poster, and its second scan landed.
fn scanned_again(name: &str) -> (ScanSession, Editor) {
    let shelf = Thing {
        at: [90.0, 50.0, 130.0, 62.0],
        ..SHELF
    };
    scanned_again_with(name, &[DOOR, shelf], moved())
}

/// The same with `things` on the wall in the second scan, and the picture moved `by` that much.
fn scanned_again_with(name: &str, things: &[Thing], by: Vec2) -> (ScanSession, Editor) {
    let dir = crate::folders::sandbox_root().join("scan-again").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut editor = editor_with("p");
    editor.path = Some(dir.join("show.lumap.toml"));
    let first = wall_scan(
        "p",
        dir.join("show.scan").join("p"),
        &[DOOR, SHELF, POSTER],
        Vec2::ZERO,
    );
    first.save(&first.camera_photo()).unwrap();
    let out = &mut editor.project.outputs[0];
    (out.width, out.height) = PROJECTOR;
    out.scan = Some("show.scan/p".into());
    editor.scans.put(first);
    let model = lumap_core::project::demo_project().surfaces[0].clone();
    for thing in [DOOR, SHELF, POSTER] {
        let mut s = model.clone();
        s.id = format!("{}-light", thing.name);
        s.output = "p".into();
        s.warp = quad(thing.corners(Vec2::ZERO));
        editor.project.surfaces.push(s);
    }
    let mut session = ScanSession::start(
        Kind::Full,
        &editor,
        &["p".into()],
        "Test camera",
        editor.scan_root(),
        Instant::now(),
    );
    session
        .land_for_test(wall_scan("p", dir.join("new"), things, by))
        .unwrap();
    (session, editor)
}

fn corners(editor: &Editor, id: &str) -> [Vec2; 4] {
    editor.project.surface(id).unwrap().warp.outer_corners()
}

fn near(got: [Vec2; 4], want: [Vec2; 4]) {
    for (a, b) in got.iter().zip(&want) {
        assert!(a.distance(*b) < 0.01, "{got:?}, not {want:?}");
    }
}

fn left_behind(editor: &Editor, id: &str) -> bool {
    editor.project.surface(id).unwrap().is_left_behind()
}

#[test]
fn a_second_scan_moves_what_it_is_sure_of_in_one_step_and_names_the_rest() {
    let (mut session, mut editor) = scanned_again("moves");
    let before = editor.project.clone();
    let steps = editor.history.undo_len();
    assert!(session.compared_for_test(&editor));
    assert_eq!(editor.project, before, "looking changes nothing");
    let plan = &session.proposals()[0];
    assert!(plan.camera_same(), "the camera stood still");
    let action = |id: &str| plan.actions.iter().find(|a| a.surface_id() == id).unwrap();
    assert!(matches!(action("door-light"), SurfaceAction::Move(_)));
    assert!(matches!(action("shelf-light"), SurfaceAction::Ask { .. }));
    assert!(matches!(
        action("poster-light"),
        SurfaceAction::Stay {
            why: WhyStay::NotFound,
            ..
        }
    ));
    session.answer_match("p", "shelf-light", true);
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 1);
    near(corners(&editor, "door-light"), DOOR.corners(moved()));
    let along = moved() + Vec2::new(40.0, 0.0);
    near(corners(&editor, "shelf-light"), SHELF.corners(along));
    assert_eq!(corners(&editor, "poster-light"), POSTER.corners(Vec2::ZERO));
    assert!(editor.project.surface("poster-light").unwrap().visible);
    assert_eq!(
        session.told(),
        "2 surfaces moved, 1 left in place: poster-light. Undo puts everything back."
    );
    assert_eq!(editor.history.undo_len(), steps + 1);
    assert!(editor.undo());
    let taken = {
        assert_eq!(editor.project, before, "one undo puts everything back");
        assert!(editor.redo());
        editor.project.clone()
    };
    near(
        taken.surface("door-light").unwrap().warp.outer_corners(),
        DOOR.corners(moved()),
    );
    assert_ne!(taken.outputs[0].scan, before.outputs[0].scan);
    assert!(editor.undo());
    assert_eq!(editor.project, before);
}

#[test]
fn a_no_and_keeping_the_old_places_move_nothing() {
    let (mut session, mut editor) = scanned_again("no");
    session.compared_for_test(&editor);
    session.answer_match("p", "shelf-light", false);
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 1);
    assert_eq!(corners(&editor, "shelf-light"), SHELF.corners(Vec2::ZERO));

    let (mut session, mut editor) = scanned_again("keep");
    let before = editor.project.clone();
    session.compared_for_test(&editor);
    session.choose_places(false);
    assert_eq!(session.adopt(&mut editor), 1);
    for s in &before.surfaces {
        let now = editor.project.surface(&s.id).unwrap();
        assert_eq!((&now.warp, now.visible), (&s.warp, s.visible));
    }
    assert!(editor.undo());
    assert_eq!(editor.project, before);
}

#[test]
fn a_scan_put_away_at_the_review_changes_nothing() {
    let (mut session, mut editor) = scanned_again("away");
    let before = editor.project.clone();
    let steps = editor.history.undo_len();
    session.compared_for_test(&editor);
    session.reject();
    assert_eq!(session.adopt(&mut editor), 0);
    assert_eq!(editor.project, before);
    assert_eq!(editor.history.undo_len(), steps);
}

#[test]
fn a_surface_changed_while_the_review_is_open_keeps_that_change() {
    let (mut session, mut editor) = scanned_again("changed");
    session.compared_for_test(&editor);
    let nudge = Vec2::new(0.02, 0.0);
    editor.edit(|p| {
        let s = p.surface_mut("door-light").unwrap();
        s.warp = s.warp.map_points(|p| p + nudge);
        s.opacity = 0.3;
    });
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 1);
    let want = DOOR.corners(moved()).map(|c| c + nudge);
    near(corners(&editor, "door-light"), want);
    let opacity = editor.project.surface("door-light").unwrap().opacity;
    assert!((opacity - 0.3).abs() < 1e-9);
}

#[test]
fn a_review_against_a_scan_the_show_no_longer_has_moves_nothing_and_says_so() {
    let (mut session, mut editor) = scanned_again("stale");
    session.compared_for_test(&editor);
    let dir = editor.base_dir();
    let other = wall_scan("p", dir.join("show.scan/other"), &[DOOR], Vec2::ZERO);
    editor.scans.put(other);
    let warps: Vec<_> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.warp.clone())
        .collect();
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 1);
    let now: Vec<_> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.warp.clone())
        .collect();
    assert_eq!(now, warps);
    let said = session.problems().join(" ");
    assert!(said.contains("none of its surfaces were moved"), "{said}");
    assert!(left_behind(&editor, "door-light"));
}

#[test]
fn a_first_scan_that_does_not_load_is_said() {
    let (mut session, mut editor) = scanned_again("unread");
    editor.scans = crate::scan::ScanStore::default();
    assert!(session.compared_for_test(&editor), "each surface is named");
    assert_eq!(session.proposals()[0].stay_count, 3);
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 1);
    let said = session.problems().join(" ");
    assert!(said.contains("could not be read"), "{said}");
    assert_eq!(corners(&editor, "door-light"), DOOR.corners(Vec2::ZERO));
    assert!(left_behind(&editor, "door-light"));
}

#[test]
fn a_lamp_found_before_is_placed_anew_in_the_same_step() {
    let (mut session, mut editor) = scanned_again("lamp");
    editor.project.game.controller_location = Some(ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: Some("p".into()),
        projector_pos: Some([0.5, 0.5]),
        stage_pos: [0.5, 0.5],
        surface_id: None,
        confidence: 1.0,
        by_hand: false,
    });
    let before = editor.project.clone();
    session.compared_for_test(&editor);
    session.choose_places(false);
    assert_eq!(session.adopt(&mut editor), 1);
    let place = editor.project.game.controller_location.clone().unwrap();
    let at = place.projector_pos.unwrap();
    assert!((at[0] - 0.55).abs() < 0.02 && (at[1] - 0.5556).abs() < 0.02);
    assert!(editor.undo());
    assert_eq!(editor.project, before);
}

#[test]
fn scanning_a_room_where_nothing_moved_leaves_every_surface_as_it_was() {
    let (mut session, mut editor) = scanned_again_with("still", &[DOOR, SHELF, POSTER], Vec2::ZERO);
    let before = editor.project.clone();
    session.compared_for_test(&editor);
    assert_eq!(session.proposals()[0].stay_count, 3);
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 1);
    for s in &before.surfaces {
        let now = editor.project.surface(&s.id).unwrap();
        assert_eq!(now.warp, s.warp, "{}", s.id);
        assert!(!now.is_left_behind());
    }
    assert_eq!(
        session.told(),
        "0 surfaces moved. Undo puts everything back."
    );
}

#[test]
fn what_undo_brings_back_and_a_show_opened_meanwhile_leave_the_review_as_it_was() {
    let (mut session, mut editor) = scanned_again("back");
    session.compared_for_test(&editor);
    session.answer_match("p", "shelf-light", true);
    let moves = session.proposals()[0].moved_count;
    assert_eq!(moves, 2);
    editor.edit(|p| p.surfaces.retain(|s| s.id != "door-light"));
    assert!(session.review_places(&editor));
    assert_eq!(session.proposals()[0].moved_count, 1);
    assert!(editor.undo());
    assert!(session.review_places(&editor));
    assert_eq!(session.proposals()[0].moved_count, moves);
    // Another show is opened, looked at, and closed again.
    let path = editor.path.replace("elsewhere/other.lumap.toml".into());
    let show = std::mem::replace(&mut editor.project, lumap_core::project::demo_project());
    assert!(session.review_places(&editor), "it waits");
    assert!(session.waits_for_its_show(&editor));
    assert_eq!(session.proposals()[0].moved_count, moves);
    (editor.path, editor.project) = (path, show);
    assert!(session.review_places(&editor));
    assert!(!session.waits_for_its_show(&editor));
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 1);
    near(corners(&editor, "door-light"), DOOR.corners(moved()));
    let said = session.told();
    assert!(said.starts_with("2 surfaces moved"), "{said}");
}

#[test]
fn a_scan_that_cannot_go_in_ends_the_review_and_says_why() {
    let (mut session, mut editor) = scanned_again("resized");
    session.compared_for_test(&editor);
    session.answer_match("p", "shelf-light", true);
    editor.edit(|p| p.outputs[0].width = 640);
    let before = editor.project.clone();
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 0);
    assert!(!session.reviewing(), "no window with dead buttons");
    let said = session.problems().join(" ");
    assert!(said.contains("Scan it again"), "{said}");
    assert_eq!(editor.project, before);
}

#[test]
fn a_scan_nobody_answers_for_leaves_every_surface_marked() {
    let (mut session, mut editor) = scanned_again("unanswered");
    session.compared_for_test(&editor);
    session.take_unanswered();
    assert_eq!(session.adopt(&mut editor), 1);
    assert_eq!(corners(&editor, "door-light"), DOOR.corners(Vec2::ZERO));
    for id in ["door-light", "shelf-light", "poster-light"] {
        assert!(left_behind(&editor, id), "{id}");
        assert!(session.told().contains(id), "{}", session.told());
    }
}

#[test]
fn comparing_runs_beside_the_show_and_can_be_stopped() {
    let (mut session, mut editor) = scanned_again("stopped");
    let before = editor.project.clone();
    // The first ask only starts it: the frame that asked is not held up.
    assert!(session.review_places(&editor));
    assert!(session.comparing());
    assert!(session.proposals().is_empty());
    assert_eq!(session.adopt(&mut editor), 0, "nothing goes in meanwhile");
    session.cancel(&mut editor);
    assert!(!session.reviewing());
    assert_eq!(session.phase(), &Phase::Cancelled);
    assert!(!session.review_places(&editor), "a late answer is dropped");
    assert_eq!(session.adopt(&mut editor), 0);
    assert_eq!(editor.project, before);
    let kept = std::fs::read_dir(editor.scan_root()).unwrap().count();
    assert_eq!(kept, 1, "only the scan the show has");
}

#[test]
fn what_changes_while_it_compares_is_in_the_review() {
    let (mut session, mut editor) = scanned_again("meanwhile");
    assert!(session.review_places(&editor));
    editor.edit(|p| p.surfaces.retain(|s| s.id != "poster-light"));
    session.compared_for_test(&editor);
    let ids: Vec<&str> = session.proposals()[0]
        .actions
        .iter()
        .map(SurfaceAction::surface_id)
        .collect();
    assert_eq!(ids, ["door-light", "shelf-light"]);
}

#[test]
fn two_projectors_each_carry_their_own_surfaces_in_one_step() {
    let (mut session, mut editor) = scanned_again("two");
    let dir = editor.base_dir();
    let first = wall_scan(
        "q",
        dir.join("show.scan").join("q"),
        &[DOOR, POSTER],
        Vec2::ZERO,
    );
    first.save(&first.camera_photo()).unwrap();
    editor.scans.put(first);
    editor.edit(|p| {
        let mut out = p.outputs[0].clone();
        out.id = "q".into();
        out.scan = Some("show.scan/q".into());
        p.outputs.push(out);
        let mut s = p.surface("door-light").unwrap().clone();
        s.id = "q-door".into();
        s.output = "q".into();
        p.surfaces.push(s);
    });
    let other_way = Vec2::new(-12.0, 6.0);
    session
        .land_for_test(wall_scan("q", dir.join("newq"), &[DOOR, POSTER], other_way))
        .unwrap();
    let before = editor.project.clone();
    let steps = editor.history.undo_len();
    session.compared_for_test(&editor);
    assert_eq!(session.proposals().len(), 2);
    session.answer_match("p", "shelf-light", false);
    session.choose_places(true);
    assert_eq!(session.adopt(&mut editor), 2);
    near(corners(&editor, "door-light"), DOOR.corners(moved()));
    near(corners(&editor, "q-door"), DOOR.corners(other_way));
    assert_eq!(editor.history.undo_len(), steps + 1);
    assert!(editor.undo());
    assert_eq!(editor.project, before);
}

#[test]
fn moved_camera_rescan_keeps_round_thing_on_slanted_wall_true() {
    use crate::outline_surface::drawn_room::{scan_with_projector, Face, ProjectorPose, H, W};
    use crate::outline_surface::{add_outline_surface, lit_outline};
    use crate::scan::rematch::{build_plan, extract_faces, remember_suggestion};
    use lumap_vision::find::{Suggestion, SuggestionKind};
    use std::f64::consts::TAU;

    let wall = Face::new([0.0, 0.2, 3.0], 40.0, 0.0, [4.0, 3.0], 200).marked(&[
        [-1.5, -0.62, 1.5, -0.55],
        [-1.5, 0.52, 1.5, 0.6],
        [-1.2, -0.45, -1.1, 0.45],
        [1.1, -0.45, 1.25, 0.45],
    ]);
    let clock_wall: Vec<[f64; 2]> = (0..12)
        .map(|i| {
            let a = TAU * (f64::from(i) + 0.3) / 12.0;
            [0.2 + 0.3 * a.cos(), -0.05 + 0.3 * a.sin()]
        })
        .collect();
    let add_clock = |s: &mut ScanData, pts: Vec<Vec2>| {
        s.found.clear();
        s.stretch.clear();
        s.found.push(Suggestion {
            kind: SuggestionKind::Polygon,
            points: pts
                .into_iter()
                .map(|p| Vec2::new(p.x * f64::from(W), p.y * f64::from(H)))
                .collect(),
            score: 0.95,
            label: "Clock".into(),
        });
        s.stretch.push(Some(1.0));
    };

    let mut first = scan_with_projector("p", std::slice::from_ref(&wall), Face::lit_at);
    let first_outline = wall.outline(&clock_wall);
    add_clock(&mut first, first_outline.clone());

    let pose2 = ProjectorPose::aimed_at([0.50, 0.16, -0.25], [0.0, 0.2, 3.0], 8.0, 1.05);
    let mut second = scan_with_projector("p", std::slice::from_ref(&wall), |f, x, y| {
        pose2.lit_at(f, x, y)
    });
    add_clock(&mut second, pose2.outline(&wall, &clock_wall));

    let mut editor = editor_with("p");
    editor.project.surfaces.clear();
    editor.scans.put(first);
    let first_ref = editor.scans.get("p").unwrap();
    let pts: Vec<[f64; 2]> = first_outline.iter().map(|p| [p.x, p.y]).collect();
    let id = add_outline_surface(&mut editor, "p", "clock", &pts).unwrap();
    {
        let s = editor.project.surface_mut(&id).unwrap();
        remember_suggestion(s, &first_ref, 0);
        assert_eq!(s.shape_guess(), None);
    }

    let old_faces = extract_faces(&first_ref);
    let new_faces = extract_faces(&second);
    let surf_refs: Vec<_> = editor.project.surfaces_for_output("p");
    let mut plan = build_plan("p", &old_faces, &new_faces, None, &surf_refs);
    assert!(!plan.camera_same());
    assert!(!plan.face_pairs[0].lands_followed);
    plan.answer_question(&id, true);
    let did = plan.apply_edits(&mut editor.project, Some(&second));
    assert_eq!(did.moved, [id.as_str()]);

    let s = editor.project.surface(&id).unwrap();
    assert_eq!(s.shape_guess(), None);
    let got = s.warp.outer_corners();
    let px = |p: Vec2| Vec2::new(p.x * f64::from(W), p.y * f64::from(H));
    for (corner, [x, y]) in got
        .iter()
        .zip([[-0.1, -0.35], [0.5, -0.35], [0.5, 0.25], [-0.1, 0.25]])
    {
        let off = px(*corner).distance(px(pose2.lit_at(&wall, x, y)));
        assert!(off < 3.0, "corner off by {off:.1} px: {got:?}");
    }
    let on = got.map(|c| pose2.place(&wall, c));
    let wide = f64::midpoint(on[0].distance(on[1]), on[3].distance(on[2]));
    let high = f64::midpoint(on[0].distance(on[3]), on[1].distance(on[2]));
    assert!(((wide / high) - 1.0).abs() < 0.03, "aspect {wide}/{high}");
    for p in lit_outline(s).unwrap() {
        let r = pose2.place(&wall, p).distance(Vec2::new(0.2, -0.05));
        assert!((r / 0.3 - 1.0).abs() < 0.03, "rim radius {r}");
    }
}

#[test]
fn plan_rematch_on_fake_scans_moves_asks_keeps_missing_and_adopts() {
    use crate::scan::rematch::plan_rematch;

    let shelf_moved = Thing {
        at: [90.0, 50.0, 130.0, 62.0],
        ..SHELF
    };
    let shift = moved();
    let root = crate::folders::sandbox_root().join("rematch-fake-scan");
    let old = wall_scan("p", root.join("old"), &[DOOR, SHELF, POSTER], Vec2::ZERO);
    let new = wall_scan("p", root.join("new"), &[DOOR, shelf_moved], shift);
    let mut editor = editor_with("p");
    let model = lumap_core::project::demo_project().surfaces[0].clone();
    for thing in [DOOR, SHELF, POSTER] {
        let mut s = model.clone();
        s.id = format!("{}-light", thing.name);
        s.output = "p".into();
        s.warp = quad(thing.corners(Vec2::ZERO));
        editor.project.surfaces.push(s);
    }
    let mut plan = plan_rematch(&editor.project, &old, &new);
    assert!(plan.camera_same());
    assert_eq!(plan.old_folder, old.folder);
    assert_eq!(
        (plan.moved_count, plan.ask_count, plan.stay_count),
        (1, 1, 1)
    );
    assert!(plan.actions.iter().any(|a| matches!(
        a,
        SurfaceAction::Stay {
            why: WhyStay::NotFound,
            ..
        } if a.surface_id() == "poster-light"
    )));
    plan.answer_question("shelf-light", true);
    let did = plan.apply_edits(&mut editor.project, None);
    assert_eq!(did.moved.len(), 2);
    near(corners(&editor, "door-light"), DOOR.corners(shift));
    near(corners(&editor, "shelf-light"), shelf_moved.corners(shift));
    assert_eq!(corners(&editor, "poster-light"), POSTER.corners(Vec2::ZERO));
    assert!(editor.project.surface("poster-light").unwrap().visible);
    assert!(left_behind(&editor, "poster-light"));
}
