//! GPU paint callback, static scan cache, optical overlays, and Light Bridge / controller pins
//! for the Offline Simulated Wall Mini-Window.

use super::focus_view::FocusView;
use super::outputs_paint::{draw_countdown, draw_wall_toast, paint_reveal};
use super::panels::steps::map_views::{
    camera_view_for, projector_norm_to_view_norm_with, view_norm_to_projector_norm_with, SeenFrom,
};
use super::scan::ScanData;
use super::wall_sim::{WallSimState, WallSimView};
use super::{canvas::CanvasState, light_bridge, scene_for, Editor};
use crate::settings::{AmbientLightMode, WallSimModeSetting, WallSimSettings};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use lumap_core::geom::Vec2;
use lumap_core::optics::RoomOptics;
use lumap_render::focus::gpu::FocusBlur;
use lumap_render::gpu::{GpuRenderer, COMPOSITE_FORMAT};
use lumap_render::wall_sim::{
    build_corr_uv_bytes, build_room_wb_bytes, ProjectorSlot, WallSimGpu, WallSimMode,
    WallSimStaticData, WallSimUniforms, MAX_SIM_PROJECTORS,
};
use lumap_render::Scene;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

/// CPU-side cached scan buffers uploaded to `WallSimGpu` only when `cache_key` changes.
pub(super) struct CachedStaticScan {
    pub(super) dims: [u32; 2],
    pub(super) room_photo: Vec<u8>,
    pub(super) room_wb: Vec<u8>,
    pub(super) corr_uvs: Vec<(u32, u32, Vec<u8>)>,
    pub(super) primary_scan: Option<Arc<ScanData>>,
    pub(super) primary_projector: Option<String>,
}

struct ProjRenderSpec {
    key: String,
    scene: Arc<Scene>,
    optics: Arc<RoomOptics>,
    size: [u32; 2],
    scale: f32,
}

struct WallSimPaint {
    key: String,
    format: wgpu::TextureFormat,
    projectors: Vec<ProjRenderSpec>,
    static_key: u64,
    static_scan: Option<Arc<CachedStaticScan>>,
    uniforms: WallSimUniforms,
}

impl CallbackTrait for WallSimPaint {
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
        if resources.get::<WallSimGpu>().is_none() {
            resources.insert(WallSimGpu::new(device.clone(), queue.clone()));
        }
        for spec in &self.projectors {
            let [w, h] = spec.size;
            let Some(target) = resources
                .get_mut::<FocusBlur>()
                .map(|b| b.prepare_optics(&spec.key, w, h, &spec.optics, spec.scale, self.format))
            else {
                continue;
            };
            if let Some(renderer) = resources.get_mut::<GpuRenderer>() {
                renderer.prepare(&spec.key, &spec.scene, w, h, COMPOSITE_FORMAT, encoder);
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("lumap wallsim proj"),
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
                renderer.paint(&spec.key, COMPOSITE_FORMAT, &mut pass);
            }
            if let Some(blur) = resources.get::<FocusBlur>() {
                blur.reduce(&spec.key, encoder);
            }
        }

        let slot_views: Vec<_> = resources.get::<FocusBlur>().map_or_else(Vec::new, |blur| {
            self.projectors
                .iter()
                .filter_map(|p| blur.target_views(&p.key).map(|v| (p.scale, v)))
                .collect()
        });
        let slots: Vec<ProjectorSlot<'_>> = slot_views
            .iter()
            .map(|(scale, (img, opt, _, _, top))| ProjectorSlot {
                image: img,
                optics: opt,
                scale: *scale,
                top_mip: *top,
            })
            .collect();
        let static_data = self.static_scan.as_ref().map(|c| WallSimStaticData {
            scan_key: self.static_key,
            dims: c.dims,
            room_photo: &c.room_photo,
            room_wb: &c.room_wb,
            corr_uvs: c.corr_uvs.clone(),
        });
        if let Some(sim_gpu) = resources.get_mut::<WallSimGpu>() {
            sim_gpu.prepare(&self.key, self.format, static_data, &slots, self.uniforms);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(sim_gpu) = resources.get::<WallSimGpu>() {
            sim_gpu.paint(&self.key, self.format, pass);
        }
    }
}

