//! Unified Room Calibration Studio UI: Quick Scan track + the "Check & fine-tune" checklist.

use super::super::super::camera::CameraHub;
use super::super::super::scan::{align, Kind, ScanSession};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::{done, preflight, CAREFULLY};
use crate::theme::{INFO, LIVE, RAISED, SIGNAL};
use eframe::egui::{self, RichText, Stroke};
use lumap_core::words::count;

/// The Calibration Studio's tab of checks, and the camera card's way into it says the same.
pub const CHECKLIST: &str = "Check & fine-tune";

/// The close-up pass over a scan's unsure places, named the same on the checklist and the
/// scan results.
pub const SHARPEN: &str = "Sharpen unsure spots";

/// Track inside the Room Calibration Studio modal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StudioTab {
    /// The scan itself, how the cameras are, and what the scan found.
    #[default]
    QuickScan,
    /// Post-scan verification checks (Drift, Outline Alignment, Position, Glare, Close-ups).
    Verify,
}

/// Top header bar for Room Calibration Studio when idle or finished, letting users switch
/// between `Quick Scan` and the checklist ([`CHECKLIST`]).
pub(super) fn studio_tabs(ui: &mut egui::Ui, state: &mut PanelState) {
    ui.horizontal_wrapped(|ui| {
        ui.heading("Room Calibration Studio");
        ui.add_space(10.0);
        for (tab, label) in [
            (StudioTab::QuickScan, "Quick Scan"),
            (StudioTab::Verify, CHECKLIST),
        ] {
            let active = state.scan_ui.tab == tab;
            if crate::theme::choice(ui, active, label).clicked() {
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

/// The scan before it starts: its button first, one click and it runs. What the cameras have to
/// say stands under it.
fn quick_scan_idle(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    let device = preflight::in_use(editor, &names);
    let why = super::super::steps::camera::why_not(
        editor.show_mode,
        editor.project.blackout,
        &device,
        hub.looking(),
    );
    ui.horizontal_wrapped(|ui| {
        let words = why.unwrap_or_default();
        if crate::theme::primary_button_enabled(ui, why.is_none(), "Start Quick Scan", words)
            .on_hover_text("Keep the camera and projectors still while lumap scans the wall")
            .clicked()
        {
            actions.scan = Some((Kind::Full, None));
        }
        if editor.lamps_to_look_for() {
            ui.checkbox(&mut state.locate_after_scan, "Also locate controller light");
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
    ui.checkbox(&mut state.scan_careful, CAREFULLY);
    super::tape_ui::choice(ui, editor, state);
    super::tape_ui::kept(ui, editor, None, state, actions);
    let ready_count = editor.scans.ready().len();
    ui.label(
        RichText::new(if ready_count == 0 {
            let time = super::super::steps::camera::time_each(editor, &device);
            format!("Quick Scan learns your room. For each projector it takes {time}.")
        } else {
            format!(
                "{scans} ready. Start a fresh Quick Scan, or open \
                 {CHECKLIST} to check drift, edges, position and glare.",
                scans = count(ready_count, "projector scan")
            )
        })
        .weak()
        .small(),
    );
    ui.add_space(8.0);
    preflight::preflight_panel(ui, editor, hub, actions);
    super::super::steps::camera_wifi::section(ui, editor, &mut state.cameras_ui, "Studio");
}

/// The checklist view collecting drift, outline alignment, position, glare, and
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
                if crate::theme::choice(ui, chosen == *id, id).clicked() {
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
        if ui.button("See them in Design").clicked() {
            actions.review_found = true;
        }
        if ui.button("Show it on the wall").clicked() {
            actions.scan_reveal = true;
        }
        if super::super::with_term_description(ui.button("It looks wrong"), "It looks wrong")
            .clicked()
        {
            state.looks_wrong.open_fresh();
            actions.scan_close = true;
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
}

/// One check of the checklist: its button, then when to use it.
fn check_row(ui: &mut egui::Ui, button: impl FnOnce(&mut egui::Ui), when: &str) {
    button(ui);
    ui.add(egui::Label::new(RichText::new(when).weak().small()).wrap());
    ui.end_row();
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
                RichText::new("Pick the check that matches what you see")
                    .family(crate::theme::strong_family())
                    .color(INFO),
            );
            ui.label(
                RichText::new("The first four take seconds and change nothing. The last one takes minutes and makes the scan finer.")
                    .weak()
                    .small(),
            );
            ui.add_space(4.0);
            egui::Grid::new("lumap-verify-checklist")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    check_row(
                        ui,
                        |ui| {
                            if ui
                                .button("Check projector drift")
                                .on_hover_text(
                                    "2-second camera check to see if any projector shifted",
                                )
                                .clicked()
                            {
                                actions.scan = Some((Kind::Drift, None));
                            }
                        },
                        "Use this when the picture slid off its surfaces (someone bumped a projector or the camera).",
                    );
                    check_row(
                        ui,
                        |ui| align::sheet::start_button(ui, actions, None),
                        "Use this when edges look a little off: it measures each surface's outline against the real edge.",
                    );
                    check_row(
                        ui,
                        |ui| {
                            if ui
                                .button("Did it move?")
                                .on_hover_text(
                                    "Project white/black on this projector and verify its placement",
                                )
                                .clicked()
                            {
                                actions.check_placed_one = Some(projector.to_string());
                            }
                        },
                        "Use this to confirm this projector is where the scan says it is.",
                    );
                    check_row(
                        ui,
                        |ui| {
                            if ui
                                .button("Check glare")
                                .on_hover_text(
                                    "Photograph dark vs. live show frames to flag glare & stray light",
                                )
                                .clicked()
                            {
                                actions.glare_check = Some(projector.to_string());
                            }
                        },
                        "Use this when bright spots or spill bother you (glass, shiny frames).",
                    );
                    check_row(
                        ui,
                        |ui| {
                            if ui
                                .button(SHARPEN)
                                .on_hover_text(
                                    "Takes some minutes and adds to the scan. You can stop it at any time",
                                )
                                .clicked()
                            {
                                actions.closer_unsure = true;
                            }
                        },
                        "Use this when small or fiddly areas were not mapped precisely (close-ups).",
                    );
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
                if ui
                    .small_button(dim_words(sid))
                    .on_hover_text("Its brightness goes down by a quarter. Undo brings it back")
                    .clicked()
                {
                    actions.glare_dim = Some(sid.clone());
                }
            }
            if let Some(norm) = spot.projector_norm_rect {
                if ui
                    .small_button(cut_words(spot.surface_id.as_deref()))
                    .on_hover_text("Blacks out just this patch. Undo brings it back")
                    .clicked()
                {
                    actions.glare_mask =
                        Some((projector.to_string(), spot.surface_id.clone(), norm));
                }
            }
        });
    }
}

/// What the button that turns surface `id` down for glare says.
pub fn dim_words(id: &str) -> String {
    format!("Dim {id} a little")
}

/// What the button that blacks out a glare spot says, on surface `id` or on every one.
pub fn cut_words(id: Option<&str>) -> String {
    match id {
        Some(id) => format!("Cut this spot out of {id}"),
        None => "Cut this spot out of every surface here".into(),
    }
}

fn diagnostic_troubles(ui: &mut egui::Ui, scan: &crate::editor::scan::ScanData) {
    for trouble in &scan.stats.troubles {
        let what = match trouble.kind.as_str() {
            "clipped" => "Too bright to read (box shown)",
            "washed" => "Washed out by room light (box shown)",
            "frozen" => "Frozen camera stream",
            "exposure_swing" | "brightness_unstable" => "Exposure changed mid-scan",
            "ambient_floor" => "Bright room floor",
            "collapsed_decode" => "Collapsed scan decode",
            _ => "Blurred area (box shown)",
        };
        ui.label(
            RichText::new(format!("{what}: {}", trouble.text))
                .weak()
                .small(),
        );
    }
}

/// Helpers for finished scan session diagnostics when toggled inside `done::facts`.
pub(super) fn collapsible_diagnostics(
    ui: &mut egui::Ui,
    session: &ScanSession,
    scan: &crate::editor::scan::ScanData,
    focus_stats: Option<(f64, f64, f64)>,
    took: Option<f64>,
    planes: Option<&lumap_session::scan::planes_job::Summary>,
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
        plane_diagnostics(ui, planes);
        diagnostic_troubles(ui, scan);
        ui.label(
            RichText::new(format!(
                "Decoded: {:.0} % of camera pixels ({:.0} % of projector)",
                scan.stats.valid_fraction * 100.0,
                scan.stats.coverage * 100.0
            ))
            .weak()
            .small(),
        )
        .on_hover_text("70 % or more of the projector is good; under 15 % means scan again.");
        ui.label(
            RichText::new(format!("Contrast: {:.1} levels", scan.stats.mean_contrast))
                .weak()
                .small(),
        )
        .on_hover_text("12 levels or more is usable; higher gives cleaner edges.");
        if let Some(lens) = &scan.stats.lens {
            ui.label(
                RichText::new(format!("Lens residual: {:.2} px", lens.rms_after))
                    .weak()
                    .small(),
            )
            .on_hover_text("Under 1 px is sharp; higher means lens fit or focus was soft.");
        }
        if let Some((across, down)) = session
            .preview()
            .and_then(lumap_session::scan::preview::Preview::precision)
        {
            ui.label(
                RichText::new(format!(
                    "Precision: +/-{across:.1} px across, +/-{down:.1} px down"
                ))
                .weak()
                .small(),
            )
            .on_hover_text("Smaller is finer; under 2 px places edges accurately.");
        }
        if let Some(reason) = session.closing_check() {
            ui.label(
                RichText::new(format!("Closing check failed ({})", reason.words()))
                    .color(LIVE)
                    .small(),
            )
            .on_hover_text("Closing white and black photos differed from the opening pair.");
        }
        let suspect = session.suspect_pairs().len();
        if suspect > 0 {
            ui.label(
                RichText::new(format!("Suspect stripe pairs: {}", count(suspect, "pair")))
                    .weak()
                    .small(),
            )
            .on_hover_text("Pairs that still looked spoiled after their allowed retakes.");
        }
        ui.label(
            RichText::new(format!("{pw} x {ph} projector, {cw} x {ch} camera"))
                .weak()
                .small(),
        );
        extra_scan_diagnostics(ui, session, scan, took);
    });
}

fn extra_scan_diagnostics(
    ui: &mut egui::Ui,
    session: &ScanSession,
    scan: &crate::editor::scan::ScanData,
    took: Option<f64>,
) {
    if let Some(line) = super::relief_view::unsure_summary(scan) {
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "Error map: {line} Toggle \"Show where the scan is unsure\" above to see \
                     diagonal hatching on the picture."
                ))
                .weak()
                .small(),
            )
            .wrap(),
        );
    }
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
}

