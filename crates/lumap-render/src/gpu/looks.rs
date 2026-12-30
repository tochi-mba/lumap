//! Looks drawn by the graphics card, at whatever size they are asked for
//! (`docs/adr/0018-looks-drawn-by-the-graphics-card.md`).
//!
//! A [`LookPicture`] says what to draw; [`LookPicture::by_processor`] and [`LookPainter`] both
//! draw it. The processor's drawing is the specification and stays: for thumbnails, for the
//! phone, for looks with no shader yet and for a card that refuses one.
//! `tests/look_parity.rs` holds the two together.
//!
//! `Gpu` owns a [`LookPainter`] via `Gpu::look_painter`; live surfaces are not yet wired to
//! it (`todo/looks-drawn-by-the-graphics-card.md`).

use super::{GpuError, COMPOSITE_FORMAT};
use crate::gpu_read::Reading;
use image::RgbaImage;
use lumap_core::project::GeneratorKind;
pub use lumap_sources::generator::LookPicture;
use std::f64::consts::TAU;
use wgpu::util::DeviceExt;

const COMMON: &str = include_str!("../shaders/look_common.wgsl");

/// Longest side of a look texture painted on the graphics card.
pub const LOOK_MAX_SIDE: u32 = 1920;

/// Plain-words notice shown when this graphics card refused one or more look shaders.
pub const REFUSED_NOTE: &str = "Looks are drawn by the processor on this computer";

/// Clamps a requested look size to at least 2x2 and at most [`LOOK_MAX_SIDE`] on its long side,
/// keeping its aspect ratio.
#[must_use]
pub fn cap_look_size(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (width.max(2), height.max(2));
    let long = w.max(h);
    if long <= LOOK_MAX_SIDE {
        return (w, h);
    }
    let scale = f64::from(LOOK_MAX_SIDE) / f64::from(long);
    let nw = (f64::from(w) * scale).round().max(2.0) as u32;
    let nh = (f64::from(h) * scale).round().max(2.0) as u32;
    (nw.min(LOOK_MAX_SIDE), nh.min(LOOK_MAX_SIDE))
}

/// A look the card can draw.
struct Shader {
    kind: GeneratorKind,
    /// Its `fs_main`, after [`COMMON`].
    wgsl: &'static str,
    /// Per-frame values worked out in `f64` and wrapped to each look's own period.
    phases: fn(f64) -> [f32; 4],
}

/// Every look the card can draw. A kind that is not here is the processor's.
const SHADERS: [Shader; 7] = [
    Shader {
        kind: GeneratorKind::Plasma,
        wgsl: include_str!("../shaders/look_plasma.wgsl"),
        phases: plasma_phases,
    },
    Shader {
        kind: GeneratorKind::ColorCycle,
        wgsl: include_str!("../shaders/look_color_cycle.wgsl"),
        phases: color_cycle_phases,
    },
    Shader {
        kind: GeneratorKind::Radar,
        wgsl: include_str!("../shaders/look_radar.wgsl"),
        phases: radar_phases,
    },
    Shader {
        kind: GeneratorKind::GridPulse,
        wgsl: include_str!("../shaders/look_grid_pulse.wgsl"),
        phases: grid_pulse_phases,
    },
    Shader {
        kind: GeneratorKind::EdgeChase,
        wgsl: include_str!("../shaders/look_edge_chase.wgsl"),
        phases: edge_chase_phases,
    },
    Shader {
        kind: GeneratorKind::Outline,
        wgsl: include_str!("../shaders/look_outline.wgsl"),
        phases: outline_phases,
    },
    Shader {
        kind: GeneratorKind::Scan,
        wgsl: include_str!("../shaders/look_scan.wgsl"),
        phases: scan_phases,
    },
];

/// The part of each of plasma's four waves that depends on the time.
fn plasma_phases(t: f64) -> [f32; 4] {
    // Wrapped while there are 64 bits: in the 32 the shader has, a look that has run for
    // days would move in visible steps, and a quick one sooner.
    [t, -1.3 * t, 0.7 * t, -2.0 * t].map(|p| p.rem_euclid(TAU) as f32)
}

