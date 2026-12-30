//! The stage while a scan runs: two linked pictures of the same thing.
//!
//! On the left the camera's live picture, with the projector's own pixel grid draped over the
//! real wall: every stripe pair the camera reads adds the lines between its stripes, which are
//! where projector columns and rows land, so the grid doubles and bends over the room as the
//! scan goes. On the right the wall as the projector sees it, developing like a photograph out
//! of the colours of the camera's picture. Pointing at a spot in one shows where it is in the
//! other, as far as the scan has placed it.

use super::super::super::scan::preview::{Label, Preview, Run, Spot};
use super::super::super::scan::{Phase, Progress, ScanSession};
use super::super::PanelState;
use super::{camera_texture, caption, fit, inked, pane, texture, uv};
use crate::theme::{LINE, LIVE, MUTED, SIGNAL};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};
use lumap_vision::graycode::{Axis, PatternFrame};

/// How long a newly read stripe pair flashes, in seconds.
const FLASH: f64 = 0.9;
/// The developing picture is made this many pixels wide.
const DEVELOPED: u32 = 480;
/// The gap between the two pictures.
const GAP: f32 = 12.0;

/// The layers of the two pictures as textures, and what they were made from.
pub(super) struct Layers {
    /// The projector (by position) and the stripe pairs read, across and down.
    key: (usize, (u32, u32)),
    grid: egui::TextureHandle,
    fresh: egui::TextureHandle,
    room: egui::TextureHandle,
    unread: egui::TextureHandle,
    developed: egui::TextureHandle,
    labels: Vec<Label>,
    /// When they were made (egui time): the newest pair flashes from then.
    made: f64,
}

/// Makes the layers again when the scan has read another stripe pair.
fn refresh(ui: &egui::Ui, session: &ScanSession, index: usize, layers: &mut Option<Layers>) {
    let Some(preview) = session.preview() else {
        *layers = None;
        return;
    };
    let key = (index, preview.pairs());
    if layers.as_ref().is_some_and(|l| l.key == key) {
        return;
    }
    let drape = preview.drape();
    let ctx = ui.ctx();
    let soft = egui::TextureOptions::LINEAR;
    *layers = Some(Layers {
        key,
        grid: texture(ctx, "scan-grid", &drape.grid, soft),
        fresh: texture(ctx, "scan-fresh", &drape.fresh, soft),
        room: texture(ctx, "scan-room", &drape.room, soft),
        unread: texture(ctx, "scan-unread", &drape.unread, soft),
        developed: texture(
            ctx,
            "scan-developed",
            &preview.developed(DEVELOPED),
            egui::TextureOptions::NEAREST,
        ),
        labels: drape.labels,
        made: ui.input(|i| i.time),
    });
}

