//! What a finished scan can know about the room, shown once above the scan results with a
//! distinct shape per answer, plain words read out by screen readers, a **Scan again** button
//! when the scan contradicts itself, and a folded section holding the tested numbers.

use crate::editor::panels::Actions;
use crate::editor::scan::{Kind, ScanData};
use crate::theme::{INFO, LINE, LIVE, MUTED, RAISED, SIGNAL, WARNING};
use eframe::egui::{self, Color32, Pos2, RichText, Stroke};
use lumap_session::scan::room3d::LensOutcome;
use lumap_session::state::try_out::STOP_FIRST;
use lumap_vision::calib::trust::{Knows, Tested, Trust};
use lumap_vision::calib::upgrade::{DEPTH_NOT_SURE, PARALLEL_FACES_REASON};
use std::sync::Arc;
use std::time::Duration;

/// Plain-English status shown briefly while full face-and-edge room checks finish in the background.
const CHECKING_WORDS: &str = "Checking what this scan can measure...";

/// Shows the cached trust verdict and camera lens note for `scan` without recomputing each frame.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn show(ui: &mut egui::Ui, scan: &ScanData, show_mode: bool, actions: &mut Actions) {
    let trust = scan.trust();
    let lens = scan.lens_outcome();
    draw(ui, &trust, &lens, &scan.projector, show_mode, actions);
}

/// Non-blocking version of [`show`] for live UI panels: returns flat-wall and sparse answers on
/// frame one, and asks `scan.poll_trust()` to run full face-and-edge checks off the render thread.
pub(super) fn show_async(
    ui: &mut egui::Ui,
    scan: &Arc<ScanData>,
    show_mode: bool,
    actions: &mut Actions,
) {
    if let Some(trust) = scan.poll_trust() {
        let lens = scan.lens_outcome();
        draw(ui, &trust, &lens, &scan.projector, show_mode, actions);
        return;
    }
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let shown =
                ui.add(egui::Label::new(RichText::new(CHECKING_WORDS).weak().small()).wrap());
            shown
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, CHECKING_WORDS));
        });
    ui.add_space(6.0);
    ui.ctx().request_repaint_after(Duration::from_millis(80));
}

fn draw(
    ui: &mut egui::Ui,
    trust: &Trust,
    lens: &LensOutcome,
    projector: &str,
    show_mode: bool,
    actions: &mut Actions,
) {
    let border = if matches!(trust.knows, Knows::Disagrees(_)) {
        LIVE
    } else {
        LINE
    };
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let says = trust.knows.says();
            ui.horizontal(|ui| {
                icon(ui, trust.knows);
                let shown = ui.add(egui::Label::new(RichText::new(says).small()).wrap());
                shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, says));
            });
            if matches!(trust.knows, Knows::DepthUnsureTilt | Knows::FacesUnchecked) {
                ui.add_space(2.0);
                let unsure = format!("{DEPTH_NOT_SURE}: {PARALLEL_FACES_REASON}");
                let shown = ui.add(egui::Label::new(RichText::new(&unsure).small()).wrap());
                shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &unsure));
            }
            if let Some(lens_line) = lens.finish_sentence() {
                ui.add_space(2.0);
                let shown = ui.add(egui::Label::new(RichText::new(lens_line).small()).wrap());
                shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, lens_line));
            }
            if matches!(trust.knows, Knows::Disagrees(_)) {
                ui.add_space(4.0);
                if ui
                    .add_enabled(!show_mode, egui::Button::new("Scan again"))
                    .on_hover_text("Scans this projector again.")
                    .on_disabled_hover_text(STOP_FIRST)
                    .clicked()
                {
                    actions.scan = Some((Kind::Full, Some(projector.to_string())));
                }
            }
            ui.add_space(2.0);
            expert_details(ui, &trust.tested, lens);
        });
    ui.add_space(6.0);
}

