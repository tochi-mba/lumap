//! Aiming the camera. When the white and black photos show a view that would spoil the scan,
//! the scan stops and the sheet becomes an aiming aid: the camera's picture, large, with the
//! projection's outline following the camera as it is moved, a bar and an arrow on every side
//! the projection runs off, and a frame to fill when it is too small. Once the view has looked
//! right for a moment the scan checks again by itself.

use super::super::super::scan::preview::aim_layers;
use super::super::super::scan::{ScanSession, AIM_HOLD};
use super::super::{Actions, PanelState};
use super::{camera_texture, caption, fit, inked, pane, texture, uv};
use crate::theme::{LIVE, SIGNAL, TEXT};
use eframe::egui::{self, Color32, Rect, RichText, Stroke};
use lumap_vision::framing::{Framing, Problem, Side};
use std::time::Instant;

/// The share of the camera's picture the dashed frame asks the projection to fill.
const FILL: f32 = 0.7;

/// Said when the picture is still burnt after lumap turned its own light down.
const TRIED_DIMMER: &str = "lumap already turned its own light down, and that was not enough.";

/// The projection's outline as textures, and the check of the view they came from.
pub(super) struct Aim {
    /// Which check: [`ScanSession::aim_count`].
    check: u64,
    outline: egui::TextureHandle,
    room: egui::TextureHandle,
}

/// The aiming view: the picture, what is wrong, and what to do about it.
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &ScanSession,
    advice: &[String],
    max_h: f32,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.ctx().request_repaint();
    let shape = camera_texture(ui, state);
    // The view as the camera has it now; until its first live check, as the photos had it.
    let view = session.aim_view().or(session.framing());
    let check = session.aim_count();
    match view {
        Some(view) if state.scan_ui.aim.as_ref().is_none_or(|a| a.check != check) => {
            let (outline, room) = aim_layers(&view.footprint);
            let soft = egui::TextureOptions::LINEAR;
            state.scan_ui.aim = Some(Aim {
                check,
                outline: texture(ui.ctx(), "scan-aim-outline", &outline, soft),
                room: texture(ui.ctx(), "scan-aim-room", &room, soft),
            });
        }
        Some(_) => {}
        None => state.scan_ui.aim = None,
    }
    let guide = session.aim_guide();
    let good = view.is_some_and(Framing::good);
    let avail_w = ui.available_width();
    let max_pic_h = (max_h - 150.0).clamp(180.0, 420.0);
    if avail_w >= 620.0 {
        let width = (avail_w * 0.58).min(max_pic_h * 16.0 / 9.0).floor();
        let size = egui::vec2(width, (width * 9.0 / 16.0).round());
        let side_w = (avail_w - width - 16.0).max(160.0);
        ui.horizontal_top(|ui| {
            draw_preview(ui, size, shape, view, guide.as_ref(), good, state);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(side_w);
                draw_guidance(ui, session, advice, guide.as_ref(), good, actions);
            });
        });
    } else {
        let width = avail_w.min(max_pic_h * 16.0 / 9.0).floor();
        let size = egui::vec2(width, (width * 9.0 / 16.0).round());
        draw_preview(ui, size, shape, view, guide.as_ref(), good, state);
        ui.add_space(8.0);
        draw_guidance(ui, session, advice, guide.as_ref(), good, actions);
    }
}

fn draw_preview(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    shape: f32,
    view: Option<&Framing>,
    guide: Option<&lumap_vision::sighting::AimGuide>,
    good: bool,
    state: &PanelState,
) {
    let (rect, _) = pane(ui, size, "What the camera sees");
    let picture = fit(rect, shape);
    let painter = ui.painter_at(rect);
    if let Some((_, tex)) = &state.camera_tex {
        painter.image(tex.id(), picture, uv(), Color32::WHITE);
    }
    if let Some(aim) = &state.scan_ui.aim {
        painter.image(aim.room.id(), picture, uv(), Color32::from_black_alpha(130));
        let colour = if good { SIGNAL } else { LIVE };
        painter.image(aim.outline.id(), picture, uv(), colour);
    }
    if let Some(view) = view {
        marks(&painter, picture, view);
    }
    if let Some(guide) = guide {
        super::super::steps::camera::paint_aim_overlay(&painter, picture, guide);
    }
    caption(&painter, rect, "AIM THE CAMERA");
}

