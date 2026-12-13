//! Unified Room Calibration Studio UI: Quick Scan track + Verify & Refine track.

use super::super::super::camera::CameraHub;
use super::super::super::scan::{align, Kind, ScanSession};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::{done, preflight, CAREFULLY};
use crate::theme::{INFO, LIVE, RAISED, SIGNAL};
use eframe::egui::{self, RichText, Stroke};

/// Track inside the Room Calibration Studio modal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StudioTab {
    /// 20-30s Quick Scan with Step 0 Pre-Flight and result reveal.
    #[default]
    QuickScan,
    /// Post-scan verification checks (Drift, Outline Alignment, Position, Glare, Close-ups).
    Verify,
}

/// Top header bar for Room Calibration Studio when idle or finished, letting users switch
/// between `Quick Scan` and `Verify & Refine`.
pub(super) fn studio_tabs(ui: &mut egui::Ui, state: &mut PanelState) {
    ui.horizontal_wrapped(|ui| {
        ui.heading("Room Calibration Studio");
        ui.add_space(10.0);
        for (tab, label) in [
            (StudioTab::QuickScan, "Quick Scan"),
            (StudioTab::Verify, "Verify & Refine"),
        ] {
            let active = state.scan_ui.tab == tab;
            if ui.selectable_label(active, label).clicked() {
                state.scan_ui.tab = tab;
            }
        }
    });
}

/// Modal body when no scan session is currently active (opened directly from Rig / Palette).
pub(super) fn idle_body(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    studio_tabs(ui, state);
    ui.add_space(8.0);
    match state.scan_ui.tab {
        StudioTab::QuickScan => quick_scan_idle(ui, editor, hub, state, actions),
        StudioTab::Verify => verify_tab(ui, editor, hub, state, actions),
    }
}

fn quick_scan_idle(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    preflight::preflight_panel(ui, editor, hub, actions);
    ui.add_space(8.0);
    let ready_count = editor.scans.ready().len();
    ui.label(
        RichText::new(if ready_count == 0 {
            "Quick Scan takes ~20-30 seconds per projector and learns your room layout without \
             slow close-up passes."
                .to_string()
        } else {
            format!(
                "{ready_count} projector scan(s) ready. Start a fresh Quick Scan or switch to \
                 Verify & Refine to check alignment and glare."
            )
        })
        .weak()
        .small(),
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "Start Quick Scan")
            .on_hover_text("Keep the camera and projectors still while lumap scans the wall")
            .clicked()
        {
            actions.scan = Some((Kind::Full, None));
        }
        if editor.game.gamepad_state.connected {
            ui.checkbox(&mut state.locate_after_scan, "Also locate controller light");
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
    ui.checkbox(&mut state.scan_careful, CAREFULLY);
}

/// Unified `Verify & Refine` view collecting drift, outline alignment, position, glare, and
/// optional close-up sharpening in one quiet studio tab.
pub(super) fn verify_tab(
    ui: &mut egui::Ui,
    editor: &Editor,
    _hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let ready: Vec<String> = editor
        .scans
        .ready()
        .into_iter()
        .map(|s| s.projector.clone())
        .collect();
    if ready.is_empty() {
        crate::theme::empty_state(
            ui,
            "No room scan yet",
            "Run a Quick Scan first so drift, alignment, position, glare, and unsure-spot \
             checks know where each projector lands.",
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if crate::theme::primary_button(ui, "Go to Quick Scan").clicked() {
                state.scan_ui.tab = StudioTab::QuickScan;
            }
            if ui.button("Close").clicked() {
                actions.scan_close = true;
            }
        });
        return;
    }

    let chosen = state
        .scan_ui
        .chosen
        .clone()
        .filter(|id| ready.contains(id))
        .unwrap_or_else(|| ready[0].clone());
    state.scan_ui.chosen = Some(chosen.clone());

    if ready.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Projector:").weak().small());
            for id in &ready {
                if ui.selectable_label(chosen == *id, id).clicked() {
                    state.scan_ui.chosen = Some(id.clone());
                }
            }
        });
        ui.add_space(4.0);
    }

    verify_checks_grid(ui, &chosen, actions);
    glare_report_box(ui, state, &chosen, actions);
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("See them in Map").clicked() {
            actions.review_found = true;
        }
        if ui.button("Show it on the wall").clicked() {
            actions.scan_reveal = true;
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
}