fn plane_diagnostics(ui: &mut egui::Ui, planes: Option<&lumap_session::scan::planes_job::Summary>) {
    let Some(p) = planes else {
        return;
    };
    ui.label(
        RichText::new(format!(
            "Flat faces: {} ({:.0}% of readings)",
            p.flat_faces,
            p.share * 100.0
        ))
        .weak()
        .small(),
    );
    if p.bent_parts > 0 || p.unread_places > 0 {
        ui.label(
            RichText::new(format!(
                "Curved things: {}, unread places: {}",
                p.bent_parts, p.unread_places
            ))
            .weak()
            .small(),
        );
    }
    if let Some(err) = p.median_error_px {
        ui.label(
            RichText::new(format!("Median face error: {err:.2} px"))
                .weak()
                .small(),
        );
    }
    if !p.face_errors_px.is_empty() {
        let mut shown: Vec<String> = p
            .face_errors_px
            .iter()
            .take(12)
            .map(|e| format!("{e:.2}"))
            .collect();
        if p.face_errors_px.len() > 12 {
            shown.push("...".to_string());
        }
        ui.add(
            egui::Label::new(
                RichText::new(format!("Per-face miss: {} px", shown.join(", ")))
                    .weak()
                    .small(),
            )
            .wrap(),
        );
    }
}
