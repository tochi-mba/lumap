//! Per-source GPU look texture cache and CPU fallback orchestration for [`GpuRenderer`].
//!
//! Each unique shader-backed look `source_id` in a [`Scene`] is painted once per frame at the
//! largest requested size (capped at [`super::looks::LOOK_MAX_SIDE`]). When a look has no shader
//! or the graphics driver refused it, the processor drawing (`LookPicture::by_processor`) is
//! uploaded instead so a surface never renders black.
//!
//! When a GPU timestamp query is active, the first painted look pass writes the frame's begin
//! stamp via `Timing::begin_writes` and the composite pass writes the end stamp via
//! `Timing::end_writes`.

use super::looks::{cap_look_size, LookPicture};
use super::{GpuRenderer, COMPOSITE_FORMAT};
use crate::gpu_time::Timing;
use crate::scene::Scene;
use lumap_sources::AudioPulse;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Cached GPU-painted texture for one look `source_id`.
pub(crate) struct CachedLookTexture {
    pub(crate) view: wgpu::TextureView,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) gen: u64,
    /// When a picture last used it, on the caches' clock.
    pub(crate) used: Duration,
    /// Last look description painted into `view` so unchanged frames skip repainting.
    last: LookPicture,
}

fn same_params(a: &LookPicture, b: &LookPicture) -> bool {
    let pulse = |p: AudioPulse| [p.env, p.bass, p.beat_phase, p.beat_hit].map(f32::to_bits);
    a.kind == b.kind
        && a.time.to_bits() == b.time.to_bits()
        && a.color.map(f32::to_bits) == b.color.map(f32::to_bits)
        && pulse(a.pulse) == pulse(b.pulse)
}

/// Collects one [`LookPicture`] per unique `source_id`, taking the largest requested dimensions
/// capped at [`super::looks::LOOK_MAX_SIDE`].
fn collect_look_requests(scene: &Scene) -> Vec<(String, LookPicture)> {
    let mut out: Vec<(String, LookPicture)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for draw in &scene.draws {
        let Some(raw) = draw.look else {
            continue;
        };
        let (w, h) = cap_look_size(raw.width, raw.height);
        let sized = LookPicture {
            width: w,
            height: h,
            ..raw
        };
        if let Some(&idx) = index.get(&draw.source_id) {
            let (_, cur) = &mut out[idx];
            let (nw, nh) = cap_look_size(cur.width.max(w), cur.height.max(h));
            cur.width = nw;
            cur.height = nh;
        } else {
            index.insert(draw.source_id.clone(), out.len());
            out.push((draw.source_id.clone(), sized));
        }
    }
    out
}

impl GpuRenderer {
    /// Paints every unique shader-backed look in `scene` once into `self.look_textures`, or
    /// uploads its processor fallback when no shader is available or accepted. Returns `true`
    /// when a look pass wrote `timing.begin_writes()`.
    pub(super) fn encode_scene_looks(
        &mut self,
        scene: &Scene,
        encoder: &mut wgpu::CommandEncoder,
        timing: &Timing,
    ) -> bool {
        let mut wrote_begin = false;
        for (source_id, look) in collect_look_requests(scene) {
            if !self.looks.can_paint(&look) {
                self.upload_fallback_look(&source_id, &look);
                continue;
            }
            if self.look_textures.get(&source_id).is_some_and(|c| {
                c.width >= look.width && c.height >= look.height && same_params(&c.last, &look)
            }) {
                continue;
            }
            self.textures.remove(&source_id);
            let now = self.clock.now();
            let reuse = self
                .look_textures
                .get(&source_id)
                .filter(|c| c.width >= look.width && c.height >= look.height)
                .map(|c| (c.view.clone(), c.width, c.height));
            let (view, draw_look, created) = if let Some((view, width, height)) = reuse {
                (
                    view,
                    LookPicture {
                        width,
                        height,
                        ..look
                    },
                    false,
                )
            } else {
                let (w, h) = look.size();
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("lumap look"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: COMPOSITE_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let gen = self.alloc_gen();
                self.look_textures.insert(
                    source_id.clone(),
                    CachedLookTexture {
                        view: view.clone(),
                        width: w,
                        height: h,
                        gen,
                        used: now,
                        last: look,
                    },
                );
                (view, look, true)
            };
            let ts = if wrote_begin {
                None
            } else {
                timing.begin_writes()
            };
            let has_stamp = ts.is_some();
            if self.looks.paint_timed(&draw_look, &view, encoder, ts) {
                if has_stamp {
                    wrote_begin = true;
                }
                if !created {
                    if let Some(c) = self.look_textures.get_mut(&source_id) {
                        c.last = draw_look;
                        c.used = now;
                    }
                }
            } else {
                self.upload_fallback_look(&source_id, &look);
            }
        }
        wrote_begin
    }

    fn upload_fallback_look(&mut self, source_id: &str, look: &LookPicture) {
        self.look_textures.remove(source_id);
        let cpu = Arc::new(look.by_processor());
        self.upload_source_frame(source_id, &cpu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{MaskRaster, SurfaceDraw};
    use lumap_core::blend::EdgeBlend;
    use lumap_core::project::{BlendMode, ColorAdjust, Crop, GeneratorKind};
    use lumap_core::warp::{Quad, Warp};
    use lumap_sources::Frame;

    fn look_draw(id: &str, source_id: &str, width: u32, height: u32) -> SurfaceDraw {
        SurfaceDraw {
            id: id.into(),
            mesh: Arc::new(
                Quad::full_frame()
                    .tessellate(1)
                    .unwrap_or_else(|_| unreachable!()),
            ),
            frame: Arc::new(Frame::solid(1, 1, [0; 4])),
            look: Some(LookPicture {
                kind: GeneratorKind::Plasma,
                time: 1.5,
                color: [1.0; 4],
                pulse: AudioPulse::QUIET,
                width,
                height,
            }),
            source_id: source_id.into(),
            opacity: 1.0,
            level: 1.0,
            tint: [1.0; 3],
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            source_map: None,
            edge: None,
            mask: MaskRaster::shared_unit_full(),
        }
    }

    #[test]
    fn collects_each_unique_look_once_at_max_capped_size() {
        let scene = Scene {
            output_id: "left".into(),
            width: 1920,
            height: 1080,
            draws: vec![
                look_draw("a", "plasma", 640, 360),
                look_draw("b", "plasma", 3840, 1080),
                look_draw("c", "other", 1280, 720),
            ],
            post: crate::scene::Post {
                blend: EdgeBlend::none(),
                color: ColorAdjust::default(),
                master: 1.0,
                blackout: false,
            },
            beam: None,
            tile: None,
        };
        let reqs = collect_look_requests(&scene);
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0].0, "plasma");
        assert_eq!(reqs[0].1.size(), (1920, 540));
        assert_eq!(reqs[1].0, "other");
        assert_eq!(reqs[1].1.size(), (1280, 720));
    }
}