/// Computes the target content aspect ratio for the active Simulated Wall view.
pub(super) fn resolve_aspect(editor: &Editor, canvas: &CanvasState, state: &WallSimState) -> f32 {
    let eff = state.effective_view(editor, canvas);
    match eff {
        WallSimView::AllProjectors(seen) => {
            if let Some(scan) = editor.scans.ready().into_iter().next() {
                if let Some((corr, _, _, _)) =
                    camera_view_for(&scan, &seen, &editor.project.viewpoints)
                {
                    if corr.cam_w > 0 && corr.cam_h > 0 {
                        return corr.cam_w as f32 / corr.cam_h as f32;
                    }
                }
            }
            16.0 / 9.0
        }
        WallSimView::SingleProjector(id) => editor
            .project
            .output(&id)
            .filter(|o| o.width > 0 && o.height > 0)
            .map_or(16.0 / 9.0, |o| o.width as f32 / o.height as f32),
        WallSimView::FollowCanvas => 16.0 / 9.0,
    }
}

/// Computes `(zoomed_rect, aspect)` and paints the GPU Simulated Wall quad plus overlays inside `viewport`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_contents(
    ui: &egui::Ui,
    viewport: Rect,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut WallSimState,
    cfg: &WallSimSettings,
    surface_format: wgpu::TextureFormat,
    now: Instant,
) -> Rect {
    let painter = ui.painter_at(viewport);
    painter.rect_filled(viewport, 6.0, Color32::BLACK);
    let aspect = resolve_aspect(editor, canvas, state);
    let fit = fit_aspect(viewport, aspect);
    let view_rect = zoomed_rect(fit, state.zoom, state.pan);

    let eff = state.effective_view(editor, canvas);
    let (static_key, cached) = ensure_static_cache(editor, state, &eff);
    let ctrl_pos = resolve_controller_view_pos(editor, &eff, cached.as_deref());
    let projectors = build_projector_specs(
        editor,
        &mut canvas.focus,
        &eff,
        view_rect,
        ui.ctx().pixels_per_point(),
        cfg.follow_hold_wall,
    );

    let mode = match cfg.mode {
        WallSimModeSetting::SimulatedWall => WallSimMode::SimulatedWall,
        WallSimModeSetting::RawProjector => WallSimMode::RawProjector,
        WallSimModeSetting::SplitWipeCompare => WallSimMode::SplitWipeCompare,
    };
    let ambient_level = match cfg.ambient_source {
        AmbientLightMode::MeasuredFromScan => -1.0,
        AmbientLightMode::CustomSlider => cfg.room_ambient.clamp(0.0, 1.0),
    };
    let [cr, cg, cb] = editor.game.active_lightbar;
    let ctrl_intensity = if cfg.show_controller_glow && ctrl_pos.is_some() {
        f32::from(cr.max(cg).max(cb)) / 255.0 * 0.9 + 0.1
    } else {
        0.0
    };
    let is_all = matches!(eff, WallSimView::AllProjectors(_));
    let uniforms = WallSimUniforms {
        flags: [
            mode as u32,
            u32::from(state.split_vertical),
            u32::from(cfg.optics_sim),
            projectors.len().min(MAX_SIM_PROJECTORS) as u32,
        ],
        scalars: [state.split_x, ambient_level, 1.25, aspect],
        proj_scales: [1.0; 4],
        proj_top_mips: [0.0; 4],
        ctrl_geom: [
            ctrl_pos.map_or(-1.0, |p| p[0]),
            ctrl_pos.map_or(-1.0, |p| p[1]),
            ctrl_intensity,
            if is_all { 1.0 } else { 0.0 },
        ],
        ctrl_color: [
            f32::from(cr) / 255.0,
            f32::from(cg) / 255.0,
            f32::from(cb) / 255.0,
            lumap_render::focus::MAX_RADIUS,
        ],
    };

    painter.add(egui_wgpu::Callback::new_paint_callback(
        view_rect,
        WallSimPaint {
            key: "wallsim:main".to_string(),
            format: surface_format,
            projectors,
            static_key,
            static_scan: cached.clone(),
            uniforms,
        },
    ));

    paint_overlays(
        ui,
        &painter,
        view_rect,
        editor,
        state,
        cfg,
        cached.as_deref(),
        ctrl_pos,
        now,
    );
    view_rect
}

