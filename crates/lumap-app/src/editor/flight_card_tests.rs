//! The graphics card's time, from a picture drawn by the show's renderer to the heartbeat's
//! values as the JSON file holds them.

#![allow(clippy::unwrap_used, clippy::print_stderr)]

use super::*;
use crate::editor::ui_tests::app;
use crate::editor::Editor;
use eframe::egui_wgpu::{RenderState, RendererOptions, WgpuSetup};
use egui_kittest::wgpu::{create_render_state, default_wgpu_setup};
use lumap_core::project::demo_project;
use lumap_render::gpu::{GpuContext, GpuRenderer, COMPOSITE_FORMAT};
use lumap_render::Scene;
use lumap_sources::SourceSet;
use serde_json::{Map, Value};

/// A line's values as the JSON file writes them.
#[derive(Default)]
struct Page(Mutex<Map<String, Value>>);

struct Values(Map<String, Value>);

impl<'kvs> log::kv::VisitSource<'kvs> for Values {
    fn visit_pair(
        &mut self,
        key: log::kv::Key<'kvs>,
        value: log::kv::Value<'kvs>,
    ) -> Result<(), log::kv::Error> {
        self.0
            .insert(key.to_string(), crate::logging::json_of(&value));
        Ok(())
    }
}

impl log::Log for Page {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        let mut values = Values(Map::new());
        record.key_values().visit(&mut values).unwrap();
        *self.0.lock().unwrap() = values.0;
    }

    fn flush(&self) {}
}

/// The app over the show's renderer, whose device has the card's clock when asked for and when
/// the adapter has one. `None` on a computer that cannot draw.
struct Rig {
    app: LumapApp,
    state: RenderState,
    frame: eframe::Frame,
    scene: Scene,
    drawn: u32,
}

impl Rig {
    fn new(clock: bool) -> Option<Self> {
        if let Err(e) = GpuContext::headless() {
            let require = std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
            assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
            eprintln!("skipping the card's time: {e}");
            return None;
        }
        let mut setup = default_wgpu_setup();
        if let (true, WgpuSetup::CreateNew(new)) = (clock, &mut setup) {
            let plain = Arc::clone(&new.device_descriptor);
            new.device_descriptor =
                Arc::new(move |adapter: &wgpu::Adapter| wgpu::DeviceDescriptor {
                    required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
                    ..plain(adapter)
                });
        }
        let state = create_render_state(setup, RendererOptions::PREDICTABLE);
        let show = GpuRenderer::new(state.device.clone(), state.queue.clone());
        state.renderer.write().callback_resources.insert(show);
        let mut frame = eframe::Frame::_new_kittest();
        frame.wgpu_render_state = Some(state.clone());
        let project = demo_project();
        let (mut sources, _) = SourceSet::open(&project, std::path::Path::new("."));
        sources.poll_at(0.0);
        let scene = Scene::build(&project, &project.outputs[0].id, &sources, 16).unwrap();
        // A line below the level that is let through is never handed to any logger.
        log::set_max_level(log::LevelFilter::Info);
        Some(Self {
            app: app(Editor::new(project, None)),
            state,
            frame,
            scene,
            drawn: 0,
        })
    }

    /// One frame: it begins, a projector's picture is drawn, the card finishes it, and the
    /// frame ends as the app's does.
    fn frame(&mut self) {
        self.app.flight_frame(Instant::now());
        // A new size each time, or the picture that is already there would do.
        self.drawn += 1;
        self.state
            .renderer
            .write()
            .callback_resources
            .get_mut::<GpuRenderer>()
            .unwrap()
            .prepare(
                "output:left",
                &self.scene,
                640 + self.drawn,
                360,
                COMPOSITE_FORMAT,
            );
        self.state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        self.app.serve_pictures(&self.frame);
    }

    fn heartbeat(&self) -> Map<String, Value> {
        let page = Page::default();
        assert!(beat(
            &page,
            &self.app.flight.stats,
            &Heartbeat::new(),
            &Load::default(),
            &AtomicUsize::new(0),
            &mut Idle::default(),
        ));
        page.0.into_inner().unwrap()
    }
}

#[test]
fn a_heartbeat_without_the_card_s_clock_says_it_was_timed_from_outside() {
    let Some(mut rig) = Rig::new(false) else {
        return;
    };
    // An editor rests between frames, so a time taken from outside means nothing there.
    rig.frame();
    let said = rig.heartbeat();
    assert_eq!(said["gpu_by"], "none", "{said:?}");
    assert_eq!(said["gpu_ms"], Value::Null, "never a zero: {said:?}");
    rig.app.editor.show_mode = true;
    rig.frame();
    let said = rig.heartbeat();
    assert_eq!(said["gpu_by"], "wait", "{said:?}");
    assert!(said["gpu_ms"].as_f64().unwrap() > 0.0, "{said:?}");
    assert!(said["gpu_slowest_ms"].as_f64().unwrap() > 0.0, "{said:?}");
}

#[test]
fn a_heartbeat_has_the_card_s_own_time_where_the_card_has_a_clock() {
    let Some(mut rig) = Rig::new(true) else {
        return;
    };
    let clock = wgpu::Features::TIMESTAMP_QUERY;
    if !rig.state.device.features().contains(clock) {
        eprintln!("skipping: this adapter has no clock");
        return;
    }
    // In the editor too: the card's clock does not count the rest between two frames.
    for _ in 0..3 {
        rig.frame();
    }
    let said = rig.heartbeat();
    assert_eq!(said["gpu_by"], "card", "{said:?}");
    assert!(said["gpu_ms"].as_f64().unwrap() > 0.0, "{said:?}");
}

#[test]
fn a_picture_handed_over_before_the_show_went_live_is_not_counted() {
    let from = Instant::now();
    let flight = Flight {
        live_from: Some(from),
        ..Flight::default()
    };
    let took = Duration::from_secs(9);
    let before = from.checked_sub(took).unwrap();
    flight.card_took(vec![CardTime::Wait { sent: before, took }]);
    assert_eq!(flight.stats.card_last(), None);
    flight.card_took(vec![CardTime::Wait { sent: from, took }]);
    assert!(flight.stats.card_last().is_some());
}
