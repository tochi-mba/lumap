//! UI tests for automatic wall-minus-child cutout rows and hide-behavior controls.

use super::*;
use lumap_core::project::CutWhenHidden;
use lumap_session::scan::map_room::{map_room, scan_of, Ask};

fn mapped_wall_and_children() -> Harness<'static, LumapApp> {
    let mut p = demo_project();
    p.surfaces.clear();
    let mut e = Editor::new(p, None);
    let wall = ("Wall", [10.0, 10.0, 300.0, 160.0]);
    let panel = ("Panel", [40.0, 40.0, 60.0, 80.0]);
    let tv = ("Box TV", [180.0, 40.0, 80.0, 50.0]);
    e.scans.put(scan_of("left", &[wall, panel, tv]));
    map_room(
        &mut e,
        Ask {
            projector: None,
            leave_out: &[],
            guard: true,
        },
    )
    .unwrap();
    let mut h = harness(e);
    workspace(&mut h, "Design");
    settle(&mut h);
    h
}

fn wall_holes(h: &Harness<'_, LumapApp>) -> Vec<lumap_core::mask::Mask> {
    h.state()
        .editor
        .project
        .surface("wall")
        .unwrap()
        .masks
        .iter()
        .filter(|m| m.subtract)
        .cloned()
        .collect()
}

#[test]
fn parent_wall_shows_cut_out_for_rows_and_remove_this_cut_undoes() {
    let mut h = mapped_wall_and_children();
    h.state_mut().editor.select_surface("wall", false);
    settle(&mut h);
    click(&mut h, "Masks & Pins");
    assert!(h.query_by_label("Cut out for: panel").is_some());
    assert!(h.query_by_label("Cut out for: box-tv").is_some());
    assert_eq!(wall_holes(&h).len(), 2);

    h.get_all_by_label("Remove this cut")
        .next()
        .unwrap()
        .click();
    settle(&mut h);
    assert_eq!(wall_holes(&h).len(), 1);
    assert_eq!(h.state().editor.project.cut_by_of("wall").len(), 1);

    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert_eq!(wall_holes(&h).len(), 2);
    assert_eq!(h.state().editor.project.cut_by_of("wall").len(), 2);
}

#[test]
fn child_surface_toggles_wall_fills_in_or_stays_dark() {
    let mut h = mapped_wall_and_children();
    h.state_mut().editor.select_surface("panel", false);
    settle(&mut h);
    click(&mut h, "Masks & Pins");
    assert!(h.query_by_label("When this is hidden:").is_some());
    assert!(h.query_by_label("the wall fills in").is_some());
    assert!(h.query_by_label("it stays dark").is_some());

    click(&mut h, "it stays dark");
    let link = h
        .state()
        .editor
        .project
        .cut_by_of("wall")
        .into_iter()
        .find(|e| e.child == "panel")
        .unwrap();
    assert_eq!(link.when_hidden, CutWhenHidden::StayDark);

    // Hiding the child with StayDark keeps the wall cutout dark.
    click(&mut h, "Show panel");
    assert!(!h.state().editor.project.surface("panel").unwrap().visible);
    assert_eq!(wall_holes(&h).len(), 2);

    // Switching to FillWall while hidden immediately removes the cutout so the wall fills in.
    click(&mut h, "the wall fills in");
    assert_eq!(wall_holes(&h).len(), 1);
    let link = h
        .state()
        .editor
        .project
        .cut_by_of("wall")
        .into_iter()
        .find(|e| e.child == "panel")
        .unwrap();
    assert_eq!(link.when_hidden, CutWhenHidden::FillWall);
}

#[test]
fn post_scan_overlap_notice_shows_and_selects_trimmed_surface() {
    let _settings = settings_guard();
    let mut show = demo_project();
    show.surfaces.clear();
    let mut h = harness(Editor::new(show, None));
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(lumap_core::project::Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    });
    let actions = crate::editor::panels::Actions {
        scan: Some((crate::editor::scan::Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut()
        .run_scan_action(&actions, std::time::Instant::now());
    h.run_steps(2);
    let left_panel = ("Left panel", [20.0, 40.0, 140.0, 100.0]);
    let right_panel = ("Right panel", [100.0, 40.0, 140.0, 100.0]);
    let scan = scan_of("left", &[left_panel, right_panel]);
    let folder = scan.folder.to_string_lossy().into_owned();
    h.state_mut()
        .editor
        .edit(|p| p.outputs[0].scan = Some(folder));
    h.state_mut().editor.scans.put(scan);
    h.state_mut().scan.as_mut().unwrap().set_done_for_test();
    settle(&mut h);

    click(&mut h, "Use these 2");
    assert!(h
        .query_by_label(lumap_session::scan::map_room::cutouts::OVERLAP_NOTICE)
        .is_some());
    click(&mut h, "Show me");
    assert_eq!(h.state().editor.selected_surfaces(), vec!["right-panel"]);
}

#[test]
fn uncertain_child_shows_shadow_recovery_row_and_fills_wall_in_one_undo() {
    let mut h = mapped_wall_and_children();
    h.state_mut().editor.edit(|p| {
        if let Some(tv) = p.surface_mut("box-tv") {
            tv.guessed = None;
        }
        if let Some(panel) = p.surface_mut("panel") {
            let corners = panel.warp.outer_corners();
            panel.guessed = Some(lumap_core::project::GuessedShape {
                why: lumap_core::project::ShapeGuess::Upright,
                corners,
            });
        }
    });
    h.state_mut().editor.select_surface("wall", false);
    settle(&mut h);
    click(&mut h, "Masks & Pins");

    assert!(h
        .query_by_label("lumap is not sure this is a thing.")
        .is_some());
    let steps = h.state().editor.history.undo_len();
    click(&mut h, "It is only a shadow: fill the wall in");
    assert!(h.state().editor.project.surface("panel").is_none());
    assert_eq!(wall_holes(&h).len(), 1);
    assert_eq!(h.state().editor.history.undo_len(), steps + 1);
    assert!(h.state_mut().editor.undo());
    assert!(h.state().editor.project.surface("panel").is_some());
    assert_eq!(wall_holes(&h).len(), 2);
}

#[test]
fn moving_linked_child_moves_parent_cutout_and_undoes_together() {
    let mut h = mapped_wall_and_children();
    let before_hole = wall_holes(&h)[0].points[0];
    let old = lumap_session::scan::map_room::cutouts::visible_outline(
        h.state().editor.project.surface("panel").unwrap(),
    )
    .unwrap();
    let shifted = h
        .state()
        .editor
        .project
        .surface("panel")
        .unwrap()
        .warp
        .map_points(|p| p + Vec2::new(0.05, 0.0));
    h.state_mut().editor.set_warp("panel", shifted);
    lumap_session::scan::map_room::cutouts::sync_parent_cutouts(
        &mut h.state_mut().editor.project,
        "panel",
        &old,
    );
    h.state_mut().editor.commit();

    let after_hole = wall_holes(&h)[0].points[0];
    assert!(
        after_hole.x > before_hole.x + 0.03,
        "expected hole to move right: {before_hole:?} -> {after_hole:?}"
    );
    assert!(h.state_mut().editor.undo());
    let undone_hole = wall_holes(&h)[0].points[0];
    assert!((undone_hole.x - before_hole.x).abs() < 1e-9);
}
