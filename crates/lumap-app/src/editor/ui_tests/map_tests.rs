//! Step 2, Map, through the real UI: layers, projector tabs, the toolbar, and the action bar
//! beside the selected surface.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::demo_project;
use lumap_core::warp::WarpKind;

fn on_map() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h
}

fn z(h: &Harness<'static, LumapApp>, id: &str) -> i32 {
    h.state().editor.project.surface(id).unwrap().z
}

#[test]
fn layers_list_one_projector_top_first_and_tabs_switch_it() {
    let mut h = on_map();
    assert!(h.query_by_label("Layers").is_some());
    assert!(h.query_by_label("On left, top first").is_some());
    assert!(h.query_by_label("wall-left").is_some());
    assert!(
        h.query_by_label("logo").is_none(),
        "logo is on the other projector"
    );
    click(&mut h, "right");
    assert!(h.query_by_label("On right, top first").is_some());
    assert!(h.query_by_label("logo").is_some());
    // Hide and show from the eye.
    h.get_by_label("Show logo").click();
    settle(&mut h);
    let hidden = h
        .state()
        .editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.output == "right" && !s.visible)
        .count();
    assert_eq!(hidden, 1);
    // Add a surface from the toolbar's "+ Add" menu and from the layers header.
    let before = h.state().editor.project.surfaces.len();
    menu(&mut h, "Add to canvas", "Add surface");
    click(&mut h, "+ surface");
    assert_eq!(h.state().editor.project.surfaces.len(), before + 2);
}

#[test]
fn dragging_a_layer_by_its_dots_reorders_it() {
    let mut h = on_map();
    click(&mut h, "right");
    let (logo, wall) = (z(&h, "logo"), z(&h, "wall-right"));
    assert!(logo > wall, "the logo starts on top");
    // Drag the bottom layer's grip onto the top layer's row.
    let wall_row = h.get_by_label("wall-right").rect();
    let logo_row = h.get_by_label("logo").rect();
    let grip = egui::pos2(wall_row.left() - 10.0, wall_row.center().y);
    drag(
        &mut h,
        grip,
        egui::pos2(logo_row.center().x, logo_row.top() + 3.0),
    );
    assert!(
        z(&h, "wall-right") > z(&h, "logo"),
        "wall-right is now on top"
    );
}

#[test]
fn the_action_bar_locks_duplicates_flips_rotates_fits_curves_and_deletes() {
    let mut h = on_map();
    click(&mut h, "wall-left");
    click(&mut h, "Lock");
    assert!(h.state().editor.is_locked("wall-left"));
    assert_eq!(
        h.query_all_by_label("Locked").count(),
        2,
        "the layer and the card say so"
    );
    click(&mut h, "Unlock");
    assert!(!h.state().editor.is_locked("wall-left"));
    let warp = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .warp
        .clone();
    menu(&mut h, "More surface actions", "Flip");
    assert_ne!(
        h.state().editor.project.surface("wall-left").unwrap().warp,
        warp
    );
    menu(&mut h, "More surface actions", "Rotate");
    menu(&mut h, "More surface actions", "Fill the whole picture");
    assert_eq!(
        h.state().editor.project.surface("wall-left").unwrap().warp,
        WarpKind::default(),
        "fit covers the projector"
    );
    click(&mut h, "Transform");
    click(&mut h, "Bend it");
    assert!(matches!(
        h.state().editor.project.surface("wall-left").unwrap().warp,
        WarpKind::Bezier(_)
    ));
    click(&mut h, "Back to four corners");
    assert!(matches!(
        h.state().editor.project.surface("wall-left").unwrap().warp,
        WarpKind::Quad(_)
    ));
    menu(&mut h, "Add to canvas", "Add cut-out");
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .masks
            .len(),
        1
    );
    click(&mut h, "wall-left");
    click(&mut h, "Duplicate");
    assert!(h.state().editor.project.surface("wall-left-copy").is_some());
    click(&mut h, "Delete wall-left-copy");
    assert!(h.state().editor.project.surface("wall-left-copy").is_none());
}

