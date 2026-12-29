//! Every look the graphics card can draw, against the processor's drawing of the same look,
//! which is the specification (`docs/adr/0018-looks-drawn-by-the-graphics-card.md`). Add a look
//! to `MOVED` when it gets a shader.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use image::RgbaImage;
use lumap_core::project::GeneratorKind;
use lumap_render::compare::{diff, Diff};
use lumap_render::gpu::looks::{LookPainter, LookPicture};
use lumap_render::gpu::{GpuContext, COMPOSITE_FORMAT};
use lumap_sources::{AudioPulse, Frame};
use std::time::Instant;

/// The looks that have a shader.
const MOVED: [GeneratorKind; 7] = [
    GeneratorKind::Plasma,
    GeneratorKind::ColorCycle,
    GeneratorKind::Radar,
    GeneratorKind::GridPulse,
    GeneratorKind::EdgeChase,
    GeneratorKind::Outline,
    GeneratorKind::Scan,
];

/// Four moments of a show, and ten hours and a week into one: a shader has 32-bit numbers, too
/// coarse for a look that has run that long unless its time is wrapped first. Unwrapped, Plasma
/// is 0.17 of 255 off on average at ten hours (lavapipe), just past the limit, and would be 1.06
/// off at the week (worked out apart from this test), so keep the week.
const MOMENTS: [f64; 6] = [0.0, 1.7, 12.34, 59.9, 36_000.4, 604_800.7];

fn context() -> Option<GpuContext> {
    match GpuContext::headless() {
        Ok(ctx) => Some(ctx),
        Err(e) => {
            let require = std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
            assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
            eprintln!("skipping the looks on the graphics card: {e}");
            None
        }
    }
}

fn look(kind: GeneratorKind, time: f64) -> LookPicture {
    LookPicture {
        kind,
        time,
        color: [1.0; 4],
        pulse: AudioPulse::QUIET,
        width: 341,
        height: 192,
    }
}

fn image(f: Frame) -> RgbaImage {
    RgbaImage::from_raw(f.width, f.height, f.rgba).unwrap()
}

/// Renders `look` on both the card and the processor, checking alpha equality and returning
/// both pictures along with their 1-step [`Diff`].
fn render_pair(painter: &LookPainter, look: &LookPicture) -> (RgbaImage, RgbaImage, Diff) {
    let card = painter.render_to_image(look).expect("a shader").unwrap();
    let processor = image(look.by_processor());
    let alpha = |img: &RgbaImage| img.pixels().map(|p| p.0[3]).collect::<Vec<_>>();
    assert!(alpha(&card) == alpha(&processor), "alpha of {look:?}");
    let d = diff(&processor, &card, 1).expect("the same size");
    (card, processor, d)
}

/// True when `(x, y)` lies on one of the four 45-degree corner miter diagonals of a `w x h`
/// frame, where two adjacent border distances are mathematically equal.
fn on_corner_diagonal(x: u32, y: u32, w: u32, h: u32) -> bool {
    let right = w.saturating_sub(1).saturating_sub(x);
    let bottom = h.saturating_sub(1).saturating_sub(y);
    x == y || right == y || x == bottom || right == bottom
}

/// Asserts that the two pictures are the same but for rounding. The plan allows a mean of 2 of
/// 255. This is tighter because both sides do the same sums with the same dither: a number that
/// falls next to a half may round the other way, by one step, and nothing else may differ. WGSL
/// lets `sin` be 1/2048 out, which for plasma moves up to one byte in sixteen by that step.
///
/// `EdgeChase` compares `v * ay` against `u * ax` to pick a border side; along the four
/// 45-degree corner miters those two distances are mathematically equal, so `f32` vs `f64`
/// 1-ULP rounding can pick the adjacent side on isolated diagonal pixels (`max_cluster <= 1`).
/// Every pixel off those four corner diagonals must still stay within one step of 255.
fn assert_same(painter: &LookPainter, look: &LookPicture) {
    let (card, processor, d) = render_pair(painter, look);
    eprintln!("{:?} at {} s: {d:?}", look.kind, look.time);
    if look.kind == GeneratorKind::EdgeChase {
        let (w, h) = processor.dimensions();
        for y in 0..h {
            for x in 0..w {
                if on_corner_diagonal(x, y, w, h) {
                    continue;
                }
                let a = processor.get_pixel(x, y).0;
                let b = card.get_pixel(x, y).0;
                let px_diff = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
                assert!(
                    px_diff <= 1,
                    "{look:?} off-diagonal pixel ({x}, {y}) differs by {px_diff}: cpu={a:?} gpu={b:?}"
                );
            }
        }
        assert!(
            d.mean <= 0.1 && d.max_cluster <= 1 && d.fraction_over <= 0.001,
            "{look:?}: {d:?}"
        );
        return;
    }
    assert!(d.max <= 1 && d.mean <= 0.1, "{look:?}: {d:?}");
}

