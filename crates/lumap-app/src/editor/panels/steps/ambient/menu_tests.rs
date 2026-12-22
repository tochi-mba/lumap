use super::*;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::demo_project;

#[test]
fn kittest_tabs_custom_accent_and_reset_defaults() {
    let mut editor = Editor::new(demo_project(), None);
    {
        let ed = &mut editor;
        let mut themed = false;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(460.0, 760.0))
            .build_ui(move |ui| {
                if !themed {
                    theme::apply(ui.ctx());
                    themed = true;
                }
                egui::ScrollArea::vertical().show(ui, |ui| section(ui, ed));
            });
        h.run();
        assert!(h.query_by_label("Look & Feel").is_none());
        h.get_by_label("Wall controls & menus").click();
        h.run();
        assert!(h.query_by_label("Look & Feel").is_some());
        assert!(h.query_by_label("Custom accent colour").is_none());

        h.get_by_label("Menu skin").click();
        h.run();
        h.get_by_label("Custom accent").click();
        h.run();
        assert!(h.query_by_label("Custom accent colour").is_some());

        h.get_by_label("Hand").click();
        h.run();
        assert!(h.query_by_label("Dwell hold time").is_some());

        h.get_by_label("Gyro Pointer").click();
        h.run();
        assert!(h.query_by_label("Gyro menu anchor").is_some());

        h.get_by_label("Controller").click();
        h.run();
        assert!(h.query_by_label("Confirm on stick release").is_some());

        h.get_by_label("Reset defaults").click();
        h.run();
    }
    let cfg = editor.spatial_menu_config();
    assert!(cfg.enabled);
    assert_eq!(cfg.skin, SpatialMenuSkin::MinimalGlass);
}

/// The slider changed nothing and is gone. A show saved while it was there opens as before.
#[test]
fn a_show_that_kept_a_gyro_sensitivity_opens_and_its_slider_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.lumap.toml");
    let mut text = demo_project().to_toml().unwrap();
    text.push_str("\n[spatial_menu]\nenabled = true\ngyro_sensitivity = 1.5\n");
    std::fs::write(&path, text).unwrap();
    let (_, put_right) = lumap_core::project::Project::load_repaired(&path).unwrap();
    assert!(put_right.is_empty(), "{put_right:?}");

    let mut editor = Editor::open(&path).unwrap();
    assert!(editor.spatial_menu_config().enabled, "the menu was read");
    let mut themed = false;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(460.0, 760.0))
        .build_ui(move |ui| {
            if !themed {
                theme::apply(ui.ctx());
                themed = true;
            }
            egui::ScrollArea::vertical().show(ui, |ui| section(ui, &mut editor));
        });
    h.run();
    h.get_by_label("Gyro Pointer").click();
    h.run();
    assert!(h.query_by_label("Gyro menu anchor").is_some());
    assert_eq!(h.query_all_by_label("Gyro sensitivity").count(), 0);
}

#[test]
fn kittest_wall_buttons_crud_add_test_and_remove() {
    let mut editor = Editor::new(demo_project(), None);
    editor.set_spatial_menu_enabled(true);
    {
        let ed = &mut editor;
        let mut themed = false;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(460.0, 760.0))
            .build_ui(move |ui| {
                if !themed {
                    theme::apply(ui.ctx());
                    themed = true;
                }
                egui::ScrollArea::vertical().show(ui, |ui| section(ui, ed));
            });
        h.run();
        h.get_by_label("Wall Buttons").click();
        h.run();
        h.get_by_label("+ Add wall button").click();
        h.run();
        assert!(h.query_by_label("Test bedside-control").is_some());
        h.get_by_label("Test bedside-control").click();
        h.run();
        h.get_by_label("Remove bedside-control").click();
        h.run();
    }
    assert!(editor.wall_buttons_config().buttons.is_empty());
    assert!(editor.undo());
    assert_eq!(editor.wall_buttons_config().buttons.len(), 1);
}

#[test]
fn the_missing_surface_is_refused_in_a_live_show_and_the_button_says_why() {
    use crate::editor::panels::missing::{take, Press, Step, IN_SHOW};
    use egui_kittest::kittest::NodeT;
    const ADD: &str = "Add a surface, to use wall controls";
    for live in [false, true] {
        let mut project = demo_project();
        project.surfaces.clear();
        let mut editor = Editor::new(project, None);
        editor.show_mode = live;
        let mut themed = false;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(460.0, 300.0))
            .build_ui(move |ui| {
                if !themed {
                    theme::apply(ui.ctx());
                    themed = true;
                }
                section(ui, &mut editor);
            });
        h.run();
        let add = h.get_by_label(ADD);
        assert_eq!(add.accesskit_node().is_disabled(), live);
        let says = add.accesskit_node().description().unwrap_or_default();
        assert_eq!(says.contains(IN_SHOW), live, "{says}");
        add.click();
        h.run();
        let asked = Press::Do {
            step: Step::AddSurface,
            wants: Vec::new(),
        };
        assert_eq!(take(&h.ctx), (!live).then_some(asked));
    }
}
