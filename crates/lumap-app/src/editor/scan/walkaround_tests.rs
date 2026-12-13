use crate::editor::Editor;
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::demo_project;

#[test]
fn walkaround_ui_captures_spots_marks_seat_and_flies_to_seat() {
    let app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut crate::editor::LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);

    let click_label = |h: &mut Harness<'static, crate::editor::LumapApp>, label: &str| {
        let node = h.get_by_label(label);
        node.scroll_to_me();
        h.run_steps(4);
        h.get_by_label(label).click();
        h.run_steps(4);
    };

    click_label(&mut h, "Rig");
    click_label(&mut h, "Walkaround mode");
    assert!(
        h.state().panels.walkaround.enabled,
        "Walkaround mode checkbox should enable WalkaroundState"
    );
    click_label(&mut h, "Capture walkaround spot");
    assert_eq!(h.state().panels.walkaround.spots.len(), 1);

    click_label(&mut h, "I watch from here");
    assert!(h.state().panels.walkaround.spots[0].is_seat);
    assert_eq!(
        h.state()
            .editor
            .project
            .viewpoints
            .first()
            .map(|v| v.id.as_str()),
        Some("spot-1"),
        "marking Walkaround seat should sync into Project::viewpoints"
    );

    click_label(&mut h, "Fly to seat");
    assert_eq!(
        h.state().panels.walkaround.preview.active_seat.as_deref(),
        Some("spot-1")
    );
}