fn draw_guidance(
    ui: &mut egui::Ui,
    session: &ScanSession,
    advice: &[String],
    guide: Option<&lumap_vision::sighting::AimGuide>,
    good: bool,
    actions: &mut Actions,
) {
    let heading_resp = ui.label(
        RichText::new("Fix the camera first")
            .family(crate::theme::strong_family())
            .size(17.0)
            .color(LIVE),
    );
    if let Some(g) = guide {
        let ann = if g.words.is_empty() {
            g.detail.clone()
        } else {
            format!("{}. {}", g.words, g.detail)
        };
        heading_resp
            .ctx
            .accesskit_node_builder(heading_resp.id, |node| {
                node.set_role(egui::accesskit::Role::Status);
                node.set_live(egui::accesskit::Live::Polite);
                node.set_label(ann);
            });
    }
    for a in advice {
        ui.add(egui::Label::new(a).wrap());
    }
    if session.dimming_failed() {
        ui.add(egui::Label::new(TRIED_DIMMER).wrap());
    }
    // Advice is what the photos showed; the camera may have moved too far back since.
    let far = session.aim_view().and_then(Framing::far);
    if let Some(far) = far.filter(|_| !advice.iter().any(|a| a.starts_with("Come closer:"))) {
        ui.add(egui::Label::new(far).wrap());
    }
    let bars = session.aim_view().and_then(Framing::bars);
    if let Some(bars) = bars.filter(|bars| !advice.contains(bars)) {
        ui.add(egui::Label::new(bars).wrap());
    }
    legend(ui, session, good);
    ui.add_space(8.0);
    now(ui, session, good);
    ui.add(
        egui::Label::new(
            RichText::new(if session.dimmed() {
                "The projector is lit white, turned down on purpose, so you can see what the \
                 camera sees."
            } else {
                "The projector is lit white so you can see what the camera sees."
            })
            .weak()
            .small(),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "Check again")
            .on_hover_text("Look again after you move the camera or the lights.")
            .clicked()
        {
            actions.scan_retry = true;
        }
        if ui
            .button("Scan anyway")
            .on_hover_text(
                "Scan with the view as it is. Parts the camera cannot see will be missing from \
                 the scan.",
            )
            .clicked()
        {
            actions.scan_accept = true;
        }
        if ui
            .button("Stop scanning")
            .on_hover_text("Cancel the scan. Nothing changes.")
            .clicked()
        {
            actions.scan_cancel = true;
        }
    });
}

/// What the marks on the picture mean, so each line of advice can be found on it. Only the
/// marks that are drawn now are listed.
fn legend(ui: &mut egui::Ui, session: &ScanSession, good: bool) {
    let Some(view) = session.aim_view().or(session.framing()) else {
        return;
    };
    let swatch = |ui: &mut egui::Ui, colour: Color32, text: &str| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 10.0), egui::Sense::hover());
            ui.painter().line_segment(
                [r.left_center(), r.right_center()],
                Stroke::new(3.0, colour),
            );
            ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
        });
    };
    ui.add_space(6.0);
    ui.label(RichText::new("On the picture").small().strong());
    if good {
        swatch(ui, SIGNAL, "Outline: the projector's light, all in view");
    } else {
        swatch(
            ui,
            LIVE,
            "Outline: the projector's light as the camera sees it now",
        );
    }
    let cut = view
        .problems
        .iter()
        .any(|p| matches!(p, Problem::CutOff(_)));
    if cut {
        swatch(
            ui,
            LIVE,
            "Bar and arrow: the light runs off this side, turn the camera that way",
        );
    }
    let small = |p: &Problem| matches!(p, Problem::Small(_) | Problem::Far(_));
    if view.problems.iter().any(small) {
        swatch(
            ui,
            TEXT,
            "Dashed frame: move closer until the outline fills about this much",
        );
    }
}

