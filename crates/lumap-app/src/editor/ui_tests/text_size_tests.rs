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
