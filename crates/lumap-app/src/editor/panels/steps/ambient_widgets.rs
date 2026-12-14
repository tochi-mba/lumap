//! Ambient Widget Gallery UI and focus-map/size spot check (`ambient-widgets`).

use super::super::super::state::ambient::{Content, Put};
use super::super::super::Editor;
use super::super::super::Selection;
use eframe::egui::{self, RichText};
use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind};
use lumap_core::warp::Warp;

/// Minimum projector-space width (px) for a legible text/graphics widget.
pub const MIN_WIDGET_PROJ_W: f64 = 48.0;
/// Minimum projector-space height (px) for a legible text/graphics widget.
pub const MIN_WIDGET_PROJ_H: f64 = 32.0;

fn surface_proj_bounds(editor: &Editor, surface_id: &str) -> Result<([f64; 4], u32, u32), String> {
    let surf = editor
        .project
        .surface(surface_id)
        .ok_or_else(|| format!("Surface {surface_id:?} does not exist."))?;
    let mesh = surf
        .warp
        .tessellate(2)
        .map_err(|e| format!("Surface {surface_id:?} warp is invalid: {e}"))?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
    for p in &mesh.positions {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    let (ow, oh) = editor
        .project
        .output(&surf.output)
        .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
    Ok(([min_x, min_y, max_x, max_y], ow, oh))
}

/// Verifies `surface_id` is large enough and sharp enough in the focus map (`unread` / `Blurred`)
/// to hold a crisp Ambient widget.
pub fn check_widget_surface_spot(editor: &Editor, surface_id: &str) -> Result<(), String> {
    let surf = editor
        .project
        .surface(surface_id)
        .ok_or_else(|| format!("Surface {surface_id:?} does not exist."))?;
    let ([min_x, min_y, max_x, max_y], ow, oh) = surface_proj_bounds(editor, surface_id)?;
    let px_w = (max_x - min_x).abs() * f64::from(ow);
    let px_h = (max_y - min_y).abs() * f64::from(oh);
    if px_w < MIN_WIDGET_PROJ_W || px_h < MIN_WIDGET_PROJ_H {
        return Err(format!(
            "Surface {surface_id:?} is too small ({px_w:.0}x{px_h:.0} px; need at least {}x{} px).",
            MIN_WIDGET_PROJ_W as u32, MIN_WIDGET_PROJ_H as u32
        ));
    }

    if let Some(scan) = editor.scans.get(&surf.output) {
        let pw = f64::from(scan.corr.proj_w.max(1));
        let ph = f64::from(scan.corr.proj_h.max(1));
        let (x0, x1) = (min_x * pw, max_x * pw);
        let (y0, y1) = (min_y * ph, max_y * ph);
        let mut lit = 0usize;
        let mut band_sum = 0u64;
        let mut blurred_px = 0usize;

        for cy in 0..scan.corr.cam_h {
            for cx in 0..scan.corr.cam_w {
                let Some(p) = scan.corr.get(cx, cy) else {
                    continue;
                };
                if p.x < x0 || p.x > x1 || p.y < y0 || p.y > y1 {
                    continue;
                }
                let band = scan.corr.band((cy * scan.corr.cam_w + cx) as usize);
                lit += 1;
                band_sum += u64::from(band);
                if scan.stats.troubles.iter().any(|t| {
                    t.kind.eq_ignore_ascii_case("blurred")
                        && cx >= t.area[0]
                        && cy >= t.area[1]
                        && cx < t.area[0].saturating_add(t.area[2])
                        && cy < t.area[1].saturating_add(t.area[3])
                }) {
                    blurred_px += 1;
                }
            }
        }
        if lit > 0 {
            let mean_band = band_sum as f64 / lit as f64;
            if mean_band >= 3.0 || blurred_px * 4 >= lit {
                return Err(format!(
                    "{surface_id} is too blurry for small text: pick a sharper surface, or refocus the projector and scan again."
                ));
            }
        }
    }
    Ok(())
}

/// Cached [`check_widget_surface_spot`] keyed by `(scan_ptr, surface_id, warp)` so gallery UI
/// never scans millions of correspondence pixels every frame.
fn cached_widget_surface_spot(
    ctx: &egui::Context,
    editor: &Editor,
    surface_id: &str,
) -> Result<(), String> {
    #[derive(Clone)]
    struct CachedSpot {
        scan_ptr: usize,
        warp: Option<lumap_core::warp::WarpKind>,
        out_size: Option<(u32, u32)>,
        result: Result<(), String>,
    }

    let surf = editor.project.surface(surface_id);
    let scan_ptr = surf
        .and_then(|s| editor.scans.get(&s.output))
        .map_or(0, |sc| std::sync::Arc::as_ptr(&sc) as usize);
    let warp = surf.map(|s| s.warp.clone());
    let out_size = surf
        .and_then(|s| editor.project.output(&s.output))
        .map(|o| (o.width, o.height));
    let key = egui::Id::NULL.with(("lumap-widget-spot-check", surface_id));
    if let Some(hit) = ctx.data(|d| d.get_temp::<CachedSpot>(key)) {
        if hit.scan_ptr == scan_ptr && hit.warp == warp && hit.out_size == out_size {
            return hit.result;
        }
    }
    let result = check_widget_surface_spot(editor, surface_id);
    ctx.data_mut(|d| {
        d.insert_temp(
            key,
            CachedSpot {
                scan_ptr,
                warp,
                out_size,
                result: result.clone(),
            },
        );
    });
    result
}

/// Validates focus-map sharpness & size on `surface_id`, then adds `cfg` as an Ambient piece.
pub fn add_widget_to_surface(
    editor: &mut Editor,
    surface_id: &str,
    cfg: WidgetConfig,
) -> Result<String, String> {
    check_widget_surface_spot(editor, surface_id)?;
    let piece_id = editor.project.fresh_id(&format!("widget-{surface_id}"));
    editor.ambient_put(Put {
        id: piece_id.clone(),
        surface: surface_id.to_string(),
        content: Content::Kind(SourceKind::Widget(cfg)),
        opacity: Some(1.0),
        blend: None,
        hours: None,
        sound: None,
    })?;
    Ok(piece_id)
}

/// Renders the Widget Gallery inside the Ambient card with mini previews, local/internet badges,
/// focus-map spot status, and one-click `"Add <label>"` actions.
#[allow(clippy::too_many_lines)]
pub fn gallery_ui(ui: &mut egui::Ui, editor: &mut Editor) {
    if editor.project.surfaces.is_empty() {
        return;
    }
    let surfaces: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let default_target = match &editor.selection {
        Selection::Surface { id, .. } if surfaces.contains(id) => id.clone(),
        _ => surfaces[0].clone(),
    };
    let mut target = ui.ctx().data_mut(|d| {
        d.get_temp::<String>(ui.make_persistent_id("lumap-widget-gallery-surface"))
            .filter(|s| surfaces.contains(s))
            .unwrap_or(default_target)
    });

    egui::CollapsingHeader::new("Widget gallery")
        .default_open(false)
        .show(ui, |ui| {
            egui::ComboBox::from_label("Widget surface")
                .selected_text(&target)
                .show_ui(ui, |ui| {
                    for sid in &surfaces {
                        ui.selectable_value(&mut target, sid.clone(), sid);
                    }
                });
            let surface_state_id = ui.make_persistent_id("lumap-widget-gallery-surface");
            ui.ctx().data_mut(|d| {
                d.insert_temp(surface_state_id, target.clone());
            });

            let spot_status = cached_widget_surface_spot(ui.ctx(), editor, &target);
            if let Err(reason) = &spot_status {
                ui.colored_label(crate::theme::LIVE, reason);
            } else {
                ui.label(
                    RichText::new("Focus map check: sharp & legible for local widgets.")
                        .weak()
                        .small(),
                );
            }

            ui.add_space(4.0);
            for kind in WidgetKind::ALL {
                let cfg = WidgetConfig::preset(kind);
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        let tex_id = ui.make_persistent_id(("lumap-widget-preview", kind));
                        let cached: Option<egui::TextureHandle> =
                            ui.ctx().data(|d| d.get_temp(tex_id));
                        let tex = cached.unwrap_or_else(|| {
                            let frame = lumap_sources::widget::render_widget_frame(
                                &cfg, 160, 100, 0.0, None,
                            );
                            let img = egui::ColorImage::from_rgba_unmultiplied(
                                [frame.width as usize, frame.height as usize],
                                &frame.rgba,
                            );
                            let handle = ui.ctx().load_texture(
                                format!("widget-preview-{}", kind.label()),
                                img,
                                egui::TextureOptions::LINEAR,
                            );
                            ui.ctx().data_mut(|d| d.insert_temp(tex_id, handle.clone()));
                            handle
                        });
                        ui.add(egui::Image::new((tex.id(), egui::vec2(72.0, 45.0))));
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(kind.label());
                                let privacy = if kind.supports_internet() {
                                    "Local (optional net)"
                                } else {
                                    "Local"
                                };
                                crate::theme::pill_tone(
                                    ui,
                                    privacy,
                                    crate::theme::PillTone::Signal,
                                );
                            });
                            ui.label(RichText::new(kind.description()).weak().small());
                            let btn = ui
                                .add_enabled_ui(spot_status.is_ok(), |ui| {
                                    ui.small_button(format!("Add {}", kind.label()))
                                })
                                .inner
                                .on_disabled_hover_text(
                                    spot_status.clone().err().unwrap_or_default(),
                                );
                            if btn.clicked() {
                                match add_widget_to_surface(editor, &target, cfg) {
                                    Ok(id) => {
                                        editor.status = format!("Added {id} to {target}");
                                    }
                                    Err(err) => {
                                        editor.status = err;
                                    }
                                }
                            }
                        });
                    });
                });
            }
        });
}
