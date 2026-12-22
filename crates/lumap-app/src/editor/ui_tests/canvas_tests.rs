#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]
use super::*;

#[test]
fn show_inspector_and_media_dialog() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_library(&mut h);
    click(&mut h, crate::editor::panels::steps::content::SPOUT_FOLD);
    click(&mut h, "Add Spout receiver");
    assert!(h
        .state()
        .editor
        .project
        .sources
        .iter()
        .any(|s| s.id == "spout"));
    h.get_all_by_label("Blackout").next().unwrap().click();
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    let dir = tempfile::tempdir().unwrap();
    let img = dir.path().join("pic.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 255]))
        .save(&img)
        .unwrap();
    fake(&mut h, |d| d.media = vec![img.clone()]);
    click(&mut h, "Add media…");
    assert!(h
        .state()
        .editor
        .project
        .sources
        .iter()
        .any(|s| s.id == "pic"));
}

#[test]
fn canvas_drag_moves_a_corner_and_keys_nudge_it() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    h.state_mut().canvas.handles.snap = false;
    let rect = h.state().canvas.last_rect.unwrap();
    let map = Mapping { rect };
    let WarpKind::Quad(q) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    let start = map.to_screen(q.corners[2]);
    let end = start + egui::Vec2::new(-40.0, -30.0);
    drag(&mut h, start, end);
    let WarpKind::Quad(moved) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    let want = map.to_norm(end);
    assert!(
        moved.corners[2].distance(want) < 0.01,
        "{:?} vs {want:?}",
        moved.corners[2]
    );
    assert_eq!(
        h.state().editor.history.undo_len(),
        1,
        "one drag is one undo step"
    );

    // Click a handle to make it active, then nudge with the keyboard (plain, Shift, Alt).
    let pos = map.to_screen(moved.corners[2]);
    h.hover_at(pos);
    h.drag_at(pos);
    h.drop_at(pos);
    settle(&mut h);
    assert!(h.state().canvas.readout.is_some());
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    let WarpKind::Quad(n1) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    assert!(n1.corners[2].x > moved.corners[2].x);
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    settle(&mut h);
    let WarpKind::Quad(n2) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    assert!((n2.corners[2].x - n1.corners[2].x) > 5.0 * (n1.corners[2].x - moved.corners[2].x));
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    settle(&mut h);
    let WarpKind::Quad(n3) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    assert!(
        n3.corners[2].y > n2.corners[2].y
            && (n3.corners[2].y - n2.corners[2].y) < (n1.corners[2].x - moved.corners[2].x)
    );

    // Shift-drag on empty canvas moves everything.
    let mid = map.to_screen(Vec2::new(0.5, 0.5));
    h.event_modifiers(egui::Event::PointerMoved(mid), Modifiers::SHIFT);
    h.event_modifiers(
        egui::Event::PointerButton {
            pos: mid,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::SHIFT,
        },
        Modifiers::SHIFT,
    );
    settle(&mut h);
    h.event_modifiers(
        egui::Event::PointerMoved(mid + egui::Vec2::new(20.0, 0.0)),
        Modifiers::SHIFT,
    );
    settle(&mut h);
    h.event_modifiers(
        egui::Event::PointerButton {
            pos: mid + egui::Vec2::new(20.0, 0.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::SHIFT,
        },
        Modifiers::SHIFT,
    );
    settle(&mut h);
    let WarpKind::Quad(shifted) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    assert!(shifted.corners[0].x > n3.corners[0].x);

    // Masks get handles too (projected through the surface warp from UV to output space).
    h.state_mut().editor.add_mask("wall-left");
    settle(&mut h);
    let warp = surface_warp(&h, "wall-left");
    let m = h.state().editor.project.surface("wall-left").unwrap().masks[0].clone();
    let p0 = map.to_screen(warp.uv_to_output(m.points[0]));
    drag(&mut h, p0, p0 + egui::Vec2::new(15.0, 15.0));
    assert!(
        h.state().editor.project.surface("wall-left").unwrap().masks[0].points[0].x > m.points[0].x
    );

    // Bezier handles draw and drag as well.
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    h.state_mut().editor.set_warp(
        "wall-left",
        WarpKind::Bezier(lumap_core::warp::BezierMesh::flat(2, 2).unwrap()),
    );
    h.state_mut().editor.commit();
    settle(&mut h);
    let p = map.to_screen(Vec2::new(0.5, 0.5));
    drag(&mut h, p, p + egui::Vec2::new(5.0, 5.0));
    let WarpKind::Bezier(b) = surface_warp(&h, "wall-left") else {
        panic!()
    };
    assert!(b
        .control_points
        .iter()
        .any(|c| (c.x - 0.5).abs() > 1e-6 && (c.x - 0.5).abs() < 0.1));
}

