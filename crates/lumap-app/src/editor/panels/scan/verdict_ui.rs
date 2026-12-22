//! What a finished scan says of itself: the verdict on top of the results, as a shape, a word
//! and a sentence, and the numbers behind it for the "Scan details" fold. What is good enough
//! is decided in `lumap_session::scan::verdict`; this only draws it.

use super::super::super::scan::verdict::{Checked, Judged, Verdict, FAINT, READ_LEAST, READ_WELL};
use super::super::super::scan::ScanData;
use crate::theme::{strong_family, SIGNAL, TEXT};
use eframe::egui::{self, FontId, Pos2, RichText, Stroke, TextFormat};
use lumap_core::words::count;

/// Goes on with a scan the verdict would have done again.
pub(crate) const ANYWAY: &str = "Use it anyway";

/// The verdict, read out as one line: the word, then the sentence.
pub(super) fn show(ui: &mut egui::Ui, judged: &Judged) {
    ui.horizontal_top(|ui| {
        shape(ui, judged.verdict);
        let mut words = egui::text::LayoutJob::default();
        words.append(
            &format!("{}. ", judged.verdict.word()),
            0.0,
            TextFormat::simple(FontId::new(17.0, strong_family()), TEXT),
        );
        words.append(
            &judged.why,
            0.0,
            TextFormat::simple(FontId::proportional(14.0), TEXT),
        );
        ui.add(egui::Label::new(words).wrap());
    });
    ui.add_space(6.0);
}

/// A tick in a ring, an exclamation mark in a triangle, or a cross in a ring: told apart
/// without their colour.
fn shape(ui: &mut egui::Ui, verdict: Verdict) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(22.0), egui::Sense::hover());
    let colour = if verdict == Verdict::Good {
        SIGNAL
    } else {
        TEXT
    };
    let line = Stroke::new(2.0, colour);
    let painter = ui.painter();
    let at = |x: f32, y: f32| -> Pos2 { rect.center() + egui::vec2(x, y) };
    match verdict {
        Verdict::Good => {
            painter.circle_stroke(rect.center(), 9.0, line);
            painter.line(vec![at(-4.0, 0.0), at(-1.0, 3.5), at(4.5, -3.5)], line);
        }
        Verdict::Usable => {
            painter.add(egui::Shape::closed_line(
                vec![at(0.0, -9.0), at(10.0, 8.0), at(-10.0, 8.0)],
                line,
            ));
            painter.line_segment([at(0.0, -3.5), at(0.0, 2.0)], line);
            painter.circle_filled(at(0.0, 5.0), 1.3, colour);
        }
        Verdict::Again => {
            painter.circle_stroke(rect.center(), 9.0, line);
            painter.line_segment([at(-3.5, -3.5), at(3.5, 3.5)], line);
            painter.line_segment([at(-3.5, 3.5), at(3.5, -3.5)], line);
        }
    }
}

/// The numbers the verdict rests on, each with its unit and, on hover, what is good.
pub(super) fn numbers(
    ui: &mut egui::Ui,
    scan: &ScanData,
    judged: &Judged,
    checked: Option<&Checked>,
) {
    let mut say = |words: String, good: String| {
        ui.label(RichText::new(words).weak().small())
            .on_hover_text(good);
    };
    if let Some(read) = judged.read {
        say(
            format!("Lit wall read: {:.0}%", read * 100.0),
            format!(
                "The share of the wall the projector lights that the camera read. {:.0}% or more \
                 is good; under {:.0}%, scan again.",
                READ_WELL * 100.0,
                READ_LEAST * 100.0
            ),
        );
    }
    say(
        format!(
            "Projector's light: {:.0} of 255 levels",
            scan.stats.mean_contrast
        ),
        format!(
            "How much brighter white is than black in the camera's picture, on average. Under \
             {FAINT:.0} is faint."
        ),
    );
    if let Some((across, down)) = checked.and_then(|c| c.placed) {
        say(
            format!("Placed to within {across:.1} px across and {down:.1} px down"),
            "How exactly a typical spot is known, in projector pixels. Half a pixel is as fine \
             as the stripes get."
                .into(),
        );
    }
    if let Some(lens) = &scan.stats.lens {
        say(
            format!("Lens: {:.2} px off after correction", lens.rms_after),
            "How far the readings sit from where they should, in camera pixels, once the bend of \
             the camera's lens is taken out. Less is better."
                .into(),
        );
    }
    let suspects = checked.map_or(0, |c| c.suspects.len());
    if suspects > 0 {
        say(
            format!(
                "{} did not add up, even photographed again",
                count(suspects, "stripe pair")
            ),
            "A pattern and its opposite together should be as bright as white and black. None is \
             good."
                .into(),
        );
    }
}
