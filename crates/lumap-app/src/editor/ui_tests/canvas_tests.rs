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

    // A locked surface ignores drags but still gets selected by clicking inside it.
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
