//! Quiet one-line "A quick pair of eyes" suggestion on Rig's Camera card and once-per-show
//! low-projector advice, backed by [`lumap_core::quick_pair`].

use super::add_slot;
use crate::editor::camera::CameraHub;
use crate::editor::panels::PanelState;
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraKind, CameraRole, CameraSlot, SourceKind};
use lumap_core::quick_pair::{
    gain_summary, low_projector_advice, suggest_second_camera, QuickPairInput, QuickPairSuggestion,
    UnusedCamera,
};

fn dismissed_key(editor: &Editor) -> egui::Id {
    egui::Id::unique(("lumap-quick-pair-dismissed", &editor.path))
}

fn low_proj_dismissed_key(editor: &Editor) -> egui::Id {
    egui::Id::unique(("lumap-low-projector-got-it", &editor.path))
}

fn added_slot_key(editor: &Editor) -> egui::Id {
    egui::Id::unique(("lumap-quick-pair-added", &editor.path))
}

fn is_held_back(editor: &Editor) -> bool {
    let uses_hands = editor
        .project
        .sources
        .iter()
        .any(|s| matches!(s.kind, SourceKind::Camera { .. }))
        || !editor.project.camera.zones.is_empty();
    let has_blind_spot = editor
        .scans
        .ready()
        .iter()
        .any(|s| s.unreached.unreached_fraction > 0.05);
    let main_key = editor.project.camera.main_camera();
    let slow_main = editor
        .scans
        .timing(&main_key)
        .is_some_and(|t| t.as_ms() >= lumap_core::quick_pair::SLOW_DELAY_MS);
    uses_hands || has_blind_spot || slow_main
}

fn center_shadow_share(editor: &Editor) -> f64 {
    let mut worst = 0.0_f64;
    for scan in editor.scans.ready() {
        let m = &scan.unreached.mask;
        let (w, h) = (m.width as usize, m.height as usize);
        if w < 3 || h < 3 || !m.is_consistent() {
            continue;
        }
        let (x0, x1) = (w / 3, (w * 2) / 3);
        let (y0, y1) = (h / 3, (h * 2) / 3);
        let (mut total, mut dark) = (0_u64, 0_u64);
        for y in y0..y1 {
            for x in x0..x1 {
                total += 1;
                if m.data[y * w + x] > 0 {
                    dark += 1;
                }
            }
        }
        if total > 0 {
            worst = worst.max(dark as f64 / total as f64);
        }
    }
    worst
}

fn unused_cameras(editor: &Editor, main_key: &str, names: &[String]) -> Vec<UnusedCamera> {
    names
        .iter()
        .filter(|n| n.as_str() != main_key)
        .filter(|n| {
            !editor
                .project
                .camera
                .views
                .iter()
                .any(|v| matches!(&v.kind, CameraKind::Device { device } if device == *n))
        })
        .map(|name| UnusedCamera {
            name: name.clone(),
            delay_ms: editor
                .scans
                .timing(name)
                .map(lumap_session::scan::times::Timing::as_ms),
            allowed: editor.asked_camera(name).is_none(),
        })
        .collect()
}

/// Renders the quiet second-camera suggestion (or measured result / failure line) and the
/// once-per-show low-projector advice on the Rig Camera card.
pub(super) fn row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    names: &[String],
) {
    let main_key = editor.project.camera.main_camera();
    let main_delay_ms = editor
        .scans
        .timing(&main_key)
        .map(lumap_session::scan::times::Timing::as_ms);
    let main_coverage = editor.scans.ready().first().map(|s| s.coverage());

    if let Some((slot_id, before_ms)) = ui
        .ctx()
        .data(|d| d.get_temp::<(String, Option<u64>)>(added_slot_key(editor)))
    {
        if let Some(slot) = editor
            .project
            .camera
            .views
            .iter()
            .find(|v| v.id == slot_id)
            .cloned()
        {
            show_measured_result(ui, editor, &slot, before_ms, main_coverage);
        } else {
            ui.ctx()
                .data_mut(|d| d.remove::<(String, Option<u64>)>(added_slot_key(editor)));
        }
    }

    let dismissed = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(dismissed_key(editor)))
        .unwrap_or(false);
    let unused = unused_cameras(editor, &main_key, names);
    let suggestion = suggest_second_camera(&QuickPairInput {
        main_delay_ms,
        main_coverage,
        held_back: is_held_back(editor),
        unused_cameras: &unused,
        dismissed,
        is_live: editor.show_mode,
        is_scanning: editor.scan_pattern.is_some(),
    });
    render_suggestion(ui, editor, hub, state, suggestion, main_delay_ms);

    let proj_dismissed = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(low_proj_dismissed_key(editor)))
        .unwrap_or(false);
    if let Some(msg) = low_projector_advice(
        center_shadow_share(editor),
        proj_dismissed,
        editor.show_mode,
        editor.scan_pattern.is_some(),
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(msg).weak().small());
            if ui.small_button("Got it").clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(low_proj_dismissed_key(editor), true));
            }
        });
    }
}

