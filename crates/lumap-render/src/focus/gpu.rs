//! The focus preview on the GPU: [`super::blur`] as three steps on a picture already rendered.
//!
//! 1. a target named by a key (a mip-mapped texture the size of the preview and the radius
//!    texture made from the blur field) takes the sharp picture in its first level;
//! 2. the other mip levels are made from it;
//! 3. [`FocusBlur::paint`] draws the blurred picture into the caller's pass.
//!
//! [`FocusBlur::prepare_scene`] does the first two for a scene, and does them again only when
//! the picture has changed: a still scene costs the one blur pass.
//!
//! Nothing here runs unless the preview is asked for, and it never touches the composite or
//! post passes the projectors are drawn with.

use super::{levels, optics_bytes, MAX_RADIUS};
use crate::gpu::{GpuError, GpuRenderer, COMPOSITE_FORMAT};
use crate::gpu_cache::{UseClock, KEEP};
use crate::Scene;
use image::RgbaImage;
use lumap_core::optics::{BlurField, RoomOptics};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The picture's format while it is blurred.
const FORMAT: wgpu::TextureFormat = COMPOSITE_FORMAT;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FocusUniforms {
    info: [f32; 4],
}

/// One preview's picture, its levels and its radius texture.
struct Target {
    texture: wgpu::Texture,
    /// One view per mip level, each of that level alone.
    level_views: Vec<wgpu::TextureView>,
    /// Full-mip view of `texture` for external compositors (`WallSimGpu`).
    full_view: wgpu::TextureView,
    /// Uploaded `RoomOptics` texture view.
    optics_view: wgpu::TextureView,
    /// Bind groups that read level `i` (to make level `i + 1`).
    down: Vec<wgpu::BindGroup>,
    /// The bind group that reads every level and the radius texture.
    blur: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    optics: Arc<RoomOptics>,
    width: u32,
    height: u32,
    /// The picture its levels were made from, as the renderer numbers it.
    picture: Option<u64>,
    used: Duration,
}

/// Blurs previews by a blur field on the GPU. One serves every preview, keyed like
/// [`crate::gpu::GpuRenderer`]'s composites.
pub struct FocusBlur {
    device: wgpu::Device,
    queue: wgpu::Queue,
    sampler: wgpu::Sampler,
    layout: wgpu::BindGroupLayout,
    module: wgpu::ShaderModule,
    pipeline_layout: wgpu::PipelineLayout,
    down: wgpu::RenderPipeline,
    blur: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    targets: HashMap<String, Target>,
    clock: UseClock,
    /// How many times a picture's levels have been made.
    reductions: u64,
}

impl FocusBlur {
    /// Builds the pipelines on a device.
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumap focus"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumap focus"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture(1),
                texture(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumap focus"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/focus.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumap focus"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let down = pipeline(&device, &pipeline_layout, &module, "fs_down", FORMAT);
        Self {
            device,
            queue,
            sampler,
            layout,
            module,
            pipeline_layout,
            down,
            blur: HashMap::new(),
            targets: HashMap::new(),
            clock: UseClock::default(),
            reductions: 0,
        }
    }

