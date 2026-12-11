//! `POST /lab/preview`: show one PNG on a projector, photograph it with the lab's photo care,
//! clear it, and return the photo. Requests run one at a time via [`LabCore`]'s queue so
//! concurrent clients never spoil each other on the wall.

use super::photo::{Taker, DEFAULT_CAMERA_FRAMES};
use crate::editor::LumapApp;
use lumap_sources::Frame;
use lumap_vision::Rgba;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A queued `POST /lab/preview` running against a projector and the camera.
pub(crate) struct Run {
    projector: String,
    frame: Arc<Frame>,
    taker: Taker,
}

impl Run {
    /// Validates the projector, decodes the PNG, and prepares a lag-aware patient [`Taker`].
    pub(crate) fn start(
        app: &LumapApp,
        projector: &str,
        png: &[u8],
        seconds: f64,
    ) -> Result<Self, String> {
        if !app.editor.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to preview on the wall."
                    .into(),
            );
        }
        if app.scan_running() {
            return Err("A scan is running.".into());
        }
        if app.editor.project.output(projector).is_none() {
            return Err(format!("No projector {projector}."));
        }
        if !app.editor.open_outputs.iter().any(|o| o == projector) {
            return Err(format!("Projector {projector}'s window is not open."));
        }
        let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .map_err(|e| format!("cannot decode png: {e}"))?
            .into_rgba8();
        let (width, height) = img.dimensions();
        let frame = Arc::new(Frame {
            width,
            height,
            rgba: img.into_raw(),
        });
        let settle = Duration::from_secs_f64(seconds.clamp(0.0, 10.0));
        Ok(Self {
            projector: projector.to_string(),
            frame,
            taker: Taker::patient(DEFAULT_CAMERA_FRAMES, settle),
        })
    }

    /// Live progress snapshot for the floating progress card.
    #[must_use]
    pub(crate) fn progress(&self) -> super::progress::TaskProgress {
        super::progress::TaskProgress {
            title: format!("Lab: previewing on {}", self.projector),
            step_label: "taking settled photo".into(),
            eta_seconds: Some(2),
        }
    }

    /// Advances the preview by one frame. Always clears `app.editor.scan_pattern` when finished.
    pub(crate) fn tick(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
    ) -> Option<Result<Rgba, String>> {
        let result = self
            .taker
            .take_frame(app, now, &self.projector, || (*self.frame).clone())
            .transpose()?;
        app.editor.scan_pattern = None;
        Some(result)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use eframe::egui;
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};
    use lumap_control::lab::{LabRequest, Reply};
    use lumap_core::project::demo_project;

    fn tiny_png(rgba: [u8; 4]) -> Vec<u8> {
        let mut buf = Vec::new();
        let px = rgba.repeat(16);
        PngEncoder::new(&mut buf)
            .write_image(&px, 4, 4, ExtendedColorType::Rgba8)
            .unwrap();
        buf
    }

    fn ready_app() -> crate::editor::LumapApp {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor.open_outputs = vec!["left".into()];
        let cam_dev = app.camera_device().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.camera.ensure(&cam_dev, Instant::now()).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        app
    }

    #[test]
    fn preview_requests_queue_serially_project_and_clear_scan_pattern() {
        let mut app = ready_app();
        let ctx = egui::Context::default();
        let png_a = tiny_png([255, 0, 0, 255]);
        let png_b = tiny_png([0, 255, 0, 255]);

        let rx_a = app.lab.submit(LabRequest::Preview {
            projector: "left".into(),
            png: png_a,
            seconds: 0.0,
        });
        let rx_b = app.lab.submit(LabRequest::Preview {
            projector: "left".into(),
            png: png_b,
            seconds: 0.0,
        });

        let mut reply_a = None;
        let mut reply_b = None;
        let t0 = Instant::now();
        for step in 0..80 {
            let now = t0 + Duration::from_millis(step * 40);
            let mut lab = std::mem::take(&mut app.lab);
            lab.tick(&mut app, &ctx, now);
            app.lab = lab;
            if reply_a.is_none() {
                if let Ok(r) = rx_a.try_recv() {
                    // While B hasn't finished yet, queue guarantees A finished first.
                    assert!(reply_b.is_none());
                    reply_a = Some(r);
                }
            }
            if reply_b.is_none() {
                if let Ok(r) = rx_b.try_recv() {
                    reply_b = Some(r);
                }
            }
            if reply_a.is_some() && reply_b.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }

        assert!(matches!(reply_a, Some(Reply::Png(ref b)) if !b.is_empty()));
        assert!(matches!(reply_b, Some(Reply::Png(ref b)) if !b.is_empty()));
        assert!(
            app.editor.scan_pattern.is_none(),
            "scan_pattern must be cleared after previews finish"
        );
    }
}
