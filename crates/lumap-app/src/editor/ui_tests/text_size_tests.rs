//! The text of lumap's own windows can be made larger, and the editor still fits.

use super::*;
use crate::editor::panels::shell::Workspace;
use crate::settings::{Settings, TextSize};

#[test]
fn the_text_size_is_chosen_in_the_settings_and_kept() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    let before = h.ctx.zoom_factor();
    click(&mut h, "Text size");
    click(&mut h, "Larger");
    assert_eq!(h.state().settings.text_size, TextSize::Larger);
    assert_eq!(Settings::load().text_size, TextSize::Larger);
    assert!((h.ctx.zoom_factor() - TextSize::Larger.zoom()).abs() < 1e-6);

    click(&mut h, "Text size");
    click(&mut h, "Normal");
    assert!((h.ctx.zoom_factor() - before).abs() < 1e-6);
    assert_eq!(Settings::load().text_size, TextSize::Normal);
}

#[test]
fn the_editor_fits_its_first_window_at_every_text_size() {
    let _settings = settings_guard();
    for size in TextSize::ALL {
        // A window of 1280x760 has this much room in points once the text is larger.
        let room = egui::vec2(1280.0, 760.0) / size.zoom();
        let mut h = Harness::builder().with_size(room).build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
        crate::theme::apply(&h.ctx);
        for ws in Workspace::ALL {
            h.state_mut().panels.workspace = ws;
            h.run_steps(3);
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, room);
            for name in Workspace::ALL
                .map(Workspace::label)
                .iter()
                .chain(&["Go live"])
            {
                let seen = h
                    .query_all_by_label(name)
                    .any(|node| window.contains_rect(node.rect()));
                assert!(seen, "{name} is cut off in {ws:?} at {size:?}");
            }
        }
    }
}

#[test]
fn spacing_and_motion_are_saved_without_changing_zoom_or_mode() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    let zoom = h.ctx.zoom_factor();
    let mode = h.state().settings.ui_mode;
    click(&mut h, "Comfortable");
    click(&mut h, "Reduce motion");
    settle(&mut h);
    let saved = Settings::load();
    assert!(saved.comfortable && saved.reduce_motion);
    assert_eq!(saved.ui_mode, mode);
    assert!((h.ctx.zoom_factor() - zoom).abs() < 0.001);
    assert!(h.ctx.global_style().animation_time < f32::EPSILON);
    assert!(h.ctx.global_style().spacing.interact_size.y > 29.0);
    click(&mut h, "Compact");
    assert!(!Settings::load().comfortable);
}

#[test]
fn focus_canvas_keeps_the_safety_controls_and_restores_the_library() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.workspace = Workspace::Design;
    settle(&mut h);
    click(&mut h, "Library");
    click(&mut h, "Layout");
    click(&mut h, "Focus canvas");
    settle(&mut h);
    assert!(h.query_by_label("Search library").is_none());
    assert!(h.query_by_label("Blackout").is_some());
    click(&mut h, "Show panels");
    settle(&mut h);
    assert!(h.query_by_label("Search library").is_some());
}
