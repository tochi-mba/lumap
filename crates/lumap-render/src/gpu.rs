//! wgpu renderer.
//!
//! Renders a [`Scene`] into any texture view: an output window's swapchain in the app, or an
//! offscreen texture that is read back for the CLI and the tests. The pipeline is the same
//! two passes as the software renderer: composite every surface with premultiplied alpha, then
//! post-process (colour, edge blend, master, blackout).

use crate::scene::{MaskRaster, Post, Scene, SurfaceDraw};
use image::RgbaImage;
use lumap_core::blend::BlendCurve;
use lumap_core::project::BlendMode;
use lumap_sources::Frame;
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

pub use crate::gpu_context::{
    instance_descriptor, preferred_backends, preferred_backends_for, GpuContext, GpuError,
    COMPOSITE_FORMAT,
};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uvw: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct SurfaceUniforms {
    crop: [f32; 4],
    opacity: f32,
    level: f32,
    /// 1 when the source map below is used in place of the crop.
    mapped: f32,
    _pad: f32,
    /// The source map's rows, each padded to four.
    map: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostUniforms {
    widths: [f32; 4],
    curves: [u32; 4],
    params: [f32; 4],
    params2: [f32; 4],
    gain: [f32; 4],
}

impl PostUniforms {
    fn from_post(post: &Post) -> Self {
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
                post.color.sharpen.clamp(0.0, 2.0) as f32,
                0.0,
            ],
            gain: [
                chan(post.color.gain[0]),
                chan(post.color.gain[1]),
                chan(post.color.gain[2]),
                1.0,
            ],
        }
    }
}

struct CachedTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
    gen: u64,
    frame: Arc<Frame>,
}

struct CachedMask {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: u32,
    gen: u64,
    mask: Arc<MaskRaster>,
}

struct CachedDraw {
    uniforms: wgpu::Buffer,
    last: SurfaceUniforms,
    bind_group: wgpu::BindGroup,
    src_gen: u64,
    mask_gen: u64,
}

struct Composite {
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    width: u32,
    height: u32,
}

/// Renders scenes with wgpu. One renderer serves every output window.
pub struct GpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    sampler: wgpu::Sampler,
    surface_layout: wgpu::BindGroupLayout,
    surface_pipelines: HashMap<BlendMode, wgpu::RenderPipeline>,
    post_layout: wgpu::BindGroupLayout,
    post_module: wgpu::ShaderModule,
    post_pipeline_layout: wgpu::PipelineLayout,
    post_pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    textures: HashMap<String, CachedTexture>,
    masks: HashMap<String, CachedMask>,
    white_mask_view: wgpu::TextureView,
    next_gen: u64,
    /// Each draw's last mesh and its vertex and index buffers: a mesh that has not changed
    /// (a room view's, a still surface's) is not uploaded or checked again.
    meshes: HashMap<String, CachedMesh>,
    /// Cached per-target, per-surface uniform buffers & bind groups so concurrent targets in one
    /// `CommandEncoder` never overwrite each other's uniform buffer before submit.
    draws: HashMap<String, HashMap<String, CachedDraw>>,
    composites: HashMap<String, Composite>,
}

enum TextureUpdate {
    Reuse,
    WriteInPlace,
    Recreate,
}

