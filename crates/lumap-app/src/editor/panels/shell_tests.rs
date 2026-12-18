use super::*;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::Harness;
use lumap_core::project::demo_project;

struct ShellRig {
    editor: Editor,
    state: PanelState,
    settings: Settings,
    monitors: Vec<MonitorInfo>,
    copilot_open: bool,
}

fn rig() -> ShellRig {
    ShellRig {
        editor: Editor::new(demo_project(), None),
        state: PanelState::default(),
        settings: Settings::default(),
        monitors: vec![MonitorInfo {
            name: "DISPLAY1".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        }],
        copilot_open: false,
    }
}

fn top_harness(width: f32) -> Harness<'static, ShellRig> {
    Harness::builder()
        .with_size(egui::vec2(width, 420.0))
        .build_ui_state(
            |ui, r: &mut ShellRig| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                let readiness = r.editor.readiness();
                let mut actions = Actions::default();
                top_bar(
                    ui,
                    &mut r.editor,
                    &mut r.state,
                    &r.settings,
                    &readiness,
                    &r.monitors,
                    None,
                    &mut actions,
                );
                if actions.assistant_toggle {
                    r.copilot_open = !r.copilot_open;
                }
                if r.copilot_open {
                    egui::Area::new(egui::Id::NULL.with("lumap-copilot-drawer")).show(
                        ui.ctx(),
                        |ui| {
                            ui.label("Co-Pilot Drawer");
                        },
                    );
                }
            },
            rig(),
        )
}

#[test]
fn blackout_and_mode_switch_and_menu_undo_work_at_900_1280_1536() {
    for width in [890.0, 900.0, 1280.0, 1536.0] {
        let mut h = top_harness(width);
        h.run_steps(3);
        let bo_rect = h.get_by_label("Blackout").rect();
        assert!(bo_rect.max.x <= width + 0.5, "{width}: {bo_rect:?}");
        h.get_by_label("Blackout").click();
        h.run_steps(2);
        assert!(h.state().editor.project.blackout);
        assert!(h.get_by_label(END_BLACKOUT).rect().intersects(bo_rect));
        h.get_by_label(END_BLACKOUT).click();
        h.run_steps(2);
        assert!(!h.state().editor.project.blackout);
        // External OSC / phone blackout updates the button at once.
        h.state_mut().editor.project.blackout = true;
        h.run_steps(2);
        assert!(h.query_by_label("Blackout").is_none());
        assert!(h.query_by_label(END_BLACKOUT).is_some());
        if width < 900.0 {
            h.get_by_label("Show more tools").click();
            h.run_steps(2);
            assert_eq!(h.state().state.ui_mode, UiMode::Studio);
            h.get_by_label("Show fewer tools").click();
            h.run_steps(2);
            assert_eq!(h.state().state.ui_mode, UiMode::Starter);
        } else {
            h.get_by_label("Studio").click();
            h.run_steps(2);
            assert_eq!(h.state().state.ui_mode, UiMode::Studio);
            h.get_by_label("Starter").click();
            h.run_steps(2);
            assert_eq!(h.state().state.ui_mode, UiMode::Starter);
            if width >= 1040.0 {
                let before = h.get_by_label("Co-Pilot").accesskit_node().toggled();
                assert_eq!(before, Some(egui::accesskit::Toggled::False));
                h.get_by_label("Co-Pilot").click();
                h.run_steps(3);
                assert_eq!(
                    h.get_by_label("Co-Pilot").accesskit_node().toggled(),
                    Some(egui::accesskit::Toggled::True)
                );
            }
        }
        h.get_by_label("Menu").click();
        h.run_steps(2);
        assert!(h.query_all_by_label("Undo").next().is_some());
        assert!(h.query_all_by_label("Redo").next().is_some());
    }
}