#[test]
fn snapping_locking_and_click_to_select_on_the_canvas() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "wall-right");
    let rect = h.state().canvas.last_rect.unwrap();
    let map = Mapping { rect };
    // Snap is on: dragging a corner close to the output edge lands exactly on it.
    h.state_mut().canvas.handles.snap = true;
    h.state_mut().editor.set_warp(
        "wall-right",
        WarpKind::Quad(lumap_core::warp::Quad {
            corners: [
                Vec2::new(0.1, 0.1),
                Vec2::new(0.9, 0.1),
                Vec2::new(0.9, 0.9),
                Vec2::new(0.1, 0.9),
            ],
        }),
    );
    h.state_mut().editor.commit();
    settle(&mut h);
    let start = map.to_screen(Vec2::new(0.1, 0.1));
    let target = map.to_screen(Vec2::new(0.005, 0.1));
    drag(&mut h, start, target);
    let WarpKind::Quad(q) = surface_warp(&h, "wall-right") else {
        panic!()
    };
    assert_eq!(q.corners[0].x, 0.0, "snapped to the left edge");

    // A locked surface ignores drags, and clicks go to the others.
    h.state_mut().editor.set_locked("wall-right", true);
    settle(&mut h);
    let before = surface_warp(&h, "wall-right");
    let c = map.to_screen(Vec2::new(0.9, 0.1));
    drag(&mut h, c, c + egui::Vec2::new(-30.0, 30.0));
    assert_eq!(surface_warp(&h, "wall-right"), before);
    // Click on the logo (drawn above wall-right) selects it.
    let logo_centre = map.to_screen(surface_warp(&h, "logo").centre());
    h.hover_at(logo_centre);
    h.drag_at(logo_centre);
    h.drop_at(logo_centre);
    settle(&mut h);
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "logo".into(),
            mask: None
        }
    );
    // Grid toggles draw without breaking anything; zoom changes the rect.
    h.key_press(Key::G);
    settle(&mut h);
    assert!(h.state().canvas.show_grid);
    h.hover_at(rect.center());
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::Vec2::new(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(&mut h);
    assert!(h.state().canvas.zoom > 1.0, "{}", h.state().canvas.zoom);
    assert!(h.state().canvas.last_rect.unwrap().width() > rect.width());
    h.key_press(Key::Num0);
    settle(&mut h);
    assert_eq!(h.state().canvas.zoom, 1.0);
    h.key_press(Key::S);
    settle(&mut h);
    assert!(!h.state().canvas.handles.snap);
}

/// The top-left corner of `id`, in pixels of its projector.
fn corner_px(h: &Harness<'static, LumapApp>, id: &str) -> (f64, f64) {
    let project = &h.state().editor.project;
    let s = project.surface(id).unwrap();
    let o = project.output(&s.output).unwrap();
    let p = s.warp.points()[0];
    (p.x * f64::from(o.width), p.y * f64::from(o.height))
}

fn click_middle_of(h: &mut Harness<'static, LumapApp>, id: &str) {
    let rect = h.state().canvas.last_rect.unwrap();
    let at = Mapping { rect }.to_screen(surface_warp(h, id).centre());
    super::map_tests::click_canvas_with_modifiers(h, at, Modifiers::NONE);
    settle(h);
}

