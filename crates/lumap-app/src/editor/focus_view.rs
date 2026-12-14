//! Seeing the projector's focus while designing: the Focus map and Simulate room optics
//! toggles of the canvas toolbar's Overlays menu.
//!
//! The scan measures how sharp the projector's picture is across the room (`sharp.png`, see
//! [`lumap_vision::focus`]); [`lumap_vision::focus::field`] turns that into a blur radius in
//! projector pixels over the projector's picture. The **Focus map** lays it over the canvas as
//! a heat layer (clean where sharp, the signal colour where soft, the live colour where
//! blurred, neutral where the scan read nothing) with a legend and the blur under the pointer.
//! **Simulate room optics** draws the canvas and stage previews blurred by it, on the GPU
//! ([`lumap_render::focus::gpu::FocusBlur`]). Neither ever reaches a projector's window: the
//! windows draw through [`super::outputs::paint_scene`] alone. Off, they cost nothing.

use super::scan::ScanData;
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use lumap_render::focus::gpu::FocusBlur;
use lumap_render::gpu::{GpuRenderer, COMPOSITE_FORMAT};
use lumap_render::Scene;
use lumap_vision::focus::{self, Band, BlurField, RoomOptics};
use std::collections::HashMap;
use std::sync::Arc;

/// Cells across a projector's blur field: fine enough to follow a box's edge on the wall,
/// coarse enough to make in a moment.
const CELLS: u32 = 160;

/// The one name of the room simulation. The Overlays checkbox, its tooltip, the pill on the
/// canvas and the command palette all say it, so it reads as one thing wherever it shows.
pub const SIMULATE: &str = "Simulate room optics";

/// What the pill on the canvas says while the simulation is drawing. Not the bare name, so
/// the checkbox is still the only control called that.
pub const SIMULATE_PILL: &str = "Simulate room optics: on";

/// The checkbox's tooltip.
pub const SIMULATE_HINT: &str = "Simulate room optics draws the picture the way the room will \
     really show it: soft where the projector is out of focus, shadowed behind objects and \
     faded by room light. Only this preview changes; the projectors stay sharp.";

/// The two toggles and what they keep.
#[derive(Default)]
pub struct FocusView {
    /// Lay the measured focus over the canvas.
    pub map: bool,
    /// Automatically simulate the room's blur, cast shadows, and ambient light in previews.
    pub preview: bool,
    /// Temporarily pause simulation when Eco / Power Saver pauses heavy previews.
    pub pause_simulation: bool,
    /// The blur reading under the pointer last frame ("12 px blur: soft: no fine text"), for
    /// the lab and the tests.
    pub hover: Option<String>,
    /// Each projector's blur field, keyed by the scan it came from; `None` for a scan that did
    /// not measure focus.
    fields: HashMap<String, (usize, Option<Arc<BlurField>>)>,
    /// Measured room optics per projector (blur, shadow attenuation, ambient washout) and cached `has_effect`.
    optics: HashMap<String, (usize, Arc<RoomOptics>, bool)>,
    /// The heat layer's texture, keyed by the field it shows.
    heat: Option<(usize, egui::TextureHandle)>,
}

impl FocusView {
    fn optics_cached(&mut self, scan: &Arc<ScanData>) -> (Arc<RoomOptics>, bool) {
        let key = Arc::as_ptr(scan) as usize;
        if let Some((k, o, has_effect)) = self.optics.get(&scan.projector) {
            if *k == key {
                return (Arc::clone(o), *has_effect);
            }
        }
        let o = Arc::new(focus::room_optics(
            &scan.sharp,
            &scan.map,
            &scan.white,
            &scan.black,
            CELLS,
        ));
        let has_effect = o.has_effect();
        self.optics
            .insert(scan.projector.clone(), (key, Arc::clone(&o), has_effect));
        (o, has_effect)
    }

    /// Measured room optics for `scan`, cached per scan instance.
    pub fn optics(&mut self, scan: &Arc<ScanData>) -> Arc<RoomOptics> {
        self.optics_cached(scan).0
    }

