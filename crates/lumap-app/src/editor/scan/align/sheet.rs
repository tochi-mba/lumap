//! The alignment sheet: the check's result over the camera's photo, every side coloured by
//! whether it is within the tolerance and labelled with its offset, and the buttons that apply
//! the corrections and check again. Also the buttons that start a check, for the inspector.

use super::{Align, Ask, Report, AUTO_ROUNDS};
use crate::editor::panels::Actions;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::geom::Vec2;
use lumap_vision::align::Check;

/// The widest the photo is drawn.
const PHOTO_WIDTH: f32 = 640.0;

/// The button that checks one surface, in its inspector. It is the only alignment check there:
/// the outline goes up on the wall, the camera photographs it, and the sheet says how far each
/// side is from the real edge and offers the corrections.
pub const CHECK_ONE: &str = "Check alignment";

/// Why the sheet's buttons are greyed out while the camera is at work.
const CHECK_RUNNING: &str = "A check is running: wait for its result.";

/// Why there is nothing to apply.
const NOTHING_TO_APPLY: &str =
    "Nothing to apply: the corrections are already in, or no side could be measured.";

/// The button that checks every surface, or the one surface `surface`.
pub fn start_button(ui: &mut egui::Ui, actions: &mut Actions, surface: Option<&str>) {
    let (label, hint, surfaces) = match surface {
        Some(id) => (
            CHECK_ONE,
            "Project this surface's outline on the wall, photograph it, and measure how far each \
             side is from the real edge. The result offers the corrections.",
            vec![id.to_string()],
        ),
        None => (
            "Check alignment of all surfaces",
            "Project every surface's outline, photograph it, and measure how far each side is \
             from the real edge",
            Vec::new(),
        ),
    };
    if ui.button(label).on_hover_text(hint).clicked() {
        actions.align = Some(Ask::Start {
            surfaces,
            auto: false,
        });
    }
}

/// The sheet, while it is up.
pub fn sheet(ctx: &egui::Context, align: &mut Align, actions: &mut Actions) {
    if !align.open {
        return;
    }
    let mut open = true;
    let vp = ctx.content_rect();
    let w = (vp.width() - 48.0).clamp(300.0, PHOTO_WIDTH + 24.0);
    let max_h = (vp.height() - 64.0).max(220.0);
    egui::Window::new("Alignment check")
        .open(&mut open)
        .default_width(w)
        .max_width(w)
        .max_height(max_h)
        .resizable(true)
        .collapsible(false)
        .show(ctx, |ui| body(ui, align, actions));
    if !open {
        actions.align = Some(if align.busy() {
            Ask::Cancel
        } else {
            Ask::Close
        });
    }
}

fn body(ui: &mut egui::Ui, align: &mut Align, actions: &mut Actions) {
    if let Some(run) = &align.run {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(run.progress());
        });
        if align.auto_left > 0 {
            ui.label(
                RichText::new(format!(
                    "Auto: round {} of at most {}.",
                    align.round,
                    AUTO_ROUNDS + 1
                ))
                .color(theme::MUTED),
            );
        }
        if ui.button("Stop the alignment check").clicked() {
            actions.align = Some(Ask::Cancel);
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    if let Some(e) = &align.error {
        ui.label(RichText::new(e).color(theme::LIVE));
    }
    if align.report.is_some() {
        theme::sheet_words(ui, 70.0, |ui| found(ui, align));
    }
    let Some(report) = &align.report else {
        if align.run.is_none() {
            ui.horizontal_wrapped(|ui| {
                if align.error.is_some() && ui.button("Check again").clicked() {
                    actions.align = Some(Ask::Again);
                }
                if ui.button("Close alignment check").clicked() {
                    actions.align = Some(Ask::Close);
                }
            });
        }
        return;
    };
    ui.add_space(8.0);
    let idle = align.run.is_none();
    ui.horizontal_wrapped(|ui| {
        let apply = idle && report.can_apply();
        if ui
            .add_enabled(apply, egui::Button::new("Apply corrections"))
            .on_hover_text("Move the corners by what was measured, as one undo step")
            .on_disabled_hover_text(if idle {
                NOTHING_TO_APPLY
            } else {
                CHECK_RUNNING
            })
            .clicked()
        {
            actions.align = Some(Ask::Apply);
        }
        if ui
            .add_enabled(idle, egui::Button::new("Check again"))
            .on_disabled_hover_text(CHECK_RUNNING)
            .clicked()
        {
            actions.align = Some(Ask::Again);
        }
        if ui
            .add_enabled(
                apply && !report.aligned(),
                egui::Button::new("Apply and check until aligned"),
            )
            .on_hover_text(format!(
                "Apply, check again, and repeat until every side is within the tolerance \
                 ({AUTO_ROUNDS} rounds at most)"
            ))
            .on_disabled_hover_text(if !idle {
                CHECK_RUNNING
            } else if report.aligned() {
                "Every side is already within the tolerance."
            } else {
                NOTHING_TO_APPLY
            })
            .clicked()
        {
            actions.align = Some(Ask::Auto);
        }
        if idle && ui.button("Close alignment check").clicked() {
            actions.align = Some(Ask::Close);
        }
    });
}