#[allow(clippy::too_many_arguments)]
fn paint_overlays(
    ui: &egui::Ui,
    painter: &egui::Painter,
    view_rect: Rect,
    editor: &Editor,
    state: &mut WallSimState,
    cfg: &WallSimSettings,
    cached: Option<&CachedStaticScan>,
    ctrl_pos: Option<[f32; 2]>,
    now: Instant,
) {
    let clock = editor.sources.time();
    if let Some((proj, scan)) =
        cached.and_then(|c| c.primary_projector.as_ref().zip(c.primary_scan.as_ref()))
    {
        if let Some(moment) = editor
            .reveal
            .as_ref()
            .filter(|r| r.covers(proj))
            .and_then(|r| r.at(now))
        {
            paint_reveal(
                ui,
                view_rect,
                proj,
                moment,
                scan,
                None,
                &mut state.reveal_tex,
            );
        }
        if cfg.show_controller_glow {
            if let Some((lb, mix)) = light_bridge::active_for_output(editor, proj) {
                light_bridge::paint(painter, view_rect, &lb, mix);
            }
        }
    }
    if cfg.show_controller_glow {
        if let Some([cx, cy]) = ctrl_pos {
            let at = Pos2::new(
                view_rect.min.x + cx * view_rect.width(),
                view_rect.min.y + cy * view_rect.height(),
            );
            let [r, g, b] = editor.game.active_lightbar;
            let col = Color32::from_rgb(r.max(40), g.max(40), b.max(40));
            painter.circle_filled(at, 10.0, col.gamma_multiply(0.32));
            painter.circle_stroke(at, 6.0, Stroke::new(1.8, col));
            painter.circle_filled(at, 2.5, col);
        }
    }
    if cfg.mode == WallSimModeSetting::SplitWipeCompare {
        paint_split_labels(painter, view_rect, state.split_x, state.split_vertical);
    }
    if let Some((rem, tot, msg)) = editor.countdown_remaining(clock) {
        draw_countdown(painter, view_rect, rem, tot, msg);
    }
    if let Some((msg, accent, alpha)) = editor.active_wall_toast(now) {
        draw_wall_toast(painter, view_rect, msg, accent, alpha);
    }
}