fn render_suggestion(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    suggestion: QuickPairSuggestion,
    main_delay_ms: Option<u64>,
) {
    match suggestion {
        QuickPairSuggestion::None => {}
        QuickPairSuggestion::AllowOne { sentence } => {
            ui.label(RichText::new(sentence).weak().small());
        }
        QuickPairSuggestion::TrySecondCamera {
            name,
            sentence,
            hover,
            try_label,
            not_now_label,
        } => {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(sentence).small())
                    .on_hover_text(hover);
                let try_btn = ui.small_button("Try it");
                let try_a11y = try_label.clone();
                try_btn.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, try_a11y.clone())
                });
                if try_btn.clicked() {
                    try_second_camera(ui, editor, hub, state, &name, main_delay_ms);
                }
                let no_btn = ui.small_button("Not now");
                let no_a11y = not_now_label.clone();
                no_btn.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, no_a11y.clone())
                });
                if no_btn.clicked() {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(dismissed_key(editor), true));
                }
            });
        }
    }
}

fn try_second_camera(
    ui: &egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    name: &str,
    before_ms: Option<u64>,
) {
    let kind = CameraKind::Device {
        device: name.to_string(),
    };
    add_slot(editor, name, kind, CameraRole::SecondView);
    if let Some(slot) = editor.project.camera.views.last() {
        let key = slot.hub_key();
        ui.ctx()
            .data_mut(|d| d.insert_temp(added_slot_key(editor), (slot.id.clone(), before_ms)));
        super::super::camera_aim::begin_from_quick_pair(ui, editor, hub, state, &key);
    }
}

fn show_measured_result(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    slot: &CameraSlot,
    before_ms: Option<u64>,
    main_coverage: Option<f64>,
) {
    let after_ms = editor
        .scans
        .timing(&slot.hub_key())
        .map(lumap_session::scan::times::Timing::as_ms);
    if after_ms.is_none() && main_coverage.is_none() {
        return;
    }
    let (msg, helped) = gain_summary(before_ms, after_ms, main_coverage);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(msg).weak().small());
        if !helped
            && ui
                .small_button("Take it out again")
                .on_hover_text("Removes this camera. Undo brings it back.")
                .clicked()
        {
            super::remove(editor, slot);
            ui.ctx()
                .data_mut(|d| d.remove::<(String, Option<u64>)>(added_slot_key(editor)));
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::editor::camera::fakes::listed;
    use crate::editor::camera::CameraHub;
    use crate::editor::panels::shell::Workspace;
    use crate::editor::ui_tests::app;
    use crate::editor::Editor;
    use eframe::egui;
    use egui_kittest::kittest::Queryable;
    use lumap_core::project::{demo_project, Placement};
    use lumap_session::scan::times::How;
    use lumap_sources::live_input::camera::{FakeCamera, FakeRig};
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn quick_pair_suggests_once_opens_aiming_and_remembers_not_now() {
        let mut p = demo_project();
        p.camera.device = "Phone cam (qp test)".into();
        for o in &mut p.outputs {
            o.placement = Some(Placement {
                monitor: "HDMI-1".into(),
                x: 1920,
                y: 0,
            });
        }
        let mut ed = Editor::new(p, None);
        ed.open_outputs.push(ed.project.outputs[0].id.clone());
        ed.scans.note_lag(
            "Phone cam (qp test)",
            Duration::from_millis(1600),
            How::Scan,
        );
        let rig = Arc::new(FakeRig::new(vec![
            FakeCamera::solid("Phone cam (qp test)", 64, 36, [40, 40, 40, 255]),
            FakeCamera::solid("Laptop webcam (qp test)", 64, 36, [60, 60, 60, 255]),
        ]));
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(|ui, a: &mut crate::editor::LumapApp| a.frame(ui), app(ed));
        crate::theme::apply(&h.ctx);
        h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
        h.state_mut().panels.workspace = Workspace::Rig;
        h.run_steps(4);

        // Sentence appears once with accessible Try it / Not now labels.
        assert!(h
            .query_by_label(
                "Laptop webcam (qp test) is usually much quicker. Point it at the wall and lumap follows hands with it."
            )
            .is_some());
        h.get_by_label("Try it: Laptop webcam (qp test)")
            .scroll_to_me();
        h.run_steps(20);
        h.get_by_label("Try it: Laptop webcam (qp test)")
            .scroll_to_me();
        h.run_steps(6);
        h.get_by_label("Try it: Laptop webcam (qp test)").click();
        h.run_steps(3);
        assert!(h.state().editor.sightings.is_aiming());
        h.state_mut().editor.stop_wall_aim();
        h.run_steps(2);

        // Pressing Not now hides it for this show.
        let mut p2 = demo_project();
        p2.camera.device = "Phone cam (qp test)".into();
        let mut ed2 = Editor::new(p2, None);
        ed2.scans.note_lag(
            "Phone cam (qp test)",
            Duration::from_millis(1600),
            How::Scan,
        );
        let mut h2 = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(|ui, a: &mut crate::editor::LumapApp| a.frame(ui), app(ed2));
        crate::theme::apply(&h2.ctx);
        h2.state_mut().camera = listed(CameraHub::new(rig));
        h2.state_mut().panels.workspace = Workspace::Rig;
        h2.run_steps(4);
        h2.get_by_label("Not now: Laptop webcam (qp test)")
            .scroll_to_me();
        h2.run_steps(20);
        h2.get_by_label("Not now: Laptop webcam (qp test)")
            .scroll_to_me();
        h2.run_steps(6);
        h2.get_by_label("Not now: Laptop webcam (qp test)").click();
        h2.run_steps(3);
        assert!(h2
            .query_by_label("Not now: Laptop webcam (qp test)")
            .is_none());
    }
}
