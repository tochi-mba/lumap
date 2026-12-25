//! wgpu renderer.
//!
//! Renders a [`Scene`] into any texture view: an output window's swapchain in the app, or an
//! offscreen texture that is read back for the CLI and the tests. The pipeline is the same
//! two passes as the software renderer: composite every surface with premultiplied alpha, then
//! post-process (colour, edge blend, master, blackout).

use crate::gpu_cache::UseClock;
use crate::gpu_context::light_supported;
use crate::scene::{same_arc, BeamRaster, MaskRaster, Post, Scene};
use crate::tile::FinishTile;
use image::RgbaImage;
use lumap_core::blend::BlendCurve;
use lumap_core::project::BlendMode;
use lumap_sources::Frame;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub mod looks;

pub use crate::gpu_context::{
    instance_descriptor, preferred_backends, preferred_backends_for, GpuContext, GpuError,
    COMPOSITE_FORMAT, LIGHT_FORMAT,
};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Vertex {
    pub(super) pos: [f32; 2],
    pub(super) uvw: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct SurfaceUniforms {
    pub(super) crop: [f32; 4],
    pub(super) opacity: f32,
    pub(super) level: f32,
    /// 1 when the source map below is used in place of the crop.
    pub(super) mapped: f32,
    /// 1 when the source is decoded to light before it is blended.
    pub(super) linear_light: f32,
    /// The source map's rows, each padded to four.
    pub(super) map: [[f32; 4]; 3],
    /// What each channel is multiplied by before it is decoded; the fourth is not used.
    pub(super) tint: [f32; 4],
    /// The part of the source that is picture, when bars show beside it.
    pub(super) part: [f32; 4],
    /// How far past it the picture fades out, across and down in the source.
    pub(super) soft: [f32; 2],
    /// 0 with no bars, 1 with clear ones, 2 with black ones.
    pub(super) bars: f32,
    pub(super) pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostUniforms {
    widths: [f32; 4],
    curves: [u32; 4],
    params: [f32; 4],
    params2: [f32; 4],
    gain: [f32; 4],
    tile: [f32; 4],
    tile_by: [f32; 4],
}

impl PostUniforms {
    /// `linear` says whether the composite holds light.
    fn from_post(post: &Post, linear: bool) -> Self {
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
    fn with_tile(mut self, scene: &Scene) -> Self {
        if let Some(t) = &scene.tile {
            let across = |size: u32| (f64::from(size) / t.pitch) as f32;
            self.tile = [across(scene.width), across(scene.height), 0.0, 0.0];
            self.tile_by = [t.strength as f32, t.swing as f32, t.step as f32, 0.0];
        }
        self
    }
}

pub(super) struct CachedTexture {
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    pub(super) level_views: Vec<wgpu::TextureView>,
    pub(super) mip_bind_groups: Vec<wgpu::BindGroup>,
    pub(super) mips_dirty: bool,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) gen: u64,
    /// When a picture last used it, on the caches' clock.
    pub(super) used: Duration,
    pub(super) frame: Arc<Frame>,
}

pub(super) struct CachedMask {
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) gen: u64,
    /// When a picture last used it, on the caches' clock.
    pub(super) used: Duration,
    pub(super) mask: Arc<MaskRaster>,
}

pub(super) struct CachedDraw {
    pub(super) uniforms: wgpu::Buffer,
    pub(super) last: SurfaceUniforms,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) src_gen: u64,
    pub(super) mask_gen: u64,
    pub(super) used: Duration,
}

pub(super) struct Composite {
    pub(super) view: wgpu::TextureView,
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) uniforms: wgpu::Buffer,
    pub(super) width: u32,
    pub(super) height: u32,
    /// Whether it holds light.
    linear: bool,
    /// The beam dimming bound to the post pass, `None` for the clear texture.
    pub(super) beam: Option<Arc<BeamRaster>>,
    /// The finishing tile bound to the post pass, `None` for the clear texture.
    tile: Option<Arc<FinishTile>>,
    /// The scene it holds, `None` until it is first drawn.
    pub(super) scene: Option<Scene>,
    /// A number never used before for each picture it has held, the post pass included.
    pub(super) drawn: u64,
    pub(super) used: Duration,
}