/// Where the two Wipe captions go and how they are anchored: the bare wall is the side before
/// the divider (left of an upright one, above a level one) and the projection the side after it.
fn split_captions(rect: Rect, vertical: bool) -> [(Pos2, egui::Align2, &'static str); 2] {
    let bare = (
        Pos2::new(rect.min.x + 8.0, rect.min.y + 8.0),
        egui::Align2::LEFT_TOP,
        "BARE WALL",
    );
    let projected = if vertical {
        (
            Pos2::new(rect.max.x - 8.0, rect.min.y + 8.0),
            egui::Align2::RIGHT_TOP,
            "PROJECTED",
        )
    } else {
        (
            Pos2::new(rect.min.x + 8.0, rect.max.y - 8.0),
            egui::Align2::LEFT_BOTTOM,
            "PROJECTED",
        )
    };
    [bare, projected]
}

fn paint_split_labels(painter: &egui::Painter, rect: Rect, split_x: f32, vertical: bool) {
    if vertical {
        let x = rect.min.x + split_x * rect.width();
        painter.line_segment(
            [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
            Stroke::new(2.0, crate::theme::SIGNAL),
        );
        painter.circle_filled(Pos2::new(x, rect.center().y), 6.0, crate::theme::SIGNAL);
    } else {
        let y = rect.min.y + split_x * rect.height();
        painter.line_segment(
            [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
            Stroke::new(2.0, crate::theme::SIGNAL),
        );
        painter.circle_filled(Pos2::new(rect.center().x, y), 6.0, crate::theme::SIGNAL);
    }
    let [bare, projected] = split_captions(rect, vertical);
    for ((at, anchor, text), colour) in [
        (bare, crate::theme::MUTED),
        (projected, crate::theme::SIGNAL),
    ] {
        // A dark backing, so the caption reads over a bright wall photo as well as a dark one.
        let galley =
            painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(10.0), colour);
        let text_rect = anchor.anchor_size(at, galley.size());
        painter.rect_filled(
            text_rect.expand2(egui::vec2(4.0, 2.0)),
            3.0,
            Color32::from_rgba_unmultiplied(12, 12, 16, 195),
        );
        painter.galley(text_rect.min, galley, colour);
    }
}

fn build_projector_specs(
    editor: &mut Editor,
    focus: &mut FocusView,
    view: &WallSimView,
    rect: Rect,
    ppp: f32,
    follow_hold_wall: bool,
) -> Vec<ProjRenderSpec> {
    let ids: Vec<String> = match view {
        WallSimView::AllProjectors(_) => editor
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled && editor.scans.get(&o.id).is_some())
            .take(MAX_SIM_PROJECTORS)
            .map(|o| o.id.clone())
            .collect(),
        WallSimView::SingleProjector(id) => {
            if editor.project.output(id).is_some() {
                vec![id.clone()]
            } else {
                Vec::new()
            }
        }
        WallSimView::FollowCanvas => Vec::new(),
    };
    let req_w = (rect.width() * ppp).round().max(64.0) as u32;
    let req_h = (rect.height() * ppp).round().max(64.0) as u32;
    let mut specs = Vec::with_capacity(ids.len());
    for id in ids {
        let Some((ow, oh)) = editor.project.output(&id).map(|o| (o.width, o.height)) else {
            continue;
        };
        let scene = if follow_hold_wall {
            editor.output_scene(&id)
        } else {
            scene_for(editor, &id)
        };
        let Some(scene) = scene else {
            continue;
        };
        let pw = req_w.min(ow.max(1)).max(64);
        let ph = req_h.min(oh.max(1)).max(64);
        let scan = editor.scans.get(&id);
        let optics = scan.as_ref().map_or_else(
            || {
                Arc::new(RoomOptics::from_blur(lumap_core::optics::BlurField {
                    width: 1,
                    height: 1,
                    px: vec![None],
                }))
            },
            |s| focus.optics(s),
        );
        let scale = pw as f32 / ow.max(1) as f32;
        specs.push(ProjRenderSpec {
            key: format!("wallsim:{id}"),
            scene,
            optics,
            size: [pw, ph],
            scale,
        });
    }
    specs
}

fn ensure_static_cache(
    editor: &Editor,
    state: &mut WallSimState,
    view: &WallSimView,
) -> (u64, Option<Arc<CachedStaticScan>>) {
    let key = compute_static_key(editor, view);
    if let Some((k, c)) = &state.static_cache {
        if *k == key {
            return (key, Some(Arc::clone(c)));
        }
    }
    let built = Arc::new(build_static_cache(editor, view));
    state.static_cache = Some((key, Arc::clone(&built)));
    (key, Some(built))
}

fn compute_static_key(editor: &Editor, view: &WallSimView) -> u64 {
    let mut h = DefaultHasher::new();
    match view {
        WallSimView::AllProjectors(seen) => {
            0_u8.hash(&mut h);
            seen.label().hash(&mut h);
            for o in editor.project.outputs.iter().filter(|o| o.enabled) {
                if let Some(s) = editor.scans.get(&o.id) {
                    o.id.hash(&mut h);
                    (Arc::as_ptr(&s) as usize).hash(&mut h);
                }
            }
        }
        WallSimView::SingleProjector(id) => {
            1_u8.hash(&mut h);
            id.hash(&mut h);
            if let Some(s) = editor.scans.get(id) {
                (Arc::as_ptr(&s) as usize).hash(&mut h);
            }
        }
        WallSimView::FollowCanvas => 2_u8.hash(&mut h),
    }
    h.finish()
}

fn build_static_cache(editor: &Editor, view: &WallSimView) -> CachedStaticScan {
    match view {
        WallSimView::AllProjectors(seen) => build_all_projectors_cache(editor, seen),
        WallSimView::SingleProjector(id) => build_single_projector_cache(editor, id),
        WallSimView::FollowCanvas => blank_cache(),
    }
}

fn build_all_projectors_cache(editor: &Editor, seen: &SeenFrom) -> CachedStaticScan {
    let scans: Vec<Arc<ScanData>> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .filter_map(|o| editor.scans.get(&o.id))
        .take(MAX_SIM_PROJECTORS)
        .collect();
    let Some(first) = scans.first() else {
        return blank_cache();
    };
    let cam = camera_view_for(first, seen, &editor.project.viewpoints);
    let (dims, room_photo, white_bytes, black_bytes, sw, sh, unreached) =
        if matches!(seen, SeenFrom::MainCamera) {
            let photo = first.camera_photo();
            (
                [photo.width, photo.height],
                photo.data.clone(),
                &first.white.data,
                &first.black.data,
                first.white.width,
                first.white.height,
                Some(&first.unreached.mask.data[..]),
            )
        } else if let Some((corr, _, w, b)) = cam {
            let gray_photo: Vec<u8> = w.data.iter().flat_map(|&v| [v, v, v, 255]).collect();
            (
                [corr.cam_w.max(1), corr.cam_h.max(1)],
                gray_photo,
                &w.data,
                &b.data,
                w.width,
                w.height,
                None,
            )
        } else {
            let photo = first.camera_photo();
            (
                [photo.width, photo.height],
                photo.data.clone(),
                &first.white.data,
                &first.black.data,
                first.white.width,
                first.white.height,
                Some(&first.unreached.mask.data[..]),
            )
        };
    let room_wb = build_room_wb_bytes(
        dims[0],
        dims[1],
        white_bytes,
        black_bytes,
        sw,
        sh,
        unreached,
    );
    let corr_uvs = scans
        .iter()
        .map(|s| {
            let corr = camera_view_for(s, seen, &editor.project.viewpoints)
                .map_or(&s.corr, |(c, _, _, _)| c);
            let pw = f32::from(corr.proj_w.max(1) as u16);
            let ph = f32::from(corr.proj_h.max(1) as u16);
            build_corr_uv_bytes(corr.cam_w, corr.cam_h, 640, |x, y| {
                corr.get(x, y).map(|p| [p.x as f32 / pw, p.y as f32 / ph])
            })
        })
        .collect();
    CachedStaticScan {
        dims,
        room_photo,
        room_wb,
        corr_uvs,
        primary_projector: Some(first.projector.clone()),
        primary_scan: Some(Arc::clone(first)),
    }
}

fn build_single_projector_cache(editor: &Editor, id: &str) -> CachedStaticScan {
    let Some(scan) = editor.scans.get(id) else {
        return blank_cache();
    };
    let dims = [scan.photo.width.max(1), scan.photo.height.max(1)];
    let (cw, ch) = (scan.white.width.max(1), scan.white.height.max(1));
    let mut wb_white = Vec::with_capacity((dims[0] * dims[1]) as usize);
    let mut wb_black = Vec::with_capacity((dims[0] * dims[1]) as usize);
    for y in 0..dims[1] {
        let py = (u64::from(y) * u64::from(scan.corr.proj_h)) / u64::from(dims[1]);
        for x in 0..dims[0] {
            let px = (u64::from(x) * u64::from(scan.corr.proj_w)) / u64::from(dims[0]);
            if let Some(c) = scan.map.reading(px as u32, py as u32) {
                let cx = (c.x.round() as u32).min(cw - 1);
                let cy = (c.y.round() as u32).min(ch - 1);
                wb_white.push(scan.white.get(cx, cy));
                wb_black.push(scan.black.get(cx, cy));
            } else {
                wb_white.push(200);
                wb_black.push(16);
            }
        }
    }
    let room_wb = build_room_wb_bytes(
        dims[0], dims[1], &wb_white, &wb_black, dims[0], dims[1], None,
    );
    CachedStaticScan {
        dims,
        room_photo: scan.photo.data.clone(),
        room_wb,
        corr_uvs: Vec::new(),
        primary_projector: Some(id.to_owned()),
        primary_scan: Some(scan),
    }
}

fn blank_cache() -> CachedStaticScan {
    CachedStaticScan {
        dims: [1, 1],
        room_photo: vec![188, 184, 178, 255],
        room_wb: vec![235, 24, 255, 0],
        corr_uvs: Vec::new(),
        primary_projector: None,
        primary_scan: None,
    }
}

fn resolve_controller_view_pos(
    editor: &Editor,
    view: &WallSimView,
    cached: Option<&CachedStaticScan>,
) -> Option<[f32; 2]> {
    let loc = editor.project.game.controller_location.as_ref()?;
    match view {
        WallSimView::AllProjectors(seen) => {
            if matches!(seen, SeenFrom::MainCamera) {
                let pos = loc.camera_pos;
                return Some([pos[0] as f32, pos[1] as f32]);
            }
            let proj = loc.projector.as_deref()?;
            let pp = loc.projector_pos?;
            let scan = editor.scans.get(proj)?;
            let mapped = projector_norm_to_view_norm_with(
                &scan,
                seen,
                Vec2::new(pp[0], pp[1]),
                &editor.project.viewpoints,
            )?;
            Some([mapped.x as f32, mapped.y as f32])
        }
        WallSimView::SingleProjector(id) => {
            if loc.projector.as_deref() == Some(id.as_str()) {
                if let Some(pp) = loc.projector_pos {
                    return Some([pp[0] as f32, pp[1] as f32]);
                }
            }
            let cp = loc.camera_pos;
            let scan = cached.and_then(|c| c.primary_scan.as_ref())?;
            let mapped = view_norm_to_projector_norm_with(
                scan,
                &SeenFrom::MainCamera,
                Vec2::new(cp[0], cp[1]),
                &editor.project.viewpoints,
            )?;
            Some([mapped.x as f32, mapped.y as f32])
        }
        WallSimView::FollowCanvas => None,
    }
}

/// Maps normalized coordinates in `view` into `(projector_id, proj_uv)` for offline simulation.
pub(super) fn view_uv_to_projector_uv(
    editor: &Editor,
    view: &WallSimView,
    uv: [f32; 2],
) -> Option<(String, [f32; 2])> {
    let u = f64::from(uv[0].clamp(0.0, 1.0));
    let v = f64::from(uv[1].clamp(0.0, 1.0));
    match view {
        WallSimView::SingleProjector(id) => Some((id.clone(), [uv[0], uv[1]])),
        WallSimView::AllProjectors(seen) => {
            for o in editor.project.outputs.iter().filter(|o| o.enabled) {
                let Some(scan) = editor.scans.get(&o.id) else {
                    continue;
                };
                if let Some(p) = view_norm_to_projector_norm_with(
                    &scan,
                    seen,
                    Vec2::new(u, v),
                    &editor.project.viewpoints,
                ) {
                    return Some((o.id.clone(), [p.x as f32, p.y as f32]));
                }
            }
            None
        }
        WallSimView::FollowCanvas => None,
    }
}

fn fit_aspect(bounds: Rect, aspect: f32) -> Rect {
    let a = if aspect.is_finite() && aspect > 0.05 {
        aspect
    } else {
        16.0 / 9.0
    };
    let bw = bounds.width().max(1.0);
    let bh = bounds.height().max(1.0);
    let size = if bw / bh > a {
        egui::vec2(bh * a, bh)
    } else {
        egui::vec2(bw, bw / a)
    };
    Rect::from_center_size(bounds.center(), size)
}

fn zoomed_rect(fit: Rect, zoom: f32, pan: egui::Vec2) -> Rect {
    let z = zoom.clamp(1.0, 8.0);
    let center = fit.center() + pan;
    Rect::from_center_size(center, fit.size() * z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_captions_sit_on_their_own_side_of_the_divider() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(400.0, 200.0));
        // An upright divider: bare wall on the left, projection on the right.
        let [bare, projected] = split_captions(rect, true);
        assert_eq!((bare.2, projected.2), ("BARE WALL", "PROJECTED"));
        assert!(bare.0.x < rect.center().x && projected.0.x > rect.center().x);
        // A level divider: bare wall above it, projection below, where the shader puts them.
        let [bare, projected] = split_captions(rect, false);
        assert_eq!((bare.2, projected.2), ("BARE WALL", "PROJECTED"));
        assert!(bare.0.y < rect.center().y && projected.0.y > rect.center().y);
        for (at, _, _) in split_captions(rect, false) {
            assert!(rect.contains(at));
        }
    }
}
