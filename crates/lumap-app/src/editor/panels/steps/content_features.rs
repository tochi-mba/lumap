//! Physical room features discovered by calibration scans, rendered in Step 3 Content
//! as snap targets with live canvas hover highlights and single-undo `"Put light here"` creation.

use super::super::super::canvas::CanvasState;
use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_vision::room_features::RoomFeature;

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
                .filter(|f| super::content::matches_query(query, &f.id, f.kind.label()))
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
                    ui.label(RichText::new(format!("{} · {}", feat.kind.label(), feat.id)).small());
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
        if let Some(corners) = feature_quad(&feat.outline) {
            match editor.put_light_on_feature(&proj, &feat.id, corners) {
                Ok(_) => {
                    editor.status = format!("Put light on {} ({})", feat.id, feat.kind.label());
                }
                Err(why) => {
                    editor.status = why;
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