/// The two pictures, and under them what the pointer is on.
#[allow(clippy::too_many_lines)]
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &ScanSession,
    progress: &Progress,
    max_h: f32,
    state: &mut PanelState,
) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
    let camera_shape = camera_texture(ui, state);
    refresh(ui, session, progress.index, &mut state.scan_ui.layers);
    let layers = state.scan_ui.layers.as_ref();
    let preview = session.preview();
    let t = ui.input(|i| i.time);

    let max_pic_h = (max_h - 270.0).clamp(150.0, 340.0);
    let width = ((ui.available_width() - GAP) / 2.0)
        .min(max_pic_h * 16.0 / 9.0)
        .max(120.0)
        .floor();
    let size = egui::vec2(width, (width * 9.0 / 16.0).round());
    let ((left, on_camera), (right, on_projector)) = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            (
                pane(ui, size, "What the camera sees"),
                pane(ui, size, "Through the projector"),
            )
        })
        .inner;
    let camera = fit(left, camera_shape);
    let projector_shape = preview.map_or(16.0 / 9.0, |p| {
        let (w, h) = p.projector();
        w as f32 / h.max(1) as f32
    });
    let projector = fit(right.shrink(10.0), projector_shape);

    // The wall through the camera, with the projector's grid on it.
    let painter = ui.painter_at(left);
    if let Some((_, tex)) = &state.camera_tex {
        painter.image(tex.id(), camera, uv(), Color32::WHITE);
    }
    if let Some(l) = layers {
        painter.image(l.room.id(), camera, uv(), Color32::from_black_alpha(140));
        painter.image(l.unread.id(), camera, uv(), LIVE.gamma_multiply(0.5));
        painter.image(l.grid.id(), camera, uv(), SIGNAL.gamma_multiply(0.92));
        let flash = 1.0 - ((t - l.made) / FLASH).clamp(0.0, 1.0);
        if flash > 0.0 && progress.phase == Phase::Showing {
            let white = Color32::WHITE.gamma_multiply(flash as f32);
            painter.image(l.fresh.id(), camera, uv(), white);
        }
        for label in &l.labels {
            number(&painter, camera, label);
        }
    }
    caption(&painter, left, "ON THE WALL");

    // The wall through the projector, developing.
    let painter = ui.painter_at(right);
    dots(&painter, projector);
    if let Some(l) = layers {
        painter.image(l.developed.id(), projector, uv(), Color32::WHITE);
    } else {
        let waiting = if let Some(line) = session.settle_line() {
            line
        } else {
            match session.pattern() {
                Some(PatternFrame::White | PatternFrame::Black) => "Finding the projector's light",
                _ => "Nothing placed yet",
            }
        };
        painter.text(
            projector.center(),
            egui::Align2::CENTER_CENTER,
            waiting,
            egui::FontId::proportional(13.0),
            MUTED,
        );
    }
    painter.rect_stroke(
        projector,
        0.0,
        Stroke::new(1.0, LINE),
        egui::StrokeKind::Outside,
    );
    caption(&painter, right, "THROUGH THE PROJECTOR");
    ui.add_space(4.0);
    ui.label(
        RichText::new("On the wall: Signal grid = mapped · Coral = unread · Dark = outside beam")
            .weak()
            .small(),
    );

    // Where the spot under the pointer is in the other picture.
    let share = |r: Rect, p: Pos2| ((p.x - r.min.x) / r.width(), (p.y - r.min.y) / r.height());
    let over_camera = on_camera.hover_pos().filter(|p| camera.contains(*p));
    let over_projector = on_projector.hover_pos().filter(|p| projector.contains(*p));
    let said = match (preview, over_camera, over_projector) {
        (Some(preview), Some(at), _) => {
            let (u, v) = share(camera, at);
            let spot = preview.in_projector(u, v);
            ui.painter_at(left)
                .circle_stroke(at, 7.0, Stroke::new(1.5, SIGNAL));
            if let Some(spot) = spot {
                mark_spot(&ui.painter_at(right), projector, preview, spot);
            }
            spot.map_or_else(
                || "That spot is outside the projection, or not read yet.".to_string(),
                |spot| {
                    format!(
                        "That spot is projector pixel {}, {}.",
                        give_or_take(spot.x),
                        give_or_take(spot.y)
                    )
                },
            )
        }
        (Some(preview), None, Some(at)) => {
            let (u, v) = share(projector, at);
            let (pw, ph) = preview.projector();
            let px = ((u * pw as f32) as u32).min(pw.saturating_sub(1));
            let py = ((v * ph as f32) as u32).min(ph.saturating_sub(1));
            let runs = preview.in_camera(px, py);
            ui.painter_at(right)
                .circle_stroke(at, 7.0, Stroke::new(1.5, SIGNAL));
            mark_runs(&ui.painter_at(left), camera, preview, &runs);
            if runs.is_empty() {
                format!("The camera has not found projector pixel {px}, {py}.")
            } else {
                format!("Projector pixel {px}, {py} lands in the lit part of the camera's picture.")
            }
        }
        (Some(_), None, None) => {
            "Point at either picture to see where that spot is in the other.".to_string()
        }
        (None, ..) => String::new(),
    };
    ui.add_space(4.0);
    ui.label(RichText::new(said).weak().small());
}

/// A span of projector pixels as its middle, give or take half its width.
fn give_or_take(span: (u32, u32)) -> String {
    let middle = u32::midpoint(span.0, span.1);
    let half = (span.1.saturating_sub(span.0)).div_ceil(2);
    if half <= 1 {
        format!("{middle}")
    } else {
        format!("{middle} ±{half}")
    }
}

