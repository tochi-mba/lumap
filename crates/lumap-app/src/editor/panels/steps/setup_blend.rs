//! Edge blending inspector and curve preview for projectors in Setup.

use super::super::super::Editor;
use super::super::{param_slider, Actions};
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::blend::BlendCurve;
use lumap_core::project::Output;

pub(super) fn edge_blending_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    output: &Output,
    _scanned: bool,
    actions: &mut Actions,
) {
    // A blend is between two projectors. With one there is nothing to suggest, and the section
    // starts folded away; it is still there for softening an edge of the picture.
    let several = editor.project.outputs.len() > 1;
    let in_use = shown_edge(&output.blend).is_some();
    ui.add_space(4.0);
    let header =
        crate::theme::SectionCollapsingHeader::new(("setup-edge-blend", id), "Edge blending")
            .default_open(several)
            .status_pill(
                if in_use { "In use" } else { "Not used" },
                if in_use {
                    crate::theme::PillTone::Signal
                } else {
                    crate::theme::PillTone::Neutral
                },
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if several {
                        blend_suggestions(ui, editor, actions);
                    } else {
                        ui.label(
                        RichText::new(
                            "Blending fades two overlapping projectors into each other. With one \
                             projector, a width here only softens that edge of the picture.",
                        )
                        .weak()
                        .small(),
                    );
                    }
                    super::super::dialogs::help_topics::card_help_button(
                        ui,
                        "Edge blending help",
                        super::super::dialogs::help_topics::CardHelp::EdgeBlending,
                        editor.show_mode,
                        !editor.open_outputs.is_empty(),
                    );
                });
                blend_edge_rows(ui, editor, id, output);
                param_slider(
                    ui,
                    editor,
                    "Blend gamma",
                    &format!("/output/{id}/blend/gamma"),
                    1.0..=3.0,
                );
                blend_curve_preview(ui, &output.blend);
            });
    super::super::with_term_description(header, "edge blending");
}

/// The two buttons that set blend widths for every projector at once.
fn blend_suggestions(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Suggest blends")
            .on_hover_text(
                "Set blend widths from overlapping projectors or 12% facing seams on adjacent displays",
            )
            .clicked()
        {
            editor.suggest_blends();
        }
        if editor.scans.ready().len() >= 2
            && ui
                .button("Use measured blends")
                .on_hover_text("Set blend widths from where scanned projectors actually overlap")
                .clicked()
        {
            actions.measured_blends = true;
        }
    });
}

/// One row per edge: how wide its blend is and which curve it fades along.
fn blend_edge_rows(ui: &mut egui::Ui, editor: &mut Editor, id: &str, output: &Output) {
    for (label, edge) in [
        ("Left", "left"),
        ("Right", "right"),
        ("Top", "top"),
        ("Bottom", "bottom"),
    ] {
        ui.horizontal_wrapped(|ui| {
            param_slider(
                ui,
                editor,
                label,
                &format!("/output/{id}/blend/{edge}/width"),
                0.0..=0.5,
            );
            let now = match edge {
                "left" => output.blend.left.curve,
                "right" => output.blend.right.curve,
                "top" => output.blend.top.curve,
                _ => output.blend.bottom.curve,
            };
            let mut curve = now;
            egui::ComboBox::from_id_salt(("curve", id, edge))
                .selected_text(curve.label())
                .show_ui(ui, |ui| {
                    for c in BlendCurve::ALL {
                        ui.selectable_value(&mut curve, c, c.label());
                    }
                })
                .response
                .widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::accesskit::Role::ComboBox,
                        true,
                        format!("Blend curve {edge}"),
                    );
                    info.current_text_value = Some(now.label().to_string());
                    info
                });
            if curve != now {
                let id = id.to_string();
                editor.edit(move |p| {
                    if let Some(o) = p.output_mut(&id) {
                        match edge {
                            "left" => o.blend.left.curve = curve,
                            "right" => o.blend.right.curve = curve,
                            "top" => o.blend.top.curve = curve,
                            _ => o.blend.bottom.curve = curve,
                        }
                    }
                });
            }
        });
    }
}

/// The edge whose curve the blend graph draws: the first one that is blended, looking right,
/// left, bottom, top.
fn shown_edge(blend: &lumap_core::blend::EdgeBlend) -> Option<(&'static str, BlendCurve)> {
    [
        ("right", blend.right),
        ("left", blend.left),
        ("bottom", blend.bottom),
        ("top", blend.top),
    ]
    .into_iter()
    .find(|(_, edge)| edge.width > 0.0)
    .map(|(name, edge)| (name, edge.curve))
}

