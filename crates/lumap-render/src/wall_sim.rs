//! Real-time 60 FPS GPU compositor & CPU reference for lumap's Offline Simulated Wall Mini-Window.
//!
//! Blends up to [`MAX_SIM_PROJECTORS`] focus-blurred projector outputs onto a scanned room photo
//! with physical wall albedo recovery, cast shadows, an adjustable room-ambient daylight slider,
//! split-wipe comparison, and virtual controller lightbar wall spill.

use crate::focus::MAX_RADIUS;
#[cfg(test)]
use crate::gpu::GpuError;
use std::collections::HashMap;

/// Maximum projectors simultaneously composited in `AllProjectors` room view.
pub const MAX_SIM_PROJECTORS: usize = 4;

/// Composite mode rendered by `wall_sim.wgsl` and [`shade_wall_sim_pixel`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WallSimMode {
    /// Physical wall albedo + projected light + cast shadows + controller glow.
    #[default]
    SimulatedWall,
    /// Raw black-backed projector composite (`proj_sum` over `#000000`).
    RawProjector,
    /// Interactive divider comparing bare wall vs. simulated projected wall.
    SplitWipeCompare,
}

impl WallSimMode {
    /// Short pill label for the mini-window bottom micro-bar.
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::SimulatedWall => "Wall Sim",
            Self::RawProjector => "Raw",
            Self::SplitWipeCompare => "Wipe",
        }
    }

    /// Descriptive label for context menus & tooltips.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SimulatedWall => "Simulated Real Wall",
            Self::RawProjector => "Raw Projector Output",
            Self::SplitWipeCompare => "Split Wipe Compare",
        }
    }
}

/// Uniform block matching `crates/lumap-render/src/shaders/wall_sim.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WallSimUniforms {
    /// `[mode, split_vertical, optics_enabled, proj_count]`.
    pub flags: [u32; 4],
    /// `[split_x, ambient_level (<0 = MeasuredFromScan), projector_gain, view_aspect]`.
    pub scalars: [f32; 4],
    /// Picture pixels per projector pixel for up to 4 projectors.
    pub proj_scales: [f32; 4],
    /// Top mip level for up to 4 projectors.
    pub proj_top_mips: [f32; 4],
    /// `[ctrl_pos.x, ctrl_pos.y (<0 = hidden), ctrl_intensity, is_all_projectors (0|1)]`.
    pub ctrl_geom: [f32; 4],
    /// `[ctrl_rgb.r, ctrl_rgb.g, ctrl_rgb.b, max_blur_radius]`.
    pub ctrl_color: [f32; 4],
}