    /// Readies the target `key` with `scene` at `size`, blurred, shadowed and washed out by
    /// `optics` at `scale` picture pixels to a projector pixel, to be painted into a target in
    /// `format`. The sharp picture and its levels are made again only when the scene, the size
    /// or the optics changed. They are submitted here, so they hold whatever becomes of the
    /// caller's frame.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_scene(
        &mut self,
        renderer: &mut GpuRenderer,
        key: &str,
        scene: &Scene,
        size: [u32; 2],
        optics: &Arc<RoomOptics>,
        scale: f32,
        format: wgpu::TextureFormat,
    ) {
        let [w, h] = size;
        if self.clock.tick(Instant::now()) {
            let now = self.clock.now();
            self.targets
                .retain(|_, t| now.saturating_sub(t.used) <= KEEP);
        }
        let view = self.prepare_optics(key, w, h, optics, scale, format);
        let picture = renderer.prepare_preview(key, scene, w, h, FORMAT);
        let now = self.clock.now();
        let Some(target) = self.targets.get_mut(key) else {
            return;
        };
        target.used = now;
        if target.picture == Some(picture) {
            return;
        }
        target.picture = Some(picture);
        self.reductions += 1;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumap focus picture"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lumap focus picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
            renderer.paint(key, FORMAT, &mut pass);
        }
        self.reduce(key, &mut encoder);
        self.queue.submit(Some(encoder.finish()));
    }

    /// How many times a picture and its levels have been made: still scenes do not move it.
    #[must_use]
    pub fn reductions(&self) -> u64 {
        self.reductions
    }

    /// Drops focus targets whose keys are no longer active.
    pub fn retain_targets(&mut self, keep: impl Fn(&str) -> bool) {
        self.targets.retain(|k, _| keep(k));
    }

    /// Returns `(full_mip_view, optics_view, width, height, top_mip_level)` for a prepared target.
    #[must_use]
    pub fn target_views(
        &self,
        key: &str,
    ) -> Option<(wgpu::TextureView, wgpu::TextureView, u32, u32, f32)> {
        let t = self.targets.get(key)?;
        Some((
            t.full_view.clone(),
            t.optics_view.clone(),
            t.width,
            t.height,
            t.level_views.len().saturating_sub(1) as f32,
        ))
    }

    /// Readies `key` using full [`RoomOptics`] (blur + cast shadows + ambient washout).
    fn prepare_optics(
        &mut self,
        key: &str,
        width: u32,
        height: u32,
        optics: &Arc<RoomOptics>,
        scale: f32,
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        let max_dim = self.device.limits().max_texture_dimension_2d.max(1);
        let (width, height) = (width.clamp(1, max_dim), height.clamp(1, max_dim));
        if !self.blur.contains_key(&format) {
            let p = pipeline(
                &self.device,
                &self.pipeline_layout,
                &self.module,
                "fs_blur",
                format,
            );
            self.blur.insert(format, p);
        }
        let max_blur = optics.max_blur();
        let want_levels = if max_blur * scale < 0.5 {
            1
        } else {
            let max_radius = (max_blur * scale).min(MAX_RADIUS);
            let lod_levels = ((2.0 * max_radius).log2().ceil() as u32).saturating_add(1);
            lod_levels.clamp(1, levels(width, height))
        };
        let fresh = self.targets.get(key).is_some_and(|t| {
            t.width == width
                && t.height == height
                && t.level_views.len() as u32 == want_levels
                && (Arc::ptr_eq(&t.optics, optics) || *t.optics == **optics)
        });
        if !fresh {
            let target = self.target(width, height, want_levels, optics);
            self.targets.insert(key.to_string(), target);
        }
        let target = &self.targets[key];
        let top = (target.level_views.len() - 1) as f32;
        self.queue.write_buffer(
            &target.uniforms,
            0,
            bytemuck::bytes_of(&FocusUniforms {
                info: [scale, top, MAX_RADIUS, 0.0],
            }),
        );
        target.level_views[0].clone()
    }

    /// Makes the mip levels of `key`'s picture, once it is drawn.
    fn reduce(&self, key: &str, encoder: &mut wgpu::CommandEncoder) {
        let Some(target) = self.targets.get(key) else {
            return;
        };
        for (i, bind_group) in target.down.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lumap focus level"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.level_views[i + 1],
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
            pass.set_pipeline(&self.down);
            pass.set_bind_group(0, bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Draws `key`'s blurred picture into `pass`, whose target is in `format`. Does nothing if
    /// `key` was never prepared for that format.
    pub fn paint(&self, key: &str, format: wgpu::TextureFormat, pass: &mut wgpu::RenderPass<'_>) {
        let (Some(target), Some(pipeline)) = (self.targets.get(key), self.blur.get(&format)) else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &target.blur, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Blurs `img` by `field` and reads it back: the headless path, for the tests.
    pub fn blur_image(
        &mut self,
        img: &RgbaImage,
        field: &Arc<BlurField>,
        scale: f32,
    ) -> Result<RgbaImage, GpuError> {
        let optics = Arc::new(RoomOptics::from_blur((**field).clone()));
        self.simulate_image(img, &optics, scale)
    }

    /// Applies [`RoomOptics`] (focus blur + cast shadow + ambient washout) to `img` on the GPU.
    pub fn simulate_image(
        &mut self,
        img: &RgbaImage,
        optics: &Arc<RoomOptics>,
        scale: f32,
    ) -> Result<RgbaImage, GpuError> {
        let (width, height) = img.dimensions();
        let key = "image";
        self.prepare_optics(key, width, height, optics, scale, FORMAT);
        let target = &self.targets[key];
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            img.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            extent(width, height),
        );
        let out = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap focus readback"),
            size: extent(width, height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = out.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumap focus"),
            });
        self.reduce(key, &mut encoder);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lumap focus blur"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
            self.paint(key, FORMAT, &mut pass);
        }
        let row = (width * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumap focus readback"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &out,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            extent(width, height),
        );
        self.queue.submit(Some(encoder.finish()));
        read(&self.device, &buffer, width, height, row)
    }

    fn target(
        &self,
        width: u32,
        height: u32,
        level_count: u32,
        optics: &Arc<RoomOptics>,
    ) -> Target {
        let count = level_count.clamp(1, levels(width, height));
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap focus picture"),
            size: extent(width, height),
            mip_level_count: count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let level_views: Vec<wgpu::TextureView> = (0..count)
            .map(|i| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("lumap focus level"),
                    base_mip_level: i,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let all = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let (fw, fh) = (optics.blur.width.max(1), optics.blur.height.max(1));
        let mut bytes = optics_bytes(optics);
        bytes.resize((fw * fh * 4) as usize, 0);
        let radius = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap focus optics"),
            size: extent(fw, fh),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &radius,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(fw * 4),
                rows_per_image: Some(fh),
            },
            extent(fw, fh),
        );
        let radius = radius.create_view(&wgpu::TextureViewDescriptor::default());
        let uniforms = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumap focus uniforms"),
            size: size_of::<FocusUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = |img: &wgpu::TextureView| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lumap focus"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniforms.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(img),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&radius),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };
        let down = level_views[..level_views.len() - 1]
            .iter()
            .map(&group)
            .collect();
        let blur = group(&all);
        Target {
            texture,
            level_views,
            full_view: all,
            optics_view: radius,
            down,
            blur,
            uniforms,
            optics: Arc::clone(optics),
            width,
            height,
            picture: None,
            used: self.clock.now(),
        }
    }
}