#[test]
fn a_layers_right_click_menu_duplicates_locks_orders_resets_and_deletes() {
    let mut h = on_map();
    click(&mut h, "right");
    // The open menu is drawn last, over the action bar's own buttons.
    let menu = |h: &mut Harness<'static, LumapApp>, item: &str| {
        h.get_by_label("logo").click_secondary();
        settle(h);
        h.get_all_by_label(item).last().unwrap().click();
        settle(h);
    };
    menu(&mut h, "Duplicate  (Ctrl+D)");
    assert!(h.state().editor.project.surface("logo-copy").is_some());
    menu(&mut h, "Lock  (L)");
    assert!(h.state().editor.is_locked("logo"));
    menu(&mut h, "Unlock  (L)");
    assert!(!h.state().editor.is_locked("logo"));
    menu(&mut h, "Send to back");
    assert_eq!(
        h.state().editor.project.surfaces_for_output("right")[0].id,
        "logo"
    );
    menu(&mut h, "Bring to front");
    assert_eq!(
        h.state()
            .editor
            .project
            .surfaces_for_output("right")
            .last()
            .unwrap()
            .id,
        "logo"
    );
    menu(&mut h, "Fill the whole picture");
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().warp,
        WarpKind::default()
    );
    menu(&mut h, "Delete this surface");
    assert!(h.state().editor.project.surface("logo").is_none());
    // A new projector from Setup gets its own tab here.
    workspace(&mut h, "Rig");
    click(&mut h, "Add a projector");
    assert_eq!(h.state().editor.project.outputs.len(), 3);
    let new = h.state().editor.project.outputs[2].id.clone();
    design_surfaces(&mut h);
    assert!(h.query_by_label(&new).is_some());
}

#[test]
fn straight_screen_adds_a_squared_up_screen_once_the_projector_is_scanned() {
    use egui_kittest::kittest::NodeT;
    let mut h = on_map();
    // Before a scan the item is in the "+ Add" menu but greyed out: nothing to square up yet.
    click(&mut h, "Add to canvas");
    assert!(
        h.get_by_label("Straight screen")
            .accesskit_node()
            .is_disabled(),
        "nothing to square up before a scan"
    );
    click(&mut h, "Add to canvas");
    assert!(h.query_by_label("Straight screen").is_none());
    let left = h.state().editor.project.outputs[0].id.clone();
    let scan = crate::editor::wall::tests::leaning_scan(&left);
    // The show names the scan's folder, as it does after a real scan; a scan it does not name
    // is forgotten.
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);
    let before = h.state().editor.project.surfaces.len();
    for kind in ["Whole picture", "Clear wall only"] {
        // Picking a kind closes the menu; open it again for the next one.
        if h.query_by_label("Straight screen").is_none() {
            click(&mut h, "Add to canvas");
        }
        click(&mut h, "Straight screen");
        click(&mut h, kind);
        assert!(
            h.state().editor.status.contains("straight screen"),
            "{kind}: {}",
            h.state().editor.status
        );
    }
    let surfaces = &h.state().editor.project.surfaces;
    assert_eq!(surfaces.len(), before + 2);
    assert!(surfaces[before..]
        .iter()
        .all(|s| s.output == left && matches!(s.warp, WarpKind::Quad(_))));
}

#[test]
fn a_surface_out_of_the_projectors_focus_warns_against_text_and_thin_lines() {
    let mut h = on_map();
    let left = h.state().editor.project.outputs[0].id.clone();
    let mut scan = crate::editor::wall::tests::leaning_scan(&left);
    let (w, hh) = (scan.white.width, scan.white.height);
    // Soft everywhere: only stripes far wider than 8 px keep their contrast.
    scan.sharp = lumap_vision::Rgba::from_fn(w, hh, |_, _| [3, 8, 24, 56]);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    let id = {
        let editor = &mut h.state_mut().editor;
        let s = editor
            .project
            .surfaces
            .iter_mut()
            .find(|s| s.output == left)
            .unwrap();
        s.warp = WarpKind::Quad(lumap_core::warp::Quad {
            corners: [
                Vec2::new(0.3, 0.3),
                Vec2::new(0.7, 0.3),
                Vec2::new(0.7, 0.7),
                Vec2::new(0.3, 0.7),
            ],
        });
        let id = s.id.clone();
        editor.selection = Selection::Surface {
            id: id.clone(),
            mask: None,
        };
        id
    };
    settle(&mut h);
    let warning = format!("{id} is out of focus: no text or thin lines");
    assert!(h.query_by_label(&warning).is_some(), "the inspector warns");
    // The Content step's library warns too, for the surface a tile would go on.
    design_library(&mut h);
    assert!(h.query_all_by_label(&warning).count() >= 1);
}