/// Renders scenes with wgpu. One renderer serves every output window.
pub struct GpuRenderer {
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) sampler: wgpu::Sampler,
    pub(super) mip_layout: wgpu::BindGroupLayout,
    pub(super) mip_pipeline: wgpu::RenderPipeline,
    pub(super) surface_layout: wgpu::BindGroupLayout,
    /// By blend mode, and whether the composite holds light.
    surface_pipelines: HashMap<(BlendMode, bool), wgpu::RenderPipeline>,
    /// Whether this device can mix in linear light; one that cannot mixes as if not asked.
    light: bool,
    post_layout: wgpu::BindGroupLayout,
    post_module: wgpu::ShaderModule,
    post_pipeline_layout: wgpu::PipelineLayout,
    post_pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    pub(super) textures: HashMap<String, CachedTexture>,
    pub(super) masks: HashMap<String, CachedMask>,
    pub(super) white_mask_view: wgpu::TextureView,
    /// A 1 by 1 black texture: a beam that dims nothing, and the tile of a scene without one.
    clear_beam_view: wgpu::TextureView,
    pub(super) next_gen: u64,
    /// Each draw's last mesh and its vertex and index buffers: a mesh that has not changed
    /// (a room view's, a still surface's) is not uploaded or checked again.
    pub(super) meshes: HashMap<String, CachedMesh>,
    /// Cached per-target, per-surface uniform buffers & bind groups so concurrent targets in one
    /// `CommandEncoder` never overwrite each other's uniform buffer before submit.
    pub(super) draws: HashMap<String, HashMap<String, CachedDraw>>,
    pub(super) composites: HashMap<String, Composite>,
    /// Keys whose picture is another key's composite, and that key.
    pub(super) shared: HashMap<String, String>,
    pub(super) clock: UseClock,
    pub(super) card: crate::gpu_time::CardTimer,
    pub(super) looks: looks::LookPainter,
    /// How many composite passes have been drawn.
    passes: u64,
    /// Sources whose picture was too big for a texture and that the log has been told of.
    pub(super) oversized_told: HashSet<String>,
}

/// Makes an error the device would otherwise panic over (wgpu's default, and a release build
/// aborts on panic) a line in the log, so one refused texture or a full graphics memory never
/// ends a show. The first ten are told, then one in a thousand.
fn log_uncaptured_errors(device: &wgpu::Device) {
    let seen = std::sync::atomic::AtomicU64::new(0);
    device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
        let n = seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if n < 10 || n.is_multiple_of(1000) {
            log::error!("graphics error {}, carrying on: {e}", n + 1);
        }
    }));
}

pub(super) enum TextureUpdate {
    Reuse,
    WriteInPlace,
    Recreate,
}

/// A mesh on the GPU.
pub(super) struct CachedMesh {
    pub(super) mesh: Arc<lumap_core::warp::WarpMesh>,
    pub(super) vertices: wgpu::Buffer,
    pub(super) indices: wgpu::Buffer,
    pub(super) used: Duration,
}