/// CPU reference shading function mirroring `wall_sim.wgsl` exactly for headless parity tests.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn shade_wall_sim_pixel(
    mode: WallSimMode,
    split_x: f32,
    split_vertical: bool,
    ambient_level: f32,
    projector_gain: f32,
    uv: [f32; 2],
    room_rgb: [f32; 3],
    wb: [f32; 3],
    proj_sum: [f32; 3],
    ctrl_pos: Option<[f32; 2]>,
    ctrl_rgb: [f32; 3],
    ctrl_intensity: f32,
    view_aspect: f32,
) -> [u8; 4] {
    if mode == WallSimMode::RawProjector {
        return [
            to_u8(proj_sum[0]),
            to_u8(proj_sum[1]),
            to_u8(proj_sum[2]),
            255,
        ];
    }
    let albedo = [
        (room_rgb[0] / wb[0].max(0.20)).clamp(0.06, 1.0),
        (room_rgb[1] / wb[0].max(0.20)).clamp(0.06, 1.0),
        (room_rgb[2] / wb[0].max(0.20)).clamp(0.06, 1.0),
    ];
    let amb = if ambient_level < 0.0 {
        wb[1]
    } else {
        let a = ambient_level.clamp(0.0, 1.0).powf(1.35);
        0.035 + (0.92 - 0.035) * a
    };
    let bare = [
        albedo[0] * (amb * 0.85 + 0.04) + amb * 0.08,
        albedo[1] * (amb * 0.85 + 0.04) + amb * 0.08,
        albedo[2] * (amb * 0.85 + 0.04) + amb * 0.08,
    ];
    let wash = amb * 0.32;
    let atten = 1.0 - wash * 0.45;
    let mut sim = [0.0f32; 3];
    for c in 0..3 {
        let refl = proj_sum[c] * (0.28 + (albedo[c] - 0.28) * 0.78) * projector_gain;
        let v = bare[c] + refl * atten;
        sim[c] = v / (1.0 + (v - 0.90).max(0.0) * 0.65);
    }
    if let Some(cp) = ctrl_pos.filter(|p| p[0] >= 0.0 && p[1] >= 0.0 && ctrl_intensity > 0.0) {
        let dx = (uv[0] - cp[0]) * view_aspect.max(0.1);
        let dy = uv[1] - cp[1];
        let d2 = dx * dx + dy * dy;
        let spill = (-d2 / 0.0009).exp() * 0.95 + (-d2 / 0.012).exp() * 0.35;
        let dim = 1.0 - amb * 0.60;
        for c in 0..3 {
            sim[c] += ctrl_rgb[c] * ctrl_intensity * spill * dim;
        }
    }
    let out = match mode {
        WallSimMode::SplitWipeCompare => {
            let axis = if split_vertical { uv[0] } else { uv[1] };
            if (axis - split_x).abs() < 0.0035 {
                [0.84, 1.0, 0.25]
            } else if axis >= split_x {
                sim
            } else {
                bare
            }
        }
        WallSimMode::SimulatedWall | WallSimMode::RawProjector => sim,
    };
    [to_u8(out[0]), to_u8(out[1]), to_u8(out[2]), 255]
}

fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Encodes normalized projector `(u, v)` into `Rgba8Unorm` 16-bit split bytes (`[0; 4]` = invalid).
#[must_use]
pub fn encode_corr_uv(uv: Option<[f32; 2]>) -> [u8; 4] {
    let Some([u, v]) = uv.filter(|p| {
        p[0].is_finite()
            && p[1].is_finite()
            && p[0] >= 0.0
            && p[0] <= 1.0
            && p[1] >= 0.0
            && p[1] <= 1.0
    }) else {
        return [0, 0, 0, 0];
    };
    let eu = 1_u16 + (u * 65534.0).round() as u16;
    let ev = 1_u16 + (v * 65534.0).round() as u16;
    [
        (eu >> 8) as u8,
        (eu & 0xff) as u8,
        (ev >> 8) as u8,
        (ev & 0xff) as u8,
    ]
}

/// Downscales camera-to-projector correspondence into packed `Rgba8Unorm` UV texture bytes.
#[must_use]
pub fn build_corr_uv_bytes(
    cam_w: u32,
    cam_h: u32,
    max_w: u32,
    lookup: impl Fn(u32, u32) -> Option<[f32; 2]>,
) -> (u32, u32, Vec<u8>) {
    let cw = cam_w.max(1);
    let ch = cam_h.max(1);
    let dw = cw.min(max_w.max(1));
    let dh = ((u64::from(dw) * u64::from(ch)) / u64::from(cw)).max(1) as u32;
    let mut out = Vec::with_capacity((dw * dh * 4) as usize);
    for y in 0..dh {
        let sy = ((u64::from(y) * u64::from(ch)) / u64::from(dh)) as u32;
        for x in 0..dw {
            let sx = ((u64::from(x) * u64::from(cw)) / u64::from(dw)) as u32;
            out.extend_from_slice(&encode_corr_uv(lookup(sx.min(cw - 1), sy.min(ch - 1))));
        }
    }
    (dw, dh, out)
}