#[test]
fn focus_map_and_preview_focus_switch_once_the_scan_measured_focus() {
    let mut h = on_map();
    click(&mut h, "Overlays");
    assert!(
        h.query_by_label("Focus map").is_none(),
        "nothing to show before a scan"
    );
    click(&mut h, "Overlays");
    let left = h.state().editor.project.outputs[0].id.clone();
    let mut scan = crate::editor::wall::tests::leaning_scan(&left);
    let (w, hh) = (scan.white.width, scan.white.height);
    // Soft everywhere the projector lights: only wide stripes keep their contrast.
    scan.sharp = lumap_vision::Rgba::from_fn(w, hh, |_, _| [3, 8, 24, 56]);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);
    let focus = |h: &Harness<'static, LumapApp>| {
        let f = &h.state().canvas.focus;
        (f.map, f.preview)
    };
    assert_eq!(
        focus(&h),
        (false, false),
        "Simulate room optics starts off to keep idle CPU low"
    );
    click(&mut h, "Overlays");
    click(&mut h, "Focus map");
    assert_eq!(focus(&h), (true, false));
    click(&mut h, "Overlays");
    click(&mut h, "Simulate room optics");
    assert_eq!(focus(&h), (true, true));
    // The pointer over the picture reads the blur there.
    let mid = h.state().canvas.last_rect.unwrap().center();
    h.event(egui::Event::PointerMoved(mid));
    settle(&mut h);
    let hover = h.state().canvas.focus.hover.clone().unwrap_or_default();
    assert!(hover.contains("px blur: soft: no fine text"), "{hover}");
    assert_eq!(
        h.state().canvas.focus.state()["preview"],
        serde_json::json!(true)
    );
    click(&mut h, "Overlays");
    click(&mut h, "Focus map");
    click(&mut h, "Overlays");
    click(&mut h, "Simulate room optics");
    assert_eq!(focus(&h), (false, false));
    assert_eq!(h.state().canvas.focus.hover, None);
}

#[test]
fn canvas_views_are_mutually_exclusive_and_projector_tab_returns_to_projector() {
    use crate::editor::canvas::CanvasView;
    let mut h = on_map();
    let left = h.state().editor.project.outputs[0].id.clone();
    let scan = crate::editor::wall::tests::leaning_scan(&left);
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);

    assert_eq!(h.state().canvas.view, CanvasView::Projector);
    h.get_by_role_and_label(Role::ComboBox, "View").click();
    settle(&mut h);
    click(&mut h, "Whole room");
    assert_eq!(h.state().canvas.view, CanvasView::WholeRoom);
    click(&mut h, "Stage view");
    assert_eq!(h.state().canvas.view, CanvasView::Stage);
    click(&mut h, &left);
    assert_eq!(h.state().canvas.view, CanvasView::Projector);
}