/// The sentence under the blend graph: what its two lines are, then the curve and the gamma
/// that drew them. `edge` is the blended edge it shows, if any edge is blended.
fn blend_caption(edge: Option<&str>, curve: BlendCurve, gamma: f64) -> String {
    let settings = format!("Curve: {}. Blend gamma: {gamma:.2}.", curve.label());
    match edge {
        Some(edge) => format!(
            "Across the overlap on the {edge} edge this projector fades out while its neighbour \
             fades in, so together they stay as bright as one projector. {settings}"
        ),
        None => format!(
            "No edge is blended yet. Give an edge a width and this projector fades out across \
             it like this, while its neighbour fades in. {settings}"
        ),
    }
}

/// One line of the blend graph's legend: a stroke in the line's colour, and what the line is.
fn legend_entry(ui: &mut egui::Ui, colour: egui::Color32, text: &str) {
    ui.horizontal(|ui| {
        let (swatch, _) = ui.allocate_exact_size(egui::vec2(16.0, 10.0), Sense::hover());
        ui.painter().line_segment(
            [swatch.left_center(), swatch.right_center()],
            Stroke::new(2.0, colour),
        );
        ui.label(RichText::new(text).small());
    });
}

/// The blend graph: how brightly this projector and its neighbour shine across the overlap,
/// with a legend for the two lines, both ends named, and a caption in plain words.
fn blend_curve_preview(ui: &mut egui::Ui, blend: &lumap_core::blend::EdgeBlend) {
    let shown = shown_edge(blend);
    let active_curve = shown.map_or(blend.right.curve, |(_, curve)| curve);
    let gamma = blend.gamma.clamp(0.5, 4.0);
    let inv_gamma = 1.0 / gamma;
    legend_entry(ui, crate::theme::SIGNAL, "This projector, fading out");
    legend_entry(ui, crate::theme::TEXT, "Its neighbour, fading in");
    let w = ui.available_width().clamp(120.0, 260.0);
    let (rect, graph) = ui.allocate_exact_size(egui::vec2(w, 68.0), Sense::hover());
    graph.on_hover_text(
        "How brightly each projector shines across the strip where the two overlap. The line \
         along the top is full brightness.",
    );
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, crate::theme::INK);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );

    // The bottom strip of the frame names the two ends of the graph.
    let plot = egui::Rect::from_min_max(
        rect.min + egui::vec2(6.0, 6.0),
        rect.max - egui::vec2(6.0, 20.0),
    );
    for (at, anchor, text) in [
        (
            egui::pos2(plot.min.x, rect.max.y - 5.0),
            egui::Align2::LEFT_BOTTOM,
            "overlap starts",
        ),
        (
            egui::pos2(plot.max.x, rect.max.y - 5.0),
            egui::Align2::RIGHT_BOTTOM,
            "picture edge",
        ),
    ] {
        p.text(
            at,
            anchor,
            text,
            egui::FontId::proportional(9.5),
            crate::theme::MUTED,
        );
    }
    let steps = 24usize;
    let mut pts_a = Vec::with_capacity(steps + 1);
    let mut pts_b = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let fa = active_curve.eval(1.0 - t).powf(inv_gamma) as f32;
        let fb = active_curve.eval(t).powf(inv_gamma) as f32;
        let x = plot.min.x + plot.width() * t as f32;
        pts_a.push(egui::pos2(
            x,
            plot.max.y - plot.height() * fa.clamp(0.0, 1.0),
        ));
        pts_b.push(egui::pos2(
            x,
            plot.max.y - plot.height() * fb.clamp(0.0, 1.0),
        ));
    }
    p.line_segment(
        [plot.left_top(), plot.right_top()],
        Stroke::new(1.0, crate::theme::LINE),
    );
    p.add(egui::Shape::line(
        pts_a,
        Stroke::new(1.5, crate::theme::SIGNAL),
    ));
    p.add(egui::Shape::line(
        pts_b,
        Stroke::new(1.5, crate::theme::TEXT),
    ));
    ui.label(
        RichText::new(blend_caption(
            shown.map(|(edge, _)| edge),
            active_curve,
            gamma,
        ))
        .weak()
        .small(),
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_blend_graph_says_what_it_shows_in_plain_words() {
        let mut blend = lumap_core::blend::EdgeBlend::none();
        assert_eq!(shown_edge(&blend), None);
        assert_eq!(
            blend_caption(None, BlendCurve::Smooth, 2.2),
            "No edge is blended yet. Give an edge a width and this projector fades out across \
             it like this, while its neighbour fades in. Curve: Smooth. Blend gamma: 2.20."
        );
        blend.top.width = 0.1;
        blend.top.curve = BlendCurve::Linear;
        assert_eq!(shown_edge(&blend), Some(("top", BlendCurve::Linear)));
        // The right edge is looked at first.
        blend.right.width = 0.12;
        blend.right.curve = BlendCurve::Cosine;
        assert_eq!(shown_edge(&blend), Some(("right", BlendCurve::Cosine)));
        assert_eq!(
            blend_caption(Some("right"), BlendCurve::Cosine, 1.8),
            "Across the overlap on the right edge this projector fades out while its neighbour \
             fades in, so together they stay as bright as one projector. Curve: Soft. Blend \
             gamma: 1.80."
        );
    }
}