    /// The blur field of `scan`'s projector, made once per scan; `None` when the scan did not
    /// measure focus.
    pub fn field(&mut self, scan: &Arc<ScanData>) -> Option<Arc<BlurField>> {
        let key = Arc::as_ptr(scan) as usize;
        if let Some((k, f)) = self.fields.get(&scan.projector) {
            if *k == key {
                return f.clone();
            }
        }
        let optics = self.optics(scan);
        let f = (scan.sharp.width > 0 && optics.blur.any()).then(|| Arc::new(optics.blur.clone()));
        self.fields.insert(scan.projector.clone(), (key, f.clone()));
        f
    }

    /// Whether either view is on, for the lab.
    pub fn state(&self) -> serde_json::Value {
        serde_json::json!({ "map": self.map, "preview": self.preview, "hover": self.hover })
    }
}

/// Draws `scene` into `rect` like [`super::outputs::paint_scene`], simulating the scan's blur,
/// cast shadows, and ambient washout when Simulate room optics is on. Only for previews in the
/// editor.
pub fn paint_scene(
    ui: &egui::Ui,
    rect: Rect,
    key: String,
    scene: Arc<Scene>,
    format: wgpu::TextureFormat,
    view: &mut FocusView,
    scan: Option<&Arc<ScanData>>,
) {
    let simulated = if view.preview && !view.pause_simulation {
        scan
    } else {
        None
    };
    let Some((scan, optics)) = simulated.and_then(|s| {
        let (o, has_effect) = view.optics_cached(s);
        has_effect.then_some((s, o))
    }) else {
        super::outputs::paint_scene(ui, rect, key, scene, format);
        return;
    };
    let ppp = ui.ctx().pixels_per_point();
    let max_w = scene.width.max(1);
    let max_h = scene.height.max(1);
    let bucket = |px: f32, max_v: u32| -> u32 {
        let v = (px.round().max(1.0) as u32).min(max_v);
        if key.starts_with("output:") {
            v
        } else {
            v.saturating_add(63)
                .checked_div(64)
                .unwrap_or(1)
                .saturating_mul(64)
                .clamp(1, max_v)
        }
    };
    let size = [
        bucket(rect.width() * ppp, max_w),
        bucket(rect.height() * ppp, max_h),
    ];
    let scale = size[0] as f32 / scan.map.proj_w.max(1) as f32;
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
        rect,
        FocusPaint {
            key: format!("focus:{key}"),
            scene,
            optics,
            size,
            scale,
            format,
        },
    ));
}

/// Paints a scene through [`RoomOptics`]: blur, shadow transmission, and ambient washout.
struct FocusPaint {
    key: String,
    scene: Arc<Scene>,
    optics: Arc<RoomOptics>,
    size: [u32; 2],
    scale: f32,
    format: wgpu::TextureFormat,
}

impl CallbackTrait for FocusPaint {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if resources.get::<GpuRenderer>().is_none() {
            return Vec::new();
        }
        if resources.get::<FocusBlur>().is_none() {
            resources.insert(FocusBlur::new(device.clone(), queue.clone()));
        }
        let [w, h] = self.size;
        let Some(target) = resources
            .get_mut::<FocusBlur>()
            .map(|b| b.prepare_optics(&self.key, w, h, &self.optics, self.scale, self.format))
        else {
            return Vec::new();
        };
        if let Some(renderer) = resources.get_mut::<GpuRenderer>() {
            renderer.prepare(&self.key, &self.scene, w, h, COMPOSITE_FORMAT, encoder);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lumap focus picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            renderer.paint(&self.key, COMPOSITE_FORMAT, &mut pass);
        }
        if let Some(blur) = resources.get::<FocusBlur>() {
            blur.reduce(&self.key, encoder);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(blur) = resources.get::<FocusBlur>() {
            blur.paint(&self.key, self.format, pass);
        }
    }
}

/// The heat layer's colour for a cell, unmultiplied: clear where sharp, the signal colour
/// deepening through soft, the live colour through blurred, neutral where unread.
pub fn heat(px: Option<f32>) -> [u8; 4] {
    let tint = |c: Color32, a: f64| [c.r(), c.g(), c.b(), a.round().clamp(0.0, 255.0) as u8];
    let Some(px) = px.map(f64::from) else {
        return tint(theme::MUTED, 110.0);
    };
    let (soft, blurred) = (focus::soft_px(), focus::blurred_px());
    match Band::of(px) {
        Band::Sharp => [0; 4],
        Band::Soft => tint(theme::SIGNAL, 60.0 + 90.0 * (px - soft) / (blurred - soft)),
        Band::Blurred => tint(theme::LIVE, 130.0 + 80.0 * (px / blurred - 1.0).min(1.0)),
    }
}