#[test]
fn overlays_menu_toggles_unreached_shadows_and_room_edges() {
    let mut h = on_map();
    let left = h.state().editor.project.outputs[0].id.clone();
    let mut scan = crate::editor::wall::tests::leaning_scan(&left);
    scan.unreached.unreached_fraction = 0.2;
    scan.features
        .push(lumap_vision::room_features::RoomFeature {
            normal: [0.0, -1.0],
            score: 0.9,
            ..lumap_vision::room_features::RoomFeature::from_outline(
                "ledge-1",
                lumap_vision::room_features::FeatureKind::Ledge,
                vec![
                    Vec2::new(0.1, 0.2),
                    Vec2::new(0.5, 0.2),
                    Vec2::new(0.5, 0.25),
                    Vec2::new(0.1, 0.25),
                ],
            )
        });
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);

    assert!(!h.state().canvas.show_unreached);
    assert!(!h.state().canvas.show_features);
    click(&mut h, "Overlays");
    click(&mut h, "Unreached shadows");
    assert!(h.state().canvas.show_unreached);
    click(&mut h, "Overlays");
    click(&mut h, "Room edges");
    assert!(h.state().canvas.show_features);
}

#[test]
fn bezier_back_to_four_corners_preserves_outer_corners() {
    let mut h = on_map();
    let sid = "wall-left".to_string();
    let custom_quad = lumap_core::warp::Quad {
        corners: [
            Vec2::new(0.15, 0.12),
            Vec2::new(0.82, 0.18),
            Vec2::new(0.79, 0.88),
            Vec2::new(0.11, 0.84),
        ],
    };
    let mesh = WarpKind::Quad(custom_quad).to_bezier(2, 2).unwrap();
    h.state_mut().editor.set_warp(&sid, WarpKind::Bezier(mesh));
    h.state_mut().editor.commit();
    h.state_mut().editor.selection = Selection::Surface {
        id: sid.clone(),
        mask: None,
    };
    settle(&mut h);

    click(&mut h, "Transform");
    click(&mut h, "Back to four corners");
    assert_eq!(surface_warp(&h, &sid), WarpKind::Quad(custom_quad));
}

#[test]
fn full_row_downward_drag_sends_front_layer_to_bottom() {
    let mut h = on_map();
    click(&mut h, "right");
    assert!(z(&h, "logo") > z(&h, "wall-right"));

    let logo_row = h.get_by_label("logo").rect();
    let wall_row = h.get_by_label("wall-right").rect();
    drag(
        &mut h,
        logo_row.center(),
        egui::pos2(wall_row.center().x, wall_row.bottom() - 2.0),
    );
    assert_eq!(
        z(&h, "logo"),
        0,
        "front layer should drop cleanly to bottom z=0"
    );
    assert_eq!(z(&h, "wall-right"), 1);

    h.state_mut().editor.undo();
    settle(&mut h);
    assert!(z(&h, "logo") > z(&h, "wall-right"));
}

#[test]
fn long_surface_name_never_clips_eye_or_lock_controls() {
    let _settings = settings_guard();
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1280.0, 720.0))
        .build_ui_state(
            |ui, a: &mut LumapApp| a.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    design_surfaces(&mut h);

    let long_id = "ultra-long-architectural-proscenium-projection-surface-name-012345";
    h.state_mut().editor.rename("wall-left", long_id).unwrap();
    settle(&mut h);

    let eye = h.get_by_label(&format!("Show {long_id}")).rect();
    let lock = h.get_by_label(&format!("Lock {long_id}")).rect();
    assert!(
        lock.right() <= 300.0 && lock.width() >= 18.0 && eye.right() <= lock.left(),
        "pinned icons clipped or crowded by long name: eye={eye:?} lock={lock:?}"
    );

    h.get_by_label(&format!("Show {long_id}")).click();
    settle(&mut h);
    assert!(!h.state().editor.project.surface(long_id).unwrap().visible);

    h.get_by_label(&format!("Lock {long_id}")).click();
    settle(&mut h);
    assert!(h.state().editor.project.surface(long_id).unwrap().locked);
}

