//! Physical room features discovered by calibration scans, rendered in Step 3 Content
//! as snap targets with live canvas hover highlights and single-undo `"Put light here"` creation.

use super::super::super::canvas::CanvasState;
use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_vision::room_features::{FeatureKind, RoomFeature};

/// A room feature's name as people say it: "Ledge 2 on left", not "ledge-2".
#[must_use]
pub fn friendly_name(feature: &RoomFeature, projector: &str) -> String {
    let kind = match feature.kind {
        FeatureKind::Clutter => "Clutter",
        other => other.label(),
    };
    let number = feature
        .id
        .rsplit('-')
        .next()
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    match number {
        Some(n) => format!("{kind} {n} on {projector}"),
        None => format!("{kind} on {projector}"),
    }
}

/// Physical room features (ledges, lips, corners, clutter) extracted from ready scans, shown
/// as snap targets and `"Put light here"` shortcuts in the Content library.
/// Returns `true` when at least one matching feature row was drawn.
pub fn section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    query: &str,
) -> bool {
    let features: Vec<(String, RoomFeature)> = editor
        .scans
        .ready()
        .into_iter()
        .flat_map(|scan| {
            let proj = scan.projector.clone();
            scan.features
                .iter()
                .filter(|f| super::content::matches_query(query, &friendly_name(f, &proj), &f.id))
                .cloned()
                .map(|f| (proj.clone(), f))
                .collect::<Vec<_>>()
        })
        .collect();
    if features.is_empty() {
        return false;
    }
    crate::theme::section_header(ui, &format!("Room features ({})", features.len()));
    ui.label(
        RichText::new(
            "Scanned ledges, lips, corners, and keep-dark clutter areas usable as snap targets.",
        )
        .weak()
        .small(),
    );
    let mut put_light: Option<(String, RoomFeature)> = None;
    let total = features.len();
    let max_inline = 8usize;
    let mut draw_rows = |ui: &mut egui::Ui, items: &[(String, RoomFeature)]| {
        for (proj, feat) in items {
            let resp = ui
                .horizontal_wrapped(|ui| {
                    ui.label(RichText::new(friendly_name(feat, proj)).small())
                        .on_hover_text(format!("{} ({})", feat.kind.label(), feat.id));
                    if feat.keep_dark {
                        crate::theme::pill(ui, "keep dark", false);
                    } else if ui.small_button("Put light here").clicked() {
                        put_light = Some((proj.clone(), feat.clone()));
                    }
                })
                .response;
            if resp.hovered() || ui.rect_contains_pointer(resp.rect) {
                canvas.hovered_feature = Some(feat.id.clone());
            }
        }
    };
    if total <= max_inline {
        draw_rows(ui, &features);
    } else {
        draw_rows(ui, &features[..max_inline]);
        egui::CollapsingHeader::new(format!("{} more room features", total - max_inline))
            .id_salt("lumap-room-features-more")
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("lumap-room-features-scroll")
                    .max_height(180.0)
                    .show(ui, |ui| {
                        draw_rows(ui, &features[max_inline..]);
                    });
            });
    }
    if let Some((proj, feat)) = put_light {
        editor.yield_stage_for_content(&feat.id);
        if let Some(corners) = feature_quad(&feat.outline) {
            match editor.put_light_on_feature(&proj, &feat.id, corners) {
                Ok(_) => {
                    editor.status = format!("Put light on {}", friendly_name(&feat, &proj));
                }
                Err(why) => {
                    editor.problem(why);
                }
            }
        }
    }
    ui.add_space(4.0);
    true
}

