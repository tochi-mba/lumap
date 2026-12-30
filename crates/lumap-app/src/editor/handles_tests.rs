#![allow(clippy::float_cmp, clippy::unwrap_used)]
use super::*;
use eframe::egui::Vec2 as EVec2;
use lumap_core::warp::{BezierMesh, Quad};

fn map() -> Mapping {
    Mapping {
        rect: Rect::from_min_size(Pos2::new(10.0, 20.0), EVec2::new(200.0, 100.0)),
    }
}

#[test]
fn mapping_round_trips() {
    let m = map();
    let p = Vec2::new(0.25, 0.5);
    let s = m.to_screen(p);
    assert_eq!(s, Pos2::new(60.0, 70.0));
    let back = m.to_norm(s);
    assert!((back.x - 0.25).abs() < 1e-6 && (back.y - 0.5).abs() < 1e-6);
    let zero = Mapping {
        rect: Rect::from_min_size(Pos2::ZERO, EVec2::ZERO),
    };
    assert!(zero.to_norm(Pos2::new(1.0, 1.0)).is_finite());
}

#[test]
fn handles_and_picking() {
    let quad = WarpKind::Quad(Quad::full_frame());
    let list = handles(&quad, None);
    assert_eq!(list.len(), 4);
    assert_eq!(
        handles(&WarpKind::Bezier(BezierMesh::flat(1, 1).unwrap()), None).len(),
        16
    );
    let mask = Mask::hole(vec![
        Vec2::new(0.1, 0.1),
        Vec2::new(0.9, 0.1),
        Vec2::new(0.5, 0.9),
    ]);
    assert_eq!(handles(&quad, Some(&mask)).len(), 3);
    let m = Mapping {
        rect: Rect::from_min_size(Pos2::ZERO, EVec2::new(100.0, 100.0)),
    };
    assert_eq!(
        pick(&m, &list, Pos2::new(97.0, 2.0), GRAB_RADIUS),
        Some(Handle::Warp(1))
    );
    assert_eq!(pick(&m, &list, Pos2::new(50.0, 50.0), GRAB_RADIUS), None);
    assert_eq!(
        pick(&m, &list, Pos2::new(50.0, 50.0), 1000.0),
        Some(Handle::Warp(0))
    );
}

#[test]
fn snapping() {
    let m = Mapping {
        rect: Rect::from_min_size(Pos2::ZERO, EVec2::new(1000.0, 500.0)),
    };
    let s = snap(&m, Vec2::new(0.004, 0.49), 0, SNAP_RADIUS);
    assert_eq!(s, Vec2::new(0.0, 0.5), "edge and centre within 8 px");
    let s = snap(&m, Vec2::new(0.3, 0.3), 0, SNAP_RADIUS);
    assert_eq!(s, Vec2::new(0.3, 0.3), "nothing near");
    let s = snap(&m, Vec2::new(0.303, 0.3), 10, SNAP_RADIUS);
    assert_eq!(s.x, 0.3, "grid line at 0.3");
    assert_eq!(
        snap(&m, Vec2::new(0.303, 0.3), 10, 0.0),
        Vec2::new(0.303, 0.3),
        "zero radius never snaps"
    );
}