/// A small icon whose shape differs for every [`Knows`] answer so colour is never the only cue.
fn icon(ui: &mut egui::Ui, knows: Knows) {
    let size = egui::vec2(14.0, 14.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let c = rect.center();
    let r = 5.0;
    let p = ui.painter();
    let stroke = |color: Color32| Stroke::new(1.6, color);
    match knows {
        Knows::Full => {
            p.circle_filled(c, r, SIGNAL);
        }
        Knows::DepthUnsureTilt => {
            let pts = vec![
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x + r, c.y),
                Pos2::new(c.x, c.y + r),
                Pos2::new(c.x - r, c.y),
            ];
            p.add(egui::Shape::closed_line(pts, stroke(WARNING)));
        }
        Knows::FacesOnly => {
            let box_rect = egui::Rect::from_center_size(c, egui::vec2(r * 1.8, r * 1.8));
            p.rect_stroke(box_rect, 1.0, stroke(INFO), egui::StrokeKind::Inside);
        }
        Knows::FacesUnchecked => {
            let pts = vec![
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x + r, c.y + r * 0.85),
                Pos2::new(c.x - r, c.y + r * 0.85),
            ];
            p.add(egui::Shape::closed_line(pts, stroke(WARNING)));
        }
        Knows::OneFlatWall => {
            p.line_segment(
                [Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)],
                stroke(MUTED),
            );
        }
        Knows::Nothing => {
            p.circle_stroke(c, r * 0.9, stroke(MUTED));
        }
        Knows::Disagrees(_) => {
            p.line_segment(
                [Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)],
                stroke(LIVE),
            );
            p.line_segment(
                [Pos2::new(c.x + r, c.y - r), Pos2::new(c.x - r, c.y + r)],
                stroke(LIVE),
            );
        }
    }
}