/// [`heat`] as a colour to paint with.
fn colour(px: Option<f32>) -> Color32 {
    let [r, g, b, a] = heat(px);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// What the pointer is over: "12 px blur: soft: no fine text", or that the scan did not read it.
pub fn reading(px: Option<f32>) -> String {
    match px {
        Some(px) => format!("{:.0} px blur: {}", px, Band::of(f64::from(px)).say()),
        None => "not read by the scan".into(),
    }
}

/// The Focus map over the canvas: the heat layer on `rect` (the projector's picture), its
/// legend in the corner of `clip`, and the blur under the pointer.
pub fn overlay(ui: &egui::Ui, rect: Rect, clip: Rect, view: &mut FocusView, scan: &Arc<ScanData>) {
    view.hover = None;
    if !view.map {
        return;
    }
    let painter = ui.painter_at(clip);
    let Some(field) = view.field(scan) else {
        painter.text(
            clip.center_top() + Vec2::new(0.0, 24.0),
            Align2::CENTER_TOP,
            "This scan did not measure focus: scan again to see it",
            FontId::proportional(13.0),
            theme::MUTED,
        );
        return;
    };
    let key = Arc::as_ptr(&field) as usize;
    if view.heat.as_ref().is_none_or(|(k, _)| *k != key) {
        let rgba: Vec<u8> = field.px.iter().flat_map(|p| heat(*p)).collect();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [field.width as usize, field.height as usize],
            &rgba,
        );
        let tex = ui
            .ctx()
            .load_texture("focus-map", image, egui::TextureOptions::LINEAR);
        view.heat = Some((key, tex));
    }
    if let Some((_, tex)) = &view.heat {
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    legend(&painter, clip);
    let pointer = ui.input(|i| i.pointer.hover_pos());
    if let Some(p) = pointer.filter(|p| rect.contains(*p) && clip.contains(*p)) {
        let u = f64::from((p.x - rect.min.x) / rect.width());
        let v = f64::from((p.y - rect.min.y) / rect.height());
        let text = reading(field.at(u, v));
        let max_w = (clip.width() - 24.0).clamp(120.0, 280.0);
        let galley = painter.layout(text.clone(), FontId::proportional(12.0), theme::TEXT, max_w);
        let tip_size = galley.size();
        let x = (p.x + 14.0).min((clip.max.x - tip_size.x - 8.0).max(clip.min.x + 4.0));
        let y = (p.y + 14.0).min((clip.max.y - tip_size.y - 8.0).max(clip.min.y + 4.0));
        let at = Pos2::new(x, y);
        painter.rect_filled(
            Rect::from_min_size(at, tip_size).expand(4.0),
            3.0,
            theme::PANEL,
        );
        painter.galley(at, galley, theme::TEXT);
        view.hover = Some(text);
    }
}

/// Rows in the Focus map's key under its title.
const LEGEND_ROWS: usize = 4;
/// Height of one row of the key.
const LEGEND_ROW: f32 = 18.0;

/// Where the Focus map's key sits: the top-right corner of `clip`. The canvas puts its own
/// overlay tags under this, so the key never hides them.
pub fn legend_rect(clip: Rect) -> Rect {
    let height = LEGEND_ROW * (LEGEND_ROWS as f32 + 1.0);
    let width = (clip.width() - 16.0).clamp(160.0, 250.0);
    let top = (clip.top() + 8.0).min((clip.bottom() - height - 16.0).max(clip.top() + 8.0));
    let right = clip.right() - 8.0;
    Rect::from_min_size(
        Pos2::new((right - width).max(clip.left() + 8.0), top),
        Vec2::new(width, height + 8.0),
    )
}

/// The key to the heat layer, in the top-right corner of `clip`.
fn legend(painter: &egui::Painter, clip: Rect) {
    let (soft, blurred) = (focus::soft_px(), focus::blurred_px());
    let rows: [(Color32, String); LEGEND_ROWS] = [
        (Color32::TRANSPARENT, format!("sharp: under {soft:.0} px")),
        (
            colour(Some(f64::midpoint(soft, blurred) as f32)),
            format!("{}, {soft:.0} to {blurred:.0} px", Band::Soft.say()),
        ),
        (
            colour(Some((blurred * 1.5) as f32)),
            format!("{}, over {blurred:.0} px", Band::Blurred.say()),
        ),
        (colour(None), "not read by the scan".to_string()),
    ];
    let row = LEGEND_ROW;
    let frame = legend_rect(clip);
    let leg_painter = painter.with_clip_rect(frame);
    leg_painter.rect_filled(frame, 4.0, theme::PANEL.gamma_multiply(0.92));
    leg_painter.rect_stroke(
        frame,
        4.0,
        Stroke::new(1.0, theme::LINE),
        egui::StrokeKind::Inside,
    );
    leg_painter.text(
        frame.min + Vec2::new(8.0, 6.0),
        Align2::LEFT_TOP,
        "Focus: projector pixels of blur",
        FontId::proportional(12.0),
        theme::MUTED,
    );
    for (i, (colour, text)) in rows.iter().enumerate() {
        let y = frame.min.y + 6.0 + row * (i as f32 + 1.0);
        let swatch = Rect::from_min_size(Pos2::new(frame.min.x + 8.0, y + 2.0), Vec2::splat(12.0));
        painter.rect_filled(swatch, 2.0, *colour);
        painter.rect_stroke(
            swatch,
            2.0,
            Stroke::new(1.0, theme::LINE),
            egui::StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(swatch.max.x + 8.0, y),
            Align2::LEFT_TOP,
            text,
            FontId::proportional(12.0),
            theme::TEXT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heat_layer_is_clear_where_sharp_and_tinted_where_not() {
        assert_eq!(heat(Some(0.0)), [0; 4]);
        let soft = heat(Some(12.0));
        let blurred = heat(Some(60.0));
        let unread = heat(None);
        assert!(soft[3] > 0 && blurred[3] > soft[3]);
        // Only the palette's colours: the signal for soft, live for blurred, muted for unread.
        assert_eq!(soft[..3], theme::SIGNAL.to_array()[..3]);
        assert_eq!(blurred[..3], theme::LIVE.to_array()[..3]);
        assert_eq!(unread[..3], theme::MUTED.to_array()[..3]);
        assert_eq!(colour(Some(0.0)), Color32::TRANSPARENT);
        assert_eq!(reading(Some(0.0)), "0 px blur: sharp");
        assert_eq!(reading(Some(12.0)), "12 px blur: soft: no fine text");
        assert_eq!(reading(None), "not read by the scan");
        assert_eq!(
            FocusView::default().state(),
            serde_json::json!({ "map": false, "preview": false, "hover": null })
        );
    }

    #[test]
    fn the_simulation_has_one_name_everywhere() {
        // The pill and the tooltip start with the checkbox's own words, and the pill is not
        // the bare name: the checkbox stays the only control called that.
        assert_eq!(SIMULATE, "Simulate room optics");
        assert!(SIMULATE_PILL.starts_with(SIMULATE) && SIMULATE_PILL != SIMULATE);
        assert!(SIMULATE_HINT.starts_with(SIMULATE));
        assert!(SIMULATE_HINT.is_ascii() && SIMULATE_PILL.is_ascii());
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn the_focus_key_sits_in_the_top_right_corner_inside_the_canvas() {
        let clip = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(800.0, 600.0));
        let key = legend_rect(clip);
        assert_eq!(key.right(), clip.right() - 8.0);
        assert_eq!(key.top(), clip.top() + 8.0);
        assert_eq!(key.width(), 250.0);
        assert_eq!(key.height(), LEGEND_ROW * 5.0 + 8.0);
        assert!(clip.contains_rect(key));
        // A canvas too narrow for the key keeps it against the left edge, not off screen.
        let narrow = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(120.0, 600.0));
        assert_eq!(legend_rect(narrow).left(), narrow.left() + 8.0);
    }
}