#[test]
fn moves() {
    let quad = WarpKind::Quad(Quad::full_frame());
    let (w, m) = moved(
        &quad,
        None,
        Handle::Warp(2),
        Vec2::new(0.8, 0.9),
        Vec2::ZERO,
    );
    assert!(m.is_none());
    let WarpKind::Quad(q) = w.unwrap() else {
        panic!()
    };
    assert_eq!(q.corners[2], Vec2::new(0.8, 0.9));
    let (w, _) = moved(&quad, None, Handle::All, Vec2::ZERO, Vec2::new(0.1, 0.0));
    let WarpKind::Quad(q) = w.unwrap() else {
        panic!()
    };
    assert_eq!(q.corners[0], Vec2::new(0.1, 0.0));
    let bez = WarpKind::Bezier(BezierMesh::flat(1, 1).unwrap());
    let (w, _) = moved(&bez, None, Handle::Warp(5), Vec2::new(0.5, 0.5), Vec2::ZERO);
    let WarpKind::Bezier(b) = w.unwrap() else {
        panic!()
    };
    assert_eq!(b.control_points[5], Vec2::new(0.5, 0.5));
    let (w, _) = moved(&bez, None, Handle::Warp(99), Vec2::ZERO, Vec2::ZERO);
    assert_eq!(w, Some(bez.clone()));
    let mask = Mask::hole(vec![
        Vec2::new(0.1, 0.1),
        Vec2::new(0.9, 0.1),
        Vec2::new(0.5, 0.9),
    ]);
    let (w, m) = moved(
        &quad,
        Some(&mask),
        Handle::Mask(1),
        Vec2::new(0.4, 0.4),
        Vec2::ZERO,
    );
    assert!(w.is_none());
    assert_eq!(m.unwrap().points[1], Vec2::new(0.4, 0.4));
    let (_, m) = moved(
        &quad,
        Some(&mask),
        Handle::Mask(9),
        Vec2::new(0.4, 0.4),
        Vec2::ZERO,
    );
    assert_eq!(m.unwrap(), mask);
    let (_, m) = moved(
        &quad,
        Some(&mask),
        Handle::All,
        Vec2::ZERO,
        Vec2::new(0.1, 0.1),
    );
    assert_eq!(m.unwrap().points[0], Vec2::new(0.2, 0.2));
    assert_eq!(
        moved(&quad, None, Handle::Mask(0), Vec2::ZERO, Vec2::ZERO),
        (None, None)
    );
}

#[test]
fn containment_and_colours() {
    let q = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.2, 0.2),
            Vec2::new(0.8, 0.2),
            Vec2::new(0.8, 0.8),
            Vec2::new(0.2, 0.8),
        ],
    });
    assert!(contains(&q, Vec2::new(0.5, 0.5)));
    assert!(!contains(&q, Vec2::new(0.1, 0.5)));
    let b = WarpKind::Bezier(BezierMesh::flat(2, 2).unwrap());
    assert!(contains(&b, Vec2::new(0.5, 0.5)));
    assert!(!contains(&b, Vec2::new(1.5, 0.5)));
    assert_ne!(output_color(0), output_color(1));
    assert_eq!(output_color(0), output_color(6));
}

#[test]
fn mask_handles_project_and_drag_in_surface_uv_space() {
    let shrunk = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.2, 0.2),
            Vec2::new(0.6, 0.2),
            Vec2::new(0.6, 0.6),
            Vec2::new(0.2, 0.6),
        ],
    });
    let mask = Mask::hole(vec![
        Vec2::new(0.25, 0.25),
        Vec2::new(0.75, 0.25),
        Vec2::new(0.5, 0.75),
    ]);
    let hs = handles(&shrunk, Some(&mask));
    // UV (0.25, 0.25) inside [0.2..0.6]x[0.2..0.6] lands at output (0.3, 0.3).
    assert!((hs[0].1.x - 0.3).abs() < 1e-6);
    assert!((hs[0].1.y - 0.3).abs() < 1e-6);

    // Dragging handle 0 in output space to (0.4, 0.4) lands at UV (0.5, 0.5).
    let (_, m) = moved(
        &shrunk,
        Some(&mask),
        Handle::Mask(0),
        Vec2::new(0.4, 0.4),
        Vec2::ZERO,
    );
    let pt = m.unwrap().points[0];
    assert!((pt.x - 0.5).abs() < 1e-6);
    assert!((pt.y - 0.5).abs() < 1e-6);
}