/// Hue shift for `ColorCycle`, wrapped to `0..1`.
fn color_cycle_phases(t: f64) -> [f32; 4] {
    [(t * 0.1).rem_euclid(1.0) as f32, 0.0, 0.0, 0.0]
}

/// Sweep angle and three blip echo intensities for `Radar`.
fn radar_phases(t: f64) -> [f32; 4] {
    const BLIPS: [(f64, f64); 3] = [(0.22, -0.14), (-0.30, 0.18), (0.11, 0.32)];
    let sweep = (t * 1.5).rem_euclid(TAU);
    let echo = |(bx, by): (f64, f64)| {
        let b_ang = by.atan2(bx).rem_euclid(TAU);
        let b_behind = (sweep - b_ang).rem_euclid(TAU) / TAU;
        (1.0 - b_behind).powi(2) as f32
    };
    [sweep as f32, echo(BLIPS[0]), echo(BLIPS[1]), echo(BLIPS[2])]
}

/// Pulse brightness factor in `0..=1` for `GridPulse`.
fn grid_pulse_phases(t: f64) -> [f32; 4] {
    let pulse = (t * 2.0).sin().mul_add(0.5, 0.5);
    [pulse as f32, 0.0, 0.0, 0.0]
}

/// Perimeter head position in `0..4` for `EdgeChase`.
fn edge_chase_phases(t: f64) -> [f32; 4] {
    [(t * 1.2).rem_euclid(4.0) as f32, 0.0, 0.0, 0.0]
}

/// Breathing border width for `Outline`.
fn outline_phases(t: f64) -> [f32; 4] {
    let width = 0.03 + 0.07 * (t * 1.5).sin().mul_add(0.5, 0.5);
    [width as f32, 0.0, 0.0, 0.0]
}

/// Across and down sweep bar positions for `Scan`.
fn scan_phases(t: f64) -> [f32; 4] {
    let turn = (t * 0.5).rem_euclid(2.0);
    let across = if turn < 1.5 { turn } else { turn - 2.0 };
    let down = if turn < 0.5 { turn + 1.0 } else { turn - 1.0 };
    [across as f32, down as f32, 0.0, 0.0]
}

fn look_uniforms(look: &LookPicture, phases: fn(f64) -> [f32; 4]) -> LookUniforms {
    let (w, h) = look.size();
    // As `render_live` dims a look with no beat response of its own. 1 while nothing plays.
    let gain = look.pulse.pump();
    // What is not a number is black, as it is once the processor makes a byte of it.
    let part = |c: f32| {
        if c.is_nan() {
            0.0
        } else {
            c.clamp(0.0, 1.0) * 255.0
        }
    };
    let [r, g, b, a] = look.color;
    LookUniforms {
        size: [w as f32, h as f32, 0.0, 0.0],
        ink: [part(r * gain), part(g * gain), part(b * gain), part(a)],
        phases: phases(look.time),
    }
}

/// `Look` in `look_common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LookUniforms {
    size: [f32; 4],
    ink: [f32; 4],
    phases: [f32; 4],
}

/// Draws looks on the graphics card.
pub struct LookPainter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    /// One for each of [`SHADERS`], in its order; `None` where this card refused it.
    pipelines: Vec<Option<wgpu::RenderPipeline>>,
}

