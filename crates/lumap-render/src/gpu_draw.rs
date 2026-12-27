//! Draw resource caching, mesh upload, and blend-state helpers for [`GpuRenderer`].

use super::gpu::{
    CachedDraw, CachedMask, CachedMesh, CachedTexture, GpuRenderer, SurfaceUniforms, TextureUpdate,
    Vertex,
};
use crate::scene::SurfaceDraw;
use crate::source_fit::{fit_source, MAX_SOURCE_SIDE};
use lumap_core::project::BlendMode;
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

const MIP_SHADER: &str = r"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    var out: VsOut;
    out.clip = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, 1.0 - (y + 1.0) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(src_tex, src_samp, in.uv, 0.0);
}
";

/// Pictures larger than 1080p (`> 1920` on the long side, such as phone photos up to 4096 px)
/// get full mipmaps so large photos do not shimmer when minified onto a small surface, while
/// HD frames and calibration patterns keep their crisp 1:1 texels.
const MIPMAP_MIN_SIDE: u32 = 1920;

fn mip_levels(width: u32, height: u32) -> u32 {
    let long = width.max(height).max(1);
    if long <= MIPMAP_MIN_SIDE {
        1
    } else {
        32 - long.leading_zeros()
    }
}

impl GpuRenderer {
    pub(super) fn create_mip_pipeline(
        device: &wgpu::Device,
    ) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumap mipmap"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumap mipmap"),
            source: wgpu::ShaderSource::Wgsl(MIP_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumap mipmap"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lumap mipmap"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        (layout, pipeline)
    }

    pub(super) fn encode_pending_mips(&mut self, encoder: &mut wgpu::CommandEncoder) {
        for cached in self.textures.values_mut() {
            if !cached.mips_dirty {
                continue;
            }
            cached.mips_dirty = false;
            for (i, bg) in cached.mip_bind_groups.iter().enumerate() {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("lumap mip level"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &cached.level_views[i + 1],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.mip_pipeline);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }

    pub(super) fn create_and_write_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        (width, height): (u32, u32),
        format: wgpu::TextureFormat,
        bytes_per_pixel: u32,
        data: &[u8],
    ) -> wgpu::Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self::write_texture_bytes(queue, &texture, width, height, bytes_per_pixel, data);
        texture
    }

    fn write_texture_bytes(
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
        bytes_per_pixel: u32,
        data: &[u8],
    ) {
        let expected = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(bytes_per_pixel as usize);
        if width == 0 || height == 0 || data.len() < expected {
            log::error!(
                "skipping malformed GPU texture upload: {width}x{height}x{bytes_per_pixel} with {} bytes",
                data.len()
            );
            return;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data[..expected],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * bytes_per_pixel),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    pub(super) fn alloc_gen(&mut self) -> u64 {
        let g = self.next_gen;
        self.next_gen = self.next_gen.saturating_add(1).max(1);
        g
    }

    fn source_view(&mut self, draw: &SurfaceDraw) -> (wgpu::TextureView, u64) {
        if let Some(look) = draw.look {
            if let Some(c) = self.look_textures.get(&draw.source_id) {
                return (c.view.clone(), c.gen);
            }
            if let Some(c) = self.textures.get(&draw.source_id) {
                return (c.view.clone(), c.gen);
            }
            let cpu = Arc::new(look.by_processor());
            return self.upload_source_frame(&draw.source_id, &cpu);
        }
        self.upload_source_frame(&draw.source_id, &draw.frame)
    }

    pub(crate) fn upload_source_frame(
        &mut self,
        source_id: &str,
        f: &Arc<lumap_sources::Frame>,
    ) -> (wgpu::TextureView, u64) {
        let expected = (f.width as usize)
            .saturating_mul(f.height as usize)
            .saturating_mul(4);
        if f.width == 0 || f.height == 0 || f.rgba.len() < expected {
            log::error!(
                "ignoring malformed frame on source {source_id}: {}x{} with {} bytes",
                f.width,
                f.height,
                f.rgba.len()
            );
            if let Some(c) = self.textures.get(source_id) {
                return (c.view.clone(), c.gen);
            }
            return (self.white_mask_view.clone(), 0);
        }
        if let Some(c) = self.textures.get(source_id) {
            if Arc::ptr_eq(&c.frame, f) {
                return (c.view.clone(), c.gen);
            }
        }
        let fitted = self.fit_to_device(source_id, f);
        let pic: &lumap_sources::Frame = fitted.as_ref().unwrap_or(f);
        match self.textures.get_mut(source_id) {
            Some(c) if c.width == pic.width && c.height == pic.height => {
                Self::write_texture_bytes(
                    &self.queue,
                    &c.texture,
                    pic.width,
                    pic.height,
                    4,
                    &pic.rgba,
                );
                c.mips_dirty = c.level_views.len() > 1;
                c.frame = Arc::clone(f);
            }
            _ => {
                let gen = self.alloc_gen();
                let cached = self.create_cached_source(pic, f, gen);
                self.textures.insert(source_id.to_string(), cached);
            }
        }
        self.textures.get(source_id).map_or_else(
            || (self.white_mask_view.clone(), 0),
            |c| (c.view.clone(), c.gen),
        )
    }

    /// The draw's picture halved to fit a texture of this device, or `None` when it fits as
    /// it is. The oracle halves to [`MAX_SOURCE_SIDE`] the same way, so they draw the same
    /// pixels; only a device that allows less than that (none lumap runs on) differs from it.
    /// Told to the log once per source until it fits again.
    fn fit_to_device(
        &mut self,
        source_id: &str,
        f: &Arc<lumap_sources::Frame>,
    ) -> Option<lumap_sources::Frame> {
        let limit = MAX_SOURCE_SIDE.min(self.device.limits().max_texture_dimension_2d.max(1));
        let Some(fitted) = fit_source(f, limit) else {
            if !self.oversized_told.is_empty() {
                self.oversized_told.remove(source_id);
            }
            return None;
        };
        if self.oversized_told.insert(source_id.to_string()) {
            log::warn!(
                "source {source_id} is {}x{}, over the {limit} px a texture may have: drawn at {}x{}",
                f.width,
                f.height,
                fitted.width,
                fitted.height
            );
        }
        Some(fitted)
    }

    /// A texture holding `f`, the picture as drawn, for the source frame `original`.
    fn create_cached_source(
        &self,
        f: &lumap_sources::Frame,
        original: &Arc<lumap_sources::Frame>,
        gen: u64,
    ) -> CachedTexture {
        let count = mip_levels(f.width, f.height);
        let usage = if count > 1 {
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT
        } else {
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap source"),
            size: wgpu::Extent3d {
                width: f.width,
                height: f.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage,
            view_formats: &[],
        });
        Self::write_texture_bytes(&self.queue, &texture, f.width, f.height, 4, &f.rgba);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let level_views: Vec<wgpu::TextureView> = if count > 1 {
            (0..count)
                .map(|i| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        label: Some("lumap source mip"),
                        base_mip_level: i,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let mip_bind_groups: Vec<wgpu::BindGroup> = level_views
            .iter()
            .take(level_views.len().saturating_sub(1))
            .map(|lv| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("lumap mipmap"),
                    layout: &self.mip_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(lv),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                })
            })
            .collect();
        CachedTexture {
            texture,
            view,
            level_views,
            mip_bind_groups,
            mips_dirty: count > 1,
            width: f.width,
            height: f.height,
            gen,
            used: self.clock.now(),
            frame: Arc::clone(original),
        }
    }

    fn mask_view(&mut self, draw: &SurfaceDraw) -> (wgpu::TextureView, u64) {
        let m = &draw.mask;
        if m.width == 1 && m.height == 1 && m.data.as_slice() == [255] {
            return (self.white_mask_view.clone(), 0);
        }
        let action = match self.masks.get(&draw.id) {
            Some(c) if Arc::ptr_eq(&c.mask, m) => TextureUpdate::Reuse,
            Some(c) if c.width == m.width && c.height == m.height => TextureUpdate::WriteInPlace,
            _ => TextureUpdate::Recreate,
        };
        match action {
            TextureUpdate::Reuse => {}
            TextureUpdate::WriteInPlace => {
                if let Some(c) = self.masks.get_mut(&draw.id) {
                    Self::write_texture_bytes(
                        &self.queue,
                        &c.texture,
                        m.width,
                        m.height,
                        1,
                        &m.data,
                    );
                    c.mask = Arc::clone(m);
                }
            }
            TextureUpdate::Recreate => {
                let gen = self.alloc_gen();
                let texture = Self::create_and_write_texture(
                    &self.device,
                    &self.queue,
                    "lumap mask",
                    (m.width, m.height),
                    wgpu::TextureFormat::R8Unorm,
                    1,
                    &m.data,
                );
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.masks.insert(
                    draw.id.clone(),
                    CachedMask {
                        texture,
                        view,
                        width: m.width,
                        height: m.height,
                        gen,
                        used: self.clock.now(),
                        mask: Arc::clone(m),
                    },
                );
            }
        }
        let cached = &self.masks[&draw.id];
        (cached.view.clone(), cached.gen)
    }

    /// The vertex and index buffers of a draw's mesh, uploaded only when it changed. `None`
    /// for a mesh with nothing to draw or one that cannot be drawn ([`drawable`]). A mirrored
    /// or folded mesh is drawn as the oracle draws it: the pipeline culls nothing.
    fn mesh_buffers(&mut self, draw: &SurfaceDraw) -> Option<(wgpu::Buffer, wgpu::Buffer)> {
        if let Some(c) = self.meshes.get(&draw.id) {
            if Arc::ptr_eq(&c.mesh, &draw.mesh) || *c.mesh == *draw.mesh {
                return Some((c.vertices.clone(), c.indices.clone()));
            }
        }
        if draw.mesh.indices.is_empty() || !drawable(&draw.mesh) {
            self.meshes.remove(&draw.id);
            return None;
        }
        let vertices: Vec<Vertex> = draw
            .mesh
            .positions
            .iter()
            .zip(&draw.mesh.texcoords)
            .map(|(p, t)| Vertex {
                pos: [p.x as f32, p.y as f32],
                uvw: [t[0] as f32, t[1] as f32, t[2] as f32],
            })
            .collect();
        let vb = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lumap vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let ib = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lumap indices"),
                contents: bytemuck::cast_slice(&draw.mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        self.meshes.insert(
            draw.id.clone(),
            CachedMesh {
                mesh: Arc::clone(&draw.mesh),
                vertices: vb.clone(),
                indices: ib.clone(),
                used: self.clock.now(),
            },
        );
        Some((vb, ib))
    }

    pub(super) fn prepare_draw(
        &mut self,
        key: &str,
        draw: &SurfaceDraw,
        linear: bool,
    ) -> Option<(wgpu::Buffer, wgpu::Buffer, u32, wgpu::BindGroup, BlendMode)> {
        let (vb, ib) = self.mesh_buffers(draw)?;
        let uniforms = surface_uniforms(draw, linear);
        let (src_view, src_gen) = self.source_view(draw);
        let (mask_view, mask_gen) = self.mask_view(draw);
        if let Some(cached) = self.draws.get_mut(key).and_then(|m| m.get_mut(&draw.id)) {
            if cached.src_gen == src_gen && cached.mask_gen == mask_gen {
                if cached.last != uniforms {
                    self.queue
                        .write_buffer(&cached.uniforms, 0, bytemuck::bytes_of(&uniforms));
                    cached.last = uniforms;
                }
                return Some((
                    vb,
                    ib,
                    draw.mesh.indices.len() as u32,
                    cached.bind_group.clone(),
                    draw.blend_mode,
                ));
            }
        }
        let ub = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lumap surface uniforms"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumap surface"),
            layout: &self.surface_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ub.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
            ],
        });
        let cached = CachedDraw {
            uniforms: ub,
            last: uniforms,
            bind_group: bind_group.clone(),
            src_gen,
            mask_gen,
            used: self.clock.now(),
        };
        if let Some(target_draws) = self.draws.get_mut(key) {
            target_draws.insert(draw.id.clone(), cached);
        } else {
            let mut target_draws = HashMap::new();
            target_draws.insert(draw.id.clone(), cached);
            self.draws.insert(key.to_string(), target_draws);
        }
        Some((
            vb,
            ib,
            draw.mesh.indices.len() as u32,
            bind_group,
            draw.blend_mode,
        ))
    }
}