/// The photo and what was measured on it.
fn found(ui: &mut egui::Ui, align: &mut Align) {
    photo(ui, align);
    if let Some(report) = &align.report {
        summary(ui, report, &align.history);
        ui.add_space(6.0);
        sides(ui, report);
    }
}

/// One line on how it went.
fn summary(ui: &mut egui::Ui, report: &Report, history: &[f64]) {
    let t = report.tally();
    let head = if report.aligned() && t.unmeasured == 0 {
        format!("Every side is within {:.1} px.", report.tolerance)
    } else {
        format!(
            "{} within {:.1} px, {} off, {} not measured.",
            t.within, report.tolerance, t.off, t.unmeasured
        )
    };
    ui.label(RichText::new(head).strong());
    if history.len() > 1 {
        let rounds: Vec<String> = history.iter().map(|w| format!("{w:.1}")).collect();
        ui.label(
            RichText::new(format!("Worst side by round: {} px.", rounds.join(", ")))
                .color(theme::MUTED),
        );
    }
    if report.applied {
        ui.label(
            RichText::new("Corrections applied: check again to see where the lines land now.")
                .color(theme::MUTED),
        );
    }
}

/// The colour a side is drawn in.
fn colour(check: &Check, tolerance: f64) -> Color32 {
    match check.within(tolerance) {
        Some(true) => theme::SIGNAL,
        Some(false) => theme::LIVE,
        None => theme::MUTED,
    }
}

/// A side's offset, or why it has none, in a few words.
fn offset_text(check: &Check) -> String {
    match (check.reading(), check.why()) {
        (Some(r), _) => match r.ends {
            Some((a, b)) if (a - b).abs() >= 0.05 => format!("{a:+.1} / {b:+.1} px"),
            _ => format!("{:+.1} px", r.median),
        },
        (None, Some(why)) => format!("not measured: {}", why.text()),
        (None, None) => "not measured".into(),
    }
}

/// The photo of the wall chosen, with the sides drawn over it.
fn photo(ui: &mut egui::Ui, align: &mut Align) {
    let Some(report) = &align.report else { return };
    if report.photos.is_empty() {
        return;
    }
    if report.photos.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for (i, (id, _)) in report.photos.iter().enumerate() {
                if theme::choice(ui, align.shown == i, format!("Photo of {id}")).clicked() {
                    align.shown = i;
                }
            }
        });
    }
    let shown = align.shown.min(report.photos.len() - 1);
    let (projector, picture) = &report.photos[shown];
    if align.textures.len() != report.photos.len() {
        align.textures = report
            .photos
            .iter()
            .map(|(id, p)| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [p.width as usize, p.height as usize],
                    &p.data,
                );
                let name = format!("align-photo-{id}");
                let tex = ui
                    .ctx()
                    .load_texture(name, image, egui::TextureOptions::LINEAR);
                (id.clone(), tex)
            })
            .collect();
    }
    let Some((_, tex)) = align.textures.get(shown) else {
        return;
    };
    let (w, h) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
    let width = ui.available_width().clamp(200.0, PHOTO_WIDTH);
    let size = egui::vec2(width, width * h / w);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Image,
            true,
            format!("Alignment photo of {projector}"),
        )
    });
    let painter = ui.painter_at(rect);
    painter.image(
        tex.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let at = |c: Vec2| {
        egui::pos2(
            rect.min.x + c.x as f32 / w * rect.width(),
            rect.min.y + c.y as f32 / h * rect.height(),
        )
    };
    for s in report.surfaces.iter().filter(|s| &s.projector == projector) {
        for check in &s.checks {
            let points: Vec<egui::Pos2> = check.cam.iter().map(|c| at(*c)).collect();
            if points.len() < 2 {
                continue;
            }
            let colour = colour(check, report.tolerance);
            painter.add(egui::Shape::line(points.clone(), Stroke::new(2.0, colour)));
            let label = match check.reading() {
                Some(r) => format!("{:+.1}", r.worst.copysign(r.median)),
                None => "?".into(),
            };
            let mid = points[points.len() / 2];
            painter.text(
                mid + egui::vec2(4.0, -4.0),
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                colour,
            );
        }
    }
}

/// Every side, in words.
fn sides(ui: &mut egui::Ui, report: &Report) {
    egui::ScrollArea::vertical()
        .max_height(220.0)
        .id_salt("align-sides")
        .show(ui, |ui| {
            egui::Grid::new("align-sides-grid")
                .num_columns(3)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for s in &report.surfaces {
                        if let Some(why) = &s.skipped {
                            ui.label(&s.id);
                            ui.label("");
                            ui.label(
                                RichText::new(format!("not checked: {why}")).color(theme::MUTED),
                            );
                            ui.end_row();
                            continue;
                        }
                        let names = s.side_names();
                        for (i, check) in s.checks.iter().enumerate() {
                            ui.label(if i == 0 { s.id.as_str() } else { "" });
                            ui.label(names.get(i).map_or("", String::as_str));
                            ui.label(
                                RichText::new(offset_text(check))
                                    .color(colour(check, report.tolerance)),
                            );
                            ui.end_row();
                        }
                    }
                });
        });
}
