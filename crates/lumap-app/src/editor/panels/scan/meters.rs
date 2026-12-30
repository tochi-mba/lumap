//! Under the stage: what the scan knows in numbers. How exactly every pixel is placed so far,
//! a ladder with one rung for each pattern (filled by how clearly the camera read that size of
//! stripe), what the camera is doing with the pattern that is up and how far it runs behind,
//! and what the white and black photos said about the room.

use super::super::super::scan::{Pair, Phase, Progress, ScanSession, Stage};
use super::spoken;
use crate::theme::{INK, LINE, LIVE, MUTED, RAISED, SIGNAL, TEXT};
use eframe::egui::{self, Rect, RichText, Stroke};
use lumap_vision::framing::{Framing, Light};
use lumap_vision::graycode::{Axis, PatternFrame};
use std::time::Duration;

/// A stripe pair read with less contrast than this is too fine for the camera to tell apart.
const FAINT: f64 = 0.2;
/// The ladder's rungs: their height, the most they are wide, and the gap between its groups.
const RUNG_HEIGHT: f32 = 28.0;
const RUNG_WIDEST: f32 = 30.0;
const GROUP_GAP: f32 = 14.0;
/// The camera's delay is drawn for this many patterns back.
const DELAYS: usize = 48;

/// Everything under the two pictures.
pub(super) fn show(ui: &mut egui::Ui, session: &ScanSession, progress: &Progress) {
    ui.add_space(6.0);
    headline(ui, session, progress);
    ui.add_space(6.0);
    ladder(ui, session, progress);
    if progress.phase == Phase::Showing {
        ui.add_space(6.0);
        camera_strip(ui, session);
    }
    chips(ui, session);
    if let Some(hint) = hint(session, progress) {
        ui.label(RichText::new(hint).weak().small());
    }
}

/// "About 48 s to go."
pub(super) fn to_go(left: Duration) -> String {
    format!("About {} to go", spoken(left.as_secs_f64()))
}

/// A number of projector pixels: whole when it is, to one place when it is not.
fn pixels(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// What the scan knows so far, in one line.
fn headline_text(session: &ScanSession) -> String {
    if let Some(setting) = session.camera_setting() {
        return setting.into();
    }
    if let Some(line) = session.settle_line() {
        return line.into();
    }
    match session
        .preview()
        .and_then(lumap_session::scan::preview::Preview::precision)
    {
        Some((across, down)) => format!(
            "Every pixel placed to within ±{} px across, ±{} px down",
            pixels(across),
            pixels(down)
        ),
        None => match session.pattern() {
            Some(PatternFrame::Black) => "Darkening the wall to measure the room's own light",
            Some(_) => "Lighting the wall to find the projection",
            None => "Getting the camera ready",
        }
        .to_string(),
    }
}

fn headline(ui: &mut egui::Ui, session: &ScanSession, progress: &Progress) {
    let strong = |text: &str| {
        RichText::new(text)
            .family(crate::theme::strong_family())
            .size(17.0)
    };
    if progress.phase == Phase::Decoding {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().color(SIGNAL));
            ui.label(strong("Working out where every pixel lands…"));
        });
    } else {
        ui.label(strong(&headline_text(session)));
    }
}

/// One rung of the ladder.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rung {
    White,
    Black,
    /// A stripe pair: its axis, and the pair once it is photographed.
    Stripes(Axis, Option<Pair>),
}

/// The ladder's rungs in the order the scan photographs them, and which one is up.
fn rungs(session: &ScanSession, progress: &Progress) -> (Vec<Rung>, Option<usize>) {
    let (across, down) = session.stripes();
    let read = session.pairs();
    let on = |axis: Axis, k: u32| {
        read.iter()
            .filter(|p| p.axis == axis)
            .nth(k as usize)
            .copied()
    };
    let rungs: Vec<Rung> = [Rung::White, Rung::Black]
        .into_iter()
        .chain((0..across).map(|k| Rung::Stripes(Axis::X, on(Axis::X, k))))
        .chain((0..down).map(|k| Rung::Stripes(Axis::Y, on(Axis::Y, k))))
        .collect();
    let up = (progress.phase == Phase::Showing).then(|| {
        if progress.frame < 2 {
            progress.frame
        } else {
            2 + (progress.frame - 2) / 2
        }
    });
    let up = up.filter(|&i| i < rungs.len());
    (rungs, up)
}