#[test]
fn group_hide_lock_and_reorder_each_commit_one_undo_step() {
    let mut h = on_map();
    click(&mut h, "right");
    h.state_mut().editor.add_surface("right").unwrap();
    let extra = h
        .state()
        .editor
        .project
        .surfaces_for_output("right")
        .last()
        .unwrap()
        .id
        .clone();
    settle(&mut h);

    h.state_mut().editor.select_surface("logo", false);
    h.state_mut().editor.select_surface(&extra, true);
    settle(&mut h);
    click(&mut h, "+ group");
    assert_eq!(h.state().editor.project.groups.len(), 1);
    let gname = h.state().editor.project.groups[0].name.clone();

    h.get_by_label(&format!("Show group {gname}")).click();
    settle(&mut h);
    assert!(!h.state().editor.project.surface("logo").unwrap().visible);
    assert!(!h.state().editor.project.surface(&extra).unwrap().visible);
    h.state_mut().editor.undo();
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo").unwrap().visible);
    assert!(h.state().editor.project.surface(&extra).unwrap().visible);

    h.get_by_label(&format!("Lock group {gname}")).click();
    settle(&mut h);
    assert!(h.state().editor.project.surface("logo").unwrap().locked);
    assert!(h.state().editor.project.surface(&extra).unwrap().locked);
    h.state_mut().editor.undo();
    settle(&mut h);
    assert!(!h.state().editor.project.surface("logo").unwrap().locked);
    assert!(!h.state().editor.project.surface(&extra).unwrap().locked);

    let gid = h.state().editor.project.groups[0].id.clone();
    assert!(h.state_mut().editor.send_group(&gid, false));
    settle(&mut h);
    assert_eq!(z(&h, "wall-right"), 2);
    h.state_mut().editor.undo();
    settle(&mut h);
    assert_eq!(z(&h, "wall-right"), 0);

    // Outliner is accessible from Perform as well.
    workspace(&mut h, "Perform");
    click(&mut h, "Layers");
    assert!(h.query_by_label("On right, top first").is_some());
    assert!(h.query_by_label(&format!("Show group {gname}")).is_some());
}

#[test]
fn z_order_ctrl_bracket_hotkeys_reorder_layers() {
    let mut h = on_map();
    click(&mut h, "right");
    h.state_mut().editor.add_surface("right").unwrap();
    let top = h
        .state()
        .editor
        .project
        .surfaces_for_output("right")
        .last()
        .unwrap()
        .id
        .clone();
    h.state_mut().editor.select_surface(&top, false);
    settle(&mut h);
    assert_eq!(z(&h, &top), 2);

    h.key_press_modifiers(Modifiers::COMMAND, Key::OpenBracket);
    settle(&mut h);
    assert_eq!(z(&h, &top), 1);

    h.key_press_modifiers(Modifiers::COMMAND, Key::CloseBracket);
    settle(&mut h);
    assert_eq!(z(&h, &top), 2);

    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::OpenBracket);
    settle(&mut h);
    assert_eq!(z(&h, &top), 0);

    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::CloseBracket);
    settle(&mut h);
    assert_eq!(z(&h, &top), 2);
}

pub(super) fn click_canvas_with_modifiers(
    h: &mut Harness<'static, LumapApp>,
    pos: egui::Pos2,
    mods: Modifiers,
) {
    h.event_modifiers(egui::Event::PointerMoved(pos), mods);
    h.event_modifiers(
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: mods,
        },
        mods,
    );
    h.event_modifiers(
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: mods,
        },
        mods,
    );
    settle(h);
}

#[test]
fn hidden_layers_do_not_intercept_clicks_or_drops() {
    let mut h = on_map();
    click(&mut h, "right");
    h.state_mut().editor.add_surface("right").unwrap();
    let top = h
        .state()
        .editor
        .project
        .surfaces_for_output("right")
        .last()
        .unwrap()
        .id
        .clone();
    // Hide the top surface covering the output.
    h.state_mut().editor.select_surface(&top, false);
    h.state_mut().editor.set_selected_visible(false);
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);

    let rect = h.state().canvas.last_rect.unwrap();
    click_canvas_with_modifiers(&mut h, rect.center(), Modifiers::NONE);
    let picked = h.state().editor.selected_surfaces().first().cloned();
    assert_ne!(
        picked.as_deref(),
        Some(top.as_str()),
        "hidden layer must not intercept canvas click"
    );
    assert!(
        picked.is_some(),
        "click should fall through to visible layer underneath"
    );
}