/// Computes a 4-corner normalized quad from a feature contour, preserving exact 4-corner quads
/// and fitting an axis-aligned bounding quad across every vertex for polygons with >4 points.
#[must_use]
pub fn feature_quad(outline: &[lumap_core::geom::Vec2]) -> Option<[[f64; 2]; 4]> {
    if outline.len() == 4 {
        let mut pts = [[0.0_f64; 2]; 4];
        for (dst, src) in pts.iter_mut().zip(outline.iter()) {
            *dst = [src.x.clamp(0.0, 1.0), src.y.clamp(0.0, 1.0)];
        }
        return Some(pts);
    }
    if outline.is_empty() {
        return None;
    }
    let (mut x0, mut y0) = (1.0_f64, 1.0_f64);
    let (mut x1, mut y1) = (0.0_f64, 0.0_f64);
    for p in outline {
        x0 = x0.min(p.x).clamp(0.0, 1.0);
        y0 = y0.min(p.y).clamp(0.0, 1.0);
        x1 = x1.max(p.x).clamp(0.0, 1.0);
        y1 = y1.max(p.y).clamp(0.0, 1.0);
    }
    Some([[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
}

/// Cached Step 3 hint highlighting the cleanest scanned surface for text or a clock widget.
pub(super) fn best_text_hint(ui: &mut egui::Ui, editor: &mut Editor) {
    #[derive(Clone)]
    struct CachedBest {
        scan_ptrs: Vec<(String, usize)>,
        surface_sig: Vec<(String, String, bool, lumap_core::warp::WarpKind)>,
        best: Option<crate::editor::scan::surface::TextRank>,
    }

    if editor.project.surfaces.is_empty() {
        return;
    }
    let scan_ptrs: Vec<(String, usize)> = editor
        .scans
        .ready()
        .into_iter()
        .map(|s| (s.projector.clone(), std::sync::Arc::as_ptr(&s) as usize))
        .collect();
    if scan_ptrs.is_empty() {
        return;
    }
    let surface_sig: Vec<_> = editor
        .project
        .surfaces
        .iter()
        .map(|s| (s.id.clone(), s.output.clone(), s.visible, s.warp.clone()))
        .collect();
    let cache_id = egui::Id::NULL.with("lumap-best-text-rank-cache");
    let cached = ui.ctx().data(|d| d.get_temp::<CachedBest>(cache_id));
    let best = match cached {
        Some(hit) if hit.scan_ptrs == scan_ptrs && hit.surface_sig == surface_sig => hit.best,
        _ => {
            let ranked = crate::editor::scan::surface::rank_surfaces_for_text(
                &editor.scans,
                &editor.project.surfaces,
            );
            let best = ranked
                .into_iter()
                .next()
                .filter(|r| !r.washed && r.score >= 0.45);
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    cache_id,
                    CachedBest {
                        scan_ptrs,
                        surface_sig,
                        best: best.clone(),
                    },
                );
            });
            best
        }
    };
    let Some(best) = best else {
        return;
    };
    let selected_already = matches!(
        &editor.selection,
        super::super::super::Selection::Surface { id, .. } if id == &best.surface_id
    );
    let label = format!("Best for clock/text: {}", best.surface_id);
    let color = if selected_already {
        crate::theme::SIGNAL
    } else {
        crate::theme::MUTED
    };
    if ui
        .add(egui::Button::new(RichText::new(label).color(color).small()).frame(false))
        .on_hover_text(format!(
            "{} · click to select {} for clocks, lyrics, or labels",
            best.reason, best.surface_id
        ))
        .clicked()
    {
        editor.selection = super::super::super::Selection::Surface {
            id: best.surface_id,
            mask: None,
        };
        editor.extra_selected.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{friendly_name, FeatureKind, RoomFeature};

    fn feature(id: &str, kind: FeatureKind) -> RoomFeature {
        RoomFeature {
            id: id.into(),
            kind,
            outline: Vec::new(),
            normal: [0.0, -1.0],
            keep_dark: kind == FeatureKind::Clutter,
            score: 1.0,
        }
    }

    #[test]
    fn room_features_are_named_the_way_people_say_them() {
        assert_eq!(
            friendly_name(&feature("ledge-2", FeatureKind::Ledge), "left"),
            "Ledge 2 on left"
        );
        assert_eq!(
            friendly_name(&feature("clutter-1", FeatureKind::Clutter), "right"),
            "Clutter 1 on right"
        );
        assert_eq!(
            friendly_name(&feature("corner", FeatureKind::Corner), "left"),
            "Corner on left"
        );
    }
}