/// What a rung says when pointed at.
fn rung_text(rung: Rung) -> String {
    match rung {
        Rung::White => "The wall lit white: where the projector's light lands.".into(),
        Rung::Black => "The wall dark: the room's own light, to take away.".into(),
        Rung::Stripes(axis, pair) => {
            let way = match axis {
                Axis::X => "across",
                Axis::Y => "down",
            };
            let Some(pair) = pair else {
                return format!("Stripes {way} the projector, not photographed yet.");
            };
            let wide = 1u64 << (pair.bit + 1).min(40);
            let mut text = format!(
                "Stripes {wide} px wide, {way} the projector: read at {:.0}% contrast.",
                pair.contrast.clamp(0.0, 1.0) * 100.0
            );
            if pair.contrast < FAINT {
                text.push_str(
                    " Too fine for this camera to tell apart: lumap fills in from the wider \
                     ones.",
                );
            }
            match (pair.reshot, pair.repeat_reason) {
                (true, Some(why)) => {
                    text.push_str(" Photographed twice: the first try was spoiled (");
                    text.push_str(why.words());
                    text.push_str(").");
                }
                (true, None) => {
                    text.push_str(
                        " Photographed twice: a late camera frame spoiled the first try.",
                    );
                }
                (false, _) => {}
            }
            text
        }
    }
}

/// The ladder: white, black, then the stripes across and down, wide to fine.
#[allow(clippy::too_many_lines)]
fn ladder(ui: &mut egui::Ui, session: &ScanSession, progress: &Progress) {
    let (rungs, up) = rungs(session, progress);
    let (across, down) = session.stripes();
    let read = session.pairs().len();
    let groups = if down > 0 { 2.0 } else { 1.0 };
    let width = ui.available_width();
    let each = ((width - groups * GROUP_GAP) / rungs.len().max(1) as f32).min(RUNG_WIDEST);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, 6.0 + RUNG_HEIGHT + 16.0),
        egui::Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Image,
            true,
            format!("Stripes read: {read} of {}", across + down),
        )
    });
    let painter = ui.painter_at(rect);
    let t = ui.input(|i| i.time);
    let pulse = 0.45 + 0.55 * ((t * 5.0).sin().abs() as f32);
    let top = rect.min.y + 6.0;
    let mut x = rect.min.x;
    let mut starts = [x; 3];
    for (i, rung) in rungs.iter().enumerate() {
        // A gap before the stripes across, and before the stripes down.
        if i == 2 || i == 2 + across as usize {
            x += GROUP_GAP;
            starts[if i == 2 { 1 } else { 2 }] = x;
        }
        let slot = Rect::from_min_size(egui::pos2(x, top), egui::vec2(each, RUNG_HEIGHT));
        let bar = slot.shrink2(egui::vec2(1.5, 0.0));
        let done = match rung {
            Rung::White => progress.frame > 0 || progress.phase != Phase::Showing,
            Rung::Black => progress.frame > 1 || progress.phase != Phase::Showing,
            Rung::Stripes(_, pair) => pair.is_some(),
        };
        painter.rect_filled(bar, 3.0, RAISED);
        match rung {
            Rung::White if done => {
                painter.rect_filled(bar, 3.0, TEXT);
            }
            Rung::Black if done => {
                painter.rect_filled(bar, 3.0, INK);
                painter.rect_stroke(bar, 3.0, Stroke::new(1.0, MUTED), egui::StrokeKind::Inside);
            }
            Rung::Stripes(_, Some(pair)) => {
                if pair.contrast < FAINT {
                    // Too fine for this camera: hollow.
                    painter.rect_stroke(
                        bar,
                        3.0,
                        Stroke::new(1.0, MUTED),
                        egui::StrokeKind::Inside,
                    );
                } else {
                    let clear = pair.contrast.clamp(0.0, 1.0) as f32;
                    let mut fill = bar;
                    fill.min.y = bar.max.y - bar.height() * clear;
                    painter.rect_filled(fill, 3.0, SIGNAL);
                }
                if pair.reshot {
                    let dot = egui::pos2(bar.center().x, top - 3.5);
                    painter.circle_filled(dot, 1.8, TEXT);
                }
            }
            _ => {
                painter.rect_stroke(bar, 3.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
            }
        }
        if up == Some(i) {
            // The pattern on the wall now. A pair on its second photo is half full.
            if progress.frame >= 2 && (progress.frame - 2) % 2 == 1 {
                let mut half = bar;
                half.min.y = bar.center().y;
                painter.rect_filled(half, 3.0, SIGNAL.gamma_multiply(0.3));
            }
            painter.rect_stroke(
                bar,
                3.0,
                Stroke::new(1.5, SIGNAL.gamma_multiply(pulse)),
                egui::StrokeKind::Outside,
            );
        }
        ui.interact(
            slot,
            ui.scope_id().with(("scan-rung", i)),
            egui::Sense::hover(),
        )
        .on_hover_text(rung_text(*rung));
        x += each;
    }
    let words = [
        "light",
        "across, wide to fine",
        if down > 0 { "down, wide to fine" } else { "" },
    ];
    for (start, word) in starts.into_iter().zip(words) {
        painter.text(
            egui::pos2(start + 1.5, top + RUNG_HEIGHT + 3.0),
            egui::Align2::LEFT_TOP,
            word,
            egui::FontId::proportional(10.0),
            MUTED,
        );
    }
}