/// A grid line's projector pixel number, written where the line starts.
fn number(painter: &egui::Painter, picture: Rect, label: &Label) {
    let at = picture.min + egui::vec2(label.at.0 * picture.width(), label.at.1 * picture.height());
    let (at, anchor) = match label.axis {
        Axis::X => (at + egui::vec2(4.0, 3.0), egui::Align2::LEFT_TOP),
        Axis::Y => (at + egui::vec2(3.0, -3.0), egui::Align2::LEFT_BOTTOM),
    };
    inked(painter, at, anchor, &label.pixel.to_string(), 10.0, SIGNAL);
}

/// The part of the projector a spot of the camera's picture lies in: a box that shrinks as
/// the scan goes, ringed once it is too small to see.
fn mark_spot(painter: &egui::Painter, projector: Rect, preview: &Preview, spot: Spot) {
    let (pw, ph) = preview.projector();
    let (pw, ph) = (pw.max(1) as f32, ph.max(1) as f32);
    let along = |v: u32, of: f32, from: f32, length: f32| from + v as f32 / of * length;
    let rect = Rect::from_min_max(
        egui::pos2(
            along(spot.x.0, pw, projector.min.x, projector.width()),
            along(spot.y.0, ph, projector.min.y, projector.height()),
        ),
        egui::pos2(
            along(spot.x.1, pw, projector.min.x, projector.width()),
            along(spot.y.1, ph, projector.min.y, projector.height()),
        ),
    );
    painter.rect_filled(rect, 0.0, SIGNAL.gamma_multiply(0.16));
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.5, SIGNAL),
        egui::StrokeKind::Outside,
    );
    if rect.width().max(rect.height()) < 10.0 {
        painter.circle_stroke(rect.center(), 9.0, Stroke::new(1.5, SIGNAL));
    }
}

/// The cells of the camera's picture that may show one projector pixel, ringed once they are
/// too few to see.
fn mark_runs(painter: &egui::Painter, camera: Rect, preview: &Preview, runs: &[Run]) {
    let (cw, ch) = preview.cells();
    let (cw, ch) = (cw.max(1) as f32, ch.max(1) as f32);
    let mut around: Option<Rect> = None;
    for &(row, from, to) in runs {
        let rect = Rect::from_min_max(
            egui::pos2(
                camera.min.x + from as f32 / cw * camera.width(),
                camera.min.y + row as f32 / ch * camera.height(),
            ),
            egui::pos2(
                camera.min.x + to as f32 / cw * camera.width(),
                camera.min.y + (row + 1) as f32 / ch * camera.height(),
            ),
        );
        painter.rect_filled(rect, 0.0, SIGNAL.gamma_multiply(0.42));
        around = Some(around.map_or(rect, |a| a.union(rect)));
    }
    if let Some(around) = around {
        if around.width().max(around.height()) < 14.0 {
            painter.circle_stroke(around.center(), 11.0, Stroke::new(1.5, SIGNAL));
        }
    }
}

/// A field of dots: the projector's picture where nothing is placed yet.
fn dots(painter: &egui::Painter, rect: Rect) {
    const EVERY: f32 = 16.0;
    let (across, down) = (
        (rect.width() / EVERY) as u32,
        (rect.height() / EVERY) as u32,
    );
    for j in 0..down {
        for i in 0..across {
            let at = rect.min + egui::vec2(EVERY * (i as f32 + 0.5), EVERY * (j as f32 + 0.5));
            painter.rect_filled(Rect::from_center_size(at, egui::vec2(1.5, 1.5)), 0.0, LINE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_is_said_as_its_middle_give_or_take() {
        assert_eq!(give_or_take((0, 1920)), "960 ±960");
        assert_eq!(give_or_take((1200, 1230)), "1215 ±15");
        // A pixel or two is the pixel.
        assert_eq!(give_or_take((388, 390)), "389");
        assert_eq!(give_or_take((7, 7)), "7");
    }
}
