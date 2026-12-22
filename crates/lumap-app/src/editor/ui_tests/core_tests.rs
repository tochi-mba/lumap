#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]
use super::*;

#[test]
fn closing_with_unsaved_work_never_discards_after_cancelled_save() {
    let _lock = settings_guard();
    let _config = config_dir();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.dirty = true;
    h.state_mut().request(Pending::Close);
    settle(&mut h);
    h.get_by_label("Unsaved changes");
    click(&mut h, "Save and quit");
    assert_eq!(h.state().editor.pending, Some(Pending::Close));
    assert!(h.state().editor.dirty);
    assert!(!h.state().close_confirmed);
    click(&mut h, "Cancel");
    assert_eq!(h.state().editor.pending, None);
    assert!(h.state().editor.dirty);
    assert!(!h.state().close_confirmed);
}

#[test]
fn saving_before_exit_must_succeed_before_app_closes() {
    let _lock = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("my-show.lumap.toml");
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.dirty = true;
    h.state_mut().request(Pending::Close);
    fake(&mut h, |d| d.save = Some(dir.path().to_path_buf()));
    settle(&mut h);
    click(&mut h, "Save and quit");
    assert_eq!(
        h.state().editor.pending,
        Some(Pending::Close),
        "failed save keeps prompt"
    );
    assert!(h.state().panels.error.is_some());
    assert!(!h.state().close_confirmed);

    fake(&mut h, |d| d.save = Some(target.clone()));
    click(&mut h, "Save and quit");
    assert!(target.is_file());
    assert!(!h.state().editor.dirty);
    assert!(h.state().close_confirmed);
}

#[test]
fn installing_with_unsaved_work_requires_confirmation() {
    let _lock = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.dirty = true;
    h.state_mut().request(Pending::InstallUpdate);
    settle(&mut h);
    h.get_by_label("Save and install");
    h.get_by_label("Install without saving");
    click(&mut h, "Cancel");
    assert_eq!(h.state().editor.pending, None);
    assert!(!h.state().updater.closing);
}

#[test]
fn starting_a_new_show_uses_a_blank_project() {
    let _lock = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    menu(&mut h, "Menu", "New show");
    assert!(h.state().editor.project.outputs.is_empty());
    assert!(h.state().editor.project.surfaces.is_empty());
}

#[test]
fn panels_render_and_selection_drives_the_inspector() {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert!(h.query_by_label("Add a projector").is_some());
    click(&mut h, "left");
    assert_eq!(h.state().editor.selection, Selection::Output("left".into()));
    assert!(h.query_by_label("Projector left").is_some());
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "logo");
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "logo".into(),
            mask: None
        }
    );
    assert!(h.query_by_label("Surface logo").is_some());
    assert!(h.state().canvas.last_rect.is_some());
    assert_eq!(h.state().canvas.output.as_deref(), Some("right"));
    // Shift-click extends the selection and the status bar says so.
    h.get_by_label("wall-right")
        .click_modifiers(Modifiers::SHIFT);
    settle(&mut h);
    assert_eq!(h.state().editor.selected_surfaces().len(), 2);
    assert!(h.query_by_label("2 surfaces selected").is_some());
    // With nothing selected, each step's inspector says where to start.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label("Select a surface").is_some());
    workspace(&mut h, "Perform");
    assert!(h.query_by_label("Control").is_some());
}

#[test]
fn delete_selected_is_in_the_live_colour_and_the_buttons_beside_it_are_not() {
    fn live(shape: &egui::Shape, within: egui::Rect) -> bool {
        match shape {
            egui::Shape::Rect(r) => {
                r.stroke.color == crate::theme::LIVE && within.expand(2.0).contains_rect(r.rect)
            }
            egui::Shape::Vec(all) => all.iter().any(|s| live(s, within)),
            _ => false,
        }
    }
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "logo");
    h.get_by_label("wall-right")
        .click_modifiers(Modifiers::SHIFT);
    settle(&mut h);
    let before = h.state().editor.project.surfaces.len();
    h.get_by_label("Delete selected").scroll_to_me();
    h.run_steps(26);
    let is_live = |name: &str| {
        let rect = h.get_by_label(name).rect();
        h.output().shapes.iter().any(|s| live(&s.shape, rect))
    };
    assert!(is_live("Delete selected"));
    assert!(!is_live("Duplicate all"));
    // The look is all that is new: one press still deletes both.
    click(&mut h, "Delete selected");
    assert_eq!(h.state().editor.project.surfaces.len(), before - 2);
}