/// Packs `(white, black, unreached_transmission, relief)` into `Rgba8Unorm` bytes for `room_wb`.
#[must_use]
pub fn build_room_wb_bytes(
    w: u32,
    h: u32,
    white: &[u8],
    black: &[u8],
    src_w: u32,
    src_h: u32,
    unreached: Option<&[u8]>,
) -> Vec<u8> {
    let (tw, th, sw, sh) = (w.max(1), h.max(1), src_w.max(1), src_h.max(1));
    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th {
        let sy = ((u64::from(y) * u64::from(sh)) / u64::from(th)).min(u64::from(sh - 1)) as usize;
        for x in 0..tw {
            let sx =
                ((u64::from(x) * u64::from(sw)) / u64::from(tw)).min(u64::from(sw - 1)) as usize;
            let idx = sy * sw as usize + sx;
            let wr = white.get(idx).copied().unwrap_or(200);
            let bg = black.get(idx).copied().unwrap_or(16);
            let shadow = unreached.and_then(|u| u.get(idx).copied()).unwrap_or(0);
            let trans = if shadow > 0 { 22_u8 } else { 255_u8 };
            out.extend_from_slice(&[wr, bg, trans, 0]);
        }
    }
    out
}

/// Input views for one projector slot during `WallSimGpu::prepare`.
pub struct ProjectorSlot<'a> {
    /// Focus-blurred texture view (all mips).
    pub image: &'a wgpu::TextureView,
    /// Optics radius/shadow/washout texture view.
    pub optics: &'a wgpu::TextureView,
    /// Uniform scale (`pic_px / proj_px`).
    pub scale: f32,
    /// Top mip level in `image`.
    pub top_mip: f32,
}

/// Static scan inputs needed only when `scan_key` changes for a mini-window target.
pub struct WallSimStaticData<'a> {
    /// Pointer/version key identifying this scan & viewpoint snapshot.
    pub scan_key: u64,
    /// Photo dimensions `[width, height]`.
    pub dims: [u32; 2],
    /// RGBA8 room photo bytes.
    pub room_photo: &'a [u8],
    /// RGBA8 packed `(white, black, unreached_trans, relief)` bytes of size `dims`.
    pub room_wb: &'a [u8],
    /// Packed `corr_uv` maps `[width, height, rgba_bytes]` per active projector slot (`0..=4`).
    pub corr_uvs: &'a [(u32, u32, Vec<u8>)],
}

struct Target {
    scan_key: u64,
    dims: [u32; 2],
    room_photo: wgpu::TextureView,
    room_wb: wgpu::TextureView,
    corr_uvs: Vec<wgpu::TextureView>,
    uniforms: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
}

/// Persistent GPU compositor resource for the Offline Simulated Wall Mini-Window.
pub struct WallSimGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    sampler: wgpu::Sampler,
    layout: wgpu::BindGroupLayout,
    module: wgpu::ShaderModule,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    dummy_black: wgpu::TextureView,
    dummy_optics: wgpu::TextureView,
    dummy_uv: wgpu::TextureView,
    targets: HashMap<String, Target>,
}