#[test]
fn alt_click_cycles_occluded_stacked_surfaces() {
    let mut h = on_map();
    click(&mut h, "right");
    h.state_mut().editor.add_surface("right").unwrap();
    let top = h
        .state()
        .editor
        .project
        .surfaces_for_output("right")
        .last()
        .unwrap()
        .id
        .clone();
    h.state_mut().editor.select_surface(&top, false);
    settle(&mut h);

    let rect = h.state().canvas.last_rect.unwrap();
    click_canvas_with_modifiers(&mut h, rect.center(), Modifiers::ALT);
    let after_first = h.state().editor.selected_surfaces().first().cloned();
    assert!(after_first.is_some());
    assert_ne!(after_first.as_deref(), Some(top.as_str()));
}

#[test]
fn marquee_multi_select_drags_and_nudges_symmetrically() {
    let mut h = on_map();
    h.state_mut().editor.set_warp(
        "wall-left",
        WarpKind::Quad(lumap_core::warp::Quad {
            corners: [
                Vec2::new(0.1, 0.2),
                Vec2::new(0.35, 0.2),
                Vec2::new(0.35, 0.5),
                Vec2::new(0.1, 0.5),
            ],
        }),
    );
    h.state_mut().editor.add_surface("left").unwrap();
    let second = h
        .state()
        .editor
        .project
        .surfaces_for_output("left")
        .last()
        .unwrap()
        .id
        .clone();
    h.state_mut().editor.set_warp(
        &second,
        WarpKind::Quad(lumap_core::warp::Quad {
            corners: [
                Vec2::new(0.6, 0.2),
                Vec2::new(0.85, 0.2),
                Vec2::new(0.85, 0.5),
                Vec2::new(0.6, 0.5),
            ],
        }),
    );
    h.state_mut().editor.selection = Selection::None;
    h.state_mut().editor.extra_selected.clear();
    settle(&mut h);

    let rect = h.state().canvas.last_rect.unwrap();
    drag(
        &mut h,
        rect.min + egui::Vec2::new(4.0, 4.0),
        rect.max - egui::Vec2::new(4.0, 4.0),
    );
    assert_eq!(h.state().editor.selected_surfaces().len(), 2);

    let x1_before = surface_warp(&h, "wall-left").points()[0].x;
    let x2_before = surface_warp(&h, &second).points()[0].x;
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    let dx1 = surface_warp(&h, "wall-left").points()[0].x - x1_before;
    let dx2 = surface_warp(&h, &second).points()[0].x - x2_before;
    assert!(
        dx1 > 0.0,
        "multi-select ArrowRight should translate surfaces"
    );
    assert!((dx1 - dx2).abs() < 1e-6, "translation should be symmetric");
}

#[test]
fn surface_to_surface_snap_locks_corners_with_guides() {
    let mut h = on_map();
    h.state_mut().editor.set_warp(
        "wall-left",
        WarpKind::Quad(lumap_core::warp::Quad {
            corners: [
                Vec2::new(0.5, 0.2),
                Vec2::new(0.9, 0.2),
                Vec2::new(0.9, 0.8),
                Vec2::new(0.5, 0.8),
            ],
        }),
    );
    h.state_mut().editor.add_surface("left").unwrap();
    let s2 = h
        .state()
        .editor
        .project
        .surfaces_for_output("left")
        .last()
        .unwrap()
        .id
        .clone();
    h.state_mut().editor.set_warp(
        &s2,
        WarpKind::Quad(lumap_core::warp::Quad {
            corners: [
                Vec2::new(0.1, 0.2),
                Vec2::new(0.4, 0.2),
                Vec2::new(0.4, 0.8),
                Vec2::new(0.1, 0.8),
            ],
        }),
    );
    h.state_mut().editor.select_surface(&s2, false);
    h.state_mut().canvas.handles.snap = true;
    h.state_mut().canvas.show_grid = false;
    settle(&mut h);

    let rect = h.state().canvas.last_rect.unwrap();
    let map = Mapping { rect };
    let start = map.to_screen(Vec2::new(0.4, 0.2));
    let near_sibling = map.to_screen(Vec2::new(0.502, 0.202));
    drag(&mut h, start, near_sibling);
    let snapped = surface_warp(&h, &s2).points()[1];
    assert!(
        (snapped.x - 0.5).abs() < 1e-5,
        "corner should snap to sibling corner x=0.5, got {}",
        snapped.x
    );
}