/// How the view looks right now, and what happens next.
fn now(ui: &mut egui::Ui, session: &ScanSession, good: bool) {
    if session.aim_view().is_none() {
        return;
    }
    if !good {
        ui.label(
            RichText::new("Move the camera: the outline follows it.")
                .weak()
                .small(),
        );
        return;
    }
    let text = match session.auto_check_in(Instant::now()) {
        Some(wait) => format!(
            "That looks right. Hold it there: checking again in {:.1} s.",
            wait.as_secs_f64().min(AIM_HOLD.as_secs_f64())
        ),
        None => "That looks right. Press Check again.".to_string(),
    };
    ui.label(RichText::new(text).color(SIGNAL));
}

/// What is wrong with the view, drawn where it is wrong.
fn marks(painter: &egui::Painter, picture: Rect, view: &Framing) {
    for problem in &view.problems {
        match problem {
            Problem::CutOff(sides) => {
                for side in sides {
                    cut_off(painter, picture, *side);
                }
            }
            Problem::Small(_) | Problem::Far(_) => {
                let frame = Rect::from_center_size(picture.center(), picture.size() * FILL);
                let corners = [
                    frame.left_top(),
                    frame.right_top(),
                    frame.right_bottom(),
                    frame.left_bottom(),
                    frame.left_top(),
                ];
                painter.extend(egui::Shape::dashed_line(
                    &corners,
                    Stroke::new(1.5, TEXT.gamma_multiply(0.85)),
                    9.0,
                    6.0,
                ));
                inked(
                    painter,
                    frame.left_top() + egui::vec2(6.0, 5.0),
                    egui::Align2::LEFT_TOP,
                    "Fill about this much",
                    11.0,
                    TEXT,
                );
            }
            Problem::Blind
            | Problem::Dim
            | Problem::Blocked(_)
            | Problem::Washed(_)
            | Problem::Burnt(_)
            | Problem::Overlit(_)
            | Problem::Bars(_) => {}
        }
    }
}

/// A bar along the side the projection runs off, and an arrow to turn the camera that way.
fn cut_off(painter: &egui::Painter, picture: Rect, side: Side) {
    const THICK: f32 = 5.0;
    const ARROW: f32 = 34.0;
    let (bar, tip, way) = match side {
        Side::Left => (
            Rect::from_min_max(
                picture.left_top(),
                picture.left_bottom() + egui::vec2(THICK, 0.0),
            ),
            picture.left_center(),
            egui::vec2(-1.0, 0.0),
        ),
        Side::Right => (
            Rect::from_min_max(
                picture.right_top() - egui::vec2(THICK, 0.0),
                picture.right_bottom(),
            ),
            picture.right_center(),
            egui::vec2(1.0, 0.0),
        ),
        Side::Top => (
            Rect::from_min_max(
                picture.left_top(),
                picture.right_top() + egui::vec2(0.0, THICK),
            ),
            picture.center_top(),
            egui::vec2(0.0, -1.0),
        ),
        Side::Bottom => (
            Rect::from_min_max(
                picture.left_bottom() - egui::vec2(0.0, THICK),
                picture.right_bottom(),
            ),
            picture.center_bottom(),
            egui::vec2(0.0, 1.0),
        ),
    };
    painter.rect_filled(bar, 0.0, LIVE);
    // From inside the picture towards the side, stopping short of the bar.
    let from = tip - way * (ARROW + THICK + 12.0);
    painter.arrow(from, way * ARROW, Stroke::new(3.0, LIVE));
}