#[test]
fn nudge_coalesces_within_window_and_splits_after_timeout() {
    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    let warp = e.project.surface("logo").unwrap().warp.clone();
    let current = warp.points()[0];
    let mut hs = HandleState {
        active: Some(Handle::Warp(0)),
        ..Default::default()
    };
    let t0 = std::time::Instant::now();
    let delta = Vec2::new(0.01, 0.0);

    nudge_handle(
        &mut e,
        &mut hs,
        "logo",
        &warp,
        None,
        Handle::Warp(0),
        current,
        delta,
        t0,
    );
    let after1 = e.project.surface("logo").unwrap().warp.points()[0];
    let warp1 = e.project.surface("logo").unwrap().warp.clone();
    nudge_handle(
        &mut e,
        &mut hs,
        "logo",
        &warp1,
        None,
        Handle::Warp(0),
        after1,
        delta,
        t0 + std::time::Duration::from_millis(200),
    );
    assert_eq!(e.history.undo_len(), 1, "rapid nudges coalesce");

    let warp2 = e.project.surface("logo").unwrap().warp.clone();
    let after2 = warp2.points()[0];
    nudge_handle(
        &mut e,
        &mut hs,
        "logo",
        &warp2,
        None,
        Handle::Warp(0),
        after2,
        delta,
        t0 + std::time::Duration::from_millis(200)
            + NUDGE_COALESCE_WINDOW
            + std::time::Duration::from_millis(100),
    );
    assert_eq!(
        e.history.undo_len(),
        2,
        "nudge after window starts new step"
    );

    flush_expired_nudge(&mut e, &mut hs, t0 + NUDGE_COALESCE_WINDOW * 3);
    assert!(hs.last_nudge.is_none());
}

#[test]
fn bezier_anchor_drag_translates_adjacent_tangents() {
    use lumap_core::warp::BezierMesh;
    let b = BezierMesh::flat(1, 1).unwrap();
    let p0 = b.control_points[0];
    let t_right_0 = b.control_points[1];
    let t_down_0 = b.control_points[4];
    let far_anchor_0 = b.control_points[3];
    let delta = Vec2::new(0.05, -0.03);
    let (new_warp, _) = moved(
        &WarpKind::Bezier(b),
        None,
        Handle::Warp(0),
        p0 + delta,
        delta,
    );
    let WarpKind::Bezier(after) = new_warp.unwrap() else {
        panic!("expected Bezier");
    };
    assert!((after.control_points[0] - (p0 + delta)).length() < 1e-9);
    assert!(
        (after.control_points[1] - (t_right_0 + delta)).length() < 1e-9,
        "right tangent should move with anchor"
    );
    assert!(
        (after.control_points[4] - (t_down_0 + delta)).length() < 1e-9,
        "down tangent should move with anchor"
    );
    assert!(
        (after.control_points[3] - far_anchor_0).length() < 1e-9,
        "non-adjacent anchor stays put"
    );
}

#[test]
fn snap_with_guides_emits_sibling_alignment_guides() {
    let map = Mapping {
        rect: Rect::from_min_size(Pos2::ZERO, EVec2::new(1000.0, 1000.0)),
    };
    let siblings = [Vec2::new(0.25, 0.50)];
    let (snapped, guides) =
        snap_with_guides(&map, Vec2::new(0.252, 0.502), 0, 8.0, &siblings, None);
    assert!((snapped.x - 0.25).abs() < 1e-6);
    assert!((snapped.y - 0.50).abs() < 1e-6);
    assert!(guides
        .iter()
        .any(|g| matches!(g, SnapGuide::Vertical(x) if (x - 0.25).abs() < 1e-6)));
    assert!(guides
        .iter()
        .any(|g| matches!(g, SnapGuide::Horizontal(y) if (y - 0.50).abs() < 1e-6)));
}

fn quad(left: f64, top: f64, right: f64, bottom: f64) -> WarpKind {
    WarpKind::Quad(Quad {
        corners: [
            Vec2::new(left, top),
            Vec2::new(right, top),
            Vec2::new(right, bottom),
            Vec2::new(left, bottom),
        ],
    })
}

fn wide() -> Mapping {
    Mapping {
        rect: Rect::from_min_size(Pos2::ZERO, EVec2::new(1000.0, 500.0)),
    }
}