#[test]
fn crop_preview_drags_all_four_corners_and_mask_edge_insert_delete() {
    let mut h = on_map();
    click(&mut h, "right");
    h.state_mut().editor.select_surface("logo", false);
    settle(&mut h);

    // Drag top-right corner of the Crop preview box inward.
    click(&mut h, "Transform");
    click(&mut h, "Crop");
    h.get_by_label("Crop preview").scroll_to_me();
    settle(&mut h);
    let crop_rect = h.get_by_label("Crop preview").rect();
    drag(&mut h, crop_rect.right_top(), crop_rect.center());
    let crop = h.state().editor.project.surface("logo").unwrap().crop;
    assert!(
        crop.y > 0.05 && crop.w < 0.95,
        "top-right crop drag failed: {crop:?}"
    );

    // Drag bottom-left corner of the updated Crop preview box slightly inward too.
    let updated_bl = egui::pos2(crop_rect.left(), crop_rect.bottom());
    let inside = egui::pos2(
        crop_rect.left() + crop_rect.width() * 0.2,
        crop_rect.bottom() - crop_rect.height() * 0.2,
    );
    drag(&mut h, updated_bl, inside);
    let crop2 = h.state().editor.project.surface("logo").unwrap().crop;
    assert!(crop2.x > 0.05, "bottom-left crop drag failed: {crop2:?}");

    // Select mask on "logo", Shift+click edge midpoint to insert a vertex, then Delete removes it.
    let before_len = h.state().editor.project.surface("logo").unwrap().masks[0]
        .points
        .len();
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: Some(0),
    };
    settle(&mut h);
    let rect = h.state().canvas.last_rect.unwrap();
    let map = Mapping { rect };
    let (p0, p1) = {
        let s = h.state().editor.project.surface("logo").unwrap();
        let a = s.warp.uv_to_output(s.masks[0].points[0]);
        let b = s.warp.uv_to_output(s.masks[0].points[1]);
        (a, b)
    };
    let edge_mid = map.to_screen(Vec2::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5));
    click_canvas_with_modifiers(&mut h, edge_mid, Modifiers::SHIFT);
    let after_insert = h.state().editor.project.surface("logo").unwrap().masks[0]
        .points
        .len();
    assert_eq!(
        after_insert,
        before_len + 1,
        "Shift+click edge should insert mask vertex"
    );

    h.key_press(Key::Delete);
    settle(&mut h);
    let after_del = h.state().editor.project.surface("logo").unwrap().masks[0]
        .points
        .len();
    assert_eq!(
        after_del, before_len,
        "Delete should remove selected mask vertex"
    );
}

#[test]
fn a_group_is_renamed_from_its_right_click_menu() {
    use crate::editor::panels::steps::outliner::{GROUP_NAME, RENAME_GROUP};
    let mut h = on_map();
    click(&mut h, "right");
    let out = h
        .state()
        .editor
        .project
        .surface("logo")
        .unwrap()
        .output
        .clone();
    h.state_mut()
        .editor
        .create_group(&out, "Props", &["logo".to_string()])
        .unwrap();
    settle(&mut h);
    h.get_by_label("Props (1)").click_secondary();
    settle(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, GROUP_NAME);
    field.focus();
    field.type_text("Shelf");
    settle(&mut h);
    click(&mut h, RENAME_GROUP);
    assert_eq!(h.state().editor.project.groups[0].name, "Shelf");
    assert!(
        h.query_by_label(GROUP_NAME).is_none(),
        "renaming closes the menu"
    );
    assert!(h.query_by_label("Shelf (1)").is_some());
}