/// The rows of a mapped readback `buffer`, `row` bytes apart, as an image.
fn read(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    width: u32,
    height: u32,
    row: u32,
) -> Result<RgbaImage, GpuError> {
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| GpuError::Readback(e.to_string()))?;
    rx.recv()
        .map_err(|e| GpuError::Readback(e.to_string()))?
        .map_err(|e| GpuError::Readback(e.to_string()))?;
    let data = slice
        .get_mapped_range()
        .map_err(|e| GpuError::Readback(e.to_string()))?;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let start = (y * row) as usize;
        pixels.extend_from_slice(&data[start..start + (width * 4) as usize]);
    }
    drop(data);
    buffer.unmap();
    RgbaImage::from_raw(width, height, pixels)
        .ok_or_else(|| GpuError::Readback("size mismatch".into()))
}

fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fragment: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lumap focus"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::print_stderr)]
mod tests {
    use super::super::tests::{checker, half, spread};
    use super::*;

    #[test]
    fn the_gpu_blurs_as_the_reference_does() {
        let ctx = match crate::gpu::GpuContext::headless() {
            Ok(ctx) => ctx,
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping the GPU focus blur: {e}");
                return;
            }
        };
        let mut blur = FocusBlur::new(ctx.device, ctx.queue);
        let img = checker(128, 64);
        let field = Arc::new(half(12.0));
        let out = blur.blur_image(&img, &field, 1.0).unwrap();
        // The sharp quarter comes through untouched (to a rounding step).
        for y in 0..64 {
            for x in 0..32 {
                let (a, b) = (out.get_pixel(x, y).0[0], img.get_pixel(x, y).0[0]);
                assert!(a.abs_diff(b) <= 1, "({x}, {y}): {a} vs {b}");
            }
        }
        // The soft quarter loses its detail, as the reference's does.
        assert!(spread(&out, 96..124) < spread(&img, 96..124) * 0.1);
        // Away from where the blur ramps up, the two agree.
        let cpu = super::super::blur(&img, &field, 1.0);
        let worst = (0..64)
            .flat_map(|y| (0..32).chain(96..128).map(move |x| (x, y)))
            .map(|(x, y)| out.get_pixel(x, y).0[0].abs_diff(cpu.get_pixel(x, y).0[0]))
            .max()
            .unwrap_or(0);
        assert!(worst <= 24, "GPU and reference differ by {worst}");
        // Again, the target is reused.
        let again = blur.blur_image(&img, &field, 1.0).unwrap();
        assert_eq!(again, out);
    }
}