#[test]
fn surface_inspector_names_what_the_room_calls_a_surface() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    // The logo is on the right projector.
    click(&mut h, "right");
    click(&mut h, "logo");
    let field = h.get_by_role_and_label(Role::TextInput, "Also called");
    field.focus();
    field.type_text("the shelf, the shelf , above the desk");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().nicknames,
        ["the shelf", "above the desk"]
    );
    assert_eq!(
        h.state().editor.history.undo_label(),
        Some("Nicknames of logo")
    );
}

#[test]
fn surface_inspector_buttons_edit_the_project() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    click(&mut h, "Masks & Pins");
    click(&mut h, "+ cut-out");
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
    click(&mut h, "Add point");
    assert_eq!(
        h.state().editor.project.surface("wall-left").unwrap().masks[0]
            .points
            .len(),
        5
    );
    click(&mut h, "Window");
    assert!(!h.state().editor.project.surface("wall-left").unwrap().masks[0].subtract);
    click(&mut h, "Delete cut-out");
    assert!(h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .masks
        .is_empty());

    click(&mut h, "Transform");
    let orig_warp = surface_warp(&h, "wall-left");
    click(&mut h, "Bend it");
    assert!(matches!(surface_warp(&h, "wall-left"), WarpKind::Bezier(_)));
    click(&mut h, "Flatten the curve");
    click(&mut h, "Back to four corners");
    assert_eq!(surface_warp(&h, "wall-left"), orig_warp);
    click(&mut h, "Visible");
    assert!(
        !h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .visible
    );
    click(&mut h, "Visible");

    h.get_by_value("Normal").click();
    settle(&mut h);
    click(&mut h, "Light (screen)");
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .blend_mode,
        lumap_core::project::BlendMode::Screen
    );
    click(&mut h, "Content");
    h.get_all_by_role_and_label(Role::ComboBox, "Source")
        .next()
        .unwrap()
        .click();
    settle(&mut h);
    h.get_all_by_label("bars").last().unwrap().click();
    settle(&mut h);
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("wall-left")
            .unwrap()
            .source,
        "bars"
    );
    click(&mut h, "Transform");

    // Lock, duplicate, order, align.
    click(&mut h, "Lock");
    assert!(h.state().editor.is_locked("wall-left"));
    click(&mut h, "Unlock");
    click(&mut h, "Duplicate");
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "wall-left-copy".into(),
            mask: None
        }
    );
    click(&mut h, "Move layer down");
    click(&mut h, "Move layer up");
    h.state_mut().editor.set_warp(
        "wall-left-copy",
        WarpKind::Quad(lumap_core::warp::Quad {
            corners: [
                Vec2::new(0.1, 0.2),
                Vec2::new(0.9, 0.1),
                Vec2::new(0.8, 0.9),
                Vec2::new(0.2, 0.8),
            ],
        }),
    );
    h.state_mut().editor.commit();
    settle(&mut h);
    let before = surface_warp(&h, "wall-left-copy");
    menu(&mut h, "Align", "Flip horizontal");
    assert_ne!(surface_warp(&h, "wall-left-copy"), before);
    for item in [
        "Flip vertical",
        "Rotate 90°",
        "Centre",
        "Match the content's shape",
    ] {
        menu(&mut h, "Align", item);
    }
    click(&mut h, "Fill the whole picture");
    assert_eq!(surface_warp(&h, "wall-left-copy"), WarpKind::default());

    click(&mut h, "Delete wall-left-copy");
    assert!(h.state().editor.project.surface("wall-left-copy").is_none());
    assert_eq!(h.state().editor.selection, Selection::None);
    click(&mut h, "Undo");
    assert!(h.state().editor.project.surface("wall-left-copy").is_some());
    click(&mut h, "Redo");
    assert!(h.state().editor.project.surface("wall-left-copy").is_none());
}