#[test]
fn a_moved_side_takes_its_two_corners_and_nothing_else() {
    let before = quad(0.2, 0.2, 0.6, 0.6);
    let by = Vec2::new(0.1, 0.05);
    for side in 0..4 {
        let (after, mask) = moved(&before, None, Handle::Side(side), Vec2::ZERO, by);
        assert!(mask.is_none());
        let after = after.unwrap().points();
        for (k, p) in before.points().into_iter().enumerate() {
            let taken = k == side || k == (side + 1) % 4;
            let want = if taken { p + by } else { p };
            assert_eq!(after[k], want, "corner {k} with side {side}");
        }
    }
}

#[test]
fn a_moved_edge_of_a_curved_surface_keeps_its_curve() {
    let before = WarpKind::Bezier(BezierMesh::flat(2, 2).unwrap());
    let by = Vec2::new(0.0, -0.1);
    let after = sides::shifted(&before, 0, by);
    for k in 0..=10 {
        let t = f64::from(k) / 10.0;
        let (was, is) = (sides::along(&before, 0, t), sides::along(&after, 0, t));
        assert!(is.distance(was + by) < 1e-9, "at {t}");
        let (was, is) = (sides::along(&before, 2, t), sides::along(&after, 2, t));
        assert!(is.distance(was) < 1e-9, "the far edge stays at {t}");
    }
}

#[test]
fn a_side_goes_straight_out_and_stops_at_a_line() {
    let warp = quad(0.2, 0.2, 0.4, 0.6);
    let catch = sides::Catch {
        grid: 0,
        others: &[],
        wall: None,
    };
    // To the right, and a little down as a hand does: only the right counts.
    let (free, guides) = sides::straight(&wide(), &warp, 1, Vec2::new(0.05, 0.03), Some(&catch));
    assert!(free.distance(Vec2::new(0.05, 0.0)) < 1e-9 && guides.is_empty());
    let (held, guides) = sides::straight(&wide(), &warp, 1, Vec2::new(0.095, 0.03), Some(&catch));
    assert!(held.distance(Vec2::new(0.1, 0.0)) < 1e-9);
    assert_eq!(guides, vec![SnapGuide::Vertical(0.5)]);
    let (loose, _) = sides::straight(&wide(), &warp, 1, Vec2::new(0.095, 0.0), None);
    assert!(loose.distance(Vec2::new(0.095, 0.0)) < 1e-9);
}

#[test]
fn side_handles_need_room_and_stay_in_view() {
    let m = wide();
    let all = |warp: &WarpKind, view: Rect| -> Vec<Handle> {
        sides::handles(&m, warp, view)
            .into_iter()
            .map(|(h, _)| h)
            .collect()
    };
    assert_eq!(all(&quad(0.2, 0.2, 0.6, 0.6), m.rect).len(), 4);
    assert!(all(&quad(0.2, 0.2, 0.23, 0.26), m.rect).is_empty());
    // Wide and low: the long sides have room, the short ones do not.
    let low = all(&quad(0.2, 0.2, 0.6, 0.27), m.rect);
    assert_eq!(low, vec![Handle::Side(0), Handle::Side(2)]);
    // Half outside: the handle is in the middle of what is seen.
    let half = quad(0.8, 0.2, 1.2, 0.6);
    let top = sides::handles(&m, &half, m.rect)[0].1;
    assert!((top.x - 0.9).abs() < 0.02, "{top:?}");
    // The points of a curved surface keep their room as well.
    let curved = WarpKind::Bezier(BezierMesh::flat(2, 2).unwrap());
    for (_, p) in sides::handles(&m, &curved, m.rect) {
        let near = handles(&curved, None)
            .into_iter()
            .any(|(_, c)| m.to_screen(c).distance(m.to_screen(p)) < 20.0);
        assert!(!near, "{p:?}");
    }
}

