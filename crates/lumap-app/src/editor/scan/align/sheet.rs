//! The alignment sheet: the check's result over the camera's photo, every side coloured by
//! whether it is within the tolerance and labelled with its offset, and the buttons that apply
//! the corrections and check again. Also the buttons that start a check, for the inspector.

use super::{Align, Ask, Report, AUTO_ROUNDS};
use crate::editor::panels::Actions;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::geom::Vec2;
use lumap_vision::align::Check;
use lumap_vision::proven_score::{
    LineStyle, ProvenBreakdown, ProvenReport, ScoredSide, SideVerdict, LOOK_CLOSER_BUTTON,
};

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
        photo(ui, align);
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
    let proven = report.proven_with(align.scale_mm_per_px, align.stale_after_bump);
    summary(
        ui,
        report,
        &proven,
        &align.history,
        align.stale_after_bump,
        actions,
    );
    ui.add_space(6.0);
    sides(ui, report, &proven, align.stale_after_bump);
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

/// One plain-English line on how much of the map is proven, with expert counts under Details.
fn summary(
    ui: &mut egui::Ui,
    report: &Report,
    proven: &ProvenReport,
    history: &[f64],
    stale: bool,
    actions: &mut Actions,
) {
    let head = proven.headline();
    let head_color = if stale {
        theme::MUTED
    } else {
        ui.visuals().text_color()
    };
    let head_label =
        ui.add(egui::Label::new(RichText::new(&head).strong().color(head_color)).wrap());
    head_label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &head));
    if !stale
        && (proven.unsure_count > 0 || proven.proven_count == 0)
        && ui
            .button(LOOK_CLOSER_BUTTON)
            .on_hover_text("Check these outlines again to prove any unsure sides.")
            .clicked()
    {
        actions.align = Some(Ask::Again);
    }
    if report.applied {
        ui.label(
            RichText::new("Corrections applied: check again to see where the lines land now.")
                .color(theme::MUTED),
        );
    }
    let breakdown = ProvenBreakdown::from_report(proven);
    ui.collapsing("Details", |ui| {
        ui.label(breakdown.format_expert_counts());
        let goal_line = match proven.scale_mm_per_px {
            Some(scale) if scale.is_finite() && scale > 0.0 => format!(
                "Within {:.1} camera pixels ({:.1} mm).",
                proven.goal_px,
                proven.goal_px * scale
            ),
            _ => format!("Within {:.1} camera pixels.", proven.goal_px),
        };
        ui.label(RichText::new(goal_line).color(theme::MUTED));
        if history.len() > 1 {
            let rounds: Vec<String> = history.iter().map(|w| format!("{w:.1}")).collect();
            ui.label(
                RichText::new(format!("Worst side by round: {} px.", rounds.join(", ")))
                    .color(theme::MUTED),
            );
        }
        for s in &proven.sides {
            ui.label(
                RichText::new(format!(
                    "{}: {:.0}% likely, miss {:.1} px, err {:.2} px",
                    s.accessible_label,
                    s.prob_within * 100.0,
                    s.mean_miss_px,
                    s.max_sigma_px
                ))
                .small()
                .color(theme::MUTED),
            );
        }
    });
}

/// The colour a side is drawn in, greyed out when movement invalidated the check.
fn verdict_colour(verdict: SideVerdict, stale: bool) -> Color32 {
    if stale {
        return theme::MUTED;
    }
    match verdict {
        SideVerdict::Proven => theme::SIGNAL,
        SideVerdict::Close => theme::WARNING,
        SideVerdict::Unsure(_) => theme::LIVE,
        SideVerdict::Hidden => theme::MUTED,
    }
}

/// Single verdict word plus short reason when unsure.
fn verdict_text(verdict: SideVerdict) -> String {
    match verdict {
        SideVerdict::Proven => "Proven".into(),
        SideVerdict::Close => "Close".into(),
        SideVerdict::Unsure(why) => format!("Unsure ({})", why.plain()),
        SideVerdict::Hidden => "Hidden".into(),
    }
}

/// Flat index into `proven.sides` matching `(surface_idx, check_idx)`.
fn side_offset(report: &Report, surface_idx: usize, check_idx: usize) -> usize {
    let mut base = 0usize;
    for s in report.surfaces.iter().take(surface_idx) {
        base += if s.skipped.is_some() {
            1
        } else {
            s.checks.len()
        };
    }
    base + check_idx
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
#[allow(
    clippy::too_many_lines,
    reason = "draws alignment photo overlay and controls"
)]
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
    let proven = report.proven_with(align.scale_mm_per_px, align.stale_after_bump);
    let stale = align.stale_after_bump;
    for (s_idx, s) in report.surfaces.iter().enumerate() {
        if &s.projector != projector || s.skipped.is_some() {
            continue;
        }
        for (c_idx, check) in s.checks.iter().enumerate() {
            let points: Vec<egui::Pos2> = check.cam.iter().map(|c| at(*c)).collect();
            if points.len() < 2 {
                continue;
            }
            let Some(scored) = proven.sides.get(side_offset(report, s_idx, c_idx)) else {
                continue;
            };
            let colour = verdict_colour(scored.verdict, stale);
            let stroke = Stroke::new(2.0, colour);
            match scored.verdict.line_style() {
                LineStyle::Solid => {
                    painter.add(egui::Shape::line(points.clone(), stroke));
                }
                LineStyle::Dashed => {
                    painter.extend(egui::Shape::dashed_line(&points, stroke, 8.0, 5.0));
                }
                LineStyle::Dotted => {
                    painter.extend(egui::Shape::dashed_line(&points, stroke, 2.0, 4.0));
                }
                LineStyle::None => continue,
            }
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

/// Every side, in words, with non-colour verdict state and accessible label.
fn sides(ui: &mut egui::Ui, report: &Report, proven: &ProvenReport, stale: bool) {
    egui::ScrollArea::vertical()
        .max_height(220.0)
        .id_salt("align-sides")
        .show(ui, |ui| {
            egui::Grid::new("align-sides-grid")
                .num_columns(3)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for (s_idx, s) in report.surfaces.iter().enumerate() {
                        if let Some(why) = &s.skipped {
                            ui.label(&s.id);
                            ui.label("");
                            let status = ui.label(
                                RichText::new(format!("not checked: {why}")).color(theme::MUTED),
                            );
                            if let Some(scored) = proven.sides.get(side_offset(report, s_idx, 0)) {
                                row_a11y(&status, scored);
                            }
                            ui.end_row();
                            continue;
                        }
                        let names = s.side_names();
                        for (c_idx, check) in s.checks.iter().enumerate() {
                            let scored = proven.sides.get(side_offset(report, s_idx, c_idx));
                            ui.label(if c_idx == 0 { s.id.as_str() } else { "" });
                            ui.label(names.get(c_idx).map_or("", String::as_str));
                            let text = scored.map_or_else(
                                || offset_text(check),
                                |sc| {
                                    format!("{} - {}", verdict_text(sc.verdict), offset_text(check))
                                },
                            );
                            let col =
                                scored.map_or(theme::MUTED, |sc| verdict_colour(sc.verdict, stale));
                            let status = ui.label(RichText::new(text).color(col));
                            if let Some(sc) = scored {
                                row_a11y(&status, sc);
                            }
                            ui.end_row();
                        }
                    }
                });
        });
}

fn row_a11y(resp: &egui::Response, scored: &ScoredSide) {
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, &scored.accessible_label)
    });
}
