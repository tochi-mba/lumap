//! The limit on a projector's picture: both renderers draw a held picture the same, and lumap's
//! own looks are not held as they come.
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use lumap_core::flash_limit::{FlashLimiter, Look, LOOK_SIDE};
use lumap_core::project::{demo_project, GeneratorKind};
use lumap_render::compare::{diff, Thresholds};
use lumap_render::gpu::{GpuContext, GpuRenderer};
use lumap_render::limiter::OutputLimiter;
use lumap_render::{software, Scene};
use lumap_sources::{generator, Frame, SourceSet, StaticSource};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The demo's right projector with `grey` on everything.
fn wall(grey: u8) -> Arc<Scene> {
    let mut p = demo_project();
    for s in &mut p.surfaces {
        s.source = "picture".into();
        (s.opacity, s.level) = (1.0, 1.0);
    }
    let (mut sources, _) = SourceSet::open(&p, Path::new("."));
    let frame = Arc::new(Frame::solid(8, 8, [grey, grey, grey, 255]));
    sources.insert("picture".into(), Box::new(StaticSource(frame)));
    sources.poll();
    Arc::new(Scene::build(&p, "right", &sources, 8).unwrap())
}

#[test]
fn a_held_strobe_is_drawn_the_same_by_both_renderers() {
    let (light, dark) = (wall(255), wall(0));
    let mut limiter = OutputLimiter::default();
    let mut held = Arc::clone(&light);
    for i in 0..60 {
        let asked = if i % 4 < 2 { &light } else { &dark };
        let shown = limiter.hold(Arc::clone(asked), f64::from(i) / 60.0, false);
        if i % 4 < 2 {
            held = shown;
        }
    }
    assert!(limiter.flashes_too_fast());
    assert!(held.post.master < light.post.master * 0.5);
    let ctx = match GpuContext::headless() {
        Ok(ctx) => ctx,
        Err(e) => {
            assert!(std::env::var("LUMAP_REQUIRE_GPU").is_err(), "no GPU: {e}");
            eprintln!("skipping the GPU half: {e}");
            return;
        }
    };
    let mut gpu = GpuRenderer::new(ctx.device, ctx.queue);
    let drawn = gpu.render_to_image(&held, 256, 144).unwrap();
    let oracle = software::render_at(&held, 256, 144);
    let limit = Thresholds::GPU;
    let d = diff(&drawn, &oracle, limit.tolerance).unwrap();
    assert!(limit.accepts(&d), "{d:?}");
    // The master is really in the picture: it is darker than the one asked for.
    let brightest = |img: &image::RgbaImage| img.pixels().map(|p| p.0[1]).max().unwrap();
    assert!(brightest(&drawn) * 2 < brightest(&software::render_at(&light, 256, 144)));
}

#[test]
fn no_look_is_held_for_flashing_as_it_comes() {
    let mut held = Vec::new();
    for kind in GeneratorKind::ALL {
        let mut limiter = FlashLimiter::default();
        for i in 0..90 {
            let t = f64::from(i) / 30.0;
            let f = generator::render_sized(kind, t, [1.0; 4], LOOK_SIDE, LOOK_SIDE);
            let look = Look::new(|x, y| {
                let p = f.pixel(i64::from(x), i64::from(y));
                [p[0], p[1], p[2]]
            });
            let gain = limiter.hold(t, &look, false);
            if gain < 1.0 {
                held.push((kind, t, gain));
                break;
            }
        }
    }
    assert!(held.is_empty(), "held: {held:?}");
}

#[test]
fn reading_the_picture_stays_far_inside_a_frame() {
    // Every picture is new, so none is passed over. As in `frame_budget.rs`, only a gross
    // regression fails: a debug build on a shared machine is many times slower than a show.
    let scenes: Vec<Arc<Scene>> = (0..60).map(|i| wall(100 + i)).collect();
    let mut limiter = OutputLimiter::default();
    let start = Instant::now();
    for (i, scene) in scenes.into_iter().enumerate() {
        limiter.hold(scene, i as f64 / 60.0, true);
    }
    let average = start.elapsed() / 60;
    eprintln!("{average:?} a picture");
    assert!(average < Duration::from_millis(100), "{average:?}");
}