#[test]
fn the_card_draws_each_moved_look_as_the_processor_does() {
    let Some(ctx) = context() else { return };
    let painter = LookPainter::new(ctx.device, ctx.queue);
    for kind in MOVED {
        for time in MOMENTS {
            assert_same(&painter, &look(kind, time));
        }
    }
}

#[test]
fn a_moved_look_keeps_its_tint_its_music_and_its_shape() {
    let Some(ctx) = context() else { return };
    let painter = LookPainter::new(ctx.device, ctx.queue);
    for kind in MOVED {
        let mut tinted = look(kind, 1.7);
        tinted.color = [1.0, 0.45, 0.1, 0.5];
        assert_same(&painter, &tinted);
        let mut between_beats = tinted;
        between_beats.pulse.bass = 0.8;
        assert_ne!(
            between_beats.by_processor(),
            tinted.by_processor(),
            "the music must show, or this proves nothing"
        );
        assert_same(&painter, &between_beats);
        for (width, height) in [(1920, 1080), (90, 200), (1, 1)] {
            let mut sized = tinted;
            (sized.width, sized.height) = (width, height);
            assert_same(&painter, &sized);
        }
    }
}

/// The comparison can fail: a twentieth of a second is already further off than it allows.
#[test]
fn the_comparison_tells_one_moment_from_the_next() {
    for kind in MOVED {
        let now = image(look(kind, 1.7).by_processor());
        let next = image(look(kind, 1.75).by_processor());
        let d = diff(&now, &next, 1).unwrap();
        assert!(d.max > 1 && d.mean > 0.1, "{kind:?}: {d:?}");
    }
}

#[test]
fn a_look_with_no_shader_is_left_to_the_processor() {
    let Some(ctx) = context() else { return };
    let painter = LookPainter::new(ctx.device, ctx.queue);
    for kind in GeneratorKind::ALL {
        let drawn = painter.render_to_image(&look(kind, 1.0)).is_some();
        assert_eq!(drawn, MOVED.contains(&kind), "{kind:?}");
    }
    let mut lost = look(MOVED[0], 1.0);
    lost.time = f64::NAN;
    assert!(painter.render_to_image(&lost).is_none());
}

/// Prints what a 1920x1080 picture of each moved look costs each way, the median of 60. The
/// processor's is drawn and copied into a texture, as a look is today; the card's is waited for.
/// `cargo test -p lumap-render --test look_parity -- --ignored --nocapture look_costs`
/// On lavapipe the "card" is the processor too: only a real card says what a show would gain.
#[test]
#[ignore = "prints timings; run on purpose"]
fn look_costs() {
    let ctx = GpuContext::headless().unwrap();
    let info = ctx.adapter.get_info();
    eprintln!("{} ({:?})", info.name, info.device_type);
    let painter = LookPainter::new(ctx.device.clone(), ctx.queue.clone());
    let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("look costs"),
        size: wgpu::Extent3d {
            width: 1920,
            height: 1080,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COMPOSITE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let median = |draw: &dyn Fn(&LookPicture), kind| {
        let mut took: Vec<_> = (0..60)
            .map(|i| {
                let mut picture = look(kind, f64::from(i) / 60.0);
                (picture.width, picture.height) = (1920, 1080);
                let start = Instant::now();
                draw(&picture);
                ctx.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                start.elapsed()
            })
            .collect();
        took.sort();
        took[took.len() / 2].as_secs_f64() * 1000.0
    };
    for kind in MOVED {
        let processor = median(
            &|picture| {
                let f = picture.by_processor();
                ctx.queue.write_texture(
                    texture.as_image_copy(),
                    &f.rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(f.width * 4),
                        rows_per_image: Some(f.height),
                    },
                    texture.size(),
                );
                ctx.queue.submit([]);
            },
            kind,
        );
        let card = median(
            &|picture| {
                let mut encoder = ctx
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                assert!(painter.paint(picture, &view, &mut encoder));
                ctx.queue.submit([encoder.finish()]);
            },
            kind,
        );
        eprintln!("{kind:?} at 1920x1080: processor {processor:.2} ms, card {card:.2} ms");
    }
}