#[test]
fn a_whole_surface_catches_on_the_nearest_line() {
    // The left side is 6 points from the middle, the right one 2 points from the edge.
    let points = quad(0.494, 0.2, 0.998, 0.7).points();
    let (delta, guides) = drag::snap_body(&wide(), &points, Vec2::ZERO, 0, &[]);
    assert!(delta.distance(Vec2::new(0.002, 0.0)) < 1e-9, "{delta:?}");
    assert_eq!(guides, vec![SnapGuide::Vertical(1.0)]);
    // Lying on a line still shows the line.
    let points = quad(0.5, 0.2, 0.7, 0.7).points();
    let (delta, guides) = drag::snap_body(&wide(), &points, Vec2::ZERO, 0, &[]);
    assert_eq!(delta, Vec2::ZERO);
    assert_eq!(guides, vec![SnapGuide::Vertical(0.5)]);
}

#[test]
fn a_surface_resting_on_a_snap_line_moves_a_little_without_alt() {
    use egui_kittest::Harness;
    struct State {
        editor: Editor,
        handles: HandleState,
    }
    let mut project = lumap_core::project::demo_project();
    project.surfaces.truncate(1);
    project.surfaces[0].output = "left".into();
    project.surfaces[0].locked = false;
    project.surfaces[0].warp = quad(0.1, 0.5, 0.3, 0.8);
    let mut second = project.surfaces[0].clone();
    second.id = "wall-right".into();
    second.warp = quad(0.6, 0.46, 0.8, 0.76);
    project.surfaces.push(second);
    let mut editor = Editor::new(project, None);
    editor.select_surface("wall-left", false);
    let handles = HandleState {
        snap: true,
        ..HandleState::default()
    };
    let mut h = Harness::builder()
        .with_size(EVec2::new(1000.0, 500.0))
        .build_ui_state(
            |ui, st: &mut State| {
                let m = wide();
                let resp = ui.allocate_rect(m.rect, egui::Sense::click_and_drag());
                let _ = interact(ui, &mut st.editor, &mut st.handles, &resp, &m, "left");
            },
            State { editor, handles },
        );
    h.run_steps(2);
    let top_of = |h: &Harness<'_, State>, id: &str| {
        h.state().editor.project.surface(id).unwrap().warp.points()[0].y
    };
    let move_to = |h: &mut Harness<'_, State>, pos: Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        h.run_steps(2);
    };
    let press = |h: &mut Harness<'_, State>, pos: Pos2, pressed: bool| {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    };
    // Cross click distance horizontally while still on y = 0.5, then drag 3 px down (< SNAP_RADIUS).
    let s1_start = Pos2::new(200.0, 325.0);
    move_to(&mut h, s1_start);
    press(&mut h, s1_start, true);
    move_to(&mut h, Pos2::new(208.0, 325.0));
    move_to(&mut h, Pos2::new(208.0, 328.0));
    assert!((top_of(&h, "wall-left") - 0.506).abs() < 1e-4);
    assert!(!h
        .state()
        .handles
        .snap_guides
        .contains(&SnapGuide::Horizontal(0.5)));
    // Move past SNAP_RADIUS (14 px down), then back to 4 px: the line catches again.
    move_to(&mut h, Pos2::new(208.0, 339.0));
    move_to(&mut h, Pos2::new(208.0, 329.0));
    assert!((top_of(&h, "wall-left") - 0.5).abs() < 1e-4);
    assert!(h
        .state()
        .handles
        .snap_guides
        .contains(&SnapGuide::Horizontal(0.5)));
    press(&mut h, Pos2::new(208.0, 329.0), false);
    // Another surface approaching Horizontal(0.5) from 20 px away still snaps.
    let s2_start = Pos2::new(700.0, 305.0);
    move_to(&mut h, s2_start);
    press(&mut h, s2_start, true);
    move_to(&mut h, Pos2::new(700.0, 321.0));
    assert!((top_of(&h, "wall-right") - 0.5).abs() < 1e-4);
    assert!(h
        .state()
        .handles
        .snap_guides
        .contains(&SnapGuide::Horizontal(0.5)));
    press(&mut h, Pos2::new(700.0, 321.0), false);
}