/// Folded section listing the tested numbers for experts, avoiding technical jargon.
fn expert_details(ui: &mut egui::Ui, tested: &Tested, lens: &LensOutcome) {
    ui.collapsing("Room measurement details", |ui| {
        let mut line = |text: String| {
            ui.label(RichText::new(text).weak().small());
        };
        line(lens.detail_line());
        line(format!("Clean readings: {}", tested.readings));
        line(format!(
            "Share off the main wall: {:.1}%",
            tested.off_plane * 100.0
        ));
        if let Some(v) = tested.strength {
            line(format!("Direction spread over error: {v:.1}x"));
        }
        if let Some(v) = tested.depth_sure {
            line(format!("Least sure face depth over error: {v:.1}x"));
        }
        if let Some(v) = tested.left_over {
            line(format!("Checks left over miss by: {v:.2} errors"));
        }
        if let Some(v) = tested.off_edges_deg {
            line(format!("Worst face off its own edges: {v:.1} deg"));
        }
        if let Some(v) = tested.others_off_deg {
            line(format!("Worst face off other faces: {v:.1} deg"));
        }
        if let Some(v) = tested.focal_turns_deg {
            line(format!(
                "Most a face turns with lens zoom error: {v:.1} deg"
            ));
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use egui_kittest::Harness;
    use lumap_vision::calib::focal::{
        self, FocalEstimate, FocalSource, LensKey, KNOWN_LENS_SENTENCE, PROJECTOR_MOVED_DETAIL,
    };
    use lumap_vision::calib::trust::Disagreement;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::{Gray, Rgba};

    fn flat_wall_scan() -> ScanData {
        let (w, h) = (96u32, 54u32);
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: (0..h)
                .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
                .collect(),
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        };
        let grey = |v| Gray::from_fn(w, h, |_, _| v);
        ScanData::build(
            "left",
            std::env::temp_dir().join("lumap-trust-ui-test"),
            "Cam",
            corr,
            grey(200),
            grey(20),
            &Rgba::new(w, h),
            &lumap_vision::graycode::ScanStats::default(),
        )
    }

    #[test]
    fn flat_wall_scan_says_one_flat_wall_and_hides_scan_again() {
        let scan = flat_wall_scan();
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 200.0))
            .build_ui_state(
                |ui, (scan, act): &mut (ScanData, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    show(ui, scan, false, act);
                },
                (scan, Actions::default()),
            );
        h.run_steps(2);
        assert!(h.query_by_label("One flat wall: no depth here.").is_some());
        assert!(h.query_by_label("Scan again").is_none());
        assert!(h.query_by_label("Room measurement details").is_some());
    }

    #[test]
    fn show_async_reports_flat_wall_immediately_without_jargon() {
        let scan = Arc::new(flat_wall_scan());
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 200.0))
            .build_ui_state(
                |ui, (scan, act): &mut (Arc<ScanData>, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    show_async(ui, scan, false, act);
                },
                (scan, Actions::default()),
            );
        h.run_steps(2);
        assert!(h.query_by_label("One flat wall: no depth here.").is_some());
        let lower = CHECKING_WORDS.to_ascii_lowercase();
        for banned in ["rung", "eigenvalue", "plane", "misfit"] {
            assert!(!lower.contains(banned), "{banned} found in {lower:?}");
        }
        assert!(!CHECKING_WORDS.contains('\u{2014}'));
    }

    #[test]
    fn disagreement_shows_scan_again_and_triggers_full_scan() {
        let trust = Trust {
            knows: Knows::Disagrees(Disagreement::FaceOffItsEdges),
            infinity: None,
            tested: Tested {
                readings: 120,
                off_plane: 0.4,
                off_edges_deg: Some(6.2),
                ..Tested::default()
            },
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 220.0))
            .build_ui_state(
                |ui, (trust, show_mode, act): &mut (Trust, bool, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let lens = LensOutcome::Guess(focal::guess(1280, 720));
                    draw(ui, trust, &lens, "left", *show_mode, act);
                },
                (trust, false, Actions::default()),
            );
        h.run_steps(2);
        assert!(h
            .query_by_label(
                "This scan does not agree with itself, so lumap does not trust its sizes."
            )
            .is_some());
        h.get_by_label("Scan again").click();
        h.run_steps(2);
        assert_eq!(h.state().2.scan, Some((Kind::Full, Some("left".into()))));

        h.state_mut().1 = true;
        h.run_steps(2);
        assert!(h.get_by_label("Scan again").accesskit_node().is_disabled());
    }

    #[test]
    fn every_verdict_avoids_jargon_and_em_dashes() {
        let cases = [
            Knows::Full,
            Knows::DepthUnsureTilt,
            Knows::FacesOnly,
            Knows::FacesUnchecked,
            Knows::OneFlatWall,
            Knows::Nothing,
            Knows::Disagrees(Disagreement::FaceOffItsEdges),
            Knows::Disagrees(Disagreement::BehindCamera),
        ];
        for knows in cases {
            let lower = knows.says().to_ascii_lowercase();
            for banned in ["rung", "eigenvalue", "plane", "misfit"] {
                assert!(!lower.contains(banned), "{banned} found in {lower:?}");
            }
            assert!(!knows.says().contains('\u{2014}'));
        }
    }

    #[test]
    fn known_lens_shows_finish_sentence_and_detail_line_without_jargon() {
        let trust = Trust {
            knows: Knows::Full,
            infinity: None,
            tested: Tested {
                readings: 400,
                off_plane: 0.35,
                ..Tested::default()
            },
        };
        let lens = LensOutcome::Known {
            key: LensKey::new("Phone", 1280, 720),
            estimate: FocalEstimate {
                focal_px: 911.0,
                error_share: 0.013,
                source: FocalSource::TurnedPhone,
                k1: Some(-0.03),
            },
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 260.0))
            .build_ui_state(
                |ui, (trust, lens, act): &mut (Trust, LensOutcome, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    draw(ui, trust, lens, "left", false, act);
                },
                (trust, lens, Actions::default()),
            );
        h.run_steps(2);
        assert!(h.query_by_label(KNOWN_LENS_SENTENCE).is_some());
        h.get_by_label("Room measurement details").click();
        h.run_steps(2);
        let detail = "Lens: 911 px, +/- 1.3 %, from a turned phone";
        assert!(h.query_by_label(detail).is_some());
        assert!(!KNOWN_LENS_SENTENCE
            .to_ascii_lowercase()
            .contains("focal length"));
        assert!(!detail.to_ascii_lowercase().contains("focal length"));
    }

    #[test]
    fn projector_moved_stays_quiet_and_explains_in_details() {
        let trust = Trust {
            knows: Knows::OneFlatWall,
            infinity: None,
            tested: Tested {
                readings: 300,
                off_plane: 0.02,
                ..Tested::default()
            },
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 260.0))
            .build_ui_state(
                |ui, (trust, act): &mut (Trust, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    draw(ui, trust, &LensOutcome::ProjectorMoved, "left", false, act);
                },
                (trust, Actions::default()),
            );
        h.run_steps(2);
        assert!(h.query_by_label(KNOWN_LENS_SENTENCE).is_none());
        assert!(h.query_by_label(PROJECTOR_MOVED_DETAIL).is_none());
        h.get_by_label("Room measurement details").click();
        h.run_steps(2);
        assert!(h.query_by_label(PROJECTOR_MOVED_DETAIL).is_some());
        assert!(!PROJECTOR_MOVED_DETAIL
            .to_ascii_lowercase()
            .contains("focal length"));
    }

    #[test]
    fn faces_unchecked_surfaces_depth_not_sure_and_parallel_walls_hint() {
        let trust = Trust {
            knows: Knows::FacesUnchecked,
            infinity: None,
            tested: Tested {
                readings: 240,
                off_plane: 0.3,
                ..Tested::default()
            },
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 260.0))
            .build_ui_state(
                |ui, (trust, act): &mut (Trust, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let lens = LensOutcome::Guess(focal::guess(1280, 720));
                    draw(ui, trust, &lens, "left", false, act);
                },
                (trust, Actions::default()),
            );
        h.run_steps(2);
        let expected = format!("{DEPTH_NOT_SURE}: {PARALLEL_FACES_REASON}");
        assert!(
            h.query_by_label(&expected).is_some(),
            "missing {expected:?}"
        );
        assert!(!expected.contains('\u{2014}'));
    }
}