impl WallSimGpu {
    /// Creates GPU pipelines & fallback 1x1 dummy textures.
    #[must_use]
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumap wall sim"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let mut entries = vec![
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
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ];
        for b in 2..=15 {
            entries.push(tex_entry(b));
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumap wall sim"),
            entries: &entries,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumap wall sim"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/wall_sim.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumap wall sim"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let dummy_black = solid_view(&device, &queue, "dummy black", 1, 1, &[0, 0, 0, 255]);
        let dummy_optics = solid_view(&device, &queue, "dummy optics", 1, 1, &[0, 255, 0, 0]);
        let dummy_uv = solid_view(&device, &queue, "dummy uv", 1, 1, &[0, 0, 0, 0]);
        Self {
            device,
            queue,
            sampler,
            layout,
            module,
            pipeline_layout,
            pipelines: HashMap::new(),
            dummy_black,
            dummy_optics,
            dummy_uv,
            targets: HashMap::new(),
        }
    }

    /// Drops cached targets no longer matching `keep`.
    pub fn retain_targets(&mut self, keep: impl Fn(&str) -> bool) {
        self.targets.retain(|k, _| keep(k));
    }

    /// Updates static scan textures (when `scan_key` changed) and dynamic uniforms + bind group.
    pub fn prepare(
        &mut self,
        key: &str,
        format: wgpu::TextureFormat,
        static_data: Option<WallSimStaticData<'_>>,
        slots: &[ProjectorSlot<'_>],
        mut uniforms: WallSimUniforms,
    ) {
        self.ensure_pipeline(format);
        if let Some(data) = static_data {
            let needs_rebuild = self
                .targets
                .get(key)
                .is_none_or(|t| t.scan_key != data.scan_key || t.dims != data.dims);
            if needs_rebuild {
                let target = self.build_target(&data);
                self.targets.insert(key.to_string(), target);
            }
        } else if !self.targets.contains_key(key) {
            let dummy = WallSimStaticData {
                scan_key: 0,
                dims: [1, 1],
                room_photo: &[0, 0, 0, 255],
                room_wb: &[255, 0, 255, 0],
                corr_uvs: &[],
            };
            let target = self.build_target(&dummy);
            self.targets.insert(key.to_string(), target);
        }
        let Some(target) = self.targets.get_mut(key) else {
            return;
        };
        let count = slots.len().min(MAX_SIM_PROJECTORS);
        uniforms.flags[3] = count as u32;
        uniforms.ctrl_color[3] = MAX_RADIUS;
        for (i, slot) in slots.iter().take(MAX_SIM_PROJECTORS).enumerate() {
            uniforms.proj_scales[i] = slot.scale;
            uniforms.proj_top_mips[i] = slot.top_mip;
        }
        self.queue
            .write_buffer(&target.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let bg = create_wall_sim_bind_group(
            &self.device,
            &self.layout,
            &self.sampler,
            target,
            slots,
            (&self.dummy_black, &self.dummy_optics, &self.dummy_uv),
        );
        target.bind_group = Some(bg);
    }

    /// Renders the prepared composite into the active render pass.
    pub fn paint(&self, key: &str, format: wgpu::TextureFormat, pass: &mut wgpu::RenderPass<'_>) {
        let (Some(target), Some(pipeline)) = (self.targets.get(key), self.pipelines.get(&format))
        else {
            return;
        };
        let Some(bg) = &target.bind_group else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bg, &[]);
        pass.draw(0..3, 0..1);
    }

    fn ensure_pipeline(&mut self, format: wgpu::TextureFormat) {
        if self.pipelines.contains_key(&format) {
            return;
        }
        let p = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lumap wall sim"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.module,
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
        self.pipelines.insert(format, p);
    }

    fn build_target(&self, data: &WallSimStaticData<'_>) -> Target {
        let [w, h] = data.dims;
        let room_photo = solid_view(
            &self.device,
            &self.queue,
            "wall photo",
            w,
            h,
            data.room_photo,
        );
        let room_wb = solid_view(&self.device, &self.queue, "wall wb", w, h, data.room_wb);
        let corr_uvs = data
            .corr_uvs
            .iter()
            .take(MAX_SIM_PROJECTORS)
            .map(|(uw, uh, bytes)| {
                solid_view(&self.device, &self.queue, "wall corr uv", *uw, *uh, bytes)
            })
            .collect();
        let uniforms = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wall sim uniforms"),
            size: size_of::<WallSimUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Target {
            scan_key: data.scan_key,
            dims: data.dims,
            room_photo,
            room_wb,
            corr_uvs,
            uniforms,
            bind_group: None,
        }
    }

    /// Headless smoke helper confirming pipeline creation compiles WGSL on available GPU.
    #[cfg(test)]
    pub fn smoke_compile(&mut self) -> Result<(), GpuError> {
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal = self.device.push_error_scope(wgpu::ErrorFilter::Internal);
        self.ensure_pipeline(wgpu::TextureFormat::Rgba8Unorm);
        let internal = pollster::block_on(internal.pop());
        let validation = pollster::block_on(validation.pop());
        if let Some(err) = validation.or(internal) {
            return Err(GpuError::Device(err.to_string()));
        }
        Ok(())
    }
}