/// Blend state that reproduces [`crate::software::blend_pixel`] for premultiplied sources.
pub(super) fn blend_state(mode: BlendMode) -> wgpu::BlendState {
    use wgpu::{BlendComponent, BlendFactor, BlendOperation};
    let comp = |src, dst| BlendComponent {
        src_factor: src,
        dst_factor: dst,
        operation: BlendOperation::Add,
    };
    let alpha = comp(BlendFactor::One, BlendFactor::OneMinusSrcAlpha);
    match mode {
        BlendMode::Normal => wgpu::BlendState {
            color: comp(BlendFactor::One, BlendFactor::OneMinusSrcAlpha),
            alpha,
        },
        BlendMode::Add => wgpu::BlendState {
            color: comp(BlendFactor::One, BlendFactor::One),
            alpha,
        },
        BlendMode::Multiply => wgpu::BlendState {
            color: comp(BlendFactor::Dst, BlendFactor::OneMinusSrcAlpha),
            alpha,
        },
        BlendMode::Screen => wgpu::BlendState {
            color: comp(BlendFactor::One, BlendFactor::OneMinusSrc),
            alpha,
        },
    }
}

/// True when the GPU can draw `mesh` as the oracle does: one texture coordinate per position,
/// every value finite and every index in range. Winding is not asked about: a mirrored surface
/// (corners swapped) or a fold is drawn, as [`crate::software`] draws it.
pub(super) fn drawable(mesh: &lumap_core::warp::WarpMesh) -> bool {
    let n = mesh.positions.len();
    n == mesh.texcoords.len()
        && mesh.positions.iter().all(|p| p.is_finite())
        && mesh.texcoords.iter().flatten().all(|v| v.is_finite())
        && mesh.indices.iter().all(|&i| (i as usize) < n)
}