/// A mesh on the GPU.
struct CachedMesh {
    mesh: Arc<lumap_core::warp::WarpMesh>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

impl GpuRenderer {
    /// Builds pipelines on a device.
    #[allow(clippy::too_many_lines)]
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumap linear clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let texture_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let uniform_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let sampler_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let surface_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumap surface"),
            entries: &[
                uniform_entry(0),
                texture_entry(1),
                sampler_entry(2),
                texture_entry(3),
            ],
        });
        let surface_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumap surface"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/surface.wgsl").into()),
        });
        let surface_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("lumap surface"),
                bind_group_layouts: &[Some(&surface_layout)],
                ..Default::default()
            });
        let mut surface_pipelines = HashMap::new();
        for mode in [
            BlendMode::Normal,
            BlendMode::Add,
            BlendMode::Multiply,
            BlendMode::Screen,
        ] {
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lumap surface"),
                layout: Some(&surface_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &surface_module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &surface_module,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COMPOSITE_FORMAT,
                        blend: Some(blend_state(mode)),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
            surface_pipelines.insert(mode, pipeline);
        }
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumap post"),
            entries: &[uniform_entry(0), texture_entry(1), sampler_entry(2)],
        });
        let post_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumap post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });
        let post_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumap post"),
            bind_group_layouts: &[Some(&post_layout)],
            ..Default::default()
        });
        let white_tex = Self::create_and_write_texture(
            &device,
            &queue,
            "lumap white mask",
            (1, 1),
            wgpu::TextureFormat::R8Unorm,
            1,
            &[255],
        );
        let white_mask_view = white_tex.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            device,
            queue,
            sampler,
            surface_layout,
            surface_pipelines,
            post_layout,
            post_module,
            post_pipeline_layout,
            post_pipelines: HashMap::new(),
            textures: HashMap::new(),
            masks: HashMap::new(),
            white_mask_view,
            next_gen: 1,
            meshes: HashMap::new(),
            draws: HashMap::new(),
            composites: HashMap::new(),
        }
    }

    /// The device this renderer draws with.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Records the composite pass for `scene` into `encoder` and readies the post pass for a
    /// target in `format`. `key` names the composite buffer (one per output window or preview)
    /// so several targets can be in flight without re-allocating.
    ///
    /// Call [`GpuRenderer::paint`] with the same `key` inside a render pass on the target.
    pub fn prepare(
        &mut self,
        key: &str,
        scene: &Scene,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let (width, height) = (width.max(1), height.max(1));
        self.ensure_composite(key, width, height);
        self.ensure_post_pipeline(format);
        let draws: Vec<(wgpu::Buffer, wgpu::Buffer, u32, wgpu::BindGroup, BlendMode)> = scene
            .draws
            .iter()
            .filter_map(|d| self.prepare_draw(key, d))
            .collect();
        let Some(composite) = self.composites.get(key) else {
            return;
        };
        self.queue.write_buffer(
            &composite.uniforms,
            0,
            bytemuck::bytes_of(&PostUniforms::from_post(&scene.post)),
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lumap composite"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &composite.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (vb, ib, count, bind_group, mode) in &draws {
            pass.set_pipeline(&self.surface_pipelines[mode]);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..1);
        }
    }

    /// Draws the post-processed composite named `key` into `pass`, whose colour target must be
    /// in `format`. Does nothing if `key` was never prepared.
    pub fn paint(&self, key: &str, format: wgpu::TextureFormat, pass: &mut wgpu::RenderPass<'_>) {
        let (Some(composite), Some(pipeline)) =
            (self.composites.get(key), self.post_pipelines.get(&format))
        else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &composite.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Renders `scene` into `target`, a view of a `width × height` texture in `format` that is
    /// usable as a render attachment.
    pub fn render_to_view(
        &mut self,
        scene: &Scene,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumap frame"),
            });
        let key = format!("view:{}", scene.output_id);
        self.prepare(&key, scene, width, height, format, &mut encoder);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lumap post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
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
            self.paint(&key, format, &mut pass);
        }
        self.queue.submit(Some(encoder.finish()));
    }

    /// Renders `scene` at `width × height` and reads the pixels back.
    pub fn render_to_image(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
    ) -> Result<RgbaImage, GpuError> {
        let max_dim = self.device.limits().max_texture_dimension_2d.max(1);
        let (width, height) = (width.clamp(1, max_dim), height.clamp(1, max_dim));
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap readback target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COMPOSITE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.render_to_view(scene, &view, COMPOSITE_FORMAT, width, height);

        let bytes_per_row = (width * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumap readback"),
            size: u64::from(bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumap readback"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| GpuError::Readback(e.to_string()))?;
        rx.recv()
            .map_err(|e| GpuError::Readback(e.to_string()))?
            .map_err(|e| GpuError::Readback(e.to_string()))?;
        let data = slice
            .get_mapped_range()
            .map_err(|e| GpuError::Readback(e.to_string()))?;
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            let start = (row * bytes_per_row) as usize;
            pixels.extend_from_slice(&data[start..start + (width * 4) as usize]);
        }
        drop(data);
        buffer.unmap();
        RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| GpuError::Readback("size mismatch".into()))
    }

    /// Drops cached textures for sources no longer in use.
    pub fn retain_sources(&mut self, keep: impl Fn(&str) -> bool) {
        self.textures.retain(|id, _| keep(id));
    }

    /// Drops cached surface masks, meshes, and draw bind groups whose ids are no longer in use.
    pub fn retain_surfaces(&mut self, keep: impl Fn(&str) -> bool) {
        self.masks.retain(|id, _| keep(id));
        self.meshes.retain(|id, _| keep(id));
        for m in self.draws.values_mut() {
            m.retain(|id, _| keep(id));
        }
    }

    /// Drops composite buffers whose keys are no longer in use.
    pub fn retain_targets(&mut self, keep: impl Fn(&str) -> bool) {
        self.composites.retain(|k, _| keep(k));
        self.draws.retain(|k, _| keep(k));
    }

    fn ensure_composite(&mut self, key: &str, width: u32, height: u32) {
        let max_dim = self.device.limits().max_texture_dimension_2d.max(1);
        let (width, height) = (width.clamp(1, max_dim), height.clamp(1, max_dim));
        if let Some(c) = self.composites.get(key) {
            if c.width == width && c.height == height {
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
            format: COMPOSITE_FORMAT,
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
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumap post"),
            layout: &self.post_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.composites.insert(
            key.to_string(),
            Composite {
                view,
                bind_group,
                uniforms,
                width,
                height,
            },
        );
    }

    fn ensure_post_pipeline(&mut self, format: wgpu::TextureFormat) {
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

    fn create_and_write_texture(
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

    fn alloc_gen(&mut self) -> u64 {
        let g = self.next_gen;
        self.next_gen = self.next_gen.saturating_add(1).max(1);
        g
    }

    fn source_view(&mut self, draw: &SurfaceDraw) -> (wgpu::TextureView, u64) {
        let f = &draw.frame;
        let expected = (f.width as usize)
            .saturating_mul(f.height as usize)
            .saturating_mul(4);
        if f.width == 0 || f.height == 0 || f.rgba.len() < expected {
            log::error!(
                "ignoring malformed frame on source {}: {}x{} with {} bytes",
                draw.source_id,
                f.width,
                f.height,
                f.rgba.len()
            );
            if let Some(c) = self.textures.get(&draw.source_id) {
                return (c.view.clone(), c.gen);
            }
            return (self.white_mask_view.clone(), 0);
        }
        let action = match self.textures.get(&draw.source_id) {
            Some(c) if Arc::ptr_eq(&c.frame, f) => TextureUpdate::Reuse,
            Some(c) if c.width == f.width && c.height == f.height => TextureUpdate::WriteInPlace,
            _ => TextureUpdate::Recreate,
        };
        match action {
            TextureUpdate::Reuse => {}
            TextureUpdate::WriteInPlace => {
                if let Some(c) = self.textures.get_mut(&draw.source_id) {
                    Self::write_texture_bytes(
                        &self.queue,
                        &c.texture,
                        f.width,
                        f.height,
                        4,
                        &f.rgba,
                    );
                    c.frame = Arc::clone(f);
                }
            }
            TextureUpdate::Recreate => {
                let gen = self.alloc_gen();
                let texture = Self::create_and_write_texture(
                    &self.device,
                    &self.queue,
                    "lumap source",
                    (f.width, f.height),
                    wgpu::TextureFormat::Rgba8Unorm,
                    4,
                    &f.rgba,
                );
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.textures.insert(
                    draw.source_id.clone(),
                    CachedTexture {
                        texture,
                        view,
                        width: f.width,
                        height: f.height,
                        gen,
                        frame: Arc::clone(f),
                    },
                );
            }
        }
        let cached = &self.textures[&draw.source_id];
        (cached.view.clone(), cached.gen)
    }

    fn mask_view(&mut self, draw: &SurfaceDraw) -> (wgpu::TextureView, u64) {
        let m = &draw.mask;
        if m.size == 1 && m.data.as_slice() == [255] {
            return (self.white_mask_view.clone(), 0);
        }
        let action = match self.masks.get(&draw.id) {
            Some(c) if Arc::ptr_eq(&c.mask, m) => TextureUpdate::Reuse,
            Some(c) if c.size == m.size => TextureUpdate::WriteInPlace,
            _ => TextureUpdate::Recreate,
        };
        match action {
            TextureUpdate::Reuse => {}
            TextureUpdate::WriteInPlace => {
                if let Some(c) = self.masks.get_mut(&draw.id) {
                    Self::write_texture_bytes(&self.queue, &c.texture, m.size, m.size, 1, &m.data);
                    c.mask = Arc::clone(m);
                }
            }
            TextureUpdate::Recreate => {
                let gen = self.alloc_gen();
                let texture = Self::create_and_write_texture(
                    &self.device,
                    &self.queue,
                    "lumap mask",
                    (m.size, m.size),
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
                        size: m.size,
                        gen,
                        mask: Arc::clone(m),
                    },
                );
            }
        }
        let cached = &self.masks[&draw.id];
        (cached.view.clone(), cached.gen)
    }

    /// The vertex and index buffers of a draw's mesh, uploaded only when it changed. `None`
    /// for a mesh with nothing to draw, or one that folds over itself.
    fn mesh_buffers(&mut self, draw: &SurfaceDraw) -> Option<(wgpu::Buffer, wgpu::Buffer)> {
        if let Some(c) = self.meshes.get(&draw.id) {
            if Arc::ptr_eq(&c.mesh, &draw.mesh) || *c.mesh == *draw.mesh {
                return Some((c.vertices.clone(), c.indices.clone()));
            }
        }
        if draw.mesh.indices.is_empty() || !draw.mesh.is_well_formed() {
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
            },
        );
        Some((vb, ib))
    }

    fn prepare_draw(
        &mut self,
        key: &str,
        draw: &SurfaceDraw,
    ) -> Option<(wgpu::Buffer, wgpu::Buffer, u32, wgpu::BindGroup, BlendMode)> {
        let (vb, ib) = self.mesh_buffers(draw)?;
        let uniforms = SurfaceUniforms {
            crop: [
                draw.crop.x as f32,
                draw.crop.y as f32,
                draw.crop.w as f32,
                draw.crop.h as f32,
            ],
            opacity: draw.opacity as f32,
            level: draw.level as f32,
            mapped: if draw.source_map.is_some() { 1.0 } else { 0.0 },
            _pad: 0.0,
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
        };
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
fn blend_state(mode: BlendMode) -> wgpu::BlendState {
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

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
#[path = "gpu_tests.rs"]
mod tests;