#[test]
fn the_show_name_keeps_what_is_typed_and_follows_undo() {
    let mut h = harness(Editor::new(demo_project(), None));
    let before = h.state().editor.project.name.clone();
    click(&mut h, "Menu");
    let field = h.get_by_role_and_label(Role::TextInput, "Show");
    field.focus();
    field.type_text(" at the pier");
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.name,
        before,
        "nothing changes while typing"
    );
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.name,
        format!("{before} at the pier")
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(h.state().editor.project.name, before);
    assert_eq!(
        h.get_by_role_and_label(Role::TextInput, "Show").value(),
        Some(before),
        "the field shows the name again after undo"
    );
}

#[test]
fn inline_rename_through_the_inspector() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "logo");
    let field = h.get_by_role_and_label(Role::TextInput, "Name");
    field.focus();
    field.type_text("-renamed");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(
        h.state().editor.project.surface("logo-renamed").is_some(),
        "{:?}",
        h.state()
            .editor
            .project
            .surfaces
            .iter()
            .map(|s| &s.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "logo-renamed".into(),
            mask: None
        }
    );
    // An invalid id is reported and nothing changes.
    let field = h.get_by_role_and_label(Role::TextInput, "Name");
    field.focus();
    field.type_text("?bad");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().panels.error.is_some());
    click(&mut h, "Dismiss");
    assert!(h.state().panels.error.is_none());
}

#[test]
fn output_inspector_places_and_opens_windows() {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    assert!(h.query_by_label("Projector left").is_some());
    assert!(
        h.get_all_by_label("Floating window").count() >= 2,
        "the card and the display picker both say where it is"
    );
    click(&mut h, "Turn this projector on");
    assert_eq!(h.state().editor.open_outputs, ["left"]);
    settle(&mut h);
    assert!(
        h.query_by_label("window open").is_some(),
        "the card shows the open window"
    );
    assert!(h.state().editor.window_positions.contains_key("left"));
    click(&mut h, "Precise");
    click(&mut h, "Use current window position");
    assert!(h
        .state()
        .editor
        .project
        .output("left")
        .unwrap()
        .placement
        .is_some());
    click(&mut h, "Display");
    // The open picker's option is the newest "Floating window" on screen.
    h.get_all_by_label("Floating window")
        .last()
        .unwrap()
        .click();
    settle(&mut h);
    assert!(h
        .state()
        .editor
        .project
        .output("left")
        .unwrap()
        .placement
        .is_none());
    click(&mut h, "Display");
    click(&mut h, "Display 2 · 1280×720");
    let o = h.state().editor.project.output("left").unwrap().clone();
    assert_eq!(
        o.placement.as_ref().map(|p| p.monitor.as_str()),
        Some("DISPLAY2")
    );
    assert_eq!(
        (o.width, o.height),
        (1280, 720),
        "it takes the display's size"
    );
    click(&mut h, "Flash the names");
    assert!(h.state().editor.identify_until.is_some());
    settle(&mut h);
    click(&mut h, "Turn this projector off");
    assert!(h.state().editor.open_outputs.is_empty());
    click(&mut h, "On in show mode");
    assert!(!h.state().editor.project.output("left").unwrap().enabled);
    assert!(h.query_by_label("off in show").is_some());
    h.get_all_by_value("Smooth").next().unwrap().click();
    settle(&mut h);
    click(&mut h, "Soft");
    assert_eq!(
        h.state()
            .editor
            .project
            .output("left")
            .unwrap()
            .blend
            .left
            .curve,
        lumap_core::blend::BlendCurve::Cosine
    );
    // Precise size: scrub the width like a user would.
    h.get_by_role_and_label(Role::SpinButton, "Width")
        .scroll_to_me();
    settle(&mut h);
    let width = h.get_by_role_and_label(Role::SpinButton, "Width").rect();
    drag(
        &mut h,
        width.center(),
        width.center() + egui::vec2(30.0, 0.0),
    );
    assert!(h.state().editor.project.output("left").unwrap().width > 1280);
    let n = h.state().editor.project.surfaces_for_output("left").len();
    let words = crate::editor::panels::steps::setup::delete_words(&h.state().editor, "left");
    assert!(n > 0 && words.contains(&n.to_string()), "{words}");
    click(&mut h, &words);
    assert!(h.state().editor.status.contains("Undo brings"));
    assert!(h.state().editor.project.output("left").is_none());
}