/// What the camera is doing with the pattern that is up, and how far it runs behind.
fn camera_strip(ui: &mut egui::Ui, session: &ScanSession) {
    let stage = session.stage();
    // How many of the four steps the pattern has passed, and how far it is into the next.
    let (passed, partly) = match stage {
        Stage::Starting | Stage::Blank => (0, 0.0),
        Stage::Projected => (1, 0.0),
        Stage::Seen => (2, 0.0),
        Stage::Photographing(have, of) => (3, have as f32 / of.max(1) as f32),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, name) in ["Projected", "Seen", "Steady", "Photographed"]
            .into_iter()
            .enumerate()
        {
            let lit = i < passed;
            let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            let colour = if stage == Stage::Blank { LIVE } else { SIGNAL };
            if lit {
                ui.painter().circle_filled(dot.center(), 4.0, colour);
            } else {
                let fill = if i == passed { partly } else { 0.0 };
                ui.painter()
                    .circle_filled(dot.center(), 4.0, colour.gamma_multiply(fill * 0.8));
                let ring = if stage == Stage::Blank { LIVE } else { LINE };
                ui.painter()
                    .circle_stroke(dot.center(), 4.0, Stroke::new(1.0, ring));
            }
            ui.label(
                RichText::new(name)
                    .small()
                    .color(if lit { TEXT } else { MUTED }),
            );
            ui.add_space(8.0);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(lag) = session.lag() {
                delays(ui, session.lags());
                let uneven = if session.jitter().as_millis() >= 200 {
                    ", uneven"
                } else {
                    ""
                };
                ui.label(
                    RichText::new(format!("camera {:.1} s behind{uneven}", lag.as_secs_f64()))
                        .monospace()
                        .small()
                        .weak(),
                );
            }
        });
    });
}

/// The camera's delay, pattern by pattern, as a small line.
fn delays(ui: &mut egui::Ui, lags: &[Duration]) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(96.0, 16.0), egui::Sense::hover());
    response
        .on_hover_text("The camera's delay behind the projector, pattern by pattern.")
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Camera delay"));
    let recent = &lags[lags.len().saturating_sub(DELAYS)..];
    let Some(most) = recent.iter().max().filter(|m| !m.is_zero()) else {
        return;
    };
    let most = most.as_secs_f32();
    let points: Vec<egui::Pos2> = recent
        .iter()
        .enumerate()
        .map(|(i, lag)| {
            egui::pos2(
                rect.min.x + (i as f32 + 0.5) / recent.len() as f32 * rect.width(),
                rect.max.y - 2.0 - lag.as_secs_f32() / most * (rect.height() - 4.0),
            )
        })
        .collect();
    if let Some(last) = points.last().copied() {
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(1.0, MUTED)));
        ui.painter().circle_filled(last, 2.0, SIGNAL);
    }
}

/// What the white and black photos said about the room, and what went wrong along the way.
fn chips(ui: &mut egui::Ui, session: &ScanSession) {
    let reshot = session.reshoots();
    let Some(framing) = session.framing() else {
        return;
    };
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let (light, why) = match framing.light() {
            Light::Dark => (
                "dark room",
                "The room is dark, so the stripes read clearly.",
            ),
            Light::Lit => (
                "some light in the room",
                "There is light in the room. lumap evens it out as it reads each stripe.",
            ),
            Light::Bright => (
                "bright room",
                "The room is bright next to the projector. lumap reads the fainter stripes more \
                 carefully, so a few fine details may fill in from around them.",
            ),
        };
        let tone = if matches!(light, "bright room") {
            crate::theme::PillTone::Warning
        } else {
            crate::theme::PillTone::Neutral
        };
        crate::theme::pill_tone(ui, light, tone).on_hover_text(why);
        let far = framing.far();
        let fills = crate::theme::pill_tone(
            ui,
            &format!(
                "fills {:.0}% of the camera's view",
                framing.coverage * 100.0
            ),
            if far.is_some() {
                crate::theme::PillTone::Warning
            } else {
                crate::theme::PillTone::Neutral
            },
        );
        if let Some(far) = far {
            fills.on_hover_text(far);
        }
        if let Some(bars) = framing.bars() {
            crate::theme::pill_tone(ui, "black bars", crate::theme::PillTone::Warning)
                .on_hover_text(bars);
        }
        if session.dimmed() {
            crate::theme::pill_tone(ui, "light turned down", crate::theme::PillTone::Neutral)
                .on_hover_text(DIMMED);
        }
        super::tape_ui::pill(ui, session);
        if reshot > 0 {
            crate::theme::pill_tone(
                ui,
                &format!("{reshot} re-shot"),
                crate::theme::PillTone::Warning,
            )
            .on_hover_text(
                "Stripe pairs photographed again at once, because a late camera frame, a \
                 person in the light, a nudged camera or a change in the room's light spoiled \
                 the first try.",
            );
        }
    });
}

