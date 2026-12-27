//! Post-processing uniform packing, composite target lifecycle, and finish-pass binding for
//! [`GpuRenderer`].

use super::{Composite, GpuRenderer, COMPOSITE_FORMAT, LIGHT_FORMAT};
use crate::scene::{same_arc, BeamRaster, Post, Scene};
use crate::tile::FinishTile;
use lumap_core::blend::BlendCurve;
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct PostUniforms {
    pub(super) widths: [f32; 4],
    pub(super) curves: [u32; 4],
    pub(super) params: [f32; 4],
    pub(super) params2: [f32; 4],
    pub(super) gain: [f32; 4],
    pub(super) tile: [f32; 4],
    pub(super) tile_by: [f32; 4],
}

impl PostUniforms {
    /// `linear` says whether the composite holds light.
    pub(super) fn from_post(post: &Post, linear: bool) -> Self {
        let b = post.blend.sanitised();
        let curve = |c: BlendCurve| match c {
            BlendCurve::Linear => 0,
            BlendCurve::Smooth => 1,
            BlendCurve::Cosine => 2,
        };
        let chan = |v: f64| {
            if v.is_finite() {
                v.clamp(0.0, 2.0) as f32
            } else {
                1.0
            }
        };
        Self {
            widths: [
                b.left.width as f32,
                b.right.width as f32,
                b.top.width as f32,
                b.bottom.width as f32,
            ],
            curves: [
                curve(b.left.curve),
                curve(b.right.curve),
                curve(b.top.curve),
                curve(b.bottom.curve),
            ],
            params: [
                b.gamma as f32,
                post.color.brightness as f32,
                post.color.contrast as f32,
                post.color.gamma as f32,
            ],
            params2: [
                post.master as f32,
                if post.blackout { 1.0 } else { 0.0 },
                post.sharpen() as f32,
                if linear { 1.0 } else { 0.0 },
            ],
            gain: [
                chan(post.color.gain[0]),
                chan(post.color.gain[1]),
                chan(post.color.gain[2]),
                1.0,
            ],
            tile: [0.0; 4],
            tile_by: [0.0; 4],
        }
    }

    /// The same with `scene`'s tile laid over it.
    pub(super) fn with_tile(mut self, scene: &Scene) -> Self {
        if let Some(t) = &scene.tile {
            let across = |size: u32| (f64::from(size) / t.pitch) as f32;
            self.tile = [across(scene.width), across(scene.height), 0.0, 0.0];
            self.tile_by = [t.strength as f32, t.swing as f32, t.step as f32, 0.0];
        }
        self
    }
}

impl GpuRenderer {
    pub(super) fn ensure_composite(&mut self, key: &str, width: u32, height: u32, linear: bool) {
        if let Some(c) = self.composites.get(key) {
            if c.width == width && c.height == height && c.linear == linear {
                return;
            }
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap composite"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if linear {
                LIGHT_FORMAT
            } else {
                COMPOSITE_FORMAT
            },
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let uniforms = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumap post uniforms"),
            size: size_of::<PostUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = self.post_bind_group(
            &uniforms,
            &view,
            &self.clear_beam_view,
            &self.clear_beam_view,
        );
        self.composites.insert(
            key.to_string(),
            Composite {
                view,
                bind_group,
                uniforms,
                width,
                height,
                linear,
                beam: None,
                tile: None,
                scene: None,
                drawn: 0,
                used: self.clock.now(),
            },
        );
    }

    /// The post pass's bind group over a composite's `uniforms` and `view`, a beam texture and a
    /// tile's.
    fn post_bind_group(
        &self,
        uniforms: &wgpu::Buffer,
        view: &wgpu::TextureView,
        beam: &wgpu::TextureView,
        tile: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumap post"),
            layout: &self.post_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(beam),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(tile),
                },
            ],
        })
    }

    /// Binds `beam` and `tile` to the composite named `key` when they are not the ones bound
    /// already: their pixels uploaded as `R8Unorm` textures, or the clear texture for `None`.
    pub(super) fn ensure_finish(
        &mut self,
        key: &str,
        beam: Option<&Arc<BeamRaster>>,
        tile: Option<&Arc<FinishTile>>,
    ) {
        let Some(composite) = self.composites.get(key) else {
            return;
        };
        if same_arc(composite.beam.as_ref(), beam) && same_arc(composite.tile.as_ref(), tile) {
            return;
        }
        let max_dim = self.device.limits().max_texture_dimension_2d.max(1);
        let fits = |w: u32, h: u32, data: &[u8]| {
            (1..=max_dim).contains(&w)
                && (1..=max_dim).contains(&h)
                && data.len() == w as usize * h as usize
        };
        let beam = beam.filter(|b| fits(b.width, b.height, &b.data));
        let tile = tile.filter(|t| fits(t.cells, t.cells, &t.data));
        let view = |label: &str, size: (u32, u32), data: &[u8]| {
            Self::create_and_write_texture(
                &self.device,
                &self.queue,
                label,
                size,
                wgpu::TextureFormat::R8Unorm,
                1,
                data,
            )
            .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let beam_view = beam.map(|b| view("lumap beam", (b.width, b.height), &b.data));
        let tile_view = tile.map(|t| view("lumap tile", (t.cells, t.cells), &t.data));
        let bind_group = self.post_bind_group(
            &composite.uniforms,
            &composite.view,
            beam_view.as_ref().unwrap_or(&self.clear_beam_view),
            tile_view.as_ref().unwrap_or(&self.clear_beam_view),
        );
        if let Some(composite) = self.composites.get_mut(key) {
            composite.bind_group = bind_group;
            composite.beam = beam.cloned();
            composite.tile = tile.cloned();
        }
    }

    pub(super) fn ensure_post_pipeline(&mut self, format: wgpu::TextureFormat) {
        if self.post_pipelines.contains_key(&format) {
            return;
        }
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lumap post"),
                layout: Some(&self.post_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.post_module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.post_module,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        self.post_pipelines.insert(format, pipeline);
    }
}
