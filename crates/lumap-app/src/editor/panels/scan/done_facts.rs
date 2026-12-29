//! Facts column and drift summary for a finished projector scan (`done.rs`).

use super::{spots, Actions, Kind, Place, ScanData, ScanSession, CAMERA_MOVED, LIVE, MANY};
use eframe::egui::{self, RichText};
use lumap_core::words::count;

/// What the facts column says about one projector's scan.
pub(super) struct Facts<'a> {
    pub(super) session: &'a ScanSession,
    pub(super) scan: &'a ScanData,
    /// The found surfaces and how each stands.
    pub(super) places: &'a [Place],
    /// A side of the projector's picture the camera missed, the worst first.
    pub(super) cut: Option<lumap_vision::correspondence::Edge>,
    pub(super) focus_stats: Option<(f64, f64, f64)>,
    pub(super) took: Option<f64>,
    pub(super) planes: Option<&'a lumap_session::scan::planes_job::Summary>,
}

/// The facts of one projector's scan. Its rows say what they point at (`hovered`) and open
/// `menu` when right-clicked; returns what was done to the found surfaces' rows.
pub(super) fn facts(
    ui: &mut egui::Ui,
    about: &Facts<'_>,
    pointing: &mut spots::Pointing,
    hovered: &mut Option<spots::Spot>,
    scan_again: &mut bool,
    menu: &mut dyn FnMut(&mut egui::Ui),
) -> spots::Did {
    let scan = about.scan;
    ui.label(
        RichText::new(&scan.projector)
            .family(crate::theme::strong_family())
            .size(17.0),
    );
    let verdict = lumap_session::scan::session::story::judge_scan(
        scan,
        about.session.closing_check(),
        about.session.suspect_pairs().len(),
    );
    let tone = match verdict.quality {
        lumap_session::scan::session::story::ScanQuality::Good => crate::theme::PillTone::Signal,
        lumap_session::scan::session::story::ScanQuality::Usable => crate::theme::PillTone::Warning,
        lumap_session::scan::session::story::ScanQuality::ScanAgain => crate::theme::PillTone::Live,
    };
    let badge = format!("{} {}", verdict.quality.mark(), verdict.quality.word());
    crate::theme::pill_tone(ui, &badge, tone);
    ui.add(egui::Label::new(RichText::new(&verdict.sentence).small()).wrap());
    walk_note(ui, about.session, scan);
    edges_disagree_note(ui, scan);
    ui.add_space(2.0);
    ui.label(format!("{:.0}% seen", scan.stats.coverage * 100.0))
        .on_hover_text("The share of this projector's pixels the camera saw.");
    if scan.stats.careful {
        let how = if scan.stats.merged {
            "Scanned carefully for daylight, over the earlier scan"
        } else {
            "Scanned carefully for daylight"
        };
        ui.label(RichText::new(how).weak().small()).on_hover_text(
            "Its stripes were photographed slowly and fainter ones read. Where only the coarse \
             stripes read, a place is known to within a band up to 32 projector pixels wide.",
        );
    }
    if let Some(notice) = scan.stats.response.as_ref().and_then(|r| r.notice()) {
        ui.add(egui::Label::new(RichText::new(notice).weak().small()).wrap());
    }
    if let Some(edge) = about.cut {
        let edge_name = match edge {
            lumap_vision::correspondence::Edge::Left => "left edge",
            lumap_vision::correspondence::Edge::Right => "right edge",
            lumap_vision::correspondence::Edge::Top => "top edge",
            lumap_vision::correspondence::Edge::Bottom => "bottom edge",
        };
        ui.label(
            RichText::new(format!("Cut off at the {edge_name}: aim the camera wider")).color(LIVE),
        )
        .on_hover_text(
            "Part of the projector's picture fell outside the camera's view: the arrow on the \
             picture shows which side. Turn or step the camera back so the whole lit area is \
             inside the frame, then scan again.",
        );
    }
    if let Some(bars) = lumap_vision::framing::bars(&scan.white, &scan.black) {
        ui.add(egui::Label::new(RichText::new(bars.advice()).color(LIVE)).wrap())
            .on_hover_text(
                "This scan was taken like that. Each camera pixel had to cover more of the wall, \
                 so the edges came out coarser than this camera can see them. Turn the phone and \
                 scan again.",
            );
    }
    planes_lines(ui, about.planes, scan_again);
    ui.label(format!(
        "{surfaces} found",
        surfaces = count(scan.found.len(), "surface")
    ))
    .on_hover_text(
        "Flat areas lumap found on the wall, named by shape and where they sit. Point at a \
             name to find it on the picture, press it to leave it out, double-click to rename it.",
    );
    let mut rows = |ui: &mut egui::Ui| spots::found_rows(ui, about.places, pointing, hovered, menu);
    let did = if about.places.len() > MANY {
        egui::ScrollArea::vertical()
            .id_salt("scan-done-found")
            .max_height(360.0)
            .show(ui, rows)
            .inner
    } else {
        rows(ui)
    };
    trouble_lines(ui, scan, pointing, hovered);
    ui.add_space(4.0);
    super::super::studio::collapsible_diagnostics(
        ui,
        about.session,
        scan,
        about.focus_stats,
        about.took,
        about.planes,
    );
    did
}

