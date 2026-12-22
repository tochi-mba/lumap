//! What the graphics card keeps between frames, and the pictures read back from it.

use super::LumapApp;
use lumap_render::gpu::GpuRenderer;

impl LumapApp {
    /// Starts the pictures workers asked for this frame, and waits for none: the room view's
    /// and the companion's. The projector windows have been drawn by now, so a scene on a wall
    /// is read from what its window already composited.
    pub(super) fn serve_pictures(&self, frame: &eframe::Frame) {
        let Some(render_state) = frame.wgpu_render_state() else {
            return;
        };
        // Every frame, since opening a show brings a new editor with a new reader.
        self.editor.reader.open();
        self.ask_the_card_its_times(render_state);
        if !self.editor.reader.is_waiting() {
            return;
        }
        let mut renderer = render_state.renderer.write();
        if let Some(gpu) = renderer.callback_resources.get_mut::<GpuRenderer>() {
            gpu.serve(&self.editor.reader);
        }
    }

    /// Passes on how long the graphics card took over the projectors' pictures of two frames ago
    /// to the flight recorder. Nothing waits; on a card that cannot tell, nothing is asked.
    fn ask_the_card_its_times(&self, render_state: &eframe::egui_wgpu::RenderState) {
        if !self.flight.times_the_card() {
            return;
        }
        let mut renderer = render_state.renderer.write();
        if let Some(gpu) = renderer.callback_resources.get_mut::<GpuRenderer>() {
            self.flight.card_took(&gpu.pass_times());
        }
    }

    /// Lets go of what the graphics card keeps for content that is no longer in the show.
    pub(super) fn prune_gpu_caches(&mut self, frame: &mut eframe::Frame) {
        let prune_key = (
            self.editor.sources_epoch,
            self.editor.project.surfaces.len(),
            self.editor.project.outputs.len(),
            self.editor.open_outputs.len(),
            self.wall_sim.open,
        );
        if prune_key == self.last_prune_key {
            return;
        }
        self.last_prune_key = prune_key;
        let Some(render_state) = frame.wgpu_render_state() else {
            return;
        };
        let mut renderer = render_state.renderer.write();
        if let Some(gpu) = renderer.callback_resources.get_mut::<GpuRenderer>() {
            gpu.retain_sources(|id| {
                self.editor.project.sources.iter().any(|s| s.id == id)
                    || id.starts_with(lumap_core::project::OWN_SOURCE)
                    || id == lumap_core::game::GAME_SOURCE_ID
                    || id == lumap_core::companion::COMPANION_SOURCE_ID
                    || id == lumap_core::companion::COMPANION_BUBBLE_SOURCE_ID
            });
            gpu.retain_surfaces(|id| {
                self.editor.project.surfaces.iter().any(|s| s.id == id) || id.starts_with("__")
            });
            gpu.retain_targets(|k| {
                if let Some(o) = k.strip_prefix("output:") {
                    self.editor.open_outputs.iter().any(|id| id == o)
                } else if let Some(o) = k.strip_prefix("wallsim:") {
                    self.wall_sim.open && self.editor.project.outputs.iter().any(|out| out.id == o)
                } else if let Some(o) = k.strip_prefix("focus:").or(Some(k)).and_then(|rest| {
                    rest.strip_prefix("preview:")
                        .or_else(|| rest.strip_prefix("stage:"))
                }) {
                    self.editor.project.outputs.iter().any(|out| out.id == o)
                } else {
                    true
                }
            });
        }
        if let Some(blur) = renderer
            .callback_resources
            .get_mut::<lumap_render::focus::gpu::FocusBlur>()
        {
            blur.retain_targets(|k| {
                if let Some(o) = k.strip_prefix("wallsim:") {
                    self.wall_sim.open && self.editor.project.outputs.iter().any(|out| out.id == o)
                } else {
                    self.editor
                        .project
                        .outputs
                        .iter()
                        .any(|o| k.ends_with(&format!(":{}", o.id)))
                }
            });
        }
        if let Some(sim_gpu) = renderer
            .callback_resources
            .get_mut::<lumap_render::wall_sim::WallSimGpu>()
        {
            sim_gpu.retain_targets(|k| self.wall_sim.open && k == "wallsim:main");
        }
    }
}
