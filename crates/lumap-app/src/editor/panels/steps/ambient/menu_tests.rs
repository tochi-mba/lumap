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