/// Said while the projector shows white and stripes at a lower level.
const DIMMED: &str = "The wall came out pure white in the camera's photo, so lumap turned its own \
                      light down and looks again. The room going darker is meant. Keep the camera \
                      still.";

/// What to do, or what the scan is waiting for, in a sentence.
fn hint(session: &ScanSession, progress: &Progress) -> Option<String> {
    if progress.phase != Phase::Showing {
        return None;
    }
    if session.camera_setting().is_some() {
        return Some(
            "lumap finds the focus and exposure that suit this wall. The camera gets its own \
             settings back after the scan."
                .into(),
        );
    }
    if session.settling_camera() {
        return Some(
            "Showing a steady half-lit wall until the camera's brightness stops drifting.".into(),
        );
    }
    if session.camera_starting() {
        return Some(match session.camera_problem() {
            Some(why) => format!("{} ({why}).", crate::editor::lab::warm::WAKE_PHONE),
            None => "Starting the camera. The scan begins as soon as its picture arrives.".into(),
        });
    }
    if session.waiting_for_camera() {
        return Some(format!(
            "{}. The scan carries on by itself as soon as the room appears.",
            crate::editor::lab::warm::WAKE_PHONE
        ));
    }
    if session.light_overdue(std::time::Instant::now()) {
        return Some(
            "The wall is lit, and the camera has not shown it yet. A phone streamed to a busy \
             computer can run many seconds behind, so lumap waits for it: up to 30 s. If it is \
             a phone, check its camera is still open."
                .into(),
        );
    }
    if let Some(why) = session.retaking() {
        return Some(why.retake_note());
    }
    if session.dimmed() && progress.frame < 2 {
        return Some(DIMMED.into());
    }
    if let Some(far) = session.framing().and_then(Framing::far) {
        return Some(format!(
            "{far} This scan carries on as it is: keep the camera still and let it finish, or \
             stop it, move the camera and scan again."
        ));
    }
    Some(if session.framing().is_some() {
        "Keep the camera still and stay out of the light.".into()
    } else if progress.frame == 0 {
        "Waiting for the camera to settle, then lighting the wall white and black to find the \
         projection."
            .into()
    } else {
        "Finding where the projection lands. Keep the camera still and stay out of the light."
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_session::scan::RepeatReason;

    #[test]
    fn pixels_are_whole_when_they_are() {
        assert_eq!(pixels(960.0), "960");
        assert_eq!(pixels(7.5), "7.5");
        assert_eq!(pixels(0.5), "0.5");
        assert_eq!(pixels(1.0), "1");
    }

    #[test]
    fn a_rung_says_what_it_is_and_how_it_read() {
        assert!(rung_text(Rung::White).contains("white"));
        assert!(rung_text(Rung::Black).contains("dark"));
        assert!(rung_text(Rung::Stripes(Axis::Y, None)).contains("down the projector, not"));
        let pair = Pair {
            axis: Axis::X,
            bit: 5,
            contrast: 0.87,
            reshot: false,
            repeat_reason: None,
        };
        let clear = rung_text(Rung::Stripes(Axis::X, Some(pair)));
        assert!(clear.starts_with("Stripes 64 px wide, across the projector: read at 87%"));
        assert!(!clear.contains("Too fine") && !clear.contains("twice"));
        let faint = Pair {
            contrast: 0.08,
            reshot: true,
            bit: 0,
            ..pair
        };
        let text = rung_text(Rung::Stripes(Axis::X, Some(faint)));
        assert!(text.starts_with("Stripes 2 px wide"));
        assert!(text.contains("Too fine") && text.contains("twice"));
        let walked_through = Pair {
            reshot: true,
            repeat_reason: Some(RepeatReason::MovedObject),
            ..pair
        };
        let text = rung_text(Rung::Stripes(Axis::X, Some(walked_through)));
        assert!(text.contains("twice") && text.contains("something moved in the light"));
    }

    #[test]
    fn time_to_go_is_said_plainly() {
        assert_eq!(to_go(Duration::from_secs(48)), "About 48 s to go");
        assert_eq!(to_go(Duration::from_secs(95)), "About 1 min 35 s to go");
    }
}