/// What the shader is told about `draw`, in the order of `surface.wgsl`.
fn surface_uniforms(draw: &SurfaceDraw, linear: bool) -> SurfaceUniforms {
    SurfaceUniforms {
        crop: [
            draw.crop.x as f32,
            draw.crop.y as f32,
            draw.crop.w as f32,
            draw.crop.h as f32,
        ],
        opacity: draw.opacity as f32,
        level: draw.level as f32,
        mapped: if draw.source_map.is_some() { 1.0 } else { 0.0 },
        linear_light: if linear { 1.0 } else { 0.0 },
        map: {
            let m = draw
                .source_map
                .unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
            [
                [m[0] as f32, m[1] as f32, m[2] as f32, 0.0],
                [m[3] as f32, m[4] as f32, m[5] as f32, 0.0],
                [m[6] as f32, m[7] as f32, m[8] as f32, 0.0],
            ]
        },
        tint: [
            draw.tint[0] as f32,
            draw.tint[1] as f32,
            draw.tint[2] as f32,
            1.0,
        ],
        part: draw.edge.map_or([0.0; 4], |e| {
            [e.part.x, e.part.y, e.part.w, e.part.h].map(|v| v as f32)
        }),
        soft: draw
            .edge
            .map_or([1.0; 2], |e| e.soft.map(|v| v.max(1e-9) as f32)),
        bars: match draw.edge {
            None => 0.0,
            Some(_) if draw.bars_are_black() => 2.0,
            Some(_) => 1.0,
        },
        pad: 0.0,
    }
}
