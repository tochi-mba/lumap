//! Layout containment, Step 4 sub-tab navigation, and `← Back to Show` breadcrumb tests.

use super::*;
use egui_kittest::kittest::Queryable;

#[test]
fn step_tabs_and_step4_subtabs_fit_1280x720_without_overflow() {
    let _settings = settings_guard();
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1280.0, 720.0))
        .build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    h.run_steps(3);

    for tab in ["1 Setup", "2 Map", "3 Content", "4 Show"] {
        step(&mut h, tab);
        let r = h.get_by_label(tab).rect();
        assert!(r.max.x <= 1280.5 && r.max.y <= 720.5, "{tab} out of bounds");
    }

    for subtab in ["Show", "Room", "Interactive", "Control"] {
        click(&mut h, subtab);
        let r = h.get_by_label(subtab).rect();
        assert!(
            r.min.x >= 0.0 && r.max.x <= 1280.5 && r.max.y <= 720.5,
            "Step 4 sub-tab {subtab} overflowed 1280x720"
        );
    }

    // Selecting a surface in Step 4 reveals the `← Back to Show` breadcrumb.
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    assert!(h.query_by_label("← Back to Show").is_some());
    click(&mut h, "← Back to Show");
    assert_eq!(h.state().editor.selection, Selection::None);
}