impl LookPainter {
    /// Builds every look's shader. One this card refuses is told to the log once and left to
    /// the processor.
    #[must_use]
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumap look"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipelines = SHADERS
            .iter()
            .map(|s| {
                pipeline(&device, &layout, s.wgsl)
                    .inspect_err(|e| {
                        log::warn!(
                            "{} is drawn by the processor on this computer: {e}",
                            s.kind.label()
                        );
                    })
                    .ok()
            })
            .collect();
        Self {
            device,
            queue,
            layout,
            pipelines,
        }
    }

    /// True when a shader exists for `kind` (whether or not this card accepted it).
    #[must_use]
    pub fn has_shader(kind: GeneratorKind) -> bool {
        SHADERS.iter().any(|s| s.kind == kind)
    }

    /// True when this card can draw `look` right now.
    #[must_use]
    pub fn can_paint(&self, look: &LookPicture) -> bool {
        self.find(look).is_some()
    }

    /// True when this card refused at least one look shader.
    #[must_use]
    pub fn any_refused(&self) -> bool {
        self.pipelines.iter().any(Option::is_none)
    }

    /// Plain-words notice for Rig when this card refused one or more look shaders.
    #[must_use]
    pub fn refused_note(&self) -> Option<&'static str> {
        self.any_refused().then_some(REFUSED_NOTE)
    }

    /// The shader and pipeline that draw `look`, or `None` when the processor must.
    fn find(&self, look: &LookPicture) -> Option<(&'static Shader, &wgpu::RenderPipeline)> {
        let at = SHADERS.iter().position(|s| s.kind == look.kind)?;
        let pipeline = self.pipelines[at].as_ref()?;
        look.time.is_finite().then_some((&SHADERS[at], pipeline))
    }

    /// Records the drawing of `look` over all of `target`, a [`COMPOSITE_FORMAT`] view of the
    /// look's own size, for the caller to submit. Returns false, having recorded nothing, when
    /// the processor must draw it.
    #[must_use]
    pub fn paint(
        &self,
        look: &LookPicture,
        target: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
    ) -> bool {
        self.paint_timed(look, target, encoder, None)
    }

    /// Same as [`Self::paint`], attaching optional `timestamp_writes` to the render pass so look
    /// passes can be folded into the frame's graphics-card timing.
    #[must_use]
    pub fn paint_timed(
        &self,
        look: &LookPicture,
        target: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> bool {
        let Some((shader, pipeline)) = self.find(look) else {
            return false;
        };
        let uniforms = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lumap look"),
                contents: bytemuck::bytes_of(&look_uniforms(look, shader.phases)),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumap look"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lumap look"),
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
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
        true
    }

    /// Draws `look` on the card and reads it back, waiting for it: for the tests. `None` when
    /// the processor must draw it.
    #[must_use]
    pub fn render_to_image(&self, look: &LookPicture) -> Option<Result<RgbaImage, GpuError>> {
        let (width, height) = look.size();
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap look readback"),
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
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumap look"),
            });
        self.paint(look, &view, &mut encoder)
            .then(|| Reading::start(&self.device, &self.queue, encoder, &texture).finish_alone())
    }
}