fn create_wall_sim_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    target: &Target,
    slots: &[ProjectorSlot<'_>],
    dummies: (&wgpu::TextureView, &wgpu::TextureView, &wgpu::TextureView),
) -> wgpu::BindGroup {
    let (dummy_black, dummy_optics, dummy_uv) = dummies;
    let imgs: [&wgpu::TextureView; MAX_SIM_PROJECTORS] =
        std::array::from_fn(|i| slots.get(i).map_or(dummy_black, |s| s.image));
    let opts: [&wgpu::TextureView; MAX_SIM_PROJECTORS] =
        std::array::from_fn(|i| slots.get(i).map_or(dummy_optics, |s| s.optics));
    let uvs: [&wgpu::TextureView; MAX_SIM_PROJECTORS] =
        std::array::from_fn(|i| target.corr_uvs.get(i).unwrap_or(dummy_uv));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lumap wall sim bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: target.uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&target.room_photo),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&target.room_wb),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(imgs[0]),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(imgs[1]),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(imgs[2]),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(imgs[3]),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::TextureView(opts[0]),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: wgpu::BindingResource::TextureView(opts[1]),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::TextureView(opts[2]),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::TextureView(opts[3]),
            },
            wgpu::BindGroupEntry {
                binding: 12,
                resource: wgpu::BindingResource::TextureView(uvs[0]),
            },
            wgpu::BindGroupEntry {
                binding: 13,
                resource: wgpu::BindingResource::TextureView(uvs[1]),
            },
            wgpu::BindGroupEntry {
                binding: 14,
                resource: wgpu::BindingResource::TextureView(uvs[2]),
            },
            wgpu::BindGroupEntry {
                binding: 15,
                resource: wgpu::BindingResource::TextureView(uvs[3]),
            },
        ],
    })
}

fn solid_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    w: u32,
    h: u32,
    bytes: &[u8],
) -> wgpu::TextureView {
    let (w, h) = (w.max(1), h.max(1));
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let expected = (w * h * 4) as usize;
    let padded;
    let src = if bytes.len() == expected {
        bytes
    } else {
        let mut buf = bytes.to_vec();
        buf.resize(expected, 0);
        padded = buf;
        &padded
    };
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        src,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        size,
    );
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::print_stderr)]
mod tests {
    use super::*;