#[test]
fn the_arrow_keys_move_the_surface_that_was_clicked() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "left");
    click_middle_of(&mut h, "wall-left");
    assert_eq!(h.state().editor.selected_surfaces(), ["wall-left"]);
    assert_eq!(h.state().canvas.handles.active, None, "no corner is chosen");
    assert_eq!(
        h.state().editor.status,
        crate::editor::handles::ARROWS_MOVE,
        "the first click says what the arrows do"
    );

    let shape = surface_warp(&h, "wall-left");
    let start = corner_px(&h, "wall-left");
    let steps = h.state().editor.history.undo_len();
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    let one = corner_px(&h, "wall-left");
    assert!((one.0 - start.0 - 1.0).abs() < 1e-6, "{start:?} {one:?}");
    assert!((one.1 - start.1).abs() < 1e-6);
    // Every corner went along.
    let moved = surface_warp(&h, "wall-left");
    let by = moved.points()[0] - shape.points()[0];
    for (a, b) in shape.points().iter().zip(moved.points()) {
        assert!((b - *a).distance(by) < 1e-9);
    }
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowDown);
    settle(&mut h);
    let ten = corner_px(&h, "wall-left");
    assert!((ten.1 - one.1 - 10.0).abs() < 1e-6);
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    settle(&mut h);
    let fine = corner_px(&h, "wall-left");
    assert!((ten.0 - fine.0 - 0.1).abs() < 1e-6);
    assert!(h.state().editor.history.undo_len() > steps);

    // The menu says what Undo takes back.
    click(&mut h, "Menu");
    assert!(h.query_by_label("Undo: move wall-left").is_some());
}

#[test]
fn after_a_corner_of_one_surface_the_arrows_move_all_of_the_next() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "wall-right");
    h.state_mut().canvas.handles.active = Some(crate::editor::handles::Handle::Warp(0));
    settle(&mut h);
    click(&mut h, "logo");
    let before = surface_warp(&h, "logo");
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    let after = surface_warp(&h, "logo");
    for (a, b) in before.points().iter().zip(after.points()) {
        assert!(b.x > a.x, "every corner moved");
    }
}

#[test]
fn new_and_duplicated_surfaces_do_not_hide_the_old_ones() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "left");
    click(&mut h, "+ surface");
    click(&mut h, "+ surface");
    let (first, second) = (corner_px(&h, "surface"), corner_px(&h, "surface-2"));
    assert!((second.0 - first.0 - 24.0).abs() < 1e-6);
    assert!((second.1 - first.1 - 24.0).abs() < 1e-6);
    assert_eq!(h.state().editor.selected_surfaces(), ["surface-2"]);
    assert_eq!(
        h.state().editor.status,
        "Added surface-2. Ctrl+Z takes it back."
    );

    click(&mut h, "wall-left");
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    settle(&mut h);
    let (old, copy) = (corner_px(&h, "wall-left"), corner_px(&h, "wall-left-copy"));
    assert!((copy.0 - old.0 - 24.0).abs() < 1e-6 && (copy.1 - old.1 - 24.0).abs() < 1e-6);
    assert_eq!(h.state().editor.selected_surfaces(), ["wall-left-copy"]);
}

#[test]
fn the_zoom_buttons_and_keys_zoom_and_the_picture_stays_in_view() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "Zoom in");
    let near = h.state().canvas.zoom;
    assert!(near > 1.0);
    h.key_press(Key::Plus);
    settle(&mut h);
    assert!(h.state().canvas.zoom > near);
    h.key_press(Key::Minus);
    settle(&mut h);
    assert!((h.state().canvas.zoom - near).abs() < 1e-3);
    click(&mut h, "Fit");
    assert_eq!(h.state().canvas.zoom, 1.0);
    click(&mut h, "Zoom out");
    assert!(h.state().canvas.zoom < 1.0);

    h.state_mut().canvas.pan = egui::Vec2::new(-90_000.0, 90_000.0);
    settle(&mut h);
    let (seen, base) = (
        h.state().canvas.last_rect.unwrap(),
        h.state().canvas.base_rect.unwrap(),
    );
    assert!(seen.expand(40.0).intersects(base), "{seen:?} {base:?}");
}