fn edges_disagree_line(answer: &lumap_session::scan::room3d::Room3d) -> Option<&'static str> {
    use lumap_session::scan::room3d::Room3d;
    use lumap_vision::stereo_pose::{edge_check::EDGES_DISAGREE_COPY, NotKnown};
    matches!(answer, Room3d::NotKnown(NotKnown::EdgesDisagree)).then_some(EDGES_DISAGREE_COPY)
}

fn edges_disagree_note(ui: &mut egui::Ui, scan: &ScanData) {
    if scan.views.is_empty() {
        return;
    }
    if let Some(msg) = edges_disagree_line(&scan.room3d_answer()) {
        let shown = ui.add(
            egui::Label::new(RichText::new(msg).color(crate::theme::WARNING).small()).wrap(),
        );
        shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, msg));
    }
}

fn walk_note(ui: &mut egui::Ui, session: &ScanSession, scan: &ScanData) {
    if let Some(one_place) = session
        .walk_one_place_line()
        .or_else(|| scan.walk_finish_note())
    {
        ui.add(
            egui::Label::new(
                RichText::new(one_place)
                    .color(crate::theme::WARNING)
                    .small(),
            )
            .wrap(),
        );
    } else if let Some(pose) = scan.walk_pose().or_else(|| session.walk_pose()) {
        let learned = format!(
            "Learned the camera and room from {} places.",
            pose.views.len()
        );
        ui.add(egui::Label::new(RichText::new(learned).weak().small()).wrap());
    }
}

fn planes_lines(
    ui: &mut egui::Ui,
    planes: Option<&lumap_session::scan::planes_job::Summary>,
    scan_again: &mut bool,
) {
    let Some(planes) = planes else {
        return;
    };
    if planes.is_fallback() {
        ui.add(egui::Label::new(RichText::new(planes.headline()).color(LIVE)).wrap());
        if ui.button("Scan again").clicked() {
            *scan_again = true;
        }
    } else {
        ui.label(planes.headline()).on_hover_text(
            "Flat faces found directly from the scan's light readings, including \
             white-on-white surfaces.",
        );
    }
}