    #[test]
    fn wall_sim_shade_handles_midnight_daylight_and_measured_ambient() {
        let night = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            0.0,
            1.25,
            [0.5, 0.5],
            [0.6, 0.5, 0.4],
            [0.8, 0.1, 1.0],
            [0.8, 0.0, 0.0],
            None,
            [0.0; 3],
            0.0,
            1.77,
        );
        let day = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            1.0,
            1.25,
            [0.5, 0.5],
            [0.6, 0.5, 0.4],
            [0.8, 0.1, 1.0],
            [0.0, 0.0, 0.0],
            None,
            [0.0; 3],
            0.0,
            1.77,
        );
        assert!(day[2] > night[2], "daylight lifts bare wall blue floor");
        assert!(
            night[0] > night[1],
            "projected red reflects off wall albedo"
        );

        let meas = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            -1.0,
            1.25,
            [0.5, 0.5],
            [0.5, 0.5, 0.5],
            [0.8, 0.5, 1.0],
            [0.0, 0.0, 0.0],
            None,
            [0.0; 3],
            0.0,
            1.77,
        );
        assert!((75..=100).contains(&meas[0]), "got {}", meas[0]);
        let meas_dark = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            -1.0,
            1.25,
            [0.5, 0.5],
            [0.5, 0.5, 0.5],
            [0.8, 0.05, 1.0],
            [0.0, 0.0, 0.0],
            None,
            [0.0; 3],
            0.0,
            1.77,
        );
        assert!(meas_dark[0] < 30, "got {}", meas_dark[0]);
    }

    #[test]
    fn wall_sim_shade_handles_raw_and_split_wipe() {
        let raw = shade_wall_sim_pixel(
            WallSimMode::RawProjector,
            0.5,
            true,
            0.9,
            1.25,
            [0.5, 0.5],
            [0.9, 0.9, 0.9],
            [0.8, 0.8, 1.0],
            [0.0, 0.0, 0.0],
            None,
            [0.0; 3],
            0.0,
            1.77,
        );
        assert_eq!(raw, [0, 0, 0, 255]);

        let left = shade_wall_sim_pixel(
            WallSimMode::SplitWipeCompare,
            0.5,
            true,
            0.0,
            1.25,
            [0.2, 0.5],
            [0.4, 0.4, 0.4],
            [0.8, 0.05, 1.0],
            [0.9, 0.0, 0.0],
            None,
            [0.0; 3],
            0.0,
            1.77,
        );
        let right = shade_wall_sim_pixel(
            WallSimMode::SplitWipeCompare,
            0.5,
            true,
            0.0,
            1.25,
            [0.8, 0.5],
            [0.4, 0.4, 0.4],
            [0.8, 0.05, 1.0],
            [0.9, 0.0, 0.0],
            None,
            [0.0; 3],
            0.0,
            1.77,
        );
        assert!(right[0] > left[0] + 100);
    }

    #[test]
    fn wall_sim_shade_adds_virtual_controller_lightbar_glow() {
        let no_ctrl = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            0.0,
            1.25,
            [0.4, 0.4],
            [0.4, 0.4, 0.4],
            [0.8, 0.05, 1.0],
            [0.0, 0.0, 0.0],
            None,
            [0.0, 0.5, 1.0],
            1.0,
            1.77,
        );
        let with_ctrl = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            0.0,
            1.25,
            [0.4, 0.4],
            [0.4, 0.4, 0.4],
            [0.8, 0.05, 1.0],
            [0.0, 0.0, 0.0],
            Some([0.4, 0.4]),
            [0.0, 0.5, 1.0],
            1.0,
            1.77,
        );
        assert!(with_ctrl[2] > no_ctrl[2] + 150);

        let hidden_y = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            0.0,
            1.25,
            [0.5, 0.0],
            [0.4, 0.4, 0.4],
            [0.8, 0.05, 1.0],
            [0.0, 0.0, 0.0],
            Some([0.5, -1.0]),
            [0.0, 0.5, 1.0],
            1.0,
            1.77,
        );
        let hidden_none = shade_wall_sim_pixel(
            WallSimMode::SimulatedWall,
            0.5,
            true,
            0.0,
            1.25,
            [0.5, 0.0],
            [0.4, 0.4, 0.4],
            [0.8, 0.05, 1.0],
            [0.0, 0.0, 0.0],
            None,
            [0.0, 0.5, 1.0],
            1.0,
            1.77,
        );
        assert_eq!(hidden_y, hidden_none);
    }

    #[test]
    fn corr_uv_packs_and_respects_invalid_sentinel() {
        assert_eq!(encode_corr_uv(None), [0, 0, 0, 0]);
        assert_eq!(encode_corr_uv(Some([-0.1, 0.5])), [0, 0, 0, 0]);
        let enc = encode_corr_uv(Some([0.5, 0.25]));
        assert_ne!(enc, [0, 0, 0, 0]);
        let (w, h, bytes) =
            build_corr_uv_bytes(64, 36, 32, |x, y| Some([x as f32 / 64.0, y as f32 / 36.0]));
        assert_eq!((w, h, bytes.len()), (32, 18, 32 * 18 * 4));
    }

    #[test]
    fn wall_sim_gpu_compiles_wgsl_when_headless_gpu_available() {
        let ctx = match crate::gpu::GpuContext::headless() {
            Ok(ctx) => ctx,
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping GPU wall_sim shader compile: {e}");
                return;
            }
        };
        let mut gpu = WallSimGpu::new(ctx.device, ctx.queue);
        gpu.smoke_compile().unwrap();
    }
}
