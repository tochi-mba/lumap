//! The close-up checks on screen: the "Scan closer" button on a surface's inspector, what the
//! checks are doing (inside the scan sheet after a scan, in a window of their own when asked
//! for by hand), and the button that skips them.

use super::{Progress, Step};
use crate::editor::panels::Actions;
use crate::editor::scan::ScanStore;
use crate::theme;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};

/// The inspector's button.
pub const SCAN_CLOSER: &str = "Scan closer";
/// The button that skips the checks.
pub const SKIP: &str = "Skip the close-up checks";
/// The window's title when the checks were asked for by hand.
pub const TITLE: &str = "Checking close up";

/// "Scan closer" for surface `id`.
pub fn button(ui: &mut egui::Ui, actions: &mut Actions, id: &str) {
    if ui
        .button(SCAN_CLOSER)
        .on_hover_text(
            "Read this surface again close up: stripes only on it, lit for what is there and \
             finer at its edges, merged into the room scan. About a minute.",
        )
        .clicked()
    {
        actions.scan_closer = Some(id.to_string());
    }
}

/// A length of time the way the sheet says it: "48 s", "1 min 20 s".
fn spoken(left: std::time::Duration) -> String {
    let secs = left.as_secs_f64().round() as u64;
    if secs >= 60 {
        format!("about {} min {} s left", secs / 60, secs % 60)
    } else {
        format!("about {secs} s left")
    }
}

/// What the checks are doing, and the button that skips them.
pub fn show(
    ui: &mut egui::Ui,
    progress: &Progress,
    scans: Option<&ScanStore>,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spinner();
        ui.label(RichText::new(&progress.headline).strong());
    });
    if let (Some(scans), Some((proj, [ax, ay, aw, ah]))) = (scans, &progress.target) {
        if let Some(scan) = scans.get(proj) {
            let key = ui.make_persistent_id(("closer-wall", proj));
            let scan_ptr = std::sync::Arc::as_ptr(&scan) as usize;
            let cached: Option<(usize, egui::TextureHandle)> = ui.data(|d| d.get_temp(key));
            let tex = match cached {
                Some((k, t)) if k == scan_ptr => t,
                _ => {
                    let f = scan.photo_frame();
                    let ci = egui::ColorImage::from_rgba_unmultiplied(
                        [f.width as usize, f.height as usize],
                        &f.rgba,
                    );
                    let t = ui.ctx().load_texture(
                        "closer-wall-photo",
                        ci,
                        egui::TextureOptions::LINEAR,
                    );
                    ui.data_mut(|d| d.insert_temp(key, (scan_ptr, t.clone())));
                    t
                }
            };
            let (pw, ph) = (
                scan.photo.width.max(1) as f32,
                scan.photo.height.max(1) as f32,
            );
            let w = ui.available_width().clamp(160.0, 260.0);
            let h = (w * ph / pw).max(80.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            let target_rect = Rect::from_min_size(
                Pos2::new(
                    rect.min.x + *ax as f32 / pw * rect.width(),
                    rect.min.y + *ay as f32 / ph * rect.height(),
                ),
                egui::vec2(
                    *aw as f32 / pw * rect.width(),
                    *ah as f32 / ph * rect.height(),
                ),
            );
            painter.rect_filled(target_rect, 2.0, theme::SIGNAL.linear_multiply(0.18));
            painter.rect_stroke(
                target_rect,
                2.0,
                Stroke::new(2.0, theme::SIGNAL),
                egui::StrokeKind::Outside,
            );
            ui.add_space(4.0);
        }
    }
    ui.add_space(4.0);
    for (label, step) in &progress.items {
        ui.horizontal(|ui| {
            let state = match step {
                Step::Done(what) => what.clone(),
                Step::Now(a, b) => format!("reading: photo {} of {b}", (a + 1).min(*b)),
                Step::Waiting => "waiting".to_string(),
            };
            theme::pill(ui, label, false);
            ui.label(RichText::new(state).color(theme::MUTED));
        });
    }
    ui.add_space(4.0);
    ui.label(RichText::new(spoken(progress.left)).color(theme::MUTED));
    if progress.stopping {
        ui.label("Stopping after the place being merged.");
    } else if ui
        .button(SKIP)
        .on_hover_text("Keep the scan as it is: the places not yet read stay as the scan read them")
        .clicked()
    {
        actions.closer_skip = true;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
}

/// The checks in a window of their own, when they were asked for by hand.
pub fn window(ctx: &egui::Context, progress: &Progress, scans: &ScanStore, actions: &mut Actions) {
    let vp = ctx.content_rect();
    let w = (vp.width() - 48.0).clamp(280.0, 420.0);
    let max_h = (vp.height() - 64.0).max(220.0);
    egui::Window::new(TITLE)
        .collapsible(false)
        .resizable(false)
        .default_width(w)
        .max_width(w)
        .max_height(max_h)
        .show(ctx, |ui| show(ui, progress, Some(scans), actions));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_time_left_is_said_in_seconds_then_minutes() {
        assert_eq!(spoken(Duration::from_secs(47)), "about 47 s left");
        assert_eq!(spoken(Duration::from_secs(200)), "about 3 min 20 s left");
    }
}