impl GpuRenderer {
    /// Builds pipelines on a device.
    #[allow(clippy::too_many_lines)]
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        log_uncaptured_errors(&device);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumap linear clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let (mip_layout, mip_pipeline) = Self::create_mip_pipeline(&device);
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
        let light = light_supported(&device);
        if !light {
            log::warn!(
                "this graphics card cannot mix in linear light: projectors set to it mix as usual"
            );
        }
        let mut surface_pipelines = HashMap::new();
        let modes = [
            BlendMode::Normal,
            BlendMode::Add,
            BlendMode::Multiply,
            BlendMode::Screen,
        ];
        let formats = [(false, COMPOSITE_FORMAT), (true, LIGHT_FORMAT)];
        for (mode, (linear, format)) in modes
            .into_iter()
            .flat_map(|m| formats.into_iter().map(move |f| (m, f)))
            .filter(|(_, (linear, _))| light || !linear)
        {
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
                        format,
                        blend: Some(blend_state(mode)),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
            surface_pipelines.insert((mode, linear), pipeline);
        }
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumap post"),
            entries: &[
                uniform_entry(0),
                texture_entry(1),
                sampler_entry(2),
                texture_entry(3),
                texture_entry(4),
            ],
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
        let clear_beam = Self::create_and_write_texture(
            &device,
            &queue,
            "lumap clear beam",
            (1, 1),
            wgpu::TextureFormat::R8Unorm,
            1,
            &[0],
        );
        let clear_beam_view = clear_beam.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            card: crate::gpu_time::CardTimer::new(&device, &queue),
            looks: looks::LookPainter::new(device.clone(), queue.clone()),
            device,
            queue,
            sampler,
            mip_layout,
            mip_pipeline,
            surface_layout,
            surface_pipelines,
            light,
            post_layout,
            post_module,
            post_pipeline_layout,
            post_pipelines: HashMap::new(),
            textures: HashMap::new(),
            masks: HashMap::new(),
            white_mask_view,
            clear_beam_view,
            next_gen: 1,
            meshes: HashMap::new(),
            draws: HashMap::new(),
            composites: HashMap::new(),
            shared: HashMap::new(),
            clock: UseClock::default(),
            passes: 0,
            oversized_told: HashSet::new(),
        }
    }

    /// The device this renderer draws with.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The look shader painter built once with this renderer.
    #[must_use]
    pub fn look_painter(&self) -> &looks::LookPainter {
        &self.looks
    }

    /// Plain-words notice when this graphics card refused one or more look shaders.
    #[must_use]
    pub fn looks_refused_note(&self) -> Option<&'static str> {
        self.looks.refused_note()
    }

    /// Makes sure the composite named `key` holds `scene` at `width × height`, and readies the
    /// post pass for a target in `format`. `key` names the composite (one per output window or
    /// preview) so several targets can be in flight without re-allocating. Call
    /// [`GpuRenderer::paint`] with the same `key` inside a render pass on the target.
    ///
    /// The composite pass is submitted here, not left in a caller's encoder: a window that
    /// cannot paint this time (minimised, its surface lost) throws its encoder away, and what
    /// it would have drawn must still be there for whoever shares it. So a scene is drawn once:
    /// nothing is drawn when a composite of this size already holds the same picture, this
    /// key's own from the last frame or another window's.
    ///
    /// Returns a number that is the same only while the picture is.
    pub fn prepare(
        &mut self,
        key: &str,
        scene: &Scene,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> u64 {
        self.prepare_at(key, scene, (width, height), format, false)
    }

    /// Like [`GpuRenderer::prepare`] for a preview, which may also be painted from a composite
    /// larger than itself: while a projector's window is open, its previews cost no composite
    /// pass at all. Never for a projector's own window, whose pixels are the projector's.
    pub fn prepare_preview(
        &mut self,
        key: &str,
        scene: &Scene,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> u64 {
        self.prepare_at(key, scene, (width, height), format, true)
    }

    fn prepare_at(
        &mut self,
        key: &str,
        scene: &Scene,
        (width, height): (u32, u32),
        format: wgpu::TextureFormat,
        shrink: bool,
    ) -> u64 {
        let max_dim = self.device.limits().max_texture_dimension_2d.max(1);
        let (width, height) = (width.clamp(1, max_dim), height.clamp(1, max_dim));
        self.sweep(Instant::now());
        self.ensure_post_pipeline(format);
        if let Some(from) = self.holding(key, scene, width, height, shrink) {
            self.touch(&from, scene);
            let drawn = self.composites.get(&from).map_or(0, |c| c.drawn);
            if from == key {
                self.shared.remove(key);
            } else if self.shared.get(key) != Some(&from) {
                self.shared.insert(key.to_string(), from);
            }
            return drawn;
        }
        self.shared.remove(key);
        let linear = scene.post.color.linear_light && self.light;
        self.ensure_composite(key, width, height, linear);
        self.ensure_finish(key, scene.beam.as_ref(), scene.tile.as_ref());
        let redraw = self
            .composites
            .get(key)
            .and_then(|c| c.scene.as_ref())
            .is_none_or(|held| !held.same_draws(scene));
        if redraw {
            self.card.wanted = !shrink;
            self.composite(key, scene, linear);
        }
        self.touch(key, scene);
        let drawn = self.alloc_gen();
        if let Some(composite) = self.composites.get_mut(key) {
            self.queue.write_buffer(
                &composite.uniforms,
                0,
                bytemuck::bytes_of(&PostUniforms::from_post(&scene.post, linear).with_tile(scene)),
            );
            composite.scene = Some(scene.clone());
            composite.drawn = drawn;
        }
        drawn
    }

    /// The composite that already holds `scene` at `width × height`: `key`'s own, else
    /// another's, or with `shrink` the smallest one that is larger.
    fn holding(
        &self,
        key: &str,
        scene: &Scene,
        width: u32,
        height: u32,
        shrink: bool,
    ) -> Option<String> {
        let holds = |c: &Composite| {
            (if shrink {
                c.width >= width && c.height >= height
            } else {
                c.width == width && c.height == height
            }) && c
                .scene
                .as_ref()
                .is_some_and(|held| held.same_finish(scene) && held.same_draws(scene))
        };
        self.composites
            .iter()
            .filter(|(_, c)| holds(c))
            .min_by_key(|(k, c)| (u64::from(c.width) * u64::from(c.height), *k != key))
            .map(|(k, _)| k.clone())
    }

    /// Draws `scene`'s surfaces into the composite named `key`.
    fn composite(&mut self, key: &str, scene: &Scene, linear: bool) {
        let draws: Vec<(wgpu::Buffer, wgpu::Buffer, u32, wgpu::BindGroup, BlendMode)> = scene
            .draws
            .iter()
            .filter_map(|d| self.prepare_draw(key, d, linear))
            .collect();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumap composite"),
            });
        self.encode_pending_mips(&mut encoder);
        let Some(composite) = self.composites.get(key) else {
            return;
        };
        let timing = self.card.begin(&self.device);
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
            timestamp_writes: timing.writes(),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (vb, ib, count, bind_group, mode) in &draws {
            pass.set_pipeline(&self.surface_pipelines[&(*mode, linear)]);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..1);
        }
        drop(pass);
        timing.resolve(&mut encoder);
        self.queue.submit(Some(encoder.finish()));
        timing.sent(&self.queue);
        self.passes += 1;
    }

    /// How many composite passes this renderer has drawn: what a frame costs is how far this
    /// moves.
    #[must_use]
    pub fn composite_passes(&self) -> u64 {
        self.passes
    }

    /// Draws the post-processed composite named `key` into `pass`, whose colour target must be
    /// in `format`. Does nothing if `key` was never prepared.
    pub fn paint(&self, key: &str, format: wgpu::TextureFormat, pass: &mut wgpu::RenderPass<'_>) {
        let from = self.shared.get(key).map_or(key, String::as_str);
        let (Some(composite), Some(pipeline)) =
            (self.composites.get(from), self.post_pipelines.get(&format))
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
        let key = format!("view:{}", scene.output_id);
        let encoder = self.post_to(&key, scene, target, format, (width, height), false);
        self.queue.submit(Some(encoder.finish()));
    }

    /// Prepares `scene` as `key` and records its post pass into `target`, for the caller to
    /// submit.
    pub(super) fn post_to(
        &mut self,
        key: &str,
        scene: &Scene,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        shrink: bool,
    ) -> wgpu::CommandEncoder {
        self.prepare_at(key, scene, size, format, shrink);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumap frame"),
            });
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
        self.paint(key, format, &mut pass);
        drop(pass);
        encoder
    }

    /// Renders `scene` at `width × height` and reads the pixels back, waiting for them: for
    /// the command line and the tests. The editor asks a
    /// [`SceneReader`](crate::gpu_read::SceneReader).
    pub fn render_to_image(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
    ) -> Result<RgbaImage, GpuError> {
        let key = format!("view:{}", scene.output_id);
        self.start_read(&key, scene, width, height, false)
            .finish_alone()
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
        let composites = &self.composites;
        self.shared
            .retain(|k, from| keep(k) && composites.contains_key(from));
    }

    fn ensure_composite(&mut self, key: &str, width: u32, height: u32, linear: bool) {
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
    fn ensure_finish(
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
}

#[cfg(test)]
use super::gpu_draw::blend_state;
#[cfg(not(test))]
use super::gpu_draw::blend_state;

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
#[path = "gpu_tests.rs"]
mod tests;