fn trouble_lines(
    ui: &mut egui::Ui,
    scan: &ScanData,
    pointing: &mut spots::Pointing,
    hovered: &mut Option<spots::Spot>,
) {
    if let Some(frozen) = scan
        .stats
        .troubles
        .iter()
        .find(|t| t.kind == lumap_session::scan::session::story::FROZEN_TROUBLE_KIND)
    {
        ui.add(egui::Label::new(RichText::new(format!("[X] {}", frozen.text)).color(LIVE)).wrap());
    }
    for warning in lumap_session::scan::session::story::scan_warnings(scan) {
        ui.add(egui::Label::new(RichText::new(format!("[!] {}", warning.text)).color(LIVE)).wrap());
    }
    if let Some(steady) = scan.stats.steady.as_ref() {
        let note = if steady.status == "corrected" {
            Some(format!(
                "Steadied {} of {} photo pairs (up to {:.2} px).",
                steady.pairs_corrected, steady.pairs_checked, steady.max_shift_px
            ))
        } else {
            steady.detail.clone()
        };
        if let Some(text) = note {
            ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
        }
    }
    if scan
        .stats
        .response
        .as_ref()
        .is_some_and(|r| r.used_fallback)
    {
        ui.add(
            egui::Label::new(
                RichText::new(lumap_vision::exposure::response::FALLBACK_NOTICE)
                    .weak()
                    .small(),
            )
            .wrap(),
        );
    }
    if scan.stats.troubles.iter().any(|t| t.kind == "washed") {
        // Said first: it is the room, and it is the easiest thing to put right.
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Daylight washed out the pale surfaces: close the curtains or scan after dark.",
                )
                .color(LIVE),
            )
            .wrap(),
        );
    }
    for t in scan.stats.troubles.iter().filter(|t| {
        matches!(
            t.kind.as_str(),
            "exposure_swing" | "ambient_floor" | "collapsed_decode"
        )
    }) {
        ui.add(egui::Label::new(RichText::new(format!("[!] {}", t.text)).color(LIVE)).wrap());
    }
    if scan
        .stats
        .troubles
        .iter()
        .any(|t| spots::is_spot_trouble(&t.kind))
    {
        let found = spots::summary(&spots::tally(scan));
        ui.add(
            egui::Label::new(
                RichText::new(format!("{found}. Point at one to find it on the picture."))
                    .weak()
                    .small(),
            )
            .wrap(),
        );
        spots::trouble_rows(ui, scan, pointing, hovered);
    }
}

/// What a drift check found.
pub(super) fn drift(ui: &mut egui::Ui, session: &ScanSession, actions: &mut Actions) {
    const REALIGN_HINT: &str = "Only if the camera was nudged a little and nothing else moved.";
    let reports = session.drifts();
    let cam_moved = reports.iter().any(|d| d.camera_moved > CAMERA_MOVED);
    let can_realign = reports.iter().any(|d| d.mean >= 2.0);
    for d in reports {
        let text = if d.camera_moved > CAMERA_MOVED {
            format!(
                "{}: the camera moved since the scan. Scan again.",
                d.projector
            )
        } else if d.mean < 2.0 {
            format!("{}: where it was scanned.", d.projector)
        } else {
            format!("{}: moved {:.0} px since its scan.", d.projector, d.mean)
        };
        ui.label(text);
    }
    for problem in session.problems() {
        ui.label(RichText::new(problem).color(LIVE));
    }
    ui.horizontal(|ui| {
        if cam_moved && crate::theme::primary_button(ui, "Scan again").clicked() {
            actions.scan = Some((Kind::Full, None));
        }
        if can_realign {
            let btn = if cam_moved {
                ui.button("Re-align")
            } else {
                crate::theme::primary_button(ui, "Re-align")
            };
            if btn.on_hover_text(REALIGN_HINT).clicked() {
                actions.realign = true;
            }
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_session::scan::room3d::Room3d;
    use lumap_vision::stereo_pose::{edge_check::EDGES_DISAGREE_COPY, NotKnown};

    #[test]
    fn edges_disagree_line_matches_exact_plain_copy_only_on_refusal() {
        let expected = "Depth not sure: the walls did not line up with the edges in the photo. \
                        Shapes are kept flat. Scan again from another spot for depth.";
        assert_eq!(EDGES_DISAGREE_COPY, expected);
        assert_eq!(
            edges_disagree_line(&Room3d::NotKnown(NotKnown::EdgesDisagree)),
            Some(expected)
        );
        assert_eq!(edges_disagree_line(&Room3d::OneView), None);
        assert_eq!(edges_disagree_line(&Room3d::Working), None);
        assert_eq!(edges_disagree_line(&Room3d::NotKnown(NotKnown::Flat)), None);
        assert!(!expected.contains('\u{2014}'));
    }
}