/// The pipeline of a look whose `fs_main` is `wgsl`, or why this card will not have it.
fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    wgsl: &str,
) -> Result<wgpu::RenderPipeline, String> {
    // A driver that cannot compile a shader answers with an internal error, not a validation one.
    let refused = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let failed = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("lumap look"),
        source: wgpu::ShaderSource::Wgsl([COMMON, wgsl].concat().into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lumap look"),
        bind_group_layouts: &[Some(layout)],
        ..Default::default()
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lumap look"),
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
                format: COMPOSITE_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let failed = pollster::block_on(failed.pop());
    let refused = pollster::block_on(refused.pop());
    match refused.or(failed) {
        Some(e) => Err(e.to_string()),
        None => Ok(pipeline),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::print_stderr)]
mod tests {
    use super::*;
    use crate::gpu::{GpuContext, GpuRenderer};
    use lumap_sources::AudioPulse;

    fn look(time: f64) -> LookPicture {
        LookPicture {
            kind: GeneratorKind::Plasma,
            time,
            color: [1.0; 4],
            pulse: AudioPulse::QUIET,
            width: 16,
            height: 9,
        }
    }

    #[test]
    fn a_shader_the_card_refuses_leaves_the_look_to_the_processor() {
        let ctx = match GpuContext::headless() {
            Ok(ctx) => ctx,
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping the refused shader: {e}");
                return;
            }
        };
        let mut painter = LookPainter::new(ctx.device, ctx.queue);
        assert!(LookPainter::has_shader(GeneratorKind::Plasma));
        assert!(!LookPainter::has_shader(GeneratorKind::Strobe));
        assert!(painter.can_paint(&look(1.0)));
        assert!(!painter.can_paint(&look(f64::NAN)));
        assert!(!painter.any_refused());
        assert_eq!(painter.refused_note(), None);
        assert!(painter.render_to_image(&look(1.0)).unwrap().is_ok());
        for broken in [
            "this is not a shader",
            // Good WGSL, but no `fs_main` for the pipeline to find.
            "fn half(x: f32) -> f32 { return 0.5 * x; }",
        ] {
            assert!(pipeline(&painter.device, &painter.layout, broken).is_err());
        }
        painter.pipelines[0] = None;
        assert!(!painter.can_paint(&look(1.0)));
        assert!(painter.any_refused());
        assert_eq!(painter.refused_note(), Some(REFUSED_NOTE));
        assert!(painter.render_to_image(&look(1.0)).is_none());
    }

    #[test]
    fn generator_source_describes_looks_for_the_card_until_a_dial_is_set() {
        use lumap_sources::generator::GeneratorSource;
        use lumap_sources::FrameSource;
        let mut src = GeneratorSource::new(GeneratorKind::Plasma, 1.0, [1.0, 0.5, 0.25, 1.0]);
        let pic = src.look_picture(2.0, 64, 36).unwrap();
        assert_eq!(pic.kind, GeneratorKind::Plasma);
        assert_eq!((pic.width, pic.height), (64, 36));
        assert_eq!(
            pic.color.map(f32::to_bits),
            [1.0_f32, 0.5, 0.25, 1.0].map(f32::to_bits)
        );
        assert!(src.set_shown_aspect(Some(16.0 / 9.0)));
        let (w, h) = src.size();
        let cpu = src.frame(2.0).unwrap();
        let same = src.look_picture(2.0, w, h).unwrap();
        assert_eq!(same.by_processor(), *cpu);
        let mut dialed =
            GeneratorSource::new(GeneratorKind::Plasma, 1.0, [1.0; 4]).with_dial(Some(0.5), 0);
        assert!(dialed.look_picture(1.0, 64, 36).is_none());
    }

    #[test]
    fn renderer_builds_look_painter_once_and_caps_sizes() {
        assert_eq!(cap_look_size(0, 1), (2, 2));
        assert_eq!(cap_look_size(1280, 720), (1280, 720));
        assert_eq!(cap_look_size(3840, 2160), (1920, 1080));
        assert_eq!(cap_look_size(1000, 4000), (480, 1920));
        let mut a = look(1.0);
        assert!(a.same_value(&look(1.0)));
        a.time = f64::NAN;
        assert!(a.same_value(&look(f64::NAN)));
        assert!(!a.same_value(&look(1.0)));
        let Ok(ctx) = GpuContext::headless() else {
            return;
        };
        let renderer = GpuRenderer::new(ctx.device, ctx.queue);
        assert!(renderer.look_painter().can_paint(&look(1.0)));
        assert_eq!(renderer.looks_refused_note(), None);
    }

    #[test]
    fn an_odd_tint_and_a_late_hour_are_put_right_before_the_shader_sees_them() {
        let mut odd = look(1.0);
        odd.color = [f32::NAN, 2.0, -1.0, 1.0];
        assert_eq!(
            look_uniforms(&odd, plasma_phases).ink.map(f32::to_bits),
            [0.0_f32, 255.0, 0.0, 255.0].map(f32::to_bits)
        );
        let phases = look_uniforms(&look(1e9), plasma_phases).phases;
        assert!(phases.iter().all(|p| (0.0..6.3).contains(p)));
        let late = 1e9;
        assert!((0.0..1.0).contains(&color_cycle_phases(late)[0]));
        let radar = radar_phases(late);
        assert!((0.0..6.3).contains(&radar[0]));
        assert!(radar[1..].iter().all(|e| (0.0..=1.0).contains(e)));
        assert!((0.0..=1.0).contains(&grid_pulse_phases(late)[0]));
        assert!((0.0..4.0).contains(&edge_chase_phases(late)[0]));
        assert!((0.03..=0.10).contains(&outline_phases(late)[0]));
        let scan = scan_phases(late);
        assert!((-0.5..=1.5).contains(&scan[0]) && (-0.5..=1.5).contains(&scan[1]));
    }
}