fn verify_checks_grid(ui: &mut egui::Ui, projector: &str, actions: &mut Actions) {
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Verification & refinement tools")
                    .family(crate::theme::strong_family())
                    .color(INFO),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Check projector drift")
                    .on_hover_text("2-second camera check to see if any projector shifted")
                    .clicked()
                {
                    actions.scan = Some((Kind::Drift, None));
                }
                align::sheet::start_button(ui, actions, None);
                if ui
                    .button("Check position")
                    .on_hover_text("Project white/black on this projector and verify its placement")
                    .clicked()
                {
                    actions.check_placed_one = Some(projector.to_string());
                }
                if ui
                    .button("Check glare")
                    .on_hover_text(
                        "Photograph dark vs. live show frames to flag glare & stray light",
                    )
                    .clicked()
                {
                    actions.glare_check = Some(projector.to_string());
                }
                if crate::theme::primary_button(ui, "Sharpen unsure spots")
                    .on_hover_text("Run an opt-in fine close-up pass on low-confidence scan areas")
                    .clicked()
                {
                    actions.closer_unsure = true;
                }
            });
        });
}

fn glare_report_box(ui: &mut egui::Ui, state: &PanelState, projector: &str, actions: &mut Actions) {
    let Some(report) = state.glare_reports.get(projector) else {
        return;
    };
    ui.add_space(6.0);
    if report.spots.is_empty() {
        ui.label(
            RichText::new(format!(
                "Glare check clean on {projector} (peak {:.0}%, {:.1}% stray light)",
                report.max_window_luma * 100.0,
                report.stray_fraction * 100.0
            ))
            .color(SIGNAL)
            .small(),
        );
        return;
    }
    for spot in &report.spots {
        ui.horizontal_wrapped(|ui| {
            let target = spot.surface_id.as_deref().unwrap_or("outside surfaces");
            ui.label(
                RichText::new(format!(
                    "{} on {target} (peak {:.0}%)",
                    spot.kind.name(),
                    spot.peak_luma * 100.0
                ))
                .color(LIVE)
                .small(),
            );
            if let Some(sid) = &spot.surface_id {
                if ui.small_button("Dim").clicked() {
                    actions.glare_dim = Some(sid.clone());
                }
            }
            if let Some(norm) = spot.projector_norm_rect {
                if ui.small_button("Mask").clicked() {
                    actions.glare_mask =
                        Some((projector.to_string(), spot.surface_id.clone(), norm));
                }
            }
        });
    }
}

/// Helpers for finished scan session diagnostics when toggled inside `done::facts`.
pub(super) fn collapsible_diagnostics(
    ui: &mut egui::Ui,
    session: &ScanSession,
    scan: &crate::editor::scan::ScanData,
    focus_stats: Option<(f64, f64, f64)>,
    took: Option<f64>,
) {
    let (cw, ch, pw, ph) = done::diagnostic_sizes(scan);
    ui.collapsing("Scan details", |ui| {
        if let Some((sharp, soft, blurred)) = focus_stats {
            ui.label(
                RichText::new(format!(
                    "Focus: {sharp:.0}% sharp · {soft:.0}% soft · {blurred:.0}% blurred"
                ))
                .weak()
                .small(),
            );
        }
        for trouble in &scan.stats.troubles {
            let what = match trouble.kind.as_str() {
                "clipped" => "Too bright to read (box shown)",
                "washed" => "Washed out by room light (box shown)",
                _ => "Blurred area (box shown)",
            };
            ui.label(
                RichText::new(format!("{what}: {}", trouble.text))
                    .weak()
                    .small(),
            );
        }
        ui.label(
            RichText::new(format!("{pw} x {ph} projector, {cw} x {ch} camera"))
                .weak()
                .small(),
        );
        if let Some(took) = took {
            ui.label(
                RichText::new(format!("Scanned in {}", super::spoken(took)))
                    .weak()
                    .small(),
            );
        }
        if let Some(lag) = session.lag().filter(|l| l.as_millis() >= 250) {
            ui.label(
                RichText::new(format!(
                    "The camera ran {:.1} s behind; lumap waited for it.",
                    lag.as_secs_f64()
                ))
                .weak()
                .small(),
            );
        }
    });
}
